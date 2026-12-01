//! A note on a screen goes to its features' live Jobs, and the first to claim it takes it. Fleet routes by rule; which
//! Job's change a note is, the Jobs decide. `docs/concepts/feature-catalog.md`, *A note on a screen*.
//!
//! The features the screen showed, named by slug, and those the paths that draw it map to as any file does (`mapping`),
//! are the note's; the Jobs on them are the ones `list_features` names. One Job alone on them is given the note at once. Unclaimed after [`UNCLAIMED_AFTER`], a
//! note goes to the Job that last wrote one of the paths, else to the first it was sent to. With no Job live on the
//! features, or none of those it was sent to live when the wait is over, Fleet starts one with his words.

use std::time::Duration;

use ipc::{FeatureJob, SendNotesToFeatures, WireError};
use store::KeptNoteClaim;

use crate::Library;

/// How long a note sent to several Jobs waits for a claim before Fleet gives it to one. Long enough for a Job mid turn
/// to read it and answer; short enough that he does not wonder where it went. Chosen, not measured.
pub const UNCLAIMED_AFTER: Duration = Duration::from_secs(3 * 60);

/// The paths map to no feature: Bridge offers its picker instead. A 422.
pub const NO_FEATURE: &str = "fleet.notes_no_feature";
/// A note with no id cannot be claimed. A 422.
pub const UNNAMED: &str = "fleet.notes_unnamed";
/// Notes sent with none among them. A 422.
pub const EMPTY: &str = "fleet.notes_empty";
/// A claim of a note Fleet did not send to several Jobs. A 404.
pub const UNKNOWN: &str = "fleet.note_unknown";
/// A claim from a Job the note was not sent to. A 422.
pub const NOT_OFFERED: &str = "fleet.note_not_offered";
/// A claim of a note another Job holds. A 409.
pub const TAKEN: &str = "fleet.note_taken";

/// How a Job came to hold a note Fleet gave it.
pub enum Given {
    LastWrote,
    FirstSent,
}

/// The most of his words a Job started for his notes is titled with, as Bridge titles one it starts.
pub const TITLE_CHARS: usize = 60;

/// A Job's title from his words: their first line that says anything, cut to [`TITLE_CHARS`].
pub fn titled(words: &str) -> String {
    let line = words.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or_default();
    line.chars().take(TITLE_CHARS).collect()
}

/// Names in a row: "a", "a and b", "a, b and c".
pub fn listed(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [one] => one.to_string(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// The claim row of each of `sent`'s notes, sent to `offered` at `at` and held by `holder` where Fleet gave it one.
pub fn kept_rows(sent: &SendNotesToFeatures, project: &str, offered: &[String], holder: Option<&str>, at: &str) -> Vec<KeptNoteClaim> {
    sent.notes
        .iter()
        .map(|note| KeptNoteClaim {
            note_id: note.note_id.clone().unwrap_or_default(),
            manifest_id: sent.manifest_id.as_str().to_string(),
            paths: sent.paths.clone(),
            offered: offered.to_vec(),
            sent_at: at.to_string(),
            claimed_by: holder.unwrap_or_default().to_string(),
            claimed_at: holder.map(|_| at.to_string()).unwrap_or_default(),
            given: holder.is_some(),
            project: project.to_string(),
            words: sent.words.clone(),
            note: ipc::encode(note).unwrap_or_default(),
        })
        .collect()
}

/// The line each Job reads under a note it was sent with other Jobs.
pub fn offer_line(note_id: &str, features: &[String], others: &[FeatureJob]) -> String {
    let on = listed(&features.iter().map(String::as_str).collect::<Vec<_>>());
    let sent = std::iter::once("you").chain(others.iter().map(|job| job.title.as_str())).collect::<Vec<_>>();
    format!("Fleet sent this note to the Jobs on {on}: {}. If its change is yours, call claim_note with note_id {note_id}. The first claim takes it.", listed(&sent))
}


#[cfg(test)]
mod tests {
    use super::*;
    use ipc::SessionId;

    #[test]
    fn the_line_names_the_other_jobs_and_how_to_claim() {
        let job = |title: &str| FeatureJob { session_id: SessionId::carried(title), title: title.to_string() };
        let line = offer_line("mfz1-abc", &["Feature catalog".to_string()], &[job("Fix the rail"), job("Audit docs")]);
        assert_eq!(line, "Fleet sent this note to the Jobs on Feature catalog: you, Fix the rail and Audit docs. If its change is yours, call claim_note with note_id mfz1-abc. The first claim takes it.");
    }
}

impl Library {
    pub fn note_refusal(&self, code: &'static str, why: String) -> WireError {
        WireError::raised(code, why, self.ctx.run_id())
    }
}
