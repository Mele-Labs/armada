//! A Session's `armada check` through a real Fleet: placed by the slot the directory is in and the
//! lease there, a thread row and a Checks page row that move as the run ends, and its log read by
//! run id.

use std::sync::Arc;

use api::Sessions;
use ipc::{
    SessionCheckAct, SessionCheckAnswer, SessionCheckCall, SessionCheckState, SessionCheckStop, SessionFact,
    SessionId, SessionReport,
};
use testkit::FakeWorkProduct;

use crate::daemon::Fleet;
use crate::session_check_live::StoppedBy;

use crate::tests::daemon::a_fleet;
use crate::tests::slot_leases::{leased, By};
use crate::tests::tmp::TempDir;

fn call(act: SessionCheckAct, cwd: &str) -> SessionCheckCall {
    SessionCheckCall {
        act,
        cwd: cwd.into(),
        name: "components_test".into(),
        target: None,
        run: None,
        outcome: None,
        took_ms: None,
        log: None,
        tree: None,
        queue_wait_ms: None,
        cpu_ms: None,
    }
}

/// A run started with a target carries it on its row, through the end; a `--changed` run only
/// knows its target at the end, and a plain run has none.
#[tokio::test]
async fn a_session_check_row_carries_what_the_run_was_narrowed_to() {
    let home = TempDir::new();
    let fleet = Arc::new(a_fleet(&home, FakeWorkProduct::changed(&[])));
    let root = fleet.repositories().first().expect("served").root().to_string();
    let slot = leased(&root, 2, "fleet/topic", By::Job("s1"));
    fleet
        .report_session(SessionReport {
            harness: "a_harness".into(),
            session_id: SessionId::carried("s1"),
            fact: SessionFact::Started {
                cwd: slot.clone(),
                title: None,
                origin: ipc::SessionOrigin::Bridge,
                mod_version: None,
            },
        })
        .await
        .expect("kept");
    let start = |target: Option<&str>| {
        let mut start = call(SessionCheckAct::Start, &slot);
        start.target = target.map(str::to_string);
        fleet.session_check_reported(start)
    };
    let run_of = |answer: SessionCheckAnswer| answer.run.expect("the Session holds the slot");
    let filtered = run_of(start(Some("store::reads_the_last_row")).await.expect("begins"));
    let changed = run_of(start(None).await.expect("begins"));
    let plain = run_of(start(None).await.expect("begins"));

    let mut end = call(SessionCheckAct::End, &slot);
    end.run = Some(changed);
    end.outcome = Some(SessionCheckState::Passed);
    end.target = Some("--changed fleet, ipc".into());
    fleet.session_check_reported(end).await.expect("ends");

    let rows = fleet.rows_of("s1").await.expect("the thread");
    let target_of = |run: u64| {
        rows.iter()
            .find_map(|row| match row {
                ipc::SessionRow::Check { run: at, target, .. } if *at == run => Some(target.clone()),
                _ => None,
            })
            .expect("a row for the run")
    };
    assert_eq!(target_of(filtered).as_deref(), Some("store::reads_the_last_row"));
    assert_eq!(target_of(changed).as_deref(), Some("--changed fleet, ipc"));
    assert_eq!(target_of(plain), None);
}

async fn a_running_check(fleet: &Arc<Fleet<testkit::FakeHarness, testkit::FakeVcs, FakeWorkProduct>>, root: &str) -> (String, u64) {
    let slot = leased(root, 2, "fleet/topic", By::Job("s1"));
    fleet
        .report_session(SessionReport {
            harness: "a_harness".into(),
            session_id: SessionId::carried("s1"),
            fact: SessionFact::Started {
                cwd: slot.clone(),
                title: None,
                origin: ipc::SessionOrigin::Bridge,
                mod_version: None,
            },
        })
        .await
        .expect("kept");
    let SessionCheckAnswer { run: Some(run), .. } = fleet
        .session_check_reported(call(SessionCheckAct::Start, &slot))
        .await
        .expect("begins")
    else {
        panic!("held");
    };
    (slot, run)
}

#[tokio::test]
async fn a_running_session_checks_follow_yields_lines_before_end() {
    let home = TempDir::new();
    let fleet = Arc::new(a_fleet(&home, FakeWorkProduct::changed(&[])));
    let root = fleet.repositories().first().expect("served").root().to_string();
    let (slot, run) = a_running_check(&fleet, &root).await;

    let mut chunk = call(SessionCheckAct::Chunk, &slot);
    chunk.run = Some(run);
    chunk.log = Some("compiling\nrunning 3 tests\npartial".into());
    fleet.session_check_reported(chunk).await.expect("heard");

    let live = fleet.session_check_observed(run).await.expect("observes");
    assert!(live.follow.writing(), "the run is still out");
    let read = live.follow.read(0, false);
    assert_eq!(read.lines, ["compiling", "running 3 tests"], "whole lines, before end");

    let mut more = call(SessionCheckAct::Chunk, &slot);
    more.run = Some(run);
    more.log = Some(" line\nlast\n".into());
    fleet.session_check_reported(more).await.expect("heard");
    let next = live.follow.read(read.from, false);
    assert_eq!(next.lines, ["partial line", "last"]);

    let mut end = call(SessionCheckAct::End, &slot);
    end.run = Some(run);
    end.outcome = Some(SessionCheckState::Passed);
    end.log = Some("$ t\nok\n".into());
    fleet.session_check_reported(end).await.expect("ends");
    assert!(!live.follow.writing(), "an ended run is final");
    let over = fleet.session_check_observed(run).await.expect("an ended run is served too");
    assert_eq!(over.follow.read(0, true).lines, ["$ t", "ok"]);
}

#[tokio::test]
async fn each_stop_route_is_answered_to_the_runs_next_chunk_and_force_outranks() {
    let home = TempDir::new();
    let fleet = Arc::new(a_fleet(&home, FakeWorkProduct::changed(&[])));
    let root = fleet.repositories().first().expect("served").root().to_string();
    let (slot, run) = a_running_check(&fleet, &root).await;
    let beat = || {
        let mut chunk = call(SessionCheckAct::Chunk, &slot);
        chunk.run = Some(run);
        chunk
    };
    assert_eq!(fleet.session_check_reported(beat()).await.expect("heard").stop, None);

    let said = fleet.session_check_stopped(run, false, StoppedBy::Person).await.expect("asks");
    assert_eq!(said.stop, Some(SessionCheckStop::Graceful));
    assert_eq!(
        fleet.session_check_reported(beat()).await.expect("heard").stop,
        Some(SessionCheckStop::Graceful)
    );

    let said = fleet.session_check_stopped(run, true, StoppedBy::Person).await.expect("asks");
    assert_eq!(said.stop, Some(SessionCheckStop::Force));
    // A graceful ask after a force one does not take it back.
    let said = fleet.session_check_stopped(run, false, StoppedBy::Person).await.expect("asks");
    assert_eq!(said.stop, Some(SessionCheckStop::Force));
    assert_eq!(
        fleet.session_check_reported(beat()).await.expect("heard").stop,
        Some(SessionCheckStop::Force)
    );

    let mut end = call(SessionCheckAct::End, &slot);
    end.run = Some(run);
    end.outcome = Some(SessionCheckState::Failed);
    fleet.session_check_reported(end).await.expect("ends");
    assert!(fleet.session_check_stopped(run, false, StoppedBy::Person).await.is_err(), "an ended run takes no stop");
    assert!(fleet.session_check_stopped(999, true, StoppedBy::Person).await.is_err());
}

/// A run killed for its budget is kept and drawn as timed out, never as failed, and no file is blamed for it.
#[tokio::test]
async fn a_run_that_timed_out_is_kept_and_drawn_as_timed_out_with_no_blame() {
    let home = TempDir::new();
    let fleet = Arc::new(a_fleet(&home, FakeWorkProduct::changed(&[])));
    let root = fleet.repositories().first().expect("served").root().to_string();
    let (slot, run) = a_running_check(&fleet, &root).await;
    let file = std::path::Path::new(&slot).join("crates/store/src/reads.rs");
    std::fs::create_dir_all(file.parent().expect("a folder")).expect("its folder");
    std::fs::write(&file, "").expect("the file");
    let mut end = call(SessionCheckAct::End, &slot);
    end.run = Some(run);
    end.outcome = Some(SessionCheckState::TimedOut);
    end.log = Some(format!("warning: unused import at {slot}/crates/store/src/reads.rs:3:5\narmada check: components_test ran past its 900s budget and was killed\n"));
    fleet.session_check_reported(end).await.expect("ends");

    let rows = fleet.rows_of("s1").await.expect("the thread");
    let (state, blame) = rows
        .iter()
        .find_map(|row| match row {
            ipc::SessionRow::Check { run: at, state, blame, .. } if *at == run => Some((*state, blame.clone())),
            _ => None,
        })
        .expect("a row for the run");
    assert_eq!(state, SessionCheckState::TimedOut);
    assert_eq!(blame, None, "a timeout blames no file");
    let kept = fleet.store().lock().await.session_check(i64::try_from(run).unwrap()).unwrap().expect("kept");
    assert_eq!(kept.state, "timed_out");
}

/// A failed run's row carries where its log says it failed, read in the slot as it ends; a passed
/// run's carries none, though its log names the same file.
#[tokio::test]
async fn a_failed_runs_row_carries_its_blame_and_a_passed_runs_does_not() {
    let home = TempDir::new();
    let fleet = Arc::new(a_fleet(&home, FakeWorkProduct::changed(&[])));
    let root = fleet.repositories().first().expect("served").root().to_string();
    let (slot, failed) = a_running_check(&fleet, &root).await;
    let file = std::path::Path::new(&slot).join("crates/store/src/reads.rs");
    std::fs::create_dir_all(file.parent().expect("a folder")).expect("its folder");
    std::fs::write(&file, "").expect("the file");
    let log = format!("thread 'main' panicked at {slot}/crates/store/src/reads.rs:88:31:\nboom\n");
    let SessionCheckAnswer { run: Some(passed), .. } =
        fleet.session_check_reported(call(SessionCheckAct::Start, &slot)).await.expect("begins")
    else {
        panic!("held");
    };
    for (run, outcome) in [(failed, SessionCheckState::Failed), (passed, SessionCheckState::Passed)] {
        let mut end = call(SessionCheckAct::End, &slot);
        end.run = Some(run);
        end.outcome = Some(outcome);
        end.log = Some(log.clone());
        fleet.session_check_reported(end).await.expect("ends");
    }

    let rows = fleet.rows_of("s1").await.expect("the thread");
    let blame_of = |run: u64| {
        rows.iter()
            .find_map(|row| match row {
                ipc::SessionRow::Check { run: at, blame, .. } if *at == run => Some(blame.clone()),
                _ => None,
            })
            .expect("a row for the run")
    };
    assert_eq!(
        blame_of(failed),
        Some(ipc::CheckBlame { path: "crates/store/src/reads.rs".into(), line: Some(88) })
    );
    assert_eq!(blame_of(passed), None);
}

/// **A run keeps what it built and what it cost**: the tree told at its start, and the wait for a
/// place and the CPU time told at its end, so two Jobs' runs of the same tree can be matched.
#[tokio::test]
async fn an_ended_session_check_keeps_its_tree_queue_wait_and_cpu_time() {
    let home = TempDir::new();
    let fleet = Arc::new(a_fleet(&home, FakeWorkProduct::changed(&[])));
    let root = fleet.repositories().first().expect("served").root().to_string();
    let slot = leased(&root, 2, "fleet/topic", By::Job("s1"));
    fleet
        .report_session(SessionReport {
            harness: "a_harness".into(),
            session_id: SessionId::carried("s1"),
            fact: SessionFact::Started {
                cwd: slot.clone(),
                title: None,
                origin: ipc::SessionOrigin::Bridge,
                mod_version: None,
            },
        })
        .await
        .expect("kept");
    let mut start = call(SessionCheckAct::Start, &slot);
    start.tree = Some("4b825dc642cb6eb9a060e54bf8d69288fbee4904".into());
    let run = fleet.session_check_reported(start).await.expect("begins").run.expect("held");

    let mut end = call(SessionCheckAct::End, &slot);
    end.run = Some(run);
    end.outcome = Some(SessionCheckState::Passed);
    end.took_ms = Some(61_500);
    end.queue_wait_ms = Some(1_500);
    end.cpu_ms = Some(240_000);
    fleet.session_check_reported(end).await.expect("ends");

    let kept = fleet.store().lock().await.session_check(i64::try_from(run).unwrap()).unwrap().expect("kept");
    assert_eq!(kept.tree.as_deref(), Some("4b825dc642cb6eb9a060e54bf8d69288fbee4904"));
    assert_eq!(kept.queue_wait_ms, Some(1_500));
    assert_eq!(kept.cpu_ms, Some(240_000));
    assert_eq!(kept.took_ms, Some(61_500), "the wait stays inside took_ms");
}

/// How a run ended and why it compiled, for the run's row in the store.
async fn explained(fleet: &Arc<Fleet<testkit::FakeHarness, testkit::FakeVcs, FakeWorkProduct>>, run: u64) -> store::KeptSessionCheck {
    fleet.store().lock().await.session_check(run as i64).expect("reads").expect("kept")
}

const COMPILED: &str = "       Dirty store v0.1.0 (/w/crates/store): the file `src/lib.rs` has changed\n   Compiling store v0.1.0 (/w/crates/store)\n";

/// The compile came before a long test run, so the tail the end carries no longer holds it: it is
/// read from what the run told as it printed.
#[tokio::test]
async fn a_stopped_run_says_who_stopped_it_and_that_its_build_had_not_finished() {
    for (by, force, said) in [
        (StoppedBy::Person, false, "stopped by the person"),
        (StoppedBy::Pause, true, "stopped when the Job paused"),
    ] {
        let home = TempDir::new();
        let fleet = Arc::new(a_fleet(&home, FakeWorkProduct::changed(&[])));
        let root = fleet.repositories().first().expect("served").root().to_string();
        let (slot, run) = a_running_check(&fleet, &root).await;
        let mut chunk = call(SessionCheckAct::Chunk, &slot);
        chunk.run = Some(run);
        chunk.log = Some(COMPILED.into());
        fleet.session_check_reported(chunk).await.expect("heard");
        fleet.session_check_stopped(run, force, by).await.expect("asks");
        let mut end = call(SessionCheckAct::End, &slot);
        end.run = Some(run);
        end.outcome = Some(SessionCheckState::Failed);
        end.log = Some("$ cargo nextest run\nthe tail\n".into());
        fleet.session_check_reported(end).await.expect("ends");

        let kept = explained(&fleet, run).await;
        assert_eq!(kept.ended_by.as_deref(), Some(said));
        assert_eq!(kept.build_finished, Some(false));
        assert_eq!(
            kept.compiled.as_deref(),
            Some("store: the file `src/lib.rs` has changed")
        );
    }
}

#[tokio::test]
async fn a_run_that_ran_out_of_time_says_so_and_one_that_ended_on_its_own_finished() {
    let home = TempDir::new();
    let fleet = Arc::new(a_fleet(&home, FakeWorkProduct::changed(&[])));
    let root = fleet.repositories().first().expect("served").root().to_string();
    let (slot, timed_out) = a_running_check(&fleet, &root).await;
    let mut end = call(SessionCheckAct::End, &slot);
    end.run = Some(timed_out);
    end.outcome = Some(SessionCheckState::TimedOut);
    fleet.session_check_reported(end).await.expect("ends");
    assert_eq!(explained(&fleet, timed_out).await.ended_by.as_deref(), Some("out of time"));

    let SessionCheckAnswer { run: Some(passed), .. } = fleet
        .session_check_reported(call(SessionCheckAct::Start, &slot))
        .await
        .expect("begins")
    else {
        panic!("held");
    };
    let mut end = call(SessionCheckAct::End, &slot);
    end.run = Some(passed);
    end.outcome = Some(SessionCheckState::Passed);
    end.log = Some(format!("{COMPILED}    Finished `test` profile [unoptimized] target(s) in 3.2s\n"));
    fleet.session_check_reported(end).await.expect("ends");
    let kept = explained(&fleet, passed).await;
    assert_eq!((kept.ended_by.as_deref(), kept.build_finished), (Some("finished"), Some(true)));
}

#[tokio::test]
async fn a_run_still_out_when_its_job_ends_is_kept_as_stopped() {
    let home = TempDir::new();
    let fleet = Arc::new(a_fleet(&home, FakeWorkProduct::changed(&[])));
    let root = fleet.repositories().first().expect("served").root().to_string();
    let (_, run) = a_running_check(&fleet, &root).await;
    fleet.session_checks_ended("s1").await;
    let kept = explained(&fleet, run).await;
    assert_eq!((kept.ended_by.as_deref(), kept.build_finished), (Some("stopped"), Some(false)));
}
