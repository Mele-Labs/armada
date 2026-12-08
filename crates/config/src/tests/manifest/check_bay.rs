//! `check_bay`, the Commands Fleet's Check bay runs on each commit a Job pushes.

use crate::error::Fault;
use crate::manifest::Manifest;
use crate::tests::{fault_at, named, refusals};

const COMMANDS: &str = "version: 1\nid: a\ncommands:\n  graph:\n    run: pnpm graph:index\n  \
                        docs:\n    run: cargo xtask docs\n  reset:\n    run: git reset --hard\n    \
                        destructive: true\n";

fn parse(text: &str) -> Result<Manifest, crate::LoadError> {
    Manifest::parse(&named("armada.yml"), text)
}

#[test]
fn a_file_that_names_nothing_has_no_check_bay() {
    assert!(parse(COMMANDS).expect("bare").check_bay().is_empty());
}

#[test]
fn the_commands_named_arrive_resolved_in_the_order_written() {
    let manifest = parse(&format!("{COMMANDS}check_bay: [docs, graph]\n")).expect("two");
    let runs: Vec<(&str, &str)> = manifest
        .check_bay()
        .iter()
        .map(|one| (one.name(), one.run()))
        .collect();
    assert_eq!(runs, [("docs", "cargo xtask docs"), ("graph", "pnpm graph:index")]);
}

#[test]
fn a_name_the_commands_do_not_declare_is_refused() {
    let refused = refusals(parse(&format!("{COMMANDS}check_bay: [index]\n")));
    assert!(matches!(
        fault_at(&refused, "check_bay[0]"),
        Fault::NotADeclaredCommand { value, .. } if value == "index"
    ));
}

#[test]
fn a_destructive_command_is_refused_in_the_check_bay() {
    let refused = refusals(parse(&format!("{COMMANDS}check_bay: [graph, reset]\n")));
    assert!(matches!(
        fault_at(&refused, "check_bay[1]"),
        Fault::RequiresSomethingDestructive { value } if value == "reset"
    ));
}

#[test]
fn an_empty_list_is_refused() {
    let refused = refusals(parse(&format!("{COMMANDS}check_bay: []\n")));
    assert_eq!(fault_at(&refused, "check_bay"), &Fault::Empty);
}

#[test]
fn a_word_in_place_of_a_list_is_refused() {
    let refused = refusals(parse(&format!("{COMMANDS}check_bay: graph\n")));
    assert!(matches!(
        fault_at(&refused, "check_bay"),
        Fault::WrongType { .. }
    ));
}

#[test]
fn the_check_bay_is_the_roots_to_say_and_a_workspace_that_says_so_is_refused() {
    let root = parse(COMMANDS).expect("the root");
    let refused = refusals(Manifest::parse_workspace(
        &named("packages/a/armada.yml"),
        "packages/a",
        "version: 1\nid: b\ncheck_bay: [graph]\n",
        &root,
    ));
    assert_eq!(fault_at(&refused, "check_bay"), &Fault::RootOnly);
}
