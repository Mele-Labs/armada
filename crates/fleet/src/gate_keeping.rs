//! The gates a Job's plan names, kept as Fleet sees each close. `docs/concepts/session/the-plan.md`,
//! *Gates*.
//!
//! **A row is written once, from a fact Fleet saw, and never worked out again**: the rail placed a Job
//! afresh on every draw, so a fact that dropped out moved it backwards (spike 43). **Each gate is
//! watched on its own**, whatever the gates before it say, so a merge is kept while an earlier gate is
//! open. A fact closes one gate of its kind, the first open one in plan order, and no other; the
//! plan's approval closes every `plan_approved` gate of the version that asked for it, and a merge
//! closes only the group `gate_merges` ties it to. **A walk shown
//! for a group is that group's alone**: his Approve of every walk shown for it closes its
//! `walk_approved` gate, and a walk shown for it after the close opens it again until that one is
//! approved, which writes a new row beside the old.
//!
//! **No loop of its own**: it hears the row changes the rules' tap hears, for a Job whose plan has an
//! open gate, and reads the store only when something a gate reads moved.

use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex};

use ipc::{Event, PlanGate, SessionRecord, SessionRow, SessionVoice, DOCUMENT_SETTLED_AT};
use store::{Holder, KeptApproval, KeptAttachment, KeptGate, KeptPlan, SessionState, Store};
use tokio::sync::{mpsc, Notify};
use tokio::task::JoinHandle;

use crate::daemon::Fleet;
use crate::session_host::document_answers::approved_on_newest;
use crate::session_host::sketching::APPROVED as SKETCH_APPROVED;
use crate::session_host::replacing::REPLACED_BY;
use crate::session_host::walking::{replaced, walk_approval};
use crate::started_jobs::STARTED_TO;

/// One fact a gate can close on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seen {
    pub gate: PlanGate,
    /// What it is, such as `pr:3360`, so it closes one gate of its kind and no other.
    pub source: String,
    /// The plan group a walk was shown for, or a merge is tied to: the fact closes that group's gate
    /// and no other.
    pub group: Option<String>,
    pub at: String,
    /// When what the fact is about was raised, where Fleet can tell: the card or item he approved, or the
    /// newest walk of those he approved. **A fact about work raised before a group opened closes none of
    /// its gate**, whenever he gave it (armada-u25a). Absent where the fact is about no such thing.
    pub raised: Option<String>,
    /// One line, as a person reads it.
    pub fact: String,
    pub commit: Option<String>,
}

/// A Job this Job started, as `jobs_ended` reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Started {
    /// What the Job is called, for the fact's line.
    pub name: String,
    /// When it started, as the parent's `started_to` row has it.
    pub since: String,
    /// The plan group it was handed, by the `group` its `started_to` row carries.
    pub group: Option<String>,
    /// When it merged or ended, whichever was first. Absent while it is live and unmerged.
    pub done_at: Option<String>,
}

/// The Jobs `held`, a starter's attachments, names as started, each with when it was done. **A Job
/// handed on for context is followed to its successor**, whose work is the work that was started.
/// **A Job Fleet cannot find counts as ended**, at the latest time Fleet knows of for it, or at the time
/// it was started if nothing else: one that is gone would otherwise hold the gate open for good.
pub fn started_of(store: &Store, held: &[KeptAttachment]) -> Vec<Started> {
    let mut started: Vec<Started> = Vec::new();
    for link in held.iter().filter(|one| one.kind == STARTED_TO && one.state != store::AttachmentState::GivenBack) {
        let (mut id, mut visited) = (link.target.clone(), vec![link.target.clone()]);
        let mut done_at = None;
        let mut name = id.clone();
        let mut known = link.since.clone();
        loop {
            let session = match store.session(&id) {
                Ok(Some(session)) => session,
                Ok(None) => {
                    done_at = Some(known);
                    break;
                }
                Err(_) => break,
            };
            known = [Some(known), Some(session.last_seen_at.clone()), session.ended_at.clone()].into_iter().flatten().max().unwrap_or_default();
            let attached = store.attachments_of(&Holder::session(&id)).unwrap_or_default();
            name = session.title.clone().unwrap_or_else(|| id.clone());
            let merged = attached.iter().filter(|one| one.kind == "pr" && crate::build_record::merged(one)).map(|one| one.changed_at.clone()).min();
            let ended = (session.state == SessionState::Ended).then(|| session.ended_at.clone().unwrap_or_else(|| session.last_seen_at.clone()));
            let next = attached.iter().find(|one| one.kind == REPLACED_BY).map(|one| one.target.clone());
            match next.filter(|next| !visited.contains(next)) {
                Some(next) if merged.is_none() => {
                    visited.push(next.clone());
                    id = next;
                }
                _ => {
                    done_at = [merged, ended].into_iter().flatten().min();
                    break;
                }
            }
        }
        if !started.iter().any(|one| one.name == name && one.since == link.since) {
            started.push(Started { name, since: link.since.clone(), group: link.detail.get(crate::session_host::linking::GROUP).cloned(), done_at });
        }
    }
    started
}

/// The fact that his Approve stands on every one of `shown`, the walks of one group or of no group: a
/// window a newer one of its page replaced or one taken back waits on nothing, and his last Approve is it.
/// With none approved there is no fact: a walk taken back was never looked at, so the gate waits for a new
/// one, or for a plan recorded without it (armada-8t04).
fn walk_fact(rows: &[SessionRow], dismissed: &[String], shown: &[&str], group: Option<&str>) -> Option<Seen> {
    // A walk of no group is whichever plan group opens its gate next, so it counts for a group only when one
    // of the walks was shown after the group opened. A walk shown for a group is tied to it already.
    let raised = match group {
        Some(_) => None,
        None => rows
            .iter()
            .filter_map(|row| match row {
                SessionRow::Window { url, at, .. } if shown.contains(&url.as_str()) => Some(at.as_str().to_string()),
                _ => None,
            })
            .max(),
    };
    let waiting = shown
        .iter()
        .any(|url| !replaced(rows, url) && !dismissed.contains(&format!("walk:{url}")) && walk_approval(rows, url).is_none());
    if waiting {
        return None;
    }
    let (url, at) = shown.iter().filter_map(|url| walk_approval(rows, url).map(|at| (*url, at))).max_by_key(|(_, at)| *at)?;
    Some(Seen {
        gate: PlanGate::WalkApproved,
        source: format!("walk:{}", at.as_str()),
        group: group.map(str::to_string),
        at: at.as_str().to_string(),
        raised,
        fact: format!("You approved the walk of {url}"),
        commit: None,
    })
}

/// When the group's gate opened, which it keeps through every later version that leaves the gate be. One kept
/// before that time was written falls back on the version that added it; one older still reads none.
pub fn group_opened<'a>(plan: &'a KeptPlan, group: &'a store::KeptPlanGroup) -> Option<&'a str> {
    group.added_at.as_deref().or_else(|| {
        plan.changes.as_ref().is_some_and(|changes| changes.iter().any(|one| one.kind == "added" && one.id == group.id)).then_some(plan.recorded_at.as_str())
    })
}

/// When the walk at `url` was first shown to the Job's window, as a gate reads when what he approved was raised.
pub fn walk_shown_at(store: &Store, id: &str, url: &str) -> Option<String> {
    store
        .session_rows(id)
        .ok()?
        .iter()
        .filter_map(|body| ipc::decode::<SessionRow>("a job row", body.as_bytes()).ok())
        .find_map(|row| match row {
            SessionRow::Window { url: shown, at, .. } if shown == url => Some(at.as_str().to_string()),
            _ => None,
        })
}

/// When the plan was first recorded: what a gate's fact must come after to count.
pub fn plan_first_recorded(plan: &KeptPlan, rows: &[SessionRow]) -> String {
    rows.iter()
        .find_map(|row| match row {
            SessionRow::Plan { at, .. } => Some(at.as_str().to_string()),
            _ => None,
        })
        .unwrap_or_else(|| plan.recorded_at.clone())
}

/// When the last of `started`, the Jobs started since the plan, was done: absent while one is live, and with none started.
pub fn last_done<'a>(started: &[&'a Started]) -> Option<&'a str> {
    started.iter().map(|one| one.done_at.as_deref()).collect::<Option<Vec<_>>>().and_then(|all| all.into_iter().max())
}

/// Whether every Job started since the plan was first recorded is done, and one was: what `jobs_ended` reads.
pub fn jobs_have_ended(plan: &KeptPlan, rows: &[SessionRow], started: &[Started]) -> bool {
    let since = plan_first_recorded(plan, rows);
    let started: Vec<&Started> = started.iter().filter(|one| one.since.as_str() >= since.as_str()).collect();
    last_done(&started).is_some()
}

/// Every fact on the Job a gate can close on: his approval of the plan, of every walk shown, of a
/// sketch, of a page's newest revision and of an item the agent raised asking for it, the merge of a
/// pull request tied to a group, own or `handed`, and the end of the last of the Jobs it started. **Only what happened once the plan was first recorded** (`since`): a walk he approved
/// before there was a plan is not its gate's.
pub fn facts_seen(
    plan: &KeptPlan,
    rows: &[SessionRow],
    held: &[KeptAttachment],
    handed: &[crate::gate_merges::HandedPull],
    dismissed: &[String],
    started: &[Started],
    approvals: &[KeptApproval],
) -> Vec<Seen> {
    let since = plan_first_recorded(plan, rows);
    let mut seen = Vec::new();
    if let Some(at) = &plan.approved_at {
        seen.push(Seen {
            gate: PlanGate::PlanApproved,
            source: format!("plan:v{}", plan.asked_version),
            group: None,
            at: at.clone(),
            raised: None,
            fact: format!("You approved plan v{}", plan.asked_version),
            commit: None,
        });
    }
    // The walks shown with no group stand together, as they always have. The walks shown for a group
    // stand for that group alone.
    let shown_for = |group: Option<&str>| -> Vec<&str> {
        rows.iter()
            .filter_map(|row| match row {
                SessionRow::Window { url, at, group: of, .. } if at.as_str() >= since.as_str() && of.as_deref() == group => Some(url.as_str()),
                _ => None,
            })
            .collect()
    };
    seen.extend(walk_fact(rows, dismissed, &shown_for(None), None));
    let mut groups: Vec<&str> = Vec::new();
    for row in rows {
        if let SessionRow::Window { group: Some(group), at, .. } = row {
            if at.as_str() >= since.as_str() && !groups.contains(&group.as_str()) {
                groups.push(group.as_str());
            }
        }
    }
    for group in groups {
        seen.extend(walk_fact(rows, dismissed, &shown_for(Some(group)), Some(group)));
    }
    for row in rows {
        if let SessionRow::Message { id, at, from: SessionVoice::You, text, .. } = row {
            let Some(title) = text.strip_prefix(SKETCH_APPROVED) else { continue };
            if at.as_str() >= since.as_str() {
                let title = title.lines().next().unwrap_or_default().trim();
                seen.push(Seen {
                    gate: PlanGate::SketchApproved,
                    source: format!("sketch:{id}"),
                    group: None,
                    at: at.as_str().to_string(),
                    raised: None,
                    fact: format!("You approved the sketch {title}"),
                    commit: None,
                });
            }
        }
    }
    // A sketch that holds takes is answered by his pick, and Approve never stands in for one (armada-vio3).
    for one in held.iter().filter(|one| one.kind == "artifact" && one.detail.get("form").map(String::as_str) == Some("sketch")) {
        for part in crate::session_host::artifact_parts::stored(&one.detail) {
            let Some(answer) = part.answer.as_ref().filter(|_| part.state == ipc::PartState::Picked) else { continue };
            let at = answer.at.as_ref().map_or_else(|| one.changed_at.clone(), |at| at.as_str().to_string());
            if at >= since {
                let title = one.detail.get("title").cloned().unwrap_or_else(|| one.target.clone());
                seen.push(Seen {
                    gate: PlanGate::SketchApproved,
                    source: format!("sketch-pick:{}:{}@{}", one.target, part.id, part.revision),
                    group: None,
                    at,
                    raised: None,
                    fact: format!("You picked a take on the sketch {title}"),
                    commit: None,
                });
            }
        }
    }
    for one in held {
        if one.kind == "artifact" && approved_on_newest(&one.detail) {
            let at = one.detail.get(DOCUMENT_SETTLED_AT).cloned().unwrap_or_else(|| one.changed_at.clone());
            let revision = one.detail.get(ipc::DOCUMENT_REVISION).cloned().unwrap_or_default();
            let title = one.detail.get("title").cloned().unwrap_or_else(|| one.target.clone());
            if at >= since {
                seen.push(Seen {
                    gate: PlanGate::DocumentApproved,
                    source: format!("document:{}@{revision}", one.target),
                    group: None,
                    at,
                    raised: None,
                    fact: format!("You approved {title}, revision {revision}"),
                    commit: None,
                });
            }
        }
    }
    seen.extend(crate::gate_merges::merges_seen(plan, &since, held, handed));
    // Kept only for his own Approve of an item asking for it, so nothing else here can close the gate.
    for one in approvals.iter().filter(|one| one.at >= since) {
        seen.push(Seen {
            gate: PlanGate::YouApproved,
            source: format!("approval:{}@{}", one.item_id, one.at),
            group: None,
            at: one.at.clone(),
            raised: one.raised_at.clone(),
            fact: format!("You approved \"{}\"", one.text),
            commit: None,
        });
    }
    // The Jobs a group's `jobs_ended` gate reads: those started after the group opened, for it or, where the
    // group is not handed to a Job of its own, for none. **One handed to another group is that group's**, and a
    // group with no Job started has nothing that ended: the last of its Jobs to finish is the fact.
    for group in plan.groups.iter().filter(|group| group.gate.as_deref() == Some(PlanGate::JobsEnded.word())) {
        let opened = group_opened(plan, group).unwrap_or(&since).max(since.as_str());
        let mine: Vec<&Started> = started
            .iter()
            .filter(|one| one.since.as_str() >= opened && one.group.as_deref().map_or(!group.own_job, |handed| handed == group.id))
            .collect();
        if let Some(at) = last_done(&mine) {
            let mut names: Vec<&str> = mine.iter().map(|one| one.name.as_str()).collect();
            names.sort_unstable();
            let fact = match names.join(", ") {
                named if named.len() <= 80 => format!("Every Job it started has ended: {named}"),
                _ => "Every Job it started has ended".to_string(),
            };
            let source = format!("jobs:{}:{}@{at}", group.id, mine.len());
            seen.push(Seen { gate: PlanGate::JobsEnded, source, group: Some(group.id.clone()), at: at.to_string(), raised: None, fact, commit: None });
        }
    }
    seen
}

/// The gates `seen` closes now, that `kept` has not. The plan's approval closes each group gated on it
/// for the version that asked; a walk shown for a group closes that group's walk gate, again when it
/// was approved after the newest close; a merge closes the gate of the group it is tied to; any other
/// fact, oldest first, closes the first open gate of its kind in plan order, and a fact a row already
/// names closes nothing more.
pub fn closing(plan: &KeptPlan, kept: &[KeptGate], seen: &[Seen]) -> Vec<KeptGate> {
    let mut closed: Vec<KeptGate> = Vec::new();
    let is_closed = |closed: &[KeptGate], group: &str, gate: &str| {
        kept.iter().chain(closed).any(|one| one.closes(group, gate, plan.asked_version))
    };
    let mut facts: Vec<&Seen> = seen.iter().collect();
    facts.sort_by(|a, b| a.at.cmp(&b.at));
    for fact in facts {
        let word = fact.gate.word();
        let row = |closed: &[KeptGate], group: &str| KeptGate {
            group_id: group.to_string(),
            gate: word.to_string(),
            version: KeptGate::next_version(&kept.iter().chain(closed).cloned().collect::<Vec<_>>(), group, word, plan.asked_version),
            closed_at: fact.at.clone(),
            fact: fact.fact.clone(),
            source: fact.source.clone(),
            commit: fact.commit.clone(),
            already_red: Vec::new(),
            skipped: false,
        };
        let gated = plan.groups.iter().filter(|group| group.gate.as_deref() == Some(word));
        if fact.gate == PlanGate::PlanApproved {
            for group in gated {
                if !is_closed(&closed, &group.id, word) {
                    closed.push(row(&closed, &group.id));
                }
            }
            continue;
        }
        if let (PlanGate::WalkApproved, Some(group)) = (fact.gate, &fact.group) {
            // A walk shown for the group: its approval closes the group's gate again when it came after
            // the newest close, and a skip is his word and ends the matter.
            let named = plan.groups.iter().any(|one| one.id == *group && one.gate.as_deref() == Some(word));
            let stands = kept
                .iter()
                .chain(&closed)
                .any(|one| one.group_id == *group && one.gate == word && (one.skipped || one.closed_at >= fact.at));
            if named && !stands {
                closed.push(row(&closed, group));
            }
            continue;
        }
        // The Jobs of one group ended: that group's gate, and no other.
        if let (PlanGate::JobsEnded, Some(group)) = (fact.gate, &fact.group) {
            let named = plan.groups.iter().any(|one| one.id == *group && one.gate.as_deref() == Some(word));
            if named && !is_closed(&closed, group, word) {
                closed.push(row(&closed, group));
            }
            continue;
        }
        // A merge tied to a group closes that group's gate; one tied to none closes nothing. One pull
        // request may land several groups, so a merge is kept once per group, not once per source.
        if fact.gate == PlanGate::Merged {
            if let Some(group) = fact.group.as_deref().filter(|group| plan.groups.iter().any(|one| one.id == *group && one.gate.as_deref() == Some(word))) {
                if !is_closed(&closed, group, word) {
                    closed.push(row(&closed, group));
                }
            }
            continue;
        }
        if kept.iter().chain(&closed).any(|one| one.gate == word && one.source == fact.source) {
            continue;
        }
        // **A fact from before a group's gate opened closes none of it**: that gate was not open when the fact
        // was given, so an old Keep never closes a new preview group (armada-4oty), nor an old walk of no group a
        // walk group (armada-apxf). **Nor does one about work raised before it opened** (armada-u25a): his Looks
        // good on a card the Job raised earlier is about that card, however late he gave it.
        let added_since = |group: &store::KeptPlanGroup| {
            group_opened(plan, group).is_some_and(|opened| fact.at.as_str() < opened || fact.raised.as_deref().is_some_and(|raised| raised < opened))
        };
        if let Some(group) = gated.into_iter().find(|group| !is_closed(&closed, &group.id, word) && !added_since(group)) {
            closed.push(row(&closed, &group.id));
        }
    }
    closed
}

/// Whether the plan on the row has a gate this keeper closes that is still open.
fn waits_on_a_gate(record: &SessionRecord) -> bool {
    record.plan.as_ref().is_some_and(|plan| {
        plan.groups.iter().any(|group| !matches!(group.gate, PlanGate::None | PlanGate::ChecksGreen) && group.gate_closed.is_none())
    })
}

/// What of a row a gate reads: the plan's version and approval, what the Job holds, and what waits on
/// the person, which a walk's Approve settles.
fn look_of(record: &SessionRecord) -> u64 {
    let mut hash = DefaultHasher::new();
    if let Some(plan) = &record.plan {
        (plan.version, plan.approved).hash(&mut hash);
        // A gate that opened again is a change of look, though nothing else moved.
        plan.groups.iter().map(|group| group.gate_closed.is_some()).collect::<Vec<_>>().hash(&mut hash);
        // A merge waits on its group's last task, so a task done is a change of look.
        let done = |task: &ipc::SessionPlanTask| matches!(task.state, ipc::PlanTaskState::Done | ipc::PlanTaskState::HandedIn);
        plan.groups.iter().flat_map(|group| &group.tasks).map(done).collect::<Vec<_>>().hash(&mut hash);
    }
    for one in &record.attachments {
        (&one.kind, &one.target, one.state == ipc::AttachmentState::Standing, &one.detail).hash(&mut hash);
    }
    for item in &record.waiting_for {
        item.id.hash(&mut hash);
    }
    hash.finish()
}

/// Start keeping the gates of Jobs that name any. Production starts it beside the rules' tap, and a test
/// calls [`Fleet::gates_kept`] itself.
pub fn keep_the_gates(fleet: Arc<Fleet>) -> JoinHandle<()> {
    // A Job heard again while its sweep is owed is swept once. The flag says it is owed a redraw too: a Job it
    // started ended or merged, which its `jobs_ended` step reads when its row is built, gate or no gate.
    let owed: Arc<Mutex<HashMap<String, bool>>> = Arc::default();
    let woken = Arc::new(Notify::new());
    let (tell, mut heard) = mpsc::unbounded_channel::<(String, bool)>();
    let last: Mutex<HashMap<String, u64>> = Mutex::new(HashMap::new());
    fleet.events().tap(move |event| {
        let Event::SessionChanged(record) = event else { return };
        // A Job that ended or merged is news to the one that started it: its `jobs_ended` gate reads it,
        // and nothing on the parent's own row moved.
        if let Some(parent) = crate::lifecycles::taking_on::started_by(&record.attachments) {
            let done = record.state == ipc::SessionState::Ended || crate::lifecycles::taking_on::landed(&record.attachments);
            let key = format!("child:{}", record.id.as_str());
            // Its pull requests too: a group handed to it closes on its last merge, not its first.
            let mut hash = DefaultHasher::new();
            done.hash(&mut hash);
            for one in record.attachments.iter().filter(|one| one.kind == "pr") {
                (&one.target, one.state == ipc::AttachmentState::Standing, one.detail.get("state")).hash(&mut hash);
            }
            let look = hash.finish();
            let changed = last.lock().map(|mut held| held.insert(key, look) != Some(look)).unwrap_or(true);
            if done && changed {
                let _ = tell.send((parent.to_string(), true));
            }
        }
        if !waits_on_a_gate(record) {
            return;
        }
        let look = look_of(record);
        let id = record.id.as_str().to_string();
        let changed = last.lock().map(|mut held| held.insert(id.clone(), look) != Some(look)).unwrap_or(true);
        if changed {
            let _ = tell.send((id, false));
        }
    });
    let queued = Arc::clone(&owed);
    let wake = Arc::clone(&woken);
    tokio::spawn(async move {
        while let Some((id, redraw)) = heard.recv().await {
            if let Ok(mut owed) = queued.lock() {
                *owed.entry(id).or_default() |= redraw;
            }
            wake.notify_one();
        }
    });
    // A push of a Job whose `checks_green` gate is open queues its Checks, which run behind every Check.
    let pushes = Arc::clone(&fleet);
    tokio::spawn(async move {
        loop {
            pushes.gate_runs().woken().await;
            pushes.gate_checks_started();
        }
    });
    // A push where the Check bay is on queues a car, which runs behind every Check.
    let cars = Arc::clone(&fleet);
    tokio::spawn(async move {
        loop {
            cars.check_bay().woken().await;
            cars.check_bay_started();
        }
    });
    // A car boarding the train queues its tests in the lane, which runs behind every Check.
    let lane = Arc::clone(&fleet);
    tokio::spawn(async move {
        loop {
            lane.previewing().lane.woken().await;
            lane.train_lane_started();
        }
    });
    tokio::spawn(async move {
        loop {
            woken.notified().await;
            let due: Vec<(String, bool)> = owed.lock().map(|mut owed| owed.drain().collect()).unwrap_or_default();
            for (id, redraw) in due {
                if fleet.gates_kept(&id).await.is_empty() && redraw {
                    let _ = fleet.published_hosted(&id).await;
                }
            }
        }
    })
}

impl Fleet {
    /// Keep every gate of the Job whose fact Fleet now sees, and draw the Job again where one closed.
    /// Answers the gates it closed.
    pub async fn gates_kept(self: &Arc<Self>, id: &str) -> Vec<KeptGate> {
        let closed = {
            let mut store = self.store().lock().await;
            let Ok(Some(plan)) = store.session_plan(id) else { return Vec::new() };
            if !plan.groups.iter().any(|group| group.closed.is_none() && group.gate.is_some()) {
                return Vec::new();
            }
            let rows: Vec<SessionRow> = store
                .session_rows(id)
                .unwrap_or_default()
                .iter()
                .filter_map(|body| ipc::decode::<SessionRow>("a job row", body.as_bytes()).ok())
                .collect();
            let held = crate::session_host::replacing::held_healed(&store, id).unwrap_or_default();
            let dismissed = store.dismissed_waiting(id).unwrap_or_default();
            let kept = store.session_gates(id).unwrap_or_default();
            let started = if plan.groups.iter().any(|group| group.gate.as_deref() == Some(PlanGate::JobsEnded.word())) {
                started_of(&store, &held)
            } else {
                Vec::new()
            };
            let handed = if plan.groups.iter().any(|group| group.own_job && group.gate.as_deref() == Some(PlanGate::Merged.word())) {
                crate::gate_merges::handed_pulls(&store, &held)
            } else {
                Vec::new()
            };
            let approvals = store.waiting_approvals(id).unwrap_or_default();
            let closing = closing(&plan, &kept, &facts_seen(&plan, &rows, &held, &handed, &dismissed, &started, &approvals));
            closing.into_iter().filter(|gate| store.close_session_gate(id, gate).unwrap_or(false)).collect::<Vec<_>>()
        };
        if !closed.is_empty() {
            let _ = self.published_hosted(id).await;
            self.gates_closed(id, &closed).await;
        }
        closed
    }
}

