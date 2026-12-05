//! Codex's plan read from a thread's rollout, and the proxy's spend asked of a stand-in proxy on
//! this machine. No Codex is run.

use std::time::Duration;

use adapter_traits::Secret;

use super::scratch::Scratch;
use super::taught_tracker_http::{answer, serve};
use crate::{ask_proxy_spend, codex_reading, CodexProxy, CODEX_CONTEXT_WINDOW};

const KEY: &str = "sk-proxy-s3cret";
const THREAD: &str = "0199a213-81c0-7800-8aa1-bbab2a035a53";

fn counts(input: u64, primary: f64, secondary: f64) -> String {
    format!(
        r#"{{"timestamp":"2026-12-05T10:00:00.000Z","type":"event_msg","payload":{{"type":"token_count","info":{{"total_token_usage":{{"input_tokens":1}},"last_token_usage":{{"input_tokens":{input},"cached_input_tokens":0,"output_tokens":500}},"model_context_window":258400}},"rate_limits":{{"primary":{{"used_percent":{primary},"window_minutes":300,"resets_at":1764943200}},"secondary":{{"used_percent":{secondary},"window_minutes":10080,"resets_at":1765360800}},"plan_type":"plus"}}}}}}"#
    )
}

#[test]
fn the_threads_rollout_gives_the_last_windows_and_context() {
    let home = Scratch::new();
    let older = format!("{}\n{}\n", counts(10_000, 4.0, 1.0), counts(60_000, 41.6, 12.2));
    home.file(&format!(".codex/sessions/2026/12/05/rollout-2026-12-05T09-00-00-{THREAD}.jsonl"), &older);
    // A newer rollout of another thread is not the Job's.
    home.file(".codex/sessions/2026/12/06/rollout-2026-12-06T09-00-00-ffff.jsonl", &format!("{}\n", counts(1, 99.0, 99.0)));

    let read = codex_reading(home.path(), Some(THREAD)).expect("a reading");
    let kinds: Vec<(&str, u32, Option<&str>)> =
        read.windows.iter().map(|one| (one.kind.as_str(), one.percent_used, one.resets_at.as_ref().map(|at| at.as_str()))).collect();
    assert_eq!(kinds, vec![("five_hour", 42, Some("2025-12-05T14:00:00Z")), ("seven_day", 12, Some("2025-12-10T10:00:00Z"))]);
    assert_eq!(read.context, Some((60_500, 258_400)));

    let newest = codex_reading(home.path(), None).expect("the newest rollout");
    assert_eq!(newest.windows[0].percent_used, 99);
}

#[test]
fn a_turn_through_a_proxy_gives_context_and_no_windows() {
    let home = Scratch::new();
    let line = r#"{"type":"event_msg","payload":{"type":"token_count","info":{"last_token_usage":{"input_tokens":2000,"output_tokens":10}},"rate_limits":null}}"#;
    home.file(&format!(".codex/sessions/2026/12/05/rollout-x-{THREAD}.jsonl"), &format!("{line}\n"));
    let read = codex_reading(home.path(), Some(THREAD)).expect("a reading");
    assert!(read.windows.is_empty());
    assert_eq!(read.context, Some((2_010, CODEX_CONTEXT_WINDOW)));
}

#[test]
fn no_rollout_is_no_reading() {
    let home = Scratch::new();
    assert_eq!(codex_reading(home.path(), Some(THREAD)), None);
    home.file(".codex/sessions/2026/12/05/rollout-x-y.jsonl", "{\"type\":\"session_meta\"}\n");
    assert_eq!(codex_reading(home.path(), None), None);
}

#[test]
fn the_proxys_spend_is_read_with_its_key_as_a_bearer_token() {
    let info = r#"{"key":"hashed","info":{"spend":14.2,"max_budget":50.0,"budget_reset_at":"2026-12-08T00:00:00"}}"#;
    let (url, served) = serve(vec![answer("200 OK", info)]);
    let proxy = CodexProxy::at(&format!("{url}/v1")).expect("a proxy");
    let (spend, window) = ask_proxy_spend(&proxy, &Secret::new(KEY.to_string()), Duration::from_secs(5)).expect("it answers");
    assert_eq!(spend, ipc::PlanSpend { spent_cents: 1_420, budget_cents: Some(5_000) });
    let window = window.expect("a budget is a window");
    assert_eq!((window.kind.as_str(), window.percent_used), ("spend_limit", 28));
    assert_eq!(window.resets_at.map(|at| at.as_str().to_string()), Some(String::from("2026-12-08T00:00:00Z")));
    let requests = served.join().expect("served");
    assert!(requests[0].starts_with("GET /key/info HTTP/1.1"), "{}", requests[0]);
    assert!(requests[0].to_ascii_lowercase().contains(&format!("authorization: bearer {}", KEY.to_ascii_lowercase())), "{}", requests[0]);
}

#[test]
fn a_refused_spend_says_so_without_the_key() {
    let (url, served) = serve(vec![answer("401 Unauthorized", r#"{"error":"bad key"}"#)]);
    let proxy = CodexProxy::at(&url).expect("a proxy");
    let why = ask_proxy_spend(&proxy, &Secret::new(KEY.to_string()), Duration::from_secs(5)).expect_err("refused");
    assert!(why.contains("401") && !why.contains(KEY), "{why}");
    served.join().expect("served");
}
