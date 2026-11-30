//! Requests: an HTTP request the owner or a Job's agent sends to an address, collections of
//! saved requests, and environments of variables a request's `{{name}}` is filled from.
//! `docs/practices/protocol.md`, *Requests*.
//!
//! **No answer carries a secret's value**: [`VariableRead`] has no field for one, and a
//! [`RequestsFile`] refuses one. A secret's value crosses the wire once, Bridge to Fleet, in
//! [`VariableWrite`], whose `Debug` never prints it. Fleet keeps it in the Keychain.
//!
//! **The file is the same at either place**: the person's own at the repository's place, and the
//! repository's committed `.armada/requests.toml`.

use serde::{Deserialize, Serialize};

use crate::run_memory::RunPlace;
use crate::sessions::SessionId;

/// The requests file's version this Fleet reads and writes.
pub const REQUESTS_VERSION: u32 = 1;

/// What starts the name of an environment Fleet offers for a server the Job is running. A saved
/// environment's name may not start with it, so the two never collide.
pub const SERVER_ENVIRONMENT_PREFIX: &str = "server:";

/// The one variable a server's environment holds: the address it serves on.
pub const SERVER_BASE_VARIABLE: &str = "base";

fn current() -> u32 {
    REQUESTS_VERSION
}

/// One header, as sent or as answered. A list rather than a map: a name may come more than once.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequestHeader {
    pub name: String,
    pub value: String,
}

/// `send_request`. `POST /requests/send`. Every `{{name}}` in the address, the headers and the
/// body is filled in Fleet from `environment`, secrets included.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "SendAsWritten", into = "SendAsWritten")]
pub struct SendRequest {
    /// The Job the request is sent from. Read only where the connection places none, as
    /// `waiting_for`'s is. Absent from Bridge: nothing is written in a thread.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
    /// A root `list_repositories` names, whose collections and environments are read. Absent,
    /// the Job's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repository: Option<String>,
    pub request: RequestToSend,
    /// A saved environment's name, or a server's: `server:<name>`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub environment: Option<String>,
    /// Sent over the saved request's own or the collection's: a name given here wins.
    pub headers: Vec<RequestHeader>,
    /// Sent in place of the saved request's own, where given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
    /// A file under the Job's scratch folder or slot that Fleet reads as the body. Not with `body`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body_file: Option<String>,
    /// Whether the answer carries the body's text. `false`: only the status, the headers and where
    /// the body was saved come back.
    #[serde(default = "inline", skip_serializing_if = "is_inline")]
    pub body_inline: bool,
    /// A JSONPath applied to the saved body, answered in place of the body: only what it picks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pick: Option<String>,
}

fn inline() -> bool {
    true
}

fn is_inline(inline: &bool) -> bool {
    *inline
}

/// What a send sends: a request saved in a collection, or its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RequestToSend {
    Saved(SavedRequestNamed),
    Own {
        /// `GET`, `POST`, `PUT`, `PATCH`, `DELETE`, `HEAD` or `OPTIONS`, in any case.
        method: String,
        /// An `http` or `https` address once filled.
        url: String,
        /// A collection's id or name, whose headers go under the request's own.
        collection: Option<String>,
    },
}

/// A saved request, by its collection's id or name and its own id or name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavedRequestNamed {
    pub collection: String,
    pub request: String,
}

/// A send as spelled: `saved`, or `method` and `url` with an optional `collection`, flat.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SendAsWritten {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    session_id: Option<SessionId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    repository: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    saved: Option<SavedRequestNamed>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    method: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    collection: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    environment: Option<String>,
    #[serde(default)]
    headers: Vec<RequestHeader>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    body: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    body_file: Option<String>,
    #[serde(default = "inline", skip_serializing_if = "is_inline")]
    body_inline: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pick: Option<String>,
}

impl TryFrom<SendAsWritten> for SendRequest {
    type Error = &'static str;

    fn try_from(written: SendAsWritten) -> Result<SendRequest, &'static str> {
        let request = match (written.saved, written.method, written.url, written.collection) {
            (Some(saved), None, None, None) => RequestToSend::Saved(saved),
            (Some(_), _, _, _) => {
                return Err("`saved` names the request whole: leave out `method`, `url` and \
                            `collection`")
            }
            (None, Some(method), Some(url), collection) => {
                RequestToSend::Own { method, url, collection }
            }
            (None, _, _, _) => {
                return Err("name a saved request with `saved`, or give `method` and `url`")
            }
        };
        if written.body.is_some() && written.body_file.is_some() {
            return Err("`body` and `body_file` both give the body: leave one out");
        }
        Ok(SendRequest {
            session_id: written.session_id,
            repository: written.repository,
            request,
            environment: written.environment,
            headers: written.headers,
            body: written.body,
            body_file: written.body_file,
            body_inline: written.body_inline,
            pick: written.pick,
        })
    }
}

impl From<SendRequest> for SendAsWritten {
    fn from(send: SendRequest) -> SendAsWritten {
        let (saved, method, url, collection) = match send.request {
            RequestToSend::Saved(saved) => (Some(saved), None, None, None),
            RequestToSend::Own { method, url, collection } => {
                (None, Some(method), Some(url), collection)
            }
        };
        SendAsWritten {
            session_id: send.session_id,
            repository: send.repository,
            saved,
            method,
            url,
            collection,
            environment: send.environment,
            headers: send.headers,
            body: send.body,
            body_file: send.body_file,
            body_inline: send.body_inline,
            pick: send.pick,
        }
    }
}

/// What `path`, a JSONPath, picks out of `json`, as JSON text: the one value it names, or an
/// array of them where it names more than one or none. An `Err` says why nothing was picked, and
/// never quotes `json`.
pub fn pick(json: &str, path: &str) -> Result<String, String> {
    let path = serde_json_path::JsonPath::parse(path).map_err(|why| format!("`pick` is not a JSONPath: {why}"))?;
    let value: serde_json::Value = serde_json::from_str(json)
        .map_err(|why| format!("the body is not JSON that `pick` can read ({}:{})", why.line(), why.column()))?;
    let found = path.query(&value);
    if found.is_empty() {
        return Err("`pick` matched nothing in the body".to_string());
    }
    let picked = match found.exactly_one() {
        Ok(one) => one.clone(),
        Err(_) => serde_json::Value::Array(found.all().into_iter().cloned().collect()),
    };
    serde_json::to_string(&picked).map_err(|why| why.to_string())
}

/// `send_request`'s answer, 200 whether or not anything answered: a request that could not be
/// made carries `error` and no `status`. **A secret is `{{name}}` in every field**, never its
/// value.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequestSent {
    /// The address as sent, filled.
    pub url: String,
    /// Absent where nothing answered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<u16>,
    /// From the request leaving to the answer's body read, or to the failure.
    pub ms: u64,
    /// The answer's headers. **No `set-cookie` through the agent's door.**
    #[serde(default)]
    pub headers: Vec<RequestHeader>,
    /// The answer's body as text, its start where it was cut.
    #[serde(default)]
    pub body: String,
    /// Whether `body` was cut to fit.
    #[serde(default)]
    pub truncated: bool,
    /// Why nothing answered: refused, timed out, a name that did not resolve.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// Fleet's word on the answer: each `{{name}}` that was sent unfilled, by name, a body that
    /// was not saved, and a run of a saved request that was not kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Where an agent's send saved the whole body. Absent on the owner's send and where the write
    /// failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub saved: Option<RequestBodySaved>,
}

/// An answer's whole body, secrets as `{{name}}`, in a file under the Job's scratch folder, which
/// goes when the Job ends.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequestBodySaved {
    /// The file's absolute path.
    pub path: String,
    /// The bytes written.
    pub bytes: u64,
    /// Whether the body ran past the file's own cap, so the file holds its start.
    #[serde(default)]
    pub truncated: bool,
}

/// A request kept in a collection. `id` is unique within its collection.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavedRequest {
    pub id: String,
    pub name: String,
    pub method: String,
    /// May hold `{{name}}`s, filled from the environment a send names.
    pub url: String,
    #[serde(default)]
    pub headers: Vec<RequestHeader>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
}

/// A folder of saved requests. Its `headers` go with every request in it, under the request's
/// own: a name the request carries is the request's.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RequestCollection {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub headers: Vec<RequestHeader>,
    #[serde(default)]
    pub requests: Vec<SavedRequest>,
}

/// A variable as a file keeps it. **A secret is its name alone**: its value is in the Keychain,
/// so a file that would be committed or packaged never holds it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "VariableAsWritten", into = "VariableAsWritten")]
pub enum RequestVariable {
    Plain { name: String, value: String },
    Secret { name: String },
    /// A secret Fleet reads by running `command` at the moment of use, and never keeps.
    Command { name: String, command: SecretCommand },
}

impl RequestVariable {
    pub fn name(&self) -> &str {
        match self {
            RequestVariable::Plain { name, .. }
            | RequestVariable::Secret { name }
            | RequestVariable::Command { name, .. } => name,
        }
    }
}

/// What Fleet runs to read a command secret's value: the printed line is the value. **Runs only
/// once the person has allowed the environment's commands**, and again after one of them changes.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SecretCommand {
    /// A command line, run in the person's login shell. Spelled `command`.
    Shell(String),
    /// A 1Password `op://` reference, read with its own reader. Spelled `op`.
    Op(String),
}

impl SecretCommand {
    /// What Fleet runs, as the person is shown it when asked to allow it.
    pub fn shown(&self) -> String {
        match self {
            SecretCommand::Shell(command) => command.clone(),
            SecretCommand::Op(reference) => format!("op read {reference}"),
        }
    }
}

/// A variable as a file spells it: `{ name, value }`, `{ name, secret = true }`, or a command
/// secret `{ name, secret = true, command = "…" }` or `{ name, secret = true, op = "op://…" }`.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct VariableAsWritten {
    name: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    secret: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    value: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    command: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    op: Option<String>,
}

impl VariableAsWritten {
    fn plain(name: String, value: Option<String>, secret: bool) -> VariableAsWritten {
        VariableAsWritten { name, secret, value, command: None, op: None }
    }

    fn command(name: String, command: SecretCommand) -> VariableAsWritten {
        let (shell, op) = match command {
            SecretCommand::Shell(command) => (Some(command), None),
            SecretCommand::Op(reference) => (None, Some(reference)),
        };
        VariableAsWritten { name, secret: true, value: None, command: shell, op }
    }

    /// The command it names, where it names one: never with a `value`, and one of `command` and `op`.
    fn secret_command(&self) -> Result<Option<SecretCommand>, String> {
        let name = &self.name;
        match (&self.command, &self.op) {
            (None, None) => Ok(None),
            (Some(_), Some(_)) => Err(format!("`{name}` names both `command` and `op`: keep one")),
            _ if !self.secret => Err(format!("`{name}` runs a command, so it is `secret = true`")),
            _ if self.value.is_some() => Err(format!("`{name}` runs a command, so it has no `value`")),
            (Some(command), None) if command.trim().is_empty() => Err(format!("`{name}`'s command is blank")),
            (Some(command), None) => Ok(Some(SecretCommand::Shell(command.clone()))),
            (None, Some(reference)) if !reference.starts_with("op://") => {
                Err(format!("`{name}`'s `op` is an `op://` reference"))
            }
            (None, Some(reference)) => Ok(Some(SecretCommand::Op(reference.clone()))),
        }
    }
}

impl TryFrom<VariableAsWritten> for RequestVariable {
    type Error = String;

    fn try_from(written: VariableAsWritten) -> Result<RequestVariable, String> {
        if let Some(command) = written.secret_command()? {
            return Ok(RequestVariable::Command { name: written.name, command });
        }
        let name = written.name;
        match (written.secret, written.value) {
            (false, Some(value)) => Ok(RequestVariable::Plain { name, value }),
            (true, None) => Ok(RequestVariable::Secret { name }),
            // The words name the variable and never repeat what it held.
            (true, Some(_)) => Err(format!(
                "`{name}` is secret, so the file keeps its name and never its value; its value \
                 is kept in the Keychain"
            )),
            (false, None) => Err(format!(
                "`{name}` has no value: give it one, or mark it `secret = true`"
            )),
        }
    }
}

impl From<RequestVariable> for VariableAsWritten {
    fn from(variable: RequestVariable) -> VariableAsWritten {
        match variable {
            RequestVariable::Plain { name, value } => VariableAsWritten::plain(name, Some(value), false),
            RequestVariable::Secret { name } => VariableAsWritten::plain(name, None, true),
            RequestVariable::Command { name, command } => VariableAsWritten::command(name, command),
        }
    }
}

/// A web address a round's cases open, and how Set up reads the version it runs.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnvironmentSite {
    pub name: String,
    /// An `http` or `https` address. May hold `{{name}}`s.
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<VersionCheck>,
}

/// How the version a site runs is read: an address answering it, or a command printing it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum VersionCheck {
    /// `{ url, pick? }`: `pick` is a JSONPath into the answer, absent where the body is the version.
    Url {
        url: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pick: Option<String>,
    },
    /// `{ command }`: the line it prints is the version.
    Command { command: String },
}

/// A test account a round signs in with. **Its password is a secret variable of the same
/// environment, by name**, so a request and a browser case read the one secret.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TestAccount {
    pub name: String,
    pub username: String,
    /// A secret variable's name: a Keychain secret or a command secret.
    pub password: String,
    /// The site it signs in at, by name. Absent, any of the environment's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub site: Option<String>,
    /// A secret variable's name holding its authenticator seed, base32 as an authenticator app is
    /// given it. Fleet makes each code from it. Absent: it signs in with no code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// How Fleet signs it in. **Absent: the person signs it in once**, in its own browser profile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sign_in: Option<SignInMethod>,
}

/// How Fleet signs a test account in. `docs/concepts/requests.md`, *Signing in*.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum SignInMethod {
    /// `{ form }`: the sign-in page's address. Fleet types the username, the password and the
    /// code into the form it shows, and through an SSO provider's own pages after it. A page at
    /// this address later says the session ended.
    Form { form: String },
    /// `{ api, cookie, page? }`: Fleet posts `{ "username", "password" }` as JSON to `api` and puts
    /// the cookie named `cookie` it answers into the profile. `page`, the sign-in page's address,
    /// tells Fleet when the session ended.
    Api {
        api: String,
        cookie: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        page: Option<String>,
    },
}

impl SignInMethod {
    /// The address a page lands on once the session ended, where the method names one.
    pub fn page(&self) -> Option<&str> {
        match self {
            SignInMethod::Form { form } => Some(form),
            SignInMethod::Api { page, .. } => page.as_deref(),
        }
    }
}

/// Where the agent searches logs for evidence: a command that prints them, or a file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum LogSource {
    Command { command: String },
    File { file: String },
}

/// A script or command an agent may run against the environment, **each run asking the person first**.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AllowedCommand {
    pub name: String,
    pub command: String,
}

fn is_false(value: &bool) -> bool {
    !*value
}

/// A named set of variables, as a file keeps it, and what a UAT round reaches through it: by hand
/// `[[environment.site]]`, `[[environment.account]]`, `[environment.log]`, `[[environment.allowed]]`
/// and `production = true`, each absent where it holds nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RequestEnvironment {
    pub name: String,
    /// Marked production: never a round's environment.
    #[serde(default, skip_serializing_if = "is_false")]
    pub production: bool,
    #[serde(default)]
    pub variables: Vec<RequestVariable>,
    #[serde(default, rename = "site", skip_serializing_if = "Vec::is_empty")]
    pub sites: Vec<EnvironmentSite>,
    #[serde(default, rename = "account", skip_serializing_if = "Vec::is_empty")]
    pub accounts: Vec<TestAccount>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub log: Option<LogSource>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allowed: Vec<AllowedCommand>,
}

/// The requests file whole, at either place. By hand it reads `[[collection]]`,
/// `[[collection.requests]]` and `[[environment]]`, one table each.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RequestsFile {
    #[serde(default = "current")]
    pub version: u32,
    #[serde(default, rename = "collection")]
    pub collections: Vec<RequestCollection>,
    #[serde(default, rename = "environment")]
    pub environments: Vec<RequestEnvironment>,
}

impl Default for RequestsFile {
    fn default() -> RequestsFile {
        RequestsFile { version: REQUESTS_VERSION, collections: Vec::new(), environments: Vec::new() }
    }
}

/// A variable as Fleet answers it: a plain one's value, whether a secret's is kept, or what a
/// command secret runs. **There is no field for a secret's value.**
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "VariableAsRead", into = "VariableAsRead")]
pub enum VariableRead {
    Plain { name: String, value: String },
    /// `set` says the Keychain holds a value for it.
    Secret { name: String, set: bool },
    /// A secret Fleet reads by running a command. **`command` is absent through the agent's door**,
    /// so an agent never learns what to run to read it.
    Command { name: String, command: Option<SecretCommand> },
}

/// `{ name, secret: false, value }`, `{ name, secret: true, set }`, or a command secret
/// `{ name, secret: true, runs: true, command? | op? }`: serde cannot tag on a bool.
#[derive(Clone, Serialize, Deserialize)]
struct VariableAsRead {
    name: String,
    secret: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    value: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    set: Option<bool>,
    #[serde(default, skip_serializing_if = "is_false")]
    runs: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    command: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    op: Option<String>,
}

impl TryFrom<VariableAsRead> for VariableRead {
    type Error = String;

    fn try_from(read: VariableAsRead) -> Result<VariableRead, String> {
        let name = read.name;
        if read.runs {
            let command = match (read.command, read.op) {
                (Some(command), None) => Some(SecretCommand::Shell(command)),
                (None, Some(reference)) => Some(SecretCommand::Op(reference)),
                (None, None) => None,
                (Some(_), Some(_)) => return Err(format!("`{name}` carries both `command` and `op`")),
            };
            return match (read.secret, read.value, read.set) {
                (true, None, None) => Ok(VariableRead::Command { name, command }),
                _ => Err(format!("`{name}` runs a command, so it is secret and carries no `value` or `set`")),
            };
        }
        match (read.secret, read.value, read.set) {
            (false, Some(value), None) => Ok(VariableRead::Plain { name, value }),
            (true, None, Some(set)) => Ok(VariableRead::Secret { name, set }),
            (false, _, _) => Err(format!("`{name}` is plain, so it carries `value` and no `set`")),
            (true, _, _) => Err(format!("`{name}` is secret, so it carries `set` and no `value`")),
        }
    }
}

impl From<VariableRead> for VariableAsRead {
    fn from(variable: VariableRead) -> VariableAsRead {
        let empty = |name: String, secret: bool| VariableAsRead {
            name,
            secret,
            value: None,
            set: None,
            runs: false,
            command: None,
            op: None,
        };
        match variable {
            VariableRead::Plain { name, value } => VariableAsRead { value: Some(value), ..empty(name, false) },
            VariableRead::Secret { name, set } => VariableAsRead { set: Some(set), ..empty(name, true) },
            VariableRead::Command { name, command } => {
                let (command, op) = match command {
                    Some(SecretCommand::Shell(command)) => (Some(command), None),
                    Some(SecretCommand::Op(reference)) => (None, Some(reference)),
                    None => (None, None),
                };
                VariableAsRead { runs: true, command, op, ..empty(name, true) }
            }
        }
    }
}

/// A named set of variables, as Fleet answers it, with the parts a round reaches through it as the
/// file keeps them. A server's is `server:<name>` and holds [`SERVER_BASE_VARIABLE`] alone.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequestEnvironmentRead {
    pub name: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub production: bool,
    pub variables: Vec<VariableRead>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sites: Vec<EnvironmentSite>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub accounts: Vec<TestAccount>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub log: Option<LogSource>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allowed: Vec<AllowedCommand>,
}

/// Where a collection or environment is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RequestPlace {
    /// The person's own file for the repository, at the repository's place.
    Yours,
    /// The repository's committed `.armada/requests.toml`.
    Repository,
    /// A server the Job is running. Never written.
    Server,
}

/// A collection or environment as Requests lists it: where it is kept, and whether it is the
/// person's own hiding the repository's of the same id or name, which is then not listed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Placed<T> {
    #[serde(flatten)]
    pub item: T,
    pub place: RequestPlace,
    pub hides: bool,
}

/// A file that would not read, and why. **Its items are not listed**, and a save into it is
/// refused, so a file that will not read is never drawn as empty and saved over.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequestsNotRead {
    pub place: RequestPlace,
    pub why: String,
}

/// `get_requests`' answer, and each save's once it has read both files again.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Requests {
    /// A root `list_repositories` names.
    pub repository: String,
    /// Where the person's own file was read: the place chosen for the repository's Armada
    /// configuration, as `get_repository_flight_controls` answers it.
    pub place: RunPlace,
    pub collections: Vec<Placed<RequestCollection>>,
    /// The person's own and the repository's, then one for each server the Job is running.
    pub environments: Vec<Placed<RequestEnvironmentRead>>,
    /// Empty where both files read, an absent file reading as an empty one.
    #[serde(default)]
    pub not_read: Vec<RequestsNotRead>,
}

/// A variable as Bridge writes it. **A secret's `value` goes once, toward Fleet**, which keeps it
/// in the Keychain; a secret written with none keeps the one already kept. A command secret carries
/// its command and never a value.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "VariableAsWritten", into = "VariableWritten")]
pub enum VariableWrite {
    Plain { name: String, value: String },
    Secret { name: String, value: Option<String> },
    Command { name: String, command: SecretCommand },
}

/// Written by hand so a log line or a panic cannot print a value, a plain one's included.
impl std::fmt::Debug for VariableWrite {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (kind, name, value) = match self {
            VariableWrite::Plain { name, .. } => ("Plain", name, Some("[hidden]")),
            VariableWrite::Secret { name, value } => {
                ("Secret", name, value.as_ref().map(|_| "[hidden]"))
            }
            VariableWrite::Command { name, .. } => ("Command", name, None),
        };
        formatter.debug_struct(kind).field("name", name).field("value", &value).finish()
    }
}

/// `{ name, secret, value?, command?, op? }` as Bridge sends it. Spelled with `secret` always, as
/// the read is.
#[derive(Clone, Serialize)]
struct VariableWritten {
    name: String,
    secret: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    value: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    command: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    op: Option<String>,
}

impl TryFrom<VariableAsWritten> for VariableWrite {
    type Error = String;

    fn try_from(written: VariableAsWritten) -> Result<VariableWrite, String> {
        if let Some(command) = written.secret_command()? {
            return Ok(VariableWrite::Command { name: written.name, command });
        }
        let name = written.name;
        match (written.secret, written.value) {
            (false, Some(value)) => Ok(VariableWrite::Plain { name, value }),
            (true, value) => Ok(VariableWrite::Secret { name, value }),
            (false, None) => Err(format!("`{name}` has no value: give it one, or mark it secret")),
        }
    }
}

impl From<VariableWrite> for VariableWritten {
    fn from(variable: VariableWrite) -> VariableWritten {
        match variable {
            VariableWrite::Plain { name, value } => {
                VariableWritten { name, secret: false, value: Some(value), command: None, op: None }
            }
            VariableWrite::Secret { name, value } => {
                VariableWritten { name, secret: true, value, command: None, op: None }
            }
            VariableWrite::Command { name, command } => {
                let VariableAsWritten { command, op, .. } = VariableAsWritten::command(name.clone(), command);
                VariableWritten { name, secret: true, value: None, command, op }
            }
        }
    }
}

/// A named set of variables, as Bridge writes it whole, with the parts a round reaches through it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RequestEnvironmentWrite {
    pub name: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub production: bool,
    #[serde(default)]
    pub variables: Vec<VariableWrite>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sites: Vec<EnvironmentSite>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub accounts: Vec<TestAccount>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub log: Option<LogSource>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allowed: Vec<AllowedCommand>,
}

/// `save_request_collection`: one collection whole, into the person's own file.
/// `POST /requests/collections`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaveRequestCollection {
    /// A root `list_repositories` names. Absent, `session_id`'s repository.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repository: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
    pub collection: RequestCollection,
}

/// `save_request_environment`: one environment whole, into the person's own file. `POST
/// /requests/environments`. **The one body that carries a secret's value**: its `Debug` is
/// [`VariableWrite`]'s, which never prints one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaveRequestEnvironment {
    /// A root `list_repositories` names. Absent, `session_id`'s repository.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repository: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
    pub environment: RequestEnvironmentWrite,
}

/// `delete_request_environment`: the environment `name` out of the person's own file, each
/// secret's Keychain item forgotten first. `POST /requests/environments/delete`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeleteRequestEnvironment {
    /// A root `list_repositories` names. Absent, `session_id`'s repository.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repository: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
    pub name: String,
}

/// A request the agent saves: a [`SavedRequest`] before Fleet gives it an id.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RequestToSave {
    pub name: String,
    pub method: String,
    pub url: String,
    #[serde(default)]
    pub headers: Vec<RequestHeader>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
}

/// `save_request_to_collection`: the agent keeps a request it made in a collection.
/// `POST /requests/collections/request`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaveRequestToCollection {
    /// Read only where the connection places none, as `send_request`'s is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
    /// A collection's id or name. One of that name is made in the person's own where none is.
    pub collection: String,
    pub request: RequestToSave,
}

/// `save_request_to_collection`'s answer: where the request is kept now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequestSaved {
    pub collection_id: String,
    pub request_id: String,
}

/// Who sent a request.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RequestBy {
    /// The owner, from Requests in Bridge.
    Owner,
    /// The Job's agent, through its tool.
    Agent,
}
