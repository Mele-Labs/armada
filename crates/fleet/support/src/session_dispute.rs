//! A hosted job saying a Fleet notice was wrong, and the review job in Armada that settles it.
//!
//! **The acceptance case is the real one**: the subagent-spend notice fired on a job whose reading
//! agents were already on sonnet, and the agent said so.

use std::sync::Arc;

use api::{HostedSessions, Sessions};
use config::Manifest;
use ipc::{DisputeFleet, DisputeSpotted, SessionId, SessionRow, SessionVoice};

use testkit::FakeJudge;

use crate::agent_starts::kind;
use crate::daemon::workflow_named;
use crate::session_host::{eventually, rig_fitted, Rig};
use fleet::session_host::dispute_review::NAMING;

pub const NOTICE: &str = "Subagents burned 5.0 units in your last hour, 87% of it, on opus. Pass model sonnet on reading and searching agents.";
pub const WHY: &str = "My reading agents already run on sonnet; the opus spend is the two building agents, which the rules say run on the job's own model.";
pub const BEFORE: &str = "Dispatched two sonnet readers and two opus builders.";
pub const AFTER: &str = "That notice is wrong: the readers are on sonnet already.";

/// A rig serving Armada's own repository, holding the `bug` workflow, with dispute reviews on.
pub async fn serving_armada() -> Rig {
    serving("armada").await
}

pub async fn serving(manifest: &str) -> Rig {
    serving_fitted(manifest, |_| {}).await
}

/// `features.disputeReviews`, saved as a person saves it.
pub async fn reviews_switched(rig: &Rig, on: bool) {
    let save = ipc::SaveSettings {
        changes: std::collections::BTreeMap::from([("features.disputeReviews".to_string(), Some(ipc::SettingValue::Bool(on)))]),
    };
    api::Settings::save_settings(rig.fleet.as_ref(), save).await.expect("saved");
}

/// [`serving`] over fittings the test changes first.
pub async fn serving_fitted(
    manifest: &str,
    fit: impl FnOnce(&mut fleet::daemon::Fittings),
) -> Rig {
    let manifest = Manifest::parse(
        std::path::Path::new("armada.yml"),
        &format!("version: 1\nid: {manifest}\n"),
    )
    .expect("a manifest");
    let rig = rig_fitted(|fittings| {
        fit(fittings);
        let starting = fittings.starting();
        starting.manifest = manifest;
        starting.workflows = ["bug", "feature"]
            .into_iter()
            .map(workflow_named)
            .map(|workflow| (workflow.id().clone(), workflow))
            .collect();
    });
    reviews_switched(&rig, true).await;
    rig
}

/// The agent's text, as a row of its thread.
pub async fn agent_said(rig: &Rig, id: &SessionId, process: usize, text: &str) {
    rig.stand_in.finishes(process, text);
    eventually(|| async {
        rig.rows(id).await.iter().any(|row| {
            matches!(row, SessionRow::Message { from: SessionVoice::Agent, text: said, .. } if said == text)
        })
    })
    .await;
}

/// A job that has worked a turn, been sent `notice` by Fleet, and answered it.
pub async fn told(rig: &Rig, notice: &str) -> SessionId {
    told_answering(rig, notice, Some(AFTER)).await
}

/// A job that has worked a turn and been sent `notice` by Fleet, answering `after` where there is one.
pub async fn told_answering(rig: &Rig, notice: &str, after: Option<&str>) -> SessionId {
    let id = rig.start_titled(Some("Build the dispute call")).await;
    rig.send(&id, "Build the dispute call").await;
    rig.stand_in.init(0);
    agent_said(rig, &id, 0, BEFORE).await;
    assert!(rig.fleet.told_by_fleet(id.as_str(), notice, ipc::Notice::SlotStranded).await.expect("told"));
    if let Some(after) = after {
        agent_said(rig, &id, 0, after).await;
    }
    id
}

pub fn disputing(id: &SessionId, why: &str) -> DisputeFleet {
    DisputeFleet { why: why.to_string(), notice_words: None, session_id: Some(id.clone()) }
}

/// [`disputing`] naming the notice by `words`, its opening words as the agent read them.
pub fn disputing_named(id: &SessionId, why: &str, words: &str) -> DisputeFleet {
    DisputeFleet { notice_words: Some(words.to_string()), ..disputing(id, why) }
}

/// Every job on the ledger but `but`.
pub async fn others(rig: &Rig, but: &SessionId) -> Vec<store::KeptSession> {
    let store = rig.fleet.store().lock().await;
    let all = store.find_sessions(&store::SessionSearch::default()).expect("the ledger");
    all.into_iter().filter(|one| one.id != but.as_str()).collect()
}

/// The first message of `review`'s thread.
pub async fn brief_of(rig: &Rig, review: &str) -> String {
    let rows = rig.rows(&SessionId::carried(review)).await;
    rows.iter()
        .find_map(|row| match row {
            SessionRow::Message { text, .. } => Some(text.clone()),
            _ => None,
        })
        .expect("a first message")
}

pub async fn record_of(rig: &Rig, id: &str) -> ipc::SessionRecord {
    Arc::clone(&rig.fleet).get_session(SessionId::carried(id)).await.expect("read").session
}

/// The title of the one job a dispute of [`NOTICE`] started, the rig's model answering as `judge` does.
pub async fn review_titled(judge: FakeJudge) -> (Option<String>, Arc<FakeJudge>) {
    let judge = Arc::new(judge);
    let planted = Arc::clone(&judge);
    let rig = serving_fitted("armada", move |fittings| fittings.judge = planted).await;
    let id = told(&rig, NOTICE).await;
    let disputed = Arc::clone(&rig.fleet).dispute_fleet(None, disputing(&id, WHY)).await.expect("disputed");
    let review = disputed.review_session_id.expect("a review job");
    let kept = rig.fleet.store().lock().await.session(&review).unwrap().expect("kept");
    (kept.title, judge)
}

pub const LATER: &str = "slot-3 is 4 commits behind the base. Merge main into the branch before the next push.";

/// The row id of the Fleet message that reads `text`.
pub fn row_reading(rows: &[SessionRow], text: &str) -> String {
    rows.iter()
        .find_map(|row| match row {
            SessionRow::Message { id, text: said, .. } if said == text => Some(id.clone()),
            _ => None,
        })
        .expect("the notice row")
}

/// The notice row the job's one `disputed` row names.
pub fn disputed_row(rows: &[SessionRow]) -> String {
    rows.iter()
        .find_map(|row| match row {
            SessionRow::Disputed { notice, .. } => Some(notice.clone()),
            _ => None,
        })
        .expect("a disputed row")
}

/// A job told [`NOTICE`] and then [`LATER`], so its latest notice is not the first.
pub async fn told_twice(rig: &Rig) -> SessionId {
    let id = told(rig, NOTICE).await;
    assert!(rig.fleet.told_by_fleet(id.as_str(), LATER, ipc::Notice::SlotStranded).await.expect("told"));
    id
}

pub const SENT_BACK: &str = "Your reply names what the owner owes, and the armada waiting_for list does not hold it:\n- Approve PR #2415\nPut each in waiting_for with its own id, one short line and an act, passing session_id S1, then end the turn. Do not repeat them as a table.";
