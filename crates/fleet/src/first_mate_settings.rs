//! Each project's settings of the Operator that was taken out on 1 Dec 2026, written once to
//! `<machine>/first-mate/<project>.toml` so the first mate's contract draft can offer them. The rows stay in
//! `project_learned`, since deleting them would be a breaking migration, and nothing reads them any more.
//! `.armada/documents/first-mate.html`.

use std::path::{Path, PathBuf};

use crate::daemon::Fleet;

/// The rows the Operator's settings were kept under, each after `operator.`.
const KEYS: [&str; 14] = [
    "on",
    "model",
    "effort",
    "role",
    "words",
    "prompt",
    "style",
    "tool.start_jobs",
    "tool.merge",
    "tool.end_jobs",
    "tool.file_issues",
    "decisions",
    "name",
    "accent",
];

const PREFIX: &str = "operator.";

/// The role an Operator ran as where its project kept none.
const DEFAULT_ROLE: &str = "partner";

const HEAD: &str = "# The Operator's settings for this project, kept for the first mate's contract draft.\n";

/// A kept word as TOML writes it: `true` and `false` as booleans, anything else as the string it was.
fn value_of(word: &str) -> toml::Value {
    match word {
        "true" => toml::Value::Boolean(true),
        "false" => toml::Value::Boolean(false),
        _ => toml::Value::String(word.to_string()),
    }
}

/// The file for one project: its id, each value it kept, `tool.*` as a table, and the words of its role.
fn written(project: &str, rows: &[(String, String)]) -> Result<String, toml::ser::Error> {
    let mut top = toml::Table::new();
    top.insert("project".into(), project.into());
    let mut tools = toml::Table::new();
    for (key, word) in rows {
        match key.strip_prefix("tool.") {
            Some(tool) => {
                tools.insert(tool.to_string(), value_of(word));
            }
            None => {
                top.insert(key.clone(), value_of(word));
            }
        }
    }
    let role = rows.iter().find(|(key, _)| key == "role").map_or(DEFAULT_ROLE, |(_, word)| word.as_str());
    if let Some(words) = adapters::role_rules(role) {
        top.insert("role_words".into(), words.trim().into());
    }
    if !tools.is_empty() {
        top.insert("tool".into(), toml::Value::Table(tools));
    }
    Ok(format!("{HEAD}{}", toml::to_string(&top)?))
}

/// Write each project's file under `folder` where none is there yet. Answers how many were written.
pub fn kept_under(store: &store::Store, folder: &Path) -> std::io::Result<usize> {
    let rows = store.project_learned_under(PREFIX).map_err(std::io::Error::other)?;
    let mut projects: Vec<(String, Vec<(String, String)>)> = Vec::new();
    for (project, key, word) in rows {
        let Some(key) = key.strip_prefix(PREFIX).filter(|key| KEYS.contains(key)) else { continue };
        match projects.last_mut() {
            Some((last, kept)) if *last == project => kept.push((key.to_string(), word)),
            _ => projects.push((project, vec![(key.to_string(), word)])),
        }
    }
    let mut count = 0;
    for (project, kept) in projects {
        let at = folder.join(format!("{project}.toml"));
        if at.exists() {
            continue;
        }
        let text = written(&project, &kept).map_err(std::io::Error::other)?;
        std::fs::create_dir_all(folder)?;
        std::fs::write(&at, text)?;
        count += 1;
    }
    Ok(count)
}

impl Fleet {
    /// `<machine>/first-mate`: beside the folder the Operator's journal was kept under.
    fn first_mate_folder(&self) -> Option<PathBuf> {
        Path::new(&self.host().operator_journal_dir).parent()?.parent().map(|machine| machine.join("first-mate"))
    }

    /// At start, each project's Operator settings written once for the first mate. Answers how many files were written.
    pub async fn first_mate_settings_kept(&self) -> usize {
        let Some(folder) = self.first_mate_folder() else { return 0 };
        match kept_under(&*self.store().lock().await, &folder) {
            Ok(count) => count,
            Err(why) => {
                self.warned("the Operator's settings were not written for the first mate", why);
                0
            }
        }
    }
}
