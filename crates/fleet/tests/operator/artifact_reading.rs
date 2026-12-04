//! The claim, written before the code: **a Job reads any sketch, draft or page of a Job in its own project with
//! `get_artifact`, what it holds and its page's text with it, and one of another project's Job, or from a Job in
//! none, is refused with a sentence naming both; a project's live artifacts across its Jobs read back newest first,
//! an archived one left out; and a message tagging an artifact carries its Job's title to the line.**
//! `crates/ipc/operations/get_artifact.toml`, `get_project_artifacts.toml`.

use std::sync::Arc;

use api::{HostedSessions, Refusal, Sessions};
use ipc::{ArtifactBy, ArtifactForm, ArtifactRef, GetArtifact, PartContent, SessionId, SessionTag, TagKind};

use fleet_support::session_host::{rig_placing, Rig};

use super::artifacts::{a_job, drawn, page_written};

/// Job `id` moved into `project`, or out of any.
async fn in_project(rig: &Rig, id: &SessionId, project: Option<&str>) {
    let mut store = rig.fleet.store().lock().await;
    let mut hosting = store.hosting(id.as_str()).expect("read").expect("hosted");
    hosting.project = project.map(str::to_string);
    store.keep_hosting(&hosting).expect("kept");
}

fn asked(by: &SessionId, job: &SessionId, artifact: &str) -> GetArtifact {
    GetArtifact { job: job.clone(), artifact: artifact.to_string(), session_id: Some(by.clone()) }
}

async fn title_of(rig: &Rig, id: &SessionId) -> String {
    rig.fleet.store().lock().await.session(id.as_str()).expect("read").expect("known").title.unwrap_or_else(|| id.as_str().to_string())
}

#[tokio::test]
async fn a_job_reads_a_sketch_and_a_page_of_other_jobs_in_its_project() {
    let rig = rig_placing(None);
    let (drawing, _) = a_job(&rig).await;
    let (writing, at) = a_job(&rig).await;
    let (reader, _) = a_job(&rig).await;
    for one in [&drawing, &writing, &reader] {
        in_project(&rig, one, Some("p1")).await;
    }
    rig.fleet.show_sketch(None, drawn(&drawing, "Bay layout")).await.unwrap();
    let path = page_written(&rig, &writing, at).await;
    let page = rig.fleet.page_home(writing.as_str(), &path);

    let sketch = rig.fleet.get_artifact(None, asked(&reader, &drawing, "sketch:Bay layout")).await.expect("read");
    assert_eq!(
        (sketch.job.as_str(), sketch.job_title.as_str(), sketch.id.as_str(), sketch.title.as_str(), sketch.form, sketch.revision),
        (drawing.as_str(), title_of(&rig, &drawing).await.as_str(), "sketch:Bay layout", "Bay layout", ArtifactForm::Sketch, 1)
    );
    assert!(matches!(&sketch.parts[0].content, PartContent::Drawing { scene } if scene.contains("\"Bay\"")), "{:?}", sketch.parts);
    assert!(sketch.pages.is_empty());

    let read = rig.fleet.get_artifact(None, asked(&reader, &writing, &page)).await.expect("read");
    assert_eq!((read.form, read.title.as_str()), (ArtifactForm::Page, "Lease expiry"));
    assert_eq!(read.pages.len(), 1, "{:?}", read.pages);
    assert_eq!(read.pages[0].path, page);
    assert!(read.pages[0].text.contains("<p>Findings.</p>"), "{}", read.pages[0].text);
}

#[tokio::test]
async fn a_job_of_another_project_or_from_a_job_in_none_is_refused_with_a_sentence() {
    let rig = rig_placing(None);
    let (drawing, _) = a_job(&rig).await;
    let (elsewhere, _) = a_job(&rig).await;
    let (loose, _) = a_job(&rig).await;
    in_project(&rig, &drawing, Some("p1")).await;
    in_project(&rig, &elsewhere, Some("p2")).await;
    rig.fleet.show_sketch(None, drawn(&drawing, "Bay layout")).await.unwrap();

    for reader in [&elsewhere, &loose] {
        let Err(Refusal::Unacceptable(refused)) = rig.fleet.get_artifact(None, asked(reader, &drawing, "sketch:Bay layout")).await else {
            panic!("another project's Job is refused");
        };
        assert_eq!(refused.code, "fleet.artifact_other_project");
        assert!(refused.message.contains("is in p1") && refused.message.contains("own project's Jobs only"), "{}", refused.message);
    }
    // A Job in no project still reads its own.
    in_project(&rig, &drawing, None).await;
    assert!(rig.fleet.get_artifact(None, asked(&drawing, &drawing, "sketch:Bay layout")).await.is_ok());
}

#[tokio::test]
async fn a_projects_live_artifacts_read_back_newest_first_across_its_jobs_and_an_archived_one_is_left_out() {
    let rig = rig_placing(None);
    let (drawing, _) = a_job(&rig).await;
    let (writing, at) = a_job(&rig).await;
    let (outside, _) = a_job(&rig).await;
    in_project(&rig, &drawing, Some("p1")).await;
    in_project(&rig, &writing, Some("p1")).await;
    in_project(&rig, &outside, Some("p2")).await;
    rig.fleet.show_sketch(None, drawn(&drawing, "Old layout")).await.unwrap();
    rig.fleet.show_sketch(None, drawn(&outside, "Not this project")).await.unwrap();
    let path = page_written(&rig, &writing, at).await;
    let page = rig.fleet.page_home(writing.as_str(), &path);

    let listed = rig.fleet.get_project_artifacts("p1".into()).await.expect("listed");
    let read: Vec<(&str, &str, ArtifactForm, &str)> =
        listed.iter().map(|one| (one.job.as_str(), one.id.as_str(), one.form, one.title.as_str())).collect();
    assert_eq!(
        read,
        [(writing.as_str(), page.as_str(), ArtifactForm::Page, "Lease expiry"), (drawing.as_str(), "sketch:Old layout", ArtifactForm::Sketch, "Old layout")]
    );
    assert_eq!(listed[1].job_title, title_of(&rig, &drawing).await);
    assert!(listed[0].at >= listed[1].at);

    let archive = ArtifactRef { artifact: "sketch:Old layout".into(), session_id: Some(drawing.clone()) };
    Arc::clone(&rig.fleet).archive_artifact(None, ArtifactBy::Owner, archive).await.expect("archived");
    let listed = rig.fleet.get_project_artifacts("p1".into()).await.expect("listed");
    assert_eq!(listed.iter().map(|one| one.id.as_str()).collect::<Vec<_>>(), [page.as_str()]);
    assert!(rig.fleet.get_project_artifacts("nowhere".into()).await.expect("listed").is_empty());
}

#[tokio::test]
async fn a_tagged_artifact_carries_its_jobs_title_to_the_line() {
    let rig = rig_placing(None);
    let (drawing, _) = a_job(&rig).await;
    let tag = SessionTag { kind: TagKind::Artifact, id: format!("{}/sketch:Bay layout", drawing.as_str()), title: "Bay layout".into(), url: None };
    let addressed = rig.fleet.addressed(&[tag]).await.expect("addressed");
    let title = title_of(&rig, &drawing).await;
    assert_eq!(addressed[0].1.as_deref(), Some(title.as_str()));
    let line = fleet::session_host::mention_line(&addressed).expect("a line");
    assert!(line.contains(&format!("of the Job \"{title}\"")), "{line}");
}
