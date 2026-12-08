//! He undoes one act of a project's first mate by its id, from the record (`record`). **Fleet reverses what it can**, and
//! where the act was an answer or a message the Job is sent his real words. An act that cannot be undone is refused with
//! why, nothing changes, and the act stays as it was. `.armada/documents/first-mate.html`, *The record*.

use std::sync::Arc;

use api::Refusal;
use ipc::{ClearWait, CloseSession, FirstMateAct, FirstMateUndoFromMac, PauseSession, ResumeSession, SessionId, SetHold, StartOutcome, UndoChoice, UndoFirstMateAct, WireError};
use store::KeptFirstMateAct;

use super::record::{act_of, kind_of, DONE};
use crate::daemon::Fleet;
use crate::other_macs::{MAC_UNREACHABLE, MAC_UNREADABLE};

/// The refusal for an id the project keeps no act of.
pub const NO_SUCH_ACT: &str = "fleet.no_such_first_mate_act";

/// The refusal for an act that cannot be undone, or no longer can.
pub const NOT_UNDONE: &str = "fleet.first_mate_act_not_undone";

impl Fleet {
    fn act_not_undone(&self, said: impl Into<String>) -> Refusal {
        Refusal::Unacceptable(WireError::raised(NOT_UNDONE, said, self.run_id()))
    }

    /// `undo_first_mate_act`: the act reversed, then marked undone. **Refused, nothing changes**, for an act already
    /// undone, one that was refused, one that cannot be undone, and one whose Job has moved on.
    pub async fn first_mate_act_reversed(self: &Arc<Self>, project: String, act: String, undo: UndoFirstMateAct) -> Result<FirstMateAct, Refusal> {
        if !self.project_own(&project) {
            if let Some(mac) = self.copy_of_project(Some(&project)).await? {
                return self.undo_sent_to_mac(&mac, FirstMateUndoFromMac { project, act, undo }).await;
            }
        }
        let project = self.operator_project_known(&project).await?;
        let kept = self.store().lock().await.first_mate_act(&act).map_err(|why| self.ledger_fault(why))?;
        let Some(kept) = kept.filter(|one| one.project == project) else {
            return Err(Refusal::NotFound(WireError::raised(NO_SUCH_ACT, format!("project {project} keeps no act {act}"), self.run_id())));
        };
        if kept.undone_at.is_some() {
            return Err(self.act_not_undone(format!("act {act} was already undone")));
        }
        if kept.outcome != DONE {
            return Err(self.act_not_undone(format!("act {act} was refused, so nothing was done to undo")));
        }
        self.first_mate_act_reverse(&kept, &undo).await?;
        let at = self.now().as_str().to_string();
        let mut store = self.store().lock().await;
        store.first_mate_act_undone(&act, &at).map_err(|why| self.ledger_fault(why))?;
        let marked = store.first_mate_act(&act).map_err(|why| self.ledger_fault(why))?.unwrap_or(KeptFirstMateAct { undone_at: Some(at), ..kept });
        Ok(act_of(marked))
    }

    /// An Undo on his other Mac's Record, run there. **Sent at once and never queued**, since an Undo replayed later
    /// could reverse what he built on since: where that Mac cannot be reached, it is refused naming the Mac.
    async fn undo_sent_to_mac(&self, mac: &str, sent: FirstMateUndoFromMac) -> Result<FirstMateAct, Refusal> {
        let body = self.encoded(&sent)?.into_bytes();
        let answered = match self.phone_switch() {
            Ok(switch) => switch.send_other_mac(mac, "/other_mac/first_mate_undo", body).await.ok(),
            Err(_) => None,
        };
        let (status, bytes) = match answered {
            Some((status, bytes)) if status != 502 && status != 503 => (status, bytes),
            _ => {
                let name = self.store().lock().await.paired_mac(mac).ok().flatten().map_or_else(|| format!("Mac {mac}"), |row| row.name);
                return Err(Refusal::Fault(WireError::raised(MAC_UNREACHABLE, format!("{name} can't be reached, so nothing was undone."), self.run_id())));
            }
        };
        if (200..300).contains(&status) {
            return ipc::decode("an act undone on another Mac", &bytes)
                .map_err(|why| Refusal::Fault(WireError::raised(MAC_UNREADABLE, format!("Mac {mac} sent an act this build cannot read: {why}"), self.run_id())));
        }
        Err(self.refusal_passed_on(mac, status, &bytes))
    }

    /// What reverses `kept`, done.
    async fn first_mate_act_reverse(self: &Arc<Self>, kept: &KeptFirstMateAct, undo: &UndoFirstMateAct) -> Result<(), Refusal> {
        let job = || kept.job.clone().ok_or_else(|| self.act_not_undone("the act named no Job"));
        let his_answer = || undo.answer.as_deref().map(str::trim).filter(|answer| !answer.is_empty());
        match (kept.operation.as_str(), kept.detail.as_deref()) {
            ("pause_session", _) | ("command_started_sessions", Some("pause")) => self.undo_pause(job()?).await,
            ("wait_on_job", _) => self.undo_wait(job()?).await,
            ("set_hold", _) => self.undo_set_hold(&kept.project, kept.detail.as_deref(), &kept.words).await,
            ("lift_hold", _) => self.undo_lift_hold(&kept.project, kept.detail.as_deref()).await,
            ("tell_session", _) => {
                let mut said = format!("He undid the first mate's message to you: {}. Set it aside.", kept.words.trim());
                if let Some(answer) = his_answer() {
                    said.push_str(&format!("\n\nHis words: {answer}"));
                }
                self.undo_told(&job()?, &said).await
            }
            ("command_started_sessions", Some("answer" | "approve")) => {
                let Some(answer) = his_answer() else {
                    return Err(self.act_not_undone("the first mate answered for him: pass `answer`, his real answer, to send the Job"));
                };
                let said = format!("The first mate answered for him. His real answer: {answer}. Reverse what you did on the first mate's answer.");
                self.undo_told(&job()?, &said).await
            }
            ("start_another_session", _) => {
                let job = job()?;
                let Some(choice) = undo.choice else {
                    return Err(self.act_not_undone("a Job the first mate started needs a choice: `end` it, `keep` its work and stop it, or `let_go` of it"));
                };
                self.undo_start(&job, choice).await
            }
            ("settle_start", Some(kind @ ("folded" | "dropped" | "queued"))) => self.undo_settle(kept, kind).await,
            ("settle_start", Some(kind)) => Err(self.act_not_undone(format!("a `{kind}` settle_start can't be undone"))),
            (other, _) => Err(self.act_not_undone(format!("`{other}` can't be undone"))),
        }
    }

    /// The pause resumed, where it is still the first mate's own.
    async fn undo_pause(self: &Arc<Self>, job: String) -> Result<(), Refusal> {
        match self.first_mate_resumed(ResumeSession { session_id: SessionId::carried(&job) }).await {
            Ok(_) => Ok(()),
            Err(Refusal::IllegalMove(_)) => Err(self.act_not_undone(format!("job {job} is no longer paused by that pause"))),
            Err(other) => Err(other),
        }
    }

    /// The first mate's wait on a Job cleared, where the Job still has it.
    async fn undo_wait(self: &Arc<Self>, job: String) -> Result<(), Refusal> {
        let wait = self.store().lock().await.live_wait(&job).map_err(|why| self.ledger_fault(why))?;
        if !wait.is_some_and(|wait| wait.by == "first_mate") {
            return Err(self.act_not_undone(format!("job {job} no longer has the wait the first mate set")));
        }
        self.job_wait_cleared(None, ClearWait { session_id: Some(SessionId::carried(&job)) }).await.map(|_| ())
    }

    /// The hold the first mate set lifted, and the project's running Jobs told.
    async fn undo_set_hold(self: &Arc<Self>, project: &str, hold: Option<&str>, rule: &str) -> Result<(), Refusal> {
        let Some(hold) = hold else {
            return Err(self.act_not_undone("the hold it set was not kept"));
        };
        match self.hold_lifted(project.to_string(), hold.to_string()).await {
            Ok(_) => {
                self.hold_news_told(project, rule, false).await;
                Ok(())
            }
            Err(Refusal::NotFound(_)) => Err(self.act_not_undone("that hold is already lifted")),
            Err(other) => Err(other),
        }
    }

    /// The hold the first mate lifted set again, as his, and the project's running Jobs told.
    async fn undo_lift_hold(self: &Arc<Self>, project: &str, rule: Option<&str>) -> Result<(), Refusal> {
        let Some(rule) = rule.filter(|rule| !rule.trim().is_empty()) else {
            return Err(self.act_not_undone("the rule it lifted was not kept"));
        };
        self.hold_set(project.to_string(), SetHold { rule: rule.to_string() }).await?;
        self.hold_news_told(project, rule, true).await;
        Ok(())
    }

    /// The Job told `said` as Fleet's word. **A paused Job's is kept for its Resume.**
    async fn undo_told(self: &Arc<Self>, job: &str, said: &str) -> Result<(), Refusal> {
        match self.told_of_a_conversion(job, said).await {
            Ok(_) => Ok(()),
            Err(_) => Err(self.act_not_undone(format!("job {job} could not be told"))),
        }
    }

    /// A start the first mate folded, dropped or queued, held for it again from now and open to settle anew, where it is
    /// still as that settle left it. The first mate is told once; the asking Job hears of its next settle.
    async fn undo_settle(self: &Arc<Self>, act: &KeptFirstMateAct, kind: &str) -> Result<(), Refusal> {
        let Some(id) = act.start.as_deref() else {
            return Err(self.act_not_undone("the start it settled was not kept"));
        };
        let kept = self.store().lock().await.first_mate_start(id).map_err(|why| self.ledger_fault(why))?.filter(|one| one.project == act.project);
        let Some(kept) = kept else {
            return Err(self.act_not_undone(format!("start {id} is no longer kept")));
        };
        let outcome = kept.outcome.as_deref().and_then(|outcome| ipc::decode_body::<StartOutcome>("a start settled", outcome.as_bytes()).ok());
        let state = if kind == "queued" { "queued" } else { "settled" };
        let moved_on = || {
            let now_is = match &outcome {
                Some(outcome) if kept.state == "settled" => format!("settled as {}", kind_of(outcome)),
                _ => kept.state.clone(),
            };
            self.act_not_undone(format!("start {id} moved on since and is {now_is}, so nothing changed"))
        };
        if kept.state != state || outcome.as_ref().map(kind_of) != Some(kind) {
            return Err(moved_on());
        }
        let at = self.now().as_str().to_string();
        if !self.store().lock().await.reopen_first_mate_start(id, state, kept.outcome.as_deref(), &at).map_err(|why| self.ledger_fault(why))? {
            return Err(moved_on());
        }
        if let Some(mate) = self.first_mate_to_wake(&act.project).await {
            let hold = crate::started_jobs::HOLD.as_secs() / 60;
            let said = format!(
                "He undid how you settled start {id}, \"{}\", which you had {kind}. It is held for you again: settle it with settle_start naming start {id}. If you do nothing it starts by itself after {hold} minutes.",
                kept.title
            );
            let _ = self.told_the_first_mate(&mate, &said).await;
        }
        Ok(())
    }

    /// A Job the first mate started, ended, kept with its turn stopped and paused, or let go.
    async fn undo_start(self: &Arc<Self>, job: &str, choice: UndoChoice) -> Result<(), Refusal> {
        let session_id = SessionId::carried(job);
        match choice {
            UndoChoice::LetGo => Ok(()),
            UndoChoice::End => api::HostedSessions::close_session(Arc::clone(self), CloseSession { session_id }).await.map(|_| ()),
            UndoChoice::Keep => match self.session_paused(PauseSession { session_id }).await {
                Ok(_) => Ok(()),
                Err(Refusal::IllegalMove(why)) => Err(self.act_not_undone(why.message)),
                Err(other) => Err(other),
            },
        }
    }
}
