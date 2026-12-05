//! A UAT round's next session: a Job on the `uat` workflow, sent the cases it runs at their pinned versions.
//! `docs/practices/protocol/uat-rounds.md`.
//!
//! **One live session a round.** The Job is started before its session is kept, so the session names the real Job; a
//! start that fails keeps nothing, and one the round refuses after it started is closed.
//!
//! **Fleet's half.** `fleet_feature_library::uat_sessions` has what needs only the store; what stays here reaches a hosted Session, a model, the forge,
//! a repository or a project's session.

use std::sync::Arc;
use api::{HostedSessions, Refusal};
use ipc::{CloseSession, Instant, ManifestId, SendSessionMessage, SessionId, StartSession, StartUatSession, UatSessionStarted, WireError};
use super::test_cases::Writer;
use super::uat_rounds::{session_kept, REPOSITORY};
use crate::daemon::Fleet;
use crate::session_host::Marked;
use crate::uat_rounds::session_begun;

pub use fleet_feature_library::uat_sessions::*;

impl Fleet {
    /// `start_uat_session`.
    pub(super) async fn uat_session_started(self: &Arc<Self>, caller: Option<api::Caller>, start: StartUatSession) -> Result<UatSessionStarted, Refusal> {
        let _one_at_a_time = STARTING.lock().await;
        let (writer, round, brief) = {
            let store = self.store().lock().await;
            let writer = self.case_writer(&store, caller, start.session_id.as_ref())?;
            let round = self.feature_library().round_read(&store, &start.round)?;
            if let Some(live) = self.feature_library().session_live(&store, &round)? {
                return Err(Refusal::IllegalMove(WireError::raised(LIVE, format!("job `{live}` is this round's session and has not ended; one session runs at a time"), self.run_id())));
            }
            // What the session will run, tried on a copy so a refusal starts no Job.
            let mut trial = round.clone();
            let planned = session_begun(&mut trial, SessionId::carried("next"), Instant::carried(self.now().as_str())).map_err(|why| self.feature_library().round_refused(why))?;
            let brief = brief_of(&store, &round, &planned).map_err(|why| self.ledger_fault(why))?;
            (writer, round, brief)
        };
        let manifest = self.repositories().served().iter().find(|one| one.root() == round.repository).map(|one| one.manifest().id().as_str().to_string());
        let manifest = manifest.ok_or_else(|| self.hosted_refusal(REPOSITORY, &format!("Fleet no longer serves {}, the round's repository", round.repository)))?;
        let title = match round.sessions.is_empty() {
            true => format!("UAT {} on {}", round.release, round.environment),
            false => format!("UAT {} on {}: retest", round.release, round.environment),
        };
        let start = StartSession {
            harness: None,
            project: Some(round.project.clone()),
            manifest_id: ManifestId::carried(&manifest),
            title: Some(title),
            model: None,
            effort: None,
            mode: None,
            root: None,
            fork: None,
            request: None,
            after: None,
            held: false,
            project_rows: Vec::new(),
            on_your_words: None,
            workflow: Some(UAT.to_string()),
        };
        let made = self.started_hosted(start, Marked::Plain).await?;
        let id = made.id.as_str().to_string();
        let begun = {
            let mut store = self.store().lock().await;
            self.feature_library().round_read(&store, &round.id).and_then(|mut round| {
                let begun = session_begun(&mut round, made.id.clone(), Instant::carried(self.now().as_str())).map_err(|why| self.feature_library().round_refused(why))?;
                store.keep_uat_session(&round.id, &session_kept(&begun)).map_err(|why| self.ledger_fault(why))?;
                Ok(begun)
            })
        };
        let begun = match begun {
            Ok(begun) => begun,
            Err(refusal) => {
                let _ = self.closed_and_parked(CloseSession { session_id: made.id.clone() }).await;
                return Err(refusal);
            }
        };
        if let Writer::Job(job) = &writer {
            self.started_linked(job, &id, &manifest, None, false).await?;
            let _ = self.published_hosted(job).await;
            let _ = self.published_hosted(&id).await;
        }
        let sent = Arc::clone(self).send_session_message(SendSessionMessage { session_id: made.id.clone(), text: brief, attachments: Vec::new(), mentions: Vec::new(), sketches: Vec::new() }).await;
        // **Not an error**: the Job and its session are kept, and the brief can be sent again from its thread.
        if let Err(why) = sent {
            self.session_warned(&id, "a UAT session's brief was not sent", why.error().message.clone());
        }
        Ok(UatSessionStarted { round: round.id, session: begun })
    }
}
