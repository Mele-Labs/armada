//! The private keys the Phone Gateway signs with toward the owner's other Macs, one generic-password
//! item each under [`MAC_KEY_SERVICE`], its account the other Mac's id, reached through
//! `/usr/bin/security` for the reasons `request_secrets` gives. A key is written on `security -i`'s
//! standard input, so it is never in a process's arguments.

use std::io::Write;
use std::process::{Command, Stdio};

use adapter_traits::Secret;

pub(crate) const SECURITY: &str = "/usr/bin/security";
/// The service every key is kept under.
pub const MAC_KEY_SERVICE: &str = "armada-mac-key";
/// `security`'s exit when there is no such item.
const NO_SUCH_ITEM: i32 = 44;

/// The keys, in the person's default keychain.
pub struct KeychainMacKeys;

/// One argument on `security -i`'s line, which splits on spaces and reads `"` and `\`.
fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// An account is a Mac's id, which its Gateway minted as hex.
fn plain(account: &str) -> Result<(), String> {
    match !account.is_empty() && account.len() <= 64 && account.bytes().all(|b| b.is_ascii_alphanumeric()) {
        true => Ok(()),
        false => Err(String::from("A Mac's id is letters and digits.")),
    }
}

/// Generic-password items under one service, each named by its account. **Every value is written on
/// `security -i`'s standard input**, so none is ever in a process's arguments. `what` names the item
/// in what a failure says.
pub(crate) struct Keychain {
    service: &'static str,
}

impl Keychain {
    pub(crate) const fn of(service: &'static str) -> Keychain {
        Keychain { service }
    }

    fn security(&self, verb: &str, account: &str, reading: bool) -> Command {
        let mut command = Command::new(SECURITY);
        command.args([verb, "-s", self.service, "-a", account]);
        if reading {
            command.arg("-w");
        }
        command.stdin(Stdio::null());
        command
    }

    pub(crate) fn keep(&self, account: &str, key: Secret<String>, what: &str) -> Result<(), String> {
        let line = format!(
            "add-generic-password -U -s {} -a {} -X {}\n",
            quoted(self.service),
            quoted(account),
            hex(key.expose().as_bytes())
        );
        let mut child = Command::new(SECURITY)
            .arg("-i")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|why| format!("{SECURITY} would not start: {why}"))?;
        if let Some(mut stdin) = child.stdin.take() {
            // A write that fails is found when the key is read back.
            let _ = stdin.write_all(line.as_bytes());
        }
        drop(line);
        child.wait().map_err(|why| format!("{SECURITY} did not finish: {why}"))?;
        // `security -i` can exit 0 on a line that failed, so what was written is read back.
        match self.read(account, what)? {
            Some(read) if read.expose() == key.expose() => Ok(()),
            _ => Err(format!("The Keychain did not keep {what}.")),
        }
    }

    pub(crate) fn read(&self, account: &str, what: &str) -> Result<Option<Secret<String>>, String> {
        let out = self
            .security("find-generic-password", account, true)
            .output()
            .map_err(|why| format!("{SECURITY} would not start: {why}"))?;
        match out.status.code() {
            Some(0) => {
                let text = String::from_utf8(out.stdout).map_err(|_| String::from("The key kept in the Keychain is not text."))?;
                Ok(Some(Secret::new(text.trim_end_matches('\n').to_string())))
            }
            Some(NO_SUCH_ITEM) => Ok(None),
            _ => Err(format!("The Keychain would not read {what}: {}", String::from_utf8_lossy(&out.stderr).trim())),
        }
    }

    pub(crate) fn forget(&self, account: &str, what: &str) -> Result<(), String> {
        let out = self
            .security("delete-generic-password", account, false)
            .output()
            .map_err(|why| format!("{SECURITY} would not start: {why}"))?;
        match out.status.code() {
            Some(0) | Some(NO_SUCH_ITEM) => Ok(()),
            _ => Err(format!("The Keychain would not delete {what}: {}", String::from_utf8_lossy(&out.stderr).trim())),
        }
    }
}

/// Header values for an Armada-managed MCP server, bound to its HTTPS endpoint.
pub struct McpHeaderKeys;

impl McpHeaderKeys {
    pub const HELPER: &str = "mcp-headers";

    const KEYCHAIN: Keychain = Keychain::of("armada-mcp-headers");

    pub fn valid_endpoint(url: &str) -> bool {
        reqwest::Url::parse(url).is_ok_and(|url| {
            url.scheme() == "https" && url.host().is_some() && url.username().is_empty()
                && url.password().is_none() && url.fragment().is_none()
        })
    }

    pub fn keep(name: &str, headers: Secret<String>) -> Result<(), String> {
        Self::KEYCHAIN.keep(name, headers, "the MCP credentials")
    }

    fn read(name: &str) -> Result<Option<Secret<String>>, String> {
        if cfg!(target_os = "macos") {
            Self::KEYCHAIN.read(name, "the MCP credentials")
        } else {
            Ok(None)
        }
    }

    /// Prepare a client helper only when the credential matches this endpoint.
    pub fn command(exe: &str, name: &str, url: &str) -> Result<Option<String>, String> {
        if Self::headers(name, url)?.is_none() {
            return Ok(None);
        }
        let quote = |part: &str| format!("'{}'", part.replace('\'', "'\\''"));
        Ok(Some(format!("{} {} {} {}", quote(exe), Self::HELPER, quote(name), quote(url))))
    }

    fn headers(name: &str, url: &str) -> Result<Option<Secret<String>>, String> {
        let Some(secret) = Self::read(name)? else { return Ok(None) };
        let (endpoint, headers): (String, std::collections::BTreeMap<String, String>) =
            ipc::decode("MCP headers", secret.expose().as_bytes())
                .map_err(|_| String::from("The MCP credentials in Keychain could not be read."))?;
        if endpoint != url {
            return Ok(None);
        }
        ipc::encode(&headers).map(Secret::new).map(Some)
            .map_err(|_| String::from("The MCP credentials could not be prepared."))
    }

    /// The harness captures this output directly as HTTP headers.
    pub fn write_headers(name: &str, url: &str, mut out: impl Write) -> Result<(), String> {
        let headers = Self::headers(name, url)?
            .ok_or_else(|| String::from("No MCP credentials match this server URL."))?;
        out.write_all(headers.expose().as_bytes())
            .map_err(|_| String::from("The MCP credentials could not be sent to the client."))
    }

    pub fn forget(name: &str) -> Result<(), String> {
        if cfg!(target_os = "macos") {
            Self::KEYCHAIN.forget(name, "the MCP credentials")
        } else {
            Ok(())
        }
    }
}

impl KeychainMacKeys {
    const KEYCHAIN: Keychain = Keychain::of(MAC_KEY_SERVICE);

    pub fn keep(&self, account: &str, key: Secret<String>) -> Result<(), String> {
        plain(account)?;
        Self::KEYCHAIN.keep(account, key, &format!("this Mac's key for Mac {account}"))
    }

    pub fn read(&self, account: &str) -> Result<Option<Secret<String>>, String> {
        plain(account)?;
        Self::KEYCHAIN.read(account, &format!("this Mac's key for Mac {account}"))
    }

    pub fn forget(&self, account: &str) -> Result<(), String> {
        plain(account)?;
        Self::KEYCHAIN.forget(account, &format!("this Mac's key for Mac {account}"))
    }
}
