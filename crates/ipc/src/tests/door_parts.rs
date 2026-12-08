//! A text answer over the door's cap, read in parts through the same tool (`armada-1527`).

use serde_json::{json, Value};

use super::door::{call, id, shapes};
use crate::door::{answer, read, Answer, Answered, Asked, Parts, MOST_A_TOOL_MAY_ANSWER};

/// The text and `isError` a read of `body` is sent as, from byte `from`.
fn read_from(body: &str, from: usize) -> (String, Value) {
    let written = answer(Answered::Served {
        id: id(),
        answer: Answer {
            status: 200,
            media_type: "text/plain".to_string(),
            body: body.as_bytes().to_vec(),
            whole_at: "/jobs/12/diff".to_string(),
            narrowed_by: &[],
            parts: Parts::Read { tool: "get_diff", from },
        },
    })
    .expect("an answer encodes");
    let back: Value = serde_json::from_str(&written).expect("valid JSON");
    let said = back["result"]["content"][0]["text"].as_str().expect("text content").to_string();
    (said, back["result"]["isError"].clone())
}

/// Every part an answer is read in, joined, is the whole of it, multibyte characters and all.
#[test]
fn an_answer_read_in_parts_comes_back_whole() {
    let whole: String = (0..12_000).map(|n| format!("line {n} — é\n")).collect();
    assert!(whole.len() > 2 * MOST_A_TOOL_MAY_ANSWER, "the fixture fits in two parts");
    let (mut joined, mut from, mut calls) = (String::new(), 0, 0);
    loop {
        calls += 1;
        let (said, _) = read_from(&whole, from);
        let (part, note) = said.rsplit_once("\n\n[").expect("every part says where it stands");
        joined.push_str(part);
        match note.split_once("`part_from: ") {
            Some((_, rest)) => {
                from = rest.split('`').next().expect("an offset").parse().expect("a number")
            }
            None => {
                assert!(note.contains("the end of this answer"), "{note}");
                break;
            }
        }
    }
    assert_eq!(joined, whole);
    assert_eq!(calls, whole.len().div_ceil(MOST_A_TOOL_MAY_ANSWER));
}

/// A character straddling the cap goes whole into the next part, and the cut names the byte it
/// starts at.
#[test]
fn a_cut_never_splits_a_character() {
    let before = MOST_A_TOOL_MAY_ANSWER - 1;
    let whole = format!("{}é{}", "x".repeat(before), "y".repeat(100));
    let (first, _) = read_from(&whole, 0);
    assert!(first.starts_with(&"x".repeat(before)) && !first.contains('é'), "the cut split `é`");
    assert!(first.contains(&format!("`part_from: {before}`")), "{}", &first[before..]);
    let (second, _) = read_from(&whole, before);
    assert!(second.starts_with("éyyy"), "{}", &second[..20]);
    let (inside, _) = read_from(&whole, before + 1);
    assert!(inside.starts_with("éyyy"), "an offset inside a character starts at the character");
}

/// **Past the end is a sentence, not an error**: an agent told it failed would ask again.
#[test]
fn a_part_past_the_end_says_so_and_is_no_error() {
    let (said, failed) = read_from("short", 70_000);
    assert!(said.contains("past its end") && said.contains("5 bytes"), "{said}");
    assert_eq!(failed, json!(false));
}

/// `part_from` is the door's: the call keeps it, the route's path never carries it, a read's
/// schema offers it, and a command, which acts each time, is offered no next part.
#[test]
fn part_from_is_read_by_the_door_and_never_reaches_the_route() {
    let asked = read(&call("get_events_since", json!({ "since": 41, "part_from": 65_533 })), &shapes());
    let Asked::Call { call: read_on, .. } = asked else { panic!("expected a call, got {asked:?}") };
    assert_eq!(read_on.path, "/events/since?since=41");
    assert_eq!(read_on.parts, Parts::Read { tool: "get_events_since", from: 65_533 });

    let asked = read(&call("redirect_drone", json!({ "job_id": "12", "part_from": 9 })), &shapes());
    let Asked::Call { call: command, .. } = asked else { panic!("expected a call, got {asked:?}") };
    assert_eq!((command.body.as_deref(), command.parts), (Some("{}"), Parts::Command));

    let asked = read(&call("get_job", json!({ "job_id": "12", "part_from": "later" })), &shapes());
    let Asked::NotACall { why, .. } = asked else { panic!("expected a refusal, got {asked:?}") };
    assert!(why.contains("part_from"), "{why}");

    let listed = answer(Answered::Tools { id: id(), shapes: shapes(), always_loads: None }).expect("a list");
    let listed: Value = serde_json::from_str(&listed).expect("valid JSON");
    let schema = |name: &str| {
        let tools = listed["result"]["tools"].as_array().expect("tools");
        let tool = tools.iter().find(|tool| tool["name"] == json!(name)).expect("listed");
        tool["inputSchema"]["properties"].clone()
    };
    assert_eq!(schema("get_job")["part_from"]["type"], json!("integer"));
    assert!(schema("redirect_drone").get("part_from").is_none());
}

/// A command cut at the cap says so and does not tell the agent to call it again.
#[test]
fn a_cut_command_names_no_next_part() {
    let written = answer(Answered::Served {
        id: id(),
        answer: Answer {
            status: 200,
            media_type: "application/json".to_string(),
            body: vec![b'x'; MOST_A_TOOL_MAY_ANSWER + 1],
            whole_at: "/jobs/12/redirect".to_string(),
            narrowed_by: &[],
            parts: Parts::Command,
        },
    })
    .expect("an answer encodes");
    let back: Value = serde_json::from_str(&written).expect("valid JSON");
    let said = back["result"]["content"][0]["text"].as_str().expect("text content");
    let note = &said[MOST_A_TOOL_MAY_ANSWER..];
    assert!(note.contains("cut at") && note.contains("no next part"), "{note}");
    assert!(!note.contains("part_from:"), "{note}");
}
