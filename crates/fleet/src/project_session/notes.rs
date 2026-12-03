//! Bug reports about Armada go to **Armada's first mate** first: the first mate of a project that holds Armada's own
//! repository, on, live and not paused. A report a Job makes while one runs is held for it (`hold_first_mate_note`), told
//! to it once on the next tick, and kept off his list until it settles it with `settle_note` or the channel's
//! [`HOLD`](crate::started_jobs::HOLD) passes, when it reaches him unsettled. **With none running, nothing is held** and
//! a report reaches him as it always did. What it did is kept on the note, so the report's own row carries it.
//! `.armada/documents/first-mate-leads-and-plans.html`, *Notes, bugs and the Job cap*.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use api::Refusal;
use ipc::{FirstMateNote, FirstMateNotes, NoteKind, NoteOutcome, NoteSettled, SettleNote, WireError};
use store::{KeptBugReport, KeptFirstMateNote, Store};

use super::channel::running_in;
use crate::daemon::Fleet;

/// A note Fleet never held for a first mate.
pub const NO_SUCH_HELD_NOTE: &str = "fleet.no_such_held_note";
/// A note held for the first mate of another project.
pub const NOTE_NOT_YOURS: &str = "fleet.note_not_yours";
/// An outcome missing what it names, or naming what Fleet does not keep.
pub const NOTE_SETTLE_REFUSED: &str = "fleet.note_settle_refused";

/// What the store keeps for a bug report's note.
const BUG: &str = "bug";

/// What an outcome is kept as, and the one value it carries.
fn kept_as(outcome: &NoteOutcome) -> (&'static str, Option<&str>) {
    match outcome {
        NoteOutcome::Job { session_id } => ("job", Some(session_id)),
        NoteOutcome::Issue { reference } => ("issue", Some(reference)),
        NoteOutcome::Held => ("held", None),
        NoteOutcome::Dropped { reason } => ("dropped", Some(reason)),
        NoteOutcome::MergedInto { note } => ("merged_into", Some(note)),
    }
}

/// The field of the outcome that carries its value, as a refusal names it.
fn field_of(outcome: &NoteOutcome) -> &'static str {
    match outcome {
        NoteOutcome::Job { .. } => "session_id",
        NoteOutcome::Issue { .. } => "reference",
        NoteOutcome::Held => "",
        NoteOutcome::Dropped { .. } => "reason",
        NoteOutcome::MergedInto { .. } => "note",
    }
}

fn trimmed(outcome: NoteOutcome) -> NoteOutcome {
    let trim = |text: String| text.trim().to_string();
    match outcome {
        NoteOutcome::Job { session_id } => NoteOutcome::Job { session_id: trim(session_id) },
        NoteOutcome::Issue { reference } => NoteOutcome::Issue { reference: trim(reference) },
        NoteOutcome::Held => NoteOutcome::Held,
        NoteOutcome::Dropped { reason } => NoteOutcome::Dropped { reason: trim(reason) },
        NoteOutcome::MergedInto { note } => NoteOutcome::MergedInto { note: trim(note) },
    }
}

/// What the first mate did with `kept`, where it settled it and the row reads.
fn settled_of(kept: &KeptFirstMateNote) -> Option<NoteSettled> {
    let detail = kept.detail.clone().unwrap_or_default();
    let outcome = match kept.outcome.as_deref()? {
        "job" => NoteOutcome::Job { session_id: detail },
        "issue" => NoteOutcome::Issue { reference: detail },
        "held" => NoteOutcome::Held,
        "dropped" => NoteOutcome::Dropped { reason: detail },
        "merged_into" => NoteOutcome::MergedInto { note: detail },
        _ => return None,
    };
    Some(NoteSettled { outcome, at: kept.settled_at.clone().unwrap_or_default(), by: kept.settled_by.clone().unwrap_or_default() })
}

/// Whether `kept` still waits on its first mate at `now`, in milliseconds: unsettled, its lapse not published, and inside
/// the hold. A time nothing reads has lapsed, so nothing stays hidden.
fn waiting(kept: &KeptFirstMateNote, now: i64) -> bool {
    kept.outcome.is_none() && kept.lapsed_at.is_none() && crate::started_jobs::lapses_at(&kept.held_at).is_some_and(|lapses| now < lapses)
}

/// A report's words as the first mate reads them: what went wrong, then its steps, errors and logs.
fn words_of(report: &KeptBugReport) -> String {
    let mut words = vec![report.what.clone()];
    for (head, lines) in [("Steps:", &report.steps), ("Errors:", &report.errors), ("Logs:", &report.logs)] {
        if !lines.is_empty() {
            words.push(format!("{head}\n{}", lines.iter().map(|line| format!("- {line}")).collect::<Vec<_>>().join("\n")));
        }
    }
    words.join("\n")
}

/// The note `kept` holds, read with its report. None where the report is gone.
fn note_of(store: &Store, kept: &KeptFirstMateNote) -> Option<FirstMateNote> {
    let report = store.bug_report(&kept.note).ok().flatten()?;
    Some(FirstMateNote {
        id: report.id.clone(),
        kind: NoteKind::Bug,
        title: report.title.clone(),
        words: words_of(&report),
        project: crate::job_tracking::job_project(store, &report.session_id),
        session_id: report.session_id,
        job_title: report.job_title,
        held_at: kept.held_at.clone(),
        settled: settled_of(kept),
    })
}

/// What Armada's first mate is sent of a note held for it.
fn note_said(note: &FirstMateNote) -> String {
    let hold = crate::started_jobs::HOLD.as_secs() / 60;
    let job = match note.job_title.trim() {
        "" => note.session_id.clone(),
        title => format!("\"{title}\" ({})", note.session_id),
    };
    let id = &note.id;
    format!(
        "A bug in Armada, reported by Job {job}: \"{}\" (note {id}). It is held for you as Armada's first mate, and the person does not see it yet.\n\n{}\n\n\
         Sort it, then settle it with settle_note naming note {id}: merged_into the note it repeats, job for the Job that takes it, \
         issue once it is filed, held to keep it for later, or dropped with a reason. If you do nothing it goes to him by itself after {hold} minutes.",
        note.title.trim(),
        note.words.trim(),
    )
}

/// What his list of bug reports reads of the notes now.
#[derive(Default)]
pub(crate) struct NotesNow {
    /// The reports still waiting on a first mate that runs, left off his list.
    pub(crate) held: BTreeSet<String>,
    /// What the first mate did with each report it settled.
    pub(crate) settled: BTreeMap<String, NoteSettled>,
}

impl Fleet {
    /// The projects that hold Armada's own repository, where this Fleet serves it.
    fn armadas_projects(&self) -> Vec<String> {
        let Some(own) = self.armadas_own() else { return Vec::new() };
        self.projects_held().holding(&own.to_domain()).into_iter().map(|one| one.id().as_str().to_string()).collect()
    }

    /// Hold `report`, just kept, for Armada's first mate where one runs: the first of the projects holding Armada's own
    /// repository whose first mate is on, live and not paused. Whether it was held. **A report the first mate made itself is
    /// not held**, and is his.
    pub(crate) fn note_held_for_first_mate(&self, store: &mut Store, report: &KeptBugReport) -> bool {
        let found = self.armadas_projects().into_iter().find_map(|project| running_in(store, &project).ok().flatten().map(|mate| (project, mate)));
        let Some((project, mate)) = found else { return false };
        if mate == report.session_id {
            return false;
        }
        let kept = KeptFirstMateNote {
            note: report.id.clone(),
            kind: BUG.to_string(),
            project,
            held_at: report.at.clone(),
            told_at: None,
            lapsed_at: None,
            outcome: None,
            detail: None,
            settled_at: None,
            settled_by: None,
        };
        store.hold_first_mate_note(&kept).unwrap_or(false)
    }

    /// The notes as his list reads them now. **A note waits only while its first mate runs**: one whose first mate stopped
    /// is his at once.
    pub(crate) async fn notes_now(&self) -> NotesNow {
        let mut notes = NotesNow::default();
        let now = self.now().epoch_millis();
        let store = self.store().lock().await;
        let mut runs: BTreeMap<String, bool> = BTreeMap::new();
        for kept in store.first_mate_notes().unwrap_or_default() {
            if let Some(settled) = settled_of(&kept) {
                notes.settled.insert(kept.note, settled);
                continue;
            }
            if !now.is_some_and(|now| waiting(&kept, now)) {
                continue;
            }
            let running = *runs.entry(kept.project.clone()).or_insert_with(|| matches!(running_in(&store, &kept.project), Ok(Some(_))));
            if running {
                notes.held.insert(kept.note);
            }
        }
        notes
    }

    /// Once a tick: each note held for a first mate that runs and not yet told is told to it, once; and each whose hold
    /// passed unsettled is his, and his list is published once for them.
    pub async fn first_mate_notes_moved(self: &Arc<Self>) {
        let Some(now) = self.now().epoch_millis() else { return };
        let at = self.now().as_str().to_string();
        let (tell, lapsed) = {
            let mut store = self.store().lock().await;
            let open: Vec<KeptFirstMateNote> = store.first_mate_notes().unwrap_or_default().into_iter().filter(|one| one.outcome.is_none() && one.lapsed_at.is_none()).collect();
            let (mut tell, mut lapsed) = (Vec::new(), false);
            for kept in open {
                if !waiting(&kept, now) {
                    lapsed |= store.first_mate_note_lapsed(&kept.note, &at).unwrap_or(false);
                    continue;
                }
                if kept.told_at.is_some() {
                    continue;
                }
                let (Ok(Some(mate)), Some(note)) = (running_in(&store, &kept.project), note_of(&store, &kept)) else { continue };
                if store.first_mate_note_told(&kept.note, &at).unwrap_or(false) {
                    tell.push((mate, note));
                }
            }
            (tell, lapsed)
        };
        for (mate, note) in tell {
            let _ = self.told_of_a_linked_ask(&mate, &note_said(&note)).await;
        }
        if lapsed {
            self.bug_reports_moved().await;
        }
    }

    /// `list_notes`: the notes still waiting on the first mate placed on the call, the oldest first.
    pub async fn first_mate_notes_listed(&self) -> Result<FirstMateNotes, Refusal> {
        let mate = self.operator_called(api::asking())?;
        let project = self.operator_project_of(&mate).await.unwrap_or_default();
        let Some(now) = self.now().epoch_millis() else { return Ok(FirstMateNotes::default()) };
        let store = self.store().lock().await;
        let kept = store.first_mate_notes().map_err(|why| self.ledger_fault(why))?;
        let notes = kept.iter().filter(|one| one.project == project && waiting(one, now)).filter_map(|one| note_of(&store, one)).collect();
        Ok(FirstMateNotes { notes })
    }

    /// `settle_note`: what the first mate placed on the call did with `note`, kept on it, and his list published with it.
    /// **Only the first mate the note was held for settles it.**
    pub async fn first_mate_note_settled(&self, note: String, settle: SettleNote) -> Result<FirstMateNote, Refusal> {
        let mate = self.operator_called(api::asking())?;
        let project = self.operator_project_of(&mate).await.unwrap_or_default();
        let refused = |said: String| Refusal::Unacceptable(WireError::raised(NOTE_SETTLE_REFUSED, format!("nothing was kept: {said}"), self.run_id()));
        let outcome = trimmed(settle.outcome);
        let (kind, detail) = kept_as(&outcome);
        if detail.is_some_and(str::is_empty) {
            return Err(refused(format!("a `{kind}` outcome needs its `{}`", field_of(&outcome))));
        }
        let at = self.now().as_str().to_string();
        let settled = {
            let mut store = self.store().lock().await;
            let held = store.first_mate_note(&note).map_err(|why| self.ledger_fault(why))?;
            let Some(held) = held.filter(|one| store.bug_report(&one.note).ok().flatten().is_some()) else {
                return Err(Refusal::NotFound(WireError::raised(NO_SUCH_HELD_NOTE, format!("no note {note} is held for a first mate"), self.run_id())));
            };
            if held.project != project {
                let said = format!("note {note} is held for the first mate of another project, so it is not yours to settle");
                return Err(Refusal::Unacceptable(WireError::raised(NOTE_NOT_YOURS, said, self.run_id())));
            }
            if let NoteOutcome::Job { session_id } = &outcome {
                if store.session(session_id).map_err(|why| self.ledger_fault(why))?.is_none() {
                    return Err(refused(format!("no Job {session_id}")));
                }
            }
            if let NoteOutcome::MergedInto { note: into } = &outcome {
                if *into == note {
                    return Err(refused(format!("note {note} cannot be merged into itself")));
                }
                if store.bug_report(into).map_err(|why| self.ledger_fault(why))?.is_none() {
                    return Err(refused(format!("no note {into} to merge it into")));
                }
            }
            store.settle_first_mate_note(&note, kind, detail, &at, &mate).map_err(|why| self.ledger_fault(why))?;
            let kept = store.first_mate_note(&note).map_err(|why| self.ledger_fault(why))?;
            kept.and_then(|kept| note_of(&store, &kept))
        };
        let Some(settled) = settled else {
            return Err(Refusal::NotFound(WireError::raised(NO_SUCH_HELD_NOTE, format!("no note {note} is held for a first mate"), self.run_id())));
        };
        self.bug_reports_moved().await;
        Ok(settled)
    }
}
