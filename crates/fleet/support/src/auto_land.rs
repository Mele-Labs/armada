//! Auto land on a hosted Session: the forge's auto-merge follows the flag. **No forge is called**:
//! `FakeVcs` stands in for `gh`, and a test says what was asked of it by counting.

use adapter_traits::{CiState, FromOutside, PullQueue, PullRequestStanding, FollowedCheck, FollowedPull};
use api::{HostedSessions, Sessions};
use ipc::{AttachmentReport, SessionFact, SessionId, SessionRecord, SessionReport, SetSessionAutoLand};
use store::{AttachmentState, Holder, KeptAttachment};

use crate::pull_requesting::{facts, forge_ran, passed};
use crate::session_host::{rig_placing, Rig};

pub const NUMBER: u64 = 12;

pub fn flag(id: &SessionId, on: bool) -> SetSessionAutoLand {
    SetSessionAutoLand { id: id.clone(), on }
}

/// Auto land set, and the forge's half waited on: what the forge was asked is settled after.
pub async fn auto_land(rig: &Rig, id: &SessionId, on: bool) -> SessionRecord {
    let (record, asking) = rig.fleet.auto_land_answered(flag(id, on)).await.expect("set");
    asking.await.expect("the forge's half ran");
    record
}

/// What Fleet told the Job, every process's sends joined.
pub fn told(rig: &Rig) -> String {
    let sent: Vec<String> = (0..rig.stand_in.starts().len())
        .flat_map(|at| rig.stand_in.process(at).sent.lock().unwrap().clone())
        .collect();
    sent.join("\n")
}

pub fn manifest(rig: &Rig) -> String {
    rig.fleet.repositories().first().expect("served").manifest().id().as_str().to_string()
}

pub async fn holds(rig: &Rig, id: &SessionId, kind: &str, target: &str) {
    let at = rig.fleet.now().as_str().to_string();
    rig.fleet
        .store()
        .lock()
        .await
        .attach(
            &KeptAttachment {
                holder: Holder::session(id.as_str()),
                kind: kind.into(),
                manifest_id: manifest(rig),
                target: target.into(),
                state: AttachmentState::Standing,
                detail: Default::default(),
                since: at.clone(),
                changed_at: at,
            },
            false,
        )
        .expect("attached");
}

/// A session holding pull request 12, which the forge shows as `standing` with auto-merge `on`.
pub async fn holding_pull_request(standing: PullRequestStanding, on: bool) -> (Rig, SessionId) {
    let rig = rig_placing(None);
    let id = rig.start().await;
    holds(&rig, &id, "pr", &NUMBER.to_string()).await;
    let mut shown = facts(standing);
    shown.auto_merge = on;
    rig.fleet.fake_vcs().now_pull_request(Some(shown));
    forge_ran(&rig.fleet, passed());
    (rig, id)
}

pub async fn row_of(rig: &Rig, id: &SessionId) -> SessionRecord {
    std::sync::Arc::clone(&rig.fleet).get_session(id.clone()).await.expect("a session").session
}

pub fn followed(number: u64) -> FollowedPull {
    FollowedPull {
        number,
        branch: FromOutside::verbatim(format!("armada/{number}")),
        url: FromOutside::verbatim(format!("https://forge.invalid/armada/pull/{number}")),
        author: None,
        head: Some("a".repeat(40)),
        conflicting: false,
        queue: PullQueue::Outside,
        checks: Vec::new(),
        title: None,
        auto_merge: false,
        draft: false,
        approved: false,
    }
}

/// The session worked branch `armada/12`, and the forge shows an open pull request from it that
/// nobody has reported: the pull reading attaches it on its next read.
pub async fn working_a_branch_with_an_open_pull_request() -> (Rig, SessionId) {
    let rig = rig_placing(None);
    let id = rig.start().await;
    holds(&rig, &id, "branch", "armada/12").await;
    let mut shown = facts(PullRequestStanding::Open);
    shown.branch = "armada/12".into();
    rig.fleet.fake_vcs().now_pull_request(Some(shown));
    forge_ran(&rig.fleet, passed());
    rig.fleet.fake_vcs().main_ci.followed_are(Some(vec![followed(NUMBER)]));
    (rig, id)
}

pub async fn read_the_pull_reading(rig: &Rig) {
    let served = rig.fleet.repositories().served().remove(0);
    rig.fleet.pulls_told(&served).await;
}

pub fn checked(state: CiState) -> FollowedPull {
    let mut pull = followed(NUMBER);
    pull.checks = vec![FollowedCheck { name: FromOutside::verbatim("ci"), state, required: true, hung: false, log_url: None }];
    pull
}

/// The job opened pull request 12 itself, as `gh pr create` reports it, with Auto land as `on`.
pub async fn opened_by_the_job(on: bool) -> (Rig, SessionId) {
    let rig = rig_placing(None);
    let id = rig.start().await;
    auto_land(&rig, &id, on).await;
    let attachment = AttachmentReport {
        kind: "pr".into(),
        target: NUMBER.to_string(),
        detail: [("created".to_string(), "true".to_string())].into(),
    };
    rig.fleet
        .report_session(SessionReport {
            harness: adapters::HOSTED_HARNESS.into(),
            session_id: id.clone(),
            fact: SessionFact::Attached { attachment },
        })
        .await
        .expect("attached");
    rig.fleet.fake_vcs().now_pull_request(Some(facts(PullRequestStanding::Open)));
    forge_ran(&rig.fleet, passed());
    (rig, id)
}

pub fn approved(state: CiState) -> FollowedPull {
    FollowedPull { approved: true, ..checked(state) }
}
