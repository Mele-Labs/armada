//! What the session gate runs in the background, refuses, or leaves alone. #2415.

use crate::hosted_session::{builds_in_place, check_line, CheckLine};

#[test]
fn a_check_beside_only_reads_runs_alone() {
    for alone in [
        "armada check test build_notices",
        "cd /repo/.armada/slots/slot-5 && armada check test x 2>&1 | tail -25",
        "git diff --name-only | armada check test --changed",
        "taskpolicy -c utility armada check test x",
        "./target/debug/armada check build",
        "armada manifest check",
    ] {
        assert_eq!(check_line(alone), CheckLine::Alone, "{alone}");
    }
}

/// Backgrounded, the commit would run unseen.
#[test]
fn a_check_beside_a_write_is_chained() {
    for chained in [
        "armada check test x && git commit -m y",
        "armada check build; cargo fmt",
    ] {
        assert_eq!(check_line(chained), CheckLine::Chained, "{chained}");
    }
}

#[test]
fn a_line_with_no_check_or_one_it_cannot_read_is_left_alone() {
    for none in [
        "armada worktree --status",
        "cargo test",
        "echo armada check",
        "armada check test x > out.txt",
    ] {
        assert_eq!(check_line(none), CheckLine::NoCheck, "{none}");
    }
}

/// What the Check bay does for every Job, refused in a slot while the bay is on.
#[test]
fn a_build_in_place_is_told_from_a_test_or_a_script() {
    for builds in [
        "cargo build --workspace",
        "cargo check -p fleet --all-targets",
        "cd /repo/.armada/slots/slot-5 && cargo clippy -- -D warnings 2>&1 | tail",
        "CARGO_TARGET_DIR=/tmp/t cargo b",
        "nice -n 10 cargo +stable check",
        "cargo --manifest-path crates/bridge-native/Cargo.toml build",
        "armada check build",
        "./target/debug/armada check build",
        // 6 Dec 2026: a subshell's `)` stayed on the subcommand, read as `check)`, and the build ran (armada-ay1u).
        "(cargo check)",
        "(cd crates/fleet && cargo build)",
        "{ cargo check; }",
    ] {
        assert!(builds_in_place(builds), "{builds}");
    }
    for leaves in [
        "armada check test x",
        "cargo xtask verify-docs",
        "cargo run -p xtask",
        "cargo nextest list",
        "git commit -m 'cargo build is refused'",
        "grep -rn 'cargo check' docs",
    ] {
        assert!(!builds_in_place(leaves), "{leaves}");
    }
}
