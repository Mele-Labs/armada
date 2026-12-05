//! Standing rules Fleet keeps for every Job, and which Job was told which, so each is told once.

use core_model::Timestamp;

use crate::error::{fault, WriteError};
use crate::open::Store;

/// One rule, as kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StandingRule {
    pub id: String,
    pub text: String,
    pub added_by: String,
    pub added_at: String,
    pub retired_at: Option<String>,
}

fn read(row: &rusqlite::Row<'_>) -> rusqlite::Result<StandingRule> {
    Ok(StandingRule { id: row.get(0)?, text: row.get(1)?, added_by: row.get(2)?, added_at: row.get(3)?, retired_at: row.get(4)? })
}

impl Store {
    /// Keep a new active rule. **`false` where `id` is kept already.**
    pub fn add_standing_rule(&mut self, id: &str, text: &str, added_by: &str, at: &Timestamp) -> Result<bool, WriteError> {
        self.conn
            .execute(
                "INSERT INTO standing_rules (id, text, added_by, added_at) VALUES (?1, ?2, ?3, ?4) ON CONFLICT DO NOTHING",
                (id, text, added_by, at.as_str()),
            )
            .map(|kept| kept == 1)
            .map_err(fault("keeping a standing rule"))
            .map_err(WriteError::Database)
    }

    /// Retire a rule. **`false` where it is not kept or was retired already.**
    pub fn retire_standing_rule(&mut self, id: &str, at: &Timestamp) -> Result<bool, WriteError> {
        self.conn
            .execute("UPDATE standing_rules SET retired_at = ?2 WHERE id = ?1 AND retired_at IS NULL", (id, at.as_str()))
            .map(|changed| changed == 1)
            .map_err(fault("retiring a standing rule"))
            .map_err(WriteError::Database)
    }

    /// One rule, retired or not.
    pub fn standing_rule(&self, id: &str) -> Result<Option<StandingRule>, WriteError> {
        Ok(self.rules("SELECT id, text, added_by, added_at, retired_at FROM standing_rules WHERE id = ?1", [id])?.into_iter().next())
    }

    /// The rules not retired, oldest first.
    pub fn list_active_standing_rules(&self) -> Result<Vec<StandingRule>, WriteError> {
        self.rules("SELECT id, text, added_by, added_at, retired_at FROM standing_rules WHERE retired_at IS NULL ORDER BY added_at, id", [])
    }

    /// The active rules `session` was not told, oldest first.
    pub fn standing_rules_untold(&self, session: &str) -> Result<Vec<StandingRule>, WriteError> {
        self.rules(
            "SELECT id, text, added_by, added_at, retired_at FROM standing_rules r WHERE retired_at IS NULL \
             AND NOT EXISTS (SELECT 1 FROM standing_rules_told t WHERE t.rule_id = r.id AND t.session_id = ?1) \
             ORDER BY added_at, id",
            [session],
        )
    }

    /// Whether `session` was told `rule`.
    pub fn standing_rule_told(&self, session: &str, rule: &str) -> Result<bool, WriteError> {
        self.conn
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM standing_rules_told WHERE session_id = ?1 AND rule_id = ?2)",
                (session, rule),
                |row| row.get::<_, bool>(0),
            )
            .map_err(fault("reading whether a Job was told a standing rule"))
            .map_err(WriteError::Database)
    }

    /// Keep that `session` was told `rule`.
    pub fn keep_standing_rule_told(&mut self, session: &str, rule: &str, at: &Timestamp) -> Result<(), WriteError> {
        self.conn
            .execute(
                "INSERT INTO standing_rules_told (rule_id, session_id, told_at) VALUES (?1, ?2, ?3) ON CONFLICT DO NOTHING",
                (rule, session, at.as_str()),
            )
            .map(|_| ())
            .map_err(fault("keeping that a Job was told a standing rule"))
            .map_err(WriteError::Database)
    }

    fn rules<P: rusqlite::Params>(&self, sql: &str, params: P) -> Result<Vec<StandingRule>, WriteError> {
        let doing = "listing standing rules";
        let mut statement = self.conn.prepare(sql).map_err(fault(doing)).map_err(WriteError::Database)?;
        let rows = statement.query_map(params, read).map_err(fault(doing)).map_err(WriteError::Database)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(fault(doing)).map_err(WriteError::Database)
    }
}
