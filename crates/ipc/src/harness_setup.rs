//! A harness Fleet installs and signs in on Bridge's press, where it is not the agent CLI every Job
//! started on. `docs/practices/protocol/a-harness-installed-and-signed-in.md`.

use serde::{Deserialize, Serialize};

/// `get_harness_setup`: every harness Fleet can install and sign in, in the order a picker offers
/// them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HarnessSetups {
    #[serde(default)]
    pub harnesses: Vec<HarnessSetup>,
}

/// One harness, where its install and sign-in stand. What `install_harness` and `sign_in_harness`
/// answer, and `harness_setup.changed` whole. **In memory**: a restarted Fleet reads it again.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HarnessSetup {
    /// The harness as a person picks it, as `HarnessChoice.name` spells it.
    pub harness: String,
    /// Its program is on the `PATH` a Job is given, so a Job may run on it.
    #[serde(default)]
    pub installed: bool,
    /// Fleet is installing it now.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub installing: bool,
    /// Fleet is signing it in now: the account's sign-in waiting on the browser, or the proxy asked
    /// for its models.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub signing_in: bool,
    /// How it is signed in. Absent is signed out, or not known yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signed_in: Option<HarnessSignedIn>,
    /// The proxy's address, where it signs in through one. Never its key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proxy_url: Option<String>,
    /// What installs it on this Mac, as a person knows it. Absent where nothing here can.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub installer: Option<String>,
    /// Why the last install or sign-in failed. Cleared by the next one that starts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// The account's name as a person knows it, from the adapter, so Bridge names it without
    /// spelling it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub account: String,
    /// The proxy's name as a person knows it, from the adapter.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub proxy: String,
}

/// How a harness is signed in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HarnessSignedIn {
    /// The harness's own account, signed in in the browser.
    Account,
    /// A proxy at `proxy_url`, with a key kept in the Keychain.
    Proxy,
}

/// `install_harness`'s body.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstallHarness {
    pub harness: String,
}

/// `sign_in_harness`'s body: the account in the browser where `proxy` is absent, else the proxy.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignInHarness {
    pub harness: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proxy: Option<HarnessProxy>,
}

/// A proxy to sign in through. **The key goes once, toward Fleet**, which keeps it in the Keychain
/// and never answers it.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HarnessProxy {
    pub url: String,
    pub key: String,
}

/// Written by hand so a log line or a panic cannot print the key.
impl std::fmt::Debug for HarnessProxy {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("HarnessProxy").field("url", &self.url).field("key", &"[hidden]").finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_proxys_key_is_never_printed() {
        let proxy = HarnessProxy { url: String::from("http://127.0.0.1:4000"), key: String::from("sk-not-shown") };
        let printed = format!("{:?}", SignInHarness { harness: String::from("one"), proxy: Some(proxy) });
        assert!(!printed.contains("sk-not-shown"), "{printed}");
        assert!(printed.contains("127.0.0.1:4000"));
    }

    #[test]
    fn a_setup_reads_back_as_written() {
        let setup = HarnessSetup {
            harness: String::from("one"),
            installed: true,
            signed_in: Some(HarnessSignedIn::Proxy),
            proxy_url: Some(String::from("http://127.0.0.1:4000")),
            ..Default::default()
        };
        let written = crate::encode(&setup).expect("it writes");
        let read: HarnessSetup = crate::decode("a setup", written.as_bytes()).expect("it reads");
        assert_eq!(read, setup);
        assert!(written.contains("\"signed_in\":\"proxy\""), "{written}");
    }
}
