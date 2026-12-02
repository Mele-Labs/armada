//! A command secret runs only once the person allowed its environment's commands: the first send
//! from a Job is refused, nothing runs, and one item asks him on that Job's Needs you. **Allow** lets
//! the next send run it and tells the agent; a changed command asks again; **Refuse** runs nothing
//! and the next send asks again. An agent reading the environment never sees the command.

use std::sync::Arc;

use api::{HostedSessions, Requests};
use ipc::{
    AnswerWaiting, RequestBy, RequestEnvironmentWrite, RequestHeader, RequestToSend, SaveRequestEnvironment,
    SecretCommand, SendRequest, SessionId, VariableRead, VariableWrite, WaitingItem, WaitingSource,
};

use fleet_support::requesting::{echoing, Held, RAN};
use fleet_support::session_host::{rig_fitted, Rig};
use fleet_support::session_host::eventually;

const COMMAND: &str = "print-the-staging-password";

fn rig_holding() -> (Rig, Arc<Held>) {
    let held = Arc::new(Held::default());
    let planted = Arc::clone(&held);
    let secrets: Arc<dyn adapter_traits::RequestSecrets + Send + Sync> = planted;
    (rig_fitted(move |fittings| fittings.requests.secrets = secrets), held)
}

/// Staging, its `password` a command secret running `command`, its `base` at `base`.
async fn keep_staging(rig: &Rig, base: &str, command: &str) {
    let environment = RequestEnvironmentWrite {
        name: "staging".to_string(),
        variables: vec![
            VariableWrite::Plain { name: "base".to_string(), value: base.to_string() },
            VariableWrite::Command { name: "password".to_string(), command: SecretCommand::Shell(command.to_string()) },
        ],
        ..Default::default()
    };
    let save = SaveRequestEnvironment { repository: Some(rig.root.clone()), session_id: None, environment };
    rig.fleet.save_request_environment(None, save).await.expect("kept");
}

fn signing_in(session: &SessionId) -> SendRequest {
    SendRequest {
        session_id: Some(session.clone()),
        repository: None,
        request: RequestToSend::Own { method: "POST".to_string(), url: "{{base}}/session".to_string(), collection: None },
        environment: Some("staging".to_string()),
        headers: vec![RequestHeader { name: "Authorization".to_string(), value: "Basic {{password}}".to_string() }],
        body: None,
        body_file: None,
        body_inline: true,
        pick: None,
    }
}

async fn asks(rig: &Rig, job: &SessionId) -> Vec<WaitingItem> {
    let items = rig.fleet.published_hosted(job.as_str()).await.expect("a session").waiting_for;
    items.into_iter().filter(|one| one.source == WaitingSource::SecretCommands).collect()
}

async fn pressed(rig: &Rig, job: &SessionId, item: &str, choice: u32) -> Result<(), api::Refusal> {
    let said = AnswerWaiting {
        session_id: job.clone(),
        item_id: item.to_string(),
        choice: Some(choice),
        text: None,
        mode: None,
        fixed: None,
        extras: Default::default(),
    };
    Arc::clone(&rig.fleet).answer_waiting(said).await.map(|_| ())
}

fn refused_code(refusal: api::Refusal) -> (String, String) {
    let error = refusal.error();
    (error.code.as_str().to_string(), error.message.clone())
}

#[tokio::test]
async fn a_command_secret_asks_once_runs_once_allowed_and_asks_again_when_it_changes() {
    let (url, server) = echoing(1);
    let (rig, held) = rig_holding();
    keep_staging(&rig, &url, COMMAND).await;
    let job = rig.start().await;

    let refusal = Arc::clone(&rig.fleet).send_request(None, RequestBy::Agent, signing_in(&job)).await.expect_err("not allowed yet");
    let (code, words) = refused_code(refusal);
    assert_eq!(code, "fleet.request_commands_unallowed");
    assert!(words.contains(&format!("`{COMMAND}`")) && words.contains("Needs you"), "{words}");
    assert!(held.ran.lock().unwrap().is_empty(), "nothing ran before he allowed it");

    let items = asks(&rig, &job).await;
    let [item] = &items[..] else { panic!("one ask: {items:?}") };
    assert_eq!(item.text, "Allow the commands staging's secrets run?");
    let labels: Vec<&str> = item.options.iter().map(|one| one.label.as_str()).collect();
    assert_eq!(labels, ["Allow", "Refuse"]);
    assert!(item.options[0].description.as_deref().is_some_and(|why| why.contains(COMMAND)), "{:?}", item.options[0]);

    // A second send while he has not answered asks nothing more.
    Arc::clone(&rig.fleet).send_request(None, RequestBy::Agent, signing_in(&job)).await.expect_err("still not allowed");
    assert_eq!(asks(&rig, &job).await.len(), 1);

    pressed(&rig, &job, &item.id, 0).await.expect("allowed");
    assert!(asks(&rig, &job).await.is_empty(), "settled");
    eventually(|| async { rig.stand_in.process(0).sent.lock().unwrap().iter().any(|told| told.contains("allowed the commands staging's")) })
        .await;

    let answer = Arc::clone(&rig.fleet).send_request(None, RequestBy::Agent, signing_in(&job)).await.expect("sent");
    server.join().unwrap();
    assert_eq!(*held.ran.lock().unwrap(), [COMMAND.to_string()]);
    assert_eq!(answer.body, "you sent Basic {{password}}", "the server was sent what it printed, and the agent reads its name");
    assert!(!ipc::encode(&answer).unwrap().contains(RAN));

    keep_staging(&rig, &url, "print-another-password").await;
    let refusal = Arc::clone(&rig.fleet).send_request(None, RequestBy::Agent, signing_in(&job)).await.expect_err("changed");
    assert_eq!(refused_code(refusal).0, "fleet.request_commands_unallowed");
    assert_eq!(asks(&rig, &job).await.len(), 1, "a changed command asks again");
    assert_eq!(held.ran.lock().unwrap().len(), 1, "and does not run");
}

#[tokio::test]
async fn refused_commands_run_nothing_and_the_next_send_asks_again() {
    let (rig, held) = rig_holding();
    keep_staging(&rig, "http://127.0.0.1:9", COMMAND).await;
    let job = rig.start().await;
    Arc::clone(&rig.fleet).send_request(None, RequestBy::Agent, signing_in(&job)).await.expect_err("not allowed yet");
    let item = asks(&rig, &job).await.remove(0);

    pressed(&rig, &job, &item.id, 1).await.expect("refused");
    assert!(asks(&rig, &job).await.is_empty());
    eventually(|| async { rig.stand_in.process(0).sent.lock().unwrap().iter().any(|told| told.contains("refused the commands staging's")) })
        .await;
    assert!(pressed(&rig, &job, &item.id, 0).await.is_err(), "a second answer finds it settled");

    Arc::clone(&rig.fleet).send_request(None, RequestBy::Agent, signing_in(&job)).await.expect_err("still not allowed");
    assert_eq!(asks(&rig, &job).await.len(), 1, "asked again");
    assert!(held.ran.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_send_from_no_job_is_refused_and_asks_nothing() {
    let (rig, held) = rig_holding();
    keep_staging(&rig, "http://127.0.0.1:9", COMMAND).await;
    let mut send = signing_in(&SessionId::carried("none"));
    send.session_id = None;
    send.repository = Some(rig.root.clone());
    let refusal = Arc::clone(&rig.fleet).send_request(None, RequestBy::Owner, send).await.expect_err("not allowed");
    let (code, words) = refused_code(refusal);
    assert_eq!(code, "fleet.request_commands_unallowed");
    assert!(words.contains("A send from a Job asks him"), "{words}");
    assert!(held.ran.lock().unwrap().is_empty());
}

#[tokio::test]
async fn an_agent_reads_that_a_secret_runs_a_command_and_never_the_command() {
    let (rig, _) = rig_holding();
    keep_staging(&rig, "http://127.0.0.1:9", COMMAND).await;
    let password = |reader| {
        let rig = &rig;
        async move {
            let read = rig.fleet.get_requests(None, reader, Some(rig.root.clone()), None).await.expect("read");
            read.environments[0].item.variables.iter().find(|one| matches!(one, VariableRead::Command { .. })).cloned()
        }
    };
    assert_eq!(
        password(RequestBy::Owner).await,
        Some(VariableRead::Command { name: "password".into(), command: Some(SecretCommand::Shell(COMMAND.into())) })
    );
    let agents = password(RequestBy::Agent).await;
    assert_eq!(agents, Some(VariableRead::Command { name: "password".into(), command: None }));
    assert!(!ipc::encode(&agents).unwrap().contains(COMMAND));
}
