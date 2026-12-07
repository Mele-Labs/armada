//! Fleet's own listener port: claimed out of the lease, taken up again after a
//! crash, and never double-booked over a Fleet that is live.
//!
//! **Two Fleets are two stores**, because a Fleet finds its store through
//! `HOME` — so neither of these tests can lean on one claim table seeing the
//! other's row. What keeps two Fleets apart is the bind-and-connect probe, and
//! the tests that turn on it bind the first port for real rather than
//! describing it as bound.

use std::net::TcpListener;

use core_model::Timestamp;
use store::{PortClaim, PortClaimant, Store};
use testkit::FakeWorkProduct;

use fleet::daemon::Fleet;
use std::cell::RefCell;
use std::collections::HashSet;

use fleet::listener::{bound_listener, claimed_listener_port};
use fleet::ports::{BindConnectProbe, PortProbe, PortRange};
use fleet::runtime::listener_address;
use fleet_support::daemon::fittings;
use fleet::test_support::tmp::TempDir;

/// A range of a test's own, locked to its process and below the ephemeral
/// floor.
///
/// **One range per test, never shared.** Each test is a process of its own and
/// they run at once. They all claimed from one range, so all of them probed
/// the same first port, and a test that had probed it free then lost the bind
/// to another's probe or live listener: `AddrInUse` on CI. Fixed bands at
/// 41_100 came next, but that is inside Linux's ephemeral band, where other
/// tests' connections hold ports — armada-143c.
fn a_range() -> PortRange {
    fleet_support::servers::a_range_of_its_own()
}

fn now() -> Timestamp {
    Timestamp::from_rfc3339("2026-09-11T09:00:00.000Z")
}

/// A store of its own — which is what a Fleet of its own has.
fn a_store(dir: &TempDir, name: &str) -> Store {
    Store::open_migrated_copy(&dir.path().join(name)).expect("a scratch store opens")
}

/// **The port comes from the lease and is written down as a claim.** Nothing
/// in the workspace spells Fleet's port any more.
#[test]
fn fleets_own_port_is_claimed_from_the_range_and_recorded() {
    let dir = TempDir::new();
    let mut store = a_store(&dir, "one.db");
    let range = a_range();

    let port = claimed_listener_port(&mut store, range, &BindConnectProbe, now())
        .expect("a free range hands out a port");

    assert!(
        (range.base()..=range.ceiling()).contains(&port),
        "claimed out of the range, not from a constant: {port}"
    );
    let claim = store
        .port_span_for_fleet_listener()
        .expect("the read succeeds")
        .expect("the claim was written");
    assert_eq!(claim.claimant, PortClaimant::FleetListener);
    assert_eq!(claim.base, port);
    assert_eq!(claim.width, 1, "one listener, one port");
}

/// **Two Fleets run at once on one machine, each on its own port.** The first
/// one's port is really bound for the length of the test, exactly as a running
/// Fleet holds it — which is what makes this the case that used to fail with
/// `Address already in use` rather than two reads of an empty table.
#[test]
fn a_second_fleet_beside_a_live_one_gets_a_port_of_its_own() {
    let dir = TempDir::new();
    let mut first_store = a_store(&dir, "first.db");
    let mut second_store = a_store(&dir, "second.db");
    let range = a_range();

    let first = claimed_listener_port(&mut first_store, range, &BindConnectProbe, now())
        .expect("the first Fleet claims a port");
    let _live = TcpListener::bind(listener_address(first)).expect("the claimed port binds");

    let second = claimed_listener_port(&mut second_store, range, &BindConnectProbe, now())
        .expect("the second Fleet claims a port beside the first");

    assert_ne!(first, second, "two Fleets do not bind one port");
    assert!(
        TcpListener::bind(listener_address(second)).is_ok(),
        "and the second Fleet's port is one it can really bind"
    );
}

/// A probe that finds each port free the first time it is asked, as the real
/// one does in the moment before another process binds it.
#[derive(Default)]
struct FreeWhenFirstAsked(RefCell<HashSet<u16>>);

impl PortProbe for FreeWhenFirstAsked {
    fn free(&self, port: u16) -> bool {
        self.0.borrow_mut().insert(port) || BindConnectProbe.free(port)
    }
}

/// **A port taken between its probe and its bind is claimed again**, so a
/// Fleet starting beside another process does not stop at `Address already in
/// use` (armada-1065).
#[test]
fn a_port_taken_between_its_probe_and_its_bind_is_claimed_again() {
    let dir = TempDir::new();
    let mut store = a_store(&dir, "raced.db");
    let range = a_range();
    let _taken = TcpListener::bind(listener_address(range.base())).expect("the range's first port binds");

    let listener = bound_listener(&mut store, range, &FreeWhenFirstAsked::default(), now())
        .expect("the start claims another port rather than failing");

    let port = listener.local_addr().expect("a bound listener has an address").port();
    assert_ne!(port, range.base(), "not the port something else holds");
    let claim = store
        .port_span_for_fleet_listener()
        .expect("the read succeeds")
        .expect("the claim was written");
    assert_eq!(claim.base, port, "the claim names the port that was bound");
}

/// **A Fleet that crashed does not stop the next one starting.** Its claim is
/// still in the store and nothing is listening on the port, so the next start
/// takes the same port up again rather than refusing or leaking it.
#[test]
fn a_claim_a_crashed_fleet_left_behind_is_taken_up_again() {
    let dir = TempDir::new();
    let mut store = a_store(&dir, "crashed.db");
    let range = a_range();

    // A crash is the release never happening, so the row is left exactly as
    // the first start wrote it.
    let before = claimed_listener_port(&mut store, range, &BindConnectProbe, now())
        .expect("the first start claims a port");
    let after = claimed_listener_port(&mut store, range, &BindConnectProbe, now())
        .expect("the next start is not blocked by the row the crash left behind");

    assert_eq!(
        before, after,
        "the same port, taken up rather than stranded"
    );
    assert_eq!(
        store.every_port_claim().expect("read").len(),
        1,
        "one claim, not one per start"
    );
}

/// **A stale row never double-books a port something else now holds.** The
/// probe decides and the row does not: the claim is given back and a fresh
/// port is picked, so a Fleet starting over its own stale row cannot land on
/// a live Fleet's port.
#[test]
fn a_stale_claim_whose_port_is_held_is_given_back_rather_than_reused() {
    let dir = TempDir::new();
    let mut store = a_store(&dir, "stale.db");
    let range = a_range();

    let stale = claimed_listener_port(&mut store, range, &BindConnectProbe, now())
        .expect("the first start claims a port");
    // Something else takes it while this Fleet is down — another Fleet under
    // another home, or a program with nothing to do with Armada.
    let _live = TcpListener::bind(listener_address(stale)).expect("the port binds");

    let fresh = claimed_listener_port(&mut store, range, &BindConnectProbe, now())
        .expect("a fresh port is claimed instead");

    assert_ne!(
        fresh, stale,
        "the port something is listening on is not handed out"
    );
    let claim = store
        .port_span_for_fleet_listener()
        .expect("read")
        .expect("a claim");
    assert_eq!(claim.base, fresh, "the row names the port actually taken");
    assert_eq!(
        store.every_port_claim().expect("read").len(),
        1,
        "the stale row was released rather than left beside the new one"
    );
}

/// **Fleet's own port is not the main checkout's span and not a Job's.** All
/// three are claims in one store, read back through one `every_port_claim`
/// before any of them probes a candidate.
#[test]
fn the_listener_port_never_overlaps_a_span_already_claimed() {
    let dir = TempDir::new();
    let mut store = a_store(&dir, "three.db");
    let range = a_range();
    store
        .claim_port_span(&PortClaim {
            claimant: PortClaimant::Checkout(String::from("/repos/one")),
            base: range.base(),
            width: 8,
            claimed_at: now(),
        })
        .expect("the main checkout claims first");

    let port = claimed_listener_port(&mut store, range, &BindConnectProbe, now())
        .expect("a port beside it");

    assert!(
        !(range.base()..range.base() + 8).contains(&port),
        "outside the span already claimed: {port}"
    );
    assert_eq!(
        store.every_port_claim().expect("read").len(),
        2,
        "two claimants in one store, which is what a Fleet serving a repository is"
    );
}

/// **The port is given back when Fleet stops**, beside the main checkout's
/// span and from the same place — the composition root, once the turn loop has
/// drained.
#[tokio::test]
async fn the_listener_port_is_released_when_fleet_stops() {
    let home = TempDir::new();
    let fleet = Fleet::assembled(fittings(&home, FakeWorkProduct::changed(&["src/log.rs"])));
    fleet
        .store()
        .lock()
        .await
        .claim_port_span(&PortClaim {
            claimant: PortClaimant::FleetListener,
            base: 41_500,
            width: 1,
            claimed_at: now(),
        })
        .expect("the listener's claim is recorded");

    fleet.released_listener_port().await;

    assert_eq!(
        fleet
            .store()
            .lock()
            .await
            .port_span_for_fleet_listener()
            .expect("read"),
        None,
        "a Fleet that has stopped holds no port"
    );
}
