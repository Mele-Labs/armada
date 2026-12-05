//! Codex installed and signed in: the installer found in order, the proxy's address and its
//! `--config` values, its key put on a turn's environment and nowhere else, and its models read
//! from a stand-in proxy on this machine. No Codex, Homebrew or Keychain is touched.

use std::process::Command;
use std::time::Duration;

use adapter_traits::Secret;

use super::scratch::Scratch;
use super::taught_tracker::script;
use super::taught_tracker_http::{answer, serve};
use crate::{ask_proxy_models, proxy_key_into, CodexInstaller, CodexProxy, CODEX_PROXY_KEY_ENV};

const KEY: &str = "sk-proxy-s3cret";

#[test]
fn the_installer_is_homebrew_then_npm_then_the_script() {
    let dir = Scratch::new();
    let bin = dir.folder("bin");
    let path = bin.to_string_lossy().to_string();
    let nowhere: &[&str] = &[];

    assert_eq!(CodexInstaller::found_in(&path, nowhere), None);

    let curl = script(&dir, "bin/curl", "exit 0");
    let found = CodexInstaller::found_in(&path, nowhere).expect("curl is there");
    assert_eq!(found, CodexInstaller::Script(curl.clone()));
    let (program, args) = found.command();
    assert_eq!(program, "/bin/sh");
    assert_eq!(args[0], "-c");
    assert!(args[1].starts_with(&format!("'{curl}' -fsSL https://")), "{}", args[1]);
    assert!(args[1].ends_with("| sh"), "{}", args[1]);

    let npm = script(&dir, "bin/npm", "exit 0");
    let found = CodexInstaller::found_in(&path, nowhere).expect("npm is there");
    assert_eq!(found.command(), (npm, vec![String::from("install"), String::from("-g"), String::from("@openai/codex")]));

    let brew = script(&dir, "elsewhere/brew", "exit 0");
    let found = CodexInstaller::found_in(&path, &[brew.as_str()]).expect("brew is there");
    assert_eq!(found.command(), (brew, vec![String::from("install"), String::from("--cask"), String::from("codex")]));
    assert_eq!(found.name(), "Homebrew");
}

#[test]
fn a_proxys_address_is_kept_without_its_v1() {
    for url in ["http://127.0.0.1:4000", "http://127.0.0.1:4000/", "http://127.0.0.1:4000/v1", " http://127.0.0.1:4000/v1/ "] {
        assert_eq!(CodexProxy::at(url).expect(url).url(), "http://127.0.0.1:4000", "{url}");
    }
    assert_eq!(CodexProxy::at("https://proxy.example/team").expect("a path").url(), "https://proxy.example/team");
    for refused in ["", "proxy.example", "ftp://proxy.example", "http://", "http://a b", "http://a\"b"] {
        assert!(CodexProxy::at(refused).is_err(), "{refused:?} was taken");
    }
}

#[test]
fn a_proxy_configures_codex_to_read_the_key_from_its_environment() {
    let config = CodexProxy::at("http://127.0.0.1:4000").expect("a proxy").config();
    assert_eq!(
        config,
        vec![
            String::from("model_provider=\"litellm\""),
            String::from("model_providers.litellm.name=\"LiteLLM\""),
            String::from("model_providers.litellm.base_url=\"http://127.0.0.1:4000/v1\""),
            format!("model_providers.litellm.env_key=\"{CODEX_PROXY_KEY_ENV}\""),
            String::from("model_providers.litellm.wire_api=\"responses\""),
        ]
    );
    assert!(!CODEX_PROXY_KEY_ENV.starts_with("ARMADA_"), "the door's configuration copies ARMADA_ variables into an argument");
}

fn key_on(command: &Command) -> Option<String> {
    command
        .get_envs()
        .find(|(name, _)| *name == CODEX_PROXY_KEY_ENV)
        .and_then(|(_, value)| value.map(|value| value.to_string_lossy().to_string()))
}

#[test]
fn the_key_goes_on_a_proxied_turns_environment_and_nowhere_else() {
    let proxied: Vec<String> = ["exec", "--json", "--config"]
        .into_iter()
        .map(String::from)
        .chain(CodexProxy::at("http://127.0.0.1:4000").expect("a proxy").config())
        .collect();

    let mut command = Command::new("codex");
    command.args(&proxied);
    proxy_key_into(&mut command, &proxied, || Ok(Some(Secret::new(KEY.to_string())))).expect("the key is put");
    assert_eq!(key_on(&command).as_deref(), Some(KEY));
    assert!(command.get_args().all(|arg| !arg.to_string_lossy().contains(KEY)), "the key is in an argument");

    let mut plain = Command::new("codex");
    proxy_key_into(&mut plain, &[String::from("exec")], || panic!("the Keychain is not asked for a turn on the account"))
        .expect("nothing to put");
    assert_eq!(key_on(&plain), None);

    let mut lost = Command::new("codex");
    let why = proxy_key_into(&mut lost, &proxied, || Ok(None)).expect_err("no key fails the turn");
    assert!(why.contains("Sign Codex in"), "{why}");
    let why = proxy_key_into(&mut lost, &proxied, || Err(String::from("locked"))).expect_err("an unread key fails the turn");
    assert!(why.contains("locked"), "{why}");
}

fn launched_through(proxy: Option<&CodexProxy>) -> adapter_traits::Launch {
    let hosted = super::codex_launch::launching(None);
    crate::render_codex_through(&hosted, "/usr/local/bin/codex", "/bin/armada", &["mcp"], "/tmp/one.codex-thread", proxy)
        .expect("renders")
}

#[test]
fn a_launch_through_the_proxy_carries_its_config_and_not_its_key() {
    let proxy = CodexProxy::at("http://127.0.0.1:4000").expect("a proxy");
    let launch = launched_through(Some(&proxy));
    let args: Vec<&str> = launch.args().iter().map(String::as_str).collect();
    for config in proxy.config() {
        assert!(args.contains(&config.as_str()), "{config} is not in {args:?}");
    }
    assert!(launch.environment().vars().iter().all(|(name, _)| name != CODEX_PROXY_KEY_ENV));

    let plain = launched_through(None);
    assert!(plain.args().iter().all(|arg| !arg.contains("model_provider")), "{:?}", plain.args());
}

#[test]
fn a_proxys_models_are_read_with_its_key_as_a_bearer_token() {
    let listed = r#"{"object":"list","data":[{"id":"gpt-5","object":"model"},{"id":"claude-via-proxy","object":"model"}]}"#;
    let (url, served) = serve(vec![answer("200 OK", listed)]);
    let proxy = CodexProxy::at(&format!("{url}/v1")).expect("a proxy");
    let models = ask_proxy_models(&proxy, &Secret::new(KEY.to_string()), Duration::from_secs(5)).expect("it answers");
    assert_eq!(models, vec![String::from("gpt-5"), String::from("claude-via-proxy")]);
    let requests = served.join().expect("served");
    assert!(requests[0].starts_with("GET /v1/models HTTP/1.1"), "{}", requests[0]);
    assert!(requests[0].to_ascii_lowercase().contains(&format!("authorization: bearer {}", KEY.to_ascii_lowercase())), "{}", requests[0]);
}

#[test]
fn a_refused_key_says_so_without_the_key() {
    let (url, served) = serve(vec![answer("401 Unauthorized", r#"{"error":"bad key"}"#)]);
    let proxy = CodexProxy::at(&url).expect("a proxy");
    let why = ask_proxy_models(&proxy, &Secret::new(KEY.to_string()), Duration::from_secs(5)).expect_err("refused");
    assert!(why.contains("401"), "{why}");
    assert!(!why.contains(KEY), "{why}");
    served.join().expect("served");
}
