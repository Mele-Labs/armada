//! A Job's done claim, put to the person as one card. `docs/concepts/session/waiting-on-the-person.md`.
//!
//! **Fleet takes the claim and asks him whether the goal was met** (owner, 1 Dec 2026), where it once refused
//! `all_done`: a follow-up still open, something in flight, a gate, sections owed and a picture not shown are each
//! a row of the card, read again on every read. **The claim starts its retro**, written once the claim's turn ends
//! so the agent is asked first, and the card says where it stands. **Yes ends the Job**, or, with a pull request of
//! it still open, marks it to end once none is. **No sends his words to the Job**, which takes the claim back as
//! any message of his does, and the next claim writes a retro of its own.

use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant as Clock};

use api::Refusal;
use ipc::{ClaimRetro, CloseSession, DoneClaim, Event, OpenFact, OpenFactKind, SessionRecord, SessionTurn, WaitingItem, WaitingOption, WaitingSource};
use store::{KeptAttachment, KeptSession, Store, WriteError};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use crate::daemon::Fleet;
use crate::lifecycles::ending::Flying;

/// Choice 0 and choice 1 of the `done` item, in this order.
pub const YES: u32 = 0;
pub const NO: u32 = 1;

/// How long the retro waits for the claim's turn to end. Past it the retro is written without asking the agent.
const TURN_WAIT: Duration = Duration::from_secs(600);

/// What a lifecycle's instance is, as a row says it.
fn instance_kind(lifecycle: &str) -> OpenFactKind {
    match lifecycle {
        fleet_lifecycles::kinds::PULL_REQUEST => OpenFactKind::PullRequest,
        fleet_lifecycles::kinds::TICKET => OpenFactKind::Ticket,
        fleet_lifecycles::kinds::JOB => OpenFactKind::Job,
        fleet_lifecycles::kinds::DEPLOY => OpenFactKind::Deploy,
        _ => OpenFactKind::Other,
    }
}

/// The Job's pull requests that have not merged, closed or been given back. **A Yes waits on these.**
fn open_pulls(held: &[KeptAttachment]) -> impl Iterator<Item = &KeptAttachment> {
    held.iter().filter(|one| one.kind == "pr" && crate::gate_merges::open(one))
}

fn fact(kind: OpenFactKind, text: String, state: Option<String>) -> OpenFact {
    OpenFact { kind, text, state }
}

/// The `done` item drawn with the claim: its two options and what it asks about. **Only the item the claim is
/// read for**, in his list or the one held for the Job above.
pub fn drawn(lists: [&mut Vec<WaitingItem>; 2], claim: Option<DoneClaim>) {
    let Some(claim) = claim else { return };
    let option = |label: &str, does: &str| WaitingOption { label: label.to_string(), description: Some(does.to_string()), picture: None };
    for item in lists.into_iter().flatten().filter(|one| one.source == WaitingSource::Done) {
        item.options = vec![
            option("Yes", "The goal was met. End the Job, once a pull request of it still open merges."),
            option("No", "Send the Job what is missing."),
        ];
        item.done = Some(claim.clone());
    }
}

/// What a No without words tells the Job.
pub fn not_met(words: Option<&str>) -> String {
    let said = "No: the goal is not met yet.";
    match words {
        Some(words) => format!("{said}\n{words}"),
        None => said.to_string(),
    }
}

impl Fleet {
    /// The claim of a live Job whose done stands: its goal, every fact still open, and where its retro stands.
    /// `flying` is what its lifecycles hold, which the row has read already.
    pub fn done_claim_of(&self, store: &Store, session: &KeptSession, flying: &[Flying]) -> Result<Option<DoneClaim>, WriteError> {
        if session.state != store::SessionState::Live {
            return Ok(None);
        }
        let Some(claim) = store.done_claim(&session.id)? else {
            return Ok(None);
        };
        let id = session.id.as_str();
        let plan = store.session_plan(id)?;
        let goal = plan
            .as_ref()
            .and_then(|plan| plan.headline.clone())
            .filter(|said| !said.trim().is_empty())
            .or_else(|| session.title.clone())
            .unwrap_or_default();
        let mut open: Vec<OpenFact> = store.later_of(id)?.into_iter().map(|one| fact(OpenFactKind::Later, one.sentence, None)).collect();
        open.extend(flying.iter().map(|one| fact(instance_kind(&one.lifecycle), one.label.clone(), Some(one.state.clone()).filter(|state| !state.is_empty()))));
        // A pull request no lifecycle reads is open all the same, and a Yes waits on it.
        let held = crate::session_host::replacing::held_healed(store, id)?;
        for pull in open_pulls(&held) {
            let label = format!("PR #{}", pull.target);
            if !flying.iter().any(|one| one.label == label) {
                open.push(fact(OpenFactKind::PullRequest, label, pull.detail.get("state").cloned()));
            }
        }
        open.extend(store.live_watch_names(id)?.into_iter().map(|name| fact(OpenFactKind::Watch, name, None)));
        open.extend(crate::gate_holding::open_rows(store, id).into_iter().map(|(title, waits)| fact(OpenFactKind::Gate, title, Some(waits))));
        // A Job owes no feature sections while `features.featureCatalog` is off.
        let owed = if self.feature_catalog_on() { crate::feature_library::sections_owed(store, id)? } else { Vec::new() };
        for (feature, sections) in owed {
            let owed = sections.iter().map(|one| one.name()).collect::<Vec<_>>().join(", ");
            open.push(fact(OpenFactKind::FeatureSections, feature, Some(owed)));
        }
        if self.picture_owed(store, id)? {
            open.push(fact(OpenFactKind::Picture, "No result picture was shown".to_string(), None));
        }
        let retro = claim.retro.as_deref().and_then(ClaimRetro::from_word);
        let retro_why = claim.retro_why.clone().filter(|_| retro == Some(ClaimRetro::Failed));
        Ok(Some(DoneClaim { goal, open, retro, retro_why }))
    }

    /// His Yes on the `done` item `item`: the Job ends now, or, with a pull request of it still open, once none is.
    /// The item goes either way.
    pub async fn done_claim_met(self: Arc<Self>, id: &str, item: &str) -> Result<SessionRecord, Refusal> {
        let waits = {
            let mut store = self.store().lock().await;
            let claim = store
                .done_claim(id)
                .map_err(|why| self.ledger_fault(why))?
                .filter(|claim| item == format!("done:{}", claim.since))
                .ok_or_else(|| self.settled_already())?;
            let held = crate::session_host::replacing::held_healed(&store, id).map_err(|why| self.ledger_fault(why))?;
            let waits = open_pulls(&held).next().is_some();
            if waits {
                let at = self.now().as_str().to_string();
                store.keep_done_ending(id, &claim.since, &at).map_err(|why| self.ledger_fault(why))?;
                store.dismiss_waiting(id, item).map_err(|why| self.ledger_fault(why))?;
            }
            waits
        };
        if waits {
            return self.published_hosted(id).await;
        }
        self.done_claim_ended(id).await
    }

    /// End the Job his Yes ended, as End job does: the row now, the slots parked off the reply.
    async fn done_claim_ended(self: Arc<Self>, id: &str) -> Result<SessionRecord, Refusal> {
        let (ended, owed) = self.session_ended(CloseSession { session_id: ipc::SessionId::carried(id) }).await?;
        if let Some((id, hosting)) = owed {
            tokio::spawn(async move { self.parked_after_close(&id, hosting).await });
        }
        Ok(ended)
    }

    /// A Job he answered Yes for while a pull request was open ends once none is: merged, closed or given back.
    pub async fn done_ending_heard(self: &Arc<Self>, id: &str) {
        let due = {
            let store = self.store().lock().await;
            let ending = store.done_claim(id).ok().flatten().is_some_and(|claim| claim.ending.is_some());
            let live = store.session(id).ok().flatten().is_some_and(|session| session.state == store::SessionState::Live);
            let held = crate::session_host::replacing::held_healed(&store, id).unwrap_or_default();
            ending && live && open_pulls(&held).next().is_none()
        };
        if due {
            let _ = Arc::clone(self).done_claim_ended(id).await;
        }
    }

    /// Write the retro a claim asked for, once the claim's turn has ended so its agent's reply is read, and keep
    /// where it ended up on that claim. **A claim taken back before it is written keeps nothing.**
    pub async fn claim_retro_written(self: &Arc<Self>, id: &str) {
        let pending = self.store().lock().await.done_claim(id).ok().flatten().filter(|claim| claim.retro.as_deref() == Some(ClaimRetro::Pending.word()));
        let Some(claim) = pending else { return };
        let runtime = self.hosts().of(id);
        let began = Clock::now();
        loop {
            let idle = matches!(runtime.state().turn, SessionTurn::Idle);
            let free = !runtime.writing_retro.load(Ordering::Acquire);
            if (idle && free) || began.elapsed() > TURN_WAIT {
                break;
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
        // The refusal's words are kept with the claim: the card is where he reads why, and a Job that is not
        // hosted has no thread row to carry them.
        let (retro, why) = match self.write_session_retro(id).await {
            Ok(_) => (ClaimRetro::Written, None),
            Err(refused) => (ClaimRetro::Failed, Some(refused.error().message.clone())),
        };
        let kept = self.store().lock().await.keep_done_retro(id, &claim.since, retro.word(), why.as_deref()).unwrap_or(false);
        if kept {
            let _ = self.published_hosted(id).await;
        }
    }

    /// A Job's row moved while its claim stands: its retro is started once, and a Yes waiting on a merge is read.
    async fn done_claim_heard(self: &Arc<Self>, id: &str, started: &mut HashSet<(String, String)>) {
        let Some(claim) = self.store().lock().await.done_claim(id).ok().flatten() else { return };
        if claim.retro.as_deref() == Some(ClaimRetro::Pending.word()) && started.insert((id.to_string(), claim.since.clone())) {
            let (fleet, id) = (Arc::clone(self), id.to_string());
            tokio::spawn(async move { fleet.claim_retro_written(&id).await });
        }
        if claim.ending.is_some() {
            self.done_ending_heard(id).await;
        }
    }
}

/// Start following the claims that stand. Production starts it beside the gates' tap, and a test calls
/// [`Fleet::claim_retro_written`] and [`Fleet::done_ending_heard`] itself.
pub fn keep_the_done_claims(fleet: Arc<Fleet>) -> JoinHandle<()> {
    let (tell, mut heard) = mpsc::unbounded_channel::<String>();
    let last: Mutex<HashMap<String, u64>> = Mutex::new(HashMap::new());
    fleet.events().tap(move |event| {
        let Event::SessionChanged(record) = event else { return };
        let Some(since) = record.done_since.as_ref() else { return };
        // A new claim, or a pull request of a claimed Job moving, is all that is read.
        let mut hash = DefaultHasher::new();
        since.as_str().hash(&mut hash);
        for one in record.attachments.iter().filter(|one| one.kind == "pr") {
            (&one.target, one.state == ipc::AttachmentState::Standing, one.detail.get("state")).hash(&mut hash);
        }
        let look = hash.finish();
        let id = record.id.as_str().to_string();
        let changed = last.lock().map(|mut seen| seen.insert(id.clone(), look) != Some(look)).unwrap_or(true);
        if changed {
            let _ = tell.send(id);
        }
    });
    tokio::spawn(async move {
        let mut started = HashSet::new();
        // A retro a stop cut off, and a Yes whose pull request merged while Fleet was away.
        let standing = fleet.store().lock().await.done_claims().unwrap_or_default();
        for claim in standing {
            fleet.done_claim_heard(&claim.session_id, &mut started).await;
        }
        while let Some(id) = heard.recv().await {
            fleet.done_claim_heard(&id, &mut started).await;
        }
    })
}
