//! The feature library, written before the code: **a Job that changed a feature's files owes that feature's sections
//! before it ends, and what it owes is named.** Files are mapped by prefix, longest first; a section reads as stale
//! since the first other Job's merge that changed a file of its feature; a condensed page keeps its head and loses its
//! tail when over the cap.

use api::{Features, HostedSessions, Projects, Sessions};
use ipc::{
    AreaSeed, FeatureSectionKind, FeatureSectionText, FeatureSeed, NewProject, ProjectMember, SessionId, StartSession, UpsertFeatures,
    WriteFeatureSections,
};
use store::{AttachmentState, Holder, KeptAttachment, KeptFeatureMerge};

use crate::agent_starts::Rig;
use fleet::clashing::Who;
use fleet::feature_library::brief::BriefFacts;

pub const VOTING: &str = "voting-on-takes";
pub const SOMEWHERE: &str = "crates/pages/voting";

pub fn feature(id: &str, slug: &str, paths: &[&str]) -> store::KeptFeature {
    store::KeptFeature {
        id: id.to_string(),
        project: "p1".to_string(),
        area: "takes".to_string(),
        slug: slug.to_string(),
        title: slug.to_string(),
        summary: "one line".to_string(),
        state: "seeded".to_string(),
        manifest_id: String::new(),
        entry_points: Vec::new(),
        paths: paths.iter().map(|one| one.to_string()).collect(),
        position: 0,
        added_at: "2026-11-16T09:00:00.000Z".to_string(),
    }
}

pub fn section(job: &str, at: &str) -> store::KeptSection {
    store::KeptSection { feature_id: "a".into(), section: "test".into(), text: "t".into(), job: job.into(), written_at: at.into(), at_commit: String::new() }
}

pub fn merge(number: u64, at: &str, job: &str, files: &[&str]) -> KeptFeatureMerge {
    KeptFeatureMerge {
        manifest_id: "m1".into(),
        number,
        merged_at: at.into(),
        at_commit: String::new(),
        job: job.into(),
        files: files.iter().map(|one| one.to_string()).collect(),
    }
}

pub fn facts() -> BriefFacts {
    BriefFacts {
        slug: VOTING.into(),
        title: "Voting on takes".into(),
        area: "Takes".into(),
        current_as_of: Some((812, "2026-11-14".into())),
        stale: vec![("test".into(), 815)],
        jobs_now: vec!["Add rank votes".into()],
        elsewhere: Vec::new(),
        entry_points: (1..=8).map(|n| format!("crates/votes/file{n}.rs:{n}")).collect(),
        test: Some("armada check test page_votes".into()),
        bugs: (1..=5).map(|n| format!("bug {n}")).collect(),
        runs: Some("A page declares a vote, a cast is read off the revision.".into()),
        designs: vec!["Vote results sketch".into()],
        debt: Some("Score votes are untested.".into()),
    }
}

// What follows runs a Job through the library against a real store.

pub async fn a_project(rig: &Rig) -> String {
    let members = Some(vec![ProjectMember { manifest_id: rig.manifest.clone(), folder: None }]);
    let new = NewProject { name: "Shop".to_string(), members, place: None, values: None };
    rig.fleet.add_project(new).await.expect("added").projects.last().expect("the project").id.clone()
}

pub async fn an_agent_for(rig: &Rig, project: &str) -> SessionId {
    let start = StartSession {
        harness: None,
        project: Some(project.to_string()),
        manifest_id: rig.manifest.clone(),
        title: Some("Add rank votes".into()),
        model: None,
        effort: None,
        mode: None,
        root: None,
        fork: None,
        request: None,
        after: None,
        held: false,
        project_rows: Vec::new(),
        on_your_words: None,
        workflow: None,
    };
    let id = rig.fleet.start_session(start).await.expect("started").id;
    rig.send(&id, "go on").await;
    rig.stand_in.init(0);
    id
}

pub fn seeded(project: &str) -> UpsertFeatures {
    let feature = |slug: &str, area: &str, paths: &[&str]| FeatureSeed {
        slug: slug.to_string(),
        area: area.to_string(),
        title: slug.to_string(),
        summary: "One line.".to_string(),
        state: None,
        paths: paths.iter().map(|one| one.to_string()).collect(),
        entry_points: Vec::new(),
        manifest_id: None,
    };
    UpsertFeatures {
        project: project.to_string(),
        areas: vec![AreaSeed { slug: "takes".into(), title: "Takes".into() }],
        features: vec![feature(VOTING, "takes", &[SOMEWHERE]), feature("page-actions", "takes", &["crates/pages/actions"])],
    }
}

/// The Job's commit named `slugs` in its `Feature:` line, and Fleet's commit gate let it through.
pub async fn named(rig: &Rig, id: &SessionId, slugs: &str) {
    let command = format!("git commit -m \"Work\" -m \"Feature: {slugs}\"");
    assert!(rig.fleet.check_commit_feature(commit_of(id, &command, &[])).await.expect("asked").allowed);
}

/// The Job wrote `path` in the rig's repository, and Fleet filed it.
pub async fn wrote(rig: &Rig, id: &SessionId, path: &str) {
    rig.fleet.writes().wrote(&Who::Session(id.as_str().to_string()), rig.manifest.as_str(), [path.to_string()], &rig.fleet.now());
    rig.fleet.feature_writes_filed().await;
}

pub async fn pushed(rig: &Rig, id: &SessionId, pull: &str) {
    let now = rig.fleet.now().as_str().to_string();
    let row = KeptAttachment {
        holder: Holder::session(id.as_str()),
        kind: fleet::pull_requesting::PR.into(),
        manifest_id: rig.manifest.as_str().to_string(),
        target: pull.to_string(),
        state: AttachmentState::Standing,
        detail: Default::default(),
        since: now.clone(),
        changed_at: now,
    };
    rig.fleet.store().lock().await.attach(&row, false).expect("attached");
}

/// The Job stands in pool slot `slot`, as the ledger holds it.
pub async fn held_slot(rig: &Rig, id: &SessionId, slot: &str) {
    let now = rig.fleet.now().as_str().to_string();
    let row = KeptAttachment {
        holder: Holder::session(id.as_str()),
        kind: "slot".into(),
        manifest_id: rig.manifest.as_str().to_string(),
        target: slot.to_string(),
        state: AttachmentState::Standing,
        detail: Default::default(),
        since: now.clone(),
        changed_at: now,
    };
    rig.fleet.store().lock().await.attach(&row, false).expect("attached");
}

pub fn write_all(id: &SessionId, feature: &str, sections: &[FeatureSectionKind]) -> WriteFeatureSections {
    WriteFeatureSections {
        feature: feature.to_string(),
        sections: sections.iter().map(|section| FeatureSectionText { section: *section, text: format!("The {} text.", section.name()) }).collect(),
        glossary: Vec::new(),
        gists: Vec::new(),
        project: None,
        session_id: Some(id.clone()),
    }
}

pub fn refused(result: Result<ipc::SessionRecord, api::Refusal>) -> (String, String) {
    match result.expect_err("refused") {
        api::Refusal::IllegalMove(why) | api::Refusal::Unacceptable(why) => (why.code.to_string(), why.message),
        other => panic!("{other:?}"),
    }
}

/// The features `id`'s row carries, as `list_sessions` answers it.
pub async fn features_on_record(rig: &Rig, id: &SessionId) -> Vec<ipc::SessionFeature> {
    let listed = rig.fleet.list_sessions(None, None, None).await.expect("listed").sessions;
    listed.into_iter().find(|one| &one.id == id).expect("the Job").features
}

// What follows hands a Job the pages of the features it works in.

pub fn hand(id: &SessionId, agent: Option<&str>, paths: &[&str], brief: Option<&str>) -> ipc::HandOverFeatures {
    ipc::HandOverFeatures {
        session_id: id.clone(),
        agent_id: agent.map(str::to_string),
        paths: paths.iter().map(|one| one.to_string()).collect(),
        brief: brief.map(str::to_string),
    }
}

// What follows holds a commit to naming its feature, for the Jobs started after the catalog was seeded.

pub fn commit_of(id: &SessionId, command: &str, files: &[&str]) -> ipc::CheckCommitFeature {
    ipc::CheckCommitFeature { session_id: id.clone(), command: command.to_string(), files: files.iter().map(|one| one.to_string()).collect() }
}

// What follows files the sketches, pages, walks and drafts that name features.

pub fn made(form: &str, slugs: &str) -> std::collections::BTreeMap<String, String> {
    [("form", form), ("feature", slugs), ("title", "Vote results")].into_iter().map(|(key, word)| (key.to_string(), word.to_string())).collect()
}

/// The Job claims done, which `all_done` always takes, and the features it owes sections of as its card's rows,
/// one `slug: sections` line each. Empty where it owes none.
pub async fn owed_rows(rig: &Rig, id: &ipc::SessionId) -> String {
    let done = ipc::AllDone { session_id: Some(id.clone()), summary: None, sign_off: None };
    rig.fleet.all_done(crate::agent_starts::caller(), done).await.expect("the claim is taken");
    let claim = crate::done_claims::claim(&rig.fleet, id).await.expect("a claim");
    crate::done_claims::rows(&claim, ipc::OpenFactKind::FeatureSections).join("\n")
}
