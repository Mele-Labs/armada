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
use crate::daemon::fittings;
use fleet::test_support::tmp::TempDir;

pub type Fixture = Fleet;

/// `storybook` serves and answers; `falls_over` exits on its first line while
/// its `ready` never passes; `never_built`'s `run` fails, so its `serve` never
/// starts. `fmt` is a Command, and never a server.
pub const MANIFEST: &str = r#"version: 1
id: 01FIXTUREMANIFEST
ports:
  storybook: {}
commands:
  storybook:
    serve: python3 -m http.server ${port.storybook} --bind 127.0.0.1
    ready: curl -sf http://127.0.0.1:${port.storybook}/
    links:
      - url: http://localhost:${port.storybook}
        name: Storybook
  falls_over:
    serve: "/bin/sh -c 'echo about to fall over; exit 7'"
    ready: /usr/bin/false
  never_built:
    run: "/bin/sh -c 'echo building; exit 2'"
    serve: python3 -m http.server ${port.storybook} --bind 127.0.0.1
  fmt:
    run: /usr/bin/true
"#;

pub fn a_fleet_serving(home: &TempDir, events: &api::Broadcaster) -> Arc<Fixture> {
    a_fleet_holding(home, events, MANIFEST, MANIFEST)
}

/// `on_disk` is what a Job snapshots when it is created; `held` is what Fleet
/// runs on. **The two differ where `armada.yml` changed after a Job froze
/// it**, which is the case a Job's servers must not follow.
pub fn a_fleet_holding(
    home: &TempDir,
    events: &api::Broadcaster,
    on_disk: &str,
    held: &str,
) -> Arc<Fixture> {
    Arc::new(Fleet::assembled(fittings_holding(
        home, events, on_disk, held,
    )))
}

/// [`a_fleet_holding`]'s fittings, for a case that changes one before assembly.
pub fn fittings_holding(
    home: &TempDir,
    events: &api::Broadcaster,
    on_disk: &str,
    held: &str,
) -> Fittings {
    let path = home.path().join("armada.yml");
    std::fs::write(&path, on_disk).expect("the file a Job snapshots");
    let mut fittings = fittings(home, FakeWorkProduct::changed(&["src/log.rs"]));
    fittings.starting().manifest = Manifest::parse(&path, held).expect("the Manifest Fleet holds");
    fittings.events = events.clone();
    fittings.concurrency = Concurrency::of(2);
    fittings.port_range = a_range_of_its_own();
    fittings
}

/// How many ports a fixture's range holds, and the floor of the band they are
/// taken from.
pub const SPAN: u16 = 20;
pub const BAND_FLOOR: u16 = 20_000;

/// A range no other test is claiming from. **Each test is a process of its
/// own with a store of its own**, so two claiming from one range could be
/// handed one span, and the second server would find its port taken — which
/// one store per Fleet rules out everywhere but here.
///
/// **Below the platform's ephemeral floor, which is the rule Armada already
/// follows in production.** `settings.port-range-ceiling` defaults to *the
/// platform's ephemeral port floor minus one*, and `detect_ceiling` is what
/// reads it, "so nothing here hands out a port the kernel will also hand out".
/// This fixture did the exact opposite until 30 Sep 2026: it bound
/// `127.0.0.1:0`, took the ephemeral port the kernel handed back, and built
/// its range there — inside the band every other test's `bind(:0)` is served
/// from. It then dropped the listener, so even that one port was released
/// before use, and `base + 1 ..= base + 19` were never looked at at all.
///
/// `tests::preview::two_checkouts_of_one_repository_serve_at_once_on_their_own_spans`
/// starts two servers and asserts they take different ports, so it is the one
/// that reaches for the second: it refused the merge line three times on
/// 30 Sep with `it ended before serving … exit 1` and `Something else is
/// answering on port <n> now`, on ports 59053, 64669 and one before them —
/// every one of them above 49152, this machine's `net.inet.ip.portrange.first`.
/// It passed alone every time. 3,835 tests run in parallel here.
///
/// **The slot is picked from the process id and then walked**, so two test
/// processes rarely start from the same one.
///
/// **And it is locked before it is probed.** A span found free is let go
/// before the server binds it, so a probe alone let two processes take one
/// span: `it_stops_when_the_job_ends_before_its_span_goes_and_its_port_is_free`
/// failed 2 in 2,053 stress runs with python exiting 1 on port 40020.
pub fn a_range_of_its_own() -> PortRange {
    let (base, _released) = a_span_held_below_the_floor();
    PortRange::of(base, base + SPAN - 1, 1)
}

/// The base of a free span below the ephemeral floor, locked to this process
/// for its life, with every port in it still bound by the caller.
pub fn a_span_held_below_the_floor() -> (u16, Vec<std::net::TcpListener>) {
    let top = detect_ceiling().saturating_sub(SPAN);
    let slots = top.saturating_sub(BAND_FLOOR) / SPAN;
    assert!(slots > 0, "no room for a span below {top}");
    let first = u16::try_from(std::process::id() % u32::from(slots)).unwrap_or(0);
    for step in 0..slots {
        let base = BAND_FLOOR + ((first + step) % slots) * SPAN;
        let Some(lock) = a_slot_locked(base) else {
            continue;
        };
        if let Some(held) = a_span_held(base) {
            kept_until_exit(lock);
            return (base, held);
        }
    }
    panic!("no run of {SPAN} free ports in {slots} slots below {top}");
}

/// An exclusive `flock` on this slot's file, or `None` where another test
/// process holds it. The kernel lets go when the holder exits, however it
/// exits, so a test that crashed leaves no slot taken.
pub fn a_slot_locked(base: u16) -> Option<std::fs::File> {
    let dir = std::env::temp_dir().join("armada-fleet-port-spans");
    std::fs::create_dir_all(&dir).expect("the directory slot locks live in");
    let file = std::fs::File::create(dir.join(format!("{base}.lock"))).expect("a slot's lock file");
    file.try_lock().ok().map(|()| file)
}

/// Hold a slot's lock until the process exits. Under nextest each test is a
/// process of its own, so that is the test's life; the fixture hands back only
/// the Fleet, and has nowhere shorter-lived to keep it.
pub fn kept_until_exit(lock: std::fs::File) {
    static KEPT: std::sync::Mutex<Vec<std::fs::File>> = std::sync::Mutex::new(Vec::new());
    KEPT.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .push(lock);
}

/// Whether every port from `base` up holds nothing right now.
///
/// **Bound all at once and released all at once.** Taking each and releasing
/// it before taking the next is how the span comes back part-claimed by
/// somebody else while this is still counting.
pub fn a_span_is_free(base: u16) -> bool {
    a_span_held(base).is_some()
}

/// Every port from `base` up, bound, or `None` if any one of them is taken.
pub fn a_span_held(base: u16) -> Option<Vec<std::net::TcpListener>> {
    (0..SPAN)
        .map(|step| std::net::TcpListener::bind(("127.0.0.1", base + step)).ok())
        .collect()
}

/// **No deadline.** Python starting and `ready` passing took longer than 30s
/// only when the whole machine stalled for 30s, and that is not a failure of
/// anything these tests claim.
pub async fn next_event(
    watching: &mut Subscription,
    wanted: impl Fn(&Event) -> bool,
) -> Event {
    loop {
        match watching.next().await {
            Some(Next::Send(delivered)) if wanted(&delivered.event) => return delivered.event,
            Some(_) => continue,
            None => panic!("the stream closed"),
        }
    }
}

/// This server serving — or a failure naming how it ended instead, rather
/// than a wait that runs out and says nothing.
pub async fn serving(watching: &mut Subscription, id: &str) -> ServerState {
    match next_event(watching, |event| {
        matches!(
            event,
            Event::ServerServing(state) | Event::ServerExited(state) if state.id == id
        )
    })
    .await
    {
        Event::ServerServing(state) => state,
        Event::ServerExited(state) => panic!("it ended before serving: {state:?}"),
        _ => unreachable!("the filter admits only this server"),
    }
}

pub async fn exited(watching: &mut Subscription, id: &str) -> ServerState {
    match next_event(
        watching,
        |event| matches!(event, Event::ServerExited(state) if state.id == id),
    )
    .await
    {
        Event::ServerExited(state) => state,
        _ => unreachable!("the filter admits only this server ending"),
    }
}

// A server outlives the Fleet that started it, and the next Fleet takes it back.
//
// **A real `sleep`, left by a Fleet that is not there**: the server is spawned as Fleet spawns it,
// its record written as Fleet writes it, and the `Served` dropped, which is all that is left of a
// Fleet that stopped. Every one is ended by the test, through the stop path under test or, where
// nothing adopted it, by the group call that `TempDir` makes too.

use fleet::process::{holder_of, Holder as Process, StartedAt};
use fleet::servers::{left, Holder};

/// One `sleep` Fleet left running, and the record that finds it.
pub struct Left {
    pub state: ServerState,
    pub group: std::num::NonZeroU32,
    pub started: StartedAt,
    pub dir: std::path::PathBuf,
}

/// Start `sleep` as a server is started and let go of it, with `port` as its one port and a record
/// in the directory a server under the main checkout has. `checkout` is the folder it serves.
pub fn a_server_left_running(fleet: &Fixture, home: &TempDir, checkout: &str, port: u16) -> Left {
    let id = format!("01LEFT{port}");
    let dir = home.path().join(".armada/servers/main").join(&id);
    std::fs::create_dir_all(&dir).expect("its directory");
    let log = dir.join(fleet::rehearsing::records::LOG);
    let served = checks_runner::Served::spawn_logging("sleep 300", home.path(), &[], &log)
        .expect("it starts");
    let group = served.group().and_then(std::num::NonZeroU32::new).expect("a group");
    fleet::test_support::tmp::spawned_in(group, home.path());
    let Ok(Process::Held(started)) = holder_of(group.get()) else {
        panic!("a process was just started")
    };
    let state = ServerState {
        id: id.clone(),
        name: "storybook".to_string(),
        manifest_id: Some(ipc::ManifestId::from(fleet.first().manifest().id())),
        checkout: ipc::ServerCheckout {
            path: checkout.to_string(),
            branch: None,
            commit: None,
            behind: Some(0),
        },
        phase: ServerPhase::Serving,
        serve: "sleep 300".to_string(),
        ports: vec![ipc::ServerPort { name: "storybook".to_string(), port }],
        links: Vec::new(),
        started_by: StartedBy::Person,
        session_id: None,
        started_at: ipc::Instant::from(&fleet.now()),
        serving_since: Some(ipc::Instant::from(&fleet.now())),
        ended_at: None,
        exit_code: None,
        ended: None,
        stopped: false,
        log: format!(".armada/servers/main/{id}/{}", fleet::rehearsing::records::LOG),
    };
    let probe = left::Probe { worktree: home.path().to_string_lossy().into_owned(), ..left::Probe::default() };
    left::recorded(&dir, &state, &probe, "main-checkout", group.get(), &started).expect("its record");
    drop(served);
    Left { state, group, started, dir }
}

pub fn is_running(left: &Left) -> bool {
    matches!(holder_of(left.group.get()), Ok(Process::Held(now)) if now == left.started)
}

/// Ask until the group's leader is gone, which is a kill landing and the zombie being reaped.
pub async fn gone(left: &Left) {
    for _ in 0..250 {
        if !is_running(left) {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    panic!("the server is still there");
}
