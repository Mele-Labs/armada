//! What the runtime file proves, and what it refuses to claim.
//!
//! The two the step names are `the_runtime_file_round_trips` and
//! `a_file_naming_a_dead_pid_reads_as_stale_rather_than_live`. The rest are
//! here because those two pass under a design that cannot tell a recycled pid
//! from a live Fleet, which is the gap the whole file exists to close.

use std::net::{Ipv4Addr, SocketAddr, TcpListener};
use std::path::Path;

use ipc::ProtocolId;

use fleet::process::{holder_of, Holder, StartedAt};
use fleet::runtime::{self, listener_address, Presence, RuntimeFile, Staleness};
use fleet::test_support::tmp::TempDir;

fn id() -> ProtocolId {
    ProtocolId::current()
}

/// Our own start time, as the OS reports it.
fn our_start() -> StartedAt {
    match holder_of(std::process::id()).expect("the probe runs") {
        Holder::Held(started_at) => started_at,
        Holder::Vacant => panic!("the test process holds its own pid"),
    }
}

/// Put a runtime file at `path` with fields chosen by the test.
fn plant(path: &Path, pid: u32, started_at: StartedAt, port: u16) {
    let body = ipc::encode(&RuntimeFile {
        protocol_id: id(),
        pid,
        port,
        started_at,
        build: None,
    })
    .expect("four scalars serialise");
    std::fs::write(path, body).expect("the scratch directory is writable");
}

fn vacancy_at(path: &Path) -> runtime::Vacancy {
    runtime::read(path)
        .expect("a readable path")
        .vacancy(path)
        .expect("nothing live holds a scratch path")
}

// ------------------------------------------------------------- round trip

#[test]
fn the_runtime_file_round_trips() {
    let dir = TempDir::new();
    let path = dir.runtime_file();

    let published = RuntimeFile::publish(vacancy_at(&path), 12345, id()).expect("it publishes");

    let Presence::Running(read_back) = runtime::read(&path).expect("it reads") else {
        panic!("the process that wrote it is still alive, so it is running");
    };
    assert_eq!(read_back, *published.file());
    assert_eq!(read_back.pid, std::process::id());
    assert_eq!(read_back.port, 12345);
    assert_eq!(read_back.protocol_id, id());
}

#[test]
fn the_file_carries_the_port_that_was_actually_bound() {
    let dir = TempDir::new();
    let path = dir.runtime_file();

    // Port zero, so the number in the file can only have come from the bound
    // listener. Publishing a port nothing is listening on is the one thing this
    // file must never do.
    let listener =
        TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0))).expect("loopback binds");
    let bound = listener
        .local_addr()
        .expect("a bound listener has an address");

    let published =
        RuntimeFile::publish(vacancy_at(&path), bound.port(), id()).expect("it publishes");

    assert_eq!(published.file().port, bound.port());
    assert_ne!(published.file().port, 0);
}

/// **The host is a constant and the port is an argument.** Fleet's port comes
/// from the lease now, so the only thing this function decides is that the
/// bind is on loopback — and it has to decide that for every port it is given,
/// not for one number written here.
#[test]
fn the_listener_address_is_loopback_at_whatever_port_it_is_given() {
    for port in [1_024u16, 40_000, 47_821] {
        let address = listener_address(port);
        assert!(address.ip().is_loopback());
        assert_eq!(address.port(), port);
    }
}

#[test]
fn nothing_in_the_file_names_a_host() {
    let dir = TempDir::new();
    let path = dir.runtime_file();
    let _published = RuntimeFile::publish(vacancy_at(&path), 12345, id()).expect("it publishes");

    let text = std::fs::read_to_string(&path).expect("it was written");
    // The host is a constant in the crate, so there is no field an edited file
    // could put a routable address into.
    assert!(!text.contains("127.0.0.1"), "{text}");
    assert!(!text.contains("host"), "{text}");
    assert!(!text.contains("address"), "{text}");
}

// ------------------------------------------------------------------ exits

#[test]
fn a_clean_exit_removes_the_file() {
    let dir = TempDir::new();
    let path = dir.runtime_file();

    let published = RuntimeFile::publish(vacancy_at(&path), 12345, id()).expect("it publishes");
    assert!(path.exists());

    drop(published);

    assert!(!path.exists());
    assert_eq!(
        runtime::read(&path).expect("a missing file is not a failure"),
        Presence::NotRunning
    );
}

#[test]
fn no_file_is_not_running_rather_than_an_error() {
    let dir = TempDir::new();
    assert_eq!(
        runtime::read(&dir.runtime_file()).expect("nothing there is an answer, not a failure"),
        Presence::NotRunning
    );
}

// ----------------------------------------------------------------- stale

#[tokio::test]
async fn a_file_naming_a_dead_pid_reads_as_stale_rather_than_live() {
    let dir = TempDir::new();
    let path = dir.runtime_file();

    // A real pid that a real process really held, and then released — not a
    // number picked to be absent. The property under test is that the check
    // notices a Fleet that died, and a synthetic pid cannot exercise it.
    let mut child = fleet::Detached::program("/bin/sh")
        .args(["-c", "exit 0"])
        .spawn()
        .expect("a shell spawns");
    let dead = child.id().expect("a spawned child has a pid");
    child.wait().await.expect("it exits and is reaped");

    plant(&path, dead, our_start(), 12345);

    match runtime::read(&path).expect("it reads") {
        Presence::Stale {
            why: Staleness::PidDead,
            found,
        } => assert_eq!(found.pid, dead),
        other => panic!("a dead pid is stale, not {other:?}"),
    }
}

#[test]
fn a_live_pid_that_is_not_this_fleets_boot_is_stale_rather_than_running() {
    let dir = TempDir::new();
    let path = dir.runtime_file();

    // Our own pid — unquestionably alive — with a start time that is not ours.
    // This is the recycled-pid case, and it is the one v1's check could not
    // see: liveness alone answers "yes" here.
    plant(
        &path,
        std::process::id(),
        StartedAt::carried("Thu Jan  1 00:00:00 1970"),
        12345,
    );

    match runtime::read(&path).expect("it reads") {
        Presence::Stale {
            why: Staleness::PidHeldByAnother { holder },
            found,
        } => {
            assert_eq!(found.pid, std::process::id());
            assert_eq!(holder, our_start());
        }
        other => panic!("a pid held by something else is stale, not {other:?}"),
    }
}

#[test]
fn a_stale_file_is_replaced_by_the_next_start() {
    let dir = TempDir::new();
    let path = dir.runtime_file();

    plant(
        &path,
        std::process::id(),
        StartedAt::carried("Thu Jan  1 00:00:00 1970"),
        1,
    );
    let presence = runtime::read(&path).expect("it reads");
    let vacancy = presence
        .vacancy(&path)
        .expect("a stale file yields a vacancy");
    assert!(matches!(
        vacancy.replacing(),
        Some(Staleness::PidHeldByAnother { .. })
    ));

    let _published = RuntimeFile::publish(vacancy, 12345, id()).expect("it publishes over it");

    let Presence::Running(now) = runtime::read(&path).expect("it reads") else {
        panic!("the replacement names this live process");
    };
    assert_eq!(now.port, 12345);
    assert_eq!(now.started_at, our_start());
}

// ------------------------------------------------------------- refusals

#[test]
fn a_live_runtime_file_yields_no_vacancy() {
    let dir = TempDir::new();
    let path = dir.runtime_file();
    let _published = RuntimeFile::publish(vacancy_at(&path), 12345, id()).expect("it publishes");

    let presence = runtime::read(&path).expect("it reads");
    assert!(
        presence.vacancy(&path).is_none(),
        "a second Fleet must not be able to spell the call that overwrites the first"
    );
}

#[test]
fn a_file_that_does_not_parse_is_refused_rather_than_read_as_not_running() {
    let dir = TempDir::new();
    let path = dir.runtime_file();
    std::fs::write(&path, b"{ this is not a runtime file").expect("it writes");

    let why = runtime::read(&path).expect_err("a file Fleet did not write is refused");
    assert!(
        matches!(why, runtime::ReadError::Undecodable { .. }),
        "{why:?}"
    );
    // The chain is traversable rather than a sentence: there is a cause under
    // the refusal, and it belongs to the codec.
    assert!(std::error::Error::source(&why).is_some());
}

#[test]
fn a_field_a_reader_has_never_heard_of_is_ignored() {
    let dir = TempDir::new();
    let path = dir.runtime_file();
    std::fs::write(
        &path,
        format!(
            r#"{{"protocol_id":"0123456789abcdef","pid":{},"port":12345,"started_at":"{}","measured_at":"later"}}"#,
            std::process::id(),
            our_start()
        ),
    )
    .expect("it writes");

    // An additive change to this file must not break an older reader, for the
    // same reason it must not break an older peer on the wire.
    assert!(matches!(
        runtime::read(&path).expect("it reads"),
        Presence::Running(_)
    ));
}

/// A Fleet from before IDs wrote a version pair. It reads, as an ID nothing
/// equals, so the mismatch screen names it rather than a file nothing wrote.
#[test]
fn a_runtime_file_from_before_ids_reads_as_an_id_nothing_equals() {
    let dir = TempDir::new();
    let path = dir.runtime_file();
    std::fs::write(
        &path,
        format!(
            r#"{{"protocol_version":{{"major":23,"minor":71}},"pid":{},"port":12345,"started_at":"{}"}}"#,
            std::process::id(),
            our_start()
        ),
    )
    .expect("it writes");

    let Presence::Running(found) = runtime::read(&path).expect("it reads") else {
        panic!("our own pid is held by us");
    };
    assert_eq!(found.protocol_id, ProtocolId::default());
}

#[test]
fn the_kept_build_is_the_folder_under_builds_the_executable_sits_in_and_none_from_a_tree() {
    let support = TempDir::new();
    let build = support.path().join("builds").join("2026-11-13T004852Z-126b4bb");
    let bundled = build.join("Armada Fleet.app/Contents/MacOS");
    std::fs::create_dir_all(&bundled).expect("it creates");
    std::fs::write(bundled.join("armada"), "").expect("it writes");
    std::os::unix::fs::symlink("Armada Fleet.app/Contents/MacOS/armada", build.join("armada")).expect("it links");
    std::os::unix::fs::symlink("2026-11-13T004852Z-126b4bb", support.path().join("builds").join("current")).expect("it links");
    let tree = support.path().join("tree").join("target").join("debug");
    std::fs::create_dir_all(&tree).expect("it creates");
    std::fs::write(tree.join("armada"), "").expect("it writes");

    let kept = Some("2026-11-13T004852Z-126b4bb".to_string());
    assert_eq!(runtime::kept_build_of(&build.join("armada"), support.path()), kept);
    assert_eq!(runtime::kept_build_of(&bundled.join("armada"), support.path()), kept, "the bundled binary is in its build");
    assert_eq!(runtime::kept_build_of(&support.path().join("builds/current/armada"), support.path()), kept, "current resolves to its build");
    assert_eq!(runtime::kept_build_of(&tree.join("armada"), support.path()), None);
}

#[test]
fn the_fleet_launchd_runs_from_its_one_path_is_the_build_placed_there() {
    let support = TempDir::new();
    let placed = support.path().join("fleet/Armada Fleet.app/Contents/MacOS");
    std::fs::create_dir_all(&placed).expect("it creates");
    std::fs::write(placed.join("armada"), "").expect("it writes");
    std::fs::create_dir_all(support.path().join("builds")).expect("it creates");

    assert_eq!(runtime::kept_build_of(&placed.join("armada"), support.path()), None, "nothing says which build it is yet");
    std::fs::write(support.path().join("fleet/build"), "2026-11-16T153915Z-6aa1c22\n").expect("it writes");
    assert_eq!(runtime::kept_build_of(&placed.join("armada"), support.path()), Some("2026-11-16T153915Z-6aa1c22".to_string()));
}

#[test]
fn the_build_is_left_out_of_the_file_when_there_is_none_and_read_back_when_there_is() {
    let file = RuntimeFile { protocol_id: id(), pid: 7, port: 40000, started_at: our_start(), build: None };
    let body = ipc::encode(&file).expect("it encodes");
    assert!(!body.contains("build"), "{body}");

    let kept = RuntimeFile { build: Some("2026-11-13T004852Z-126b4bb".into()), ..file };
    let body = ipc::encode(&kept).expect("it encodes");
    assert!(body.contains(r#""build":"2026-11-13T004852Z-126b4bb""#));
    let back: RuntimeFile = ipc::decode("runtime file", body.as_bytes()).expect("it decodes");
    assert_eq!(back, kept);
}
