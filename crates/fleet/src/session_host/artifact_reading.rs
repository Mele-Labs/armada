//! `get_artifact`: an agent reads one sketch, draft or page of any Job in its own project, such as one the person
//! tagged. `get_project_artifacts`: a project's live artifacts across its Jobs, for Bridge's `@` list.
//! `crates/ipc/operations/get_artifact.toml`, `get_project_artifacts.toml`.

use api::Refusal;
use ipc::{ArtifactRead, GetArtifact, JobArtifact, PageText, PartContent, ProjectArtifact, SessionId};

use crate::daemon::Fleet;

const ARTIFACT_OTHER_PROJECT: &str = "fleet.artifact_other_project";

impl Fleet {
    /// One artifact of `asked.job`, read for the Job the connection places, else the one `session_id` names. **Only a
    /// Job of the asking Job's own project is read**; a Job in no project reads only its own.
    pub async fn artifact_read_across(&self, caller: Option<api::Caller>, asked: GetArtifact) -> Result<ArtifactRead, Refusal> {
        if let Some(project) = asked.project {
            self.project_artifact_access(caller, asked.session_id, &project).await?;
            let kept = self.store().lock().await.project_artifact(&project, &asked.artifact)
                .map_err(|why| self.ledger_fault(why))?
                .ok_or_else(|| self.hosted_refusal("fleet.artifact_not_held", "This project has no artifact with that id."))?;
            let mut read: ArtifactRead = ipc::decode_body("project artifact", &kept.payload)
                .map_err(|why| api::Refusal::Fault(ipc::WireError::raised("fleet.artifact_unreadable", why.to_string(), self.run_id())))?;
            if let Some(name) = asked.member {
                let Some(ipc::ProjectArtifactData::FileSet { members }) = &mut read.data else {
                    return Err(self.hosted_refusal("fleet.artifact_member_unknown", "This artifact is not a file set."));
                };
                members.retain(|member| member.name == name);
                if members.is_empty() {
                    return Err(self.hosted_refusal("fleet.artifact_member_unknown", "This file set has no member with that name."));
                }
            }
            read.id = kept.entry.id;
            return Ok(read);
        }
        if asked.member.is_some() {
            return Err(self.hosted_refusal("fleet.artifact_member_unknown", "Give the project and artifact id to read a file set member."));
        }
        let asking = self.artifact_job(caller, asked.session_id)?;
        let job = asked.job.as_str().trim().to_string();
        let (job_title, asking_title) = {
            let store = self.store().lock().await;
            let title = |id: &str| store.session(id).map(|kept| kept.map(|kept| kept.title.unwrap_or_else(|| id.to_string())));
            let job_title = title(&job).map_err(|why| self.ledger_fault(why))?.ok_or_else(|| self.ledger_unnamed("a job Fleet knows"))?;
            (job_title, title(&asking).map_err(|why| self.ledger_fault(why))?.unwrap_or_else(|| asking.clone()))
        };
        if job != asking {
            let (theirs, ours) = (self.project_of_job(&job).await, self.project_of_job(&asking).await);
            if ours.is_none() || theirs != ours {
                let named = |project: Option<&String>| match project {
                    Some(id) => format!("is in {}", self.project_name(id)),
                    None => String::from("is in no project"),
                };
                return Err(self.hosted_refusal(
                    ARTIFACT_OTHER_PROJECT,
                    &format!(
                        "\"{job_title}\" {}, and \"{asking_title}\" {}: a Job reads the artifacts of its own project's Jobs only.",
                        named(theirs.as_ref()),
                        named(ours.as_ref())
                    ),
                ));
            }
        }
        let artifact = self.artifact_held(&job, &asked.artifact).await?;
        let at = artifact.revisions.last().map(|revision| revision.at.clone());
        let read = self.artifact_content(&job, job_title, artifact).await;
        if let (Some(project), Some(at)) = (self.project_of_job(&job).await, at) {
            let stable = self.import_project_view(&project, &read, &at).await?;
            if let Some(kept) = self.store().lock().await.project_artifact(&project, &stable).map_err(|why| self.ledger_fault(why))? {
                return ipc::decode_body("project artifact", &kept.payload)
                    .map_err(|why| self.hosted_fault("fleet.artifact_unreadable", &why.to_string()));
            }
        }
        Ok(read)
    }

    pub(super) async fn artifact_content(&self, job: &str, job_title: String, artifact: JobArtifact) -> ArtifactRead {
        let mut pages = Vec::new();
        for part in &artifact.parts {
            if let PartContent::Page { path } = &part.content {
                if let Some(text) = self.page_newest_text(job, path).await {
                    pages.push(PageText { path: path.clone(), text });
                }
            }
        }
        ArtifactRead {
            job: SessionId::carried(job),
            job_title,
            id: artifact.id,
            title: artifact.title,
            form: artifact.form,
            revision: artifact.revisions.len() as u32,
            parts: artifact.parts,
            pages,
            data: None,
        }
    }

    pub(super) async fn import_project_view(&self, project: &str, read: &ArtifactRead, at: &ipc::Instant) -> Result<String, Refusal> {
        let payload = ipc::encode(read)
            .map_err(|why| api::Refusal::Fault(ipc::WireError::raised("fleet.artifact_unreadable", why.to_string(), self.run_id())))?;
        let words = super::project_artifacts::searchable_words(read);
        let kind = match (&read.data, read.form) {
            (Some(ipc::ProjectArtifactData::Quiz { .. }), _) => "quiz",
            (Some(ipc::ProjectArtifactData::Plan { .. }), _) => "plan",
            (Some(ipc::ProjectArtifactData::GraphSnapshot { .. }), _) => "graph_snapshot",
            (Some(ipc::ProjectArtifactData::Component { .. }), _) => "component",
            (Some(ipc::ProjectArtifactData::Record { form, .. }), _) => form.as_str(),
            (Some(ipc::ProjectArtifactData::File { media_type, .. }), _) if media_type.starts_with("image/") => "screenshot",
            (Some(ipc::ProjectArtifactData::File { .. }), _) => "file",
            (Some(ipc::ProjectArtifactData::FileSet { .. }), _) => "file_set",
            (None, ipc::ArtifactForm::Sketch) => "sketch",
            (None, ipc::ArtifactForm::Draft) => "draft",
            (None, ipc::ArtifactForm::Page) => "page",
        };
        use sha2::{Digest, Sha256};
        let version = format!("{:x}", Sha256::digest(payload.as_bytes()));
        let source = store::ProjectArtifactSource {
            project, job: read.job.as_str(), key: &read.id, kind, title: &read.title,
            revision: &version,
            at: core_model::Timestamp::from_rfc3339(at.as_str()).epoch_millis().unwrap_or(0),
            text: &words, payload: payload.as_bytes(),
        };
        self.store().lock().await.import_project_artifact(&source).map_err(|why| self.ledger_fault(why))
    }

    /// The text of the newest kept revision of Job `id`'s page at `path`, where its file reads.
    async fn page_newest_text(&self, id: &str, path: &str) -> Option<String> {
        let (_, held) = self.document_held(id, path).await.ok()?;
        let newest = super::documents::revisions_named(&held?.detail).pop()?;
        tokio::task::spawn_blocking(move || std::fs::read_to_string(newest)).await.ok()?.ok()
    }

    /// Every live artifact of every Job started for `project`, newest first. A Job held from another Mac is left out.
    pub(super) async fn project_artifact_jobs(&self, project: &str) -> Result<Vec<(String, String)>, Refusal> {
        {
            let store = self.store().lock().await;
            let hostings = store.hostings().map_err(|why| self.ledger_fault(why))?;
            let mut jobs = Vec::new();
            for hosting in hostings.into_iter().filter(|one| !one.operator && one.project.as_deref() == Some(project)) {
                let title = store.session(&hosting.session_id).map_err(|why| self.ledger_fault(why))?.and_then(|kept| kept.title);
                jobs.push((title.unwrap_or_else(|| hosting.session_id.clone()), hosting.session_id));
            }
            Ok(jobs)
        }
    }
    pub async fn project_artifacts(&self, project: &str) -> Result<Vec<ProjectArtifact>, Refusal> {
        let jobs = self.project_artifact_jobs(project).await?;
        let mut listed = Vec::new();
        for (job_title, job) in jobs {
            if self.mac_holding(&job).await.is_some() {
                continue;
            }
            for artifact in self.job_artifacts(&job).await? {
                let Some(at) = artifact.revisions.last().map(|one| one.at.clone()) else { continue };
                if artifact.archived.is_some() {
                    continue;
                }
                listed.push(ProjectArtifact {
                    job: SessionId::carried(&job),
                    job_title: job_title.clone(),
                    id: artifact.id,
                    form: artifact.form,
                    title: artifact.title,
                    at,
                });
            }
        }
        listed.sort_by(|a, b| b.at.cmp(&a.at));
        Ok(listed)
    }
}
