//! The Do of a rule file: each item is one act, named by its kind, and takes the keys of that kind
//! and no others. The kinds are the words an autonomy default is set against.

use std::collections::BTreeMap;

use core_model::rule::{Act, ActKind, ForgeWrite, Narrowing, ReviewToolPick, ReviewTrigger, TrackerWrite, Words};
use core_model::StateId;
use serde_yaml_ng::Value;

use crate::error::{Fault, Refusal};
use crate::lifecycle::id_of;
use crate::yaml::{self, Table};

use super::moment::target_of;
use super::{the_one, yes};

pub(crate) const KINDS: &[&str] = &[
    "tracker_write",
    "forge_write",
    "draft",
    "start_job",
    "start_watch",
    "tell_agent",
    "run_command",
    "run_agent",
    "run_review_tools",
    "run_judges",
];
const KIND_WANTED: &str = "one of `tracker_write`, `forge_write`, `draft`, `start_job`, `start_watch`, `tell_agent`, `run_command`, `run_agent`, `run_review_tools` or `run_judges`";

const TRACKER: &[&str] = &["assign", "move", "close", "on"];
const TRACKER_WRITES: &[&str] = &["assign", "move", "close"];
const TRACKER_WANTED: &str = "one of `assign`, `move` or `close`";
const FORGE: &[&str] = &["request_reviewers", "mark_ready", "merge", "auto_merge", "on"];
const FORGE_WRITES: &[&str] = &["request_reviewers", "mark_ready", "merge", "auto_merge"];
const FORGE_WANTED: &str = "one of `request_reviewers`, `mark_ready`, `merge` or `auto_merge`";
const DRAFT: &[&str] = &["template", "on"];
const START_JOB: &[&str] = &["prompt", "workflow"];
const START_WATCH: &[&str] = &["recipe", "values", "deploy"];
const TELL: &[&str] = &["message", "wake"];
const TELL_WANTED: &str = "one of `message` or `wake`";
const COMMAND: &[&str] = &["command"];
const AGENT: &[&str] = &["skill", "drone"];
const REVIEW_TOOLS: &[&str] = &["tools", "cap_cents"];
const REVIEW_TOOL: &[&str] = &["id", "only", "on", "blocking", "off", "ask"];
const TRIGGERS: &[(&str, ReviewTrigger)] =
    &[("opened", ReviewTrigger::Opened), ("push", ReviewTrigger::Push), ("ready", ReviewTrigger::Ready), ("others", ReviewTrigger::Others)];
const TRIGGER_WORDS: &[&str] = &["opened", "push", "ready", "others"];
const JUDGES: &[&str] = &["judges"];
const NARROWING: &[&str] = &["workflow", "files", "feature"];
const AGENT_WANTED: &str = "one of `skill` or `drone`";

pub(super) fn act_of(at: &str, value: &Value, out: &mut Vec<Refusal>) -> Option<Act> {
    let mut item = Table::open(at, value, out)?;
    let one = the_one(&mut item, at, KINDS, KIND_WANTED, out);
    item.close(KINDS, out);
    let (key, value) = one?;
    let at = format!("{at}.{key}");
    let mut table = Table::open(&at, value, out)?;
    match ActKind::from_wire(key)? {
        ActKind::TrackerWrite => tracker(table, &at, out),
        ActKind::ForgeWrite => forge(table, &at, out),
        ActKind::Draft => {
            let template = required_words(&mut table, "template", out);
            let target = target(&mut table, out);
            table.close(DRAFT, out);
            Some(Act::Draft { template: template?, target: target? })
        }
        ActKind::StartJob => {
            let prompt = required_words(&mut table, "prompt", out);
            let workflow = match table.optional("workflow") {
                None => Some(None),
                Some(value) => words(&table.at("workflow"), value, out).map(Some),
            };
            table.close(START_JOB, out);
            Some(Act::StartJob { workflow: workflow?, prompt: prompt? })
        }
        ActKind::StartWatch => {
            let recipe = required_words(&mut table, "recipe", out);
            let values = match table.optional("values") {
                None => Some(BTreeMap::new()),
                Some(value) => values_of(&table.at("values"), value, out),
            };
            let deploy = match table.optional("deploy") {
                None => Some(None),
                Some(value) => words(&table.at("deploy"), value, out).map(Some),
            };
            table.close(START_WATCH, out);
            Some(Act::StartWatch { recipe: recipe?, values: values?, deploy: deploy? })
        }
        ActKind::TellAgent => {
            let one = the_one(&mut table, &at, TELL, TELL_WANTED, out);
            table.close(TELL, out);
            let (key, value) = one?;
            let at = format!("{at}.{key}");
            match key {
                "message" => words(&at, value, out).map(|message| Act::Tell { message }),
                _ => yes(&at, value, out).map(|()| Act::Wake),
            }
        }
        ActKind::RunCommand => {
            let command = required_words(&mut table, "command", out);
            table.close(COMMAND, out);
            Some(Act::RunCommand { command: command? })
        }
        ActKind::RunAgent => {
            let one = the_one(&mut table, &at, AGENT, AGENT_WANTED, out);
            table.close(AGENT, out);
            let (key, value) = one?;
            let written = words(&format!("{at}.{key}"), value, out)?;
            Some(match key {
                "skill" => Act::RunSkill { skill: written },
                _ => Act::RunDrone { prompt: written },
            })
        }
        ActKind::RunReviewTools => {
            let tools = table.required("tools", out).and_then(|value| review_tools(&table.at("tools"), value, out));
            let cap_cents = match table.optional("cap_cents") {
                None => Some(None),
                Some(value) => yaml::positive(&table.at("cap_cents"), value, out).map(Some),
            };
            table.close(REVIEW_TOOLS, out);
            Some(Act::RunReviewTools { tools: tools?, cap_cents: cap_cents? })
        }
        ActKind::RunJudges => {
            let judges = table.required("judges", out).and_then(|value| {
                let at = table.at("judges");
                yaml::list(&at, value, out).and_then(|names| super::each(names, |at, name| words(at, name, out)))
            });
            table.close(JUDGES, out);
            Some(Act::RunJudges { judges: judges? })
        }
    }
}

/// The tools a rule runs: each a bare id, or `{ id, on, blocking, off, ask, only }` with the keys it needs.
/// At least one. A tool with no `on` runs at `opened`; `on: []` runs it only by hand; `off: true` keeps
/// its settings and never runs it; `ask: true` waits for the owner's OK where a moment matches.
fn review_tools(at: &str, value: &Value, out: &mut Vec<Refusal>) -> Option<Vec<ReviewToolPick>> {
    let items = yaml::list(at, value, out)?;
    super::each(items, |at, item| match item {
        Value::String(_) => words(at, item, out).map(|id| ReviewToolPick::new(id, Narrowing::default())),
        _ => {
            let mut table = Table::open(at, item, out)?;
            let id = required_words(&mut table, "id", out);
            let only = match table.optional("only") {
                None => Some(Narrowing::default()),
                Some(value) => narrowing(&table.at("only"), value, out),
            };
            let on = match table.optional("on") {
                None => Some(ReviewTrigger::when_unsaid()),
                Some(value) => triggers(&table.at("on"), value, out),
            };
            let blocking = match table.optional("blocking") {
                None => Some(false),
                Some(value) => yaml::flag(&table.at("blocking"), value, out),
            };
            let off = match table.optional("off") {
                None => Some(false),
                Some(value) => yaml::flag(&table.at("off"), value, out),
            };
            let ask = match table.optional("ask") {
                None => Some(false),
                Some(value) => yaml::flag(&table.at("ask"), value, out),
            };
            table.close(REVIEW_TOOL, out);
            Some(ReviewToolPick { id: id?, only: only?, on: on?, blocking: blocking?, off: off?, ask: ask? })
        }
    })
}

/// The moments a tool runs at. **Unlike most lists here, empty is a sentence**: by hand only.
/// A moment written twice is kept once.
fn triggers(at: &str, value: &Value, out: &mut Vec<Refusal>) -> Option<Vec<ReviewTrigger>> {
    let Value::Sequence(items) = value else {
        out.push(Refusal::new(at, Fault::WrongType { wanted: "a list", found: yaml::kind(value) }));
        return None;
    };
    let mut on: Vec<ReviewTrigger> = Vec::new();
    let mut fit = true;
    for (n, item) in items.iter().enumerate() {
        match yaml::word(&format!("{at}[{n}]"), item, TRIGGERS, TRIGGER_WORDS, TRIGGER_WORDS, out) {
            Some(one) if !on.contains(&one) => on.push(one),
            Some(_) => {}
            None => fit = false,
        }
    }
    fit.then_some(on)
}

/// Where a tool applies: each list that is written has at least one entry, and one left out does
/// not narrow.
fn narrowing(at: &str, value: &Value, out: &mut Vec<Refusal>) -> Option<Narrowing> {
    let mut table = Table::open(at, value, out)?;
    let mut list = |name: &str| match table.optional(name) {
        None => Some(Vec::new()),
        Some(value) => {
            let at = format!("{at}.{name}");
            yaml::list(&at, value, out).and_then(|names| super::each(names, |at, name| words(at, name, out)))
        }
    };
    let (workflows, paths, features) = (list("workflow"), list("files"), list("feature"));
    table.close(NARROWING, out);
    Some(Narrowing { workflows: workflows?, paths: paths?, features: features? })
}

fn tracker(mut table: Table<'_>, at: &str, out: &mut Vec<Refusal>) -> Option<Act> {
    let one = the_one(&mut table, at, TRACKER_WRITES, TRACKER_WANTED, out);
    let target = target(&mut table, out);
    table.close(TRACKER, out);
    let (key, value) = one?;
    let at = format!("{at}.{key}");
    let write = match key {
        "assign" => words(&at, value, out).map(|to| TrackerWrite::Assign { to }),
        "move" => id_of(&at, value, StateId::new, out).map(|to| TrackerWrite::Move { to }),
        _ => yes(&at, value, out).map(|()| TrackerWrite::Close),
    };
    Some(Act::Tracker { write: write?, target: target? })
}

fn forge(mut table: Table<'_>, at: &str, out: &mut Vec<Refusal>) -> Option<Act> {
    let one = the_one(&mut table, at, FORGE_WRITES, FORGE_WANTED, out);
    let target = target(&mut table, out);
    table.close(FORGE, out);
    let (key, value) = one?;
    let at = format!("{at}.{key}");
    let write = match key {
        "request_reviewers" => yaml::list(&at, value, out)
            .and_then(|names| super::each(names, |at, name| words(at, name, out)))
            .map(|from| ForgeWrite::RequestReviewers { from }),
        "mark_ready" => yes(&at, value, out).map(|()| ForgeWrite::MarkReady),
        "merge" => yes(&at, value, out).map(|()| ForgeWrite::Merge),
        _ => yes(&at, value, out).map(|()| ForgeWrite::AutoMerge),
    };
    Some(Act::Forge { write: write?, target: target? })
}

/// The `on` an act is done to. Required: a write with nothing to write to says nothing.
fn target(table: &mut Table<'_>, out: &mut Vec<Refusal>) -> Option<core_model::rule::Target> {
    let value = table.required("on", out)?;
    target_of(&table.at("on"), value, out)
}

fn words(at: &str, value: &Value, out: &mut Vec<Refusal>) -> Option<Words> {
    yaml::text(at, value, out).and_then(|written| Words::new(&written).ok())
}

fn required_words(table: &mut Table<'_>, key: &str, out: &mut Vec<Refusal>) -> Option<Words> {
    let value = table.required(key, out)?;
    words(&table.at(key), value, out)
}

fn values_of(at: &str, value: &Value, out: &mut Vec<Refusal>) -> Option<BTreeMap<Words, Words>> {
    let entries = Table::open(at, value, out)?.into_entries();
    let read: Vec<Option<(Words, Words)>> = entries
        .iter()
        .map(|(name, value)| {
            let key = Words::new(name).inspect_err(|_| out.push(Refusal::new(at, Fault::Empty))).ok();
            let said = words(&format!("{at}.{name}"), value, out);
            Some((key?, said?))
        })
        .collect();
    read.into_iter().collect::<Option<Vec<_>>>().map(|pairs| pairs.into_iter().collect())
}
