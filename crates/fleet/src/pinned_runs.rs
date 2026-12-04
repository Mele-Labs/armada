//! What a pinned command's inputs, place and asking make of one run: the line with his values put in, where it runs,
//! and the dry run he reads before he confirms. `docs/practices/protocol/projects.md`, *Pinned commands*.
//!
//! **A pin with none of the new parts is the pin as it always was**: no placeholder is read in its line, it runs in the
//! main checkout, and what is kept as confirmed is its line alone, so a confirm made before these parts existed holds.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use adapters::branch_copies::BranchCopy;
use api::Refusal;
use core_model::{PinnedAsks, PinnedCommand, PinnedPlace};
use ipc::{WireError, WireValue};

use crate::daemon::Fleet;

pub const PINNED_INPUT_REFUSED: &str = "fleet.pinned_input_refused";
pub const BRANCH_COPY_REFUSED: &str = "fleet.branch_copy_refused";

/// How long a dry run may take before it is ended and what it printed so far shown.
const DRY_RUN_BUDGET: Duration = Duration::from_secs(120);
/// The most of a dry run's output a refusal carries.
const DRY_RUN_SHOWN: usize = 16_000;

/// Each `{name}` in `line`, by where it starts and ends: lower case letters, digits and `_`, a letter first, and not
/// `${name}`, which is the shell's own.
fn placeholders(line: &str) -> Vec<(usize, usize, &str)> {
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(open) = line[from..].find('{').map(|at| at + from) {
        let Some(close) = line[open..].find('}').map(|at| at + open) else { break };
        let name = &line[open + 1..close];
        let named = name.chars().next().is_some_and(|c| c.is_ascii_lowercase()) && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
        if named && !line[..open].ends_with('$') {
            found.push((open, close + 1, name));
            from = close + 1;
        } else {
            from = open + 1;
        }
    }
    found
}

/// `value` as one word: bare where nothing in it means anything to a shell, else in single quotes, a `'` in it closed,
/// given in double quotes and opened again. **No backslash**: the runner splits a line as a shell would without one, and
/// `checks_runner::split` reads `'` and `"` but no escapes, so this form is one word to both.
fn quoted(value: &str) -> String {
    let plain = !value.is_empty() && value.chars().all(|c| c.is_ascii_alphanumeric() || "@%+=:,./_-".contains(c));
    if plain {
        value.to_string()
    } else {
        format!("'{}'", value.replace('\'', r#"'"'"'"#))
    }
}

/// `line` with each placeholder of an input given in `values` put in, shell-quoted.
fn put_in(line: &str, values: &BTreeMap<String, String>) -> String {
    let mut made = String::with_capacity(line.len());
    let mut at = 0;
    for (open, close, name) in placeholders(line) {
        let Some(value) = values.get(name) else { continue };
        made.push_str(&line[at..open]);
        made.push_str(&quoted(value));
        at = close;
    }
    made.push_str(&line[at..]);
    made
}

/// What is wrong with a pin as written, in words: an input named twice or badly, a default it does not take, a
/// placeholder no input names, an input nothing uses, or a branch copy naming no input. **None for a plain pin**, whose
/// line is never read for placeholders.
pub(crate) fn pin_fault(one: &PinnedCommand) -> Option<String> {
    if one.is_plain() {
        return None;
    }
    let mut names: Vec<&str> = Vec::new();
    for input in &one.inputs {
        let good = input.name.chars().next().is_some_and(|c| c.is_ascii_lowercase()) && input.name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
        if !good {
            return Some(format!("the input {:?} is not named with lower case letters, digits and _, a letter first", input.name));
        }
        if names.contains(&input.name.as_str()) {
            return Some(format!("the input {} is named twice", input.name));
        }
        if input.label.is_empty() {
            return Some(format!("the input {} has no label", input.name));
        }
        if input.choices.iter().any(String::is_empty) {
            return Some(format!("the input {} has a blank choice", input.name));
        }
        if let Some(default) = input.default.as_ref().filter(|default| !input.choices.is_empty() && !input.choices.contains(default)) {
            return Some(format!("the input {} defaults to {default}, which is not one of its choices", input.name));
        }
        names.push(&input.name);
    }
    let mut used: Vec<&str> = Vec::new();
    for line in std::iter::once(one.run.as_str()).chain(one.dry_run.as_deref()) {
        for (_, _, name) in placeholders(line) {
            if !names.contains(&name) {
                return Some(format!("{{{name}}} is in its line and no input is named {name}"));
            }
            used.push(name);
        }
    }
    if let Some(PinnedPlace::BranchCopy { branch_input }) = &one.runs_in {
        if !names.contains(&branch_input.as_str()) {
            return Some(format!("it runs in a copy of the branch the input {branch_input} names, and no input is named {branch_input}"));
        }
        used.push(branch_input);
    }
    names.iter().find(|name| !used.contains(name)).map(|name| format!("the input {name} is used nowhere in its line, its dry run or where it runs"))
}

/// One run of a pin with his values in.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Filled {
    pub line: String,
    pub dry_run: Option<String>,
    /// The branch its copy is of, where it runs in one.
    pub branch: Option<String>,
}

/// The pin's line and dry run with `given` put in, each input left out taking its default. `Err` is the sentence a run
/// is refused with: an input the pin does not ask for, a value missing, or one its choices do not hold.
pub(crate) fn filled(one: &PinnedCommand, given: &BTreeMap<String, String>) -> Result<Filled, String> {
    if let Some(name) = given.keys().find(|name| !one.inputs.iter().any(|input| &input.name == *name)) {
        return Err(format!("The pinned command {} asks for no input {name}.", one.title));
    }
    let mut values: BTreeMap<String, String> = BTreeMap::new();
    for input in &one.inputs {
        let value = given.get(&input.name).map(|value| value.trim().to_string()).filter(|value| !value.is_empty()).or_else(|| input.default.clone());
        let Some(value) = value else { return Err(format!("The pinned command {} needs a value for {}.", one.title, input.label)) };
        if !input.choices.is_empty() && !input.choices.contains(&value) {
            return Err(format!("{} takes {}, and {value} is not one of them.", input.label, input.choices.join(", ")));
        }
        values.insert(input.name.clone(), value);
    }
    let branch = match &one.runs_in {
        Some(PinnedPlace::BranchCopy { branch_input }) => values.get(branch_input).cloned(),
        _ => None,
    };
    if one.inputs.is_empty() {
        return Ok(Filled { line: one.run.clone(), dry_run: one.dry_run.clone(), branch });
    }
    Ok(Filled { line: put_in(&one.run, &values), dry_run: one.dry_run.as_deref().map(|line| put_in(line, &values)), branch })
}

/// What is kept as confirmed for a pin that asks before its first run: **its line alone for a plain pin**, as it always
/// was, else the line with its inputs, place, asking and dry run, so a change to any of them asks again.
pub(crate) fn confirmed_as(one: &PinnedCommand) -> String {
    if one.is_plain() {
        return one.run.clone();
    }
    let wire = ipc::PinnedCommand { id: String::new(), title: String::new(), repository: String::new(), ..crate::board_lists::pinned_one(one) };
    ipc::encode(&wire).unwrap_or_else(|_| one.run.clone())
}

pub(crate) fn every_run(one: &PinnedCommand) -> bool {
    one.asks == Some(PinnedAsks::EveryRun)
}

impl Fleet {
    /// Fleet's copy of `branch` in the repository at `root`, made where it is not there and moved to the branch's tip.
    pub(crate) async fn branch_copy(&self, root: &Path, branch: &str) -> Result<BranchCopy, Refusal> {
        let (root, branch) = (root.to_path_buf(), branch.to_string());
        let made = tokio::task::spawn_blocking(move || adapters::branch_copies::branch_copy(&root, &branch)).await;
        match made {
            Ok(Ok(copy)) => Ok(copy),
            Ok(Err(said)) => Err(Refusal::Unacceptable(WireError::raised(BRANCH_COPY_REFUSED, format!("The branch copy was not made: {said}"), self.run_id()))),
            Err(_) => Err(Refusal::Unacceptable(WireError::raised(BRANCH_COPY_REFUSED, "Making the branch copy did not finish.", self.run_id()))),
        }
    }

    /// `refusal` with what `line` printed in `dir`, run now: `dry_run`, its exit code where it exited, and `dry_run_cut`
    /// where the output was longer than is carried.
    pub(crate) async fn with_dry_run(&self, refusal: WireError, line: &str, dir: &Path) -> WireError {
        let ran = checks_runner::run(line, dir, DRY_RUN_BUDGET).await;
        let mut printed = ran.output.stdout;
        if !ran.output.stderr.is_empty() {
            if !printed.is_empty() && !printed.ends_with('\n') {
                printed.push('\n');
            }
            printed.push_str(&ran.output.stderr);
        }
        let mut cut = ran.output.truncated;
        if printed.len() > DRY_RUN_SHOWN {
            let mut end = DRY_RUN_SHOWN;
            while !printed.is_char_boundary(end) {
                end -= 1;
            }
            printed.truncate(end);
            cut = true;
        }
        let refusal = refusal.with_field("dry_run", WireValue::Str(printed));
        let refusal = match ran.exit {
            verification::Exit::Code(code) => refusal.with_field("dry_run_exit", WireValue::Int(i64::from(code))),
            _ => refusal,
        };
        if cut {
            refusal.with_field("dry_run_cut", WireValue::Bool(true))
        } else {
            refusal
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_placeholder_is_a_lower_case_name_in_braces_and_never_the_shells_own() {
        let names: Vec<&str> = placeholders("echo {branch} ${home} {a,b} {Up} {v_2}").into_iter().map(|(_, _, name)| name).collect();
        assert_eq!(names, ["branch", "v_2"]);
    }

    #[test]
    fn a_value_goes_in_as_one_shell_word() {
        let values = BTreeMap::from([("branch".to_string(), "it's mine; rm -rf /".to_string()), ("variant".to_string(), "10".to_string())]);
        let line = put_in("deploy {branch} --variant {variant}", &values);
        assert_eq!(line, r#"deploy 'it'"'"'s mine; rm -rf /' --variant 10"#);
        let (_, words) = checks_runner::split(&line).expect("a line");
        assert_eq!(words, ["it's mine; rm -rf /", "--variant", "10"], "the runner reads it as one word");
    }
}
