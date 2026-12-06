//! The models Codex offers the account it is signed in with, asked rather than written down.
//!
//! `codex app-server` speaks JSON-RPC over stdio, one message a line: `initialize`, its
//! `initialized` notification, then `model/list`. No prompt is sent and no token is spent. Measured
//! against 0.174.0 signed in to an account: `gpt-6-luna` (the default) and `gpt-5.6-luna`.
//!
//! **Bytes enter through `ipc::decode`**, for `crate::transcript`'s reason.

use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde::Deserialize;

use crate::models_offered::HarnessModel;

/// The three messages, in the order the server takes them. The list is asked under [`LISTED_AS`].
const INITIALIZE: &str = r#"{"id":1,"method":"initialize","params":{"clientInfo":{"name":"armada","title":"Armada","version":"0"}}}"#;
const INITIALIZED: &str = r#"{"method":"initialized"}"#;
const LIST: &str = r#"{"id":2,"method":"model/list","params":{}}"#;
const LISTED_AS: u64 = 2;

#[derive(Deserialize)]
struct Line {
    #[serde(default)]
    id: Option<u64>,
    #[serde(default)]
    result: Option<Listed>,
    #[serde(default)]
    error: Option<Refused>,
}

#[derive(Deserialize)]
struct Listed {
    #[serde(default)]
    data: Vec<Offered>,
}

#[derive(Deserialize)]
struct Refused {
    #[serde(default)]
    message: String,
}

#[derive(Deserialize)]
struct Offered {
    #[serde(default)]
    id: String,
    #[serde(default)]
    model: String,
    #[serde(default, rename = "displayName")]
    display: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    hidden: bool,
    #[serde(default, rename = "supportedReasoningEfforts")]
    efforts: Vec<Effort>,
    #[serde(default, rename = "isDefault")]
    default: bool,
}

#[derive(Deserialize)]
struct Effort {
    #[serde(default, rename = "reasoningEffort")]
    name: String,
}

/// What one line says about the models: `None` for a line that is not the answer to the list, and
/// the models, **the account's default first**, or the reason for one that is.
pub(crate) fn models_in(line: &[u8]) -> Option<Result<Vec<HarnessModel>, String>> {
    let line = ipc::decode::<Line>("Codex's answer", line).ok()?;
    if line.id != Some(LISTED_AS) {
        return None;
    }
    if let Some(refused) = line.error {
        return Some(Err(format!("it refused the question: {}", refused.message)));
    }
    let offered = line.result?.data;
    let mut kept: Vec<(bool, HarnessModel)> = Vec::new();
    for model in offered.into_iter().filter(|model| !model.hidden) {
        let name = if model.id.is_empty() { model.model } else { model.id };
        if name.trim().is_empty() || kept.iter().any(|(_, held)| held.name == name) {
            continue;
        }
        let efforts = model.efforts.into_iter().map(|effort| effort.name).filter(|effort| !effort.is_empty()).collect();
        kept.push((model.default, HarnessModel { name, display: model.display, version: String::new(), description: model.description, efforts }));
    }
    // A stable sort on "not the default", so the default leads and the rest keep Codex's order.
    kept.sort_by_key(|(default, _)| !default);
    match kept.is_empty() {
        true => Some(Err(String::from("its answer named no models"))),
        false => Some(Ok(kept.into_iter().map(|(_, model)| model).collect())),
    }
}

/// The models the Codex at `codex` offers, asked of `codex app-server`.
///
/// **Blocking, and for the caller to put off the start path.** The process is killed as soon as it
/// has answered or `within` has passed. The `Err` is a sentence for a person: what was tried and
/// why it did not come back.
pub(crate) fn ask(codex: &str, within: Duration) -> Result<Vec<HarnessModel>, String> {
    let mut child = Command::new(codex)
        .arg("app-server")
        .current_dir(std::env::temp_dir())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|why| format!("`{codex}` could not be started: {why}"))?;
    let (Some(mut stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
        let _ = child.kill();
        return Err(format!("`{codex}` could not be spoken to"));
    };
    let (lines, heard) = mpsc::channel();
    std::thread::spawn(move || {
        let mut reader = BufReader::new(stdout);
        loop {
            let mut line = Vec::new();
            match reader.read_until(b'\n', &mut line) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    if lines.send(line).is_err() {
                        break;
                    }
                }
            }
        }
    });
    // The pipe stays open until the answer is in: a server that sees the end of its input ends.
    let written = [INITIALIZE, INITIALIZED, LIST].iter().try_for_each(|message| writeln!(stdin, "{message}")).and_then(|()| stdin.flush());
    let ends = Instant::now() + within;
    let answer = match written {
        Err(why) => Err(format!("`{codex}` could not be asked: {why}")),
        Ok(()) => loop {
            match heard.recv_timeout(ends.saturating_duration_since(Instant::now())) {
                Ok(line) => {
                    if let Some(answer) = models_in(&line) {
                        break answer.map_err(|why| format!("`{codex}`: {why}"));
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => break Err(format!("`{codex}` did not answer within {} seconds", within.as_secs())),
                Err(mpsc::RecvTimeoutError::Disconnected) => break Err(format!("`{codex}` ended before it answered")),
            }
        },
    };
    drop(stdin);
    let _ = child.kill();
    let _ = child.wait();
    answer
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(id: &str, display: &str, hidden: bool, default: bool) -> String {
        format!(
            r#"{{"id":"{id}","model":"{id}","displayName":"{display}","description":"for {id}","hidden":{hidden},"supportedReasoningEfforts":[{{"reasoningEffort":"low","description":"a"}},{{"reasoningEffort":"high","description":"b"}}],"isDefault":{default}}}"#
        )
    }

    fn answer(models: &[String]) -> String {
        format!(r#"{{"id":2,"result":{{"data":[{}],"nextCursor":null}}}}"#, models.join(","))
    }

    #[test]
    fn the_account_default_leads_and_each_model_keeps_its_label_and_efforts() {
        let line = answer(&[model("gpt-5.6-luna", "GPT-5.6-Luna", false, false), model("gpt-6-luna", "GPT-6-Luna", false, true)]);
        let models = models_in(line.as_bytes()).expect("the answer").expect("models");
        let names: Vec<_> = models.iter().map(|model| model.name.as_str()).collect();
        assert_eq!(names, ["gpt-6-luna", "gpt-5.6-luna"]);
        assert_eq!(models[0].display, "GPT-6-Luna");
        assert_eq!(models[0].description, "for gpt-6-luna");
        assert_eq!(models[0].efforts, ["low", "high"]);
    }

    #[test]
    fn a_hidden_model_is_not_offered_and_a_refusal_says_why() {
        let line = answer(&[model("gpt-6-luna", "GPT-6-Luna", false, true), model("internal", "Internal", true, false)]);
        let models = models_in(line.as_bytes()).expect("the answer").expect("models");
        assert_eq!(models.len(), 1);

        let refused = models_in(br#"{"id":2,"error":{"code":-32600,"message":"not signed in"}}"#).expect("the answer");
        assert!(refused.is_err_and(|why| why.contains("not signed in")));

        let none = models_in(answer(&[]).as_bytes()).expect("the answer");
        assert!(none.is_err());
    }

    #[test]
    fn a_line_that_is_not_the_answer_to_the_list_is_passed_over() {
        assert!(models_in(br#"{"id":1,"result":{"userAgent":"armada/0.174.0","codexHome":"/h"}}"#).is_none());
        assert!(models_in(br#"{"method":"account/updated","params":{"authMode":"chatgpt"}}"#).is_none());
        assert!(models_in(b"not json").is_none());
    }

    #[test]
    fn asking_a_program_that_never_answers_ends_at_the_time_given() {
        let started = Instant::now();
        let why = ask("/bin/cat", Duration::from_millis(300)).expect_err("cat answers nothing a list is in");
        assert!(why.contains("did not answer") || why.contains("ended"), "{why}");
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn a_server_that_answers_the_third_line_is_asked_in_order_and_ended() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("codex-model-list-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let at = dir.join("codex");
        let reply = answer(&[model("gpt-6-luna", "GPT-6-Luna", false, true)]);
        // Reads the three messages, so an answer sent before the list was asked would not count.
        std::fs::write(&at, format!("#!/bin/sh\nread a\nread b\nread c\ncase \"$c\" in *model/list*) echo '{reply}';; esac\nsleep 30\n")).unwrap();
        std::fs::set_permissions(&at, std::fs::Permissions::from_mode(0o755)).unwrap();
        let started = Instant::now();
        let models = ask(&at.to_string_lossy(), Duration::from_secs(10)).expect("models");
        assert_eq!(models.len(), 1);
        assert_eq!(models[0].name, "gpt-6-luna");
        assert!(started.elapsed() < Duration::from_secs(8));
    }
}
