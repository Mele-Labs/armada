//! The commands a Requests environment's secrets run: asked of the person on one Job's Needs you, or
//! allowed by him. **An allow is kept against the commands' text**, so one that changes is asked again.
//! Commands only, never a value they print.

use rusqlite::{params, OptionalExtension};

use crate::error::{fault, WriteError};
use crate::open::Store;

/// Where an environment's commands stand. **Spelled as the table keeps it.**
pub mod allow_standing {
    pub const ASKED: &str = "asked";
    pub const ALLOWED: &str = "allowed";
}

/// One environment's commands, as kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptSecretCommands {
    /// The row's id: what the Needs you item is named by.
    pub id: i64,
    pub repository: String,
    pub environment: String,
    /// Each command, in the order written.
    pub commands: Vec<String>,
    pub state: String,
    pub session_id: String,
    pub raised_at: String,
}

fn lines(commands: &[String]) -> String {
    commands.join("\n")
}

fn database(doing: &'static str) -> impl Fn(rusqlite::Error) -> WriteError {
    move |why| WriteError::Database(fault(doing)(why))
}

fn kept(row: &rusqlite::Row<'_>) -> rusqlite::Result<KeptSecretCommands> {
    let commands: String = row.get(3)?;
    Ok(KeptSecretCommands {
        id: row.get(0)?,
        repository: row.get(1)?,
        environment: row.get(2)?,
        commands: commands.lines().map(str::to_string).collect(),
        state: row.get(4)?,
        session_id: row.get(5)?,
        raised_at: row.get(6)?,
    })
}

const COLUMNS: &str = "rowid, repository, environment, commands, state, session_id, raised_at";

impl Store {
    /// The environments of `repository` whose commands are allowed as `commands` reads them now.
    pub fn secret_commands_allowed(&self, repository: &str) -> Result<Vec<(String, Vec<String>)>, WriteError> {
        let doing = "reading the allowed secret commands";
        let mut statement = self
            .conn
            .prepare("SELECT environment, commands FROM secret_command_allows WHERE repository = ?1 AND state = ?2")
            .map_err(database(doing))?;
        let rows = statement
            .query_map(params![repository, allow_standing::ALLOWED], |row| {
                let commands: String = row.get(1)?;
                Ok((row.get::<_, String>(0)?, commands.lines().map(str::to_string).collect()))
            })
            .map_err(database(doing))?;
        rows.collect::<Result<_, _>>().map_err(database(doing))
    }

    /// Ask the person to allow `commands` for `environment`, on `session`'s Needs you. **Nothing
    /// changes where they are allowed as they read, or already asked as they read**: the first Job
    /// to ask holds it. Answers whether a new ask was kept.
    pub fn ask_secret_commands(
        &mut self,
        repository: &str,
        environment: &str,
        commands: &[String],
        session: &str,
        at: &str,
    ) -> Result<bool, WriteError> {
        let doing = "asking to allow secret commands";
        let text = lines(commands);
        let standing: Option<String> = self
            .conn
            .query_row(
                "SELECT state FROM secret_command_allows WHERE repository = ?1 AND environment = ?2 AND commands = ?3",
                params![repository, environment, text],
                |row| row.get(0),
            )
            .optional()
            .map_err(database(doing))?;
        if standing.is_some() {
            return Ok(false);
        }
        self.conn
            .execute(
                "INSERT OR REPLACE INTO secret_command_allows \
                 (repository, environment, commands, state, session_id, raised_at, allowed_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, '')",
                params![repository, environment, text, allow_standing::ASKED, session, at],
            )
            .map_err(database(doing))?;
        Ok(true)
    }

    /// The asks standing on `session`'s Needs you, oldest first.
    pub fn secret_command_asks(&self, session: &str) -> Result<Vec<KeptSecretCommands>, WriteError> {
        let doing = "reading the secret commands asked";
        let mut statement = self
            .conn
            .prepare(&format!(
                "SELECT {COLUMNS} FROM secret_command_allows WHERE session_id = ?1 AND state = ?2 ORDER BY raised_at, rowid"
            ))
            .map_err(database(doing))?;
        let rows = statement.query_map(params![session, allow_standing::ASKED], kept).map_err(database(doing))?;
        rows.collect::<Result<_, _>>().map_err(database(doing))
    }

    /// The ask `id`, whatever it stands at.
    pub fn secret_command_ask(&self, id: i64) -> Result<Option<KeptSecretCommands>, WriteError> {
        self.conn
            .query_row(&format!("SELECT {COLUMNS} FROM secret_command_allows WHERE rowid = ?1"), params![id], kept)
            .optional()
            .map_err(database("reading a secret commands ask"))
    }

    /// Allow the ask `id`. Answers whether it was still asked, so a second answer finds it settled.
    pub fn allow_secret_commands(&mut self, id: i64, at: &str) -> Result<bool, WriteError> {
        self.conn
            .execute(
                "UPDATE secret_command_allows SET state = ?1, allowed_at = ?2 WHERE rowid = ?3 AND state = ?4",
                params![allow_standing::ALLOWED, at, id, allow_standing::ASKED],
            )
            .map(|changed| changed > 0)
            .map_err(database("allowing secret commands"))
    }

    /// Take the ask `id` back, refused: a later send asks again. Answers whether it was still asked.
    pub fn refuse_secret_commands(&mut self, id: i64) -> Result<bool, WriteError> {
        self.conn
            .execute(
                "DELETE FROM secret_command_allows WHERE rowid = ?1 AND state = ?2",
                params![id, allow_standing::ASKED],
            )
            .map(|changed| changed > 0)
            .map_err(database("refusing secret commands"))
    }
}
