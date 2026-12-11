//! What an agent standing in a repository is told, and when it is told it
//! instead of being connected.
//!
//! **No socket and no Fleet.** Each of the three decisions is a value in and a
//! sentence out, so what is asserted here is the decision and the wording — and
//! the wording is the whole product for an agent that cannot be connected.

use std::path::Path;
use std::time::Duration;

use fleet::process::StartedAt;
use fleet::runtime::{Presence, RuntimeFile, Staleness};
use ipc::{ManifestId, ManifestSummary, ProtocolId};

use crate::mcp::{door_for, door_served, found_in, listed_once_placed, posted_patiently, reached_patiently, said_at_handshake, served_at, Door, listening, noting, publish, refused, standing_in, stands_in};
use crate::tests::{repository, TempDir};

fn file(id: ProtocolId) -> RuntimeFile {
    RuntimeFile {
        protocol_id: id,
        pid: 4242,
        port: 51888,
        started_at: StartedAt::carried("Tue Sep  1 09:00:00 2026"),
        build: None,
    }
}

fn machine() -> &'static Path {
    Path::new("/Machine/Armada/fleet.json")
}

fn manifest(id: &str) -> ManifestSummary {
    ManifestSummary {
        id: ManifestId::carried(id),
        repository: String::from("armada"),
        path: format!("/repos/{id}/armada.yml"),
        records_root: String::from("/Machine/Armada/records"),
        version: 1,
        checks: Vec::new(),
        auto_merge: String::from("never"),
        review_gate: String::from("human_always"),
        kit: None,
        connectors_off: false,
    }
}

/// The definition of done's first half: a repository Armada knows resolves to
/// the Manifest that names it, and says nothing about a walk it did not make.
#[test]
fn the_repository_you_are_standing_in_is_the_manifest_you_are_asking_about() {
    let dir = TempDir::new();
    dir.write("armada.yml", "version: 1\nid: 01FIXTUREMANIFEST\n");

    let standing = standing_in(dir.path()).expect("the Manifest here");

    assert_eq!(standing.id(), "01FIXTUREMANIFEST");
    assert_eq!(standing.root(), dir.path());
    assert_eq!(standing.adopted(), None, "nothing was adopted");
}

/// **A session started below a root resolves upward to it**, because a person
/// working in a subdirectory is working in the repository above it.
#[test]
fn a_subdirectory_resolves_to_the_repository_above_it() {
    let dir = TempDir::new();
    dir.write("armada.yml", "version: 1\nid: 01FIXTUREMANIFEST\n");
    let inner = dir.path().join("packages/inner");
    std::fs::create_dir_all(&inner).expect("a subdirectory");

    let standing = standing_in(&inner).expect("the Manifest above");

    assert_eq!(standing.id(), "01FIXTUREMANIFEST");
    assert_eq!(standing.root(), dir.path());
}

/// **What it adopted is disclosed, not assumed.** Answering a session about a
/// repository its person did not think they were standing in is the failure the
/// walk introduces, and the handshake is where a model reads what it is in.
#[test]
fn a_session_that_resolved_upward_says_so_and_names_the_root() {
    let dir = TempDir::new();
    dir.write("armada.yml", "version: 1\nid: 01FIXTUREMANIFEST\n");
    let inner = dir.path().join("packages/inner");
    std::fs::create_dir_all(&inner).expect("a subdirectory");

    let said = standing_in(&inner)
        .expect("the Manifest above")
        .adopted()
        .expect("a session that walked says so");

    assert!(said.contains(&inner.display().to_string()), "{said}");
    assert!(said.contains(&dir.path().display().to_string()), "{said}");
}

/// **The walk stops at a repository root.** Carrying on would answer a session
/// about the repository *containing* the one somebody is working in — which is
/// a directory nobody in that session has open.
#[test]
fn a_repository_with_no_manifest_ends_the_walk_rather_than_escaping_it() {
    let outer = TempDir::new();
    outer.write("armada.yml", "version: 1\nid: 01OUTERMANIFEST\n");
    let inner = outer.path().join("vendor/theirs");
    std::fs::create_dir_all(inner.join(".git")).expect("a repository of their own");

    let said = standing_in(&inner).expect_err("their repository is not ours");

    assert!(said.contains("has not been set up for"), "{said}");
    assert!(said.contains(&inner.display().to_string()), "{said}");
    assert!(!said.contains("01OUTERMANIFEST"), "{said}");
}

/// **A slot stands in its repository's Manifest** where the root keeps `armada.yml` out of git,
/// so a slot's checkout has none of its own. Anything else with a `.git` still ends the walk.
#[test]
fn a_slot_or_job_worktree_with_no_manifest_stands_in_its_repositorys() {
    let root = TempDir::new();
    root.write("armada.yml", "version: 1\nid: 01ROOTMANIFEST\n");
    for kept in [".armada/slots/slot-4", ".armada/worktrees/01JOB"] {
        let checkout = root.path().join(kept);
        std::fs::create_dir_all(&checkout).expect("a checkout");
        std::fs::write(checkout.join(".git"), "gitdir: elsewhere\n").expect("a worktree's .git");
        let below = checkout.join("crates/x");
        std::fs::create_dir_all(&below).expect("a folder in it");
        assert_eq!(standing_in(&checkout).expect(kept).id(), "01ROOTMANIFEST");
        assert_eq!(standing_in(&below).expect(kept).id(), "01ROOTMANIFEST");
    }
    let other = root.path().join("vendor/.armada/elsewhere/x");
    std::fs::create_dir_all(other.join(".git")).expect("another repository");
    assert!(standing_in(&other).is_err(), "only a slot or a Job's worktree is its root's");
}

/// **A repository kept in Kit has no `armada.yml` on disk and Fleet serves its Manifest**, so a Job
/// there and in its slots stands in it. Another repository below it, and a root Fleet does not
/// serve, still stand in none.
#[test]
fn a_manifest_fleet_serves_with_nothing_on_disk_is_stood_in() {
    let root = TempDir::new();
    std::fs::create_dir_all(root.path().join(".git")).expect("a repository");
    let mut served = manifest("01KITMANIFEST");
    served.path = root.path().join("armada.yml").display().to_string();
    let served = [served];

    let at_root = served_at(root.path(), None, &served).expect("its root");
    assert_eq!(at_root.id(), "01KITMANIFEST");
    assert_eq!(at_root.adopted(), None);

    let slot = root.path().join(".armada/slots/slot-1");
    std::fs::create_dir_all(slot.join("crates/x")).expect("a slot");
    std::fs::write(slot.join(".git"), "gitdir: elsewhere\n").expect("a worktree's .git");
    assert_eq!(served_at(&slot, None, &served).expect("its slot").id(), "01KITMANIFEST");
    assert_eq!(served_at(&slot.join("crates/x"), None, &served).expect("below its slot").id(), "01KITMANIFEST");

    let theirs = root.path().join("vendor/theirs");
    std::fs::create_dir_all(theirs.join(".git")).expect("another repository");
    assert!(served_at(&theirs, None, &served).is_none(), "another repository ends the walk");

    let elsewhere = TempDir::new();
    std::fs::create_dir_all(elsewhere.path().join(".git")).expect("an unserved repository");
    assert!(served_at(elsewhere.path(), None, &served).is_none());
}

/// **A session Fleet hosts is relayed in a root with no Manifest**: Setup's
/// session runs where `armada.yml` is not written yet, and its permission tool
/// is on this door, so a door with no tools ended it at its first call.
#[test]
fn a_hosted_session_in_a_root_with_no_manifest_is_still_relayed() {
    let root = TempDir::new();
    std::fs::create_dir_all(root.path().join(".git")).expect("a repository");

    assert_eq!(
        door_for(standing_in(root.path()), Some("f7e84798")),
        Ok(Door::WithoutAManifest)
    );
}

/// A repository whose `armada.yml` names `id`, and where the walk from it lands.
fn standing_at(id: &str, session: Option<&str>) -> (TempDir, Door) {
    let root = TempDir::new();
    root.write("armada.yml", &format!("version: 1\nid: {id}\n"));
    let door = door_for(standing_in(root.path()), session).expect("a Manifest");
    (root, door)
}

/// **A session Fleet hosts is relayed in a Manifest that Fleet does not serve**, as in one with
/// none: a Job in another project's repository was muted, so every call it made failed on its
/// `--permission-prompt-tool` (armada-fi4i).
#[test]
fn a_hosted_session_in_a_manifest_fleet_does_not_serve_is_still_relayed() {
    let (_root, found) = standing_at("other", Some("b1c12b0e"));

    let door = door_served(found, Some("b1c12b0e"), |id| stands_in(id, &[manifest("armada")]));

    assert_eq!(door, Ok(Door::WithoutAManifest));
}

/// **Anything else in a Manifest Fleet does not serve is still told why**, and offered nothing.
#[test]
fn a_session_fleet_does_not_host_in_an_unserved_manifest_is_refused_as_before() {
    let (_root, found) = standing_at("other", None);

    let said = door_served(found, None, |id| stands_in(id, &[manifest("armada")])).expect_err("not served");

    assert!(said.contains("you are standing in Manifest `other`"), "{said}");
}

/// A served Manifest is the door within it, for a hosted session as for any other.
#[test]
fn a_served_manifest_is_the_door_within_it() {
    for session in [None, Some("b1c12b0e")] {
        let (_root, found) = standing_at("armada", session);

        let door = door_served(found, session, |id| stands_in(id, &[manifest("armada")])).expect("served");

        assert!(matches!(door, Door::Within(standing) if standing.id() == "armada"));
    }
}

/// **Anything else with no Manifest is still told why and offered nothing**:
/// nothing names a session Fleet could answer it as.
#[test]
fn a_folder_no_session_stands_in_is_refused_as_before() {
    let root = TempDir::new();
    std::fs::create_dir_all(root.path().join(".git")).expect("a repository");

    for session in [None, Some(""), Some("  ")] {
        let said = door_for(standing_in(root.path()), session).expect_err("no session");
        assert!(said.contains("has not been set up for"), "{said}");
    }
}

/// The other end of the walk. **A Manifest in a home directory is not every
/// session's Manifest**, so the search stops there rather than at `/`.
#[test]
fn the_walk_stops_at_the_home_directory() {
    let home = TempDir::new();
    home.write("armada.yml", "version: 1\nid: 01HOMEMANIFEST\n");
    let under = home.path().join("scratch");
    std::fs::create_dir_all(&under).expect("a directory under it");

    assert_eq!(
        found_in(&under, Some(home.path()))
            .expect("the home directory is itself searched")
            .id(),
        "01HOMEMANIFEST"
    );
    let said = found_in(&under, Some(&under)).expect_err("nothing above may be read");
    assert!(said.contains("or in any directory above it"), "{said}");
}

/// **A Manifest that is there and will not parse ends the walk**, rather than
/// being stepped over on the way to a different repository's.
#[test]
fn a_manifest_that_will_not_parse_is_a_refusal_and_not_a_guess() {
    let outer = TempDir::new();
    outer.write("armada.yml", "version: 1\nid: 01OUTERMANIFEST\n");
    let inner = outer.path().join("inner");
    std::fs::create_dir_all(&inner).expect("a subdirectory");
    std::fs::write(
        inner.join("armada.yml"),
        "version: 1\nid: 01FIXTURE\nreview_gate: not-a-gate\n",
    )
    .expect("a Manifest with a value nothing reads");

    let said = standing_in(&inner).expect_err("this one is refused");

    assert!(said.contains("could not be read"), "{said}");
    assert!(!said.contains("01OUTERMANIFEST"), "{said}");
}

#[test]
fn a_running_fleet_is_the_port_in_the_file() {
    assert_eq!(
        listening(
            Ok(Presence::Running(file(ProtocolId::current()))),
            machine()
        ),
        Ok(51888)
    );
}

/// **The one the issue names.** A pid something else holds means the port in
/// that file may be an unrelated program's, and the answer is a sentence rather
/// than a connection.
#[test]
fn a_pid_held_by_another_is_refused_rather_than_guessed_at() {
    let said = listening(
        Ok(Presence::Stale {
            found: file(ProtocolId::current()),
            why: Staleness::PidHeldByAnother {
                holder: StartedAt::carried("Wed Sep  2 11:00:00 2026"),
            },
        }),
        machine(),
    )
    .expect_err("nothing is connected to");

    assert!(said.contains("will not connect to port 51888"), "{said}");
    assert!(said.contains("unrelated program"), "{said}");
}

#[test]
fn the_two_not_running_answers_stay_two_answers() {
    let absent = listening(Ok(Presence::NotRunning), machine()).expect_err("nothing running");
    let dead = listening(
        Ok(Presence::Stale {
            found: file(ProtocolId::current()),
            why: Staleness::PidDead,
        }),
        machine(),
    )
    .expect_err("nothing running");

    assert!(absent.contains("there is no runtime file"), "{absent}");
    assert!(dead.contains("did not exit cleanly"), "{dead}");
    assert_ne!(absent, dead, "two events, two sentences");
}

/// A Fleet on another protocol is still reached: the door only relays, and a
/// session started before a Fleet restart must keep its tools.
#[test]
fn a_fleet_on_another_protocol_is_still_relayed_to() {
    let other = ProtocolId::default();
    let found = file(other);
    let port = found.port;
    assert_eq!(
        listening(Ok(Presence::Running(found)), machine()).expect("relayed"),
        port
    );
}

#[test]
fn a_fleet_serving_another_manifest_answers_nothing_about_this_one() {
    let said = stands_in("mine", &[manifest("theirs")]).expect_err("a different Manifest");

    assert!(
        said.contains("you are standing in Manifest `mine`"),
        "{said}"
    );
    assert!(
        said.contains("theirs"),
        "what it is serving is named: {said}"
    );
    assert!(
        said.contains("/repos/theirs/armada.yml"),
        "and where that one is: {said}"
    );
    assert_eq!(stands_in("mine", &[manifest("mine")]), Ok(()));
}

/// **A refusal is a session that opened.** The handshake succeeds and carries
/// the reason, because a server that fails to start tells the person running
/// the client and never tells the model in it.
#[test]
fn a_session_that_reaches_no_fleet_is_told_at_the_handshake() {
    let why = "Armada is not running on this machine";
    let said = answered(
        br#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}"#,
        why,
    );

    assert!(said.contains(why), "{said}");
    assert!(said.contains("\"serverInfo\""), "it is a handshake: {said}");
    assert!(!said.contains("\"error\""), "not a failed one: {said}");
}

#[test]
fn a_session_that_reaches_no_fleet_offers_no_tools() {
    let said = answered(
        br#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
        "nothing here",
    );

    assert!(said.contains(r#""tools":[]"#), "{said}");
}

/// A call invented anyway is refused as a tool error rather than as a status
/// code: an agent reads the one and can only retry the other.
#[test]
fn a_call_made_anyway_is_refused_in_the_answer() {
    let why = "you are standing in Manifest `mine`";
    let said = answered(
        br#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"list_jobs"}}"#,
        why,
    );

    assert!(said.contains("\"isError\":true"), "{said}");
    assert!(said.contains(why), "{said}");
}

#[test]
fn a_notification_is_not_answered_at_all() {
    assert_eq!(
        refused(
            br#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
            "why"
        ),
        None,
        "JSON-RPC forbids answering one"
    );
}

fn answered(message: &[u8], why: &str) -> String {
    String::from_utf8(refused(message, why).expect("an answer")).expect("text")
}

/// **This repository's own `.mcp.json` already names the door**, byte for byte
/// what publishing would write — so a session opened here reaches Fleet without
/// waiting for the next `armada serve` to rewrite the file.
///
/// Asserted against a copy, so the case reads the repository and writes
/// nothing in it.
#[test]
fn this_repository_publishes_its_own_door() {
    let dir = TempDir::new();
    let theirs =
        std::fs::read_to_string(repository().join(adapters::REPOSITORY_CONFIG)).expect("the file");
    dir.write(adapters::REPOSITORY_CONFIG, &theirs);

    assert_eq!(
        publish(dir.path()).expect("the entry"),
        adapters::Published::AlreadyThere,
        "this repository's {} is not what publishing writes:\n{theirs}",
        adapters::REPOSITORY_CONFIG
    );
}

/// The disclosure rides on Fleet's own handshake rather than replacing it: the
/// scope sentence is still there, and every other answer is untouched.
#[test]
fn the_note_is_added_to_the_handshake_and_to_nothing_else() {
    let handshake = br#"{"jsonrpc":"2.0","id":1,"result":{"instructions":"Every answer is inside Manifest armada."}}"#;
    let listed = br#"{"jsonrpc":"2.0","id":2,"result":{"tools":[]}}"#;

    let noted = String::from_utf8(noting(handshake.to_vec(), Some("It walked up."))).expect("text");

    assert!(noted.contains("It walked up."), "{noted}");
    assert!(
        noted.contains("Every answer is inside Manifest armada."),
        "{noted}"
    );
    assert_eq!(
        noting(listed.to_vec(), Some("It walked up.")),
        listed.to_vec(),
        "an answer with no instructions is carried through byte for byte"
    );
    assert_eq!(
        noting(handshake.to_vec(), None),
        handshake.to_vec(),
        "and so is a handshake where nothing was adopted"
    );
}

/// A Job in a terminal reaches Fleet through this relay and has no start argument of Fleet's, so
/// its handshake says how to name itself and how to reach its acts, after the disclosure.
#[test]
fn a_job_in_a_terminal_is_told_how_to_name_itself_and_reach_its_acts_at_the_handshake() {
    let said = said_at_handshake(None, |_| None).expect("a note");
    assert!(said.contains("CLAUDE_CODE_SESSION_ID"), "{said}");
    assert!(said.contains("`armada job status`"), "{said}");
    assert!(said.contains("`session_id`"), "{said}");

    let both = said_at_handshake(Some("It walked up."), |_| None).expect("a note");
    assert!(both.starts_with("It walked up. "), "{both}");
    assert!(both.ends_with(&said), "{both}");
}

/// A Job Fleet hosts has its id and its acts in its start arguments, and a Drone has no such
/// door, so the handshake adds nothing for either, and only the disclosure where there is one.
#[test]
fn a_hosted_job_and_a_drone_are_told_nothing_more_at_the_handshake() {
    for held in ["ARMADA_SESSION", "ARMADA_DRONE"] {
        let env = |name: &str| (name == held).then(|| String::from("1"));
        assert_eq!(said_at_handshake(None, env), None, "{held}");
        assert_eq!(said_at_handshake(Some("It walked up."), env).as_deref(), Some("It walked up."), "{held}");
    }
}

/// **A tool call made while Fleet restarts waits for it.** The port is bound
/// only after the first poll has failed, as a restarting Fleet binds late.
#[test]
fn a_call_made_while_fleet_is_down_waits_for_it_and_is_answered() {
    use std::io::{Read, Write};
    let probe = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    let port = probe.local_addr().expect("an address").port();
    drop(probe);
    let fleet = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(1500));
        let listener = std::net::TcpListener::bind(("127.0.0.1", port)).expect("the port again");
        let (mut socket, _) = listener.accept().expect("a call");
        // Read the whole request, body included: Linux resets a socket closed
        // with bytes unread, and the client then sees no answer at all.
        let mut request = Vec::new();
        let mut chunk = [0u8; 1024];
        while !request.ends_with(b"{}") {
            match socket.read(&mut chunk) {
                Ok(0) | Err(_) => break,
                Ok(read) => request.extend_from_slice(&chunk[..read]),
            }
        }
        let _ = socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok");
    });
    let answer = posted_patiently(&crate::loopback::Loopback::at(port), "/door", b"{}")
        .expect("answered once Fleet is back");
    assert_eq!(answer.status, 200);
    assert_eq!(answer.body, b"ok");
    fleet.join().expect("the stand-in Fleet");
}

#[test]
fn a_door_that_misses_at_first_is_retried_until_fleet_answers() {
    let mut tries = 0;
    let reached = reached_patiently(Duration::from_secs(5), Duration::from_millis(1), || {
        tries += 1;
        if tries < 3 { Err(format!("miss {tries}")) } else { Ok(tries) }
    });
    assert_eq!(reached, Ok(3));
}

#[test]
fn a_door_gives_up_after_its_patience_with_the_last_miss() {
    let mut tries = 0;
    let reached: Result<u32, String> = reached_patiently(Duration::from_millis(30), Duration::from_millis(5), || {
        tries += 1;
        Err(format!("miss {tries}"))
    });
    assert!(tries > 1, "it kept trying while it had patience");
    assert_eq!(reached, Err(format!("miss {tries}")));
}

#[test]
fn a_door_with_no_patience_tries_exactly_once() {
    let mut tries = 0;
    let reached: Result<u32, String> = reached_patiently(Duration::ZERO, Duration::from_millis(1), || {
        tries += 1;
        Err("miss".to_string())
    });
    assert_eq!((tries, reached), (1, Err("miss".to_string())));
}

const LISTING: &[u8] = br#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#;

fn listed(names: &[&str]) -> crate::loopback::Answer {
    let tools: Vec<String> = names.iter().map(|name| format!(r#"{{"name":"{name}"}}"#)).collect();
    let body = format!(r#"{{"jsonrpc":"2.0","id":1,"result":{{"tools":[{}]}}}}"#, tools.join(","));
    crate::loopback::Answer { status: 200, body: body.into_bytes() }
}

/// A Job resumed on a busy Fleet asked for its tools before Fleet placed it, came up without the
/// permission tool and exited at its first command (30 Nov 2026). Its relay asks again until it is placed.
#[test]
fn a_hosted_list_without_the_permission_tool_is_asked_again_until_fleet_places_the_job() {
    let mut asked = 0;
    let answer = listed_once_placed::<String>(LISTING, Duration::from_secs(5), Duration::from_millis(1), || {
        asked += 1;
        Ok(if asked < 3 { listed(&["who_owns"]) } else { listed(&["who_owns", "ask_the_person"]) })
    })
    .expect("a list");
    assert_eq!(asked, 3);
    assert!(ipc::door::offers_asking(&answer.body), "the list the agent reads holds the permission tool");
}

#[test]
fn a_list_still_unplaced_when_the_wait_runs_out_is_answered_as_it_is() {
    let mut asked = 0;
    let answer = listed_once_placed::<String>(LISTING, Duration::ZERO, Duration::from_millis(1), || {
        asked += 1;
        Ok(listed(&["who_owns"]))
    })
    .expect("a list");
    assert_eq!(asked, 1, "a relay that is not a hosted Job's waits for nothing");
    assert!(!ipc::door::offers_asking(&answer.body));
}

#[test]
fn only_a_tools_list_is_asked_again() {
    let mut asked = 0;
    let call = br#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"who_owns","arguments":{}}}"#;
    let _ = listed_once_placed::<String>(call, Duration::from_secs(5), Duration::from_millis(1), || {
        asked += 1;
        Ok(listed(&["who_owns"]))
    });
    assert_eq!(asked, 1, "a call may have run, so it is never sent twice");
}
