//! A share copies member bytes into one Store revision before it returns a link.

use std::collections::BTreeMap;
use std::path::Path;

use api::Refusal;
use base64::Engine as _;
use ipc::{ArtifactForm, ArtifactRead, ProjectArtifactData, ProjectArtifactFile, ProjectArtifactLink, SessionId, ShareProjectFileSet};
use sha2::{Digest, Sha256};
use tokio::io::AsyncReadExt;

use super::showing_file::{media_type_in, MOST_BYTES, PICTURES};
use crate::daemon::Fleet;

const MOST_MEMBERS: usize = 100;
const MOST_SET_BYTES: u64 = 64 * 1024 * 1024;

impl Fleet {
    pub(super) async fn share_artifact_files(
        &self, caller: Option<api::Caller>, share: ShareProjectFileSet,
    ) -> Result<ProjectArtifactLink, Refusal> {
        let job = self.artifact_job(caller, share.session_id)?;
        self.project_artifact_access(caller, Some(SessionId::carried(&job)), &share.project).await?;
        let session = self.store().lock().await.session(&job).map_err(|why| self.ledger_fault(why))?
            .ok_or_else(|| self.ledger_unnamed("a job Fleet knows"))?;
        let refused = |why: &str| self.hosted_refusal("fleet.artifact_set_invalid", why);
        let title = share.title.trim();
        if title.is_empty() || title.chars().count() > 120 || !(1..=MOST_MEMBERS).contains(&share.files.len()) {
            return Err(refused("Give a title of up to 120 characters and between 1 and 100 files."));
        }

        let mut members = BTreeMap::new();
        let mut remaining = MOST_SET_BYTES;
        for given in share.files {
            let path = self.file_resolved(&session.cwd, &given).await?;
            let name = Path::new(&given).file_name().and_then(|name| name.to_str())
                .ok_or_else(|| refused("Each member needs a filename."))?;
            if members.contains_key(name) {
                return Err(refused(&format!("The filename {name:?} occurs more than once in the set.")));
            }
            let max = remaining.min(MOST_BYTES);
            let mut bytes = Vec::new();
            let file = tokio::fs::File::open(&path).await.map_err(|why| refused(&format!("{name}: {why}")))?;
            file.take(max + 1).read_to_end(&mut bytes).await.map_err(|why| refused(&format!("{name}: {why}")))?;
            if bytes.len() as u64 > max {
                return Err(refused("A member may be up to 8 MiB and a set may be up to 64 MiB."));
            }
            remaining -= bytes.len() as u64;
            let media_type = media_type_in(&PICTURES, name).unwrap_or("application/octet-stream");
            members.insert(name.to_string(), ProjectArtifactFile {
                name: name.into(), media_type: media_type.into(),
                base64: base64::engine::general_purpose::STANDARD.encode(bytes),
            });
        }
        let members = members.into_values().collect::<Vec<_>>();
        let manifest = ipc::encode(&(title, &members))
            .map_err(|why| self.hosted_fault("fleet.artifact_unreadable", &why.to_string()))?;
        let key = format!("file_set:{:x}", Sha256::digest(manifest.as_bytes()));
        let data = ProjectArtifactData::FileSet { members };
        if let Some(artifact) = share.replace {
            let mut store = self.store().lock().await;
            let kept = store.project_artifact(&share.project, &artifact).map_err(|why| self.ledger_fault(why))?
                .filter(|kept| kept.entry.kind == "file_set")
                .ok_or_else(|| refused("Give an existing file-set id in this project to replace it."))?;
            let mut read: ArtifactRead = ipc::decode_body("project file set", &kept.payload)
                .map_err(|why| self.hosted_fault("fleet.artifact_unreadable", &why.to_string()))?;
            if read.title != title || read.data.as_ref() != Some(&data) {
                read.title = title.into();
                read.data = Some(data);
                read.revision = read.revision.saturating_add(1);
                let payload = ipc::encode(&read).map_err(|why| self.hosted_fault("fleet.artifact_unreadable", &why.to_string()))?;
                let words = super::project_artifacts::searchable_words(&read);
                store.save_project_artifact_revision(&share.project, &artifact, title, &words, payload.as_bytes(), self.now().epoch_millis().unwrap_or(0))
                    .map_err(|why| self.ledger_fault(why))?;
            }
            return Ok(ProjectArtifactLink { project: share.project, artifact });
        }
        let read = ArtifactRead {
            job: SessionId::carried(&job), job_title: session.title.unwrap_or(job),
            id: key, title: title.into(), form: ArtifactForm::Draft, revision: 1,
            parts: Vec::new(), pages: Vec::new(), data: Some(data),
        };
        let artifact = self.import_project_view(&share.project, &read, &self.instant()).await?;
        Ok(ProjectArtifactLink { project: share.project, artifact })
    }
}
