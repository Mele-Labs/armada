//! Armada's repository gate.
//!
//! `cargo xtask verify-foundations` is **written before any crate it checks**,
//! and there is no pending state: a rule whose subject does not exist yet
//! fails, and says what is missing. So red is a legitimate reading, and green
//! says only that every subject named so far has landed. What this design
//! refuses is a green signal with nothing behind it, never red itself.
//!
//! **Neither colour is the signal — the delta is.** A `missing:` line a change
//! introduced is a regression whatever the totals did.
//!
//! No dependencies. The gate must run on a checkout with nothing built.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

mod capabilities;
mod docs;
mod roadmap;
mod rules;
mod rules_actions;
mod rules_design;
mod rules_docs;
mod rules_enums;
mod rules_errors;
mod rules_gitnexus;
mod rules_icons;
mod rules_list_files;
mod rules_node;
mod rules_privacy;
mod rules_protocol;
mod rules_studio;
mod rules_tests;
mod rules_tokens;
mod rules_transcripts;
mod rules_unsafe;
mod rules_var_names;
mod rules_vocabulary;
mod sentences;
#[cfg(test)]
mod skill_regions;
mod tokens;
mod tokens_emit;
mod vocabulary;
mod wire;

/// One rule's outcome. `Warn` never fails the gate; `Fail` always does.
pub enum Finding {
    Fail(String),
    Warn(String),
}

/// What a rule reports back.
pub struct Report {
    pub rule: &'static str,
    pub findings: Vec<Finding>,
}

impl Report {
    pub fn new(rule: &'static str) -> Self {
        Report {
            rule,
            findings: Vec::new(),
        }
    }
    pub fn fail(&mut self, what: impl Into<String>) {
        self.findings.push(Finding::Fail(what.into()));
    }
    pub fn warn(&mut self, what: impl Into<String>) {
        self.findings.push(Finding::Warn(what.into()));
    }
    pub fn failed(&self) -> bool {
        self.findings.iter().any(|f| matches!(f, Finding::Fail(_)))
    }
}

fn main() -> ExitCode {
    let task = std::env::args().nth(1);
    match task.as_deref() {
        Some("verify-foundations") => {
            verify_foundations(std::env::args().any(|a| a == "--timings"))
        }
        Some("verify-tokens") => {
            let write = std::env::args().any(|a| a == "--write");
            verify_tokens(write)
        }
        Some("verify-wire") => {
            let write = std::env::args().any(|a| a == "--write");
            verify_wire(write)
        }
        Some("verify-vocabulary") => {
            let write = std::env::args().any(|a| a == "--write");
            verify_vocabulary(write)
        }
        Some("verify-roadmap") => verify_roadmap(),
        Some("verify-error-codes") => verify_error_codes(),
        Some("verify-docs") => {
            let write = std::env::args().any(|a| a == "--write");
            regenerate("verify-docs", docs::outputs, write)
        }
        Some(other) => {
            eprintln!("xtask: unknown task `{other}`");
            eprintln!("tasks: verify-foundations [--timings], verify-error-codes, verify-tokens [--write], verify-docs [--write], verify-wire [--write], verify-vocabulary [--write], verify-roadmap");
            ExitCode::FAILURE
        }
        None => {
            eprintln!("xtask: no task given");
            eprintln!("tasks: verify-foundations [--timings], verify-error-codes, verify-tokens [--write], verify-docs [--write], verify-wire [--write], verify-vocabulary [--write], verify-roadmap");
            ExitCode::FAILURE
        }
    }
}

/// Every rule `verify-foundations` runs, in the order it prints them.
const FOUNDATIONS: &[fn(&Path) -> Report] = &[
    rules::acceptance_test_exists,
    rules::every_failure_mode_has_a_fixture,
    rules::no_untyped_json_outside_store_and_ipc,
    rules::no_vendor_literal_outside_adapters,
    rules_gitnexus::no_skill_runs_a_bare_analyze,
    rules::the_v1_harvest_has_an_index,
    rules_privacy::nothing_names_a_person_or_a_machine,
    rules_unsafe::unsafe_is_spoken_only_where_named,
    rules::nothing_writes_its_own_log_format,
    rules_tokens::the_tokens_generate_what_is_checked_in,
    wire::pockets_wire_types_are_generated_from_ipc,
    rules_tokens::no_media_query_resolves_through_a_custom_property,
    rules_design::no_off_contract_design_value,
    rules_var_names::every_var_names_a_declared_property,
    rules_docs::every_open_question_is_collected,
    rules_docs::every_document_is_indexed,
    rules_docs::every_path_a_document_names_exists,
    capabilities::every_capability_is_bound_and_indexed,
    rules_icons::every_glyph_in_use_is_registered,
    rules_icons::contract::the_contract_and_the_registry_agree_on_meaning,
    rules_actions::every_action_carries_three_columns,
    rules_node::the_pinned_node_satisfies_the_declared_floor,
    rules_tests::every_test_file_is_declared,
    rules_list_files::a_list_is_a_directory_of_entries,
    rules_transcripts::no_bare_transcript_read_in_a_test,
    rules_protocol::the_router_serves_what_the_inventory_names,
    rules_protocol::unserved::every_operation_the_inventory_names_is_served,
    rules_protocol::ask_tools::every_agent_tool_has_a_place_in_the_ask_list,
    rules_protocol::id::the_restart_script_hashes_the_wire_the_way_fleet_does,
    rules_protocol::nulls::no_optional_field_is_sent_as_null,
    rules_errors::one_code_names_one_failure,
    rules_enums::every_registry_key_is_a_variant,
    rules_studio::the_kinds_are_one_set_everywhere,
    rules_vocabulary::the_generated_vocabulary_says_what_the_registries_say,
];

/// `--timings` lists each rule's wall time on stderr, slowest first, so stdout
/// stays the report the merge line parses.
fn verify_foundations(timings: bool) -> ExitCode {
    let root = repo_root();
    let mut took = Vec::new();
    let reports: Vec<Report> = FOUNDATIONS
        .iter()
        .map(|rule| {
            let started = std::time::Instant::now();
            let report = rule(&root);
            took.push((started.elapsed(), report.rule));
            report
        })
        .collect();
    if timings {
        took.sort_by(|a, b| b.0.cmp(&a.0));
        for (elapsed, rule) in &took {
            eprintln!("{:>8.2}s  {rule}", elapsed.as_secs_f64());
        }
    }
    render("verify-foundations", &reports)
}

/// The error-code collection, run alone and listed.
///
/// **The contract names this command, and `verify-foundations` runs the same
/// rule.** Two doors to one check, the way `verify-tokens` is also
/// `the_tokens_generate_what_is_checked_in`: the gate is what stops a duplicate
/// landing, and this is what a person asks when they want the answer and not
/// the other thirty-five rules.
///
/// **The listing is the manifest, computed rather than checked in.** The
/// contract asks for a generated file so a code's meaning cannot shift under a
/// stable name without a tracked diff — but the meaning is a doc comment in a
/// tracked file already, and a generated copy of it moves in exactly the same
/// commit. What the file would add is a way to be stale.
fn verify_error_codes() -> ExitCode {
    let root = repo_root();
    let rust = rules_errors::collect(&root);
    for declared in &rust {
        let site = declared.site();
        match &declared.meaning {
            Some(meaning) => println!("{:<34}  {site:<44}  {meaning}", declared.code),
            None => println!("{:<34}  {site}", declared.code),
        }
    }
    println!("\n{} Rust", rust.len());
    render(
        "verify-error-codes",
        &[rules_errors::one_code_names_one_failure(&root)],
    )
}

/// Print every rule's outcome, and fail on any `Fail`.
///
/// **Neither colour is the signal — the delta is**, which is why the red line
/// says so rather than saying how to make it green.
fn render(task: &str, reports: &[Report]) -> ExitCode {
    let mut out = String::new();
    let (mut fails, mut warns) = (0usize, 0usize);
    for report in reports {
        let mark = if report.failed() { "FAIL" } else { "ok  " };
        let _ = writeln!(out, "{mark}  {}", report.rule);
        for finding in &report.findings {
            match finding {
                Finding::Fail(what) => {
                    fails += 1;
                    let _ = writeln!(out, "        missing: {what}");
                }
                Finding::Warn(what) => {
                    warns += 1;
                    let _ = writeln!(out, "        warn:    {what}");
                }
            }
        }
    }
    print!("{out}");

    if fails > 0 {
        println!("\n{task}: RED — {fails} failing, {warns} warning");
        println!(
            "Red is a legitimate state. Each line above names its subject — read those, \
             and compare them against the baseline on main rather than to zero."
        );
        ExitCode::FAILURE
    } else {
        println!("\n{task}: green — {warns} warning");
        ExitCode::SUCCESS
    }
}

/// Regenerate a task's checked-in outputs, and either write them or fail on
/// drift.
///
/// The check is a diff, not a lint: a hand-edited output is exactly as much a
/// failure as a stale one, because both mean the checked-in file no longer
/// says what its source says. `--write` is the only way to change one.
fn regenerate(
    task: &str,
    outputs: fn(&Path) -> Result<Vec<(String, String)>, String>,
    write: bool,
) -> ExitCode {
    let root = repo_root();
    let outputs = match outputs(&root) {
        Ok(outputs) => outputs,
        Err(why) => {
            eprintln!("{task}: {why}");
            return ExitCode::FAILURE;
        }
    };

    let mut stale = Vec::new();
    for (rel, want) in &outputs {
        let path = root.join(rel);
        let have = fs::read_to_string(&path).unwrap_or_default();
        if &have == want {
            println!("ok    {rel}");
            continue;
        }
        if write {
            if let Some(parent) = path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            match fs::write(&path, want) {
                Ok(()) => println!("wrote {rel}"),
                Err(e) => {
                    eprintln!("{task}: cannot write {rel}: {e}");
                    return ExitCode::FAILURE;
                }
            }
        } else {
            println!("STALE {rel}");
            stale.push(rel.clone());
        }
    }

    if stale.is_empty() {
        println!("\n{task}: green");
        ExitCode::SUCCESS
    } else {
        println!("\n{task}: RED — {} stale", stale.len());
        println!("Run `cargo xtask {task} --write` and commit what it emits.");
        ExitCode::FAILURE
    }
}

/// Pocket's wire types, generated from `crates/ipc`. A file no type writes any more is as stale as a
/// changed one, so `--write` removes it and a check names it.
fn verify_wire(write: bool) -> ExitCode {
    let root = repo_root();
    if let Ok(outputs) = wire::outputs(&root) {
        for rel in wire::extras(&root, &outputs) {
            if write {
                let _ = fs::remove_file(root.join(&rel));
                println!("removed {rel}");
            } else {
                println!("STALE {rel}");
                println!("\nverify-wire: RED — {rel} is no longer generated");
                println!("Run `cargo xtask verify-wire --write` and commit what it emits.");
                return ExitCode::FAILURE;
            }
        }
    }
    regenerate("verify-wire", wire::outputs, write)
}

fn verify_tokens(write: bool) -> ExitCode {
    regenerate("verify-tokens", tokens::outputs, write)
}

/// The vocabulary and the acts the native Bridge renders, from the registries in
/// `crates/core-model/domain/`.
fn verify_vocabulary(write: bool) -> ExitCode {
    regenerate("verify-vocabulary", vocabulary::outputs, write)
}

/// The online half of the capability check. Not a gate rule on purpose — see
/// the module comment on `roadmap` for why a check that needs GitHub is a
/// check that must not run in `verify-foundations`.
fn verify_roadmap() -> ExitCode {
    match roadmap::verify() {
        Err(why) => {
            eprintln!("verify-roadmap: {why}");
            ExitCode::FAILURE
        }
        Ok(out) => {
            for (number, title, done, total) in &out.progress {
                println!("{done}/{total}  #{number}  {title}");
            }
            if out.problems.is_empty() {
                if !out.progress.is_empty() {
                    println!();
                }
                println!("verify-roadmap: green");
                return ExitCode::SUCCESS;
            }
            println!();
            for p in &out.problems {
                println!("FAIL  {p}");
            }
            println!("\nverify-roadmap: RED — {}", out.problems.len());
            ExitCode::FAILURE
        }
    }
}

/// The repository root, found by walking up from this crate's manifest.
pub fn repo_root() -> PathBuf {
    root_of(std::env::var_os("CARGO_MANIFEST_DIR"))
}

/// The root above `manifest`, the manifest `cargo run` names as it starts the
/// task. **Not the one it was built from**: a slot's xtask is built in the warm
/// checkout, so it checked the warm checkout's docs and passed a slot's stale
/// ones (armada-34n3). Built in, only where nothing names one.
fn root_of(manifest: Option<std::ffi::OsString>) -> PathBuf {
    let mut dir = manifest.map_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")), PathBuf::from);
    dir.pop();
    dir
}

#[cfg(test)]
mod root {
    use super::*;

    #[test]
    fn the_root_is_the_checkout_cargo_ran_the_task_in_not_the_one_it_was_built_in() {
        let slot = root_of(Some("/repo/.armada/slots/slot-3/xtask".into()));
        assert_eq!(slot, PathBuf::from("/repo/.armada/slots/slot-3"));
        assert_eq!(root_of(None), PathBuf::from(env!("CARGO_MANIFEST_DIR")).parent().expect("a parent"));
    }
}

/// Every file under `dir` with one of `exts`, sorted, as repo-relative paths.
/// A missing directory yields nothing rather than an error — the gate reports
/// absence through its own rules, not through a panic.
pub fn files_with_ext(root: &Path, dir: &Path, exts: &[&str]) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    walk(dir, &mut |path| {
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        if exts.contains(&ext) {
            if let Ok(rel) = path.strip_prefix(root) {
                found.insert(rel.to_string_lossy().replace('\\', "/"));
            }
        }
    });
    found
}

/// A list kept as a directory, read as the one text its parsers expect: every
/// `.toml` directly in each of `dirs`, in name order, each on a line of its own
/// after a blank one. GitHub merges a pull request without `.gitattributes`, so
/// an entry is a file and a list is never a line two branches both add to
/// (`docs/practices/list-files.md`). A parser that splits on `\n[table.` finds
/// the first table too, which is why the text starts with a newline. An
/// unreadable directory is an error, so a rule reports the list missing rather
/// than empty.
pub fn read_entry_dirs(root: &Path, dirs: &[&str]) -> std::io::Result<String> {
    let mut text = String::from("\n");
    for dir in dirs {
        let mut names: Vec<PathBuf> = fs::read_dir(root.join(dir))?
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "toml"))
            .collect();
        names.sort();
        for path in names {
            text.push_str(fs::read_to_string(&path)?.trim_end());
            text.push_str("\n\n");
        }
    }
    Ok(text)
}

/// Depth-first walk. Skips build output and dot-directories, which are not the
/// gate's business. `out` and `dist` are on the list because the design lint
/// found ninety violations in a compiled stylesheet the moment the app first
/// built — every rule here reads source, and none of them can tell the
/// difference on its own. `storybook-static` joined them the same way and for
/// the same reason, two thousand violations at once, which is what a list like
/// this looks like from the inside: it grows once per build tool, always after
/// the fact, and the alternative is a rule that guesses.
pub fn walk(dir: &Path, visit: &mut impl FnMut(&Path)) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok()).map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        const BUILD_OUTPUT: &[&str] =
            &["target", "node_modules", "out", "dist", "storybook-static"];
        if name.starts_with('.') || BUILD_OUTPUT.contains(&name) {
            continue;
        }
        if path.is_dir() {
            walk(&path, visit);
        } else {
            visit(&path);
        }
    }
}

/// Every directory directly under `crates/`, sorted. Empty when there are none.
pub fn crate_dirs(root: &Path) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(entries) = fs::read_dir(root.join("crates")) {
        for entry in entries.filter_map(|e| e.ok()) {
            if entry.path().is_dir() {
                dirs.push(entry.path());
            }
        }
    }
    dirs.sort();
    dirs
}
