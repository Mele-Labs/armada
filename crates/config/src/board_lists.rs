//! The `look.pinned:` and `look.decisions:` blocks of a project's file. `docs/practices/protocol/projects.md`,
//! *Pinned commands* and *Open decisions*. **Read as the metrics are**: every fault named with its key, an empty list
//! none, and an id the project's own.

use core_model::{PinnedCommand, ProjectDecision};
use serde_yaml_ng::{Mapping, Value};

use crate::error::{Fault, Refusal};
use crate::yaml::{self, Table};

const PINNED: &[&str] = &["id", "title", "repository", "run"];
const DECISION: &[&str] = &["id", "question", "noted_by", "noted_at", "outcome", "settled_by", "settled_at"];
const UNIQUE: &[&str] = &["an id no other entry of the list has"];

/// The list at `key`, each item read by `one`, **no id twice**.
fn read_list<T>(
    key: &str,
    root: &Value,
    out: &mut Vec<Refusal>,
    one: impl Fn(&str, &Value, &mut Vec<Refusal>) -> Option<T>,
    id: impl Fn(&T) -> &str,
) -> Vec<T> {
    if matches!(root, Value::Sequence(items) if items.is_empty()) {
        return Vec::new();
    }
    let Some(items) = yaml::list(key, root, out) else { return Vec::new() };
    let mut held: Vec<T> = Vec::new();
    for (at, item) in items {
        let Some(read) = one(&at, item, out) else { continue };
        if held.iter().any(|already| id(already) == id(&read)) {
            out.push(Refusal::new(format!("{at}.id"), Fault::NotInTheSchema { value: id(&read).to_string(), legal: UNIQUE }));
            continue;
        }
        held.push(read);
    }
    held
}

pub(crate) fn read_pinned(key: &str, root: &Value, out: &mut Vec<Refusal>) -> Vec<PinnedCommand> {
    read_list(key, root, out, read_pinned_one, |one| one.id.as_str())
}

pub(crate) fn read_decisions(key: &str, root: &Value, out: &mut Vec<Refusal>) -> Vec<ProjectDecision> {
    read_list(key, root, out, read_decision, |one| one.id.as_str())
}

fn read_pinned_one(key: &str, root: &Value, out: &mut Vec<Refusal>) -> Option<PinnedCommand> {
    let mut table = Table::open(key, root, out)?;
    let mut needed = |name: &str, out: &mut Vec<Refusal>| {
        let at = table.at(name);
        table.required(name, out).and_then(|value| yaml::text(&at, value, out))
    };
    let (id, title, repository, run) = (needed("id", out), needed("title", out), needed("repository", out), needed("run", out));
    table.close(PINNED, out);
    Some(PinnedCommand { id: id?, title: title?, repository: repository?, run: run? })
}

fn read_decision(key: &str, root: &Value, out: &mut Vec<Refusal>) -> Option<ProjectDecision> {
    let mut table = Table::open(key, root, out)?;
    let mut text = |name: &str, needed: bool, out: &mut Vec<Refusal>| {
        let at = table.at(name);
        let value = if needed { table.required(name, out) } else { table.optional(name) };
        value.and_then(|value| yaml::text(&at, value, out))
    };
    let (id, question, noted_by, noted_at) = (text("id", true, out), text("question", true, out), text("noted_by", true, out), text("noted_at", true, out));
    let (outcome, settled_by, settled_at) = (text("outcome", false, out), text("settled_by", false, out), text("settled_at", false, out));
    table.close(DECISION, out);
    Some(ProjectDecision { id: id?, question: question?, noted_by: noted_by?, noted_at: noted_at?, outcome, settled_by, settled_at })
}

fn text(written: &str) -> Value {
    Value::String(written.to_string())
}

/// The pinned commands as YAML, in the order held.
pub(crate) fn pinned_value(pinned: &[PinnedCommand]) -> Value {
    Value::Sequence(
        pinned
            .iter()
            .map(|one| {
                let mut written = Mapping::new();
                for (name, held) in [("id", &one.id), ("title", &one.title), ("repository", &one.repository), ("run", &one.run)] {
                    written.insert(text(name), text(held));
                }
                Value::Mapping(written)
            })
            .collect(),
    )
}

/// The decisions as YAML, in the order noted.
pub(crate) fn decisions_value(decisions: &[ProjectDecision]) -> Value {
    Value::Sequence(
        decisions
            .iter()
            .map(|one| {
                let mut written = Mapping::new();
                for (name, held) in [("id", &one.id), ("question", &one.question), ("noted_by", &one.noted_by), ("noted_at", &one.noted_at)] {
                    written.insert(text(name), text(held));
                }
                for (name, held) in [("outcome", &one.outcome), ("settled_by", &one.settled_by), ("settled_at", &one.settled_at)] {
                    if let Some(held) = held {
                        written.insert(text(name), text(held));
                    }
                }
                Value::Mapping(written)
            })
            .collect(),
    )
}
