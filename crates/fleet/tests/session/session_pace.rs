//! While the week runs ahead of its pace, a word Fleet starts is held for the lowest Jobs and told once
//! the week is back on pace. A turn the person starts is never held. `docs/concepts/machine.md`,
//! *Fleet paces the week*.

use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};
use std::sync::Arc;

use api::{HostedSessions, Sessions};
use core_model::Timestamp;
use ipc::{SessionFact, SessionId, SessionReport, SessionUsage, TakeHeld};
use testkit::{FakeHarness, FakeWorkProduct};

use fleet::clock::{rfc3339_utc, Clock};
use fleet::daemon::Fleet;
use fleet_support::daemon::fitted_with;
use fleet::test_support::tmp::TempDir;

/// Midnight, the second of September 2026.
const START: &str = "2026-09-02T00:00:00.000Z";
/// Three and a half days on: half of the week has gone, so the pace is 50 percent.
const RESETS: &str = "2026-09-05T12:00:00.000Z";

/// A clock that ticks a second per reading, and jumps when a test says so.
struct Held {
    from: i64,
    ticks: AtomicU64,
    pushed: AtomicI64,
}

impl Clock for Held {
    fn now(&self) -> Timestamp {
        let at = self.from + self.ticks.fetch_add(1, Ordering::SeqCst) as i64 * 1_000 + self.pushed.load(Ordering::SeqCst);
        Timestamp::from_rfc3339(rfc3339_utc(at))
    }
}

fn report(fact: SessionFact) -> SessionReport {
    SessionReport { harness: "a_harness".into(), session_id: SessionId::carried("s1"), fact }
}

async fn a_terminal_session(home: &TempDir) -> (Arc<Fleet>, Arc<Held>) {
    let clock = Arc::new(Held {
        from: Timestamp::from_rfc3339(START).epoch_millis().expect("a time"),
        ticks: AtomicU64::new(0),
        pushed: AtomicI64::new(0),
    });
    let mut fittings = fitted_with(home, FakeWorkProduct::changed(&[]), FakeHarness::that_listens());
    fittings.clock = Arc::clone(&clock) as Arc<dyn Clock>;
    let fleet = Arc::new(Fleet::assembled(fittings));
    let started = SessionFact::Started {
        cwd: "/nowhere".into(),
        title: Some("fix the ledger".into()),
        origin: ipc::SessionOrigin::Terminal,
        mod_version: None,
    };
    fleet.report_session(report(started)).await.unwrap();
    (fleet, clock)
}

/// The weekly window read at `percent`, resetting at [`RESETS`].
async fn read_at(fleet: &Fleet, percent: u32) {
    let plan = vec![ipc::PlanWindow {
        kind: "seven_day".into(),
        percent_used: percent,
        resets_at: Some(ipc::Instant::carried(RESETS)),
        band: ipc::RingBand::of(percent),
    }];
    let measured = SessionFact::Measured { usage: SessionUsage::default(), plan, context_breakdown: None };
    fleet.report_session(report(measured)).await.unwrap();
}

/// What the terminal's mod would be handed if it asked now, joined. **Asking is also what makes the
/// session listening**, which a message to a terminal needs.
async fn handed(fleet: &Fleet) -> String {
    let taken = fleet.take_held_messages(TakeHeld { session_id: "s1".into(), wait_ms: None }).await.unwrap();
    taken.messages.join("\n")
}

#[tokio::test]
async fn a_week_ahead_of_its_pace_is_served_with_the_pace_and_when_it_is_back() {
    let home = TempDir::new();
    let (fleet, _clock) = a_terminal_session(&home).await;
    read_at(&fleet, 80).await;

    let usage = fleet.get_plan_usage().await.unwrap();
    let pace = usage.pace.expect("a weekly window with a reset has a pace");
    assert_eq!(pace.pace_percent, 50);
    assert!(pace.ahead);
    assert!(!pace.at_reset);
    // 80 used less the 5 point margin is reached by 75 percent of the week: 18 hours before the reset
    // at 126 hours in.
    assert_eq!(pace.back_on_pace_at.as_ref().map(|at| at.as_str()), Some("2026-09-03T18:00:00.000Z"));
}

#[tokio::test]
async fn a_week_on_pace_is_served_as_not_ahead() {
    let home = TempDir::new();
    let (fleet, _clock) = a_terminal_session(&home).await;
    read_at(&fleet, 52).await;
    let pace = fleet.get_plan_usage().await.unwrap().pace.expect("a pace");
    assert!(!pace.ahead);
    assert_eq!(pace.back_on_pace_at, None);
}

#[tokio::test]
async fn a_notice_fleet_starts_is_held_while_ahead_and_told_once_back_on_pace() {
    let home = TempDir::new();
    let (fleet, clock) = a_terminal_session(&home).await;
    handed(&fleet).await;
    read_at(&fleet, 80).await;

    let told = fleet.told_by_fleet("s1", "The deploy finished.", ipc::Notice::WatchSaw).await;
    assert!(told.unwrap(), "held is settled, so the caller does not ask again");
    assert!(handed(&fleet).await.is_empty(), "nothing reaches a Job the week is ahead for");

    let rows = fleet.list_sessions(None, None, None).await.unwrap();
    let held = rows.sessions[0].pace_held.as_ref().expect("its row says it is held");
    assert_eq!(held.resumes_at.as_ref().map(|at| at.as_str()), Some("2026-09-03T18:00:00.000Z"));
    assert!(!held.at_reset);

    // A tick while still ahead tells nothing.
    fleet.limits_lifted().await;
    assert!(handed(&fleet).await.is_empty(), "still held before the pace catches up");

    // The pace reaches 75 percent at 18:00 on the third, forty-two hours on.
    clock.pushed.fetch_add(42 * 3_600 * 1_000 + 60_000, Ordering::SeqCst);
    fleet.limits_lifted().await;
    let told = handed(&fleet).await;
    assert!(told.contains("The deploy finished."), "told once back on pace: {told}");
    let rows = fleet.list_sessions(None, None, None).await.unwrap();
    assert_eq!(rows.sessions[0].pace_held, None, "the row is let go with the notice");

    fleet.limits_lifted().await;
    assert!(handed(&fleet).await.is_empty(), "told once");
}

#[tokio::test]
async fn a_held_notice_is_told_when_the_week_resets() {
    let home = TempDir::new();
    let (fleet, clock) = a_terminal_session(&home).await;
    handed(&fleet).await;
    read_at(&fleet, 99).await;
    assert!(fleet.told_by_fleet("s1", "The deploy finished.", ipc::Notice::WatchSaw).await.unwrap());
    assert!(handed(&fleet).await.is_empty());

    // Two days past the reset: the window is gone, so there is no pace to be ahead of.
    clock.pushed.fetch_add(6 * 24 * 3_600 * 1_000, Ordering::SeqCst);
    fleet.limits_lifted().await;
    let told = handed(&fleet).await;
    assert!(told.contains("The deploy finished."), "{told}");
}

#[tokio::test]
async fn a_turn_the_person_starts_is_never_held_while_ahead() {
    let home = TempDir::new();
    let (fleet, _clock) = a_terminal_session(&home).await;
    handed(&fleet).await;
    read_at(&fleet, 99).await;

    assert!(fleet.told_of_his_act("s1", "He answered the question: yes.").await.unwrap());
    let told = handed(&fleet).await;
    assert!(told.contains("He answered the question: yes."), "{told}");

    // A word that answers him, through the gate every notice passes.
    assert!(fleet.told_by_fleet("s1", "He approved the plan.", ipc::Notice::PlanApproved).await.unwrap());
    let told = handed(&fleet).await;
    assert!(told.contains("He approved the plan."), "{told}");
}

#[tokio::test]
async fn the_prioritised_job_is_not_held() {
    let home = TempDir::new();
    let (fleet, _clock) = a_terminal_session(&home).await;
    handed(&fleet).await;
    read_at(&fleet, 99).await;
    fleet.store().lock().await.keep_prioritised_session(Some("s1")).unwrap();

    assert!(fleet.told_by_fleet("s1", "The deploy finished.", ipc::Notice::WatchSaw).await.unwrap());
    let told = handed(&fleet).await;
    assert!(told.contains("The deploy finished."), "the prioritised Job is not among the lowest: {told}");
}
