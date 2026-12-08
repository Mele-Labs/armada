//! Assets are resolved at read time. Authored documents and scenes keep their links.

use std::collections::BTreeMap;

use api::Refusal;
use base64::Engine as _;
use ipc::{JobArtifact, PartContent, ProjectArtifactData, ProjectAssetPath, PROJECT_ASSET_PREFIX};

use crate::daemon::Fleet;

impl Fleet {
    pub(super) async fn project_asset_bytes(
        &self, caller: Option<api::Caller>, asset: ProjectAssetPath,
    ) -> Result<(String, Vec<u8>), Refusal> {
        if caller.is_some() {
            self.project_artifact_access(caller, None, &asset.link.project).await?;
        }
        let (kind, payload) = self.project_asset_file(&asset).await?;
        let bytes = base64::engine::general_purpose::STANDARD.decode(payload)
            .map_err(|why| self.hosted_fault("fleet.artifact_unreadable", &why.to_string()))?;
        Ok((kind, bytes))
    }

    async fn project_asset_file(&self, asset: &ProjectAssetPath) -> Result<(String, String), Refusal> {
        let missing = || Refusal::NotFound(ipc::WireError::raised(
            "fleet.project_asset_unknown", "No file is kept at this project asset link.", self.run_id(),
        ));
        let kept = self.store().lock().await.project_artifact(&asset.link.project, &asset.link.artifact)
            .map_err(|why| self.ledger_fault(why))?.ok_or_else(missing)?;
        let read: ipc::ArtifactRead = ipc::decode_body("project asset", &kept.payload)
            .map_err(|why| self.hosted_fault("fleet.artifact_unreadable", &why.to_string()))?;
        match (read.data, &asset.member) {
            (Some(ProjectArtifactData::File { media_type, base64 }), None) => Ok((media_type, base64)),
            (Some(ProjectArtifactData::FileSet { members }), Some(name)) => members.into_iter()
                .find(|file| file.name == *name).map(|file| (file.media_type, file.base64)).ok_or_else(missing),
            _ => Err(missing()),
        }
    }

    pub(super) async fn project_images(&self, project: &str, html: &str) -> String {
        let mut sources = BTreeMap::new();
        let mut bytes_left = 32 * 1024 * 1024;
        for (start, _) in html.match_indices(PROJECT_ASSET_PREFIX) {
            let src = html[start..].split(|c: char| c.is_whitespace() || matches!(c, '\'' | '"' | '<' | '>'))
                .next().unwrap_or_default();
            if sources.contains_key(src) {
                continue;
            }
            let Some(asset) = ProjectAssetPath::parse(src).filter(|asset| asset.link.project == project) else { continue };
            if let Ok((media_type, payload)) = self.project_asset_file(&asset).await {
                if ipc::inline_project_image(&media_type) && payload.len() <= bytes_left {
                    bytes_left -= payload.len();
                    sources.insert(src, format!("data:{media_type};base64,{payload}"));
                }
            }
        }
        super::page_sealed::replace_project_image_sources(html, &sources)
    }

    pub(super) async fn render_project_artifact_images(&self, job: &str, artifacts: &mut [JobArtifact]) {
        let Some(project) = self.project_of_job(job).await else { return };
        for artifact in artifacts {
            for part in &mut artifact.parts {
                match &mut part.content {
                    PartContent::Drawing { scene } => self.project_scene_images(&project, scene).await,
                    PartContent::Takes { takes, .. } => {
                        for take in takes {
                            if let Some(scene) = &mut take.scene {
                                self.project_scene_images(&project, scene).await;
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    async fn project_scene_images(&self, project: &str, scene: &mut String) {
        if !scene.contains(PROJECT_ASSET_PREFIX) {
            return;
        }
        let Ok(parsed) = ipc::decode::<ipc::Scene>("artifact scene", scene.as_bytes()) else { return };
        let mut pictures = Vec::new();
        for node in parsed.nodes {
            if let Some(html) = node.html.as_deref().filter(|html| html.contains(PROJECT_ASSET_PREFIX)) {
                pictures.push((node.id, self.project_images(project, html).await));
            }
        }
        if let Some(rendered) = ipc::scene_with_html(scene, &pictures) {
            *scene = rendered;
        }
    }
}
