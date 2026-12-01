//! A UAT round's next session: a Job on the `uat` workflow, sent the cases it runs at their pinned versions.
//! `docs/practices/protocol/uat-rounds.md`.
//!
//! **One live session a round.** The Job is started before its session is kept, so the session names the real Job; a
//! start that fails keeps nothing, and one the round refuses after it started is closed.

use std::sync::Arc;

use adapter_traits::{AgentHarness, Delivery, Vcs, WorkProduct};
use api::{HostedSessions, Refusal};
use ipc::{CloseSession, Instant, ManifestId, RoundSession, SendSessionMessage, SessionId, SessionKind, StartSession, StartUatSession, UatRound, UatSessionStarted, WireError};
use store::{SessionState, Store};

use super::test_cases::Writer;
use super::uat_rounds::{session_kept, REPOSITORY};
use crate::daemon::Fleet;
use crate::session_host::Marked;
use crate::uat_rounds::session_begun;

const LIVE: &str = "fleet.uat_session_live";
/// The workflow a session follows. It carries no code, so its Job leases no slot.
const UAT: &str = "uat";

/// One start at a time, so two presses cannot both find no live session.
static STARTING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// The session's first message: what the round is, and each case it runs at the version the round pinned.
fn brief_of(store: &Store, round: &UatRound, session: &RoundSession) -> Result<String, store::WriteError> {
    let which = match session.kind {
        SessionKind::Full => "This session is the round's full run.",
        SessionKind::Retest => "This session is a retest: it runs only the cases still failed, blocked or not yet run.",
    };
    let mut brief = format!(
        "UAT round `{}`: release {}, expecting version {} on environment `{}`, repository {}.\n{which}\n\n\
         Run each case below against `{}`. For each, call `record_case_result` with `round` `{}`, the case's id as `case`, \
         its `result` (passed, failed or blocked), a one-line `note`, and in `steps` the evidence of every step: its \
         number, how it was checked, what was checked, its result, and what it left (a screenshot, the log lines, the \
         request and response, or the command and its output).\n",
        round.id, round.release, round.expected_version, round.environment, round.repository, round.environment, round.id
    );
    for id in &session.cases {
        let Some(case) = round.cases.iter().find(|one| &one.case == id) else { continue };
        let Some(words) = store.test_case_versions(id)?.into_iter().find(|one| one.version == case.version) else { continue };
        let named = match &case.feature {
            Some(feature) => format!("{feature} {}", case.number),
            None => case.number.to_string(),
        };
        brief.push_str(&format!("\nCase {named}: {} (`{id}`, version {})\n", words.title, case.version));
        if !words.preconditions.is_empty() {
            brief.push_str(&format!("Preconditions: {}\n", words.preconditions));
        }
        for (at, step) in words.steps.iter().enumerate() {
            brief.push_str(&format!("{}. {} Checked by {}: {}\n", at + 1, step.does, step.checked_by, step.check));
        }
        brief.push_str(&format!("Expected: {}\n", words.expected));
    }
    Ok(brief)
}

impl<H, V, W> Fleet<H, V, W>
where
    H: AgentHarness + Send + Sync + 'static,
    H::Error: std::error::Error + Send + Sync + 'static,
    V: Vcs + Delivery + Send + Sync + 'static,
    V::Error: std::error::Error + Send + Sync + 'static,
    V::CommitError: std::error::Error + Send + Sync + 'static,
    W: WorkProduct + Send + Sync + 'static,
    W::Error: std::error::Error + Send + Sync + 'static,
{
    /// Whether the round's newest session's Job has not ended.
    pub(super) fn session_live(&self, store: &Store, round: &UatRound) -> Result<Option<String>, Refusal> {
        let Some(newest) = round.sessions.last() else { return Ok(None) };
        let session = store.session(newest.session.as_str()).map_err(|why| self.ledger_fault(why))?;
        Ok(session.filter(|one| one.state != SessionState::Ended).map(|one| one.id))
    }

    /// `start_uat_session`.
    pub(super) async fn uat_session_started(self: &Arc<Self>, caller: Option<api::Caller>, start: StartUatSession) -> Result<UatSessionStarted, Refusal> {
        let _one_at_a_time = STARTING.lock().await;
        let (writer, round, brief) = {
            let store = self.store().lock().await;
            let writer = self.case_writer(&store, caller, start.session_id.as_ref())?;
            let round = self.round_read(&store, &start.round)?;
            if let Some(live) = self.session_live(&store, &round)? {
                return Err(Refusal::IllegalMove(WireError::raised(LIVE, format!("job `{live}` is this round's session and has not ended; one session runs at a time"), self.run_id())));
            }
            // What the session will run, tried on a copy so a refusal starts no Job.
            let mut trial = round.clone();
            let planned = session_begun(&mut trial, SessionId::carried("next"), Instant::carried(self.now().as_str())).map_err(|why| self.round_refused(why))?;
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
            self.round_read(&store, &round.id).and_then(|mut round| {
                let begun = session_begun(&mut round, made.id.clone(), Instant::carried(self.now().as_str())).map_err(|why| self.round_refused(why))?;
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
