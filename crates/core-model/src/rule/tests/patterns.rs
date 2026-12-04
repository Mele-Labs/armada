//! Lines in `.gitignore` form, and which file paths they pick.

use crate::rule::Patterns;

fn picks(lines: &[&str], path: &str) -> bool {
    Patterns::new(lines).selects(path)
}

#[test]
fn blank_lines_and_comments_pick_nothing() {
    assert!(!picks(&["", "   ", "# src/", "#src/a.rs"], "src/a.rs"));
    assert!(!picks(&["", "# a comment"], "# a comment"));
    assert!(picks(&["", "# a comment", "src/"], "src/a.rs"), "the lines around them still count");
}

#[test]
fn a_bang_negates_its_line() {
    assert!(!picks(&["!src/a.rs"], "src/a.rs"), "a negation alone picks nothing");
    assert!(picks(&["src/", "!src/a.rs"], "src/b.rs"), "a negation takes out only what it names");
    assert!(!picks(&["src/", "!src/a.rs"], "src/a.rs"));
}

#[test]
fn a_trailing_slash_matches_only_a_directory() {
    assert!(picks(&["db/migrations/"], "db/migrations/0042.sql"), "it picks the files under the directory");
    assert!(picks(&["db/migrations/"], "db/migrations/old/0001.sql"), "at any depth under it");
    assert!(!picks(&["db/migrations/"], "db/migrations"), "a file of that name is not a directory");
    assert!(!picks(&["docs/"], "src/docs"), "nor is a file named like one anywhere else");
    assert!(picks(&["docs/"], "src/docs/a.md"), "a directory of that name at any depth is");
}

#[test]
fn a_slash_anywhere_but_the_end_anchors_the_line_at_the_root() {
    assert!(picks(&["src/a.rs"], "src/a.rs"));
    assert!(!picks(&["src/a.rs"], "crates/src/a.rs"));
    assert!(picks(&["/a.rs"], "a.rs"), "a leading slash is dropped and anchors");
    assert!(!picks(&["/a.rs"], "src/a.rs"));
    assert!(!picks(&["src/billing/"], "crates/src/billing/a.rs"), "a directory line with a slash inside is anchored too");
    assert!(picks(&["crates/*/Cargo.toml"], "crates/ipc/Cargo.toml"));
    assert!(!picks(&["crates/*/Cargo.toml"], "crates/ipc/src/Cargo.toml"));
}

#[test]
fn a_line_with_no_slash_matches_a_name_at_any_depth() {
    assert!(picks(&["Cargo.lock"], "Cargo.lock"));
    assert!(picks(&["Cargo.lock"], "crates/ipc/Cargo.lock"));
    assert!(!picks(&["Cargo.lock"], "xCargo.lock"));
    assert!(picks(&["*.md"], "docs/deep/a.md"));
    assert!(picks(&["generated"], "src/generated/a.rs"), "the name of a directory on the way picks what is under it");
}

#[test]
fn star_and_question_stay_inside_one_path_segment() {
    assert!(picks(&["docs/*.md"], "docs/a.md"));
    assert!(!picks(&["docs/*.md"], "docs/deep/a.md"));
    assert!(picks(&["src/a?.rs"], "src/ab.rs"));
    assert!(!picks(&["src/a?.rs"], "src/a.rs"), "`?` is one character, not none");
    assert!(!picks(&["src?a.rs"], "src/a.rs"), "`?` is never a slash");
    assert!(picks(&["src/*"], "src/a.rs"));
    assert!(!picks(&["src/*b/c.rs"], "src/a/b/c.rs"), "`*` does not cross a slash");
}

#[test]
fn double_star_stands_for_directories() {
    assert!(picks(&["**/a.rs"], "a.rs"), "a leading `**/` matches no directory");
    assert!(picks(&["**/a.rs"], "x/y/a.rs"));
    assert!(!picks(&["**/a.rs"], "x/ya.rs"));
    assert!(picks(&["src/billing/**"], "src/billing/a/b.rs"), "a trailing `/**` is everything inside");
    assert!(!picks(&["src/billing/**"], "src/billing"), "and not the directory itself");
    assert!(!picks(&["src/billing/**"], "src/billingx/a.rs"));
    assert!(picks(&["a/**/b.rs"], "a/b.rs"), "`/**/` is zero directories");
    assert!(picks(&["a/**/b.rs"], "a/x/y/b.rs"), "or several");
    assert!(!picks(&["a/**/b.rs"], "x/a/b.rs"));
    assert!(picks(&["**/*.rs"], "a.rs"));
    assert!(!picks(&["**/*.rs"], "a/b/c.ts"));
}

#[test]
fn a_line_matches_a_file_when_it_matches_any_directory_above_it() {
    assert!(picks(&["src/billing"], "src/billing/a/b.rs"));
    assert!(picks(&["src"], "src/billing/a.rs"));
    assert!(!picks(&["billing"], "src/billings/a.rs"));
}

#[test]
fn the_last_line_that_matches_decides() {
    let lines = ["db/migrations/", "!db/migrations/README.md"];
    assert!(picks(&lines, "db/migrations/0042.sql"));
    assert!(!picks(&lines, "db/migrations/README.md"), "a negation re-includes under an excluded directory, and here takes out");
    assert!(!picks(&lines, "src/a.rs"), "no line matching is not selected");
    assert!(picks(&["!docs/a.md", "docs/"], "docs/a.md"), "a later line wins over an earlier negation");
    assert!(picks(&["*.md", "!docs/", "docs/a.md"], "docs/a.md"), "and over an earlier exclusion");
    assert!(!picks(&["docs/", "!*.md"], "docs/a.md"));
}

#[test]
fn no_lines_pick_nothing_and_any_of_several_paths_will_do() {
    assert!(!Patterns::new(Vec::<&str>::new()).selects_any(&["a.rs"]));
    let sql = Patterns::new(["*.sql"]);
    assert!(sql.selects_any(&["README.md", "db/a.sql"]));
    assert!(!sql.selects_any(&["README.md", "db/a.rs"]));
    assert!(!sql.selects_any(&[]));
}
