//! Two Jobs that write the same files, and the order they settled for each. `docs/concepts/fleet.md`, *Claims a Job holds*.

use rusqlite::params;

use crate::error::{fault, WriteError};
use crate::open::Store;

/// How a clash stands, as the table names it.
pub mod standing {
    /// The two agreed, with `settle_clash`.
    pub const AGREED: &str = "agreed";
    /// The person chose which lands first.
    pub const RULED: &str = "ruled";
    /// Raised to the person and not chosen yet.
    pub const WAITING: &str = "waiting";
}

/// One order between a pair, and the files it holds. A pair keeps one for each order it has: a file is in one of them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptClash {
    /// The two session ids, sorted.
    pub pair: [String; 2],
    /// The Job that settled or raised it last.
    pub recorded_by: String,
    /// Each Job's title, in the order of `pair`.
    pub titles: [String; 2],
    pub files: Vec<String>,
    pub standing: String,
    /// The session that lands first. `None` where both go on, or while it waits.
    pub first: Option<String>,
    pub why: String,
    pub at: String,
}

impl KeptClash {
    /// The two of `one` and `other`, sorted as the table keys them.
    pub fn pair_of(one: &str, other: &str) -> [String; 2] {
        let mut pair = [one.to_string(), other.to_string()];
        pair.sort();
        pair
    }

    /// What keys this order among the pair's: the session that lands first, `both` where both go on, `waiting` while it
    /// waits on the person.
    pub fn order(&self) -> &str {
        match (self.standing.as_str(), self.first.as_deref()) {
            (standing::WAITING, _) => standing::WAITING,
            (_, Some(first)) => first,
            (_, None) => BOTH,
        }
    }

    /// Whether the pair settled `path`: agreed or ruled on it, or on a folder that holds it.
    pub fn settles(&self, path: &str) -> bool {
        self.standing != standing::WAITING && self.files.iter().any(|file| path == file || path.strip_prefix(file.as_str()).is_some_and(|rest| rest.starts_with('/')))
    }
}

/// The order where both go on.
const BOTH: &str = "both";

const COLUMNS: &str = "pair_a, pair_b, recorded_by, a_title, b_title, files, standing, first, why, at";

fn failed(doing: &'static str) -> impl Fn(rusqlite::Error) -> WriteError {
    move |why| WriteError::Database(fault(doing)(why))
}

fn kept(row: &rusqlite::Row<'_>) -> rusqlite::Result<KeptClash> {
    Ok(KeptClash {
        pair: [row.get(0)?, row.get(1)?],
        recorded_by: row.get(2)?,
        titles: [row.get(3)?, row.get(4)?],
        files: serde_json::from_str(&row.get::<_, String>(5)?).unwrap_or_default(),
        standing: row.get(6)?,
        first: row.get(7)?,
        why: row.get(8)?,
        at: row.get(9)?,
    })
}

fn files_of(clash: &KeptClash) -> String {
    serde_json::to_string(&clash.files).unwrap_or_else(|_| String::from("[]"))
}

impl Store {
    /// Keep `clash` as the pair's order for its files: they join the files its order already holds, and leave the
    /// pair's other orders, an order left with none going. Answered with the order as kept.
    pub fn put_job_clash(&mut self, clash: &KeptClash) -> Result<KeptClash, WriteError> {
        let doing = "keeping the order two Jobs settled";
        let held = self.job_clashes_between(&clash.pair[0], &clash.pair[1])?;
        let tx = self.conn.transaction().map_err(failed(doing))?;
        let mut merged = clash.clone();
        for before in held {
            if before.order() == clash.order() {
                merged.files = before.files.iter().chain(clash.files.iter().filter(|file| !before.files.contains(file))).cloned().collect();
                continue;
            }
            let left: Vec<String> = before.files.iter().filter(|file| !clash.files.contains(file)).cloned().collect();
            if left.len() == before.files.len() {
                continue;
            }
            match left.is_empty() {
                true => tx.execute("DELETE FROM job_clash_orders WHERE pair_a = ?1 AND pair_b = ?2 AND ord = ?3", params![before.pair[0], before.pair[1], before.order()]),
                false => tx.execute(
                    "UPDATE job_clash_orders SET files = ?4 WHERE pair_a = ?1 AND pair_b = ?2 AND ord = ?3",
                    params![before.pair[0], before.pair[1], before.order(), files_of(&KeptClash { files: left, ..before.clone() })],
                ),
            }
            .map_err(failed(doing))?;
        }
        tx.execute(
            &format!("INSERT OR REPLACE INTO job_clash_orders (ord, {COLUMNS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)"),
            params![merged.order(), merged.pair[0], merged.pair[1], merged.recorded_by, merged.titles[0], merged.titles[1], files_of(&merged), merged.standing, merged.first, merged.why, merged.at],
        )
        .map_err(failed(doing))?;
        tx.commit().map_err(failed(doing))?;
        Ok(merged)
    }

    /// The orders between `one` and `other`, either way round, oldest first.
    pub fn job_clashes_between(&self, one: &str, other: &str) -> Result<Vec<KeptClash>, WriteError> {
        let doing = "reading the order two Jobs settled";
        let [a, b] = KeptClash::pair_of(one, other);
        let mut statement =
            self.conn.prepare(&format!("SELECT {COLUMNS} FROM job_clash_orders WHERE pair_a = ?1 AND pair_b = ?2 ORDER BY at, ord")).map_err(failed(doing))?;
        let rows = statement.query_map(params![a, b], kept).map_err(failed(doing))?;
        rows.collect::<Result<_, _>>().map_err(failed(doing))
    }

    /// Drop every clash `session` is one of two in, as its Job ended: no Job can settle one with it.
    pub fn forget_job_clashes_of(&mut self, session: &str) -> Result<usize, WriteError> {
        self.conn
            .execute("DELETE FROM job_clash_orders WHERE pair_a = ?1 OR pair_b = ?1", [session])
            .map_err(failed("dropping the clashes of a Job that ended"))
    }

    /// Every clash `session` is one of two in, oldest first.
    pub fn job_clashes_of(&self, session: &str) -> Result<Vec<KeptClash>, WriteError> {
        let doing = "reading the order two Jobs settled";
        let mut statement = self
            .conn
            .prepare(&format!("SELECT {COLUMNS} FROM job_clash_orders WHERE pair_a = ?1 OR pair_b = ?1 ORDER BY at, pair_a, pair_b, ord"))
            .map_err(failed(doing))?;
        let rows = statement.query_map([session], kept).map_err(failed(doing))?;
        rows.collect::<Result<_, _>>().map_err(failed(doing))
    }
}
