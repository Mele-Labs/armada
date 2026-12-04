//! The `look.pinned:` and `look.decisions:` blocks of a project's file. `docs/practices/protocol/projects.md`,
//! *Pinned commands* and *Open decisions*. **Read as the metrics are**: every fault named with its key, an empty list
//! none, and an id the project's own.

use core_model::{PinnedAsks, PinnedCommand, PinnedInput, PinnedPlace, ProjectDecision};
use serde_yaml_ng::{Mapping, Value};

use crate::error::{Fault, Refusal};
use crate::yaml::{self, Table};

const PINNED: &[&str] = &["id", "title", "repository", "run", "inputs", "runs_in", "asks", "dry_run"];
const INPUT: &[&str] = &["name", "label", "choices", "default"];
const PLACE: &[&str] = &["kind", "branch_input"];
const PLACES: &[&str] = &["checkout", "branch_copy"];
const ASKS: &[(&str, PinnedAsks)] = &[("first_run", PinnedAsks::FirstRun), ("every_run", PinnedAsks::EveryRun)];
const ASKS_WORDS: &[&str] = &["first_run", "every_run"];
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
    let inputs = match table.optional("inputs") {
        Some(Value::Sequence(items)) if items.is_empty() => Vec::new(),
        Some(value) => yaml::list(&table.at("inputs"), value, out).unwrap_or_default().into_iter().filter_map(|(at, item)| read_input(&at, item, out)).collect(),
        None => Vec::new(),
    };
    let runs_in = table.optional("runs_in").map(|value| read_place(&table.at("runs_in"), value, out));
    let asks = table.optional("asks").map(|value| yaml::word(&table.at("asks"), value, ASKS, ASKS_WORDS, ASKS_WORDS, out));
    let dry_run = table.optional("dry_run").map(|value| yaml::text(&table.at("dry_run"), value, out));
    table.close(PINNED, out);
    Some(PinnedCommand { id: id?, title: title?, repository: repository?, run: run?, inputs, runs_in: runs_in.flatten(), asks: asks.flatten(), dry_run: dry_run.flatten() })
}

/// Text, or a number written bare, as a choice such as `10` is.
fn value_text(key: &str, value: &Value, out: &mut Vec<Refusal>) -> Option<String> {
    match value {
        Value::Number(number) => Some(number.to_string()),
        other => yaml::text(key, other, out),
    }
}

fn read_input(key: &str, root: &Value, out: &mut Vec<Refusal>) -> Option<PinnedInput> {
    let mut table = Table::open(key, root, out)?;
    let name = table.required("name", out).and_then(|value| yaml::text(&table.at("name"), value, out));
    let label = table.required("label", out).and_then(|value| yaml::text(&table.at("label"), value, out));
    let choices = match table.optional("choices") {
        Some(Value::Sequence(items)) if items.is_empty() => Vec::new(),
        Some(value) => yaml::list(&table.at("choices"), value, out).unwrap_or_default().into_iter().filter_map(|(at, item)| value_text(&at, item, out)).collect(),
        None => Vec::new(),
    };
    let default = table.optional("default").and_then(|value| value_text(&table.at("default"), value, out));
    table.close(INPUT, out);
    Some(PinnedInput { name: name?, label: label?, choices, default })
}

fn read_place(key: &str, root: &Value, out: &mut Vec<Refusal>) -> Option<PinnedPlace> {
    let mut table = Table::open(key, root, out)?;
    let kind = table.required("kind", out).and_then(|value| yaml::text(&table.at("kind"), value, out));
    let branch_input = table.optional("branch_input").and_then(|value| yaml::text(&table.at("branch_input"), value, out));
    let at = table.at("kind");
    table.close(PLACE, out);
    match kind?.as_str() {
        "checkout" => Some(PinnedPlace::Checkout),
        "branch_copy" => match branch_input {
            Some(branch_input) => Some(PinnedPlace::BranchCopy { branch_input }),
            None => {
                out.push(Refusal::new(format!("{key}.branch_input"), Fault::Missing));
                None
            }
        },
        other => {
            out.push(Refusal::new(at, Fault::NotInTheSchema { value: other.to_string(), legal: PLACES }));
            None
        }
    }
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
                if !one.inputs.is_empty() {
                    written.insert(text("inputs"), Value::Sequence(one.inputs.iter().map(input_value).collect()));
                }
                if let Some(place) = &one.runs_in {
                    let mut kept = Mapping::new();
                    match place {
                        PinnedPlace::Checkout => {
                            kept.insert(text("kind"), text("checkout"));
                        }
                        PinnedPlace::BranchCopy { branch_input } => {
                            kept.insert(text("kind"), text("branch_copy"));
                            kept.insert(text("branch_input"), text(branch_input));
                        }
                    }
                    written.insert(text("runs_in"), Value::Mapping(kept));
                }
                if let Some(asks) = one.asks {
                    written.insert(text("asks"), text(if asks == PinnedAsks::EveryRun { "every_run" } else { "first_run" }));
                }
                if let Some(dry_run) = &one.dry_run {
                    written.insert(text("dry_run"), text(dry_run));
                }
                Value::Mapping(written)
            })
            .collect(),
    )
}

fn input_value(one: &PinnedInput) -> Value {
    let mut written = Mapping::new();
    written.insert(text("name"), text(&one.name));
    written.insert(text("label"), text(&one.label));
    if !one.choices.is_empty() {
        written.insert(text("choices"), Value::Sequence(one.choices.iter().map(|choice| text(choice)).collect()));
    }
    if let Some(default) = &one.default {
        written.insert(text("default"), text(default));
    }
    Value::Mapping(written)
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
