//! A live Job that waits on another Job: it pauses when its turn ends, and Fleet resumes it when the
//! condition holds. `docs/concepts/session/pausing-a-job.md`, *A wait on another Job*.
//!
//! **The pause is the wait's only while it is the one the wait made**, as a snooze's is: the row keeps
//! the pause marker it set, and Fleet resumes only a Job whose marker is still that one. A Job the
//! person paused stays paused for his Resume, and his Resume drops the wait ([`Fleet::session_resumed`]).
//!
//! **The condition is read as a start-after wait's** ([`crate::after_following::judged`]), on the same
//! events, so nothing here trusts the agent. A wait that would close a loop of waits is refused, and so
//! is one set while a walk of the Job is open. A walk opened later holds the pause until it ends.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use api::{Caller, Refusal};
use ipc::{
    ClearWait, LiveWait, LiveWaitStanding, PauseSession, ResumeSession, SessionLink, SessionRecord, StartAfter, StartBase,
    StartCondition, WaitBy, WaitOnJob, WaitPull, WireError,
};
use store::{KeptLiveWait, KeptWait};

use super::address_of;
use super::after::{condition_kept, condition_of, pull_of, WAIT_OVER};
// The codes `pause_session` and a start-after wait already give: an ended or terminal Job, and a condition that is over.
use super::pausing::SESSION_NOT_PAUSABLE;
use crate::after_following::{judged, Verdict};
use crate::daemon::Fleet;

/// The Job waited on already waits on the waiting Job, through any chain of waits. A 409.
const WAIT_LOOP: &str = "fleet.wait_loop";
/// A walk of the waiting Job is open. A 409.
const WAIT_WALKED: &str = "fleet.wait_walked";

/// The words a live wait's condition reads as, after `until`: `Fix login redirect merges`.
/// Who set a wait the project's first mate set, as the store keeps it.
const FIRST_MATE: &str = "first_mate";

pub fn until_said(condition: &StartCondition, on: &str, pull: Option<&WaitPull>, part: Option<&str>) -> String {
    match condition {
        StartCondition::Ends => format!("{on} ends"),
        StartCondition::PrPushed => format!("{on} pushes a pull request"),
        StartCondition::PrLands => match pull {
            Some(pull) => format!("#{} of {on} merges", pull.number),
            None => format!("{on} merges"),
        },
        StartCondition::GroupDone { group } => format!("{on} finishes {}", part.unwrap_or(group)),
        StartCondition::TaskDone { task } => format!("{on} finishes {}", part.unwrap_or(task)),
    }
}

/// Where a live wait stands, read off the Job's pause: the wait's own, the person's, held for a walk, or due.
pub fn standing_of(wait: &KeptLiveWait, paused_at: Option<&str>) -> LiveWaitStanding {
    match paused_at {
        Some(now) if wait.paused_at.as_deref() == Some(now) => LiveWaitStanding::Paused,
        Some(_) => LiveWaitStanding::PausedByYou,
        None if wait.held_for_walk => LiveWaitStanding::HeldForWalk,
        None => LiveWaitStanding::Due,
    }
}

/// The wait as the record carries it. Pure: `on_title` and `part_title` are read by the caller.
pub fn live_wait_wire(wait: &KeptLiveWait, on_title: Option<String>, part_title: Option<String>, paused_at: Option<&str>) -> LiveWait {
    let as_wait = as_start_wait(wait);
    let condition = condition_of(&as_wait);
    let pull = pull_of(&as_wait);
    let title = on_title.unwrap_or_else(|| wait.on_session.clone());
    let standing = standing_of(wait, paused_at);
    let until = until_said(&condition, &title, pull.as_ref(), part_title.as_deref());
    let said = match standing {
        LiveWaitStanding::Due => format!("Pauses when this turn ends, until {until}"),
        LiveWaitStanding::HeldForWalk => format!("Pauses after your walk, until {until}"),
        LiveWaitStanding::Paused => format!("Paused until {until}"),
        LiveWaitStanding::PausedByYou => format!("Paused by you. Waits until {until}"),
    };
    LiveWait {
        on: SessionLink { id: ipc::SessionId::carried(&wait.on_session), title },
        condition,
        pull,
        part_title,
        // The first mate is an agent, so its wait reads as one.
        by: if matches!(wait.by.as_str(), "agent" | FIRST_MATE) { WaitBy::Agent } else { WaitBy::You },
        standing,
        said,
    }
}

/// A live wait in the shape a start-after wait is judged in.
fn as_start_wait(wait: &KeptLiveWait) -> KeptWait {
    KeptWait {
        session_id: wait.session_id.clone(),
        on_session: wait.on_session.clone(),
        condition: wait.condition.clone(),
        part: wait.part.clone(),
        base: "main".into(),
        needs: String::new(),
        brief: String::new(),
        held: false,
        told: true,
        by: wait.by.clone(),
        pull_number: wait.pull_number.clone(),
        pull_branch: wait.pull_branch.clone(),
        created_at: wait.created_at.clone(),
        started_at: None,
        slot: 0,
    }
}

/// The chain of waits from `from` that reaches `to`, if one does, `from` first and `to` last. `edges` is each
/// waiting Job and the Jobs it waits on. Pure.
pub fn loop_through(edges: &HashMap<String, Vec<String>>, from: &str, to: &str) -> Option<Vec<String>> {
    let mut seen: HashSet<&str> = HashSet::new();
    let mut path: Vec<String> = vec![from.to_string()];
    fn walk<'a>(edges: &'a HashMap<String, Vec<String>>, at: &'a str, to: &str, seen: &mut HashSet<&'a str>, path: &mut Vec<String>) -> bool {
        if at == to {
            return true;
        }
        if !seen.insert(at) {
            return false;
        }
        for next in edges.get(at).into_iter().flatten() {
            path.push(next.clone());
            if walk(edges, next, to, seen, path) {
                return true;
            }
            path.pop();
        }
        false
    }
    walk(edges, from, to, &mut seen, &mut path).then_some(path)
}

impl Fleet {
    fn wait_conflict(&self, code: &'static str, said: String) -> Refusal {
        Refusal::IllegalMove(WireError::raised(code, said, self.run_id()))
    }

    /// The Job an address or an id names: the live one where several share a prefix.
    pub(crate) async fn job_addressed(&self, named: &str) -> String {
        let named = named.trim();
        let Some(prefix) = named.strip_prefix("s-") else {
            return named.to_string();
        };
        let store = self.store().lock().await;
        let mut found: Vec<store::KeptSession> =
            store.sessions_beginning(prefix).unwrap_or_default().into_iter().filter(|one| address_of(&one.id) == named).collect();
        found.sort_by_key(|one| one.state == store::SessionState::Ended);
        found.into_iter().next().map(|one| one.id).unwrap_or_else(|| named.to_string())
    }

    /// Every wait there is, live and start-after, as each waiting Job and the Jobs it waits on. `leaving` is a
    /// Job whose own live wait is about to be replaced, and is left out.
    async fn wait_edges(&self, leaving: &str) -> HashMap<String, Vec<String>> {
        let store = self.store().lock().await;
        let mut edges: HashMap<String, Vec<String>> = HashMap::new();
        for wait in store.live_waits().unwrap_or_default().into_iter().filter(|one| one.session_id != leaving) {
            edges.entry(wait.session_id).or_default().push(wait.on_session);
        }
        for wait in store.open_waits().unwrap_or_default() {
            edges.entry(wait.session_id).or_default().push(wait.on_session);
        }
        edges
    }

    async fn title_of_job(&self, id: &str) -> String {
        self.store().lock().await.session(id).ok().flatten().and_then(|one| one.title).unwrap_or_else(|| id.to_string())
    }

    /// The Job waited on as Fleet observes it now, read as `wait` reads it.
    async fn live_wait_verdict(&self, wait: &KeptLiveWait) -> Option<Verdict> {
        let store = self.store().lock().await;
        let on = store.session(&wait.on_session).ok().flatten()?;
        let record = self.ledger_row(&store, &on).ok()?;
        drop(store);
        Some(judged(&as_start_wait(wait), &record))
    }

    /// The Job a wait is set on or cleared for: as [`Self::waiting_session`] reads it, except that **a project's first
    /// mate names the Job**, never itself, and the door holds that Job to its own project (`project_session`'s gate).
    fn wait_target(&self, caller: Option<Caller>, named: Option<&ipc::SessionId>) -> Result<String, Refusal> {
        match caller.as_ref().and_then(|caller| self.session_holding(caller)) {
            Some(own) if self.session_is_the_operator(&own) => self.waiting_session(None, named),
            _ => self.waiting_session(caller, named),
        }
    }

    /// `wait_on_job`. **Refused, nothing changes.** A Job between turns is paused at once; one mid-turn
    /// pauses where its turn ends.
    pub async fn job_wait_set(self: &Arc<Self>, caller: Option<Caller>, asked: WaitOnJob) -> Result<SessionRecord, Refusal> {
        let by = match caller.as_ref().and_then(|caller| self.session_holding(caller)) {
            Some(own) if self.session_is_the_operator(&own) => FIRST_MATE,
            Some(_) => "agent",
            None => "you",
        };
        let id = self.wait_target(caller, asked.session_id.as_ref())?;
        if self.terminal_session(&id).await?.is_some() {
            return Err(self.wait_conflict(SESSION_NOT_PAUSABLE, format!("job {id} runs in a terminal, and only a hosted job waits on another")));
        }
        let (session, hosting) = self.session_and_hosting(&id).await?;
        if session.state == store::SessionState::Ended {
            return Err(self.wait_conflict(SESSION_NOT_PAUSABLE, format!("job {id} has ended")));
        }
        let named = self.job_addressed(&asked.on).await;
        let after = StartAfter { session: ipc::SessionId::carried(&named), condition: asked.condition.clone(), base: StartBase::Main, needs: String::new() };
        let on_session = self.after_known(&id, &after).await?;
        let on = on_session.id.clone();
        let on_title = on_session.title.clone().unwrap_or_else(|| on.clone());
        if on_session.state == store::SessionState::Ended {
            return Err(self.wait_conflict(WAIT_OVER, format!("{on_title} has ended, so there is nothing to wait for")));
        }
        if let Some(chain) = loop_through(&self.wait_edges(&id).await, &on, &id) {
            let mut titles = Vec::with_capacity(chain.len());
            for one in &chain {
                titles.push(self.title_of_job(one).await);
            }
            return Err(self.wait_conflict(WAIT_LOOP, format!("{on_title} already waits on this Job ({}), so the two would wait on each other", titles.join(" waits on "))));
        }
        if self.walk_open(&id).await.is_some() {
            return Err(self.wait_conflict(WAIT_WALKED, "A walk of this Job is open. Set the wait once the walk ends".to_string()));
        }
        let (kind, part) = condition_kept(&asked.condition);
        let wait = KeptLiveWait {
            session_id: id.clone(),
            on_session: on,
            condition: kind.to_string(),
            part,
            by: by.to_string(),
            pull_number: None,
            pull_branch: None,
            created_at: self.now().as_str().to_string(),
            paused_at: None,
            held_for_walk: false,
        };
        match self.live_wait_verdict(&wait).await {
            Some(Verdict::Met { said, .. }) => return Err(self.wait_conflict(WAIT_OVER, format!("{said} already, so there is nothing to wait for"))),
            Some(Verdict::Stranded { said, .. }) => return Err(self.wait_conflict(WAIT_OVER, format!("{said}, so the wait could never be met"))),
            _ => {}
        }
        self.store().lock().await.keep_live_wait(&wait).map_err(|why| self.ledger_fault(why))?;
        let record = self.published_hosted(&id).await?;
        // Paused by the person already: the wait stands, and his pause stays his.
        if hosting.paused_at.is_none() {
            self.live_wait_due_apart(&id);
        }
        Ok(record)
    }

    /// `clear_wait`. A Job the wait paused is resumed; one the person paused stays paused.
    pub async fn job_wait_cleared(self: &Arc<Self>, caller: Option<Caller>, asked: ClearWait) -> Result<SessionRecord, Refusal> {
        let id = self.wait_target(caller, asked.session_id.as_ref())?;
        let (wait, paused_at) = {
            let mut store = self.store().lock().await;
            let wait = store.live_wait(&id).map_err(|why| self.ledger_fault(why))?;
            let paused_at = store.hosting(&id).map_err(|why| self.ledger_fault(why))?.and_then(|one| one.paused_at);
            store.drop_live_wait(&id).map_err(|why| self.ledger_fault(why))?;
            (wait, paused_at)
        };
        if let Some(wait) = wait.filter(|wait| wait.paused_at.is_some() && wait.paused_at == paused_at) {
            let title = self.title_of_job(&wait.on_session).await;
            let note = format!("Your wait on {title} was cleared, and you were resumed. Carry on with what you were doing.");
            return self.session_resumed_telling(ResumeSession { session_id: ipc::SessionId::carried(&id) }, &note).await;
        }
        self.published_hosted(&id).await
    }

    /// The person's Resume of a Job: its wait, if it has one, is dropped, since his act outranks it.
    pub async fn live_wait_let_go(&self, id: &str) {
        let _ = self.store().lock().await.drop_live_wait(id);
    }

    /// A Job ended: its own wait goes with it.
    pub async fn live_wait_ended_with(&self, id: &str) {
        let _ = self.store().lock().await.drop_live_wait(id);
    }

    /// A walk of the Job ended: a pause it held is due again, where the turn the walk's end brings is over.
    pub async fn live_wait_walk_ended(&self, id: &str) {
        let held = {
            let mut store = self.store().lock().await;
            match store.live_wait(id).ok().flatten() {
                Some(mut wait) if wait.held_for_walk => {
                    wait.held_for_walk = false;
                    store.keep_live_wait(&wait).is_ok()
                }
                _ => false,
            }
        };
        if held {
            let _ = self.published_hosted(id).await;
        }
    }

    /// [`Self::live_wait_due`] on a task of its own, so the turn's end or the act that called it goes on.
    pub fn live_wait_due_apart(self: &Arc<Self>, id: &str) {
        let (fleet, id) = (Arc::clone(self), id.to_string());
        tokio::spawn(async move { Box::pin(fleet.live_wait_due(&id)).await });
    }

    /// Pause the Job for its wait, **where its turn is over** and nothing it started still runs: met already,
    /// the wait is dropped instead; a walk of it open holds the pause until the walk ends.
    pub async fn live_wait_due(self: &Arc<Self>, id: &str) {
        let (wait, paused) = {
            let store = self.store().lock().await;
            let Some(wait) = store.live_wait(id).ok().flatten() else { return };
            (wait, store.hosting(id).ok().flatten().is_some_and(|one| one.paused_at.is_some()))
        };
        if paused {
            return;
        }
        let between = {
            let runtime = self.hosts().of(id);
            let state = runtime.state();
            matches!(state.turn, ipc::SessionTurn::Idle)
                && state.queued == 0
                && state.unstarted.is_empty()
                && state.asked.is_none()
                && state.moving.is_none()
                && state.to_mac.is_none()
        };
        if !between || self.work_beyond_the_turn(id).await {
            return;
        }
        match self.live_wait_verdict(&wait).await {
            Some(Verdict::Met { said, .. }) => return self.live_wait_met(wait, said).await,
            Some(Verdict::Stranded { said, .. }) => return self.live_wait_stranded(wait, said).await,
            _ => {}
        }
        if self.walk_open(id).await.is_some() {
            if !wait.held_for_walk {
                let _ = self.store().lock().await.keep_live_wait(&KeptLiveWait { held_for_walk: true, ..wait });
                let _ = self.published_hosted(id).await;
            }
            return;
        }
        if let Err(why) = self.session_paused(PauseSession { session_id: ipc::SessionId::carried(id) }).await {
            self.session_warned(id, "the job was not paused for its wait", format!("{why:?}"));
            return;
        }
        let paused_at = {
            let mut store = self.store().lock().await;
            let paused_at = store.hosting(id).ok().flatten().and_then(|one| one.paused_at);
            // Dropped or replaced while the pause was made: the pause is not this wait's.
            if store.live_wait(id).ok().flatten().is_some_and(|now| now.created_at == wait.created_at) {
                let _ = store.keep_live_wait(&KeptLiveWait { paused_at: paused_at.clone(), held_for_walk: false, ..wait.clone() });
            }
            paused_at
        };
        if paused_at.is_some() {
            let title = self.title_of_job(&wait.on_session).await;
            let as_wait = as_start_wait(&wait);
            let until = until_said(&condition_of(&as_wait), &title, pull_of(&as_wait).as_ref(), None);
            self.fleet_note(id, format!("Paused until {until}. Fleet resumes it then.")).await;
        }
        let _ = self.published_hosted(id).await;
    }

    /// Read every live wait on `on` against it, as `waits_judged` reads the start-after ones. Answers how many still wait.
    pub async fn live_waits_judged(self: &Arc<Self>, on: &str) -> usize {
        let waits = self.store().lock().await.live_waits_on(on).unwrap_or_default();
        let mut remaining = 0;
        for mut wait in waits {
            let verdict = self.live_wait_verdict(&wait).await;
            let pull = match &verdict {
                Some(Verdict::Met { pull, .. } | Verdict::Stranded { pull, .. } | Verdict::Waiting { pull }) => pull.clone(),
                None => None,
            };
            match verdict {
                Some(Verdict::Met { said, .. }) => self.live_wait_met(wait, said).await,
                Some(Verdict::Stranded { said, .. }) => self.live_wait_stranded(wait, said).await,
                _ => {
                    remaining += 1;
                    if let Some(one) = pull.filter(|one| wait.pull_number.as_deref() != Some(one.number.to_string().as_str())) {
                        wait.pull_number = Some(one.number.to_string());
                        wait.pull_branch = Some(one.branch);
                        let _ = self.store().lock().await.keep_live_wait(&wait);
                        let _ = self.published_hosted(&wait.session_id).await;
                    }
                }
            }
        }
        remaining
    }

    /// Every live wait read once, as Fleet starts: a condition met while Fleet was down is met now.
    pub async fn live_waits_read_at_start(self: &Arc<Self>) -> Vec<String> {
        let waits = self.store().lock().await.live_waits().unwrap_or_default();
        let mut on: Vec<String> = Vec::new();
        for wait in waits {
            if !on.contains(&wait.on_session) {
                on.push(wait.on_session.clone());
                self.live_waits_judged(&wait.on_session).await;
            }
        }
        on
    }

    /// The condition holds: the wait is dropped, and **the Job is resumed where its pause is still the wait's**.
    /// A Job snoozed meanwhile hands the pause to its snooze, which resumes it when it wakes.
    async fn live_wait_met(self: &Arc<Self>, wait: KeptLiveWait, said: String) {
        let id = wait.session_id.clone();
        let (paused_at, snoozed) = {
            let mut store = self.store().lock().await;
            // Dropped or replaced since it was read: the wait that is there now is judged on its own.
            if !store.live_wait(&id).ok().flatten().is_some_and(|now| now.created_at == wait.created_at) {
                return;
            }
            let _ = store.drop_live_wait(&id);
            let paused_at = store.hosting(&id).ok().flatten().and_then(|one| one.paused_at);
            (paused_at, store.session_snooze(&id).ok().flatten().is_some())
        };
        let ours = wait.paused_at.is_some() && wait.paused_at == paused_at;
        if ours && snoozed {
            if let Some(at) = &paused_at {
                let _ = self.store().lock().await.keep_snooze_paused_at(&id, at);
            }
        } else if ours {
            let note = format!("You were paused until this: {said}. You have been resumed. Carry on with what you were doing.");
            if let Err(why) = self.session_resumed_telling(ResumeSession { session_id: ipc::SessionId::carried(&id) }, &note).await {
                self.session_warned(&id, "the job its wait paused was not resumed", format!("{why:?}"));
            }
            return;
        }
        let _ = self.published_hosted(&id).await;
    }

    /// The Job waited on ended with the condition unmet: the wait is dropped, the Job is left as it stands,
    /// and it is told, which wakes it as its own work failing. A pause the wait made is now the person's to lift,
    /// and a paused Job's thread says so.
    async fn live_wait_stranded(self: &Arc<Self>, wait: KeptLiveWait, said: String) {
        let id = wait.session_id.clone();
        {
            let mut store = self.store().lock().await;
            if !store.live_wait(&id).ok().flatten().is_some_and(|now| now.created_at == wait.created_at) {
                return;
            }
            let _ = store.drop_live_wait(&id);
        }
        let text = match wait.paused_at {
            Some(_) => format!("Its wait can no longer be met: {said}. It stays paused until you resume it."),
            None => format!("Its wait can no longer be met: {said}. The wait is dropped."),
        };
        self.told_of_its_failure(&id, text).await;
        let _ = self.published_hosted(&id).await;
    }

    /// A hand on: a live wait on `old` now waits on `new`, and `old`'s own wait is `new`'s.
    pub async fn live_waits_followed(self: &Arc<Self>, old: &str, new: &str) {
        let moved = {
            let mut store = self.store().lock().await;
            let mut moved: Vec<String> = Vec::new();
            for mut wait in store.live_waits_on(old).unwrap_or_default() {
                wait.on_session = new.to_string();
                if store.keep_live_wait(&wait).is_ok() {
                    moved.push(wait.session_id);
                }
            }
            if let Some(own) = store.live_wait(old).ok().flatten() {
                let _ = store.drop_live_wait(old);
                let _ = store.keep_live_wait(&KeptLiveWait { session_id: new.to_string(), paused_at: None, held_for_walk: false, ..own });
                moved.push(new.to_string());
            }
            moved
        };
        for id in moved {
            let _ = self.published_hosted(&id).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kept(paused_at: Option<&str>, held_for_walk: bool) -> KeptLiveWait {
        KeptLiveWait {
            session_id: "a".into(),
            on_session: "b".into(),
            condition: "pr_lands".into(),
            part: String::new(),
            by: "you".into(),
            pull_number: None,
            pull_branch: None,
            created_at: "2026-12-01T10:00:00Z".into(),
            paused_at: paused_at.map(Into::into),
            held_for_walk,
        }
    }

    fn edges(pairs: &[(&str, &str)]) -> HashMap<String, Vec<String>> {
        let mut edges: HashMap<String, Vec<String>> = HashMap::new();
        for (from, to) in pairs {
            edges.entry(from.to_string()).or_default().push(to.to_string());
        }
        edges
    }

    #[test]
    fn a_wait_that_would_close_a_loop_is_found_through_any_chain() {
        let waits = edges(&[("b", "c"), ("c", "a"), ("d", "a")]);
        assert_eq!(loop_through(&waits, "b", "a"), Some(vec!["b".to_string(), "c".to_string(), "a".to_string()]), "a waiting on b closes b, c, a");
        assert_eq!(loop_through(&waits, "d", "a"), Some(vec!["d".to_string(), "a".to_string()]));
        assert_eq!(loop_through(&waits, "a", "b"), None, "nothing a waits on leads to b");
        assert_eq!(loop_through(&edges(&[("x", "y"), ("y", "x")]), "x", "z"), None, "a loop that does not reach the Job is no answer");
    }

    #[test]
    fn the_pause_is_the_waits_only_while_its_marker_is_the_jobs() {
        let at = "2026-12-01T10:05:00Z";
        assert_eq!(standing_of(&kept(Some(at), false), Some(at)), LiveWaitStanding::Paused);
        assert_eq!(standing_of(&kept(None, false), Some(at)), LiveWaitStanding::PausedByYou, "the person paused it");
        assert_eq!(standing_of(&kept(Some(at), false), Some("2026-12-01T11:00:00Z")), LiveWaitStanding::PausedByYou, "resumed and paused again by him");
        assert_eq!(standing_of(&kept(None, true), None), LiveWaitStanding::HeldForWalk);
        assert_eq!(standing_of(&kept(None, false), None), LiveWaitStanding::Due);
    }

    #[test]
    fn the_record_says_what_it_waits_for_in_fleets_words() {
        let at = "2026-12-01T10:05:00Z";
        let wire = live_wait_wire(&kept(Some(at), false), Some("Fix login redirect".into()), None, Some(at));
        assert_eq!(wire.said, "Paused until Fix login redirect merges");
        assert_eq!(wire.on.title, "Fix login redirect");
        let due = live_wait_wire(&kept(None, false), Some("Fix login redirect".into()), None, None);
        assert_eq!(due.said, "Pauses when this turn ends, until Fix login redirect merges");
        let group = StartCondition::GroupDone { group: "g2".into() };
        assert_eq!(until_said(&group, "Theme", None, Some("Try")), "Theme finishes Try");
        assert_eq!(until_said(&StartCondition::PrLands, "Theme", Some(&WaitPull { number: 812, branch: String::new() }), None), "#812 of Theme merges");
    }
}
