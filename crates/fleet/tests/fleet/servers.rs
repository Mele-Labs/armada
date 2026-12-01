//! A Command with `serve`, held by Fleet — issue #623's definition of done,
//! case by case, against real processes.
//!
//! **A real server and a real `ready`**: `python3 -m http.server` and `curl`,
//! because whether a port answers and is free again is what a fake cannot
//! stand in for — `crate::ports_dispatch`'s reason, one module over.
//!
//! **Over 500 lines and one file**, for `crate::rehearsing`'s reason:
//! every case stands on the one fixture above it — a Manifest, a Fleet on a
//! range of its own, a running Job — and split files would each import it to
//! assert one line of the definition of done.

use std::sync::Arc;

use api::{Next, Subscription};
use config::Manifest;
use ipc::{Event, ServerPhase, ServerState, StartedBy};
use testkit::FakeWorkProduct;

use fleet::checkouts::Checkout;
use fleet::daemon::{Fittings, Fleet};
use fleet::ports::{detect_ceiling, BindConnectProbe, PortProbe, PortRange};
use fleet::servers::Unservable;
use fleet::slots::Concurrency;
use fleet_support::daemon::fittings;
use fleet::test_support::tmp::TempDir;

// A server outlives the Fleet that started it, and the next Fleet takes it back.
//
// **A real `sleep`, left by a Fleet that is not there**: the server is spawned as Fleet spawns it,
// its record written as Fleet writes it, and the `Served` dropped, which is all that is left of a
// Fleet that stopped. Every one is ended by the test, through the stop path under test or, where
// nothing adopted it, by the group call that `TempDir` makes too.

use fleet::process::{holder_of, Holder as Process, StartedAt};
use fleet::servers::{left, Holder};
#[allow(unused_imports)]
use fleet_support::servers::*;


/// **A server started with no Job uses the main checkout's span and stops on
/// Stop**, and a second Stop says there is nothing left to stop.
#[tokio::test]
async fn a_server_with_no_job_uses_the_main_checkouts_span_and_stops_on_stop() {
    let home = TempDir::new();
    let events = api::Broadcaster::new();
    let fleet = a_fleet_serving(&home, &events);
    let port = *fleet
        .main_checkout_ports(&fleet.first())
        .await
        .get("storybook")
        .expect("the main checkout's span");
    let mut watching = events.subscribe();

    let (started, _) = Arc::clone(&fleet)
        .hold_server(
            Checkout::main(fleet.first()),
            "storybook",
            StartedBy::Person,
            None,
        )
        .await
        .expect("it starts");
    assert_eq!(started.ports.first().map(|one| one.port), Some(port));
    serving(&mut watching, &started.id).await;

    let stopped = fleet.stopped_server(&started.id).await.expect("it stops");
    assert!(stopped.stopped);
    assert_eq!(stopped.phase, ServerPhase::Exited);
    assert!(BindConnectProbe.free(port), "its port is free");
    assert!(matches!(
        fleet.stopped_server(&started.id).await,
        Err(Unservable::NotRunning { .. })
    ));
}

/// **The span is what is probed, not the base alone.** This is the fixture's
/// own claim rather than a Fleet one, and it exists because the old version of
/// `a_range_of_its_own` bound one port and claimed twenty: a port taken
/// anywhere above the base was invisible to it, and the server that later
/// reached for that port exited with `exit 1` in the middle of somebody else's
/// merge. Deterministic, unlike the failure it is for — the occupied port is
/// held here rather than waited for.
///
/// **The span is the test's own, below the ephemeral floor.** Built around a
/// `bind(:0)` port instead, the release half failed on the merge line (`the
/// span is free once 49395 is let go`): any process's next connection can be
/// handed a port in the ephemeral band.
#[test]
fn a_span_holding_one_taken_port_is_not_free() {
    let (base, mut held) = a_span_held_below_the_floor();

    // Above the base and inside the span, which is exactly what went unchecked.
    let taken = held.swap_remove(usize::from(SPAN / 2));
    let port = taken.local_addr().expect("its own address").port();
    drop(held);
    assert!(!a_span_is_free(base), "a span holding {port} is not free");

    // And the same span once it is released, so this is measuring the port
    // rather than something else about the range.
    drop(taken);
    assert!(
        a_span_is_free(base),
        "the span is free once {port} is let go"
    );
}

/// Every port in a range this hands out binds, and every one of them sits
/// below the floor the kernel hands ephemeral ports out from — which is the
/// half that stops another test's `bind(:0)` landing inside this span.
#[test]
fn a_range_of_its_own_hands_out_a_free_span_below_the_ephemeral_floor() {
    let range = a_range_of_its_own();
    assert!(
        range.ceiling() <= detect_ceiling(),
        "{} is not below the ephemeral floor",
        range.ceiling()
    );
    for port in range.base()..=range.ceiling() {
        std::net::TcpListener::bind(("127.0.0.1", port))
            .unwrap_or_else(|why| panic!("{port} in the handed-out range is taken: {why}"));
    }
}

/// **A span handed out stays its taker's**, so a second process walking to it
/// moves on rather than probing ports the first has not bound yet. A second
/// open of the lock file stands in for that process: `flock` is held per open,
/// not per process.
#[test]
fn a_span_handed_out_is_not_handed_out_again() {
    let (base, released) = a_span_held_below_the_floor();
    drop(released);
    assert!(
        a_slot_locked(base).is_none(),
        "{base} is free to bind, and still not free to take"
    );
}

/// **Dropping a server's handle leaves it running**, which is what a Fleet stopping does to
/// every one it holds. Fleet's own stop path is what ends it afterwards.
#[tokio::test]
async fn a_server_is_left_running_when_its_handle_is_dropped() {
    let home = TempDir::new();
    let fleet = a_fleet_serving(&home, &api::Broadcaster::new());
    let left = a_server_left_running(&fleet, &home, fleet.first().root(), 40_001);
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert!(is_running(&left), "the handle going did not end it");
    fleet::group::end_the_group(left.group);
    gone(&left).await;
}

/// **A live record whose checkout is there is taken back as it was**: the same id, name and
/// port, serving, with its port still the checkout's own. Stop then ends its group.
#[tokio::test]
async fn a_server_a_fleet_left_is_adopted_serving_with_its_port_claimed_and_stops_on_stop() {
    let home = TempDir::new();
    let events = api::Broadcaster::new();
    let fleet = a_fleet_serving(&home, &events);
    let root = fleet.first().root().to_string();
    let port = *fleet
        .main_checkout_ports(&fleet.first())
        .await
        .get("storybook")
        .expect("the main checkout's span");
    // Bound as the server would have it, so the boot probe finds the span taken.
    let _bound = std::net::TcpListener::bind(("127.0.0.1", port)).expect("the port is free");
    let left = a_server_left_running(&fleet, &home, &root, port);

    let reaped = fleet.adopted_left_servers(fleet.first().records_root()).await;
    assert_eq!((reaped.adopted, reaped.ended), (1, 0));
    let listed = fleet.server_list().servers;
    let adopted = listed.iter().find(|one| one.id == left.state.id).expect("it is held again");
    assert_eq!(adopted.phase, ServerPhase::Serving);
    assert_eq!(adopted.name, left.state.name);
    assert_eq!(adopted.log, left.state.log);
    assert_eq!(adopted.ports, left.state.ports);
    assert_eq!(
        fleet.servers().ports_live(&Holder::Checkout(root.clone())),
        left.state.ports,
        "its port is one its checkout has up"
    );
    assert!(left.dir.join("held").exists(), "its record stays until it ends");

    fleet.reconciled_checkout_ports().await;
    assert!(
        fleet.store().lock().await.port_span_for_checkout(&root).expect("read").is_some(),
        "the span it is on is still claimed after the boot probe found it taken"
    );

    let stopped = fleet.stopped_server(&left.state.id).await.expect("it stops");
    assert!(stopped.stopped);
    assert_eq!(stopped.phase, ServerPhase::Exited);
    gone(&left).await;
    assert!(!left.dir.join("held").exists(), "an ended server leaves no record");
}

/// **An adopted server that dies is an ended one**, told as an exit is, and not a stop.
#[tokio::test]
async fn an_adopted_server_that_dies_is_seen_as_ended() {
    let home = TempDir::new();
    let events = api::Broadcaster::new();
    let fleet = a_fleet_serving(&home, &events);
    let left = a_server_left_running(&fleet, &home, fleet.first().root(), 40_002);
    let mut watching = events.subscribe();
    fleet.adopted_left_servers(fleet.first().records_root()).await;

    fleet::group::end_the_group(left.group);
    let ended = exited(&mut watching, &left.state.id).await;
    assert_eq!(ended.phase, ServerPhase::Exited);
    assert!(!ended.stopped, "nobody pressed Stop");
    assert!(ended.ended.is_some());
    assert!(fleet.servers().ports_live(&Holder::Checkout(fleet.first().root().to_string())).is_empty());
    assert!(!left.dir.join("held").exists());
}

/// **A process that is not the one recorded is never adopted or ended**: the pid was reused, so
/// the record is dropped and the stranger left running.
#[tokio::test]
async fn a_reused_pid_is_neither_adopted_nor_ended() {
    let home = TempDir::new();
    let fleet = a_fleet_serving(&home, &api::Broadcaster::new());
    let left = a_server_left_running(&fleet, &home, fleet.first().root(), 40_003);
    let other = StartedAt::carried("Thu Jan  1 00:00:00 1970");
    left::recorded(&left.dir, &left.state, &left::Probe::default(), "main-checkout", left.group.get(), &other)
        .expect("rewritten");

    let reaped = fleet.adopted_left_servers(fleet.first().records_root()).await;
    assert_eq!((reaped.adopted, reaped.ended, reaped.left_alone), (0, 0, 1));
    assert!(fleet.server_list().servers.is_empty());
    assert!(is_running(&left), "the stranger was not touched");
    assert!(!left.dir.join("held").exists());
    fleet::group::end_the_group(left.group);
    gone(&left).await;
}

/// **A server already gone is dropped**, and a record that cannot be read ends nothing.
#[tokio::test]
async fn a_dead_server_and_an_unreadable_record_are_dropped() {
    let home = TempDir::new();
    let fleet = a_fleet_serving(&home, &api::Broadcaster::new());
    let dead = a_server_left_running(&fleet, &home, fleet.first().root(), 40_004);
    fleet::group::end_the_group(dead.group);
    gone(&dead).await;
    let unreadable = home.path().join(".armada/servers/main/01UNREADABLE");
    std::fs::create_dir_all(&unreadable).expect("a directory");
    std::fs::write(unreadable.join("held"), "server 01UNREADABLE\n").expect("a record");

    let reaped = fleet.adopted_left_servers(fleet.first().records_root()).await;
    assert_eq!((reaped.adopted, reaped.ended, reaped.left_alone), (0, 0, 2));
    assert!(fleet.server_list().servers.is_empty());
    assert!(!dead.dir.join("held").exists());
    assert!(!unreadable.join("held").exists());
}

/// **A server whose checkout is gone has no one to be held for**, and is ended as a crashed
/// Fleet's always were. So is every one a repository added while Fleet runs left.
#[tokio::test]
async fn a_server_whose_checkout_is_gone_is_ended() {
    let home = TempDir::new();
    let fleet = a_fleet_serving(&home, &api::Broadcaster::new());
    let gone_from = home.path().join("a-checkout-that-was-removed");
    let orphan = a_server_left_running(&fleet, &home, &gone_from.to_string_lossy(), 40_005);
    let reaped = fleet.adopted_left_servers(fleet.first().records_root()).await;
    assert_eq!((reaped.adopted, reaped.ended), (0, 1));
    gone(&orphan).await;
    assert!(fleet.server_list().servers.is_empty());
    assert!(!orphan.dir.join("held").exists());

    let added = a_server_left_running(&fleet, &home, fleet.first().root(), 40_006);
    let reaped = fleet.reaped_left_servers(fleet.first().records_root()).await;
    assert_eq!((reaped.adopted, reaped.ended), (0, 1));
    gone(&added).await;
    assert!(fleet.server_list().servers.is_empty());
}

/// **A server recorded before its `ready` passed is held starting, and asked again**: it moves to
/// serving when the probe passes.
#[tokio::test]
async fn an_adopted_server_recorded_before_ready_is_starting_until_ready_passes() {
    let home = TempDir::new();
    let events = api::Broadcaster::new();
    let fleet = a_fleet_serving(&home, &events);
    let left = a_server_left_running(&fleet, &home, fleet.first().root(), 40_007);
    let starting = ServerState { phase: ServerPhase::Starting, serving_since: None, ..left.state.clone() };
    let probe = left::Probe {
        ready: Some("/usr/bin/true".to_string()),
        worktree: home.path().to_string_lossy().into_owned(),
        env: Vec::new(),
    };
    left::recorded(&left.dir, &starting, &probe, "main-checkout", left.group.get(), &left.started)
        .expect("rewritten");
    let mut watching = events.subscribe();

    fleet.adopted_left_servers(fleet.first().records_root()).await;
    let held = fleet.server_list().servers;
    let adopted = held.iter().find(|one| one.id == left.state.id).expect("it is held again");
    assert_eq!(adopted.phase, ServerPhase::Starting, "not said to be up before `ready` passes");

    let serving = serving(&mut watching, &left.state.id).await;
    assert!(serving.serving_since.is_some());
    let stopped = fleet.stopped_server(&left.state.id).await.expect("it stops");
    assert!(stopped.stopped);
    gone(&left).await;
}
