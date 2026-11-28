//! The person's Your turn queue and the Operator's page state. Written by `fleet::operator`, whose
//! words the text columns hold.

use rusqlite::params;

use crate::error::{fault, WriteError};
use crate::open::Store;

/// One item that waits on the person, as it was raised.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeptTurn {
    /// The row's number, once kept. Ignored as it is kept.
    pub n: i64,
    /// The Job whose list holds the item. Empty where no Job does.
    pub session: String,
    /// The item's id on its list.
    pub item: String,
    pub manifest_id: String,
    /// The Job's title.
    pub job: Option<String>,
    /// What the Operator would do itself, as against a decision that is the person's.
    pub go_ahead: bool,
    /// `ipc::WaitingItem`, as JSON.
    pub body: String,
    pub read_text: Option<String>,
    pub pick: Option<String>,
    /// Which Then the Operator picks, on a go-ahead to file an issue.
    pub then_pick: Option<String>,
    /// The order the person left it in. Assigned as it is kept.
    pub ord: i64,
    pub raised_at: String,
    /// Last in the queue until this instant.
    pub later_until: Option<String>,
    /// The last press on it.
    pub answer: Option<String>,
    pub settled_at: Option<String>,
    /// When the item left its list. Until then the row stands for it, settled or not.
    pub left_at: Option<String>,
    /// The call that read it.
    pub call: Option<String>,
    /// What it followed, as the JSON of the citation Fleet checked: the person's answer to the same
    /// question in the project, or a setting of his. Since 13 Nov 2026.
    pub follows: Option<String>,
    /// When the person took a precedent ruling back, which left its question to him. Since 13 Nov 2026.
    pub undone_at: Option<String>,
    /// `ipc::OperatorCard`, as JSON, on a card the Operator's own session raised. Since 14 Nov 2026.
    pub card: Option<String>,
    /// The option he pressed on a card, while it is worked on or after it came back. Since 14 Nov 2026.
    pub picked: Option<String>,
    pub picked_at: Option<String>,
    /// What the Operator reported doing on a picked card, a JSON array of `{at, said}`. Since 14 Nov 2026.
    pub steps: Option<String>,
    /// Why a picked card came back to the front, and when. Since 14 Nov 2026.
    pub returned_why: Option<String>,
    pub returned_at: Option<String>,
    /// The project of the Operator the item belongs to: the project of the session that raised a card. Absent on an item Fleet raised.
    pub project: Option<String>,
}

/// What the page remembers between two looks.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeptPage {
    /// When Bridge's window was last in front.
    pub seen_at: Option<String>,
    /// When the person last looked: what the digest counts from.
    pub looked_at: Option<String>,
    /// The page's one line.
    pub top: Option<String>,
    pub top_at: Option<String>,
}

const COLUMNS: &str = "n, session, item, manifest_id, job, go_ahead, body, read_text, pick, then_pick, ord, raised_at, later_until, answer, settled_at, left_at, call, follows, undone_at, card, picked, picked_at, steps, returned_why, returned_at, project";

fn row_of(row: &rusqlite::Row<'_>) -> rusqlite::Result<KeptTurn> {
    Ok(KeptTurn {
        n: row.get(0)?,
        session: row.get(1)?,
        item: row.get(2)?,
        manifest_id: row.get(3)?,
        job: row.get(4)?,
        go_ahead: row.get(5)?,
        body: row.get(6)?,
        read_text: row.get(7)?,
        pick: row.get(8)?,
        then_pick: row.get(9)?,
        ord: row.get(10)?,
        raised_at: row.get(11)?,
        later_until: row.get(12)?,
        answer: row.get(13)?,
        settled_at: row.get(14)?,
        left_at: row.get(15)?,
        call: row.get(16)?,
        follows: row.get(17)?,
        undone_at: row.get(18)?,
        card: row.get(19)?,
        picked: row.get(20)?,
        picked_at: row.get(21)?,
        steps: row.get(22)?,
        returned_why: row.get(23)?,
        returned_at: row.get(24)?,
        project: row.get(25)?,
    })
}

fn failed(doing: &'static str) -> impl FnOnce(rusqlite::Error) -> WriteError {
    move |cause| WriteError::Database(fault(doing)(cause))
}

impl Store {
    /// Keep one item, last in the order. `None` where the same item stands already, open or answered.
    pub fn add_operator_turn(&mut self, one: &KeptTurn) -> Result<Option<i64>, WriteError> {
        let doing = "keeping an item of the person's Your turn";
        let ord: i64 = self.conn.query_row("SELECT coalesce(max(ord), 0) + 1 FROM operator_turn", [], |row| row.get(0)).map_err(failed(doing))?;
        let kept = self.conn.execute(
            "INSERT OR IGNORE INTO operator_turn (session, item, manifest_id, job, go_ahead, body, read_text, pick, then_pick, ord, raised_at, later_until, answer, settled_at, left_at, call, follows, card, project) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19)",
            params![one.session, one.item, one.manifest_id, one.job, one.go_ahead, one.body, one.read_text, one.pick, one.then_pick, ord, one.raised_at, one.later_until, one.answer, one.settled_at, one.left_at, one.call, one.follows, one.card, one.project],
        );
        match kept.map_err(failed(doing))? {
            0 => Ok(None),
            _ => Ok(Some(self.conn.last_insert_rowid())),
        }
    }

    fn turn_read(&self, sql: &str, args: impl rusqlite::Params) -> Result<Vec<KeptTurn>, WriteError> {
        let doing = "reading the person's Your turn";
        let mut statement = self.conn.prepare(sql).map_err(failed(doing))?;
        let rows = statement.query_map(args, row_of).map_err(failed(doing))?;
        rows.collect::<Result<_, _>>().map_err(failed(doing))
    }

    /// The precedent ruling `n` taken back at `at`. `false` where it was not a precedent ruling or was taken back already.
    pub fn undo_operator_turn(&mut self, n: i64, at: &str) -> Result<bool, WriteError> {
        self.conn
            .execute("UPDATE operator_turn SET undone_at = ?2 WHERE n = ?1 AND answer = 'precedent' AND undone_at IS NULL", params![n, at])
            .map(|changed| changed > 0)
            .map_err(failed("taking back a ruling of the Operator"))
    }

    /// The precedent rulings of `session` the person took back, oldest first.
    pub fn operator_turn_undone_of(&self, session: &str) -> Result<Vec<KeptTurn>, WriteError> {
        self.turn_read(&format!("SELECT {COLUMNS} FROM operator_turn WHERE session = ?1 AND answer = 'precedent' AND undone_at IS NOT NULL ORDER BY n"), params![session])
    }

    /// Every item still waiting, in the order the person left them.
    pub fn operator_turn_open(&self) -> Result<Vec<KeptTurn>, WriteError> {
        self.turn_read(&format!("SELECT {COLUMNS} FROM operator_turn WHERE settled_at IS NULL ORDER BY ord, n"), params![])
    }

    /// Every item whose row still stands for it: open, or answered and still on its list.
    pub fn operator_turn_present(&self) -> Result<Vec<KeptTurn>, WriteError> {
        self.turn_read(&format!("SELECT {COLUMNS} FROM operator_turn WHERE left_at IS NULL ORDER BY ord, n"), params![])
    }

    /// Item `n` left its list at `at`: it is settled too, if it was not. `false` where it had left already.
    pub fn leave_operator_turn(&mut self, n: i64, at: &str) -> Result<bool, WriteError> {
        self.conn
            .execute("UPDATE operator_turn SET left_at = ?2, settled_at = coalesce(settled_at, ?2) WHERE n = ?1 AND left_at IS NULL", params![n, at])
            .map(|changed| changed > 0)
            .map_err(failed("settling an item of the person's Your turn that left its list"))
    }

    /// Item `n`, open or settled.
    pub fn operator_turn_item(&self, n: i64) -> Result<Option<KeptTurn>, WriteError> {
        Ok(self.turn_read(&format!("SELECT {COLUMNS} FROM operator_turn WHERE n = ?1"), params![n])?.into_iter().next())
    }

    /// Every item settled at or after `since`, newest first.
    pub fn operator_turn_settled_since(&self, since: &str) -> Result<Vec<KeptTurn>, WriteError> {
        self.turn_read(&format!("SELECT {COLUMNS} FROM operator_turn WHERE settled_at >= ?1 ORDER BY settled_at DESC, n DESC"), params![since])
    }

    /// Item `n` settled at `at`, with the press that settled it, which leaves the last press where it
    /// is `None`. `false` where it was settled already.
    pub fn settle_operator_turn(&mut self, n: i64, at: &str, answer: Option<&str>) -> Result<bool, WriteError> {
        self.conn
            .execute("UPDATE operator_turn SET settled_at = ?2, answer = coalesce(?3, answer) WHERE n = ?1 AND settled_at IS NULL", params![n, at, answer])
            .map(|changed| changed > 0)
            .map_err(failed("settling an item of the person's Your turn"))
    }

    /// The press on open item `n` that leaves it open, such as a Yes that opens a walk.
    pub fn answer_operator_turn(&mut self, n: i64, answer: &str) -> Result<bool, WriteError> {
        self.conn
            .execute("UPDATE operator_turn SET answer = ?2 WHERE n = ?1 AND settled_at IS NULL", params![n, answer])
            .map(|changed| changed > 0)
            .map_err(failed("keeping a press on an item of the person's Your turn"))
    }

    /// What open card `n` says: its body, the read and the pick. `false` where it is settled or not there.
    pub fn revise_operator_turn(&mut self, n: i64, body: &str, read_text: Option<&str>, pick: Option<&str>) -> Result<bool, WriteError> {
        self.conn
            .execute("UPDATE operator_turn SET body = ?2, read_text = ?3, pick = ?4 WHERE n = ?1 AND settled_at IS NULL", params![n, body, read_text, pick])
            .map(|changed| changed > 0)
            .map_err(failed("revising a card of the person's Your turn"))
    }

    /// What open card `n` carries, `ipc::OperatorCard` as JSON. `false` where it is settled or not there.
    pub fn revise_operator_card(&mut self, n: i64, card: &str) -> Result<bool, WriteError> {
        self.conn
            .execute("UPDATE operator_turn SET card = ?2 WHERE n = ?1 AND settled_at IS NULL", params![n, card])
            .map(|changed| changed > 0)
            .map_err(failed("revising a card of the person's Your turn"))
    }

    /// Open card `n` picked with `option` at `at`: what came back before is cleared and so are the steps.
    /// `false` where it is settled, not there, or picked and not come back.
    pub fn pick_operator_turn(&mut self, n: i64, option: &str, at: &str) -> Result<bool, WriteError> {
        self.conn
            .execute(
                "UPDATE operator_turn SET picked = ?2, picked_at = ?3, answer = 'pressed:' || ?2, steps = NULL, returned_why = NULL, returned_at = NULL \
                 WHERE n = ?1 AND settled_at IS NULL AND (picked_at IS NULL OR returned_at IS NOT NULL)",
                params![n, option, at],
            )
            .map(|changed| changed > 0)
            .map_err(failed("keeping a pick on a card of the person's Your turn"))
    }

    /// One step `said` at `at` added to picked card `n`. `false` where it is not picked and open.
    pub fn step_operator_turn(&mut self, n: i64, at: &str, said: &str) -> Result<bool, WriteError> {
        self.conn
            .execute(
                "UPDATE operator_turn SET steps = json_insert(coalesce(steps, '[]'), '$[#]', json_object('at', ?2, 'said', ?3)) \
                 WHERE n = ?1 AND settled_at IS NULL AND picked_at IS NOT NULL AND returned_at IS NULL",
                params![n, at, said],
            )
            .map(|changed| changed > 0)
            .map_err(failed("keeping a step on a card of the person's Your turn"))
    }

    /// Picked card `n` back in front at `at`, for `why`. `false` where it is not picked and open.
    pub fn return_operator_turn(&mut self, n: i64, why: &str, at: &str) -> Result<bool, WriteError> {
        self.conn
            .execute(
                "UPDATE operator_turn SET returned_why = ?2, returned_at = ?3 WHERE n = ?1 AND settled_at IS NULL AND picked_at IS NOT NULL AND returned_at IS NULL",
                params![n, why, at],
            )
            .map(|changed| changed > 0)
            .map_err(failed("returning a card to the front of the person's Your turn"))
    }

    /// The open cards picked at or before `by` that have not come back.
    pub fn operator_turn_picked_by(&self, by: &str) -> Result<Vec<KeptTurn>, WriteError> {
        self.turn_read(&format!("SELECT {COLUMNS} FROM operator_turn WHERE settled_at IS NULL AND picked_at <= ?1 AND returned_at IS NULL ORDER BY picked_at, n"), params![by])
    }

    /// Open item `n` goes last until `until`.
    pub fn later_operator_turn(&mut self, n: i64, until: &str) -> Result<bool, WriteError> {
        self.conn
            .execute("UPDATE operator_turn SET later_until = ?2 WHERE n = ?1 AND settled_at IS NULL", params![n, until])
            .map(|changed| changed > 0)
            .map_err(failed("putting an item of the person's Your turn last"))
    }

    /// The open items `ids` go first, in that order, and the rest after them as they were.
    pub fn order_operator_turn(&mut self, ids: &[i64]) -> Result<(), WriteError> {
        let doing = "ordering the person's Your turn";
        let tx = self.conn.transaction().map_err(failed(doing))?;
        let rest: Vec<i64> = {
            let mut statement = tx.prepare("SELECT n FROM operator_turn WHERE settled_at IS NULL ORDER BY ord, n").map_err(failed(doing))?;
            let rows = statement.query_map([], |row| row.get::<_, i64>(0)).map_err(failed(doing))?;
            rows.collect::<Result<Vec<_>, _>>().map_err(failed(doing))?
        };
        let named: Vec<i64> = ids.iter().copied().filter(|id| rest.contains(id)).collect();
        let order = named.iter().chain(rest.iter().filter(|n| !named.contains(n)));
        for (at, n) in order.enumerate() {
            tx.execute("UPDATE operator_turn SET ord = ?2 WHERE n = ?1", params![n, i64::try_from(at).unwrap_or(0) + 1]).map_err(failed(doing))?;
        }
        tx.commit().map_err(failed(doing))
    }

    /// What the page remembers.
    pub fn operator_page(&self) -> Result<KeptPage, WriteError> {
        let doing = "reading the Operator's page";
        let mut statement = self.conn.prepare("SELECT seen_at, looked_at, top, top_at FROM operator_page WHERE id = 1").map_err(failed(doing))?;
        let mut rows = statement
            .query_map([], |row| Ok(KeptPage { seen_at: row.get(0)?, looked_at: row.get(1)?, top: row.get(2)?, top_at: row.get(3)? }))
            .map_err(failed(doing))?;
        Ok(rows.next().transpose().map_err(failed(doing))?.unwrap_or_default())
    }

    /// Keep what the page remembers, whole.
    pub fn keep_operator_page(&mut self, page: &KeptPage) -> Result<(), WriteError> {
        self.conn
            .execute(
                "INSERT INTO operator_page (id, seen_at, looked_at, top, top_at) VALUES (1, ?1, ?2, ?3, ?4) \
                 ON CONFLICT (id) DO UPDATE SET seen_at = ?1, looked_at = ?2, top = ?3, top_at = ?4",
                params![page.seen_at, page.looked_at, page.top, page.top_at],
            )
            .map(|_| ())
            .map_err(failed("keeping the Operator's page"))
    }
}
