//! A bug report or a note of his made on one of his Macs, for Armada's first mate on the other: the first mate of a
//! shared project that Mac holds, whose copy here lists Armada's own repository.
//! `docs/practices/protocol/his-other-macs-fleets-half.md`, *Notes for the first mate*.
//!
//! **It crosses as an act on the link** (`crate::mac_acts`), and that Mac holds it for its first mate as it holds one of
//! its own. Answered not taken, where its first mate is off or not running, the note takes the direct way here at once.
//! **One that cannot be sent waits in the queue the link's other acts use**, kept off his list, and goes when that Mac
//! next speaks; this Mac cannot tell a dropped link from a Mac asleep or off, so it waits no longer than the first mate's
//! own hold, then takes the direct way, and what waited to cross is taken back. Its end crosses back the same way, so the
//! note's row here says what was done with it. Nothing crosses unless the project is shared (`crate::share`).

use std::sync::Arc;

use api::{ActAnswered, Refusal};
use ipc::{FirstMateNote, JobAct, MacAct, NoteBack, NoteFromMac, NoteKind, NoteTaken, WireError};
use store::{KeptBugReport, KeptFirstMateNote};

use super::channel::running_in;
use super::notes::{kept_as, settled_of, words_of, ANNOTATION, BUG, NO_SUCH_HELD_NOTE};
use crate::daemon::Fleet;
use crate::mac_acts::{Flushed, JobSent};

/// What came of sending a note to the other Mac's first mate.
pub(super) enum Crossing {
    /// That Mac's first mate holds it.
    Taken,
    /// That Mac could not be reached: it waits on the link.
    Waits,
    /// That Mac's first mate did not take it, and it takes the direct way here now.
    FellBack,
    /// It was held or ended already, and nothing more is done.
    Over,
}

/// The id a note's act is sent under, so a retry of one send is answered once.
fn act_id(act: &JobAct, note: &str, at: i64) -> String {
    match act {
        JobAct::HoldNote(_) => format!("hold_note-{note}"),
        _ => format!("{}-{note}-{at}", act.name()),
    }
}

/// A row holding note `note`, of `kind`, for the first mate of `project`, with nothing else on it yet.
fn row_of(note: &str, kind: &str, project: &str, held_at: &str) -> KeptFirstMateNote {
    KeptFirstMateNote {
        note: note.to_string(),
        kind: kind.to_string(),
        project: project.to_string(),
        held_at: held_at.to_string(),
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
    }
}

/// A note made on Mac `from`, held here, as its first mate and he read it: from the note as it crossed.
pub(super) fn note_from_mac_of(kept: &KeptFirstMateNote, from: &str) -> Option<FirstMateNote> {
    let crossed: NoteFromMac = ipc::decode("a note from another Mac", kept.payload.as_deref()?.as_bytes()).ok()?;
    Some(FirstMateNote {
        id: kept.note.clone(),
        kind: crossed.kind,
        title: crossed.title,
        words: crossed.words,
        session_id: crossed.session_id,
        job_title: crossed.job_title,
        project: Some(kept.project.clone()),
        held_at: kept.held_at.clone(),
        lapsed_at: kept.lapsed_at.clone(),
        settled: settled_of(kept),
        mac: None,
        from_mac: Some(from.to_string()),
    })
}

impl Fleet {
    /// The shared project another Mac holds whose copy here lists Armada's own repository, and that Mac.
    pub(super) async fn armadas_copy(&self) -> Option<(String, String)> {
        let own = self.armadas_own()?;
        let copies = self.copies_held().await.ok()?;
        copies.into_iter().find(|copy| copy.members.iter().any(|member| member.manifest_id == own)).and_then(|copy| copy.mac.map(|mac| (copy.id, mac)))
    }

    /// Whether project `id` may reach his other Macs: one of this Mac's shared, or a copy of another Mac's.
    pub(super) async fn project_reaches_other_macs(&self, id: &str) -> bool {
        self.project_shared(id) || self.copy_held(id, None).await
    }

    // ---- the Mac it was made on ------------------------------------------------------------------------------

    /// `report`, just kept, sent to Armada's first mate on his other Mac, where none runs here, the Job that filed it is
    /// in a shared project, and a copy here lists Armada's repository. Not held where that first mate does not take it.
    pub(crate) async fn bug_sent_across(&self, report: &KeptBugReport) {
        if !self.job_shared(&report.session_id).await {
            return;
        }
        let Some((project, mac)) = self.armadas_copy().await else { return };
        let note = NoteFromMac {
            id: report.id.clone(),
            kind: NoteKind::Bug,
            project: project.clone(),
            title: report.title.clone(),
            words: words_of(report),
            session_id: report.session_id.clone(),
            job_title: report.job_title.clone(),
            held_at: report.at.clone(),
        };
        self.note_crossing(&mac, row_of(&report.id, BUG, &project, &report.at), note).await;
    }

    /// Annotation `rows`, each held for the first mate on Mac `mac` and sent to it. **Whether they wait**: false where
    /// that first mate took none, and the caller takes the direct way for them all. Those it left of a send it took part
    /// of take the direct way here now.
    pub(super) async fn annotations_sent_across(self: &Arc<Self>, mac: &str, rows: Vec<KeptFirstMateNote>) -> bool {
        let (all, mut fell) = (rows.len(), Vec::new());
        for row in rows {
            let note = NoteFromMac {
                id: row.note.clone(),
                kind: NoteKind::Annotation,
                project: row.project.clone(),
                title: row.title.clone().unwrap_or_default(),
                words: row.words.clone().unwrap_or_default(),
                session_id: String::new(),
                job_title: String::new(),
                held_at: row.held_at.clone(),
            };
            if let Crossing::FellBack = self.note_crossing(mac, row.clone(), note).await {
                fell.push(row);
            }
        }
        if fell.len() == all {
            return false;
        }
        if !fell.is_empty() {
            self.annotations_lapsed(fell).await;
        }
        true
    }

    /// `row` held for the first mate on Mac `mac`, and `note` sent to it, or queued where that Mac cannot be reached.
    async fn note_crossing(&self, mac: &str, row: KeptFirstMateNote, note: NoteFromMac) -> Crossing {
        let row = KeptFirstMateNote { to_mac: Some(mac.to_string()), ..row };
        if !self.store().lock().await.hold_first_mate_note(&row).unwrap_or(false) {
            return Crossing::Over;
        }
        match self.note_act_sent(mac, &row.note, JobAct::HoldNote(note)).await {
            Some(answered) => self.note_answered(&row.note, &answered).await,
            None => Crossing::Waits,
        }
    }

    /// `act` on note `note` sent to Mac `mac` at once where nothing waits ahead of it, and its answer; otherwise **queued
    /// behind what waits, to go when that Mac next speaks**, and None.
    async fn note_act_sent(&self, mac: &str, note: &str, act: JobAct) -> Option<ActAnswered> {
        let at = self.now_ms();
        if !self.project_acts_waiting(mac).await {
            let sent = MacAct { id: act_id(&act, note, at), act: act.clone(), at };
            if let Ok(JobSent::Answered(answered)) = self.send_job_act(mac, &sent).await {
                return Some(answered);
            }
        }
        let queued = match self.encoded(&act) {
            Ok(body) => self.store().lock().await.queue_note_act(mac, note, at, &body).map(|_| ()).map_err(|why| format!("{why:?}")),
            Err(why) => Err(why.error().message.clone()),
        };
        if let Err(why) = queued {
            self.warned("a note for his other Mac's first mate was not queued", format!("{note}: {why}"));
        }
        None
    }

    /// What the other Mac answered a note sent to its first mate with, kept: taken, or not and fallen back now. **Any
    /// answer but taken falls back**, a refusal and an older build's included.
    async fn note_answered(&self, note: &str, answered: &ActAnswered) -> Crossing {
        let taken = (200..300).contains(&answered.status) && ipc::decode::<NoteTaken>("a note taken by another Mac", &answered.body).is_ok_and(|one| one.taken);
        let at = self.now().as_str().to_string();
        let mut store = self.store().lock().await;
        match taken {
            true => {
                let _ = store.first_mate_note_told(note, &at);
                Crossing::Taken
            }
            false if store.first_mate_note_lapsed(note, &at).unwrap_or(false) => Crossing::FellBack,
            false => Crossing::Over,
        }
    }

    /// The direct way, here, for `rows`: a bug is his on the list, and an annotation takes the path it took before.
    async fn fell_back(self: &Arc<Self>, rows: Vec<KeptFirstMateNote>) {
        if rows.iter().any(|one| one.kind == BUG) {
            self.bug_reports_moved().await;
        }
        self.annotations_lapsed(rows).await;
    }

    /// One queued act on note `note` sent to Mac `mac` by the link's drain. **A note that took the direct way while it
    /// waited is never sent**, so it is settled once.
    pub(crate) async fn note_flushed(self: &Arc<Self>, mac: &str, note: &str, act: JobAct, at: i64) -> Flushed {
        if let JobAct::HoldNote(_) = &act {
            let row = self.store().lock().await.first_mate_note(note).ok().flatten();
            if !row.is_some_and(|one| one.outcome.is_none() && one.lapsed_at.is_none()) {
                return Flushed::Sent;
            }
        }
        let holds = matches!(act, JobAct::HoldNote(_));
        let sent = MacAct { id: act_id(&act, note, at), act, at };
        match self.send_job_act(mac, &sent).await {
            Ok(JobSent::Answered(answered)) => {
                if holds && matches!(self.note_answered(note, &answered).await, Crossing::FellBack) {
                    let row = self.store().lock().await.first_mate_note(note).ok().flatten();
                    self.fell_back(row.into_iter().collect()).await;
                }
                Flushed::Sent
            }
            Ok(JobSent::Unreachable) | Err(_) => Flushed::Stopped,
        }
    }

    /// `note_back`: what the first mate on Mac `mac` did with a note this Mac sent it, kept on its row, or that it stopped
    /// waiting there, when it takes the direct way here. **One that fell back here already does not fall back again.**
    pub async fn note_back_held(self: &Arc<Self>, mac: String, back: NoteBack) -> Result<(), Refusal> {
        let mac = self.mac_named(&mac)?;
        let at = self.now().as_str().to_string();
        let mut store = self.store().lock().await;
        let row = store.first_mate_note(&back.id).map_err(|why| self.ledger_fault(why))?;
        let Some(row) = row.filter(|one| one.to_mac.as_deref() == Some(mac.as_str())) else {
            return Err(Refusal::NotFound(WireError::raised(NO_SUCH_HELD_NOTE, format!("no note {} was sent to Mac {mac}", back.id), self.run_id())));
        };
        if let Some(settled) = back.settled {
            let (kind, detail) = kept_as(&settled.outcome);
            store.settle_first_mate_note(&back.id, kind, detail, &settled.at, &settled.by).map_err(|why| self.ledger_fault(why))?;
            drop(store);
            if row.kind == BUG {
                self.bug_reports_moved().await;
            }
            return Ok(());
        }
        if back.lapsed_at.is_some() && store.first_mate_note_lapsed(&back.id, &at).map_err(|why| self.ledger_fault(why))? {
            let _ = store.drop_queued_note(&back.id);
            drop(store);
            self.fell_back(vec![row]).await;
        }
        Ok(())
    }

    // ---- the Mac that holds the project ----------------------------------------------------------------------

    /// `hold_note`: a note made on Mac `mac`, held for the first mate of the shared project it names, as a note made here
    /// is. **Taken only where that project holds Armada's own repository, its first mate runs and the note's hold has not
    /// passed**; otherwise answered not taken, and that Mac takes the direct way.
    pub async fn note_from_mac_held(&self, mac: String, note: NoteFromMac) -> Result<NoteTaken, Refusal> {
        let mac = self.mac_named(&mac)?;
        self.start_from_other_mac(Some(&note.project))?;
        let fresh = self.now().epoch_millis().zip(crate::started_jobs::lapses_at(&note.held_at)).is_some_and(|(now, lapses)| now < lapses);
        if !fresh || !self.armadas_projects().contains(&note.project) {
            return Ok(NoteTaken { taken: false });
        }
        let payload = self.encoded(&note)?;
        let mut store = self.store().lock().await;
        if running_in(&store, &note.project).ok().flatten().is_none() {
            return Ok(NoteTaken { taken: false });
        }
        let kind = match note.kind {
            NoteKind::Bug => BUG,
            NoteKind::Annotation => ANNOTATION,
        };
        let row = KeptFirstMateNote {
            title: Some(note.title.clone()),
            words: Some(note.words.clone()),
            payload: Some(payload),
            from_mac: Some(mac),
            ..row_of(&note.id, kind, &note.project, &note.held_at)
        };
        store.hold_first_mate_note(&row).map_err(|why| self.ledger_fault(why))?;
        Ok(NoteTaken { taken: true })
    }

    /// Note `note`'s end, settled or lapsed here, sent to the Mac it was made on, **while its project is still shared**.
    pub(super) async fn note_told_back(&self, note: &str) {
        let Some(row) = self.store().lock().await.first_mate_note(note).ok().flatten() else { return };
        let Some(mac) = row.from_mac.clone().filter(|_| self.project_shared(&row.project)) else { return };
        let back = NoteBack { id: row.note.clone(), settled: settled_of(&row), lapsed_at: row.lapsed_at.clone().filter(|_| row.outcome.is_none()) };
        if let Some(answered) = self.note_act_sent(&mac, &row.note, JobAct::NoteBack(back)).await {
            if !(200..300).contains(&answered.status) {
                let why = self.refusal_passed_on(&mac, answered.status, &answered.body).error().message.clone();
                self.warned("his other Mac did not take what its note's first mate did", format!("{note}: {why}"));
            }
        }
    }
}
