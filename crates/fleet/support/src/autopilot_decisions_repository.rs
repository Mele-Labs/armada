//! What a running Autopilot answers that is a repository's and not one item of a Job's: a green pull
//! request, an issue the picker was unsure of and a red main. And whose Jobs it answers for: those
//! it started, or with `running` every live Job of the repository. The call is the fake.

use std::sync::Arc;

use adapter_traits::{CiState, FollowedCheck, FollowedPull, FromOutside, PullQueue, PullRequestStanding};
use api::Autopilots;
use ipc::{AutopilotDecision, AutopilotSettings, AutopilotWork};
use store::{AttachmentState, Holder, KeptAttachment, KeptPick, MainCi, MainFailedJob, MainState};
use testkit::{FakeJudge, FakeTracker, FakeTrackers};

use crate::autopilot_decisions::{item, keep, rig_calling, started, told, waiting, OLD, SURE_OF_THE_FIRST};
use crate::pull_requesting::{facts, forge_ran, passed};
use crate::session_host::{rig_fitted, Rig};

pub const NUMBER: u64 = 12;

pub fn manifest(rig: &Rig) -> String {
    rig.fleet.repositories().first().expect("served").manifest().id().as_str().to_string()
}

pub async fn holds_pull_request(rig: &Rig, id: &ipc::SessionId) {
    let at = rig.fleet.now().as_str().to_string();
    rig.fleet
        .store()
        .lock()
        .await
        .attach(
            &KeptAttachment {
                holder: Holder::session(id.as_str()),
                kind: "pr".into(),
                manifest_id: manifest(rig),
                target: NUMBER.to_string(),
                state: AttachmentState::Standing,
                detail: Default::default(),
                since: at.clone(),
                changed_at: at,
            },
            false,
        )
        .expect("attached");
}

pub fn pull(state: CiState) -> FollowedPull {
    FollowedPull {
        number: NUMBER,
        branch: FromOutside::verbatim("armada/12"),
        url: FromOutside::verbatim("https://forge.invalid/armada/pull/12"),
        author: None,
        head: Some("a".repeat(40)),
        conflicting: false,
        queue: PullQueue::Outside,
        checks: vec![FollowedCheck { name: FromOutside::verbatim("ci"), state, required: true, hung: false, log_url: None }],
        title: None,
        auto_merge: false,
        draft: false,
        approved: false,
    }
}

/// A Job holding open pull request 12, which the forge reads as `read`.
pub async fn holding(read: FollowedPull) -> (Rig, Arc<FakeJudge>, ipc::SessionId) {
    let (rig, judge) = rig_calling("choice: 1\nsure: yes\nbecause: its checks passed");
    let id = rig.start().await;
    holds_pull_request(&rig, &id).await;
    rig.fleet.fake_vcs().now_pull_request(Some(facts(PullRequestStanding::Open)));
    forge_ran(&rig.fleet, passed());
    rig.fleet.fake_vcs().main_ci.followed_by_number_are(vec![read]);
    (rig, judge, id)
}

// ---- An issue the picker was unsure of ----

pub async fn set_aside(rig: &Rig, title: &str) -> String {
    let run = rig.fleet.store().lock().await.autopilot(rig.manifest.as_str()).unwrap().expect("held").run_id;
    let pick = KeptPick {
        pick_id: "01PICK".into(),
        run_id: run,
        manifest_id: rig.manifest.as_str().to_string(),
        issue_reference: "#5".into(),
        issue_title: title.into(),
        issue_url: "no-link-resolves-this".into(),
        workflow_id: None,
        started_session: None,
        state: "set_aside".into(),
        reason: "the instruction does not say whether it covers docs".into(),
        at: OLD.into(),
    };
    rig.fleet.store().lock().await.add_autopilot_pick(&pick).expect("kept");
    pick.pick_id
}

pub const EVERY: [AutopilotDecision; 4] =
    [AutopilotDecision::Unsure, AutopilotDecision::Red, AutopilotDecision::Land, AutopilotDecision::Open];

// ---- A red main ----

pub async fn red_main(rig: &Rig, commit: &str) {
    let at = rig.fleet.now();
    let main = MainCi {
        repository: rig.root.clone(),
        base: "main".into(),
        commit: commit.into(),
        state: MainState::Red,
        read_at: at.clone(),
        red_at: Some(at),
        red_commit: Some(commit.into()),
        decided_commit: Some(commit.into()),
        newer_running: 0,
        unfinished: 0,
        failed: vec![MainFailedJob { name: "ci".into(), check: None, log_url: None, tests: vec!["reader::stops".into()] }],
        merge: None,
    };
    rig.fleet.store().lock().await.record_main_ci(&main).expect("kept");
}

pub async fn jobs_titled(rig: &Rig, title: &str) -> usize {
    let store = rig.fleet.store().lock().await;
    let found = store.find_sessions(&store::SessionSearch { manifest_id: None, state: None, text: None }).unwrap();
    found.iter().filter(|one| one.title.as_deref() == Some(title)).count()
}
