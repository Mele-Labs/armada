//! Backfill project storage from the ledger, including records of ended Jobs.

use std::path::Path;

use api::Refusal;
use base64::Engine as _;
use ipc::{ArtifactForm, ArtifactRead, Instant, PartContent, ProjectArtifactData, SessionId, SessionRow};
use store::{Holder, KeptAttachment, KeptAttachmentVersion};

use crate::daemon::Fleet;

impl Fleet {
    pub(super) async fn capture_project_artifacts(&self, project: &str) -> Result<(), Refusal> {
        for (title, job) in self.project_artifact_jobs(project).await? {
            if self.mac_holding(&job).await.is_some() {
                continue;
            }
            let stamp = self.store().lock().await.project_artifact_source_stamp(project, &job)
                .map_err(|why| self.ledger_fault(why))?;
            if let Some(stamp) = stamp {
                self.capture_job_project_artifacts(project, &job, &title).await?;
                self.store().lock().await.finish_project_artifact_import(project, &job, &stamp)
                    .map_err(|why| self.ledger_fault(why))?;
            }
        }
        Ok(())
    }

    async fn capture_job_project_artifacts(&self, project: &str, job: &str, title: &str) -> Result<(), Refusal> {
        let (attachments, versions, plan, quizzes, graphs, feeds, components, pictures) = {
            let store = self.store().lock().await;
            (
                store.attachments_of(&Holder::session(job)).map_err(|why| self.ledger_fault(why))?,
                store.attachment_versions(&Holder::session(job)).map_err(|why| self.ledger_fault(why))?,
                store.session_plan(job).map_err(|why| self.ledger_fault(why))?,
                store.quiz_rounds(job, None, false).map_err(|why| self.ledger_fault(why))?,
                store.graphs_of(job).map_err(|why| self.ledger_fault(why))?,
                store.graph_feeds(job).map_err(|why| self.ledger_fault(why))?,
                store.component_proposals_by(job).map_err(|why| self.ledger_fault(why))?,
                store.feature_pictures_by_job(job).map_err(|why| self.ledger_fault(why))?,
            )
        };
        let artifacts = self.artifacts_unfolded(job).await?;
        let mut folded = self.job_artifacts(job).await?.into_iter()
            .map(|artifact| (artifact.id.clone(), artifact)).collect::<std::collections::BTreeMap<_, _>>();
        let mut drafts = std::collections::BTreeMap::new();
        if artifacts.iter().any(|one| one.form == ArtifactForm::Draft && one.revisions.len() > 1) {
            for row in self.rows_of(job).await? {
                if let SessionRow::Draft { id, text, .. } = row {
                    drafts.insert(id, text);
                }
            }
        }
        for artifact in artifacts {
            let Some(at) = artifact.revisions.last().map(|revision| revision.at.clone()) else { continue };
            let archive = artifact.archived.as_ref().map(|archive| archive.at.clone());
            let attachment = attachments.iter().find(|attachment| attachment.target == artifact.id);
            let revisions = artifact.revisions.clone();
            let view = folded.remove(&artifact.id).unwrap_or(artifact);
            let read = self.artifact_content(job, title.to_string(), view).await;
            if let Some(attachment) = attachment {
                let history = versions.iter().filter(|version| version.kind == "artifact" && version.target == attachment.target);
                self.capture_artifact_history(project, &read, attachment, history, &revisions, &drafts).await?;
            }
            let id = self.import_project_view(project, &read, &at).await?;
            if let Some(attachment) = attachment {
                self.capture_artifact_tags(project, &id, attachment).await?;
            }
            if let Some(archive) = archive {
                let at = millis(&archive);
                self.store().lock().await.archive_project_artifact(project, &id, at).map_err(|why| self.ledger_fault(why))?;
            }
        }
        if let Some(plan) = plan {
            self.capture_project_plan(project, job, title, &plan).await?;
        }
        for round in quizzes {
            let snapshot = QuizSnapshot {
                number: round.number,
                questions: raw_json(&round.questions),
                left: raw_json(&round.left),
                answers: round.answers.as_deref().and_then(raw_json),
                summary: round.summary,
                ending: round.ending.as_deref().and_then(raw_json),
            };
            let json = serialised(self, &snapshot)?;
            let key = format!("quiz:{}", round.id);
            let at = round.answered_at.as_deref().unwrap_or(&round.asked_at);
            self.capture_project_data(project, job, title, &key, &round.quiz, at, ProjectArtifactData::Quiz { json }).await?;
        }
        self.capture_project_graph_snapshots(project, job, title, graphs, &feeds, None).await?;
        for component in components.into_iter().filter(|component| component.project == project) {
            let id = format!("component:{}", component.name);
            let read = ArtifactRead {
                job: SessionId::carried(job), job_title: title.into(), id,
                title: component.name.clone(), form: ArtifactForm::Draft, revision: 1,
                parts: Vec::new(), pages: Vec::new(),
                data: Some(ProjectArtifactData::Component { json: component.entry }),
            };
            let id = self.import_project_view(project, &read, &Instant::carried(component.proposed_at)).await?;
            self.store().lock().await.add_project_artifact_tag(project, &id, &format!("component:{}", component.name))
                .map_err(|why| self.ledger_fault(why))?;
        }
        if !pictures.is_empty() {
            let features = self.store().lock().await.features_in(project).map_err(|why| self.ledger_fault(why))?;
            for picture in pictures.into_iter().filter(|picture| picture.project == project) {
                let source = crate::feature_library::pictures::folder(&self.host().home).join(&picture.file);
                let key = format!("feature-picture:{}", picture.id);
                let slug = features.iter().find(|feature| feature.id == picture.feature_id).map(|feature| feature.slug.as_str());
                let heading = if !picture.screen.is_empty() { &picture.screen } else { &picture.url };
                let feature = slug.map(|slug| format!("feature:{slug}"));
                let already = self.store().lock().await.project_artifact_id(project, job, &key)
                    .map_err(|why| self.ledger_fault(why))?;
                let id = if let Some(id) = already {
                    id
                } else {
                    let Ok(bytes) = tokio::fs::read(source).await else { continue };
                    let read = ArtifactRead {
                        job: SessionId::carried(job), job_title: title.into(), id: key, title: heading.into(),
                        form: ArtifactForm::Draft, revision: 1, parts: Vec::new(), pages: Vec::new(),
                        data: Some(ProjectArtifactData::File {
                            media_type: "image/png".into(), base64: base64::engine::general_purpose::STANDARD.encode(bytes),
                        }),
                    };
                    self.import_project_view(project, &read, &Instant::carried(&picture.taken_at)).await?
                };
                if let Some(feature) = feature {
                    let mut store = self.store().lock().await;
                    if let Some(removed) = picture.removed_at {
                        store.remove_project_artifact_tag(project, &id, &feature, millis(&Instant::carried(removed)))
                            .map_err(|why| self.ledger_fault(why))?;
                    } else {
                        store.add_project_artifact_tag(project, &id, &feature).map_err(|why| self.ledger_fault(why))?;
                    }
                }
            }
        }
        for attachment in attachments.iter().filter(|attachment| attachment.kind == "artifact") {
            let Some(form) = attachment.detail.get("form").map(String::as_str) else { continue };
            if matches!(form, "sketch" | "draft" | "document") {
                continue;
            }
            if matches!(form, "file" | "image") {
                self.capture_project_file(project, job, title, &attachment.target, &attachment.changed_at, true).await?;
                let key = format!("file:{}", attachment.target);
                if self.store().lock().await.project_artifact_id(project, job, &key)
                    .map_err(|why| self.ledger_fault(why))?.is_some()
                {
                    continue;
                }
            }
            let heading = attachment.detail.get("title").map(String::as_str).unwrap_or(&attachment.target);
            let key = format!("{form}:{}", attachment.target);
            let record = serialised(self, &attachment.detail)?;
            let read = ArtifactRead {
                job: SessionId::carried(job), job_title: title.into(), id: key, title: heading.into(),
                form: ArtifactForm::Draft, revision: 1, parts: Vec::new(), pages: Vec::new(),
                data: Some(ProjectArtifactData::Record { form: form.into(), json: record }),
            };
            let id = self.import_project_view(project, &read, &Instant::carried(&attachment.changed_at)).await?;
            self.capture_artifact_tags(project, &id, attachment).await?;
        }
        Ok(())
    }

    pub(crate) async fn capture_project_graphs_for_job(&self, job: &str) -> Result<(), Refusal> {
        let Some(project) = self.project_of_job(job).await else { return Ok(()) };
        let (title, graphs, feeds) = {
            let store = self.store().lock().await;
            let title = store.session(job).map_err(|why| self.ledger_fault(why))?
                .and_then(|row| row.title).unwrap_or_else(|| job.to_string());
            let graphs = store.graphs_of(job).map_err(|why| self.ledger_fault(why))?;
            let feeds = store.graph_feeds(job).map_err(|why| self.ledger_fault(why))?;
            (title, graphs, feeds)
        };
        let now = self.now();
        self.capture_project_graph_snapshots(&project, job, &title, graphs, &feeds, Some(now.as_str())).await
    }

    async fn capture_project_graph_snapshots(
        &self, project: &str, job: &str, title: &str, graphs: Vec<store::KeptGraph>,
        feeds: &[store::KeptGraphFeed], current: Option<&str>,
    ) -> Result<(), Refusal> {
        for graph in graphs {
            let shown: ipc::ShowGraph = ipc::decode("kept graph", graph.shown.as_bytes())
                .map_err(|why| self.hosted_fault("fleet.artifact_unreadable", &why.to_string()))?;
            let heading = shown.title.clone();
            let feeds = feeds.iter().map(|feed| {
                let rows = feed.rows.iter().filter_map(|row| raw_json(row)).collect();
                (feed.name.as_str(), rows)
            }).collect();
            let json = serialised(self, &GraphSnapshot { graph: shown, feeds })?;
            let key = format!("graph:{}", graph.id);
            let at = current.or(graph.read_at.as_deref()).unwrap_or(&graph.shown_at);
            self.capture_project_data(project, job, title, &key, &heading, at, ProjectArtifactData::GraphSnapshot { json }).await?;
        }
        Ok(())
    }

    async fn capture_artifact_history<'a>(
        &self, project: &str, read: &ArtifactRead, attachment: &KeptAttachment,
        history: impl Iterator<Item = &'a KeptAttachmentVersion>,
        revisions: &[ipc::ArtifactRevision], drafts: &std::collections::BTreeMap<String, String>,
    ) -> Result<(), Refusal> {
        if revisions.len() < 2 {
            return Ok(());
        }
        let versions: Vec<_> = history.collect();
        let paths = super::documents::revisions_named(&attachment.detail);
        for revision in &revisions[..revisions.len() - 1] {
            let mut older = read.clone();
            older.revision = revision.number;
            if let Some(part) = older.parts.first_mut() {
                part.revision = revision.number;
                match &mut part.content {
                    PartContent::Drawing { scene } => {
                        let Some(content) = version_content(&versions, revision.number, "scene") else { continue };
                        *scene = content.clone();
                    }
                    PartContent::Words { text } => {
                        let Some(row) = version_content(&versions, revision.number, super::drafting::DRAFT_ROW) else { continue };
                        let Some(content) = drafts.get(row) else { continue };
                        *text = content.clone();
                    }
                    PartContent::Page { path } => {
                        let Some(source) = paths.get(revision.number as usize - 1) else { continue };
                        let Ok(text) = tokio::fs::read_to_string(source).await else { continue };
                        older.pages = vec![ipc::PageText { path: path.clone(), text }];
                    }
                    _ => continue,
                }
                self.import_project_view(project, &older, &revision.at).await?;
            }
        }
        Ok(())
    }

    pub(super) async fn capture_project_plan_for_job(&self, job: &str, plan: &store::KeptPlan) -> Result<(), Refusal> {
        if let Some(project) = self.project_of_job(job).await {
            let title = self.store().lock().await.session(job).map_err(|why| self.ledger_fault(why))?
                .and_then(|row| row.title).unwrap_or_else(|| job.to_string());
            self.capture_project_plan(&project, job, &title, plan).await?;
        }
        Ok(())
    }

    async fn capture_project_plan(&self, project: &str, job: &str, title: &str, plan: &store::KeptPlan) -> Result<(), Refusal> {
        let headline = plan.headline.as_deref().unwrap_or("Plan");
        let json = serialised(self, &crate::plan_record::wire(plan))?;
        self.capture_project_data(project, job, title, "plan", headline, &plan.recorded_at, ProjectArtifactData::Plan { json }).await
    }

    async fn capture_artifact_tags(&self, project: &str, id: &str, attachment: &KeptAttachment) -> Result<(), Refusal> {
        let store = self.store().lock().await;
        for (field, prefix) in [(ipc::ARTIFACT_FEATURE, "feature"), ("component", "component")] {
            if let Some(names) = attachment.detail.get(field) {
                for name in names.split(',').map(str::trim).filter(|name| !name.is_empty()) {
                    store.add_project_artifact_tag(project, id, &format!("{prefix}:{name}"))
                        .map_err(|why| self.ledger_fault(why))?;
                }
            }
        }
        Ok(())
    }

    async fn capture_project_data(
        &self, project: &str, job: &str, job_title: &str, key: &str, title: &str, at: &str, data: ProjectArtifactData,
    ) -> Result<(), Refusal> {
        let read = ArtifactRead {
            job: SessionId::carried(job), job_title: job_title.into(), id: key.into(), title: title.into(),
            form: ArtifactForm::Draft, revision: 1, parts: Vec::new(), pages: Vec::new(), data: Some(data),
        };
        self.import_project_view(project, &read, &Instant::carried(at)).await?;
        Ok(())
    }

    /// Classic can still open the snapshot of a shown file after its slot is gone.
    pub(super) async fn project_shown_file(&self, job: &str, path: &str) -> Result<Option<api::ShownFile>, Refusal> {
        let Some(project) = self.project_of_job(job).await else { return Ok(None) };
        let store = self.store().lock().await;
        let key = format!("file:{path}");
        let Some(id) = store.project_artifact_id(&project, job, &key).map_err(|why| self.ledger_fault(why))? else {
            return Ok(None);
        };
        let Some(kept) = store.project_artifact(&project, &id).map_err(|why| self.ledger_fault(why))? else {
            return Ok(None);
        };
        drop(store);
        let read: ArtifactRead = ipc::decode_body("project file snapshot", &kept.payload)
            .map_err(|why| self.hosted_fault("fleet.artifact_unreadable", &why.to_string()))?;
        let Some(ProjectArtifactData::File { media_type, base64 }) = read.data else { return Ok(None) };
        let bytes = base64::engine::general_purpose::STANDARD.decode(base64)
            .map_err(|why| self.hosted_fault("fleet.artifact_unreadable", &why.to_string()))?;
        if media_type.starts_with("image/") {
            return Ok(Some(api::ShownFile::Picture { media_type, bytes }));
        }
        let text = String::from_utf8(bytes).ok().map(|text| api::ShownFile::Text(ipc::ShownText { path: path.into(), text }));
        Ok(text)
    }

    pub(super) async fn capture_project_file(
        &self, project: &str, job: &str, job_title: &str, path: &str, at: &str, backfill: bool,
    ) -> Result<(), Refusal> {
        let key = format!("file:{path}");
        if backfill && self.store().lock().await.project_artifact_id(project, job, &key)
            .map_err(|why| self.ledger_fault(why))?.is_some()
        {
            return Ok(());
        }
        let target = Path::new(path);
        let Ok(canonical) = tokio::fs::canonicalize(target).await else { return Ok(()) };
        if canonical != target {
            return Ok(());
        }
        let Ok(metadata) = tokio::fs::metadata(&canonical).await else { return Ok(()) };
        if !metadata.is_file() || metadata.len() > super::showing_file::MOST_BYTES {
            return Ok(());
        }
        if backfill {
            let modified = metadata.modified().ok().and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok());
            if modified.is_none_or(|time| time.as_millis() as i64 > millis(&Instant::carried(at))) {
                return Ok(());
            }
        }
        let Ok(bytes) = tokio::fs::read(&canonical).await else { return Ok(()) };
        let media_type = super::showing_file::media_type_in(&super::showing_file::PICTURES, path).unwrap_or("application/octet-stream");
        let data = ProjectArtifactData::File {
            media_type: media_type.into(),
            base64: base64::engine::general_purpose::STANDARD.encode(bytes),
        };
        let heading = target.file_name().and_then(|name| name.to_str()).unwrap_or("File");
        self.capture_project_data(project, job, job_title, &key, heading, at, data).await
    }
}

fn version_content<'a>(history: &[&'a KeptAttachmentVersion], number: u32, key: &str) -> Option<&'a String> {
    history.iter().find(|version| super::documents::revisions_named(&version.detail).len().max(1) == number as usize)
        .and_then(|version| version.detail.get(key))
}

pub(super) fn millis(at: &Instant) -> i64 {
    core_model::Timestamp::from_rfc3339(at.as_str()).epoch_millis().unwrap_or(0)
}

#[derive(serde::Serialize)]
struct QuizSnapshot {
    number: u32,
    questions: Option<ipc::blocks::RawJson>,
    left: Option<ipc::blocks::RawJson>,
    answers: Option<ipc::blocks::RawJson>,
    summary: Option<String>,
    ending: Option<ipc::blocks::RawJson>,
}

#[derive(serde::Serialize)]
struct GraphSnapshot<'a> {
    graph: ipc::ShowGraph,
    feeds: std::collections::BTreeMap<&'a str, Vec<ipc::blocks::RawJson>>,
}

fn raw_json(text: &str) -> Option<ipc::blocks::RawJson> {
    ipc::decode("artifact source", text.as_bytes()).ok()
}

fn serialised(fleet: &Fleet, value: &impl serde::Serialize) -> Result<String, Refusal> {
    ipc::encode(value).map_err(|why| fleet.hosted_fault("fleet.artifact_unreadable", &why.to_string()))
}

const DAY_MILLIS: i64 = 86_400_000;

impl Fleet {
    /// Run once on startup and then on each new UTC day. A failed pass is retried
    /// on the next tick, and an interrupted backup never replaces a good copy.
    pub(crate) fn keep_project_artifacts(
        self: &std::sync::Arc<Self>, said: impl Fn(&str) + Send + 'static,
    ) -> tokio::task::JoinHandle<()> {
        let fleet = std::sync::Arc::clone(self);
        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(std::time::Duration::from_secs(60));
            ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            let mut completed = None;
            loop {
                ticker.tick().await;
                let Some(now) = fleet.now().epoch_millis() else { continue };
                let day = now.div_euclid(DAY_MILLIS);
                if completed != Some(day) {
                    match fleet.maintain_project_artifacts(now).await {
                        Ok(()) => completed = Some(day),
                        Err(why) => said(&format!("Fleet could not maintain project artifacts: {why:?}")),
                    }
                }
            }
        })
    }

    async fn maintain_project_artifacts(&self, now: i64) -> Result<(), Refusal> {
        let projects = self.store().lock().await.hostings().map_err(|why| self.ledger_fault(why))?
            .into_iter().filter_map(|hosting| hosting.project).collect::<std::collections::BTreeSet<_>>();
        for project in projects {
            self.capture_project_artifacts(&project).await?;
        }
        let settings = self.machine_settings().now();
        let age = settings.get(config::settings::PROJECT_ARTIFACT_ARCHIVE_DAYS);
        let folder = settings.get(config::settings::PROJECT_ARTIFACT_BACKUP_FOLDER);
        {
            let store = self.store().lock().await;
            store.archive_unreferenced_project_artifacts(now - age * DAY_MILLIS, now).map_err(|why| self.ledger_fault(why))?;
            store.thin_project_artifact_revisions(now - 30 * DAY_MILLIS).map_err(|why| self.ledger_fault(why))?;
        }
        let folder = Path::new(folder.trim());
        if folder.as_os_str().is_empty() {
            return Ok(());
        }
        if !folder.is_absolute() {
            return Err(self.hosted_fault("fleet.artifact_backup_folder", "The project artifact backup folder must be an absolute path."));
        }
        let fault = |why: std::io::Error| self.hosted_fault("fleet.artifact_backup_folder", &why.to_string());
        tokio::fs::create_dir_all(folder).await.map_err(fault)?;
        let target = folder.join(format!("armada-artifacts-{}.sqlite", now.div_euclid(DAY_MILLIS)));
        if tokio::fs::try_exists(&target).await.map_err(fault)? {
            return Ok(());
        }
        let partial = folder.join(format!(".armada-artifacts-{}-{now}.sqlite", std::process::id()));
        let backup = self.store().lock().await.backup_project_artifacts(&partial);
        if let Err(why) = backup {
            let _ = tokio::fs::remove_file(&partial).await;
            return Err(self.ledger_fault(why));
        }
        tokio::fs::rename(partial, target).await.map_err(fault)?;
        Ok(())
    }
}
