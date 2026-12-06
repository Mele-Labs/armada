//! A Codex Job's process, asserted on the rendering. Nothing here starts anything.

use adapter_traits::{Environment, McpConfig};
use ipc::SessionMode;

use super::harness::value_after;
use crate::hosted_session::HostedLaunch;

pub(super) fn launching(model: Option<&str>) -> HostedLaunch {
    HostedLaunch::at(
        "/repos/armada",
        "7b1f3c52-9a40-4d27-8c1e-3f0d5a6b9e11",
        false,
        "s-7b1f3c52",
        model,
        None,
        SessionMode::Auto,
        McpConfig::only_these("/var/armada/session-mcp.json").expect("an absolute path"),
        Environment::nothing(),
        "http://127.0.0.1:4100/sessions/gate",
        Vec::new(),
    )
    .expect("renders")
}

fn rendered(model: Option<&str>) -> Vec<String> {
    crate::render_codex(&launching(model), "/usr/local/bin/codex", "/bin/armada", &["mcp"], "/tmp/one.codex-thread")
        .expect("renders")
        .args()
        .to_vec()
}

#[test]
fn a_codex_job_is_started_on_the_model_it_names() {
    assert_eq!(value_after(&rendered(Some("gpt-5-codex")), "--model").as_deref(), Some("gpt-5-codex"));
}

#[test]
fn a_codex_job_naming_no_model_runs_on_codexs_own() {
    assert!(!rendered(None).iter().any(|arg| arg == "--model"));
}
