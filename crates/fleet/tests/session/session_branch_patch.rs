//! `get_session_branch_patch`: a Job's branch as one patch, for its Changes tab before any pull
//! request exists. **No terminal and no agent**: a Job started on the session-host rig, its lease branch
//! written to its hosting record, and the patch asked through the route's own trait method.

use api::{HostedSessions, Refusal};
use ipc::SessionId;
use testkit::FakeWorkProduct;

use fleet_support::session_host::{rig_fitted, Rig};

const PATCH: &str = "diff --git a/one.rs b/one.rs\n--- a/one.rs\n+++ b/one.rs\n@@ -1 +1 @@\n-old\n+new\n";

/// A rig whose work product shows `PATCH`.
fn rig() -> Rig {
    rig_fitted(|fittings| fittings.work = std::sync::Arc::new(FakeWorkProduct::changed(&[]).showing(PATCH)))
}

/// The Job holds `branch`, as a Job in a slot does.
async fn holds_branch(rig: &Rig, id: &SessionId, branch: &str) {
    let mut store = rig.fleet.store().lock().await;
    let mut hosting = store.hosting(id.as_str()).expect("reads").expect("hosted");
    hosting.lease_branch = Some(branch.to_string());
    store.keep_hosting(&hosting).expect("kept");
}

/// A 422 `fleet.no_such_session` for a Job Fleet does not host, as every hosted route answers it.
#[tokio::test]
async fn a_job_nobody_started_has_no_branch_patch() {
    let rig = rig();
    let refusal = rig.fleet.get_session_branch_patch(SessionId::carried("bp-nobody")).await.expect_err("refused");
    assert_eq!(refusal.error().code.as_str(), "fleet.no_such_session");
    assert!(matches!(refusal, Refusal::Unacceptable(_)), "a 422 as the operation says: {refusal:?}");
}

#[tokio::test]
async fn a_job_holding_no_branch_is_refused_as_holding_no_worktree() {
    let rig = rig();
    let id = rig.start().await;
    let refusal = rig.fleet.get_session_branch_patch(id).await.expect_err("refused");
    assert!(matches!(refusal, Refusal::IllegalMove(_)), "{refusal:?}");
    assert_eq!((refusal.status(), refusal.error().code.as_str()), (409, "fleet.session_no_worktree"));
}

#[tokio::test]
async fn a_job_holding_a_branch_answers_its_branch_and_the_patch_of_its_work() {
    let rig = rig();
    let id = rig.start().await;
    holds_branch(&rig, &id, "armada/a-job").await;

    let answered = rig.fleet.get_session_branch_patch(id).await.expect("answered");

    assert_eq!(answered.branch, "armada/a-job");
    assert_eq!(answered.patch, PATCH);
    assert!(!answered.cut, "a short patch is not cut");
}
