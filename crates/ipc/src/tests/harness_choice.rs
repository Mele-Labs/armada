//! The agent CLI a Job runs on: named at the start and at a tune, said on the Job, and offered
//! with its models. Every field is optional, so a Fleet or Bridge from before it reads the same.

use serde_json::json;

use crate::{HarnessChoice, HostedFacts, ModelChoices, ModelsRead, StartSession, TuneSession};

#[test]
fn a_start_and_a_tune_carry_a_harness_only_when_one_is_named() {
    let start: StartSession =
        crate::decode("a session to start", br#"{"manifest_id":"armada","harness":"Second CLI","model":"model-b"}"#).unwrap();
    assert_eq!((start.harness.as_deref(), start.model.as_deref()), (Some("Second CLI"), Some("model-b")));
    let plain: StartSession = crate::decode("a session to start", br#"{"manifest_id":"armada"}"#).unwrap();
    assert!(plain.harness.is_none(), "none named is the machine's own");
    assert!(crate::encode(&plain).unwrap().find("harness").is_none());

    let tune: TuneSession =
        crate::decode("a tune", br#"{"session_id":"s1","harness":"Second CLI","mode":"auto"}"#).unwrap();
    assert_eq!(tune.harness.as_deref(), Some("Second CLI"));
    assert_eq!(serde_json::to_value(&tune).unwrap(), json!({"session_id":"s1","harness":"Second CLI","mode":"auto"}));
    let old: TuneSession = crate::decode("a tune", br#"{"session_id":"s1","mode":"plan"}"#).unwrap();
    assert!(old.harness.is_none());
}

#[test]
fn a_jobs_facts_say_its_harness_and_leave_it_out_when_unknown() {
    let facts = json!({"turn": {"state": "idle"}, "harness": "Second CLI", "mode": "auto", "running": false});
    let read: HostedFacts = serde_json::from_value(facts).unwrap();
    assert_eq!(read.harness.as_deref(), Some("Second CLI"));
    let older: HostedFacts = serde_json::from_value(json!({"turn": {"state": "idle"}, "mode": "auto", "running": false})).unwrap();
    assert!(older.harness.is_none());
    assert!(serde_json::to_value(&older).unwrap().get("harness").is_none());
}

#[test]
fn each_harness_is_offered_with_its_models_and_whether_it_is_installed() {
    let choices = json!({
        "models": ["opus"], "default": "opus", "session": "opus",
        "runs_on": [
            {"name": "First CLI", "installed": true, "default": true, "models": [{"name": "opus", "on": true}], "read": {"what": "read"}},
            {"name": "Second CLI", "installed": false, "models": [{"name": "model-a", "on": true}], "read": {"what": "not_read", "why": "It is not installed."}}
        ]
    });
    let read: ModelChoices = crate::decode("the models", choices.to_string().as_bytes()).unwrap();
    let second: &HarnessChoice = &read.runs_on[1];
    assert_eq!((second.name.as_str(), second.installed, second.default), ("Second CLI", false, false));
    assert_eq!(second.read, ModelsRead::NotRead { why: "It is not installed.".into() });
    assert_eq!(serde_json::to_value(&read).unwrap()["runs_on"], choices["runs_on"]);

    let older: ModelChoices =
        crate::decode("the models", br#"{"models":["opus"],"default":"opus","session":"opus"}"#).unwrap();
    assert!(older.runs_on.is_empty(), "a Fleet from before offers none, and Bridge draws today's picker");
}
