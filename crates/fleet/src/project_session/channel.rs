//! A project's first mate holds its Jobs' asks first: **one channel**, so a Job's question, walk, preview or draft goes to
//! it and not to the person, and what it drops comes to him by itself once [`HOLD`](crate::started_jobs::HOLD) has gone.
//! `SessionRecord::with_first_mate`, split in the ledger by `started_jobs::first_mate_first`.
//!
//! The first mate is told of each item once (`told`), settles it with `command_started_sessions` or passes it up, and a
//! lapse reaches the person without a write: the tick publishes the Job's row when an item crosses the hold (`lapsed`).
//! `.armada/documents/first-mate.html`, *What goes first*.

use std::sync::Arc;

use core_model::Timestamp;
use ipc::{SessionRecord, WaitingItem, WaitingSource};
use store::{Store, WriteError};

use crate::daemon::Fleet;
use crate::started_jobs::Child;

/// The event an item the first mate passed up to the person is kept under, keyed by the item's id: it stays his. Apart from
/// `linked_following::PASSED_UP`, so what a parent passed up still reaches the first mate.
pub const PASSED_UP: &str = "first_mate_passed_up";
/// The event an item is kept under once the first mate is told of it, keyed by the item's id. **Its time is the item's
/// `since`**, which is when the hold on it lapses, less [`HOLD`](crate::started_jobs::HOLD).
const ASKED: &str = "first_mate_asked";
/// The event an item is kept under once its lapse was published.
const LAPSED: &str = "first_mate_lapsed";

/// The session of `project`'s first mate, where it runs: its contract is on and its session is live and not paused.
pub fn running_in(store: &Store, project: &str) -> Result<Option<String>, WriteError> {
    if !store.first_mates_on()?.iter().any(|on| on == project) {
        return Ok(None);
    }
    Ok(store.live_operator_hosting_of(project)?.filter(|hosting| hosting.paused_at.is_none()).map(|hosting| hosting.session_id))
}

/// Whether the first mate can settle `item` with `answer` or `approve`: a question, a lapsed one or a plan.
fn settles(item: &WaitingItem) -> bool {
    matches!(item.source, WaitingSource::AskCard | WaitingSource::Agent | WaitingSource::LapsedAsk | WaitingSource::Plan)
}

/// What the first mate's agent is sent of an item held for it.
fn ask_said(title: &str, job: &str, item: &WaitingItem) -> String {
    let hold = crate::started_jobs::HOLD.as_secs() / 60;
    let lapse = format!("If you do nothing it goes to him by itself after {hold} minutes.");
    let text = item.text.trim();
    let id = &item.id;
    match settles(item) {
        true => format!(
            "Job \"{title}\" ({job}) asks you first: \"{text}\" (item {id}). The person does not see it. \
             If your contract or the Job's brief settles it, answer it with command_started_jobs, act `answer`, or `approve` for an approval or a plan, \
             naming this Job and this item. If it is his to decide, act `pass_up`: the same item waits on him on that Job's row. {lapse} \
             Do not write to the person about it."
        ),
        false => format!(
            "Job \"{title}\" ({job}) raised \"{text}\" (item {id}), and it is held for you first. The person does not see it. \
             To bring it to him now, act `pass_up` with command_started_jobs, naming this Job and this item. {lapse}"
        ),
    }
}

impl Fleet {
    /// A Job's row moved: the first mate of its project is told of each item it holds for it, once for each, so a Job
    /// that asks is not nagged about. **Nobody is told where no first mate runs**, and the item is then the person's.
    pub async fn first_mate_told(self: &Arc<Self>, record: &SessionRecord) {
        if record.with_first_mate.is_empty() || record.state == ipc::SessionState::Ended {
            return;
        }
        let job = record.id.as_str().to_string();
        let title = record.title.clone().unwrap_or_else(|| job.clone());
        let mate = {
            let store = self.store().lock().await;
            let Some(project) = crate::job_tracking::job_project(&store, &job) else { return };
            match running_in(&store, &project) {
                Ok(Some(mate)) => mate,
                _ => return,
            }
        };
        // What the Job above passed up is held from when it did, as the ledger holds it.
        let passed = self.store().lock().await.linked_told_times(&job, crate::linked_following::PASSED_UP).unwrap_or_default();
        for item in &record.with_first_mate {
            let at = Timestamp::from_rfc3339(crate::started_jobs::held_for_first_mate_since(item, &passed));
            let first = self.store().lock().await.keep_linked_told(&job, ASKED, &item.id, &at).unwrap_or(false);
            if first {
                let _ = self.told_of_a_linked_ask(&mate, &ask_said(&title, &job, item)).await;
            }
        }
    }

    /// He wrote `words` to Job `lead` himself: where it is a lead and its project's first mate runs, the first mate is told
    /// them. **Neither wins where his words to the two disagree** (the owner, 3 Dec 2026): the first mate brings him the
    /// clash as an item.
    pub async fn lead_words_told(self: &Arc<Self>, lead: &str, words: &str) {
        let words = words.trim();
        if words.is_empty() {
            return;
        }
        let led = self.store().lock().await.sub_project_orchestrated_by(lead).ok().flatten();
        let Some(led) = led else { return };
        let Some(project) = self.project_of_job(lead).await else { return };
        let Some(mate) = self.first_mate_to_wake(&project).await else { return };
        let title = self.store().lock().await.session(lead).ok().flatten().and_then(|one| one.title).unwrap_or_else(|| lead.to_string());
        let said = format!(
            "He wrote to the lead \"{title}\" ({lead}) of \"{}\" himself:\n\n{words}\n\n\
             Where this disagrees with what he told you about that work, neither stands: act on neither part, tell the lead with \
             tell_session to hold it, and bring him the clash as one item of your own with both, his words to you and to the lead. \
             Otherwise nothing is yours to do.",
            led.goal
        );
        let _ = self.told_the_first_mate(&mate, &said).await;
    }

    /// Once a tick: each Job whose item the first mate was told of and that has been held [`HOLD`](crate::started_jobs::HOLD)
    /// since is published once for it, so its row is drawn again with the item his. **Nothing is written to the Job.**
    pub async fn first_mate_holds_lapsed(self: &Arc<Self>) {
        let Some(now) = self.now().epoch_millis() else { return };
        let told = self.store().lock().await.linked_told_not_followed(ASKED, LAPSED).unwrap_or_default();
        let mut jobs: Vec<String> = Vec::new();
        for (job, key, since) in told {
            // A time nothing can read lapses at once, as the ledger takes it.
            if crate::started_jobs::lapses_at(&since).is_some_and(|lapses| lapses > now) {
                continue;
            }
            let kept = self.store().lock().await.keep_linked_told(&job, LAPSED, &key, &self.now()).unwrap_or(false);
            if kept && !jobs.contains(&job) {
                jobs.push(job);
            }
        }
        for job in jobs {
            let _ = self.published_hosted(&job).await;
        }
    }

    /// The Jobs a first mate of `project` reaches beyond the ones it started: every live Job of the project but its own
    /// session, each as [`Fleet::child_read`] reads it with the Job that started it, none where a person did.
    pub(crate) async fn project_jobs(&self, project: &str, mate: &str) -> Result<Vec<(Child, String)>, api::Refusal> {
        let store = self.store().lock().await;
        let hostings = store.live_hostings_of_project(project).map_err(|why| self.ledger_fault(why))?;
        let mut jobs = Vec::with_capacity(hostings.len());
        for hosting in hostings.into_iter().filter(|hosting| hosting.session_id != mate) {
            let held = crate::session_host::replacing::held_healed(&store, &hosting.session_id).map_err(|why| self.ledger_fault(why))?;
            let by = held.iter().find(|one| one.kind == crate::started_jobs::STARTED_BY).map(|one| one.target.clone()).unwrap_or_default();
            if let Some(child) = self.child_read(&store, hosting.session_id)? {
                jobs.push((child, by));
            }
        }
        Ok(jobs)
    }

    /// How a Job is named where the one that answered it is told: the Job above it, or the first mate of its project.
    pub(crate) fn answerer_said(&self, answerer: &str) -> &'static str {
        match self.session_is_the_operator(answerer) {
            true => "which is the first mate of this job's project",
            false => "which is above this job",
        }
    }
}
