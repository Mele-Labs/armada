//! A UAT round's next session: a Job on the `uat` workflow, sent the cases it runs at their pinned versions.
//! `docs/practices/protocol/uat-rounds.md`.
//!
//! **One live session a round.** The Job is started before its session is kept, so the session names the real Job; a
//! start that fails keeps nothing, and one the round refuses after it started is closed.


use api::Refusal;
use ipc::{RoundSession, SessionKind, UatRound};
use store::{SessionState, Store};

use crate::Library;

pub const LIVE: &str = "fleet.uat_session_live";
/// The workflow a session follows. It carries no code, so its Job leases no slot.
pub const UAT: &str = "uat";

/// One start at a time, so two presses cannot both find no live session.
pub static STARTING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// The session's first message: what the round is, and each case it runs at the version the round pinned.
pub fn brief_of(store: &Store, round: &UatRound, session: &RoundSession) -> Result<String, store::WriteError> {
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

impl Library {
    /// Whether the round's newest session's Job has not ended.
    pub fn session_live(&self, store: &Store, round: &UatRound) -> Result<Option<String>, Refusal> {
        let Some(newest) = round.sessions.last() else { return Ok(None) };
        let session = store.session(newest.session.as_str()).map_err(|why| self.ctx.unwritten(why))?;
        Ok(session.filter(|one| one.state != SessionState::Ended).map(|one| one.id))
    }
}
