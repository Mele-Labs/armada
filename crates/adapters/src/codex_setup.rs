//! Codex installed and signed in from Bridge's press. **The one file that knows how Codex is
//! installed, how it signs in, and how it reaches a proxy**, so Fleet runs what this names and
//! spells none of it.
//!
//! Two ways in. The account: `codex login` opens the browser, and `codex login status` exits 0 once
//! it is signed in, which is read in place of Codex's own auth file so its layout is not ours to
//! follow. A proxy: an address and a key, the key kept in the Keychain under
//! [`CODEX_PROXY_SERVICE`] and handed to each turn's `codex exec` on its environment, never on an
//! argument, so `ps` and the keeper's argv never hold it.

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use adapter_traits::Secret;
use serde::Deserialize;

use crate::codex_turns::{toml_string, CODEX_ON_PATH};
use crate::mac_keys::Keychain;

/// Codex's own account, as a person knows it.
pub const CODEX_ACCOUNT_NAME: &str = "ChatGPT";

/// The proxy Codex may sign in through, as a person knows it.
pub const CODEX_PROXY_NAME: &str = "LiteLLM";

/// The glyph the proxy is drawn as: a train, as the proxy's own mark is, with no emoji.
pub const CODEX_PROXY_ICON: &str = "train-front";

/// The provider id the proxy is configured under, in `model_provider` and `model_providers.<id>`.
const PROVIDER: &str = "litellm";

/// What Codex reads the proxy's key from. **Not `ARMADA_`**: `render_codex` copies those into the
/// door's configuration, which is an argument.
pub const CODEX_PROXY_KEY_ENV: &str = "LITELLM_API_KEY";

/// The Keychain service the proxy's address and key are kept under, one item each.
pub const CODEX_PROXY_SERVICE: &str = "armada-codex-proxy";
const URL_ACCOUNT: &str = "url";
const KEY_ACCOUNT: &str = "key";

/// The Homebrew name, the npm package, and the install script the upstream README gives.
pub(crate) const BREW_CASK: &str = "codex";
const NPM_PACKAGE: &str = "@openai/codex";
const INSTALL_SCRIPT: &str = "curl -fsSL https://chatgpt.com/codex/install.sh | sh";

/// Where Homebrew installs itself, looked at before the `PATH`, which an app's often lacks.
pub const BREW_PLACES: &[&str] = &["/opt/homebrew/bin/brew", "/usr/local/bin/brew"];

/// What installs Codex on this Mac: the first found of Homebrew, npm, then the install script.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CodexInstaller {
    /// `brew` at this path.
    Homebrew(String),
    /// `npm` at this path.
    Npm(String),
    /// The install script, fetched with `curl` at this path.
    Script(String),
}

impl CodexInstaller {
    /// The first installer on this Mac: Homebrew at one of `brew_places` or on `path`, then npm on
    /// `path`, then `curl` on `path` for the script. `None` where there is none of them.
    pub fn found_in(path: &str, brew_places: &[&str]) -> Option<CodexInstaller> {
        let brew = brew_places.iter().map(|at| at.to_string()).find(|at| executable(Path::new(at))).or_else(|| on_path(path, "brew"));
        if let Some(brew) = brew {
            return Some(CodexInstaller::Homebrew(brew));
        }
        if let Some(npm) = on_path(path, "npm") {
            return Some(CodexInstaller::Npm(npm));
        }
        on_path(path, "curl").map(CodexInstaller::Script)
    }

    /// What a person calls it.
    pub fn name(&self) -> &'static str {
        match self {
            CodexInstaller::Homebrew(_) => "Homebrew",
            CodexInstaller::Npm(_) => "npm",
            CodexInstaller::Script(_) => "Codex's install script",
        }
    }

    /// The program and its arguments. The script runs in `/bin/sh` with `curl` found where it was.
    pub fn command(&self) -> (String, Vec<String>) {
        match self {
            CodexInstaller::Homebrew(brew) => (brew.clone(), vec!["install".into(), "--cask".into(), BREW_CASK.into()]),
            CodexInstaller::Npm(npm) => (npm.clone(), vec!["install".into(), "-g".into(), NPM_PACKAGE.into()]),
            CodexInstaller::Script(curl) => {
                let script = INSTALL_SCRIPT.replacen("curl", &shell_quoted(curl), 1);
                (String::from("/bin/sh"), vec!["-c".into(), script])
            }
        }
    }
}

/// Why nothing can install Codex here, as a person reads it.
pub fn no_codex_installer() -> String {
    String::from("This Mac has no Homebrew, npm or curl, so Codex cannot be installed from here.")
}

/// How long `codex --version` has to answer before what answered is not taken for Codex.
const VERSION_WITHIN: Duration = Duration::from_secs(5);

/// The Codex CLI on `path`, where it is installed: the first `codex` there that exits 0 on
/// `--version`. **A file named `codex` is not enough**: a terminal's shim for a Codex that is not
/// installed has that name, and exits 1.
pub fn codex_on(path: &str) -> Option<String> {
    codex_on_within(path, VERSION_WITHIN)
}

fn codex_on_within(path: &str, within: Duration) -> Option<String> {
    path.split(':')
        .filter(|dir| !dir.is_empty())
        .map(|dir| Path::new(dir).join(CODEX_ON_PATH))
        .filter(|at| executable(at))
        .map(|at| at.to_string_lossy().to_string())
        .find(|at| answers_version(at, within))
}

/// Whether the program at `at` exits 0 on `--version` within `within`. One that has not answered
/// by then is killed.
fn answers_version(at: &str, within: Duration) -> bool {
    let Ok(mut child) = Command::new(at)
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return false;
    };
    let ends = Instant::now() + within;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) if Instant::now() < ends => std::thread::sleep(Duration::from_millis(10)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return false;
            }
        }
    }
}

/// `codex login`: the account's sign-in, which opens the browser and exits once it is done.
pub fn codex_sign_in_args() -> &'static [&'static str] {
    &["login"]
}

/// `codex login status`: exits 0 where it is signed in, and not where it is not.
pub fn codex_signed_in_args() -> &'static [&'static str] {
    &["login", "status"]
}

fn on_path(path: &str, name: &str) -> Option<String> {
    path.split(':')
        .filter(|dir| !dir.is_empty())
        .map(|dir| Path::new(dir).join(name))
        .find(|at| executable(at))
        .map(|at| at.to_string_lossy().to_string())
}

fn executable(at: &Path) -> bool {
    at.metadata().is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
}

fn shell_quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

/// A proxy Codex runs through, at its root address: `/v1` is added where Codex and the model list
/// are pointed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodexProxy {
    root: String,
}

impl CodexProxy {
    /// The proxy at `url`, `http` or `https`, with or without its `/v1`.
    pub fn at(url: &str) -> Result<CodexProxy, String> {
        let url = url.trim();
        let host = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"));
        let plain = !url.chars().any(|c| c.is_whitespace() || c.is_control() || c == '"' || c == '\\');
        match host {
            Some(host) if plain && !host.trim_start_matches('/').is_empty() => {
                let root = url.trim_end_matches('/');
                let root = root.strip_suffix("/v1").unwrap_or(root).trim_end_matches('/');
                Ok(CodexProxy { root: root.to_string() })
            }
            _ => Err(format!("{CODEX_PROXY_NAME}'s address is a URL starting http:// or https://.")),
        }
    }

    /// Its address, without the `/v1`.
    pub fn url(&self) -> &str {
        &self.root
    }

    fn api(&self) -> String {
        format!("{}/v1", self.root)
    }

    /// The `--config` values that send a `codex exec` through it, the key read from
    /// [`CODEX_PROXY_KEY_ENV`]. `wire_api` is `responses`: Codex no longer takes `chat`.
    pub fn config(&self) -> Vec<String> {
        vec![
            format!("model_provider={}", toml_string(PROVIDER)),
            format!("model_providers.{PROVIDER}.name={}", toml_string(CODEX_PROXY_NAME)),
            format!("model_providers.{PROVIDER}.base_url={}", toml_string(&self.api())),
            format!("model_providers.{PROVIDER}.env_key={}", toml_string(CODEX_PROXY_KEY_ENV)),
            format!("model_providers.{PROVIDER}.wire_api={}", toml_string("responses")),
        ]
    }
}

/// Whether `flags`, a `codex exec`'s, send it through the proxy.
fn through_proxy(flags: &[String]) -> bool {
    let provider = format!("model_provider={}", toml_string(PROVIDER));
    flags.iter().any(|flag| *flag == provider)
}

/// The proxy's key put on `command`'s environment, where `flags` send it through the proxy.
/// `key` is asked only then. **A key that cannot be read fails the turn** rather than letting it
/// run on whatever Codex signs in with otherwise.
pub fn proxy_key_into(
    command: &mut Command,
    flags: &[String],
    key: impl FnOnce() -> Result<Option<Secret<String>>, String>,
) -> Result<(), String> {
    if !through_proxy(flags) {
        return Ok(());
    }
    match key() {
        Ok(Some(key)) => {
            command.env(CODEX_PROXY_KEY_ENV, key.expose());
            Ok(())
        }
        Ok(None) => Err(format!("{CODEX_PROXY_NAME}'s key is not in the Keychain. Sign Codex in to it again.")),
        Err(why) => Err(format!("{CODEX_PROXY_NAME}'s key could not be read: {why}")),
    }
}

/// A one-shot call to `codex` with `args`, wrapped so **its own shell reads the proxy's key** from the
/// Keychain with `security` and puts it on Codex's environment. A call is `Debug` and its
/// environment carries no secret, so the key goes in neither: it is never in an Armada process.
/// No key fails the call with a sign-in-again line rather than running on the account.
pub(crate) fn keyed_through_proxy(security: &str, codex: &str, args: Vec<String>) -> (String, Vec<String>) {
    let script = format!(
        "key=$(\"$1\" find-generic-password -s \"$2\" -a \"$3\" -w 2>/dev/null) && [ -n \"$key\" ] \
         || {{ echo \"$4\" >&2; exit 1; }}; export {CODEX_PROXY_KEY_ENV}=\"$key\"; shift 4; exec \"$@\""
    );
    let lost = format!("{CODEX_PROXY_NAME}'s key is not in the Keychain. Sign Codex in to it again.");
    let mut wrapped = vec![String::from("-c"), script, String::from("codex-ask")];
    wrapped.extend([security.to_string(), CODEX_PROXY_SERVICE.to_string(), KEY_ACCOUNT.to_string(), lost, codex.to_string()]);
    wrapped.extend(args);
    (String::from("/bin/sh"), wrapped)
}

/// The proxy's address and key, in the person's default keychain.
pub struct CodexProxyKeys;

impl CodexProxyKeys {
    const KEYCHAIN: Keychain = Keychain::of(CODEX_PROXY_SERVICE);

    /// Keep `proxy` and its `key`, the key first so an address is never kept without one.
    pub fn keep(&self, proxy: &CodexProxy, key: Secret<String>) -> Result<(), String> {
        Self::KEYCHAIN.keep(KEY_ACCOUNT, key, "the proxy's key")?;
        Self::KEYCHAIN.keep(URL_ACCOUNT, Secret::new(proxy.url().to_string()), "the proxy's address")
    }

    /// The proxy kept, if one is. Its key is not read.
    pub fn proxy(&self) -> Result<Option<CodexProxy>, String> {
        match Self::KEYCHAIN.read(URL_ACCOUNT, "the proxy's address")? {
            Some(url) => CodexProxy::at(url.expose()).map(Some),
            None => Ok(None),
        }
    }

    /// The key kept, if one is.
    pub fn key(&self) -> Result<Option<Secret<String>>, String> {
        Self::KEYCHAIN.read(KEY_ACCOUNT, "the proxy's key")
    }

    /// Both forgotten, the address first so a key is never left named by one.
    pub fn forget(&self) -> Result<(), String> {
        Self::KEYCHAIN.forget(URL_ACCOUNT, "the proxy's address")?;
        Self::KEYCHAIN.forget(KEY_ACCOUNT, "the proxy's key")
    }
}

#[derive(Deserialize)]
struct Listed {
    data: Vec<Listing>,
}

#[derive(Deserialize)]
struct Listing {
    id: String,
}

/// The models `proxy` offers, asked of its `/v1/models` with `key` as a bearer token. **Blocking.**
/// What it says on a refusal names the status and never the key.
pub fn ask_proxy_models(proxy: &CodexProxy, key: &Secret<String>, within: Duration) -> Result<Vec<String>, String> {
    let client = reqwest::blocking::Client::builder().timeout(within).build().map_err(|why| why.to_string())?;
    let url = format!("{}/models", proxy.api());
    let answer = client
        .get(&url)
        .bearer_auth(key.expose())
        .send()
        .map_err(|_| format!("{CODEX_PROXY_NAME} at {} did not answer.", proxy.url()))?;
    let status = answer.status();
    if !status.is_success() {
        return Err(format!("{CODEX_PROXY_NAME} at {} refused the key's ask for its models ({status}).", proxy.url()));
    }
    let bytes = answer.bytes().map_err(|_| format!("{CODEX_PROXY_NAME}'s model list was cut short."))?;
    let listed: Listed = ipc::decode("a proxy's model list", &bytes).map_err(|why| why.to_string())?;
    Ok(listed.data.into_iter().map(|model| model.id).filter(|id| !id.is_empty()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bin(name: &str, body: &str) -> String {
        let dir = std::env::temp_dir().join(format!("codex-setup-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let at = dir.join(CODEX_ON_PATH);
        std::fs::write(&at, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&at, std::fs::Permissions::from_mode(0o755)).unwrap();
        dir.to_string_lossy().to_string()
    }

    #[test]
    fn a_shim_that_exits_1_is_not_codex_and_the_next_one_on_the_path_is() {
        let shim = bin("shim", "echo 'Error: codex not found in PATH' >&2\nexit 1");
        let real = bin("real", "echo 'codex-cli 0.174.0'");
        assert_eq!(codex_on(&shim), None);
        assert_eq!(codex_on(&format!("{shim}:{real}")), Some(format!("{real}/codex")));
    }

    #[test]
    fn a_codex_that_does_not_answer_in_time_is_not_installed() {
        let hung = bin("hung", "exec sleep 30");
        let started = Instant::now();
        assert_eq!(codex_on_within(&hung, Duration::from_millis(200)), None);
        assert!(started.elapsed() < Duration::from_secs(5));
    }
}
