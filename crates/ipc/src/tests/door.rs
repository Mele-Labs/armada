//! The agent's door: a tool call becomes a request on the HTTP surface, and
//! an answer too large to carry says so rather than arriving short.
//!
//! **The third seam in this crate.** Bridge's wire is versioned, the Drone's
//! is the MCP revision, and this one is the HTTP surface spoken as MCP — so
//! what these cases hold is that nothing is invented between the two.

use serde_json::{json, Value};

use crate::door::{
    answer, read, Answer, Answered, Asked, Parts, Shape, MOST_A_TOOL_MAY_ANSWER, REACHABLE,
};

/// The shapes a test drives: one read with a segment, one with a query, and
/// one command.
pub(super) fn shapes() -> Vec<Shape> {
    vec![
        Shape {
            operation: "get_job",
            method: "GET",
            path: "/jobs/:job_id",
            query: &[],
        },
        Shape {
            operation: "get_events_since",
            method: "GET",
            path: "/events/since",
            query: &["since"],
        },
        Shape {
            operation: "redirect_drone",
            method: "POST",
            path: "/jobs/:job_id/redirect",
            query: &[],
        },
        Shape {
            operation: "list_alerts",
            method: "GET",
            path: "",
            query: &[],
        },
    ]
}

pub(super) fn call(name: &str, arguments: Value) -> Vec<u8> {
    json!({
        "jsonrpc": "2.0",
        "id": 7,
        "method": "tools/call",
        "params": { "name": name, "arguments": arguments },
    })
    .to_string()
    .into_bytes()
}

#[test]
fn the_tool_set_is_the_inventorys_own_column() {
    assert!(
        REACHABLE.len() > 20,
        "the emitted set is {} rows, which is not an inventory",
        REACHABLE.len()
    );
    assert!(REACHABLE.iter().any(|row| row.operation == "list_sessions"));
    assert!(
        !REACHABLE.iter().any(|row| row.operation == "get_review_lists"),
        "a `Bridge only` row reached the agent's tool set"
    );
    assert!(
        REACHABLE.iter().all(|row| !row.description.is_empty()),
        "a tool with no description is one a model cannot choose"
    );
}

/// A refresh is a person's press: an agent offered it would poll, and Fleet already tells each
/// agent what happens to its pull requests.
#[test]
fn a_refresh_of_a_pull_request_is_no_agents_tool() {
    let declared = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("operations/refresh_pull_request.toml");
    let row = std::fs::read_to_string(declared).expect("the inventory declares it");
    assert!(row.contains("agent_access = \"Bridge only\""), "{row}");
    assert!(!REACHABLE.iter().any(|row| row.operation == "refresh_pull_request"));
}

#[test]
fn a_segment_is_filled_from_the_arguments() {
    let asked = read(&call("get_job", json!({ "job_id": "12" })), &shapes());
    let Asked::Call { call, .. } = asked else {
        panic!("expected a call, got {asked:?}");
    };
    assert_eq!(call.path, "/jobs/12");
    assert_eq!(call.method, "GET");
    assert_eq!(call.body, None);
}

/// **A tool is listed by its Job name and called by either.** The operation keeps its Session name,
/// so the call that comes out is the same for both.
#[test]
fn a_renamed_tool_is_listed_by_its_job_name_and_called_by_either() {
    let renamed = vec![Shape {
        operation: "list_sessions",
        method: "GET",
        path: "/sessions",
        query: &["q"],
    }];
    for name in ["list_jobs", "list_sessions"] {
        let asked = read(&call(name, json!({ "q": "x" })), &renamed);
        let Asked::Call { call, .. } = asked else {
            panic!("`{name}` was not a call, got {asked:?}");
        };
        assert_eq!(call.operation, "list_sessions");
        assert_eq!(call.path, "/sessions?q=x");
    }
    let listing = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }).to_string();
    let Asked::Tools { id } = read(listing.as_bytes(), &renamed) else {
        panic!("expected a tool list");
    };
    let said = answer(Answered::Tools { id, shapes: renamed, always_loads: None }).unwrap();
    assert!(said.contains(r#""name":"list_jobs""#), "{said}");
    assert!(!said.contains(r#""name":"list_sessions""#), "{said}");
}

/// **Refused rather than defaulted.** An empty segment resolves to a different
/// Job's worth of nothing, which is the failure this arm exists for.
#[test]
fn a_missing_segment_is_a_tool_error_and_never_a_request() {
    let asked = read(&call("get_job", json!({})), &shapes());
    let Asked::NotACall { why, .. } = asked else {
        panic!("expected a refusal, got {asked:?}");
    };
    assert!(
        why.contains("job_id"),
        "the refusal must name the field: {why}"
    );
}

#[test]
fn a_query_parameter_rides_on_the_path() {
    let asked = read(&call("get_events_since", json!({ "since": 41 })), &shapes());
    let Asked::Call { call, .. } = asked else {
        panic!("expected a call, got {asked:?}");
    };
    assert_eq!(call.path, "/events/since?since=41");
}

/// A handle with a slash in it must not become two segments.
#[test]
fn an_argument_is_encoded_into_its_segment() {
    let asked = read(&call("get_job", json!({ "job_id": "a/b c" })), &shapes());
    let Asked::Call { call, .. } = asked else {
        panic!("expected a call, got {asked:?}");
    };
    assert_eq!(call.path, "/jobs/a%2Fb%20c");
}

/// Every command on this seam decodes a body, so a call that sent none is an
/// empty object rather than nothing at all.
#[test]
fn a_command_carries_a_body_even_where_none_was_sent() {
    let asked = read(
        &call("redirect_drone", json!({ "job_id": "12" })),
        &shapes(),
    );
    let Asked::Call { call, .. } = asked else {
        panic!("expected a call, got {asked:?}");
    };
    assert_eq!(call.path, "/jobs/12/redirect");
    assert_eq!(call.body.as_deref(), Some("{}"));
}

#[test]
fn a_body_is_passed_through_as_it_arrived() {
    let asked = read(
        &call(
            "redirect_drone",
            json!({ "job_id": "12", "body": { "instruction": "try again" } }),
        ),
        &shapes(),
    );
    let Asked::Call { call, .. } = asked else {
        panic!("expected a call, got {asked:?}");
    };
    assert_eq!(call.body.as_deref(), Some(r#"{"instruction":"try again"}"#));
}

/// The gate refuses this state; the door still answers it as something an
/// agent can read rather than as a request to nowhere.
#[test]
fn an_operation_with_no_route_is_refused_at_the_door() {
    let asked = read(&call("list_alerts", json!({})), &shapes());
    let Asked::NotACall { why, .. } = asked else {
        panic!("expected a refusal, got {asked:?}");
    };
    assert!(
        why.contains("no \nroute") || why.contains("no route"),
        "{why}"
    );
}

#[test]
fn a_tool_nobody_offers_is_a_tool_error_and_not_a_transport_failure() {
    let asked = read(&call("rm_rf", json!({})), &shapes());
    assert!(matches!(asked, Asked::NotACall { .. }), "{asked:?}");
}

#[test]
fn the_handshake_names_the_manifest_every_answer_is_inside() {
    let written = answer(Answered::Handshake {
        id: id(),
        revision: "2025-06-18".to_string(),
        scope: "01MF".to_string(),
    })
    .expect("a handshake encodes");
    let back: Value = serde_json::from_str(&written).expect("valid JSON");
    let instructions = back["result"]["instructions"]
        .as_str()
        .expect("instructions are said");
    assert!(instructions.contains("01MF"), "{instructions}");
    assert!(
        instructions.contains("get_events_since"),
        "the polling obligation is what stands in for the stream: {instructions}"
    );
}

/// **The cap says it capped, and the rest is the same tool again.** An agent
/// with no tool that speaks HTTP was sent to a route, and read the rest out of
/// its harness's cache with python3 (`armada-1527`).
#[test]
fn an_answer_over_the_cap_is_cut_and_names_the_next_part_and_no_route() {
    let written = answer(Answered::Served {
        id: id(),
        answer: Answer {
            status: 200,
            media_type: "application/json".to_string(),
            body: vec![b'x'; MOST_A_TOOL_MAY_ANSWER + 4_096],
            whole_at: "/jobs/12/diff".to_string(),
            narrowed_by: &[],
            parts: Parts::Read { tool: "get_diff", from: 0 },
        },
    })
    .expect("an answer encodes");
    let back: Value = serde_json::from_str(&written).expect("valid JSON");
    let said = back["result"]["content"][0]["text"]
        .as_str()
        .expect("text content");
    let note = &said[MOST_A_TOOL_MAY_ANSWER..];
    let total = MOST_A_TOOL_MAY_ANSWER + 4_096;
    assert!(note.contains(&format!("cut at {MOST_A_TOOL_MAY_ANSWER} of {total} bytes")), "{note}");
    assert!(
        note.contains(&format!(
            "call `get_diff` again with the same arguments and `part_from: {MOST_A_TOOL_MAY_ANSWER}`"
        )),
        "{note}"
    );
    assert!(!note.contains("GET") && !note.contains("/jobs/12/diff"), "the cut names a route: {note}");
    assert_eq!(back["result"]["isError"], json!(false));
}

/// **A cut that names a route and no way to ask for less sends an agent to pull in the same
/// answer whole.** The note carries the tool's own parameters, `list_sessions`' among them.
#[test]
fn a_cut_answer_says_which_parameters_ask_for_less() {
    let said = |narrowed_by: &'static [&'static str]| {
        let written = answer(Answered::Served {
            id: id(),
            answer: Answer {
                status: 200,
                media_type: "application/json".to_string(),
                body: vec![b'x'; MOST_A_TOOL_MAY_ANSWER + 1],
                whole_at: "/sessions?state=live&view=summary".to_string(),
                narrowed_by,
                parts: Parts::Command,
            },
        })
        .expect("an answer encodes");
        let back: Value = serde_json::from_str(&written).expect("valid JSON");
        back["result"]["content"][0]["text"].as_str().expect("text content").to_string()
    };
    let named = said(&["q", "state"]);
    assert!(named.contains("call this tool again with `q` or `state` set"), "{}", &named[named.len() - 300..]);
    let none = said(&[]);
    assert!(none.contains("Ask a narrower question if you can"), "{}", &none[none.len() - 300..]);
}

#[test]
fn an_answer_under_the_cap_is_untouched() {
    let written = answer(Answered::Served {
        id: id(),
        answer: Answer {
            status: 200,
            media_type: "application/json".to_string(),
            body: br#"{"jobs":[]}"#.to_vec(),
            whole_at: "/jobs".to_string(),
            narrowed_by: &[],
            parts: Parts::Command,
        },
    })
    .expect("an answer encodes");
    let back: Value = serde_json::from_str(&written).expect("valid JSON");
    assert_eq!(
        back["result"]["content"][0]["text"],
        json!(r#"{"jobs":[]}"#)
    );
}

/// A refusal from the HTTP surface reaches the model as something to read,
/// which is what `isError` on a JSON-RPC success means.
#[test]
fn a_refusal_from_the_surface_is_a_tool_error_and_keeps_its_words() {
    let written = answer(Answered::Served {
        id: id(),
        answer: Answer {
            status: 404,
            media_type: "application/json".to_string(),
            body: br#"{"code":"fleet.no_such_job"}"#.to_vec(),
            whole_at: "/jobs/99".to_string(),
            narrowed_by: &[],
            parts: Parts::Command,
        },
    })
    .expect("an answer encodes");
    let back: Value = serde_json::from_str(&written).expect("valid JSON");
    assert_eq!(back["result"]["isError"], json!(true));
    assert!(back["result"]["content"][0]["text"]
        .as_str()
        .expect("text")
        .contains("fleet.no_such_job"));
}

/// **An image has no window**, so one over the cap is the route rather than a
/// shorter PNG.
#[test]
fn a_frame_is_answered_as_an_image_and_a_large_one_as_its_route() {
    let small = answer(Answered::Served {
        id: id(),
        answer: Answer {
            status: 200,
            media_type: "image/png".to_string(),
            body: vec![0x89, 0x50, 0x4E],
            whole_at: "/jobs/12/frames/1/home.png".to_string(),
            narrowed_by: &[],
            parts: Parts::Command,
        },
    })
    .expect("an image encodes");
    let back: Value = serde_json::from_str(&small).expect("valid JSON");
    assert_eq!(back["result"]["content"][0]["type"], json!("image"));
    assert_eq!(back["result"]["content"][0]["data"], json!("iVBO"));
    assert_eq!(back["result"]["content"][0]["mimeType"], json!("image/png"));

    let large = answer(Answered::Served {
        id: id(),
        answer: Answer {
            status: 200,
            media_type: "image/png".to_string(),
            body: vec![0; MOST_A_TOOL_MAY_ANSWER + 1],
            whole_at: "/jobs/12/frames/1/home.png".to_string(),
            narrowed_by: &[],
            parts: Parts::Command,
        },
    })
    .expect("a refusal encodes");
    let back: Value = serde_json::from_str(&large).expect("valid JSON");
    assert_eq!(back["result"]["isError"], json!(true));
    assert!(back["result"]["content"][0]["text"]
        .as_str()
        .expect("text")
        .contains("/jobs/12/frames/1/home.png"));
}

#[test]
fn a_notification_is_not_answered() {
    let bytes = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })
        .to_string()
        .into_bytes();
    assert!(matches!(read(&bytes, &shapes()), Asked::Nothing));
}

#[test]
fn bytes_that_are_not_json_rpc_are_an_answer_rather_than_a_panic() {
    assert!(matches!(
        read(b"not json at all", &shapes()),
        Asked::Unreadable { .. }
    ));
}

/// Every tool a client is shown names its route and takes only what that route
/// has segments for.
#[test]
fn a_listed_tool_states_the_route_and_its_own_arguments() {
    let written = answer(Answered::Tools {
        id: id(),
        shapes: shapes(),
        always_loads: None,
    })
    .expect("a tool list encodes");
    let back: Value = serde_json::from_str(&written).expect("valid JSON");
    let tools = back["result"]["tools"].as_array().expect("an array");
    let job = tools
        .iter()
        .find(|tool| tool["name"] == json!("get_job"))
        .expect("get_job is offered");
    assert!(job["description"]
        .as_str()
        .expect("a description")
        .contains("GET /jobs/:job_id"));
    assert_eq!(job["inputSchema"]["required"], json!(["job_id"]));
    let unserved = tools
        .iter()
        .find(|tool| tool["name"] == json!("list_alerts"))
        .expect("an unrouted operation is still listed");
    assert!(unserved["description"]
        .as_str()
        .expect("a description")
        .contains("NOT SERVED"));
}

pub(super) fn id() -> crate::door::CallId {
    let Asked::Ping { id } = read(
        &json!({ "jsonrpc": "2.0", "id": 7, "method": "ping" })
            .to_string()
            .into_bytes(),
        &[],
    ) else {
        panic!("a ping reads as a ping");
    };
    id
}

/// `#1389`: the permission tool is the one tool here whose arguments are the
/// harness's rather than this inventory's. The CLI sends `tool_name`, `input`
/// and `tool_use_id` at the top level and knows nothing of this door's `body`
/// convention, so **the arguments are the body**.
#[test]
fn the_permission_tools_own_arguments_are_its_whole_body() {
    let shapes = vec![Shape {
        operation: crate::door::ASKS_A_PERSON,
        method: "POST",
        path: "/calls/permission",
        query: &[],
    }];
    let asked = read(
        &call(
            crate::door::ASKS_A_PERSON,
            json!({
                "tool_name": "Bash",
                "input": { "command": "gh issue list" },
                "tool_use_id": "toolu_01",
            }),
        ),
        &shapes,
    );

    let Asked::Call { call, .. } = asked else {
        panic!("expected a call, got {asked:?}");
    };
    assert_eq!(call.path, "/calls/permission");
    let body: Value = serde_json::from_str(&call.body.expect("a body")).expect("the body is JSON");
    assert_eq!(body["tool_name"], "Bash");
    assert_eq!(body["input"]["command"], "gh issue list");
    assert_eq!(body["tool_use_id"], "toolu_01");
}

/// The schema a client reads before it calls. **A `body` property here would
/// be the CLI told to send a shape it never sends**, and the call would arrive
/// with nothing in it.
#[test]
fn the_permission_tool_publishes_the_harnesss_schema_and_not_a_body() {
    let shapes = vec![Shape {
        operation: crate::door::ASKS_A_PERSON,
        method: "POST",
        path: "/calls/permission",
        query: &[],
    }];
    let listed: Value = serde_json::from_str(
        &answer(Answered::Tools {
            id: crate::door::CallId::of(json!(1)),
            shapes,
            always_loads: None,
        })
        .expect("an answer"),
    )
    .expect("the answer is JSON");

    let schema = &listed["result"]["tools"][0]["inputSchema"]["properties"];
    assert!(schema.get("tool_name").is_some(), "{schema}");
    assert!(schema.get("input").is_some(), "{schema}");
    assert!(schema.get("tool_use_id").is_some(), "{schema}");
    assert!(schema.get("body").is_none(), "{schema}");
}

/// The name the CLI is handed on `--permission-prompt-tool` is assembled in
/// `adapters` out of this constant and the server's, and the tool's own
/// operation row is keyed on the same one. **Two spellings that could drift.**
#[test]
fn the_permission_tools_name_is_the_one_both_ends_spell() {
    assert_eq!(crate::door::ASKS_A_PERSON, "ask_the_person");
    assert_eq!(crate::door::SERVER, "armada-fleet");
}

/// `read_terminal`'s three waiting arguments are its own, not the default text of a name any route may take.
#[test]
fn read_terminals_waiting_arguments_say_what_they_do() {
    let listed: Value = serde_json::from_str(
        &answer(Answered::Tools {
            id: crate::door::CallId::of(json!(1)),
            shapes: vec![Shape {
                operation: "read_terminal",
                method: "GET",
                path: "/sessions/terminal/read",
                query: &["until", "regex", "wait_seconds"],
            }],
            always_loads: None,
        })
        .expect("an answer"),
    )
    .expect("the answer is JSON");
    let schema = &listed["result"]["tools"][0]["inputSchema"]["properties"];
    for name in ["until", "regex", "wait_seconds"] {
        let said = schema[name]["description"].as_str().expect("described");
        assert!(!said.contains("this route names"), "{name}: {said}");
    }
}

/// A Job has several terminals, and only the door's text tells the agent so. The tools' descriptions
/// say it can be handed an ID, where the IDs are listed, what leaving one out means, and what `new`
/// is, and no longer call the terminal the one the person sees.
#[test]
fn the_terminal_tools_tell_an_agent_a_job_has_several_terminals() {
    let described = |operation: &str| -> &'static str {
        REACHABLE.iter().find(|row| row.operation == operation).unwrap_or_else(|| panic!("{operation} is not a door tool")).description
    };
    for operation in ["type_in_terminal", "read_terminal", "list_terminals"] {
        let said = described(operation);
        assert!(said.contains("several terminals"), "{operation}: {said}");
        assert!(said.contains("t2"), "{operation} gives no example ID: {said}");
        assert!(said.contains("hand"), "{operation} does not say the person can hand over an ID: {said}");
        assert!(!said.contains("the one the person sees"), "{operation}: {said}");
        assert!(!said.contains("this Job's terminal,"), "{operation}: {said}");
    }
    for operation in ["type_in_terminal", "read_terminal"] {
        let said = described(operation);
        assert!(said.contains("list_terminals"), "{operation} does not name the list: {said}");
        assert!(said.contains("last"), "{operation} does not say what an unnamed terminal is: {said}");
        assert!(said.contains("terminal (an ID such as t2)"), "{operation}: {said}");
    }
    let typing = described("type_in_terminal");
    assert!(typing.contains("optional new"), "{typing}");
    assert!(typing.contains("never the person's terminal"), "{typing}");
}

/// `list_terminals` is the agent's to call and `rename_terminal` is the person's.
#[test]
fn the_agent_may_list_terminals_and_may_not_rename_one() {
    let reachable: Vec<&str> = REACHABLE.iter().map(|row| row.operation).collect();
    assert!(reachable.contains(&"list_terminals"), "{reachable:?}");
    assert!(!reachable.contains(&"rename_terminal"), "naming a tab is the person's act");
}

/// The arguments the terminal tools take are their own words, not the default text of a name any
/// route may take.
#[test]
fn the_terminal_tools_arguments_say_what_they_do() {
    let listed = |operation: &'static str, path: &'static str, query: &'static [&'static str]| -> Value {
        serde_json::from_str(
            &answer(Answered::Tools {
                id: crate::door::CallId::of(json!(1)),
                shapes: vec![Shape { operation, method: "GET", path, query }],
                always_loads: None,
            })
            .expect("an answer"),
        )
        .expect("the answer is JSON")
    };
    let read = listed("read_terminal", "/sessions/terminal/read", &["terminal", "session_id"]);
    let schema = &read["result"]["tools"][0]["inputSchema"]["properties"];
    let terminal = schema["terminal"]["description"].as_str().expect("described");
    assert!(!terminal.contains("this route names"), "{terminal}");
    assert!(terminal.contains("t2") && terminal.contains("list_terminals"), "{terminal}");

    let list = listed("list_terminals", "/sessions/terminal/list", &["session_id"]);
    let schema = &list["result"]["tools"][0]["inputSchema"]["properties"];
    let session = schema["session_id"]["description"].as_str().expect("described");
    assert!(!session.contains("this route names"), "{session}");
}

/// A row the inventory marks `always_loaded` carries the harness's key in `_meta`, and only where
/// the harness names one.
#[test]
fn a_tool_marked_always_loaded_carries_the_harness_key_and_no_other_does() {
    let both = vec![
        Shape { operation: "waiting_for", method: "POST", path: "/sessions/waiting", query: &[] },
        Shape { operation: "get_health", method: "GET", path: "/health", query: &[] },
    ];
    let listed = |always_loads| -> Value {
        let written = answer(Answered::Tools { id: id(), shapes: both.clone(), always_loads }).expect("encodes");
        serde_json::from_str(&written).expect("valid JSON")
    };
    let marked = listed(Some("harness/load"));
    assert_eq!(marked["result"]["tools"][0]["_meta"], json!({ "harness/load": true }));
    assert!(marked["result"]["tools"][1].get("_meta").is_none());
    assert!(listed(None)["result"]["tools"][0].get("_meta").is_none());
    let always: Vec<&str> = crate::door::REACHABLE.iter().filter(|row| row.always_loaded).map(|row| row.operation).collect();
    // Called by most Jobs, and each definition is under 1k tokens: 63%, 88% and 87% of 459 Job
    // threads on one Mac, 21 Oct to 4 Nov.
    for operation in ["waiting_for", "all_done", "finish_up"] {
        assert!(always.contains(&operation), "{operation} is not marked: {always:?}");
    }
    for operation in ["start_watch", "try_watch", "list_watches", "list_watch_recipes", "weigh_watch", "stop_watch", "delete_watch"] {
        assert!(!always.contains(&operation), "{operation} is marked, and few Jobs call it: {always:?}");
    }
}
