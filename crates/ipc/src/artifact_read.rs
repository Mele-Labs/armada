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
    /// Its id: `sketch:<title>`, the page's path, or `draft:<title>`.
    pub artifact: String,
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
