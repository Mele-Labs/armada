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

use crate::session_host::{rig_fitted, Rig};
use fleet::requesting::{sent, Bounds, Filling, Unsent};
use crate::session_host::eventually;

pub const TOKEN: &str = "t0ken-0f-the-0wner-1234";

/// The Keychain, in memory: a value by account. What every fixture's Fleet holds. `refusing`
/// makes every keep and forget fail, as a locked Keychain does.
#[derive(Default)]
pub struct Held {
    pub values: Mutex<BTreeMap<String, String>>,
    pub refusing: std::sync::atomic::AtomicBool,
    /// Each command a command secret ran, in order: each prints [`RAN`].
    pub ran: Mutex<Vec<String>>,
}

/// What every command a command secret runs prints here.
pub const RAN: &str = "pa55-printed-by-the-command";

pub fn account(variable: &SecretVariable) -> String {
    format!("{}/{}/{}", variable.repository, variable.environment, variable.name)
}

impl Held {
    pub fn refused(&self) -> Result<(), SecretError> {
        match self.refusing.load(std::sync::atomic::Ordering::SeqCst) {
            true => Err(SecretError::Unkept(String::from("the keychain is locked"))),
            false => Ok(()),
        }
    }

    /// Every account holding a value.
    pub fn accounts(&self) -> Vec<String> {
        self.values.lock().unwrap().keys().cloned().collect()
    }
}

impl RequestSecrets for Held {
    fn read(&self, variable: &SecretVariable) -> Result<Option<Secret<String>>, SecretError> {
        Ok(self.values.lock().unwrap().get(&account(variable)).map(|value| Secret::new(value.clone())))
    }

    fn is_kept(&self, variable: &SecretVariable) -> Result<bool, SecretError> {
        Ok(self.values.lock().unwrap().contains_key(&account(variable)))
    }

    fn keep(&self, variable: &SecretVariable, value: Secret<String>) -> Result<(), SecretError> {
        self.refused()?;
        self.values.lock().unwrap().insert(account(variable), value.expose().clone());
        Ok(())
    }

    fn forget(&self, variable: &SecretVariable) -> Result<(), SecretError> {
        self.refused()?;
        self.values.lock().unwrap().remove(&account(variable));
        Ok(())
    }

    fn run(&self, run: SecretRun<'_>) -> Result<Secret<String>, SecretError> {
        let line = match run {
            SecretRun::Command(line) => line.to_string(),
            SecretRun::Reference(reference) => format!("op read {reference}"),
        };
        self.ran.lock().unwrap().push(line);
        Ok(Secret::new(RAN.to_string()))
    }
}

/// `connections` requests answered with the `Authorization` each carried, echoed.
pub fn echoing(connections: usize) -> (String, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let handle = std::thread::spawn(move || {
        for _ in 0..connections {
            let (mut stream, _) = listener.accept().unwrap();
            let (mut bytes, mut chunk) = (Vec::new(), [0u8; 1024]);
            while !bytes.windows(4).any(|four| four == b"\r\n\r\n") {
                let n = stream.read(&mut chunk).unwrap();
                if n == 0 {
                    break;
                }
                bytes.extend_from_slice(&chunk[..n]);
            }
            let head = String::from_utf8_lossy(&bytes).into_owned();
            let said = head
                .lines()
                .find_map(|line| {
                    let (name, value) = line.split_once(": ")?;
                    name.eq_ignore_ascii_case("authorization").then_some(value)
                })
                .unwrap_or("")
                .to_string();
            let body = format!("you sent {said}");
            let answer = format!(
                "HTTP/1.1 200 OK\r\nSet-Cookie: echo={said}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(answer.as_bytes()).unwrap();
        }
    });
    (url, handle)
}

/// A rig whose person keeps `staging` for its repository: `token` secret, `base` plain at `base`.
pub async fn rig_keeping(base: &str) -> Rig {
    let rig = rig_fitted(|_| {});
    let environment = RequestEnvironmentWrite {
        name: "staging".to_string(),
        variables: vec![
            VariableWrite::Plain { name: "base".to_string(), value: base.to_string() },
            VariableWrite::Secret { name: "token".to_string(), value: Some(TOKEN.to_string()) },
        ],
        ..Default::default()
    };
    let save = SaveRequestEnvironment { repository: Some(rig.root.clone()), session_id: None, environment };
    rig.fleet.save_request_environment(None, save).await.expect("kept");
    rig
}

pub fn own(method: &str, url: &str, session: Option<&SessionId>) -> SendRequest {
    SendRequest {
        session_id: session.cloned(),
        repository: None,
        request: RequestToSend::Own { method: method.to_string(), url: url.to_string(), collection: None },
        environment: None,
        headers: Vec::new(),
        body: None,
        body_file: None,
        body_inline: true,
        pick: None,
    }
}

/// The agent's or the owner's send to `{{base}}/v1/me` with the token, from `session`.
pub fn with_the_token(session: Option<&SessionId>) -> SendRequest {
    let mut send = own("get", "{{base}}/v1/me", session);
    send.environment = Some("staging".to_string());
    send.headers = vec![RequestHeader { name: "Authorization".to_string(), value: "Bearer {{token}}".to_string() }];
    send
}

// The fill, as a function of values.

/// A server that keeps what it was sent and answers 200 with no body.
#[derive(Default)]
pub struct Kept(pub Mutex<Vec<(String, Vec<(String, String)>, Option<String>)>>);

impl RequestSender for Kept {
    fn send(&self, request: Outgoing, _most: usize) -> Result<Incoming, RequestFailure> {
        self.0.lock().unwrap().push((request.url, request.headers, request.body));
        Ok(Incoming { status: 200, headers: Vec::new(), body: Vec::new(), truncated: false })
    }
}

pub fn header(name: &str, value: &str) -> RequestHeader {
    RequestHeader { name: name.to_string(), value: value.to_string() }
}

pub fn filling() -> Filling {
    Filling {
        repository: Some("acme--shop".to_string()),
        collections: vec![RequestCollection {
            id: "users".to_string(),
            name: "Users".to_string(),
            headers: vec![header("Accept", "application/json"), header("X-Team", "shop")],
            requests: vec![SavedRequest {
                id: "me".to_string(),
                name: "Me".to_string(),
                method: "post".to_string(),
                url: "{{base}}/v1/me".to_string(),
                headers: vec![header("x-team", "web")],
                body: Some("{\"who\":\"{{who}}\"}".to_string()),
            }],
        }],
        environments: vec![RequestEnvironment {
            name: "staging".to_string(),
            variables: vec![
                RequestVariable::Plain { name: "base".to_string(), value: "https://staging.example.test".to_string() },
                RequestVariable::Secret { name: "short".to_string() },
                RequestVariable::Secret { name: "token".to_string() },
            ],
            ..Default::default()
        }],
        ..Default::default()
    }
}

pub fn keychain() -> Held {
    let held = Held::default();
    for (name, value) in [("token", TOKEN), ("short", "abc")] {
        let variable = SecretVariable { repository: "acme--shop".into(), environment: "staging".into(), name: name.into() };
        held.keep(&variable, Secret::new(value.to_string())).unwrap();
    }
    held
}

pub fn saved(collection: &str, request: &str) -> SendRequest {
    SendRequest {
        session_id: None,
        repository: None,
        request: RequestToSend::Saved(SavedRequestNamed { collection: collection.to_string(), request: request.to_string() }),
        environment: Some("staging".to_string()),
        headers: Vec::new(),
        body: None,
        body_file: None,
        body_inline: true,
        pick: None,
    }
}

// The whole body, saved.

/// A server answering `body` as `content-type`, cut at the bound it is given as the shipped
/// sender cuts.
pub struct Answering(pub String, pub &'static str);

impl RequestSender for Answering {
    fn send(&self, _request: Outgoing, most: usize) -> Result<Incoming, RequestFailure> {
        let mut body = self.0.clone().into_bytes();
        let truncated = body.len() > most;
        body.truncate(most);
        Ok(Incoming { status: 200, headers: vec![("Content-Type".to_string(), self.1.to_string())], body, truncated })
    }
}

/// The send that fills `{{token}}`, so its value is one to hide.
pub fn with_a_secret() -> SendRequest {
    let mut send = own("GET", "{{base}}/v1/products", None);
    send.environment = Some("staging".to_string());
    send.headers = vec![header("Authorization", "Bearer {{token}}")];
    send
}

pub fn agent_send(server: &Answering, send: SendRequest) -> fleet::requesting::Sent {
    sent(server, &keychain(), RequestBy::Agent, &send, &filling(), &Bounds::shipped()).expect("sent")
}
