//! The Vitals page's readings, kept a day, and its log of changes to limits.

use crate::tests::TempDir;
use crate::{KeptChanger, KeptShare, KeptVitals, KeptWho, Store, READINGS_KEPT_MS};

/// A reading with every figure given, at `at_ms`.
fn full(at_ms: i64) -> KeptVitals {
    KeptVitals {
        at_ms,
        load: [Some(17.9), Some(20.9), Some(24.0)],
        busy_cores: Some(8.2),
        pressure: Some(2),
        memory_used_gb: Some(34.2),
        compressed_gb: Some(23.0),
        swap_used_gb: Some(6.9),
        swap_total_gb: Some(8.0),
        disk_free_gib: Some(76.3),
        fleet_cpu_percent: Some(90.5),
        check_slots_in_use: 7,
        check_slots: 9,
        checks_waiting: 2,
        longest_wait_seconds: Some(1_260),
        compiler_tokens_in_use: Some(14),
        compiler_pool: Some(14),
        drones_working: 3,
        compile_cores: Some([9.1, 0.2, 2.4, 0.8]),
        by_job: vec![
            KeptShare { who: KeptWho::Job { id: "s-1".into(), title: "Train board".into() }, cores: 6.8, memory_gb: 6.1, doing: Some("cargo_check".into()) },
            KeptShare { who: KeptWho::Fleet, cores: 1.1, memory_gb: 1.1, doing: None },
            KeptShare { who: KeptWho::OtherApps, cores: 0.3, memory_gb: 7.4, doing: None },
        ],
        by_job_ms: Some(7),
        by_job_skipped: false,
    }
}

#[test]
fn a_reading_comes_back_with_every_figure_and_one_past_a_day_is_dropped_as_the_next_is_kept() {
    let dir = TempDir::new();
    let mut store = Store::open(&dir.db()).expect("opens");
    let now = 1_795_838_400_000;
    let old = KeptVitals { at_ms: now - READINGS_KEPT_MS - 1, ..full(0) };
    let unread = KeptVitals { at_ms: now - 5_000, load: [None; 3], pressure: None, compile_cores: None, compiler_pool: None, by_job: Vec::new(), ..full(0) };
    store.keep_vitals_reading(&old).expect("kept");
    assert_eq!(store.vitals_readings(0).expect("read").len(), 1);
    store.keep_vitals_reading(&unread).expect("kept");
    store.keep_vitals_reading(&full(now)).expect("kept");
    let kept = store.vitals_readings(0).expect("read");
    assert_eq!(kept, vec![unread, full(now)], "the reading a day older than the newest is gone, and a null stays a null");
    assert_eq!(store.vitals_readings(now).expect("read"), vec![full(now)]);
}

#[test]
fn a_skipped_pass_comes_back_with_the_time_it_took_and_no_shares() {
    let dir = TempDir::new();
    let mut store = Store::open(&dir.db()).expect("opens");
    let skipped = KeptVitals { by_job: Vec::new(), by_job_ms: Some(74), by_job_skipped: true, ..full(1_000) };
    let unread = KeptVitals { by_job: Vec::new(), by_job_ms: None, ..full(2_000) };
    store.keep_vitals_reading(&skipped).expect("kept");
    store.keep_vitals_reading(&unread).expect("kept");
    assert_eq!(store.vitals_readings(0).expect("read"), vec![skipped, unread], "the milliseconds and the skip are kept with the reading, and no time stays none");
}

#[test]
fn a_change_is_logged_with_who_and_an_undo_marks_the_change_it_put_back() {
    let dir = TempDir::new();
    let mut store = Store::open(&dir.db()).expect("opens");
    let job = KeptChanger::Job { id: "s-1".into(), title: "Load gate".into() };
    let first = store.log_limit_change(1_000, "limits.loadLimit", 0, false, 24, &job, None).expect("logged");
    let undo = store.log_limit_change(2_000, "limits.loadLimit", 24, true, 0, &KeptChanger::Owner, Some(first.id)).expect("logged");
    assert_eq!(store.limit_change(first.id).expect("read").and_then(|one| one.undone_by), Some(undo.id));
    let saved_before = |id| store.limit_change(id).expect("read").map(|one| one.from_saved);
    assert_eq!((saved_before(first.id), saved_before(undo.id)), (Some(false), Some(true)), "whether settings.json held the key before");
    let log = store.limit_changes(10).expect("read");
    assert_eq!(log.iter().map(|one| (one.id, one.by.clone(), one.undoes)).collect::<Vec<_>>(), vec![(undo.id, KeptChanger::Owner, Some(first.id)), (first.id, job, None)]);
    assert_eq!(store.limit_change(99).expect("read"), None);
}

/// `Store::keeping` says the hours: at one, a reading two hours older than the newest goes, where the
/// day it ships at would have kept it.
#[test]
fn the_hours_readings_are_kept_are_the_ones_the_store_was_told() {
    let dir = TempDir::new();
    let mut store = Store::open(&dir.db()).expect("opens");
    store.keeping(crate::Retention { vitals_hours: 1, ..crate::Retention::SHIPPED });
    let now = 1_795_838_400_000;
    store.keep_vitals_reading(&full(now - 2 * 60 * 60 * 1000)).expect("kept");
    store.keep_vitals_reading(&full(now)).expect("kept");
    assert_eq!(store.vitals_readings(0).expect("read"), vec![full(now)]);
}
