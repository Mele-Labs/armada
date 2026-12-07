//! The claim, written before the code: **a Job reads any sketch, draft or page of a Job in its own project with
//! `get_artifact`, what it holds and its page's text with it, and one of another project's Job, or from a Job in
//! none, is refused with a sentence naming both; a project's live artifacts across its Jobs read back newest first,
//! an archived one left out; and a message tagging an artifact carries its Job's title to the line.**
//! A project keeps the stable link, searchable title, contents and inferred
//! Job reference after that Job ends. Repeating backfill keeps the same link,
//! and a Job in another project cannot use it.
//! `crates/ipc/operations/get_artifact.toml`, `get_project_artifacts.toml`.

use std::sync::Arc;

use api::{HostedSessions, Refusal, Sessions};
use ipc::{ArtifactBy, ArtifactForm, ArtifactRef, GetArtifact, PartContent, SessionId, SessionTag, TagKind};

use fleet_support::session_host::{rig_placing, Rig};

use super::artifacts::{a_job, drawn, page_written, page_written_as};

/// Job `id` moved into `project`, or out of any.
async fn in_project(rig: &Rig, id: &SessionId, project: Option<&str>) {
    let mut store = rig.fleet.store().lock().await;
    let mut hosting = store.hosting(id.as_str()).expect("read").expect("hosted");
    hosting.project = project.map(str::to_string);
    store.keep_hosting(&hosting).expect("kept");
}

fn asked(by: &SessionId, job: &SessionId, artifact: &str) -> GetArtifact {
    GetArtifact { job: job.clone(), project: None, member: None, artifact: artifact.to_string(), session_id: Some(by.clone()) }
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

#[tokio::test]
async fn stable_project_link_resolves_after_repeat_backfill_and_requires_membership() {
    let rig = rig_placing(None);
    let (writer, _) = a_job(&rig).await;
    let (reader, _) = a_job(&rig).await;
    in_project(&rig, &writer, Some("p1")).await;
    in_project(&rig, &reader, Some("p1")).await;
    rig.fleet.show_sketch(None, drawn(&writer, "Shared layout")).await.unwrap();

    {
        let mut store = rig.fleet.store().lock().await;
        let mut ended = store.session(writer.as_str()).unwrap().unwrap();
        ended.state = store::SessionState::Ended;
        ended.ended_at = Some(ended.last_seen_at.clone());
        store.keep_session(&ended).unwrap();
    }
    let search = ipc::SearchProjectArtifacts {
        project: "p1".into(), words: "shared".into(), kind: Some("sketch".into()),
        tags: vec![format!("job:{}", writer.as_str())], inbox: true, session_id: Some(reader.clone()),
    };
    let first = rig.fleet.search_project_artifacts(None, search.clone()).await.unwrap();
    let again = rig.fleet.search_project_artifacts(None, search).await.unwrap();
    assert_eq!(first, again);
    let artifact = first.into_iter().next().unwrap().link.artifact;
    let request = GetArtifact {
        job: SessionId::carried(""),
        member: None,
        project: Some("p1".into()),
        artifact: artifact.clone(),
        session_id: Some(reader.clone()),
    };
    let read = rig.fleet.get_artifact(None, request.clone()).await.unwrap();
    assert_eq!(read.title, "Shared layout");
    assert_eq!(read.id, artifact);
    in_project(&rig, &reader, Some("p2")).await;
    assert!(rig.fleet.get_artifact(None, request).await.is_err());
}

#[tokio::test]
async fn separate_jobs_patch_project_document_blocks_in_commit_order() {
    let rig = rig_placing(None);
    let (writer, _) = a_job(&rig).await;
    let (reader, _) = a_job(&rig).await;
    in_project(&rig, &writer, Some("p1")).await;
    in_project(&rig, &reader, Some("p1")).await;

    let document = ipc::decode("block document", br#"{
        "title":"Wetland notes","kind":"findings","blocks":[
            {"id":"birds","type":"prose","text":"Two herons"},
            {"id":"water","type":"prose","text":"Still water"}
        ]
    }"#).unwrap();
    let page = rig.fleet.write_document(None, ipc::WriteDocument {
        name: "wetland".into(), document: Some(document), patch: None,
        changes: Vec::new(), review: false, session_id: Some(writer.clone()),
    }).await.unwrap();
    let found = rig.fleet.search_project_artifacts(None, ipc::SearchProjectArtifacts {
        project: "p1".into(), words: "wetland".into(), kind: Some("page".into()),
        tags: Vec::new(), inbox: true, session_id: Some(reader.clone()),
    }).await.unwrap();
    let link = &found[0].link;

    for (session, patch) in [
        (reader.clone(), br#"[{"op":"replace","path":"/birds/text","value":"Three herons"}]"#.as_slice()),
        (writer, br#"[{"op":"replace","path":"/water/text","value":"Rising water"}]"#.as_slice()),
        (reader.clone(), br#"[{"op":"replace","path":"/birds/text","value":"Four herons"}]"#.as_slice()),
    ] {
        rig.fleet.organise_project_artifact(None, ipc::OrganiseProjectArtifact {
            project: link.project.clone(), session_id: Some(session),
            action: ipc::ProjectArtifactAction::PatchDocument {
                artifact: link.artifact.clone(), page: page.path.clone(), patch: ipc::decode("block patch", patch).unwrap(),
            },
        }).await.unwrap();
    }
    let read = rig.fleet.get_artifact(None, GetArtifact {
        job: SessionId::carried(""), project: Some(link.project.clone()), member: None,
        artifact: link.artifact.clone(), session_id: Some(reader),
    }).await.unwrap();
    assert_eq!(read.revision, 4);
    assert!(read.pages[0].text.contains("Four herons"));
    assert!(read.pages[0].text.contains("Rising water"));
}

#[tokio::test]
async fn classic_reads_a_project_screenshot_after_its_original_file_is_gone() {
    let rig = rig_placing(None);
    let (writer, _) = a_job(&rig).await;
    in_project(&rig, &writer, Some("p1")).await;
    let path = std::path::Path::new(&rig.root).join("screenshot.png");
    let bytes = b"\x89PNG\r\n\x1a\n";
    std::fs::write(&path, bytes).unwrap();
    let path = std::fs::canonicalize(path).unwrap();
    let path = path.to_str().unwrap();
    rig.fleet.show_file(None, ipc::ShowFile {
        path: path.into(), session_id: Some(writer.clone()),
    }).await.unwrap();
    std::fs::remove_file(path).unwrap();

    let shown = rig.fleet.shown_file_read(writer.as_str(), path).await.unwrap();
    assert!(matches!(shown, api::ShownFile::Picture { media_type, bytes: kept }
        if media_type == "image/png" && kept == bytes));
}

#[tokio::test]
async fn a_job_can_share_twenty_avatar_files_under_one_project_link() {
    let rig = rig_placing(None);
    let (writer, _) = a_job(&rig).await;
    let (reader, _) = a_job(&rig).await;
    in_project(&rig, &writer, Some("p1")).await;
    in_project(&rig, &reader, Some("p1")).await;

    let mut files = Vec::new();
    for index in 0..20 {
        let extension = if index < 7 { "png" } else { "webp" };
        let name = format!("avatar-{index:02}.{extension}");
        let path = std::path::Path::new(&rig.root).join(name);
        std::fs::write(&path, [index]).unwrap();
        files.push(path.to_str().unwrap().to_string());
    }
    let share = ipc::ShareProjectFileSet {
        project: "p1".into(), title: "Crew avatars".into(), files: files.clone(), replace: None, session_id: Some(writer),
    };
    let link = rig.fleet.share_project_file_set(None, share.clone()).await.unwrap();
    let mut retry = share;
    retry.files.reverse();
    assert_eq!(rig.fleet.share_project_file_set(None, retry).await.unwrap(), link);
    for path in files {
        std::fs::remove_file(path).unwrap();
    }
    let mut request = GetArtifact {
        job: SessionId::carried(""), project: Some(link.project),
        artifact: link.artifact, session_id: Some(reader.clone()), member: None,
    };
    let whole = rig.fleet.get_artifact(None, request.clone()).await.unwrap();
    let Some(ipc::ProjectArtifactData::FileSet { members }) = whole.data else { panic!("file set") };
    assert_eq!(members.len(), 20);
    assert_eq!((&members[0].name[..], &members[0].media_type[..]), ("avatar-00.png", "image/png"));

    request.member = Some("avatar-07.webp".into());
    let one = rig.fleet.get_artifact(None, request.clone()).await.unwrap();
    assert_eq!(one.data, Some(ipc::ProjectArtifactData::FileSet {
        members: vec![ipc::ProjectArtifactFile { name: "avatar-07.webp".into(), media_type: "image/webp".into(), base64: "Bw==".into() }],
    }));
    in_project(&rig, &reader, Some("p2")).await;
    assert!(rig.fleet.get_artifact(None, request).await.is_err());
}

#[tokio::test]
async fn pages_and_takes_resolve_the_current_file_at_the_project_link() {
    let rig = rig_placing(None);
    let (publisher, _) = a_job(&rig).await;
    let (reader, at) = a_job(&rig).await;
    in_project(&rig, &publisher, Some("p1")).await;
    in_project(&rig, &reader, Some("p1")).await;

    let file = std::path::Path::new(&rig.root).join("chief officer.webp");
    std::fs::write(&file, b"old").unwrap();
    let mut share = ipc::ShareProjectFileSet {
        project: "p1".into(), title: "Crew avatars".into(), files: vec![file.to_str().unwrap().into()],
        replace: None, session_id: Some(publisher),
    };
    let link = rig.fleet.share_project_file_set(None, share.clone()).await.unwrap();
    let src = format!("{}p1/{}/chief%20officer.webp", ipc::PROJECT_ASSET_PREFIX, link.artifact);
    let address = ipc::ProjectAssetPath::parse(&src).unwrap();
    let page = page_written_as(&rig, &reader, at, &format!(
        r#"<html><head><title>Crew</title></head><body><img src="{src}"><script>const untouched="{src}";</script></body></html>"#
    )).await;
    let initial = rig.fleet.get_artifact_page(reader.clone(), page.clone(), None).await.unwrap();
    assert!(initial.html.contains("src=\"data:image/webp;base64,b2xk\""));
    assert!(initial.html.contains(&format!("const untouched=\"{src}\"")));

    let mock = |id: &str| format!(
        r#"{{"id":"{id}","title":"{id}","scene":{{"nodes":[{{"id":"m","kind":"mock","x":0,"y":0,"w":240,"html":"<img src={src}>","css":"img{{width:100px}}"}}],"edges":[]}}}}"#
    );
    let body = format!(
        r#"{{"title":"Crew layouts","session_id":"{}","part":{{"id":"crew","kind":"takes","question":"Which layout?","takes":[{},{}]}}}}"#,
        reader.as_str(), mock("left"), mock("right"),
    );
    let part = ipc::decode("crew takes", body.as_bytes()).unwrap();
    rig.fleet.add_part(None, part).await.unwrap();

    std::fs::write(&file, b"new").unwrap();
    share.replace = Some(link.artifact.clone());
    assert_eq!(rig.fleet.share_project_file_set(None, share).await.unwrap(), link);
    std::fs::remove_file(file).unwrap();
    let (kind, bytes) = rig.fleet.get_project_asset(None, address).await.unwrap();
    assert_eq!(kind, "image/webp");
    assert_eq!(bytes, b"new");

    let updated = rig.fleet.get_artifact_page(reader.clone(), page.clone(), None).await.unwrap();
    assert!(updated.html.contains("data:image/webp;base64,bmV3"));
    assert!(updated.policy.contains("img-src data:"));
    let artifacts = rig.fleet.get_job_artifacts(reader.clone()).await.unwrap();
    let takes = artifacts.iter().flat_map(|artifact| &artifact.parts).find_map(|part| match &part.content {
        PartContent::Takes { takes, .. } => Some(takes),
        _ => None,
    }).unwrap();
    assert!(takes.iter().all(|take| take.scene.as_ref().unwrap().contains("data:image/webp;base64,bmV3")));

    in_project(&rig, &reader, Some("p2")).await;
    let outside = rig.fleet.get_artifact_page(reader, page, None).await.unwrap();
    assert!(!outside.html.contains("data:image/webp;base64,bmV3"));
}

#[tokio::test]
async fn a_linked_png_member_serves_its_original_bytes_to_a_localhost_image_request() {
    use axum::body::Body;
    use axum::http::{header, Request, StatusCode};
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    // A 1×1 RGBA PNG, with its complete header, data and end chunks.
    const PNG: &[u8] = &[
        0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d,
        0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01,
        0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4, 0x89, 0x00, 0x00, 0x00,
        0x0d, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0xf8, 0xcf, 0xc0, 0xf0,
        0x1f, 0x00, 0x05, 0x00, 0x01, 0xff, 0x89, 0x99, 0x3d, 0x1d, 0x00, 0x00,
        0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
    ];
    let rig = rig_placing(None);
    let (publisher, _) = a_job(&rig).await;
    in_project(&rig, &publisher, Some("p1")).await;
    let path = std::path::Path::new(&rig.root).join("bosun.png");
    std::fs::write(&path, PNG).unwrap();
    let link = rig.fleet.share_project_file_set(None, ipc::ShareProjectFileSet {
        project: "p1".into(), title: "Crew".into(), files: vec![path.to_str().unwrap().into()],
        replace: None, session_id: Some(publisher),
    }).await.unwrap();
    std::fs::remove_file(path).unwrap();

    let app = api::router(api::Served::sharing(Arc::clone(&rig.fleet), ipc::RunId::carried("01RUN"), rig.fleet.events()));
    let url = format!("http://127.0.0.1:40000{}p1/{}/bosun.png", ipc::PROJECT_ASSET_PREFIX, link.artifact);
    let request = Request::builder().uri(&url)
        .header(header::REFERER, "http://127.0.0.1:43851/")
        .header("sec-fetch-mode", "no-cors")
        .header("sec-fetch-dest", "image")
        .body(Body::empty()).unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[header::CONTENT_TYPE], "image/png");
    assert_eq!(response.into_body().collect().await.unwrap().to_bytes().as_ref(), PNG);

    let with_origin = Request::builder().uri(&url)
        .header(header::ORIGIN, "http://127.0.0.1:43851")
        .body(Body::empty()).unwrap();
    assert_eq!(app.oneshot(with_origin).await.unwrap().status(), StatusCode::FORBIDDEN);
}
