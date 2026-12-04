//! A tracker mod's `[credential]`: the command whose output is its token, and what to make and where for a person who
//! has none. `docs/concepts/mods.md`, *tracker.toml*.
//!
//! **A command that reads the keychain is one Fleet can write to**: [`Credential::keychain_service`] names the item, so
//! a token pasted in Bridge is kept where the mod already reads it, and the mod does not change how it reads.

use std::time::Duration;

use adapter_traits::{Secret, TokenNeeded};
use toml::{Table, Value};

use super::file::{argv_of, placeholders_in, unknown_keys};
use super::running::{self, failed_with};

const KEYS: &[&str] = &["argv", "how", "url"];

/// The longest the credential command may take. **Well short of a call's own bound**, so a keychain that waits on a
/// prompt nobody sees fails a read in seconds and not in the thirty Bridge waits.
pub(crate) const CREDENTIAL_WITHIN: Duration = Duration::from_secs(5);

/// The keychain's own tool, as a mod names it.
const SECURITY: &[&str] = &["security", "/usr/bin/security"];
/// `security`'s exit when there is no such item.
const NO_SUCH_ITEM: i32 = 44;

/// A tracker's credential, as its file says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Credential {
    /// A command whose standard output is the secret, run for each call and never kept.
    pub(crate) argv: Vec<String>,
    /// What to make, in a sentence: "A Shortcut API token".
    pub(crate) how: Option<String>,
    /// Where it is made.
    pub(crate) url: Option<String>,
}

/// Why the credential was not read, in words that follow "the credential was not read: ".
pub(crate) enum Unread {
    /// The keychain holds no such item, or the command printed nothing.
    Missing(String),
    Failed(String),
}

impl Credential {
    /// The keychain service the command reads, where it is `security find-generic-password -s <service> -w` and names
    /// no account or other keychain, so an item Fleet writes under that service is the one it finds.
    pub fn keychain_service(&self) -> Option<&str> {
        if !self.reads_keychain() {
            return None;
        }
        let mut service = None;
        let mut words = self.argv[2..].iter();
        while let Some(word) = words.next() {
            match word.as_str() {
                "-s" => service = Some(words.next()?.as_str()),
                "-w" => {}
                _ => return None,
            }
        }
        service.filter(|it| !it.trim().is_empty())
    }

    /// Whether the command is `security find-generic-password`, whose exit 44 is a keychain without the item.
    fn reads_keychain(&self) -> bool {
        matches!(self.argv.as_slice(), [program, verb, ..] if SECURITY.contains(&program.as_str()) && verb == "find-generic-password")
    }

    /// What Bridge offers a person whose keychain lacks the token.
    pub fn needed(&self) -> TokenNeeded {
        TokenNeeded { how: self.how.clone(), url: self.url.clone() }
    }

    /// The secret the command prints, within [`CREDENTIAL_WITHIN`].
    pub(crate) fn read(&self) -> Result<Secret<String>, Unread> {
        let ran = running::run_within(&self.argv, &[], None, CREDENTIAL_WITHIN).map_err(Unread::Failed)?;
        let keychain = self.reads_keychain();
        if !ran.succeeded {
            let said = failed_with(&ran);
            return Err(match keychain && ran.code == Some(NO_SUCH_ITEM) {
                true => Unread::Missing(said),
                false => Unread::Failed(said),
            });
        }
        let secret = String::from_utf8(ran.stdout).map_err(|_| Unread::Failed("it printed something not UTF-8".to_string()))?;
        let secret = secret.trim_end_matches(['\n', '\r']).to_string();
        match secret.is_empty() {
            true => Err(Unread::Missing("it printed nothing".to_string())),
            false => Ok(Secret::new(secret)),
        }
    }
}

/// `[credential]` read, every problem with it said.
pub(crate) fn read(table: &Table, problems: &mut Vec<String>) -> Option<Credential> {
    unknown_keys("credential", table, KEYS, "a credential", problems);
    let argv = argv_of("credential", table, "argv", problems)?;
    if let Some(used) = argv.iter().find_map(|one| placeholders_in(one).into_iter().next()) {
        problems.push(format!("`[credential]` uses `{{{used}}}`, which nothing fills before the credential is read"));
        return None;
    }
    let mut text = |key: &str| match table.get(key) {
        None => None,
        Some(Value::String(text)) if !text.trim().is_empty() => Some(text.trim().to_string()),
        Some(_) => {
            problems.push(format!("`[credential]` `{key}` must be a string with words in it"));
            None
        }
    };
    let (how, url) = (text("how"), text("url"));
    if let Some(url) = url.as_deref().filter(|url| !url.starts_with("https://")) {
        problems.push(format!("`[credential]` `url` must be `https://`, not `{url}`"));
    }
    Some(Credential { argv, how, url })
}
