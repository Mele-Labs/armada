//! The librarian, written before the code: **it runs on a press, and Fleet never starts a run by itself while the setting says
//! `on_press`, which is what ships.** `docs/concepts/feature-catalog.md`, *Librarian*.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use api::{Features, Projects, Settings};
use ipc::{AreaSeed, FeatureSeed, LibrarianPart, LibrarianStepState, NewProject, ProjectMember, RunLibrarian, SaveSettings, SettingValue, SinceYouLooked, StopLibrarian, UpsertFeatures};
use store::{feature_link_kind, KeptFeatureLink};

use testkit::FakeJudge;

use crate::peer::Placing;
use crate::session_host::{rig_fitted, rig_placing, Rig};

pub fn rig() -> Rig {
    rig_placing(Some(Placing::nothing()))
}

pub fn a_job() -> Option<api::Caller> {
    Some(api::Caller::at("127.0.0.1:50000".parse().unwrap()))
}

/// A project holding one feature, and that feature's id.
pub async fn libraried(rig: &Rig) -> (String, String) {
    let members = Some(vec![ProjectMember { manifest_id: rig.manifest.clone(), folder: None }]);
    let project = rig.fleet.add_project(NewProject { name: "Armada".to_string(), members, place: None, values: None }).await.expect("added").projects.last().expect("the project").id.clone();
    let upsert = UpsertFeatures {
        project: project.clone(),
        areas: vec![AreaSeed { slug: "takes".into(), title: "Takes".into() }],
        features: vec![FeatureSeed {
            slug: "voting-on-takes".into(),
            area: "takes".into(),
            title: "Voting on takes".into(),
            summary: "One line.".into(),
            state: None,
            paths: vec!["crates/pages/voting".into()],
            entry_points: Vec::new(),
            manifest_id: None,
        }],
    };
    rig.fleet.upsert_features(None, upsert).await.expect("kept");
    let feature = rig.fleet.store().lock().await.feature_named(&project, "voting-on-takes").expect("read").expect("held").id;
    (project, feature)
}

/// Fleet saw pull request `number` merge at `at`, touching the feature.
pub async fn merged(rig: &Rig, feature: &str, number: u64, at: &str) {
    let link = KeptFeatureLink {
        feature_id: feature.to_string(),
        kind: feature_link_kind::MERGE.to_string(),
        target: number.to_string(),
        job: String::new(),
        title: String::new(),
        gist: String::new(),
        gist_by: String::new(),
        state: String::new(),
        via: "detector".to_string(),
        at: at.to_string(),
    };
    rig.fleet.store().lock().await.put_feature_link(&link).expect("kept");
}

pub async fn set(rig: &Rig, key: &str, value: SettingValue) {
    let changes: BTreeMap<String, Option<SettingValue>> = [(key.to_string(), Some(value))].into_iter().collect();
    rig.fleet.save_settings(SaveSettings { changes }).await.expect("saved");
}

pub async fn runs_kept(rig: &Rig, project: &str) -> u64 {
    rig.fleet.store().lock().await.librarian_run_count(project).expect("read")
}

// The since_you_looked part: one paragraph from the facts, spent from the night's share.

pub const WORDS: &str = "Voting on takes changed with two merged pull requests. One feature waits on the owner.";

/// A rig whose small model answers `answer`, and the model that was asked.
pub fn rig_saying(answer: &str) -> (Rig, Arc<FakeJudge>) {
    rig_judged(FakeJudge::saying(answer))
}

pub fn rig_judged(judge: FakeJudge) -> (Rig, Arc<FakeJudge>) {
    let judge = Arc::new(judge);
    let planted = Arc::clone(&judge);
    let rig = rig_fitted(move |fittings| {
        fittings.peers = Placing::nothing();
        fittings.judge = planted;
    });
    (rig, judge)
}

pub async fn pressed(rig: &Rig, project: &str) -> ipc::LibrarianRan {
    rig.fleet.run_librarian(None, RunLibrarian { project: project.to_string() }).await.expect("ran")
}

pub async fn the_page(rig: &Rig, project: &str, since: &str) -> SinceYouLooked {
    rig.fleet.get_since_you_looked(None, Some(project.to_string()), since.to_string()).await.expect("read")
}

// The steps a run takes, listed before a press and told as each one moves. The sketch "Catch up shows its steps".

/// The steps the listing names now: `(id, model, detail)`.
pub async fn steps_listed(rig: &Rig, project: &str) -> Vec<(String, bool, String)> {
    let state = rig.fleet.list_features(None, Some(project.to_string())).await.expect("listed").librarian;
    state.steps.into_iter().map(|step| (step.id, step.model, step.detail)).collect()
}

/// What `librarian.step` told since the last drain: `(step, state, said)`, each checked against `project`.
pub async fn steps_told(watching: &mut api::Subscription, project: &str) -> Vec<(String, LibrarianStepState, String)> {
    let mut told = Vec::new();
    while let Ok(Some(api::Next::Send(delivered))) = tokio::time::timeout(Duration::from_millis(300), watching.next()).await {
        if let ipc::Event::LibrarianStep(moved) = delivered.event {
            assert_eq!(moved.project, project);
            told.push((moved.step, moved.state, moved.said));
        }
    }
    told
}

pub fn step(id: &str, state: LibrarianStepState, said: &str) -> (String, LibrarianStepState, String) {
    (id.to_string(), state, said.to_string())
}

/// A section a Job wrote of the feature at `at`.
pub async fn section_written(rig: &Rig, feature: &str, at: &str) {
    let kept = store::KeptSection { feature_id: feature.to_string(), section: "test".into(), text: "Run it.".into(), job: "j1".into(), written_at: at.to_string(), at_commit: String::new() };
    rig.fleet.store().lock().await.put_feature_section(&kept).expect("kept");
}
