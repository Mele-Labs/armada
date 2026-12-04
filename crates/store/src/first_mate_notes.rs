//! The notes and bug reports about Armada held for Armada's first mate, each with what it did with them once it has.
//! A bug report's words are read from the report; an annotation's are kept here, with what its lapse needs.

use rusqlite::{params, OptionalExtension};

use crate::error::{fault, WriteError};
use crate::open::Store;

/// One note held for Armada's first mate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptFirstMateNote {
    /// The note's own id: a bug report's.
    pub note: String,
    /// `bug` for a bug report, `annotation` for a note he left on a screen.
    pub kind: String,
    /// The project whose first mate holds it.
    pub project: String,
    pub held_at: String,
    /// When the first mate was told of it. None until it is.
    pub told_at: Option<String>,
    /// When its lapse was published. None until then.
    pub lapsed_at: Option<String>,
    /// `job`, `issue`, `held`, `dropped` or `merged_into`. None until settled.
    pub outcome: Option<String>,
    /// The Job, the issue, the reason or the note it was merged into.
    pub detail: Option<String>,
    pub settled_at: Option<String>,
    /// The first mate's session that settled it.
    pub settled_by: Option<String>,
    /// An annotation's repository.
    pub manifest: Option<String>,
    /// The send an annotation came in, so its lapse starts one Job for the send. None for one left unsent.
    pub batch: Option<String>,
    /// An annotation's line and words, as the first mate is told them.
    pub title: Option<String>,
    pub words: Option<String>,
    /// What an annotation's lapse needs: the send, encoded, on its batch's first row, or the note's file. On a note from
    /// another Mac, the note as it crossed.
    pub payload: Option<String>,
    /// The Mac it was made on, where that was another: this Mac's first mate holds it for that Mac.
    pub from_mac: Option<String>,
    /// The Mac it was sent to, whose first mate holds it: set on the Mac it was made on.
    pub to_mac: Option<String>,
}

const COLUMNS: &str = "note, kind, project, held_at, told_at, lapsed_at, outcome, detail, settled_at, settled_by, manifest, batch, title, words, payload, from_mac, to_mac";

fn kept(row: &rusqlite::Row<'_>) -> rusqlite::Result<KeptFirstMateNote> {
    Ok(KeptFirstMateNote {
        note: row.get(0)?,
        kind: row.get(1)?,
        project: row.get(2)?,
        held_at: row.get(3)?,
        told_at: row.get(4)?,
        lapsed_at: row.get(5)?,
        outcome: row.get(6)?,
        detail: row.get(7)?,
        settled_at: row.get(8)?,
        settled_by: row.get(9)?,
        manifest: row.get(10)?,
        batch: row.get(11)?,
        title: row.get(12)?,
        words: row.get(13)?,
        payload: row.get(14)?,
        from_mac: row.get(15)?,
        to_mac: row.get(16)?,
    })
}

impl Store {
    /// Hold a note for a first mate. Whether it was held now: a note held already keeps its first row.
    pub fn hold_first_mate_note(&mut self, note: &KeptFirstMateNote) -> Result<bool, WriteError> {
        self.conn
            .execute(
                &format!("INSERT INTO first_mate_notes ({COLUMNS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17) ON CONFLICT DO NOTHING"),
                params![
                    note.note,
                    note.kind,
                    note.project,
                    note.held_at,
                    note.told_at,
                    note.lapsed_at,
                    note.outcome,
                    note.detail,
                    note.settled_at,
                    note.settled_by,
                    note.manifest,
                    note.batch,
                    note.title,
                    note.words,
                    note.payload,
                    note.from_mac,
                    note.to_mac
                ],
            )
            .map(|held| held == 1)
            .map_err(fault("holding a note for a first mate"))
            .map_err(WriteError::Database)
    }

    /// Every note held for a first mate, settled or not, the oldest first.
    pub fn first_mate_notes(&self) -> Result<Vec<KeptFirstMateNote>, WriteError> {
        let doing = "reading the notes held for a first mate";
        let mut statement = self
            .conn
            .prepare(&format!("SELECT {COLUMNS} FROM first_mate_notes ORDER BY held_at, note"))
            .map_err(fault(doing))
            .map_err(WriteError::Database)?;
        let rows = statement.query_map([], kept).map_err(fault(doing)).map_err(WriteError::Database)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(fault(doing)).map_err(WriteError::Database)
    }

    /// One note held for a first mate, by its id.
    pub fn first_mate_note(&self, note: &str) -> Result<Option<KeptFirstMateNote>, WriteError> {
        self.conn
            .query_row(&format!("SELECT {COLUMNS} FROM first_mate_notes WHERE note = ?1"), [note], kept)
            .optional()
            .map_err(fault("reading a note held for a first mate"))
            .map_err(WriteError::Database)
    }

    /// Mark a note told at `at`. Whether it was told now: one told already is not marked again.
    pub fn first_mate_note_told(&mut self, note: &str, at: &str) -> Result<bool, WriteError> {
        self.conn
            .execute("UPDATE first_mate_notes SET told_at = ?2 WHERE note = ?1 AND told_at IS NULL", params![note, at])
            .map(|marked| marked > 0)
            .map_err(fault("marking a note told to a first mate"))
            .map_err(WriteError::Database)
    }

    /// Mark an unsettled note's lapse published at `at`. Whether it was marked now.
    pub fn first_mate_note_lapsed(&mut self, note: &str, at: &str) -> Result<bool, WriteError> {
        self.conn
            .execute(
                "UPDATE first_mate_notes SET lapsed_at = ?2 WHERE note = ?1 AND lapsed_at IS NULL AND outcome IS NULL",
                params![note, at],
            )
            .map(|marked| marked > 0)
            .map_err(fault("marking a note's hold lapsed"))
            .map_err(WriteError::Database)
    }

    /// Settle a note: what was done with it, when and by which session. A later settle replaces an earlier one. Whether
    /// the note was held.
    pub fn settle_first_mate_note(&mut self, note: &str, outcome: &str, detail: Option<&str>, at: &str, by: &str) -> Result<bool, WriteError> {
        self.conn
            .execute(
                "UPDATE first_mate_notes SET outcome = ?2, detail = ?3, settled_at = ?4, settled_by = ?5 WHERE note = ?1",
                params![note, outcome, detail, at, by],
            )
            .map(|settled| settled > 0)
            .map_err(fault("settling a note held for a first mate"))
            .map_err(WriteError::Database)
    }

    /// Queue `act`, a note's crossing to Mac `mac` or its end crossing back, under the note's id `id`. Sent with the acts
    /// queued for that Mac, in one order, and never listed as his.
    pub fn queue_note_act(&mut self, mac: &str, id: &str, at: i64, act: &str) -> Result<i64, WriteError> {
        self.conn
            .execute("INSERT INTO other_mac_project_acts (mac, kind, id, at, act) VALUES (?1, 'note', ?2, ?3, ?4)", params![mac, id, at, act])
            .map_err(fault("queueing a note for another Mac"))
            .map_err(WriteError::Database)?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Take back what waits to cross for note `id`. Whether anything waited.
    pub fn drop_queued_note(&mut self, id: &str) -> Result<bool, WriteError> {
        self.conn
            .execute("DELETE FROM other_mac_project_acts WHERE kind = 'note' AND id = ?1", params![id])
            .map(|dropped| dropped > 0)
            .map_err(fault("taking back a note queued for another Mac"))
            .map_err(WriteError::Database)
    }
}
