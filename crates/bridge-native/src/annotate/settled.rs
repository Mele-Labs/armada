//! What Armada's first mate did with a note, read from Fleet (`list_notes`) and said on the note's card where he left it.
//! The first mate's Record lists the same notes under Your notes. Decided 2 Dec 2026: both places.

use std::collections::HashMap;

use gpui::{Context, Task};
use ipc::{FirstMateNote, FirstMateNotes, NoteOutcome};

use super::Layer;
use crate::features::overlay::Source;

pub(crate) const ROUTE: &str = "/first_mate/notes";

/// A note's outcome as one line. `title_of` names a Job by its id, where the window knows it.
pub(crate) fn outcome_line(note: &FirstMateNote, title_of: impl Fn(&str) -> Option<String>) -> String {
    match note.settled.as_ref().map(|settled| &settled.outcome) {
        Some(NoteOutcome::Job { session_id }) => format!("The first mate sent it to {}", title_of(session_id).unwrap_or_else(|| "a Job".to_string())),
        Some(NoteOutcome::Issue { reference }) => format!("The first mate filed it as {reference}"),
        Some(NoteOutcome::Held) => "The first mate kept it for later".to_string(),
        Some(NoteOutcome::Dropped { reason }) => format!("The first mate dropped it: {reason}"),
        Some(NoteOutcome::MergedInto { .. }) => "The first mate folded it into an earlier note".to_string(),
        None if note.lapsed_at.is_some() => "The first mate did not take it up; it went on as usual".to_string(),
        None => "With the first mate".to_string(),
    }
}

/// Every note Fleet held for a first mate, oldest first, or Fleet's refusal.
pub(crate) async fn read(port: u16) -> Result<Vec<FirstMateNote>, String> {
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|why| why.to_string())?;
    match runtime.block_on(crate::transport::get(port, ROUTE))? {
        (200, bytes) => ipc::decode::<FirstMateNotes>("FirstMateNotes", &bytes).map(|notes| notes.notes).map_err(|why| why.to_string()),
        (status, bytes) => Err(crate::refusal::Refusal::read("GET", ROUTE, status, &bytes).to_string()),
    }
}

/// The layer's notes as the first mate settled them, by the note's own id.
#[derive(Default)]
pub(crate) struct Settled {
    pub by_id: HashMap<String, FirstMateNote>,
    pub reading: Option<Task<()>>,
}

impl Layer {
    /// Read what the first mate did with the notes, where the layer is live: a card opening reads it again.
    pub(crate) fn read_settled(&mut self, cx: &mut Context<Self>) {
        let Some(Source::Live(fleet)) = self.beside.read(cx).from.clone() else { return };
        let Some(port) = fleet.read(cx).held().port() else { return };
        let read = cx.background_executor().spawn(read(port));
        self.settled.reading = Some(cx.spawn(async move |this, cx| {
            let read = read.await;
            let _ = this.update(cx, |this, cx| match read {
                Ok(notes) => {
                    this.settled.by_id = notes.into_iter().map(|note| (note.id.clone(), note)).collect();
                    cx.notify();
                }
                Err(why) => crate::log::Note::warn("what the first mate did with the notes was not read").field("why", why.as_str()).emit(),
            });
        }));
    }

    /// The opened note's outcome, where the first mate holds it.
    pub(crate) fn settled_line(&self, key: &str) -> Option<String> {
        let note = self.settled.by_id.get(key)?;
        Some(outcome_line(note, |id| self.targets.iter().find(|job| job.id.as_ref() == id).map(|job| job.title.to_string())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ipc::{NoteKind, NoteSettled};

    fn note(settled: Option<NoteOutcome>, lapsed: bool) -> FirstMateNote {
        FirstMateNote {
            id: "n1".into(),
            kind: NoteKind::Annotation,
            title: "The toast covers the composer".into(),
            words: String::new(),
            session_id: String::new(),
            job_title: String::new(),
            project: Some("armada".into()),
            held_at: "2026-12-03T09:00:00Z".into(),
            lapsed_at: lapsed.then(|| "2026-12-03T09:15:00Z".into()),
            settled: settled.map(|outcome| NoteSettled { outcome, at: "2026-12-03T09:05:00Z".into(), by: "s-f1a7e000".into(), mac: None }),
            mac: None,
            from_mac: None,
        }
    }

    #[test]
    fn each_outcome_is_one_line_naming_what_was_done() {
        let titled = |id: &str| (id == "s-1").then(|| "Toast pile".to_string());
        assert_eq!(outcome_line(&note(Some(NoteOutcome::Job { session_id: "s-1".into() }), false), titled), "The first mate sent it to Toast pile");
        assert_eq!(outcome_line(&note(Some(NoteOutcome::Issue { reference: "armada-a3f2".into() }), false), titled), "The first mate filed it as armada-a3f2");
        assert_eq!(outcome_line(&note(Some(NoteOutcome::Dropped { reason: "Fixed by #4250".into() }), false), titled), "The first mate dropped it: Fixed by #4250");
        assert_eq!(outcome_line(&note(None, true), titled), "The first mate did not take it up; it went on as usual");
        assert_eq!(outcome_line(&note(None, false), titled), "With the first mate");
    }
}
