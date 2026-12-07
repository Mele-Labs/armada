//! One artifact read whole by an agent of the same project, `get_artifact`, and a project's artifacts across its Jobs
//! for Bridge's `@` list, `get_project_artifacts`. `crates/ipc/operations/get_artifact.toml` and
//! `get_project_artifacts.toml` are the contracts.

use serde::{Deserialize, Serialize};

use crate::{ArtifactForm, ArtifactPart, Instant, SessionId};

/// `get_artifact`: one artifact of a Job in the caller's project, by the Job and its [`crate::JobArtifact::id`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GetArtifact {
    /// The Job that holds it.
    pub job: SessionId,
    /// A stable link supplies the project and leaves the origin Job empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    /// Its id: `sketch:<title>`, the page's path, or `draft:<title>`.
    pub artifact: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub member: Option<String>,
    /// The Job asking. **Read only where the connection places no hosted session.**
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
}

/// The answer to `get_artifact`: the artifact as it now reads, with what it holds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtifactRead {
    pub job: SessionId,
    /// The Job's title, or its id where it has none.
    pub job_title: String,
    pub id: String,
    pub title: String,
    pub form: ArtifactForm,
    /// The newest revision, from 1.
    pub revision: u32,
    /// What it holds: a sketch's scene, a draft's words, a page's path, as `get_job_artifacts` serves them.
    pub parts: Vec<ArtifactPart>,
    /// Each page it holds, with the text of its newest revision.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pages: Vec<PageText>,
    /// Additional project forms use this payload. Classic’s three forms keep
    /// their existing parts and pages.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<ProjectArtifactData>,
}

/// A page's newest revision, read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PageText {
    pub path: String,
    pub text: String,
}

/// One live artifact of one of a project's Jobs. `get_project_artifacts`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectArtifact {
    pub job: SessionId,
    /// The Job's title, or its id where it has none.
    pub job_title: String,
    /// As [`crate::JobArtifact::id`]; a tag names it `<job>/<id>`.
    pub id: String,
    pub form: ArtifactForm,
    pub title: String,
    /// When its newest revision was kept, which orders the list newest first.
    pub at: Instant,
}

/// The identity of an artifact, independent of its origin Job.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectArtifactLink {
    pub project: String,
    pub artifact: String,
}

/// Search criteria shared by both clients and the Job act. Tags are matched
/// together and words are matched across the current title and contents.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchProjectArtifacts {
    pub project: String,
    #[serde(default)]
    pub words: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(default)]
    pub inbox: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectArtifactHit {
    pub link: ProjectArtifactLink,
    pub job: SessionId,
    pub title: String,
    pub kind: String,
    pub updated_at: i64,
    pub tags: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrganiseProjectArtifact {
    pub project: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
    #[serde(flatten)]
    pub action: ProjectArtifactAction,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum ProjectArtifactAction {
    Tree,
    Place {
        artifact: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        parent: Option<String>,
        position: i64,
    },
    Move {
        artifact: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        parent: Option<String>,
        position: i64,
    },
    Remove { artifact: String },
    Tag { artifact: String, tag: String },
    Untag { artifact: String, tag: String },
    Archive { artifact: String },
    Restore { artifact: String },
    Patch { artifact: String, blocks: Vec<ProjectArtifactBlock> },
    PatchDocument { artifact: String, page: String, patch: Vec<serde_json::Value> },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectArtifactBlock {
    pub id: String,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectArtifactPlacement {
    pub artifact: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    pub position: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectArtifactTree {
    pub placements: Vec<ProjectArtifactPlacement>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ProjectArtifactData {
    Plan { json: String },
    Quiz { json: String },
    GraphSnapshot { json: String },
    Component { json: String },
    Record { form: String, json: String },
    File { media_type: String, base64: String },
    FileSet { members: Vec<ProjectArtifactFile> },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaceProjectArtifact {
    pub project: String,
    pub artifact: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    pub position: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoveProjectArtifactPlacement {
    pub project: String,
    pub artifact: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
}

/// Share existing files from a Job under one durable project link.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShareProjectFileSet {
    pub project: String,
    pub title: String,
    pub files: Vec<String>,
    /// Replace the bytes at this existing file-set link.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replace: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
}

/// A member retains its original bytes and can be addressed by name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectArtifactFile {
    pub name: String,
    pub media_type: String,
    pub base64: String,
}

pub const PROJECT_ASSET_PREFIX: &str = "/projects/artifacts/content/";

/// A project asset URL names a single file, or a member of a set, by stable ID.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectAssetPath {
    pub link: ProjectArtifactLink,
    pub member: Option<String>,
}

impl ProjectAssetPath {
    pub fn parse(path: &str) -> Option<Self> {
        let mut segments = path.strip_prefix(PROJECT_ASSET_PREFIX)?.split('/');
        let project = asset_segment(segments.next()?)?;
        let artifact = segments.next()?;
        if artifact.len() != 32 || !artifact.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let member = match segments.next() {
            Some(member) => Some(asset_segment(member)?),
            None => None,
        };
        if segments.next().is_some() {
            return None;
        }
        Some(Self { link: ProjectArtifactLink { project, artifact: artifact.to_string() }, member })
    }
}

fn asset_segment(segment: &str) -> Option<String> {
    if segment.contains(['?', '#']) {
        return None;
    }
    let mut bytes = segment.bytes();
    let mut decoded = Vec::with_capacity(segment.len());
    while let Some(byte) = bytes.next() {
        let byte = match byte {
            b'%' => {
                let high = char::from(bytes.next()?).to_digit(16)?;
                let low = char::from(bytes.next()?).to_digit(16)?;
                (high * 16 + low) as u8
            }
            other => other,
        };
        if byte.is_ascii_control() || matches!(byte, b'/' | b'\\') {
            return None;
        }
        decoded.push(byte);
    }
    let decoded = String::from_utf8(decoded).ok()?;
    (!matches!(decoded.as_str(), "" | "." | "..")).then_some(decoded)
}

pub fn inline_project_image(media_type: &str) -> bool {
    matches!(media_type, "image/png" | "image/jpeg" | "image/webp" | "image/gif" | "image/heic")
}
