//! A Session's agent starts a Session, or forks its own conversation into one, and the new one waits
//! for the person. Since 23.80. `docs/concepts/session.md`, *A Session an agent started*.
//!
//! **The new Session is created and listed at once, held on its start card, and nothing runs.** The
//! agent's first message is its held first turn (`start_card.rs`), which the person edits in his
//! message box and sends with Start; until then it waits in his list as a `first_message` item.
//!
//! **The caller is placed by its connection and never named**, so a fork can only be of the
//! caller's own conversation.
//!
//! **Until he presses Start the caller's own list waits on it too**, as `held_child` (`Press Start on
//! "<title>"`), read off the child each time, so the caller's agent lists nothing of its own for it.

use std::collections::BTreeMap;
use std::sync::Arc;

use api::{Caller, HostedSessions, Refusal};
use ipc::{
    ForkFrom, ForkThisSession, Instant, ManifestId, SessionHeld, SessionLink, SessionRecord, SessionRow,
    StartAnotherSession, StartSession, WaitingAct, WaitingActKind, WaitingItem, WaitingSource, AGENT_START_UNPLACED,
};
use store::{AttachmentState, Holder, KeptAttachment, Store};

use super::linking::GROUP;
use crate::daemon::Fleet;

const AGENT_START_EMPTY: &str = "fleet.agent_start_empty";
/// A start both apart from the caller and handed a group of its plan, which only a Job below it is.
const AGENT_START_APART_GROUP: &str = "fleet.agent_start_apart_group";
const STORY_KIND_UNKNOWN: &str = "fleet.story_kind_unknown";

/// On the new Session, naming the one whose agent started it; and on that one, naming the new.
pub const STARTED_BY: &str = "started_by";
use crate::started_jobs::{STARTED_TO, YIELDS};

/// A Job this one's agent started that still waits on its start card.
#[derive(Clone)]
pub struct HeldChild {
    pub id: String,
    pub title: String,
    /// When the link was written: the item waits from then.
    pub since: String,
}

/// The Jobs `parent`'s agent started that are live and held on their start cards. A press queued
/// while the proposer reads leaves one held, so it is still listed.
pub fn held_children(store: &Store, parent: &str) -> Result<Vec<HeldChild>, store::WriteError> {
    let mut held = Vec::new();
    for link in super::replacing::held_healed(store, parent)?.into_iter().filter(|one| one.kind == STARTED_TO) {
        let Some(child) = store.session(&link.target)? else { continue };
        if child.state == store::SessionState::Ended || !store.hosting(&child.id)?.is_some_and(|one| one.start_held) {
            continue;
        }
        held.push(HeldChild { title: child.title.unwrap_or_else(|| child.id.clone()), id: child.id, since: link.since });
    }
    Ok(held)
}

/// The parent's item for a held child: pressing it opens the child, whose Start settles it.
pub fn held_child_item(child: &HeldChild) -> WaitingItem {
    WaitingItem {
        order: 0,
        why: String::new(),
        approves: false,
        id: format!("start:{}", child.id),
        text: format!("Press Start on \"{}\"", child.title),
        since: Instant::carried(&child.since),
        source: WaitingSource::HeldChild,
        act: Some(WaitingAct { kind: WaitingActKind::Message, target: child.id.clone(), on: None }),
        options: Vec::new(),
        steps: Vec::new(),
        place: None,
        confirmed: false,
        holders: Vec::new(),
        creating_since: None,
        create_refused: None,
        artifact: None,
        goal_met: None,
        done: None,
        quiz: None,
        read: None,
        about_jobs: Vec::new(),
        area: None,
        check_leftovers: None,
        check_ask: None,
        first_mate: None,
    }
}

/// An agent's own item that sends the person to one of `held`, which the held child's item already says.
pub fn repeats_held_child(item: &WaitingItem, held: &[HeldChild]) -> bool {
    item.source == WaitingSource::Agent
        && item.act.as_ref().is_some_and(|act| act.kind == WaitingActKind::Message && held.iter().any(|child| child.id == act.target))
}

/// How a Job an agent started is linked under it: the group of its plan it was handed, and whether it lands last.
/// **None is a Job not below the caller**: a fork, and a start made `apart`.
pub(super) struct Linked<'a> {
    pub(super) group: Option<&'a str>,
    pub(super) yields: bool,
}

/// The words a call must carry, trimmed.
pub(super) struct Words {
    pub(super) title: String,
    pub(super) message: String,
}

impl Fleet {
    /// The hosted Session whose process holds this connection, or a 422 that says the call places none.
    fn agent_placed(&self, caller: Option<&Caller>) -> Result<String, Refusal> {
        caller.and_then(|caller| self.session_holding(caller)).ok_or_else(|| {
            self.hosted_refusal(
                AGENT_START_UNPLACED,
                "only a Job's own agent starts or forks a Job, and this call comes from none",
            )
        })
    }

    fn agent_words(&self, title: &str, message: &str) -> Result<Words, Refusal> {
        let (title, message) = (title.trim(), message.trim());
        if title.is_empty() || message.is_empty() {
            return Err(self.hosted_refusal(
                AGENT_START_EMPTY,
                "a Job an agent starts needs a title and a first message",
            ));
        }
        Ok(Words { title: title.to_string(), message: message.to_string() })
    }

    /// `start_another_session`. **Where the caller's project has a first mate running, the start goes to it** and no Job
    /// is made (`project_session::starts`).
    pub async fn another_session_started(
        self: &Arc<Self>,
        caller: Option<Caller>,
        start: StartAnotherSession,
    ) -> Result<SessionHeld, Refusal> {
        let me = self.agent_placed(caller.as_ref())?;
        // Checked before it goes to the first mate, so a start it could never make is refused to the Job at once.
        self.agent_words(&start.title, &start.message)?;
        self.story_kind_workflow(start.kind.as_deref())?;
        // The agent CLI named is checked here too, so a start naming one this machine lacks is refused to the Job at once
        // and not told to it later by the first mate's settling.
        self.harness_checked(start.harness.clone())?;
        if let Some(held) = self.start_held_for_first_mate(&me, &start).await? {
            return Ok(held);
        }
        self.another_session_started_by(me, start).await
    }

    /// [`Self::another_session_started`] for a Job named, which is the parent. **The door a rule of
    /// the Job goes through**: no connection places it, and what it makes is held for the person to
    /// start as anything an agent starts is.
    pub async fn another_session_started_by(
        self: &Arc<Self>,
        me: String,
        start: StartAnotherSession,
    ) -> Result<SessionHeld, Refusal> {
        let mut words = self.agent_words(&start.title, &start.message)?;
        if start.apart && start.group.as_deref().is_some_and(|group| !group.trim().is_empty()) {
            return Err(self.hosted_refusal(
                AGENT_START_APART_GROUP,
                "a job started apart is not yours, so it takes no group of your plan; leave out apart or group",
            ));
        }
        // A workflow named is the Job's whatever its kind says; `started_hosted` checks it as any start's.
        let workflow = match start.workflow {
            Some(named) => Some(named.trim().to_string()),
            None => self.story_kind_workflow(start.kind.as_deref())?,
        };
        // A plan's shape is checked before anything is made, so a refused one leaves no Job behind.
        if let Some(plan) = &start.plan {
            plan.clone().checked().map_err(|why| self.hosted_refusal(super::planning::PLAN_REFUSED, &why))?;
        }
        let mut manifest = start.manifest_id;
        // A Session it waits on is checked before anything is made, so a refused wait leaves no Session behind.
        // `after` and `also_after` are the waits, in that order: a start that names only `also_after` waits on its first.
        let afters: Vec<ipc::StartAfter> = start.after.into_iter().chain(start.also_after).collect();
        self.waits_checked("", &afters).await?;
        let after = (!afters.is_empty()).then_some(());
        // A group of the caller's plan: the Session is the caller's own repository and the group's work.
        let group = match start.group.as_deref().map(str::trim).filter(|one| !one.is_empty()) {
            Some(group) => {
                let (_, hosting) = self.session_and_hosting(&me).await?;
                manifest = Some(ManifestId::carried(&hosting.manifest_id));
                let (title, brief) = self.group_brief(&me, group).await?;
                words = Words { title, message: format!("{brief}\n\n{}", words.message) };
                Some(group.to_string())
            }
            None => None,
        };
        // None named is the caller's own repository, which is how a Job in one with no `armada.yml` dispatches.
        let manifest = match manifest {
            Some(manifest) => manifest,
            None => ManifestId::carried(&self.session_and_hosting(&me).await?.1.manifest_id),
        };
        // The Job is for its starter's project, which takes the repository in as a whole member where it is not one.
        let starters = self.session_and_hosting(&me).await.ok().and_then(|(_, hosting)| hosting.project);
        let project = self.started_project(&me, starters, manifest.as_str()).await;
        // A starter in none starts it in the one project that holds its repository, where exactly one does.
        let project = match project {
            Some(project) => Some(project),
            None => self.only_project_holding(manifest.as_str()).await,
        };
        // The project's word, as the caller was started for it: held on its start card only where it says `ask_me`.
        // A Job that waits follows it too, once its wait is met, so the word is read whether or not there is a wait.
        let held_by_word = self.agent_start_held(project.as_deref(), manifest.as_str()).await;
        let made = self
            .started_hosted(StartSession {
                harness: start.harness,
                project,
                manifest_id: manifest,
                title: Some(words.title.clone()),
                model: start.model,
                effort: start.effort,
                mode: None,
                root: None,
                fork: None,
                request: None,
                after: None,
                // A Session that waits is not held while it does: its wait carries the word.
                held: held_by_word && after.is_none(),
                project_rows: Vec::new(),
                on_your_words: None,
                workflow,
            }, super::Marked::Plain)
            .await?;
        // The caller's plan for it is recorded and approved by the caller before its first turn, so its plan step is
        // passed rather than skipped: later gates still hang on the plan's groups. The brief says who approved it.
        if let Some(plan) = start.plan {
            match self.started_with_plan(&me, made.id.as_str(), plan).await {
                Ok(approved) => words.message = format!("{}\n\n{approved}", words.message),
                Err(refusal) => {
                    let _ = self.closed_and_parked(ipc::CloseSession { session_id: made.id.clone() }).await;
                    return Err(refusal);
                }
            }
        }
        let brief = words.message.clone();
        // The agent's title, a plan group's too, is a hint the proposer names the Job over.
        self.hosts().of(made.id.as_str()).state().proposal.hint = Some(words.title.clone());
        // The brief is read now, so the proposal is in the dispatcher before the person sends it.
        if let Ok((session, hosting)) = self.session_and_hosting(made.id.as_str()).await {
            self.reading_begun(&session, &hosting, &brief);
        }
        let new = made.id.as_str().to_string();
        if held_by_word && after.is_none() {
            self.held_with(&new, &brief).await?;
        }
        let linked = (!start.apart).then_some(Linked { group: group.as_deref(), yields: start.yields });
        let mut held = self.held_for_person(&me, made, words, false, linked).await?;
        // A Job that would begin at once waits for a place instead where every one below the caller is taken.
        let queued = after.is_none() && !held_by_word && !self.place_free_for(&new).await;
        // A brief held for the person, for a wait or for a place, is not sent as a message, so the hand is read here.
        if held_by_word || after.is_some() || queued {
            self.handing_begun(&me, &new, &brief);
        }
        if queued {
            let at = self.now().as_str().to_string();
            self.store().lock().await.keep_started_queued(&new, &brief, &at).map_err(|why| self.ledger_fault(why))?;
            self.published_hosted(&new).await?;
        } else if after.is_none() && !held_by_word {
            // Otherwise it begins now, the brief its first turn from the caller; where that is not sent, it is held.
            held.held = !self.agent_start_begun(&me, &new, &brief).await;
        }
        // A Session that waits holds its first message until the condition is met, and then for the person.
        if after.is_some() {
            // The parent is told of no wait on itself; it asked for it.
            if let Err(refusal) = self.waits_begun(held.session_id.as_str(), afters, brief, held_by_word, ipc::WaitBy::Agent, Some(me.as_str())).await {
                let _ = self.closed_and_parked(ipc::CloseSession { session_id: held.session_id.clone() }).await;
                return Err(refusal);
            }
        }
        Ok(held)
    }

    /// The workflow a start's story kind picks, as the dispatch sheet sends it: the kind's own, blank for a kind with
    /// none, so the Job is a talk Job, and absent where no kind was named, so the proposer reads one from the brief.
    fn story_kind_workflow(&self, kind: Option<&str>) -> Result<Option<String>, Refusal> {
        let Some(kind) = kind.map(str::trim).filter(|kind| !kind.is_empty()) else { return Ok(None) };
        match ipc::story_kinds::story_kind(kind) {
            Some(known) => Ok(Some(known.workflow.unwrap_or_default().to_string())),
            None => {
                let kinds: Vec<_> = ipc::story_kinds::story_kinds().iter().map(|one| format!("`{}`", one.id)).collect();
                Err(self.hosted_refusal(STORY_KIND_UNKNOWN, &format!("no story kind is named `{kind}`; the kinds are {}", kinds.join(", "))))
            }
        }
    }

    /// The project a Job `me` starts in `repository` is for: `me`'s own where it holds the repository, `None`
    /// otherwise. **A start never changes a project's members**: the Operator once joined an empty repository to a
    /// project this way and the file stopped reading. A project that does not read gives none too, said on the log,
    /// since a start is never refused for a fault of the project, as `agent_start_held` falls back.
    pub(super) async fn started_project(&self, me: &str, project: Option<String>, repository: &str) -> Option<String> {
        let project = project?;
        match self.project_started_for(&project, repository).await {
            Ok(project) => Some(project),
            Err(why) => {
                self.session_warned(me, "a job it started was started in no project, since its own does not hold its repository", format!("{why:?}"));
                None
            }
        }
    }

    /// The brief of a Job an agent made, sent to it as the caller's word, which is how it begins at once. `false`
    /// where it could not be, and the Job is then held on its start card with the brief for the person.
    pub(super) async fn agent_start_begun(self: &Arc<Self>, caller: &str, id: &str, brief: &str) -> bool {
        let named = self.store().lock().await.session(caller).ok().flatten().and_then(|one| one.title);
        let title = named.unwrap_or_else(|| caller.to_string());
        let voice = ipc::SessionVoice::Session { id: caller.to_string(), title, mac: None };
        match self.first_message_from(id, voice, brief).await {
            Ok(()) => true,
            Err(why) => {
                self.session_warned(id, "the brief of a job an agent started was not sent", format!("{why:?}"));
                let _ = self.held_with(id, brief).await;
                false
            }
        }
    }

    /// `fork_this_session`.
    pub async fn this_session_forked(
        &self,
        caller: Option<Caller>,
        fork: ForkThisSession,
    ) -> Result<SessionHeld, Refusal> {
        let me = self.agent_placed(caller.as_ref())?;
        let words = self.agent_words(&fork.title, &fork.message)?;
        let (_, hosting) = self.session_and_hosting(&me).await?;
        // A live conversation is only forked at a message, so no `at` is the latest one written.
        let at = match fork.at {
            Some(at) => at,
            None => self.latest_fork_point(&me).await?,
        };
        let made = self
            .start_session(StartSession {
                harness: None,
                project: None,
                manifest_id: ManifestId::carried(&hosting.manifest_id),
                title: Some(words.title.clone()),
                model: None,
                effort: None,
                mode: None,
                root: None,
                fork: Some(ForkFrom {
                    session_id: ipc::SessionId::carried(&me),
                    at: Some(at),
                }),
                request: None,
                after: None,
                held: true,
                project_rows: Vec::new(),
                on_your_words: None,
                workflow: None,
            })
            .await?;
        // A fork is not read, so its title alone is asked for when Start sends it (`fork_named`).
        {
            let runtime = self.hosts().of(made.id.as_str());
            let mut state = runtime.state();
            state.proposal.hint = Some(words.title.clone());
            state.proposal.stand_in = Some(words.title.clone());
        }
        self.held_with(made.id.as_str(), &words.message).await?;
        self.held_for_person(&me, made, words, true, None).await
    }

    /// Link the two ledgers where `linked` says so, write the callout in the caller's thread and publish both. **A
    /// fork's links are the fork's own** (`forked_from`, `forked_to`), written when it was made, and a Job started apart
    /// has none.
    pub(super) async fn held_for_person(
        &self,
        caller: &str,
        made: SessionRecord,
        words: Words,
        fork: bool,
        linked: Option<Linked<'_>>,
    ) -> Result<SessionHeld, Refusal> {
        let new = made.id.as_str().to_string();
        let manifest = made
            .manifest_id
            .as_ref()
            .map(|id| id.as_str().to_string())
            .unwrap_or_default();
        if let Some(linked) = linked {
            self.started_linked(caller, &new, &manifest, linked.group, linked.yields).await?;
            // A Job a lead starts is one of its sub project's.
            let joined = self.store().lock().await.join_led_sub_project(caller, &new);
            if let Err(why) = joined {
                self.session_warned(caller, "a Job this lead started was not added to its sub project", format!("{why:?}"));
            }
        }
        self.row_put(
            caller,
            SessionRow::Started {
                id: self.row_id(caller),
                at: self.instant(),
                session: SessionLink { id: made.id.clone(), title: words.title.clone() },
                fork,
            },
        )
        .await;
        let named = self.store().lock().await.session(caller).ok().flatten();
        self.session_spawned(caller, named.map(|one| (one.title, one.manifest_id)).unwrap_or_default(), &words.title, fork);
        let _ = self.published_hosted(caller).await;
        self.published_hosted(&new).await?;
        Ok(SessionHeld { session_id: made.id, title: words.title, fork, held: true, to_first_mate: None })
    }

    /// `started_by` on `new` and `started_to` on `caller`, which Bridge nests `new` under. **Written
    /// alone** where the caller's thread already names the new Session, as a dispute's row does.
    pub async fn started_linked(&self, caller: &str, new: &str, manifest: &str, group: Option<&str>, yields: bool) -> Result<(), Refusal> {
        let now = self.now().as_str().to_string();
        // The group a linked Session was handed rides on both link rows, so each ledger serves it.
        let linked: BTreeMap<String, String> =
            group.map(|one| BTreeMap::from([(GROUP.to_string(), one.to_string())])).unwrap_or_default();
        let mut store = self.store().lock().await;
        // `spent`, as a fork's links are: the link is a fact that stays.
        for (holder, kind, target) in [(new, STARTED_BY, caller), (caller, STARTED_TO, new)] {
            // That it yields is the started Job's own fact, read off its `started_by` row by the claims pass.
            let mut linked = linked.clone();
            if yields && kind == STARTED_BY {
                linked.insert(YIELDS.to_string(), true.to_string());
            }
            let link = attachment(holder, kind, manifest, target, AttachmentState::Spent, linked, &now);
            store.attach(&link, false).map_err(|why| self.ledger_fault(why))?;
        }
        Ok(())
    }
}

fn attachment(
    holder: &str,
    kind: &str,
    manifest: &str,
    target: &str,
    state: AttachmentState,
    detail: BTreeMap<String, String>,
    now: &str,
) -> KeptAttachment {
    KeptAttachment {
        holder: Holder::session(holder),
        kind: kind.to_string(),
        manifest_id: manifest.to_string(),
        target: target.to_string(),
        state,
        detail,
        since: now.to_string(),
        changed_at: now.to_string(),
    }
}
