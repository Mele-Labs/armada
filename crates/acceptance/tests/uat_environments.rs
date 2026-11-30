//! UAT environments' claim (armada-90r5.2): **an environment with a 1Password `op://` secret and a
//! site's version URL is saved and reads back whole; a send naming `{{password}}` is filled from the
//! command, once the person has allowed the environment's commands, and nothing answered holds the
//! value; a production environment is refused as a round's environment.**
//!
//! The command never runs: the secrets are a stand-in that answers the reference it is asked, and
//! keeps what it was asked. Nothing opens a socket, starts a process or touches a Keychain.
//!
//! | Proved | Not proved |
//! |---|---|
//! | The environment's sites, account, version check and `op` secret survive a save and the file's text | That `op read` is run in the person's login shell. `adapters::tests::request_secrets` |
//! | A `{{password}}` is sent as the command's value, and the answer reads `{{password}}` | That the Needs you item is raised. `fleet::tests::requests_commands` |
//! | A command not yet allowed is not run, and the send names the commands to allow | |
//! | A production environment is refused for a round; another is not | That a round calls it. armada-90r5.3 |

use std::collections::BTreeSet;
use std::sync::Mutex;

use adapter_traits::{
    Incoming, Outgoing, RequestFailure, RequestSecrets, RequestSender, Secret, SecretError, SecretRun,
    SecretVariable,
};
use fleet::requesting::{environment_written, parse, round_environment, sent, written, Bounds, Filling, Unsent};
use ipc::{
    EnvironmentSite, RequestBy, RequestEnvironment, RequestEnvironmentWrite, RequestHeader, RequestToSend,
    RequestsFile, SecretCommand, SendRequest, TestAccount, VariableWrite, VersionCheck,
};

const REPOSITORY: &str = "acme--shop";
const ENVIRONMENT: &str = "staging";
const REFERENCE: &str = "op://Staging/tester-a/password";
/// What 1Password holds for the reference: what the server must be sent and the agent never read.
const PASSWORD: &str = "pa55-of-tester-a-9876";

/// The secrets: no Keychain value, and 1Password answering [`REFERENCE`]. Keeps each run it was asked.
#[derive(Default)]
struct OnePassword(Mutex<Vec<String>>);

impl RequestSecrets for OnePassword {
    fn read(&self, _variable: &SecretVariable) -> Result<Option<Secret<String>>, SecretError> {
        Ok(None)
    }

    fn is_kept(&self, _variable: &SecretVariable) -> Result<bool, SecretError> {
        Ok(false)
    }

    fn keep(&self, _variable: &SecretVariable, _value: Secret<String>) -> Result<(), SecretError> {
        panic!("a command secret is never kept")
    }

    fn forget(&self, _variable: &SecretVariable) -> Result<(), SecretError> {
        Ok(())
    }

    fn run(&self, run: SecretRun<'_>) -> Result<Secret<String>, SecretError> {
        let SecretRun::Reference(reference) = run else { panic!("the preset runs a reference") };
        self.0.lock().unwrap().push(reference.to_string());
        match reference == REFERENCE {
            true => Ok(Secret::new(PASSWORD.to_string())),
            false => Err(SecretError::Unkept(format!("{reference} is not in 1Password"))),
        }
    }
}

/// A server that echoes the `Authorization` it was sent.
#[derive(Default)]
struct Echo(Mutex<Vec<Option<String>>>);

impl RequestSender for Echo {
    fn send(&self, request: Outgoing, _most: usize) -> Result<Incoming, RequestFailure> {
        let said = request
            .headers
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case("authorization"))
            .map(|(_, value)| value.clone());
        self.0.lock().unwrap().push(said.clone());
        Ok(Incoming {
            status: 200,
            headers: vec![("content-type".to_string(), "application/json".to_string())],
            body: format!(r#"{{"you_sent":"{}"}}"#, said.unwrap_or_default()).into_bytes(),
            truncated: false,
        })
    }
}

/// Staging as Bridge saves it: one site with a version URL, one test account whose password is
/// the `op://` secret.
fn staging() -> RequestEnvironment {
    let write = RequestEnvironmentWrite {
        name: ENVIRONMENT.to_string(),
        variables: vec![
            VariableWrite::Plain { name: "host".to_string(), value: "staging.shop.test".to_string() },
            VariableWrite::Command { name: "password".to_string(), command: SecretCommand::Op(REFERENCE.to_string()) },
        ],
        sites: vec![EnvironmentSite {
            name: "shop".to_string(),
            url: "https://staging.shop.test".to_string(),
            version: Some(VersionCheck::Url {
                url: "https://staging.shop.test/version".to_string(),
                pick: Some("$.version".to_string()),
            }),
        }],
        accounts: vec![TestAccount {
            name: "tester-a".to_string(),
            username: "tester-a@shop.test".to_string(),
            password: "password".to_string(),
            site: Some("shop".to_string()),
            code: None,
            sign_in: None,
        }],
        ..RequestEnvironmentWrite::default()
    };
    let (environment, changes) = environment_written(write, None);
    assert!(changes.is_empty(), "a command secret asks nothing of the Keychain");
    environment
}

fn production() -> RequestEnvironment {
    RequestEnvironment { name: "production".to_string(), production: true, ..RequestEnvironment::default() }
}

fn filling(allowed: &[&str]) -> Filling {
    Filling {
        repository: Some(REPOSITORY.to_string()),
        environments: vec![staging(), production()],
        commands_allowed: allowed.iter().map(|one| one.to_string()).collect::<BTreeSet<_>>(),
        ..Filling::default()
    }
}

fn sign_in() -> SendRequest {
    SendRequest {
        session_id: None,
        repository: None,
        request: RequestToSend::Own {
            method: "POST".to_string(),
            url: "https://{{host}}/api/session".to_string(),
            collection: None,
        },
        environment: Some(ENVIRONMENT.to_string()),
        headers: vec![RequestHeader { name: "Authorization".to_string(), value: "Basic {{password}}".to_string() }],
        body: None,
        body_file: None,
        body_inline: true,
        pick: None,
    }
}

#[test]
fn an_environment_with_an_op_secret_and_a_version_url_is_saved_and_reads_back() {
    let file = RequestsFile { environments: vec![staging()], ..RequestsFile::default() };
    let text = written(&file).expect("written");
    assert!(text.contains(&format!("op = \"{REFERENCE}\"")), "the reference is kept by name: {text}");
    assert!(text.contains("https://staging.shop.test/version"), "the version URL is kept: {text}");
    assert!(!text.contains(PASSWORD), "{text}");
    let read = parse(&text).expect("the file reads");
    assert_eq!(read, file, "every part reads back as saved");
}

#[test]
fn a_secret_from_a_command_fills_in_and_nothing_answered_holds_it() {
    let (server, secrets) = (Echo::default(), OnePassword::default());
    let done = sent(&server, &secrets, RequestBy::Agent, &sign_in(), &filling(&[ENVIRONMENT]), &Bounds::shipped())
        .expect("sent");
    assert_eq!(*secrets.0.lock().unwrap(), vec![REFERENCE.to_string()], "1Password was asked once");
    assert_eq!(*server.0.lock().unwrap(), vec![Some(format!("Basic {PASSWORD}"))]);
    let answer = ipc::encode(&done.answer).expect("encodes");
    assert!(!answer.contains(PASSWORD), "the answer holds the password: {answer}");
    assert!(answer.contains("Basic {{password}}"), "the echo reads the name: {answer}");
}

#[test]
fn a_command_not_allowed_is_not_run_and_the_send_names_it() {
    let (server, secrets) = (Echo::default(), OnePassword::default());
    let refused = sent(&server, &secrets, RequestBy::Agent, &sign_in(), &filling(&[]), &Bounds::shipped())
        .err()
        .expect("refused");
    assert_eq!(
        refused,
        Unsent::Unallowed { environment: ENVIRONMENT.to_string(), commands: vec![format!("op read {REFERENCE}")] }
    );
    assert!(secrets.0.lock().unwrap().is_empty(), "nothing ran");
    assert!(server.0.lock().unwrap().is_empty(), "nothing was sent");
}

#[test]
fn a_production_environment_is_refused_as_a_rounds_environment() {
    let environments = filling(&[]).environments;
    let why = round_environment(&environments, "production").err().expect("refused");
    assert!(why.contains("production"), "{why}");
    assert_eq!(round_environment(&environments, ENVIRONMENT).map(|one| one.name.as_str()), Ok(ENVIRONMENT));
}
