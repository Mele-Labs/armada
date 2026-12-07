//! Project artifact queries and edits share the same scope check.

use api::Refusal;
use ipc::{ArtifactRead, OrganiseProjectArtifact, PartContent, ProjectArtifactAction, ProjectArtifactBlock,
    ProjectArtifactHit, ProjectArtifactLink, ProjectArtifactPlacement, ProjectArtifactTree, SearchProjectArtifacts, SessionId};

use crate::daemon::Fleet;

impl Fleet {
    pub(super) async fn project_artifact_access(
        &self, caller: Option<api::Caller>, session: Option<SessionId>, project: &str,
    ) -> Result<(), Refusal> {
        if caller.is_none() && session.is_none()
            && matches!(api::via().map(|via| via.domain()), Some(core_model::Via::Bridge | core_model::Via::Phone | core_model::Via::Mac))
        {
            return Ok(());
        }
        let asking = self.artifact_job(caller, session)?;
        if self.project_of_job(&asking).await.as_deref() == Some(project) {
            return Ok(());
        }
        Err(self.hosted_refusal("fleet.artifact_other_project", "A Job can act on artifacts of its own project only."))
    }

    pub(super) async fn search_artifacts_in_project(
        &self, caller: Option<api::Caller>, query: SearchProjectArtifacts,
    ) -> Result<Vec<ProjectArtifactHit>, Refusal> {
        self.project_artifact_access(caller, query.session_id, &query.project).await?;
        self.capture_project_artifacts(&query.project).await?;
        let store = self.store().lock().await;
        let tree = if query.inbox {
            store.project_artifact_tree(&query.project).map_err(|why| self.ledger_fault(why))?
        } else {
            Vec::new()
        };
        let hits = store.search_project_artifacts(&query.project, &query.words, query.kind.as_deref(), &query.tags)
            .map_err(|why| self.ledger_fault(why))?;
        hits.into_iter().filter(|hit| !tree.iter().any(|(id, _, _)| *id == hit.id)).map(|hit| {
            let mut tags = store.project_artifact_tags(&query.project, &hit.id).map_err(|why| self.ledger_fault(why))?;
            tags.push(format!("job:{}", hit.job));
            Ok(ProjectArtifactHit {
                link: ProjectArtifactLink { project: query.project.clone(), artifact: hit.id },
                job: SessionId::carried(hit.job),
                title: hit.title,
                kind: hit.kind,
                updated_at: hit.updated_at,
                tags,
            })
        }).collect()
    }

    pub(super) async fn organise_artifact_in_project(
        &self, caller: Option<api::Caller>, command: OrganiseProjectArtifact,
    ) -> Result<ProjectArtifactTree, Refusal> {
        let project = &command.project;
        self.project_artifact_access(caller, command.session_id, project).await?;
        let mut store = self.store().lock().await;
        let now = self.now().epoch_millis().unwrap_or(0);
        let changed = match command.action {
            ProjectArtifactAction::Tree => true,
            ProjectArtifactAction::Place { artifact, parent, position }
            | ProjectArtifactAction::Move { artifact, parent, position } => {
                store.place_project_artifact(project, &artifact, parent.as_deref(), position).map_err(|why| self.ledger_fault(why))?
            }
            ProjectArtifactAction::Remove { artifact } => {
                store.remove_project_artifact_placement(project, &artifact, now).map_err(|why| self.ledger_fault(why))?
            }
            ProjectArtifactAction::Tag { artifact, tag } => {
                if tag.trim().is_empty() || tag.contains(',') {
                    return Err(self.hosted_refusal("fleet.artifact_tag_invalid", "Give one artifact tag without commas."));
                }
                store.add_project_artifact_tag(project, &artifact, tag.trim()).map_err(|why| self.ledger_fault(why))?
            }
            ProjectArtifactAction::Untag { artifact, tag } => {
                store.remove_project_artifact_tag(project, &artifact, &tag, now).map_err(|why| self.ledger_fault(why))?
            }
            ProjectArtifactAction::Archive { artifact } => {
                store.archive_project_artifact(project, &artifact, now).map_err(|why| self.ledger_fault(why))?
            }
            ProjectArtifactAction::Restore { artifact } => {
                store.restore_project_artifact(project, &artifact, now).map_err(|why| self.ledger_fault(why))?
            }
            ProjectArtifactAction::Patch { artifact, blocks } => {
                self.patch_project_artifact(&mut store, project, &artifact, |read| {
                    for block in blocks {
                        if !patch(read, block) {
                            return Err(self.hosted_refusal("fleet.artifact_block_unknown", "That artifact has no editable block with that id."));
                        }
                    }
                    Ok(())
                })?;
                true
            }
            ProjectArtifactAction::PatchDocument { artifact, page, patch } => {
                self.patch_project_artifact(&mut store, project, &artifact, |read| {
                    let page = read.pages.iter_mut().find(|one| one.path == page)
                        .ok_or_else(|| self.hosted_refusal("fleet.artifact_block_unknown", "This artifact has no page with that path."))?;
                    let document = ipc::decode_body("block document", page.text.as_bytes())
                        .map_err(|why| self.project_artifact_codec_fault(why))?;
                    let edited = ipc::blocks::patched(document, &patch)
                        .and_then(ipc::blocks::read_document)
                        .map_err(|why| self.hosted_refusal("fleet.artifact_patch_invalid", &why.to_string()))?;
                    page.text = ipc::encode(&edited).map_err(|why| self.project_artifact_codec_fault(why))?;
                    Ok(())
                })?;
                true
            }
        };
        if !changed {
            return Err(self.hosted_refusal("fleet.artifact_organisation_refused", "That artifact or placement could not be changed."));
        }
        let placements = store.project_artifact_tree(project).map_err(|why| self.ledger_fault(why))?.into_iter()
            .map(|(artifact, parent, position)| ProjectArtifactPlacement { artifact, parent, position }).collect();
        Ok(ProjectArtifactTree { placements })
    }

    fn patch_project_artifact(
        &self, store: &mut store::Store, project: &str, id: &str,
        edit: impl FnOnce(&mut ArtifactRead) -> Result<(), Refusal>,
    ) -> Result<(), Refusal> {
        let kept = store.project_artifact(project, id).map_err(|why| self.ledger_fault(why))?
            .ok_or_else(|| self.hosted_refusal("fleet.artifact_not_held", "This project has no artifact with that id."))?;
        let mut read: ArtifactRead = ipc::decode_body("project artifact", &kept.payload)
            .map_err(|why| self.project_artifact_codec_fault(why))?;
        edit(&mut read)?;
        read.revision = read.revision.saturating_add(1);
        let payload = ipc::encode(&read).map_err(|why| self.project_artifact_codec_fault(why))?;
        let now = self.now().epoch_millis().unwrap_or(0);
        store.save_project_artifact_revision(project, id, &read.title, &searchable_words(&read), payload.as_bytes(), now)
            .map_err(|why| self.ledger_fault(why))
    }

    fn project_artifact_codec_fault(&self, why: impl std::fmt::Display) -> Refusal {
        Refusal::Fault(ipc::WireError::raised("fleet.artifact_unreadable", why.to_string(), self.run_id()))
    }
}

fn patch(read: &mut ArtifactRead, block: ProjectArtifactBlock) -> bool {
    if block.id == "data" {
        if let Some(data) = &mut read.data {
            return match data {
                ipc::ProjectArtifactData::Plan { json } | ipc::ProjectArtifactData::Quiz { json }
                | ipc::ProjectArtifactData::GraphSnapshot { json } | ipc::ProjectArtifactData::Component { json }
                | ipc::ProjectArtifactData::Record { json, .. } => {
                    if ipc::decode::<ipc::blocks::RawJson>("artifact block", block.text.as_bytes()).is_err() {
                        return false;
                    }
                    *json = block.text;
                    true
                }
                ipc::ProjectArtifactData::File { .. } | ipc::ProjectArtifactData::FileSet { .. } => false,
            };
        }
    }
    if let Some(page) = read.pages.iter_mut().find(|page| page.path == block.id) {
        page.text = block.text;
        return true;
    }
    let Some(part) = read.parts.iter_mut().find(|part| part.id == block.id) else { return false };
    match &mut part.content {
        PartContent::Drawing { scene } => *scene = block.text,
        PartContent::Words { text } => *text = block.text,
        _ => return false,
    }
    true
}

pub(super) fn searchable_words(read: &ArtifactRead) -> String {
    let mut words = read.pages.iter().map(|page| page.text.as_str()).collect::<Vec<_>>();
    for part in &read.parts {
        match &part.content {
            PartContent::Drawing { scene } => words.push(scene),
            PartContent::Words { text } => words.push(text),
            _ => {}
        }
    }
    match &read.data {
        Some(ipc::ProjectArtifactData::Plan { json } | ipc::ProjectArtifactData::Quiz { json } | ipc::ProjectArtifactData::GraphSnapshot { json } | ipc::ProjectArtifactData::Component { json }
            | ipc::ProjectArtifactData::Record { json, .. }) => words.push(json),
        _ => {}
    }
    if let Some(ipc::ProjectArtifactData::FileSet { members }) = &read.data {
        words.extend(members.iter().map(|member| member.name.as_str()));
    }
    words.join(" ")
}
