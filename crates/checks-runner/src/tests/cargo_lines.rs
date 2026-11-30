//! What cargo's `-v` leaves in a Check's output: the `Dirty` reasons are kept and read, the
//! `Running \`rustc ...\`` and `Fresh` lines are dropped, and the run's own environment asks cargo for both.

use std::time::Duration;

use crate::cargo_lines::WithoutRunning;
use crate::{build_finished_in, compiled_in, run};

const VERBOSE: &str = "\
       Fresh unicode-ident v1.0.12
   Compiling serde v1.0.0
       Dirty store v0.1.0 (/w/crates/store): the file `src/lib.rs` has changed (1.0s, 2s after last build at 0s)
   Compiling store v0.1.0 (/w/crates/store)
     Running `rustc --crate-name serde --edition=2018 --cfg 'feature=\"std\"'`
     Running `rustc --crate-name store --edition=2021`
     Running unittests src/lib.rs (target/debug/deps/store-1)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 3.2s
";

fn fixture(name: &str, text: &str) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!("armada-cargo-lines-{}-{name}", std::process::id()));
    std::fs::write(&path, text).expect("written");
    path
}

#[tokio::test]
async fn a_run_keeps_the_dirty_and_compiling_lines_and_drops_the_running_ones() {
    let path = fixture("verbose", VERBOSE);
    let ran = run(&format!("/bin/cat {}", path.display()), std::path::Path::new("/"), Duration::from_secs(10)).await;
    let _ = std::fs::remove_file(&path);

    let kept = ran.output.stdout;
    assert!(!kept.contains("Running `"), "rustc's command lines are not kept: {kept}");
    assert!(!kept.contains("Fresh "), "nor a line for each crate cargo did not rebuild: {kept}");
    assert!(kept.contains("Running unittests src/lib.rs"), "a harness's own line is");
    assert!(kept.contains("Dirty store v0.1.0 (/w/crates/store): the file `src/lib.rs` has changed"));
    assert!(kept.contains("Compiling serde v1.0.0"));
    assert_eq!(
        compiled_in(&kept),
        "serde: not built before in this target\n\
         store: the file `src/lib.rs` has changed (1.0s, 2s after last build at 0s)"
    );
    assert!(build_finished_in(&kept));
}

#[tokio::test]
async fn every_run_asks_cargo_for_its_reasons() {
    let ran = run("/usr/bin/printenv CARGO_TERM_VERBOSE", std::path::Path::new("/"), Duration::from_secs(10)).await;
    assert_eq!(ran.output.stdout.trim(), "true");
}

#[test]
fn a_running_line_is_dropped_wherever_the_read_cuts_it() {
    let text = VERBOSE.as_bytes();
    for size in [1, 2, 7, 13, 64, text.len()] {
        let mut without = WithoutRunning::default();
        let mut kept = Vec::new();
        for chunk in text.chunks(size) {
            kept.extend(without.feed(chunk));
        }
        kept.extend(without.finish());
        let kept = String::from_utf8(kept).expect("text");
        assert!(!kept.contains("Running `"), "read {size} bytes at a time: {kept}");
        assert_eq!(kept.lines().count(), 5, "read {size} bytes at a time: {kept}");
    }
}

#[test]
fn a_last_line_with_no_newline_is_kept_whole() {
    let mut without = WithoutRunning::default();
    let mut kept = without.feed(b"Run");
    kept.extend(without.feed(b"ning tests"));
    kept.extend(without.finish());
    assert_eq!(String::from_utf8(kept).expect("text"), "Running tests");
}

#[test]
fn a_crate_with_no_dirty_line_was_not_built_before_and_a_registry_crate_names_no_path() {
    let text = "   Compiling a v0.1.0 (/w/a)\n       Dirty b v1.2.3: the dependency `c` changed\n   Compiling b v1.2.3\n";
    assert_eq!(
        compiled_in(text),
        "a: not built before in this target\nb: the dependency `c` changed"
    );
}

#[test]
fn output_with_no_cargo_in_it_compiled_nothing_and_finished_no_build() {
    assert_eq!(compiled_in("running 3 tests\nFinished in 1s\n"), "");
    assert!(!build_finished_in("Finished in 1s\n"));
}
