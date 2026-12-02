//! The warm build of the base: one warm-up at a time on the Mac, at most one per repository in
//! each interval, and the tips seen meanwhile folded into one run at the newest.

use std::time::{Duration, Instant};

use fleet::warm_builds::WarmBuilds;

const EVERY: Duration = Duration::from_secs(30 * 60);
const MINUTE: Duration = Duration::from_secs(60);

fn not_ready(_: &str, _: &str) -> bool {
    false
}

#[test]
fn the_first_tip_seen_is_warmed_once() {
    let warm = WarmBuilds::default();
    let at = Instant::now();
    warm.seen("a", "c1");
    assert_eq!(warm.due(EVERY, at, not_ready), Some(("a".to_string(), "c1".to_string())));
    warm.ended();
    assert_eq!(warm.due(EVERY, at + 2 * EVERY, not_ready), None, "that tip is warm");
}

#[test]
fn a_new_tip_waits_out_the_interval_from_the_last_start() {
    let warm = WarmBuilds::default();
    let at = Instant::now();
    warm.seen("a", "c1");
    warm.due(EVERY, at, not_ready);
    warm.ended();
    warm.seen("a", "c2");
    assert_eq!(warm.due(EVERY, at + 10 * MINUTE, not_ready), None);
    assert_eq!(
        warm.due(EVERY, at + EVERY, not_ready),
        Some(("a".to_string(), "c2".to_string()))
    );
}

#[test]
fn tips_seen_during_a_run_fold_into_one_run_at_the_newest() {
    let warm = WarmBuilds::default();
    let at = Instant::now();
    warm.seen("a", "c1");
    warm.due(EVERY, at, not_ready);
    for tip in ["c2", "c3", "c4"] {
        warm.seen("a", tip);
        assert_eq!(warm.due(EVERY, at + 2 * EVERY, not_ready), None, "nothing starts beside the run");
    }
    warm.ended();
    assert_eq!(
        warm.due(EVERY, at + 2 * EVERY, not_ready),
        Some(("a".to_string(), "c4".to_string()))
    );
    warm.ended();
    assert_eq!(warm.due(EVERY, at + 4 * EVERY, not_ready), None, "and only once");
}

#[test]
fn one_warm_up_runs_on_the_mac_at_a_time() {
    let warm = WarmBuilds::default();
    let at = Instant::now();
    warm.seen("a", "c1");
    warm.seen("b", "d1");
    let first = warm.due(EVERY, at, not_ready).expect("one starts");
    assert_eq!(warm.due(EVERY, at, not_ready), None, "the other waits");
    warm.ended();
    let second = warm.due(EVERY, at, not_ready).expect("then the other");
    assert_ne!(first.0, second.0);
}

#[test]
fn a_checkout_already_warm_at_the_tip_starts_nothing() {
    let warm = WarmBuilds::default();
    let at = Instant::now();
    warm.seen("a", "c1");
    assert_eq!(warm.due(EVERY, at, |_, tip| tip == "c1"), None);
    warm.seen("a", "c2");
    assert_eq!(
        warm.due(EVERY, at, not_ready),
        Some(("a".to_string(), "c2".to_string())),
        "found warm is no run, so no interval to wait out"
    );
}
