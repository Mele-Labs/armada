//! Bug reports about Armada go to **Armada's first mate** first: the first mate of a project that holds Armada's own
//! repository, on, live and not paused. A report a Job makes while one runs is held for it (`hold_first_mate_note`), told
//! to it once on the next tick, and kept off his list until it settles it with `settle_note` or the channel's
//! [`HOLD`](crate::started_jobs::HOLD) passes, or the first mate stops running, when it reaches him unsettled. **With none
//! running, nothing is held** and a report reaches him as it always did. What it did is kept on the note, so the report's
//! own row carries it.
//!
//! **His notes on a screen of Armada wait on it too** (`annotation` rows): those `send_notes_to_features` would start a Job
//! for, and those left unsent that `notes_filed` would file as an ask. Unsettled past the hold, each takes that path
//! then. Bridge keeps a note as a file, and reads what was done with each from `list_notes`, which answers him every note.
//! `.armada/documents/first-mate-leads-and-plans.html`, *Notes, bugs and the Job cap*.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use api::Refusal;
use ipc::annotations::NoteRead;
use ipc::{FirstMateNote, FirstMateNotes, NoteKind, NoteOutcome, NoteSettled, SendNotesToFeatures, SettleNote, WireError};
use store::{KeptBugReport, KeptFirstMateNote, Store};

use super::channel::running_in;
use crate::daemon::Fleet;

/// A note Fleet never held for a first mate.
pub const NO_SUCH_HELD_NOTE: &str = "fleet.no_such_held_note";
/// A note held for the first mate of another project.
pub const NOTE_NOT_YOURS: &str = "fleet.note_not_yours";
/// An outcome missing what it names, or naming what Fleet does not keep.
pub const NOTE_SETTLE_REFUSED: &str = "fleet.note_settle_refused";

/// What the store keeps for a bug report's note, and for a note he left on a screen.
pub(super) const BUG: &str = "bug";
pub(super) const ANNOTATION: &str = "annotation";

/// How much of a note's first line its title keeps.
const TITLE: usize = 120;

/// A note's first line, cut to [`TITLE`] characters.
fn first_line(text: &str) -> String {
    text.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or_default().chars().take(TITLE).collect()
}

/// A row holding an annotation for `project`'s first mate.
pub(super) fn annotation_row(note: String, project: &str, manifest: &str, held_at: &str, said: &str, words: String) -> KeptFirstMateNote {
    KeptFirstMateNote {
        note,
        kind: ANNOTATION.to_string(),
        project: project.to_string(),
        held_at: held_at.to_string(),
        told_at: None,
        lapsed_at: None,
        outcome: None,
        detail: None,
        settled_at: None,
        settled_by: None,
        manifest: Some(manifest.to_string()),
        batch: None,
        title: Some(first_line(said)),
        words: Some(words),
        payload: None,
        from_mac: None,
        to_mac: None,
    }
}

/// What an outcome is kept as, and the one value it carries.
pub(super) fn kept_as(outcome: &NoteOutcome) -> (&'static str, Option<&str>) {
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
pub(super) fn settled_of(kept: &KeptFirstMateNote) -> Option<NoteSettled> {
    let detail = kept.detail.clone().unwrap_or_default();
    let outcome = match kept.outcome.as_deref()? {
        "job" => NoteOutcome::Job { session_id: detail },
        "issue" => NoteOutcome::Issue { reference: detail },
        "held" => NoteOutcome::Held,
        "dropped" => NoteOutcome::Dropped { reason: detail },
        "merged_into" => NoteOutcome::MergedInto { note: detail },
        _ => return None,
    };
    Some(NoteSettled { outcome, at: kept.settled_at.clone().unwrap_or_default(), by: kept.settled_by.clone().unwrap_or_default(), mac: kept.to_mac.clone() })
}

/// Whether `kept` still waits on its first mate at `now`, in milliseconds: unsettled, its lapse not published, and inside
/// the hold. A time nothing reads has lapsed, so nothing stays hidden.
pub(super) fn waiting(kept: &KeptFirstMateNote, now: i64) -> bool {
    kept.outcome.is_none() && kept.lapsed_at.is_none() && crate::started_jobs::lapses_at(&kept.held_at).is_some_and(|lapses| now < lapses)
}

/// A report's words as the first mate reads them: what went wrong, then its steps, errors and logs.
pub(super) fn words_of(report: &KeptBugReport) -> String {
    let mut words = vec![report.what.clone()];
    for (head, lines) in [("Steps:", &report.steps), ("Errors:", &report.errors), ("Logs:", &report.logs)] {
        if !lines.is_empty() {
            words.push(format!("{head}\n{}", lines.iter().map(|line| format!("- {line}")).collect::<Vec<_>>().join("\n")));
        }
    }
    words.join("\n")
}

/// The note `kept` holds: an annotation as kept, a bug read with its report. None where the report is gone.
fn note_of(store: &Store, kept: &KeptFirstMateNote) -> Option<FirstMateNote> {
    if let Some(from) = &kept.from_mac {
        return super::notes_across::note_from_mac_of(kept, from);
    }
    // Where it went: the other Mac whose first mate took it.
    let mac = kept.to_mac.clone().filter(|_| kept.told_at.is_some());
    if kept.kind == ANNOTATION {
        return Some(FirstMateNote {
            id: kept.note.clone(),
            kind: NoteKind::Annotation,
            title: kept.title.clone().unwrap_or_default(),
            words: kept.words.clone().unwrap_or_default(),
            session_id: String::new(),
            job_title: String::new(),
            project: Some(kept.project.clone()),
            held_at: kept.held_at.clone(),
            lapsed_at: kept.lapsed_at.clone(),
            settled: settled_of(kept),
            mac,
            from_mac: None,
        });
    }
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
        lapsed_at: kept.lapsed_at.clone(),
        settled: settled_of(kept),
        mac,
        from_mac: None,
    })
}

/// What Armada's first mate is sent of a note held for it.
fn note_said(note: &FirstMateNote) -> String {
    let hold = crate::started_jobs::HOLD.as_secs() / 60;
    let job = match note.job_title.trim() {
        "" => note.session_id.clone(),
        title => format!("\"{title}\" ({})", note.session_id),
    };
    let job = match note.from_mac {
        Some(_) => format!("{job} on his other Mac"),
        None => job,
    };
    let id = &note.id;
    if note.kind == NoteKind::Annotation {
        return format!(
            "He left a note on a screen of Armada{}: \"{}\" (note {id}). It is held for you as Armada's first mate.\n\n{}\n\n\
             His notes are his asks. Sort it, then settle it with settle_note naming note {id}: job for the Job that takes it, one Job per \
             feature area for several left in one sitting, issue once it is filed, held to keep it for later, dropped with a reason, or \
             merged_into the note it repeats. If you do nothing, after {hold} minutes Fleet starts a Job for it or files it as an ask, as it does without you.",
            if note.from_mac.is_some() { " on his other Mac" } else { "" },
            note.title.trim(),
            note.words.trim(),
        );
    }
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
    pub(super) fn armadas_projects(&self) -> Vec<String> {
        let Some(own) = self.armadas_own() else { return Vec::new() };
        self.projects_held().holding(&own.to_domain()).into_iter().map(|one| one.id().as_str().to_string()).collect()
    }

    /// Armada's first mate, where one runs, and its project: the first of the projects holding Armada's own repository whose
    /// first mate is on, live and not paused.
    fn armadas_first_mate(&self, store: &Store) -> Option<(String, String)> {
        self.armadas_projects().into_iter().find_map(|project| running_in(store, &project).ok().flatten().map(|mate| (project, mate)))
    }

    /// Whether `manifest` is Armada's own repository.
    fn is_armadas(&self, manifest: &str) -> bool {
        self.armadas_own().is_some_and(|own| own.as_str() == manifest)
    }

    /// Hold `report`, just kept, for Armada's first mate where one runs. Whether it was held. **A report the first mate made
    /// itself is not held**, and is his.
    pub(crate) fn note_held_for_first_mate(&self, store: &mut Store, report: &KeptBugReport) -> bool {
        let Some((project, mate)) = self.armadas_first_mate(store) else { return false };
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
            manifest: None,
            batch: None,
            title: None,
            words: None,
            payload: None,
            from_mac: None,
            to_mac: None,
        };
        store.hold_first_mate_note(&kept).unwrap_or(false)
    }

    /// Hold the notes of `sent`, which would start a Job in `project`, for Armada's first mate where they are on Armada's
    /// repository and one runs. Whether they were held: then a Job is started for those it leaves unsettled when the hold
    /// passes, with the send kept whole on the first row.
    /// **With none running here, they go to the first mate of the shared project his other Mac holds**, where its copy here
    /// lists Armada's repository and `project` is shared (`crate::project_session::notes_across`).
    pub(crate) async fn notes_held_for_first_mate(self: &Arc<Self>, sent: &SendNotesToFeatures, project: &str, features: &[String]) -> bool {
        if !self.is_armadas(sent.manifest_id.as_str()) {
            return false;
        }
        let Ok(payload) = ipc::encode(&SendNotesToFeatures { project: Some(project.to_string()), ..sent.clone() }) else { return false };
        let (held_at, batch) = (self.now().as_str().to_string(), self.mint().ulid().as_str().to_lowercase());
        let on = features.join(", ");
        let rows = |mate_project: &str| -> Vec<KeptFirstMateNote> {
            sent.notes
                .iter()
                .enumerate()
                .map(|(at, note)| {
                    let place = note.place.component.as_deref().unwrap_or(note.place.selector.as_str());
                    let words = format!("{}\nOn {}, at {place}. Features: {on}.", note.said.trim(), note.address);
                    KeptFirstMateNote {
                        batch: Some(batch.clone()),
                        payload: (at == 0).then(|| payload.clone()),
                        ..annotation_row(note.note_id.clone().unwrap_or_default(), mate_project, sent.manifest_id.as_str(), &held_at, &note.said, words)
                    }
                })
                .collect()
        };
        {
            let mut store = self.store().lock().await;
            if let Some((mate_project, _)) = self.armadas_first_mate(&store) {
                for row in rows(&mate_project) {
                    if let Err(why) = store.hold_first_mate_note(&row) {
                        self.warned("a note on Armada was not held for its first mate", format!("{}: {why:?}", row.note));
                    }
                }
                return true;
            }
        }
        if !self.project_reaches_other_macs(project).await {
            return false;
        }
        let Some((copy, mac)) = self.armadas_copy().await else { return false };
        self.annotations_sent_across(&mac, rows(&copy)).await
    }

    /// Hold `read`, left unsent on `manifest` and about to be filed as an ask, for Armada's first mate where it is on Armada's
    /// repository and one runs. Whether it was held: then it is filed when the hold passes unsettled.
    /// With none running here, it goes to the first mate of the shared project his other Mac holds, as
    /// [`Fleet::notes_held_for_first_mate`] sends them.
    pub(crate) async fn note_left_held_for_first_mate(self: &Arc<Self>, manifest: &str, read: &NoteRead) -> bool {
        if !self.is_armadas(manifest) || read.text.trim().is_empty() {
            return false;
        }
        let held_at = self.now().as_str().to_string();
        let place = [read.screen.as_deref(), read.component.as_deref()].into_iter().flatten().collect::<Vec<_>>().join(", ");
        let words = match place.is_empty() {
            true => read.text.trim().to_string(),
            false => format!("{}\nOn {place}.", read.text.trim()),
        };
        {
            let mut store = self.store().lock().await;
            if let Some((project, _)) = self.armadas_first_mate(&store) {
                return store.hold_first_mate_note(&annotation_row(read.id.clone(), &project, manifest, &held_at, &read.text, words)).unwrap_or(false);
            }
        }
        let Some((copy, mac)) = self.armadas_copy().await else { return false };
        self.annotations_sent_across(&mac, vec![annotation_row(read.id.clone(), &copy, manifest, &held_at, &read.text, words)]).await
    }

    /// The annotations whose hold just passed unsettled, sent down the path they took before: a Job started for each send
    /// with the notes the first mate left, and each note left unsent filed as an ask.
    pub(super) async fn annotations_lapsed(self: &Arc<Self>, lapsed: Vec<KeptFirstMateNote>) {
        let (mut batches, mut left): (Vec<String>, Vec<KeptFirstMateNote>) = (Vec::new(), Vec::new());
        // Only the notes lapsing now: a note of the send another Mac's first mate still holds is not the lapse's.
        let lapsing: BTreeSet<String> = lapsed.iter().map(|one| one.note.clone()).collect();
        for kept in lapsed.into_iter().filter(|one| one.kind == ANNOTATION) {
            match &kept.batch {
                Some(batch) if !batches.contains(batch) => batches.push(batch.clone()),
                Some(_) => {}
                None => left.push(kept),
            }
        }
        for batch in batches {
            let rows: Vec<KeptFirstMateNote> = self.store().lock().await.first_mate_notes().unwrap_or_default().into_iter().filter(|one| one.batch.as_deref() == Some(batch.as_str())).collect();
            let Some(sent) = rows.iter().find_map(|one| one.payload.as_deref()).and_then(|payload| ipc::decode_body::<SendNotesToFeatures>("notes held for a first mate", payload.as_bytes()).ok()) else { continue };
            let open: Vec<&str> = rows.iter().filter(|one| one.outcome.is_none() && lapsing.contains(&one.note)).map(|one| one.note.as_str()).collect();
            let notes: Vec<_> = sent.notes.iter().filter(|note| note.note_id.as_deref().is_some_and(|id| open.contains(&id))).cloned().collect();
            let Some(project) = sent.project.clone().filter(|_| !notes.is_empty()) else { continue };
            if let Err(why) = Box::pin(self.notes_started(&SendNotesToFeatures { notes, ..sent }, &project)).await {
                self.warned("notes on Armada its first mate left were not given a Job", format!("{batch}: {why:?}"));
            }
        }
        for kept in left {
            let Some(manifest) = kept.manifest.clone() else { continue };
            let Some(read) = self.note_file_read(&manifest, &kept.note).await else { continue };
            if let Err(why) = self.note_filed(&manifest, &read).await {
                self.warned("a note on Armada its first mate left was not filed as an ask", format!("{}: {why:?}", kept.note));
            }
        }
    }

    /// The note `id` left on `manifest`, read from its file again. None where he removed it.
    async fn note_file_read(&self, manifest: &str, id: &str) -> Option<NoteRead> {
        let served = self.repositories().hosted().into_iter().find(|one| one.manifest().id().as_str() == manifest)?;
        let places = adapters::annotation_places(std::path::Path::new(served.root()));
        let file = format!("{id}.json");
        let bytes = tokio::task::spawn_blocking(move || places.into_iter().map(|dir| dir.join(&file)).find(|path| path.is_file()).and_then(|path| std::fs::read(path).ok())).await.ok().flatten()?;
        ipc::annotations::note_read(&bytes).ok()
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
            // Sent to his other Mac's first mate: it waits there, or on the link, until its hold passes.
            if kept.to_mac.is_some() {
                notes.held.insert(kept.note);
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
    /// passed unsettled, or whose first mate stopped running, is his: his list of bug reports is published once for them,
    /// and an annotation takes the path it took before. **Nothing waits on a first mate that is not running.**
    pub async fn first_mate_notes_moved(self: &Arc<Self>) {
        let Some(now) = self.now().epoch_millis() else { return };
        let at = self.now().as_str().to_string();
        let (tell, lapsed, back) = {
            let mut store = self.store().lock().await;
            let open: Vec<KeptFirstMateNote> = store.first_mate_notes().unwrap_or_default().into_iter().filter(|one| one.outcome.is_none() && one.lapsed_at.is_none()).collect();
            let (mut tell, mut lapsed, mut back) = (Vec::new(), Vec::new(), Vec::new());
            let mut runs: BTreeMap<String, Option<String>> = BTreeMap::new();
            for kept in open {
                // Sent to his other Mac's first mate: its own hold alone ends its wait here, and what still waits on the
                // link to go there is taken back, so a note that took the direct way never reaches that first mate too.
                if kept.to_mac.is_some() {
                    if !waiting(&kept, now) && store.first_mate_note_lapsed(&kept.note, &at).unwrap_or(false) {
                        let _ = store.drop_queued_note(&kept.note);
                        lapsed.push(kept);
                    }
                    continue;
                }
                let mate = runs.entry(kept.project.clone()).or_insert_with(|| running_in(&store, &kept.project).ok().flatten()).clone();
                let Some(mate) = mate.filter(|_| waiting(&kept, now)) else {
                    if store.first_mate_note_lapsed(&kept.note, &at).unwrap_or(false) {
                        // Made on his other Mac: it takes the direct way there, so its end crosses back.
                        match kept.from_mac.is_some() {
                            true => back.push(kept),
                            false => lapsed.push(kept),
                        }
                    }
                    continue;
                };
                if kept.told_at.is_some() {
                    continue;
                }
                let Some(note) = note_of(&store, &kept) else { continue };
                if store.first_mate_note_told(&kept.note, &at).unwrap_or(false) {
                    tell.push((mate, note));
                }
            }
            (tell, lapsed, back)
        };
        for (mate, note) in tell {
            let _ = self.told_of_a_linked_ask(&mate, &note_said(&note)).await;
        }
        if lapsed.iter().any(|one| one.kind == BUG) {
            self.bug_reports_moved().await;
        }
        self.annotations_lapsed(lapsed).await;
        for kept in back {
            self.note_told_back(&kept.note).await;
        }
    }

    /// `list_notes`, the oldest first: for the first mate placed on the call, the notes still waiting on it; for the person,
    /// with no caller, every note held for a first mate, with what was done with it, so Bridge shows it on the note.
    pub async fn first_mate_notes_listed(&self) -> Result<FirstMateNotes, Refusal> {
        let caller = api::asking();
        self.owner_or_operator_called(caller)?;
        let project = match caller {
            None => None,
            Some(_) => Some(self.operator_project_of(&self.operator_called(caller)?).await.unwrap_or_default()),
        };
        let now = self.now().epoch_millis();
        let store = self.store().lock().await;
        let kept = store.first_mate_notes().map_err(|why| self.ledger_fault(why))?;
        let asked = |one: &&KeptFirstMateNote| match &project {
            None => true,
            Some(project) => one.project == *project && now.is_some_and(|now| waiting(one, now)),
        };
        let notes = kept.iter().filter(asked).filter_map(|one| note_of(&store, one)).collect();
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
        // A Job his other Mac holds takes a note too: the first mate messaged it there, through that Mac's Fleet.
        let held_elsewhere = match &outcome {
            NoteOutcome::Job { session_id } => self.mac_holding(session_id).await.is_some(),
            _ => false,
        };
        let (settled, from_mac) = {
            let mut store = self.store().lock().await;
            let held = store.first_mate_note(&note).map_err(|why| self.ledger_fault(why))?;
            // A bug reported on his other Mac is read from the row, since its report is kept there.
            let Some(held) = held.filter(|one| one.kind == ANNOTATION || one.from_mac.is_some() || store.bug_report(&one.note).ok().flatten().is_some()) else {
                return Err(Refusal::NotFound(WireError::raised(NO_SUCH_HELD_NOTE, format!("no note {note} is held for a first mate"), self.run_id())));
            };
            if held.project != project {
                let said = format!("note {note} is held for the first mate of another project, so it is not yours to settle");
                return Err(Refusal::Unacceptable(WireError::raised(NOTE_NOT_YOURS, said, self.run_id())));
            }
            if let NoteOutcome::Job { session_id } = &outcome {
                if !held_elsewhere && store.session(session_id).map_err(|why| self.ledger_fault(why))?.is_none() {
                    return Err(refused(format!("no Job {session_id}")));
                }
            }
            if let NoteOutcome::MergedInto { note: into } = &outcome {
                if *into == note {
                    return Err(refused(format!("note {note} cannot be merged into itself")));
                }
                let report = store.bug_report(into).map_err(|why| self.ledger_fault(why))?;
                if report.is_none() && store.first_mate_note(into).map_err(|why| self.ledger_fault(why))?.is_none() {
                    return Err(refused(format!("no note {into} to merge it into")));
                }
            }
            store.settle_first_mate_note(&note, kind, detail, &at, &mate).map_err(|why| self.ledger_fault(why))?;
            let kept = store.first_mate_note(&note).map_err(|why| self.ledger_fault(why))?;
            (kept.and_then(|kept| note_of(&store, &kept)), held.from_mac)
        };
        // What it did crosses back to the Mac it was made on, whose row shows it.
        if from_mac.is_some() {
            self.note_told_back(&note).await;
        }
        let Some(settled) = settled else {
            return Err(Refusal::NotFound(WireError::raised(NO_SUCH_HELD_NOTE, format!("no note {note} is held for a first mate"), self.run_id())));
        };
        if settled.kind == NoteKind::Bug {
            self.bug_reports_moved().await;
        }
        Ok(settled)
    }
}
