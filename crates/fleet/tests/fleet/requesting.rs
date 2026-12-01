//! Requests' sends through a real Fleet hosting a stand-in agent, against a server on this machine
//! that echoes the `Authorization` it was sent: a secret filled from the person's environment, the
//! row in the Job's thread, the owner's send told to the agent and the agent's not, and the
//! secret's value nowhere a reader looks. Then the fill itself, as a function of values.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use adapter_traits::{
    Incoming, Outgoing, RequestFailure, RequestSecrets, RequestSender, Secret, SecretError, SecretRun, SecretVariable,
};
use api::Requests;
use ipc::{
    RequestBy, RequestCollection, RequestEnvironment, RequestEnvironmentWrite, RequestHeader,
    RequestToSend, RequestVariable, SaveRequestEnvironment, SavedRequest, SavedRequestNamed,
    SendRequest, SessionId, SessionRow, VariableWrite,
};

use fleet_support::session_host::{rig_fitted, Rig};
use fleet::requesting::{sent, Bounds, Filling, Unsent};
use fleet_support::session_host::eventually;
#[allow(unused_imports)]
use fleet_support::requesting::*;


#[tokio::test]
async fn an_owners_send_fills_the_secret_keeps_a_row_and_tells_the_agent_and_none_holds_it() {
    let (url, server) = echoing(1);
    let rig = rig_keeping(&url).await;
    let id = rig.start().await;
    let answer = Arc::clone(&rig.fleet)
        .send_request(None, RequestBy::Owner, with_the_token(Some(&id)))
        .await
        .expect("answered");
    server.join().unwrap();
    assert_eq!(answer.status, Some(200));
    assert_eq!(answer.url, format!("{url}/v1/me"));
    assert_eq!(answer.body, "you sent Bearer {{token}}", "the server was sent the token and the owner reads its name");
    assert!(answer.headers.iter().any(|header| header.name == "set-cookie"), "the owner's answer keeps set-cookie");
    assert!(!ipc::encode(&answer).unwrap().contains(TOKEN));

    eventually(|| async { !rig.stand_in.process(0).sent.lock().unwrap().is_empty() }).await;
    let rows = rig.rows(&id).await;
    let [SessionRow::Requested { by, method, url: sent_to, status, headers, environment, response, .. }] = &rows[..] else {
        panic!("one requested row and no message from Fleet: {rows:?}");
    };
    assert_eq!((*by, method.as_str(), *status), (RequestBy::Owner, "GET", Some(200)));
    assert_eq!(sent_to, &format!("{url}/v1/me"));
    assert_eq!(environment.as_deref(), Some("staging"));
    assert_eq!(headers[0].value, "Bearer {{token}}");
    assert_eq!(response, "you sent Bearer {{token}}");
    assert!(!ipc::encode(&rows).unwrap().contains(TOKEN));

    let told = rig.stand_in.process(0).sent.lock().unwrap().clone();
    assert_eq!(told.len(), 1, "told once: {told:?}");
    assert!(told[0].contains(&format!("Owner sent `GET {url}/v1/me` from Requests.")), "{told:?}");
    assert!(!told[0].contains(TOKEN), "{told:?}");
}

#[tokio::test]
async fn an_agents_send_from_its_connection_keeps_a_row_and_tells_it_nothing() {
    let (url, server) = echoing(1);
    let rig = rig_keeping(&url).await;
    let id = rig.start().await;
    rig.send(&id, "hello").await;
    eventually(|| async { rig.stand_in.process(0).sent.lock().unwrap().len() == 1 }).await;
    let caller = api::Caller::at("127.0.0.1:50999".parse().unwrap());
    let answer = Arc::clone(&rig.fleet)
        .send_request(Some(caller), RequestBy::Agent, with_the_token(None))
        .await
        .expect("answered");
    server.join().unwrap();
    assert_eq!(answer.body, "you sent Bearer {{token}}", "the Job's repository's environment filled it");
    assert!(!answer.headers.iter().any(|header| header.name.eq_ignore_ascii_case("set-cookie")));

    let rows = rig.rows(&id).await;
    let requested: Vec<&SessionRow> = rows.iter().filter(|row| matches!(row, SessionRow::Requested { .. })).collect();
    assert!(matches!(requested[..], [SessionRow::Requested { by: RequestBy::Agent, .. }]), "{rows:?}");
    assert!(!ipc::encode(&rows).unwrap().contains(TOKEN));
    assert_eq!(rig.stand_in.process(0).sent.lock().unwrap().len(), 1, "the agent holds the answer and is told nothing");
}

#[tokio::test]
async fn an_agents_send_saves_its_whole_body_in_the_jobs_scratch_folder_and_the_owners_saves_none() {
    let (url, server) = echoing(2);
    let rig = rig_keeping(&url).await;
    let id = rig.start().await;
    rig.send(&id, "hello").await;
    eventually(|| async { rig.stand_in.process(0).sent.lock().unwrap().len() == 1 }).await;
    let caller = api::Caller::at("127.0.0.1:50999".parse().unwrap());
    let answer = Arc::clone(&rig.fleet)
        .send_request(Some(caller), RequestBy::Agent, with_the_token(None))
        .await
        .expect("answered");
    let saved = answer.saved.clone().expect("the body was saved");
    let scratch = rig.fleet.scratch_of(id.as_str()).join("requests");
    assert!(std::path::Path::new(&saved.path).starts_with(&scratch), "{} is not under {}", saved.path, scratch.display());
    assert!(saved.path.ends_with(".txt"), "the answer named no json: {}", saved.path);
    let file = std::fs::read_to_string(&saved.path).expect("the file reads");
    assert_eq!(file, "you sent Bearer {{token}}");
    assert_eq!(saved.bytes, file.len() as u64);

    let owners = Arc::clone(&rig.fleet)
        .send_request(None, RequestBy::Owner, with_the_token(Some(&id)))
        .await
        .expect("answered");
    server.join().unwrap();
    assert_eq!(owners.saved, None, "the owner's send saves nothing");
    assert_eq!(std::fs::read_dir(&scratch).unwrap().count(), 1, "one file, the agent's");
}

#[tokio::test]
async fn a_send_that_cannot_go_is_refused_and_a_refused_connection_is_an_answer() {
    let rig = rig_keeping("http://127.0.0.1:9").await;
    let mut unknown = with_the_token(None);
    unknown.repository = Some(rig.root.clone());
    unknown.environment = Some("production".to_string());
    for send in [own("TRACE", "http://127.0.0.1:9/", None), own("GET", "file:///etc/hosts", None), unknown] {
        assert!(
            matches!(Arc::clone(&rig.fleet).send_request(None, RequestBy::Owner, send.clone()).await, Err(api::Refusal::Unacceptable(_))),
            "{send:?}"
        );
    }
    let closed = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", closed.local_addr().unwrap());
    drop(closed);
    let answer = Arc::clone(&rig.fleet).send_request(None, RequestBy::Agent, own("GET", &url, None)).await.expect("an answer");
    assert_eq!(answer.status, None);
    assert!(answer.error.as_deref().is_some_and(|why| !why.is_empty()), "{answer:?}");
}

#[test]
fn a_saved_request_goes_as_kept_under_its_collections_headers_and_the_sends_go_over_both() {
    let server = Kept::default();
    let mut send = saved("Users", "me");
    send.headers = vec![header("ACCEPT", "text/plain")];
    let done = sent(&server, &keychain(), RequestBy::Owner, &send, &filling(), &Bounds::shipped()).expect("sent");
    let went = server.0.lock().unwrap().clone();
    let (url, headers, body) = &went[0];
    assert_eq!(url, "https://staging.example.test/v1/me");
    assert_eq!(headers, &vec![("x-team".to_string(), "web".to_string()), ("ACCEPT".to_string(), "text/plain".to_string())]);
    assert_eq!(body.as_deref(), Some("{\"who\":\"{{who}}\"}"), "an unfilled name goes as written");
    assert_eq!(done.answer.note.as_deref(), Some("{{who}} was not filled."));

    let mut replaced = saved("users", "Me");
    replaced.body = Some("{}".to_string());
    sent(&server, &keychain(), RequestBy::Owner, &replaced, &filling(), &Bounds::shipped()).expect("sent");
    assert_eq!(server.0.lock().unwrap()[1].2.as_deref(), Some("{}"), "the send's body replaces the kept one");
}

#[test]
fn an_own_request_takes_its_collections_headers_and_a_short_secret_is_not_hidden() {
    let server = Kept::default();
    let mut send = own("GET", "{{base}}/v1/me?short={{short}}", None);
    send.request = RequestToSend::Own {
        method: "GET".to_string(),
        url: "{{base}}/v1/me?short={{short}}".to_string(),
        collection: Some("users".to_string()),
    };
    send.environment = Some("staging".to_string());
    send.headers = vec![header("Authorization", "Bearer {{ token }}")];
    let done = sent(&server, &keychain(), RequestBy::Agent, &send, &filling(), &Bounds::shipped()).expect("sent");
    let went = server.0.lock().unwrap().clone();
    assert_eq!(went[0].0, "https://staging.example.test/v1/me?short=abc");
    assert!(went[0].1.contains(&("Accept".to_string(), "application/json".to_string())));
    assert!(went[0].1.contains(&("Authorization".to_string(), format!("Bearer {TOKEN}"))));
    assert_eq!(done.answer.url, "https://staging.example.test/v1/me?short=abc", "under six characters, deliberately left");
    let row = ipc::encode(&done.row("r1".into(), ipc::Instant::carried("2026-10-21T09:00:00Z"))).unwrap();
    assert!(row.contains("Bearer {{token}}") && !row.contains(TOKEN), "{row}");
}

#[test]
fn a_refusal_naming_a_filled_address_hides_the_secret() {
    let mut send = own("GET", "{{token}}/v1", None);
    send.environment = Some("staging".to_string());
    let refused = sent(&Kept::default(), &keychain(), RequestBy::Agent, &send, &filling(), &Bounds::shipped()).unwrap_err();
    let Unsent::Refused(why) = refused else { panic!("{refused:?}") };
    assert!(why.contains("{{token}}/v1 is not an http or https address") && !why.contains(TOKEN), "{why}");
    for missing in [saved("users", "nobody"), saved("orders", "me")] {
        assert!(matches!(sent(&Kept::default(), &keychain(), RequestBy::Agent, &missing, &filling(), &Bounds::shipped()), Err(Unsent::Refused(_))));
    }
}

#[test]
fn a_body_past_the_file_cap_is_saved_to_the_cap_and_says_so() {
    let server = Answering("x".repeat(4096), "application/json");
    let bounds = Bounds { file: 1024, ..Bounds::shipped() };
    let folder = fleet::test_support::tmp::TempDir::new();
    let mut done = sent(&server, &keychain(), RequestBy::Agent, &with_a_secret(), &filling(), &bounds).expect("sent");
    done.save_body(folder.path(), "r1");
    let saved = done.answer.saved.clone().expect("saved");
    assert!(saved.path.ends_with("/requests/r1.json"), "{}", saved.path);
    assert_eq!((saved.bytes, saved.truncated), (1024, true));
    assert_eq!(std::fs::read_to_string(&saved.path).unwrap(), "x".repeat(1024));
    assert_eq!(done.answer.note.as_deref(), Some("The body ran past 1024 bytes, and the file holds its first 1024."));
}

#[test]
fn an_owners_send_saves_no_body() {
    let server = Answering("{\"ok\":true}".to_string(), "application/json");
    let folder = fleet::test_support::tmp::TempDir::new();
    let mut done = sent(&server, &keychain(), RequestBy::Owner, &with_a_secret(), &filling(), &Bounds::shipped()).expect("sent");
    done.save_body(folder.path(), "r1");
    assert_eq!(done.answer.saved, None);
    assert!(!folder.path().join("requests").exists(), "nothing was written");
}

#[test]
fn a_secret_straddling_the_inline_cut_is_hidden_in_the_answer_and_the_file() {
    // The token starts ten bytes before the 32 KiB an agent reads inline, and runs past it.
    let body = format!("{}{TOKEN}{}", "a".repeat(32 * 1024 - 10), "b".repeat(100));
    let server = Answering(body, "text/plain");
    let folder = fleet::test_support::tmp::TempDir::new();
    let mut done = sent(&server, &keychain(), RequestBy::Agent, &with_a_secret(), &filling(), &Bounds::shipped()).expect("sent");
    done.save_body(folder.path(), "r1");
    assert!(done.answer.truncated);
    assert!(!done.answer.body.contains(&TOKEN[..10]), "the inline body holds the token's start");
    let saved = done.answer.saved.clone().expect("saved");
    assert!(saved.path.ends_with("/requests/r1.txt"), "{}", saved.path);
    let file = std::fs::read_to_string(&saved.path).unwrap();
    assert!(!file.contains(TOKEN) && file.contains("{{token}}bbb"), "the file hides the token whole");
    assert!(!saved.truncated);
}

#[test]
fn a_body_that_cannot_be_written_is_answered_unsaved_and_says_why() {
    let server = Answering(format!("{{\"owner\":\"{TOKEN}\"}}"), "application/json");
    let folder = fleet::test_support::tmp::TempDir::new();
    // A file where the folder should be, so nothing can be made under it.
    let blocked = folder.path().join("scratch");
    std::fs::write(&blocked, "").unwrap();
    let mut done = sent(&server, &keychain(), RequestBy::Agent, &with_a_secret(), &filling(), &Bounds::shipped()).expect("sent");
    done.save_body(&blocked, "r1");
    assert_eq!(done.answer.status, Some(200), "the send is answered");
    assert_eq!(done.answer.body, "{\"owner\":\"{{token}}\"}");
    assert_eq!(done.answer.saved, None);
    let note = done.answer.note.clone().expect("a note");
    assert!(note.starts_with("The body was not saved: ") && !note.contains(TOKEN), "{note}");
}

#[test]
fn a_send_with_no_inline_body_answers_status_headers_and_the_saved_file_only() {
    let server = Answering(format!("{{\"owner\":\"{TOKEN}\",\"n\":1}}"), "application/json");
    let mut send = with_a_secret();
    send.body_inline = false;
    let folder = fleet::test_support::tmp::TempDir::new();
    let mut done = agent_send(&server, send);
    done.save_body(folder.path(), "r1");
    assert_eq!(done.answer.status, Some(200));
    assert_eq!(done.answer.body, "");
    assert!(!done.answer.truncated);
    assert!(!done.answer.headers.is_empty());
    let saved = done.answer.saved.clone().expect("saved");
    assert_eq!(std::fs::read_to_string(saved.path).unwrap(), "{\"owner\":\"{{token}}\",\"n\":1}");
}

#[test]
fn a_pick_answers_only_the_picked_value_with_secrets_hidden() {
    let server = Answering(format!("{{\"totals\":{{\"sum\":3,\"by\":\"{TOKEN}\"}},\"rows\":[1,2]}}"), "application/json");
    let mut send = with_a_secret();
    send.pick = Some("$.totals".to_string());
    let done = agent_send(&server, send);
    assert_eq!(done.answer.body, "{\"by\":\"{{token}}\",\"sum\":3}");
    let mut several = with_a_secret();
    several.pick = Some("$.rows[*]".to_string());
    assert_eq!(agent_send(&server, several).answer.body, "[1,2]");
}

#[test]
fn a_pick_that_cannot_be_answered_gives_no_body_and_a_note() {
    let json = Answering("{\"a\":1}".to_string(), "application/json");
    for (path, why) in [("$.missing", "matched nothing"), ("$[", "not a JSONPath")] {
        let mut send = with_a_secret();
        send.pick = Some(path.to_string());
        let done = agent_send(&json, send);
        assert_eq!(done.answer.body, "", "{path}");
        assert!(done.answer.note.clone().unwrap().contains(why), "{path}: {:?}", done.answer.note);
    }
    let text = Answering("plain words".to_string(), "text/plain");
    let mut send = with_a_secret();
    send.pick = Some("$.a".to_string());
    let done = agent_send(&text, send);
    assert_eq!(done.answer.body, "");
    assert!(done.answer.note.unwrap().contains("not JSON"));
}
