//! A review or a Judge reading asked of Codex: the rendering, the reading of its `--json` lines,
//! and one round trip through a stand-in for the CLI. Codex itself is never started.

use std::io::{BufRead, Write};
use std::num::NonZeroU8;
use std::process::{Command, Stdio};

use adapter_traits::{Ask, CallProgress, Effort, Environment, Heard, Model, ModelClient, Reading};

use super::harness::value_after;
use super::scratch::Scratch;
use super::taught_tracker::script;
use crate::CodexAsk;

const QUESTION: &str = "Does the change do what its title says?";

fn reading_in(dir: &str, model: Model) -> Ask {
    Ask::put(model, QUESTION, Environment::nothing().and("PATH", "/usr/bin:/bin").expect("a legal variable"))
        .expect("a legal ask")
        .reading(Reading::checkout(dir, NonZeroU8::new(40).expect("forty")).expect("an absolute checkout"))
}

fn reading() -> Ask {
    reading_in("/repos/armada/", Model::named("gpt-5-codex").expect("a model name"))
}

/// The lines a watched call prints, as Codex 0.x writes them: it says what it will do, reads, then answers.
const WATCHED: &[&str] = &[
    r#"{"type":"thread.started","thread_id":"0199a213-81c0-7800-8aa1-bbab2a035a53"}"#,
    r#"{"type":"turn.started"}"#,
    r#"{"type":"item.completed","item":{"id":"item_0","type":"agent_message","text":"I'll read the diff first."}}"#,
    r#"{"type":"item.started","item":{"id":"item_1","type":"command_execution","command":"bash -lc 'rg -n fn src'","aggregated_output":"","exit_code":null,"status":"in_progress"}}"#,
    r#"{"type":"item.completed","item":{"id":"item_2","type":"agent_message","text":"{\"findings\":[]}"}}"#,
    r#"{"type":"turn.completed","usage":{"input_tokens":24763,"cached_input_tokens":24448,"output_tokens":122}}"#,
];

#[test]
fn a_codex_ask_reads_its_checkout_in_a_read_only_sandbox_on_the_model_it_names() {
    let call = CodexAsk::at("/usr/local/bin/codex").render(&reading());
    let args = call.args();
    assert_eq!(call.program(), "/usr/local/bin/codex");
    assert_eq!(args.first().map(String::as_str), Some("exec"));
    assert_eq!(value_after(args, "--sandbox").as_deref(), Some("read-only"));
    assert_eq!(value_after(args, "--model").as_deref(), Some("gpt-5-codex"));
    assert_eq!(value_after(args, "-C").as_deref(), Some("/repos/armada"));
    assert_eq!(call.directory(), Some("/repos/armada"));
    assert!(args.iter().any(|arg| arg == "mcp_servers={}"), "no server is reachable: {args:?}");
    // The question goes on stdin, and argv carries nothing readable.
    assert_eq!(args.last().map(String::as_str), Some("-"));
    assert!(!args.iter().any(|arg| arg.contains(QUESTION)));
    assert_eq!(call.question(), QUESTION);
    assert!(!args.iter().any(|arg| arg == "--json"), "a plain call reads its stdout as the answer");
}

#[test]
fn a_watched_codex_ask_differs_by_json_and_nothing_else() {
    let agent = CodexAsk::on_path();
    let plain = agent.render(&reading());
    let watched = agent.render_watched(&reading());
    let without: Vec<&String> = watched.args().iter().filter(|arg| *arg != "--json").collect();
    assert!(watched.args().iter().any(|arg| arg == "--json"));
    assert_eq!(without, plain.args().iter().collect::<Vec<_>>());
}

#[test]
fn an_effort_is_codexs_reasoning_effort() {
    let at = |effort| {
        let ask = reading_in("/repos/armada/", Model::named_at("gpt-5-codex", Some(effort)).expect("a model name"));
        CodexAsk::on_path().render(&ask).args().iter().find(|arg| arg.starts_with("model_reasoning_effort=")).cloned()
    };
    assert_eq!(at(Effort::High).as_deref(), Some("model_reasoning_effort=\"high\""));
    assert_eq!(at(Effort::Max).as_deref(), Some("model_reasoning_effort=\"xhigh\""));
    assert!(!CodexAsk::on_path().render(&reading()).args().iter().any(|arg| arg.starts_with("model_reasoning_effort=")));
}

#[test]
fn a_watched_codex_call_reads_as_progress_then_its_last_message() {
    let agent = CodexAsk::on_path();
    let heard: Vec<Heard> = WATCHED.iter().map(|line| agent.heard(line)).collect();
    assert_eq!(heard[0], Heard::Moved(CallProgress::Started));
    assert_eq!(heard[1], Heard::Moved(CallProgress::Requesting));
    assert_eq!(heard[2], Heard::Answer("I'll read the diff first.".into()));
    assert!(matches!(&heard[3], Heard::Moved(CallProgress::Reading { target, .. }) if target.contains("rg -n")));
    assert_eq!(heard[4], Heard::Answer(r#"{"findings":[]}"#.into()));
    assert_eq!(heard[5], Heard::Moved(CallProgress::Ended { cost_usd: None, api_ms: None, failure: None }));
    assert_eq!(agent.heard("not json"), Heard::Nothing);
    assert_eq!(
        agent.heard(r#"{"type":"turn.failed","error":{"message":"stream disconnected"}}"#),
        Heard::Moved(CallProgress::Ended { cost_usd: None, api_ms: None, failure: Some("stream disconnected".into()) })
    );
}

/// A stand-in for the CLI that checks it was asked read-only with the question on stdin, and
/// prints a watched call's lines. Read the way Fleet's runner reads one: the last answer wins.
#[test]
fn a_stand_in_codex_answers_with_its_last_message() {
    let dir = Scratch::new();
    let printed = dir.file("printed.jsonl", &WATCHED.join("\n"));
    let program = script(
        &dir,
        "codex",
        &format!(
            r#"case "$*" in *"--sandbox read-only"*"--json"*|*"--json"*"--sandbox read-only"*) ;; *) echo "not read-only: $*" >&2; exit 3;; esac
read -r question
[ "$question" = "{QUESTION}" ] || {{ echo "asked: $question" >&2; exit 4; }}
cat '{}'"#,
            printed.display()
        ),
    );
    let checkout = dir.folder("checkout");
    let ask = reading_in(&checkout.to_string_lossy(), Model::named("gpt-5-codex").expect("a model name"));
    let agent = CodexAsk::at(program);
    let call = agent.render_watched(&ask);
    let mut child = Command::new(call.program())
        .args(call.args())
        .current_dir(call.directory().expect("a reading has a directory"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the stand-in starts");
    child.stdin.take().expect("stdin").write_all(format!("{}\n", call.question()).as_bytes()).expect("asked");
    let stdout = child.stdout.take().expect("stdout");
    let mut said = None;
    for line in std::io::BufReader::new(stdout).lines() {
        if let Heard::Answer(answer) = agent.heard(&line.expect("a line")) {
            said = Some(answer);
        }
    }
    let status = child.wait_with_output().expect("it ends");
    assert!(status.status.success(), "{}", String::from_utf8_lossy(&status.stderr));
    assert_eq!(said.as_deref(), Some(r#"{"findings":[]}"#));
}

const PROXY_KEY: &str = "sk-proxy-s3cret";

/// A call run as a runner runs it, its question on stdin: what it printed and how it ended.
fn ran(call: &adapter_traits::JudgeCall) -> std::process::Output {
    let mut child = Command::new(call.program())
        .args(call.args())
        .env_clear()
        .envs(call.environment().vars().iter().cloned())
        .current_dir(call.directory().expect("a reading has a directory"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the call starts");
    child.stdin.take().expect("stdin").write_all(format!("{}\n", call.question()).as_bytes()).expect("asked");
    child.wait_with_output().expect("it ends")
}

#[test]
fn a_codex_ask_through_the_proxy_has_its_key_read_by_its_own_shell_and_carries_it_nowhere() {
    let dir = Scratch::new();
    let told = dir.path().join("codex-was-told");
    // Codex, standing in: it writes the key it was given and its arguments.
    let codex = script(
        &dir,
        "codex",
        &format!("printf '%s\\n' \"key=${}\" \"$@\" > '{}'", crate::CODEX_PROXY_KEY_ENV, told.display()),
    );
    // `security`, standing in: the key for the proxy's own item, and no such item otherwise.
    let security = script(
        &dir,
        "security",
        &format!(
            "[ \"$*\" = \"find-generic-password -s {} -a key -w\" ] || exit 44\necho '{PROXY_KEY}'",
            crate::CODEX_PROXY_SERVICE
        ),
    );
    let proxy = crate::CodexProxy::at("http://127.0.0.1:4000").expect("a proxy");
    let checkout = dir.folder("checkout");
    let ask = reading_in(&checkout.to_string_lossy(), Model::named("gpt-5").expect("a model name"));
    let agent = CodexAsk::at(&codex).through(Some(proxy.clone())).reading_keys_with(&security);

    for call in [agent.render(&ask), agent.render_watched(&ask)] {
        assert!(!format!("{call:?}").contains(PROXY_KEY), "the key is in the call");
        let out = ran(&call);
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        let said = std::fs::read_to_string(&told).expect("Codex ran");
        let mut lines = said.lines();
        assert_eq!(lines.next(), Some(format!("key={PROXY_KEY}").as_str()));
        let args: Vec<&str> = lines.collect();
        assert_eq!(args.first(), Some(&"exec"));
        assert_eq!(args.last(), Some(&"-"));
        for config in proxy.config() {
            assert!(args.contains(&config.as_str()), "{config} is not in {args:?}");
        }
    }

    // Not through a proxy, Codex is started itself and asks nothing of the Keychain.
    let plain = CodexAsk::at(&codex).reading_keys_with("/nonexistent/security").render(&ask);
    assert_eq!(plain.program(), codex);
    assert!(plain.args().iter().all(|arg| !arg.contains("model_provider")), "{:?}", plain.args());
}

#[test]
fn a_codex_ask_through_the_proxy_with_no_key_kept_fails_and_says_to_sign_in_again() {
    let dir = Scratch::new();
    let codex = script(&dir, "codex", "echo ran > ran; exit 0");
    let security = script(&dir, "security", "exit 44");
    let checkout = dir.folder("checkout");
    let ask = reading_in(&checkout.to_string_lossy(), Model::named("gpt-5").expect("a model name"));
    let call = CodexAsk::at(&codex)
        .through(Some(crate::CodexProxy::at("http://127.0.0.1:4000").expect("a proxy")))
        .reading_keys_with(&security)
        .render(&ask);
    let out = ran(&call);
    assert!(!out.status.success(), "it ran on no key");
    assert!(String::from_utf8_lossy(&out.stderr).contains("Sign Codex in"), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(!checkout.join("ran").exists(), "Codex was started");
}
