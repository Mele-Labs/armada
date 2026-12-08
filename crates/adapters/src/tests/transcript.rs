//! Reading a real Drone's output, against real Drone output.
//!
//! # The captures are the specification
//!
//! Every stream read here is a byte-for-byte capture from a spike run, checked
//! into `docs/spikes/`. A decoder tested against fixtures somebody wrote to
//! match the decoder proves the decoder agrees with itself; these were written
//! by the CLI, before this file existed, and one of them is a run that reported
//! success having done nothing.
//!
//! **They are also the drift alarm.** When the stream's shape changes, the case
//! that fails is a line the capture holds and the decoder no longer understands
//! — which surfaces as `Unreadable`, by design, rather than as an event that
//! quietly stopped arriving.
//!
//! One thing about the captures is not byte-for-byte and it is stated where it
//! matters: the operator's own inventory in the opening event is replaced by a
//! count. That is the field this file asserts on, and the count is what the
//! confinement claim rests on, so nothing here is weakened by it.

use std::path::PathBuf;

use adapter_traits::{CallDetail, DroneEvent, HarnessReading, Speaker};

use crate::transcript::read;

fn capture(name: &str) -> Vec<String> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/spikes")
        .join(name);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|why| panic!("{} is a checked-in capture: {why}", path.display()))
        .lines()
        .map(String::from)
        .collect()
}

fn all_of(name: &str) -> Vec<DroneEvent> {
    capture(name).iter().flat_map(|line| read(line)).collect()
}

#[test]
fn a_whole_real_run_reads_with_nothing_unreadable() {
    let events = all_of("003-transcript.ndjson");
    let unreadable: Vec<&DroneEvent> = events.iter().filter(|e| e.is_unreadable()).collect();
    assert!(
        unreadable.is_empty(),
        "a real run must read end to end: {unreadable:?}"
    );
    assert!(
        events.len() >= capture("003-transcript.ndjson").len(),
        "a line can be more than one event and is never fewer than one"
    );
}

#[test]
fn the_session_opening_says_how_many_servers_the_drone_actually_came_up_with() {
    // The reading that can contradict the flag Armada passed, taken from inside
    // the session rather than from the argument list Armada wrote.
    let started = all_of("003-transcript.ndjson")
        .into_iter()
        .find(|event| matches!(event, DroneEvent::Started { .. }))
        .expect("a run opens");

    let DroneEvent::Started {
        session,
        model,
        mcp_servers,
        ..
    } = started
    else {
        unreachable!()
    };
    assert!(!session.is_empty());
    assert!(!model.is_empty());
    assert_eq!(mcp_servers, 1, "the capture carries the count as one entry");
}

fn started_by(line: &str) -> HarnessReading {
    let [DroneEvent::Started { harness, .. }] = &read(line)[..] else {
        panic!("an init line is one Started event")
    };
    harness.clone()
}

#[test]
fn an_init_line_says_which_of_armadas_pieces_the_session_came_up_with() {
    let whole = started_by(
        r#"{"type":"system","subtype":"init","cwd":"/work","claude_code_version":"2.1.310","plugins":[{"name":"armada","path":"/m"}],"mcp_servers":[{"name":"armada-fleet","status":"connected"}],"tools":["Task","TaskCreate","mcp__armada-fleet__waiting_for"]}"#,
    );
    assert_eq!(
        whole,
        HarnessReading { name: "Claude Code".into(), update: "claude update".into(), version: "2.1.310".into(), mod_loaded: true, door_connected: true, task_tools: true, door: "connected".into(), tools: vec!["Task".into(), "TaskCreate".into(), "mcp__armada-fleet__waiting_for".into()], skills: Vec::new(), cwd: "/work".into() }
    );

    let bare = started_by(
        r#"{"type":"system","subtype":"init","claude_code_version":"2.0.1","plugins":[{"name":"other"}],"mcp_servers":[{"name":"armada-fleet","status":"pending"}],"tools":["TodoWrite"]}"#,
    );
    assert_eq!(
        bare,
        HarnessReading { name: "Claude Code".into(), update: "claude update".into(), version: "2.0.1".into(), mod_loaded: false, door_connected: false, task_tools: true, door: "pending".into(), tools: vec!["TodoWrite".into()], skills: Vec::new(), cwd: String::new() },
        "a door still pending is not connected, and an older CLI's TodoWrite is task tools"
    );

    let strings = started_by(r#"{"type":"system","subtype":"init","mcp_servers":["armada-fleet"],"tools":[]}"#);
    assert!(!strings.door_connected && !strings.task_tools, "a bare name says nothing of a connection");
}

/// An `init` line as CLI 2.1.310 writes the three lists: plugins as `{name, path}`, servers as
/// `{name, status}`, tools as strings.
fn init_listing(plugins: &str, servers: &str, tools: &str) -> HarnessReading {
    started_by(&format!(
        r#"{{"type":"system","subtype":"init","claude_code_version":"2.1.310","plugins":{plugins},"mcp_servers":{servers},"tools":{tools}}}"#
    ))
}

#[test]
fn the_mod_is_loaded_when_a_plugin_is_named_armada_whichever_marketplace_it_came_from() {
    let loaded = |plugin: &str| init_listing(&format!(r#"[{{"name":"{plugin}","path":"/m"}}]"#), "[]", "[]").mod_loaded;
    assert!(loaded("armada"));
    assert!(loaded("armada@armada-local"), "a plugin loaded from a folder or a marketplace carries where from");
    assert!(!loaded("armada-extras"), "another plugin whose name begins the same way");
    assert!(!loaded("other@armada"), "the marketplace is not the plugin");
    assert!(!init_listing("[]", "[]", "[]").mod_loaded, "no plugins");
}

#[test]
fn the_door_is_connected_only_when_fleets_server_says_connected() {
    let door = |servers: &str| init_listing("[]", servers, r#"["Bash","mcp__armada-fleet__waiting_for"]"#).door_connected;
    assert!(door(r#"[{"name":"armada-fleet","status":"connected"}]"#));
    assert!(door(r#"[{"name":"github","status":"failed"},{"name":"armada-fleet","status":"connected"}]"#));
    assert!(!door(r#"[{"name":"armada-fleet","status":"pending"}]"#), "still starting");
    assert!(!door(r#"[{"name":"armada-fleet","status":"failed"}]"#));
    assert!(!door(r#"[{"name":"armada-fleet"}]"#), "no status says nothing of a connection");
    assert!(!door(r#"[{"name":"github","status":"connected"}]"#), "another server's connection is not the door's");
    assert!(!door("[]"));
}

#[test]
fn a_door_that_connected_with_no_tools_is_not_connected() {
    let connected = r#"[{"name":"armada-fleet","status":"connected"}]"#;
    let door = |tools: &str| init_listing("[]", connected, tools).door_connected;
    assert!(!door(r#"["Bash","TaskCreate"]"#), "no tool of the door's");
    assert!(!door(r#"["mcp__github__search","mcp__armada-fleet-other__call"]"#), "another server's tools");
    assert!(door(r#"["Bash","mcp__armada-fleet__waiting_for"]"#));
}

#[test]
fn a_session_can_keep_a_task_list_with_the_task_tools_or_the_older_todo_write() {
    let tasks = |tools: &str| init_listing("[]", "[]", tools).task_tools;
    assert!(tasks(r#"["Read","TaskCreate","TaskUpdate"]"#));
    assert!(tasks(r#"["Read","TodoWrite"]"#));
    assert!(!tasks(r#"["Read","Task","TaskGet"]"#), "the subagent tool and a reader do not keep a list");
    assert!(!tasks("[]"));
}

#[test]
fn an_init_line_without_the_lists_reads_as_nothing_there() {
    let bare = started_by(r#"{"type":"system","subtype":"init","session_id":"s","model":"m"}"#);
    assert_eq!(bare, HarnessReading { name: "Claude Code".into(), update: "claude update".into(), door: "absent".into(), ..HarnessReading::default() });
}

#[test]
fn an_init_line_keeps_the_harnesss_and_the_mods_names_and_drops_every_other_servers_and_plugins() {
    let line = r#"{"type":"system","subtype":"init","plugins":[{"name":"armada"},{"name":"acme"}],"mcp_servers":[{"name":"armada-fleet","status":"connected"},{"name":"acme-crm","status":"connected"}],"tools":["Bash","Read","mcp__armada-fleet__waiting_for","mcp__acme-crm__lookup_customer","mcp__armada-fleetish__x","mcp__armada-fleet"],"skills":["armada:reading-a-brief","acme:quarterly-numbers","humanizer","armada-extras:x"]}"#;
    let kept = started_by(line);
    assert_eq!(kept.tools, vec!["Bash", "Read", "mcp__armada-fleet__waiting_for"], "{:?}", kept.tools);
    assert_eq!(kept.skills, vec!["armada:reading-a-brief"], "{:?}", kept.skills);
}

/// The captures the testkit keeps replace each operator's inventory with a count, as a string in the
/// list. Those lines still read, and say nothing is there to show a piece is.
#[test]
fn a_redacted_init_line_still_parses_and_shows_no_piece_as_there() {
    let fixture = include_str!("../../../testkit/fixtures/ndjson/silence.ndjson");
    let line = fixture.lines().find(|line| line.contains(r#""subtype": "init""#)).expect("an init line");
    assert!(line.contains("<redacted: "), "the fixture is redacted: {line}");

    let events = read(line);
    let [DroneEvent::Started { model, mcp_servers, harness, .. }] = &events[..] else {
        panic!("a redacted init is still one Started event: {events:?}")
    };
    assert_eq!(model, "claude-sonnet-5");
    assert_eq!(*mcp_servers, 1, "the redacted list is the one entry that stands for the rest");
    assert_eq!(harness.version, "2.1.241");
    assert!(!harness.mod_loaded && !harness.door_connected && !harness.task_tools, "{harness:?}");
}

#[test]
fn a_denied_call_is_an_event_and_not_an_absence() {
    // Three independent places carry a denial, so nothing here has to infer one
    // from a tool call with no result.
    let events = all_of("003-transcript-denial.ndjson");
    let refusals: Vec<&DroneEvent> = events.iter().filter(|e| e.is_a_refusal()).collect();
    assert!(!refusals.is_empty(), "a denial is never silent here");

    let DroneEvent::Refused { tool, because, .. } = refusals[0] else {
        unreachable!()
    };
    assert_eq!(tool, "Bash");
    assert!(!because.is_empty(), "the harness's own wording is carried");
}

#[test]
fn the_run_that_reported_success_having_done_nothing_carries_its_refusals() {
    // The finding that decides what a gate may read. Exit 0, `is_error` false,
    // a success subtype and a polite final message — and `permission_denials`
    // is the cheap contradiction. There is no field on `Ended` for the other
    // four, so no gate can read one.
    let ended = all_of("003-transcript-denial.ndjson")
        .into_iter()
        .find(|event| matches!(event, DroneEvent::Ended { .. }))
        .expect("a run ends");

    let DroneEvent::Ended { refusals, .. } = ended else {
        unreachable!()
    };
    assert!(
        refusals > 0,
        "the run that did nothing must be distinguishable from the one that did"
    );
}

#[test]
fn the_terminating_event_carries_the_cost_as_an_integer() {
    let ended = all_of("003-transcript.ndjson")
        .into_iter()
        .find(|event| matches!(event, DroneEvent::Ended { .. }))
        .expect("a run ends");

    assert_eq!(
        ended,
        DroneEvent::Ended {
            turns: 5,
            cost_micros: 117_761,
            refusals: 0,
        }
    );
}

#[test]
fn a_run_with_an_injected_turn_reads_end_to_end_too() {
    // The stream from the injection spike: it carries a replayed user message,
    // whose content is a plain string rather than a block list, and it emits
    // two terminating events in one process.
    let events = all_of("004-transcript-idle-session.ndjson");
    assert!(
        !events.iter().any(|e| e.is_unreadable()),
        "a replayed turn must not read as unreadable"
    );
    let endings = events
        .iter()
        .filter(|e| matches!(e, DroneEvent::Ended { .. }))
        .count();
    assert!(
        endings > 1,
        "one process emitted more than one terminating event, which is why an \
         ending is a turn boundary and not a lifetime"
    );
}

/// **The defect #110 names, on the capture that carries it.** The injected
/// turn and the Drone's own prose are the same variant, so a pane drawing both
/// as the Drone put a job brief at the top of the transcript under the Drone's
/// name. The speaker is on the line that carried it and nothing infers it from
/// the words.
#[test]
fn an_injected_turn_is_armadas_and_the_drones_prose_is_the_drones() {
    let events = all_of("004-transcript-idle-session.ndjson");
    let said: Vec<(&str, Speaker)> = events
        .iter()
        .filter_map(|event| match event {
            DroneEvent::Said { text, by } => Some((text.as_str(), *by)),
            _ => None,
        })
        .collect();

    let injected: Vec<&(&str, Speaker)> = said
        .iter()
        .filter(|(_, by)| *by == Speaker::Armada)
        .collect();
    assert_eq!(
        injected.len(),
        2,
        "the capture carries the opening turn and the one injected mid-run: {said:?}"
    );
    assert!(
        injected[0].0.starts_with("Run the command"),
        "the opening turn is what a person typed at the session: {injected:?}"
    );
    assert!(
        said.iter().any(|(_, by)| *by == Speaker::Drone),
        "and the Drone's own answers are still the Drone's: {said:?}"
    );
}

/// **A block list is not a Drone's by construction**, which is the reading a
/// decoder that looked at the content's shape would get wrong. This capture
/// carries an injected turn written as one `text` block and the Drone's own
/// answer written the same way, and only the line's own tag tells them apart.
#[test]
fn a_turn_injected_as_a_text_block_is_armadas_too() {
    let said: Vec<(String, Speaker)> = all_of("012-transcript-five-drones-one.ndjson")
        .into_iter()
        .filter_map(|event| match event {
            DroneEvent::Said { text, by } => Some((text, by)),
            _ => None,
        })
        .collect();

    assert!(
        said.iter()
            .any(|(text, by)| *by == Speaker::Armada && text.starts_with("Call the whoami tool")),
        "the instruction arrived as a block and is still not the Drone's: {said:?}"
    );
    assert!(
        said.iter()
            .any(|(text, by)| *by == Speaker::Drone && text.starts_with("Done.")),
        "the Drone's own answer arrived as a block as well: {said:?}"
    );
}

/// What `/mcp` printed in a hosted session, captured from Claude Code 2.1.301 with one server
/// configured. It arrives as an assistant line, so only its model says nobody wrote it.
const HARNESS_LINE: &str = r#"{"type":"assistant","message":{"diagnostics":null,"id":"90b486aa-3e43-4187-ada4-6ce09688a506","container":null,"model":"<synthetic>","role":"assistant","stop_details":null,"stop_reason":"end_turn","stop_sequence":null,"type":"message","usage":{"output_tokens_details":null,"input_tokens":0,"output_tokens":0,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"server_tool_use":{"web_search_requests":0,"web_fetch_requests":0},"service_tier":null,"cache_creation":{"ephemeral_1h_input_tokens":0,"ephemeral_5m_input_tokens":0},"inference_geo":null,"iterations":null,"speed":null,"fallback_credit":null},"content":[{"type":"text","text":"1 MCP server(s): 1 connected, 0 not connected, 0 disabled. Use `/mcp` in the terminal for details."}],"context_management":null},"parent_tool_use_id":null,"local_command_source":"<local-command-stdout>1 MCP server(s): 1 connected, 0 not connected, 0 disabled. Use `/mcp` in the terminal for details.</local-command-stdout>","session_id":"1604cdbb-a53c-4701-9bb4-3378f827a6df","uuid":"40f289fc-c8bf-45cc-ad98-41634c7eff45","timestamp":"2026-10-21T19:22:59.542Z","local_command_run":{"command":"mcp","args":""}}"#;

/// **The harness answering a command is not the Drone turning**, though it arrives on the
/// Drone's channel. Read as the Drone's, `/mcp`'s pointer to the terminal was taken for a
/// question the agent asked the person.
#[test]
fn a_line_the_harness_wrote_itself_is_the_harnesss_and_not_the_drones() {
    assert_eq!(
        read(HARNESS_LINE),
        vec![DroneEvent::Said {
            text: String::from(
                "1 MCP server(s): 1 connected, 0 not connected, 0 disabled. Use `/mcp` in the terminal for details."
            ),
            by: Speaker::Harness,
        }]
    );
}

/// What Claude Code 2.1.300 wrote when its OAuth sign-in ran out mid-Job, from a reported Job's
/// transcript with its working directory and branch left out. Only the top-level `error` says
/// it is a sign-in failure and not something the harness printed.
const SIGNED_OUT_LINE: &str = r#"{"parentUuid":"9df2fe1a-e465-4a5d-95e4-c34d5c4113b4","isSidechain":false,"type":"assistant","uuid":"d2289157-d513-41d9-9aae-8c07b2168ac3","timestamp":"2026-10-24T23:58:45.398Z","message":{"diagnostics":null,"id":"753f4ab6-1452-4279-84c9-e90f94b9d34a","container":null,"model":"<synthetic>","role":"assistant","stop_details":null,"stop_reason":"stop_sequence","stop_sequence":"","type":"message","usage":{"output_tokens_details":null,"input_tokens":0,"output_tokens":0,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"server_tool_use":{"web_search_requests":0,"web_fetch_requests":0},"service_tier":null,"cache_creation":{"ephemeral_1h_input_tokens":0,"ephemeral_5m_input_tokens":0},"inference_geo":null,"iterations":null,"speed":null,"fallback_credit":null},"content":[{"type":"text","text":"Failed to authenticate: OAuth session expired and could not be refreshed"}],"context_management":null},"error":"authentication_failed","isApiErrorMessage":true,"perTurnEffort":"high","userType":"external","entrypoint":"sdk-cli","sessionId":"a8f2c9a5-4bb8-44b7-af72-27f6987c126f","version":"2.1.300"}"#;

/// **A sign-in that ran out fails every turn in under a second**, and read as the harness's
/// prose alone it asked the person for nothing. Its own sentence still arrives, then the state.
#[test]
fn an_expired_sign_in_reads_as_signed_out() {
    assert_eq!(
        read(SIGNED_OUT_LINE),
        vec![
            DroneEvent::Said {
                text: String::from(
                    "Failed to authenticate: OAuth session expired and could not be refreshed"
                ),
                by: Speaker::Harness,
            },
            DroneEvent::SignedOut,
        ]
    );
}

/// The live stream spells the same line its own way, and is the one Fleet reads. Taken from a run
/// with a token the API refused.
#[test]
fn an_expired_sign_in_on_the_stream_reads_as_signed_out() {
    let line = r#"{"type":"assistant","message":{"id":"49fe","model":"<synthetic>","role":"assistant","stop_reason":"stop_sequence","type":"message","content":[{"type":"text","text":"Failed to authenticate. API Error: 401 Invalid bearer token"}]},"parent_tool_use_id":null,"session_id":"70be","uuid":"efae","error":"authentication_failed","is_api_error_message":true,"api_error_status":401}"#;
    assert_eq!(read(line).last(), Some(&DroneEvent::SignedOut));
}

/// **A 403 is no lost login**: Cloudflare's challenge page and a model the account may not use both
/// come as `authentication_failed`, and read as a sign-out they signed the whole Fleet out for a
/// sign-in that changed nothing. Only a 401, or a line with no status, is one.
#[test]
fn an_authentication_failed_403_is_not_a_sign_out() {
    let stream = r#"{"type":"assistant","message":{"id":"49fe","model":"<synthetic>","role":"assistant","stop_reason":"stop_sequence","type":"message","content":[{"type":"text","text":"Failed to authenticate. API Error: 403 Attention Required! | Cloudflare"}]},"parent_tool_use_id":null,"session_id":"70be","uuid":"efae","error":"authentication_failed","is_api_error_message":true,"api_error_status":403}"#;
    assert!(!read(stream).contains(&DroneEvent::SignedOut));
    let kept = SIGNED_OUT_LINE
        .replace(
            "Failed to authenticate: OAuth session expired and could not be refreshed",
            "Failed to authenticate. API Error: 403 Access to this model requires a different plan",
        )
        .replace(r#""isApiErrorMessage":true"#, r#""apiErrorStatus":403,"isApiErrorMessage":true"#);
    assert!(!read(&kept).contains(&DroneEvent::SignedOut));
    let revoked = SIGNED_OUT_LINE.replace(r#""isApiErrorMessage":true"#, r#""apiErrorStatus":401,"isApiErrorMessage":true"#);
    assert_eq!(read(&revoked).last(), Some(&DroneEvent::SignedOut));
}

/// What Claude Code 2.1.325 wrote in place of every turn of a Job whose sign-in ran out, from a
/// reported Job's transcript with its working directory and branch left out. **Its `error` no longer
/// says so**: only the harness's own sentence does.
const LOGIN_EXPIRED_LINE: &str = r#"{"parentUuid":"52fe62d5-08b8-42f8-b7f8-7c69504d59df","isSidechain":false,"type":"assistant","uuid":"a60c8917-8d9b-405e-a8b7-36f4cb174969","timestamp":"2026-11-27T18:55:13.922Z","message":{"diagnostics":null,"id":"424ecd07-0afb-4ffd-bd5b-62b8cd3e3b53","container":null,"model":"<synthetic>","role":"assistant","stop_details":null,"stop_reason":"stop_sequence","stop_sequence":"","type":"message","usage":{"output_tokens_details":null,"input_tokens":0,"output_tokens":0,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"server_tool_use":{"web_search_requests":0,"web_fetch_requests":0},"service_tier":null,"cache_creation":{"ephemeral_1h_input_tokens":0,"ephemeral_5m_input_tokens":0},"inference_geo":null,"iterations":null,"speed":null,"fallback_credit":null},"content":[{"type":"text","text":"Login expired · Run /login to sign in again, or re-authenticate your Anthropic profile"}],"context_management":null},"error":"invalid_request","isApiErrorMessage":true,"perTurnEffort":"high","failedResponseHadNoToolCall":true,"madeBy":"model","userType":"external","entrypoint":"sdk-cli","sessionId":"29331aaf-0ffe-444a-b730-48732fcb2ba6","version":"2.1.325"}"#;

/// Read as a quiet turn, it had the Job told to carry on, and every turn after failed the same way.
#[test]
fn an_expired_login_the_harness_calls_an_invalid_request_reads_as_signed_out() {
    assert_eq!(read(LOGIN_EXPIRED_LINE).last(), Some(&DroneEvent::SignedOut));
}

/// `invalid_request` names many refusals; only the harness's expired login among them is a sign-out.
#[test]
fn another_invalid_request_is_not_a_sign_out() {
    let line = LOGIN_EXPIRED_LINE.replace(
        "Login expired · Run /login to sign in again, or re-authenticate your Anthropic profile",
        "API Error: 400 prompt is too long",
    );
    assert!(!read(&line).contains(&DroneEvent::SignedOut));
}

#[test]
fn a_line_that_is_not_json_is_an_event_rather_than_a_dropped_line() {
    let read = read("this is not a transcript at all");
    assert_eq!(read.len(), 1);
    let DroneEvent::Unreadable { line, why } = &read[0] else {
        panic!("{read:?}")
    };
    assert_eq!(line, "this is not a transcript at all");
    assert!(!why.is_empty(), "the reason is carried, not invented later");
}

#[test]
fn a_truncated_line_is_unreadable_and_says_so() {
    // What a Drone killed mid-write leaves behind. Reading it as "nothing
    // happened" is the failure this variant exists to prevent.
    let read = read(r#"{"type":"assistant","message":{"content":[{"type":"tool"#);
    assert!(read[0].is_unreadable(), "{read:?}");
}

#[test]
fn a_blank_line_is_unreadable_rather_than_skipped() {
    assert!(read("   ")[0].is_unreadable());
}

#[test]
fn an_unreadable_line_is_kept_short() {
    let long = format!("{{not json{}", "x".repeat(4_000));
    let DroneEvent::Unreadable { line, .. } = &read(&long)[0] else {
        panic!("expected an unreadable line")
    };
    assert!(line.len() < 400, "a runaway line is not copied whole");
}

#[test]
fn a_kind_this_vocabulary_has_no_name_for_is_reported_by_kind() {
    let read = read(r#"{"type":"something_new","payload":1}"#);
    assert_eq!(
        read,
        vec![DroneEvent::Unrecognised {
            kind: String::from("something_new")
        }]
    );
}

/// **The set, by id — and the line is the harness's own.** Both bodies here
/// are copied from `docs/spikes/004-*.ndjson`, which is where this subtype was
/// first seen: one task outstanding, then the same key carrying an empty list
/// once it finished. A decoder that read the non-empty one and ignored the
/// empty one would leave every row it once named standing.
#[test]
fn the_outstanding_background_set_is_read_by_id_in_both_directions() {
    let started = read(
        r#"{"type":"system","subtype":"background_tasks_changed","tasks":[
             {"task_id":"b2qi6vicy","task_type":"local_bash","description":"Sleep for 40 seconds"}
           ],"session_id":"a"}"#,
    );
    assert_eq!(started, vec![DroneEvent::BackgroundWork { outstanding: vec!["b2qi6vicy".into()] }]);

    let emptied = read(
        r#"{"type":"system","subtype":"background_tasks_changed","tasks":[],"session_id":"a"}"#,
    );
    assert_eq!(emptied, vec![DroneEvent::BackgroundWork { outstanding: Vec::new() }]);
}

/// A subagent and the command it backgrounded are both in the set, recorded on claude 2.1.322 on
/// 14 Nov 2026: the subagent's own command is named beside it, so its row is held by it too.
#[test]
fn a_subagents_backgrounded_command_is_named_in_the_set_beside_it() {
    let line = r#"{"type":"system","subtype":"background_tasks_changed","tasks":[{"task_id":"a46c82f5dbac70cf0","run_id":"0mwfra9os-0c2354ee","task_type":"local_agent","subagent_type":"general-purpose","description":"Background and foreground sleep test"},{"task_id":"br3853n1v","run_id":"0mwfrai8b-ec7a7d49","task_type":"local_bash","description":"Sleep 4 seconds then echo bg, in background","parent_task_id":"a46c82f5dbac70cf0"}],"uuid":"a131b194-804b-494f-9bfd-75e3b9f84a12","session_id":"c1f588e3-9155-48ba-a76e-93f3dd4fdcb0"}"#;
    assert_eq!(read(line), vec![DroneEvent::BackgroundWork { outstanding: vec!["a46c82f5dbac70cf0".into(), "br3853n1v".into()] }]);
}

/// **The other three spellings are not the count.** They are read for the task they name
/// (`tests/background_task.rs`), and a line without that task is still a row of its own kind
/// rather than a count of nothing.
#[test]
fn a_bare_task_line_is_not_read_as_the_count() {
    for subtype in ["task_started", "task_updated", "task_notification"] {
        let read = read(&format!(
            r#"{{"type":"system","subtype":"{subtype}","task_id":"b2qi6vicy","session_id":"a"}}"#
        ));
        assert_eq!(
            read,
            vec![DroneEvent::Unrecognised {
                kind: format!("system/{subtype}")
            }]
        );
    }
}

/// **How much a Drone thought, named rather than dropped as unrecognised.** The
/// two lines are the harness's own, copied from
/// `docs/spikes/015-http-allow-60s.jsonl`: a cumulative estimate within one
/// call, so the second carries the first's 50 inside its 125. #1664.
#[test]
fn a_thinking_tokens_line_is_read_as_the_estimate_it_carries() {
    let first = read(
        r#"{"type":"system","subtype":"thinking_tokens","estimated_tokens":50,"estimated_tokens_delta":50,"session_id":"8608771b-801b-4b28-b62b-b87812ea213c","uuid":"fddbb878-8937-4221-be60-d0794979de46"}"#,
    );
    assert_eq!(
        first,
        vec![DroneEvent::Thinking {
            estimated_tokens: 50
        }]
    );

    let second = read(
        r#"{"type":"system","subtype":"thinking_tokens","estimated_tokens":125,"estimated_tokens_delta":75,"session_id":"8608771b-801b-4b28-b62b-b87812ea213c","uuid":"c94339fa-6d9e-4a04-8460-6b4371ae73db"}"#,
    );
    assert_eq!(
        second,
        vec![DroneEvent::Thinking {
            estimated_tokens: 125
        }]
    );

    // Without its figure the line is still a row, and still the kind it was.
    let bare = read(r#"{"type":"system","subtype":"thinking_tokens","session_id":"a"}"#);
    assert_eq!(
        bare,
        vec![DroneEvent::Unrecognised {
            kind: String::from("system/thinking_tokens")
        }]
    );
}

#[test]
fn a_turn_carrying_two_tool_calls_is_two_events() {
    let read = read(
        r#"{"type":"assistant","message":{"content":[
             {"type":"tool_use","id":"a","name":"Read"},
             {"type":"tool_use","id":"b","name":"Edit"}]}}"#,
    );
    assert_eq!(
        read,
        vec![
            DroneEvent::Called {
                tool: String::from("Read"),
                call: String::from("a"),
                detail: CallDetail::none(),
            },
            DroneEvent::Called {
                tool: String::from("Edit"),
                call: String::from("b"),
                detail: CallDetail::none(),
            },
        ],
        "answering with only the first would drop work the Drone did"
    );
}

/// `Bash · toolu_01Haa…` twenty-two times reads the same whether the Drone ran
/// `ls` or `rm -rf`. These are the three shapes the approved transcript design
/// shows, read out of the real stream's own keys.
#[test]
fn a_call_carries_what_it_did() {
    let read = read(
        r#"{"type":"assistant","message":{"content":[
             {"type":"tool_use","id":"a","name":"Bash",
              "input":{"command":"cargo build --workspace","timeout":60000}},
             {"type":"tool_use","id":"b","name":"Read",
              "input":{"file_path":"/tmp/repo/src/settings.rs"}},
             {"type":"tool_use","id":"c","name":"Edit",
              "input":{"file_path":"/tmp/repo/reducer.rs",
                       "old_string":"one\ntwo","new_string":"a\nb\nc"}}]}}"#,
    );
    let shown: Vec<&str> = read
        .iter()
        .map(|event| match event {
            DroneEvent::Called { detail, .. } => detail.shown(),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(
        shown,
        vec![
            "cargo build --workspace",
            "/tmp/repo/src/settings.rs",
            "/tmp/repo/reducer.rs +3 -2",
        ]
    );
}

/// **A Write says how many lines it wrote, and carries none of them.** It is
/// the size of the call, like an Edit's, and has no `-` because what the file
/// held before is not in the call. #1187.
#[test]
fn a_write_carries_the_lines_it_wrote_and_not_the_file() {
    let read = read(
        r#"{"type":"assistant","message":{"content":[
             {"type":"tool_use","id":"a","name":"Write",
              "input":{"file_path":"/tmp/repo/src/pending.rs",
                       "content":"pub struct Pending;\n\nimpl Pending {}\n"}}]}}"#,
    );
    let DroneEvent::Called { detail, .. } = &read[0] else {
        panic!("{read:?}")
    };
    assert_eq!(detail.shown(), "/tmp/repo/src/pending.rs +3");
    assert!(
        !detail.shown().contains("Pending"),
        "the content is not carried"
    );
}

/// A `Write` argument is a whole file. The bound is the type's and not this
/// decoder's, so what is asserted here is that a row says it was cut rather
/// than leaving a reader to guess from a trailing character.
#[test]
fn a_runaway_argument_is_cut_and_the_row_says_so() {
    let long = "x".repeat(4_000);
    let read = read(&format!(
        r#"{{"type":"assistant","message":{{"content":[
             {{"type":"tool_use","id":"a","name":"Bash","input":{{"command":"{long}"}}}}]}}}}"#
    ));
    let DroneEvent::Called { detail, .. } = &read[0] else {
        panic!("{read:?}")
    };
    assert!(detail.truncated(), "a cut row says it was cut");
    assert!(detail.shown().len() < 400, "{}", detail.shown().len());
}

/// A heredoc is many lines and a row is one. Collapsing is what keeps a
/// transcript readable at Drone speed.
#[test]
fn a_multi_line_command_collapses_to_one_line() {
    let read = read(
        r#"{"type":"assistant","message":{"content":[
             {"type":"tool_use","id":"a","name":"Bash",
              "input":{"command":"cat <<EOF\n  one\n  two\nEOF"}}]}}"#,
    );
    let DroneEvent::Called { detail, .. } = &read[0] else {
        panic!("{read:?}")
    };
    assert_eq!(detail.shown(), "cat <<EOF one two EOF");
    assert!(!detail.truncated());
}

/// Spike 3's capture had to be scrubbed by hand before this repository could
/// hold it, and what needed removing was the operator's home path. A row naming
/// a file the Drone read would carry it again on every call.
#[test]
fn a_path_under_a_home_directory_does_not_carry_the_operator_s_name() {
    for path in [
        "/Users/user/Development/armada/src/lib.rs",
        "/home/user/Development/armada/src/lib.rs",
    ] {
        let read = read(&format!(
            r#"{{"type":"assistant","message":{{"content":[
                 {{"type":"tool_use","id":"a","name":"Read","input":{{"file_path":"{path}"}}}}]}}}}"#
        ));
        let DroneEvent::Called { detail, .. } = &read[0] else {
            panic!("{read:?}")
        };
        assert_eq!(detail.shown(), "~/Development/armada/src/lib.rs");
    }
}

/// A tool whose arguments this vocabulary has no name for is still a call. An
/// empty detail says "nothing to show" without the decoder guessing at a shape.
#[test]
fn a_call_whose_arguments_have_no_name_here_is_still_a_call() {
    let read = read(
        r#"{"type":"assistant","message":{"content":[
             {"type":"tool_use","id":"a","name":"TodoWrite","input":{"todos":[]}}]}}"#,
    );
    let DroneEvent::Called { detail, tool, .. } = &read[0] else {
        panic!("{read:?}")
    };
    assert_eq!(tool, "TodoWrite");
    assert_eq!(detail, &CallDetail::none());
}

/// The captures are the specification, and the largest argument in the stream
/// is a `Write`'s file body. It is counted as it is decoded, so a row carries
/// its line count and never the body — asserted against the real capture rather
/// than a written fixture.
#[test]
fn a_real_write_call_carries_its_path_and_not_its_content() {
    let written = all_of("004-transcript-during-tool-call.ndjson")
        .into_iter()
        .filter_map(|event| match event {
            DroneEvent::Called { tool, detail, .. } if tool == "Write" => Some(detail),
            _ => None,
        })
        .next()
        .expect("the capture writes a file");
    assert!(written.shown().contains("POKED2.txt +"), "{written:?}");
    assert!(!written.shown().contains("POKED\""), "{written:?}");
}

#[test]
fn a_turn_with_nothing_armada_names_in_it_is_still_an_event() {
    let read = read(r#"{"type":"assistant","message":{"content":[{"type":"a_new_block"}]}}"#);
    assert_eq!(read.len(), 1);
    assert!(
        matches!(read[0], DroneEvent::Unrecognised { .. }),
        "{read:?}"
    );
}

/// The turn that made the removal invisible: the Drone thought, then reached
/// for a tool, and what shipped answered with the call alone. The summary the
/// harness wrote comes before the call, and the signature, which is the working
/// itself, never does (the owner, 10 Nov 2026).
#[test]
fn a_turn_that_reasoned_and_then_called_a_tool_carries_its_summary_first() {
    let read = read(
        r#"{"type":"assistant","message":{"content":[
             {"type":"thinking","thinking":"a long look at the problem","signature":"abc"},
             {"type":"tool_use","id":"a","name":"Read",
              "input":{"file_path":"/tmp/repo/src/lib.rs"}}]}}"#,
    );
    assert_eq!(
        read[0],
        DroneEvent::Reasoned {
            text: String::from("a long look at the problem")
        },
        "{read:?}"
    );
    assert!(
        matches!(read[1], DroneEvent::Called { .. }),
        "the call keeps its own row and its order: {read:?}"
    );
    assert!(!format!("{read:?}").contains("abc"), "the signature is not carried: {read:?}");
}

/// Each summary is carried where it came. A withheld block says only that the
/// turn reasoned, and says nothing where a summary already did.
#[test]
fn each_summary_is_carried_and_a_withheld_one_adds_nothing_after_it() {
    let read = read(
        r#"{"type":"assistant","message":{"content":[
             {"type":"thinking","thinking":"one"},
             {"type":"redacted_thinking","data":"opaque"},
             {"type":"text","text":"done"},
             {"type":"thinking","thinking":"two"}]}}"#,
    );
    assert_eq!(
        read,
        vec![
            DroneEvent::Reasoned { text: String::from("one") },
            DroneEvent::Said { text: String::from("done"), by: Speaker::Drone },
            DroneEvent::Reasoned { text: String::from("two") },
        ]
    );

    let withheld = read_kind(r#"{"type":"assistant","message":{"content":[{"type":"redacted_thinking","data":"opaque"}]}}"#);
    let empty = read_kind(r#"{"type":"assistant","message":{"content":[]}}"#);
    assert_ne!(withheld, empty, "a turn that reasoned is not a turn that held nothing");
}

/// The captures are the specification, and spike 4's is a real run whose turns
/// carry reasoning beside their calls. Asserted against the stream rather than
/// against a fixture written to match this decoder.
#[test]
fn a_real_run_that_reasoned_leaves_a_row_saying_so() {
    let kinds: Vec<String> = all_of("004-transcript-during-tool-call.ndjson")
        .into_iter()
        .filter_map(|event| match event {
            DroneEvent::Unrecognised { kind } => Some(kind),
            _ => None,
        })
        .collect();
    assert!(
        kinds.iter().any(|kind| kind.contains("reasoning")),
        "the capture holds thinking blocks: {kinds:?}"
    );
}

fn read_kind(line: &str) -> String {
    let read = read(line);
    let DroneEvent::Unrecognised { kind } = &read[0] else {
        panic!("{read:?}")
    };
    kind.clone()
}

#[test]
fn a_quota_window_moving_is_read_and_is_not_about_this_job() {
    let read = read(
        r#"{"type":"rate_limit_event","rate_limit_info":
             {"status":"allowed","rateLimitType":"five_hour"}}"#,
    );
    assert_eq!(
        read,
        vec![DroneEvent::QuotaMoved {
            window: String::from("five_hour"),
            status: String::from("allowed"),
            resets_at: None,
        }]
    );
}

#[test]
fn the_plan_limit_fixture_ends_on_a_rejected_window_and_a_reported_end() {
    let fixture = include_str!("../../../testkit/fixtures/ndjson/plan-limit.ndjson");
    let events: Vec<DroneEvent> = fixture.lines().flat_map(read).collect();
    let rejected = DroneEvent::QuotaMoved {
        window: String::from("five_hour"),
        status: String::from("rejected"),
        resets_at: Some(1787506200),
    };
    assert!(events.contains(&rejected));
    assert!(matches!(events.last(), Some(DroneEvent::Ended { .. })));
    assert!(
        !events.iter().any(|event| matches!(event, DroneEvent::Unreadable { .. })),
        "{events:?}"
    );
}

#[test]
fn a_quota_window_keeps_the_instant_it_resets() {
    let read = read(
        r#"{"type":"rate_limit_event","rate_limit_info":
             {"status":"rejected","resetsAt":1787506200,"rateLimitType":"five_hour"}}"#,
    );
    assert_eq!(
        read,
        vec![DroneEvent::QuotaMoved {
            window: String::from("five_hour"),
            status: String::from("rejected"),
            resets_at: Some(1787506200),
        }]
    );
}

/// Issue #225: every `mcp__armada__*` call recorded `"detail": ""`, and the
/// blind spot was exactly on Armada's own surface. The cause was here — the
/// argument keys of Armada's own tools were not fields on `ToolInput`, so serde
/// dropped them and every branch of `detail` fell through to nothing.
#[test]
fn a_call_of_armada_s_own_tools_carries_its_argument() {
    let read = read(
        r#"{"type":"assistant","message":{"content":[
             {"type":"tool_use","id":"a","name":"mcp__armada__declare_scope",
              "input":{"context_paths":["crates/fleet/src/transcript","docs/concepts/observe.md"]}},
             {"type":"tool_use","id":"b","name":"mcp__armada__submit_evidence",
              "input":{"claimed":"the transcript names what was declared",
                       "shown_by":"cargo nextest run -p adapters, 41 pass",
                       "not_claimed":"the response body is still not carried"}},
             {"type":"tool_use","id":"c","name":"mcp__armada__run_checks",
              "input":{"only_what_changed":true}}]}}"#,
    );
    let shown: Vec<&str> = read
        .iter()
        .map(|event| match event {
            DroneEvent::Called { detail, .. } => detail.shown(),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(
        shown,
        vec![
            "crates/fleet/src/transcript, docs/concepts/observe.md",
            "the transcript names what was declared",
            "only what changed",
        ],
        "run_checks's one argument is the whole of what its row can say"
    );
}

/// **The two runs cost very different amounts of a machine, so a row that named
/// neither could not tell them apart.** This read as an empty detail until #504,
/// under a comment saying an empty detail was the truth because the tool took no
/// arguments — which it did, until it did not. `only_what_changed` is a boolean
/// and every other key here is text, so it is the one argument that reaches a row
/// only by being spelled out; a fall-through would drop it in silence, which is
/// exactly the shape of #225.
#[test]
fn a_whole_run_and_a_narrowed_one_are_not_the_same_row() {
    let whole = read(
        r#"{"type":"assistant","message":{"content":[
             {"type":"tool_use","id":"a","name":"mcp__armada__run_checks",
              "input":{"only_what_changed":false}}]}}"#,
    );
    let [DroneEvent::Called { detail, .. }] = &whole[..] else {
        panic!("{whole:?}");
    };
    assert_eq!(detail.shown(), "the whole repository");
}

/// **The sender's only record of a note** is this row: nothing keeps the words
/// once they are delivered, so the row names who it was for and what it said.
#[test]
fn a_note_row_says_who_it_was_for_and_what_it_said() {
    let read = read(
        r#"{"type":"assistant","message":{"content":[
             {"type":"tool_use","id":"a","name":"mcp__armada__leave_note",
              "input":{"to":"12-fix-the-writer","note":"take V64 after me"}}]}}"#,
    );
    let [DroneEvent::Called { detail, .. }] = &read[..] else {
        panic!("{read:?}");
    };
    assert_eq!(detail.shown(), "to 12-fix-the-writer: take V64 after me");
}

/// **The Drone's own record of what it said was broken on main.** Fleet keeps
/// the claim, but only this row says which Drone said it and when. #999.
#[test]
fn a_fix_row_names_the_test_said_to_be_broken_on_main() {
    let read = read(
        r#"{"type":"assistant","message":{"content":[
             {"type":"tool_use","id":"a","name":"mcp__armada__draft_fix",
              "input":{"check":"test","test":"store::reads_the_last_row",
                       "failure":"exited 101","title":"Fix the last-row read",
                       "workflow":"bug","brief":"It fails on main.",
                       "acceptance_criteria":[]}}]}}"#,
    );
    let [DroneEvent::Called { detail, .. }] = &read[..] else {
        panic!("{read:?}");
    };
    assert_eq!(
        detail.shown(),
        "store::reads_the_last_row under test, broken on main"
    );
}

/// A step that will change nothing has declared that. A blank detail is what a
/// tool nobody called looks like, so the two must not read the same.
#[test]
fn declaring_nothing_is_not_the_same_row_as_never_declaring() {
    let read = read(
        r#"{"type":"assistant","message":{"content":[
             {"type":"tool_use","id":"a","name":"mcp__armada__declare_scope",
              "input":{"context_paths":[]}}]}}"#,
    );
    let DroneEvent::Called { detail, .. } = &read[0] else {
        panic!("{read:?}")
    };
    assert_eq!(detail.shown(), "[]");
    assert_ne!(detail, &CallDetail::none());
}

/// `#1041`. The thread folds this call's row into a card by the Job it
/// names, and the id is the whole of what the row has to say.
#[test]
fn an_approval_ask_names_the_job_it_is_for() {
    let read = read(
        r#"{"type":"assistant","message":{"content":[
             {"type":"tool_use","id":"a","name":"ask_person_to_approve",
              "input":{"job_id":"01JOB9"}}]}}"#,
    );
    let [DroneEvent::Called { tool, detail, .. }] = &read[..] else {
        panic!("{read:?}");
    };
    assert_eq!(tool, "ask_person_to_approve");
    assert_eq!(detail.shown(), "01JOB9");
}

/// **A Job on your words has its own tools arrive prefixed by the MCP server**, never
/// bare — `mcp__armada-fleet__ask_person_to_approve`, `ipc::door::SERVER`
/// named. `detail` reads `input` alone, so the prefix on `name` changes
/// nothing about what this decodes; the thread is where the prefix has to be read, and this is the
/// row it reads.
#[test]
fn an_approval_ask_names_the_job_it_is_for_prefixed_by_the_door_server_too() {
    let read = read(
        r#"{"type":"assistant","message":{"content":[
             {"type":"tool_use","id":"a","name":"mcp__armada-fleet__ask_person_to_approve",
              "input":{"job_id":"01JOB9"}}]}}"#,
    );
    let [DroneEvent::Called { tool, detail, .. }] = &read[..] else {
        panic!("{read:?}");
    };
    assert_eq!(tool, "mcp__armada-fleet__ask_person_to_approve");
    assert_eq!(detail.shown(), "01JOB9");
}

/// The bound is `CallDetail`'s and is reached here the same way a `Bash`
/// command reaches it — a second bound for this case would be a second
/// mechanism where one already works.
#[test]
fn a_declaration_longer_than_a_row_is_cut_and_says_so() {
    let paths: Vec<String> = (0..200).map(|n| format!("\"crates/c{n}/src\"")).collect();
    let read = read(&format!(
        r#"{{"type":"assistant","message":{{"content":[
             {{"type":"tool_use","id":"a","name":"mcp__armada__declare_scope",
              "input":{{"context_paths":[{}]}}}}]}}}}"#,
        paths.join(",")
    ));
    let DroneEvent::Called { detail, .. } = &read[0] else {
        panic!("{read:?}")
    };
    assert!(detail.truncated(), "a cut row says it was cut");
    assert!(detail.shown().starts_with("crates/c0/src,"));
    assert!(detail.shown().chars().count() <= 200);
}

/// A Drone can type an absolute path into a field asking for a relative one,
/// and the row is written to a file a person reads.
#[test]
fn a_declared_path_under_a_home_directory_does_not_carry_the_operator_s_name() {
    let read = read(
        r#"{"type":"assistant","message":{"content":[
             {"type":"tool_use","id":"a","name":"mcp__armada__declare_scope",
              "input":{"context_paths":["/Users/user/Development/armada/crates/fleet"]}}]}}"#,
    );
    let DroneEvent::Called { detail, .. } = &read[0] else {
        panic!("{read:?}")
    };
    assert_eq!(detail.shown(), "~/Development/armada/crates/fleet");
}
