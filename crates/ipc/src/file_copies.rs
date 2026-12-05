//! A file in any copy, read and saved for the native file viewer: `read_file`, `save_file` and
//! `start_job_with_edit`.
//!
//! **Which copy is named by the request.** `manifest_id` is his checkout of that repository, the working
//! copy on disk. `session_id` is a Job's copy, its slot. Neither is a path on this Mac, absolute or led by
//! `~`. Naming both is refused.
//!
//! **A version guards every save.** It is a hash of the bytes the read found, and a save over a file whose
//! bytes have moved since is refused, never merged.

use serde::{Deserialize, Serialize};

use crate::{ManifestId, RepositoryFile, SessionId};

/// What `read_file` answers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileRead {
    /// Where the file is on disk, absolute, links followed.
    pub path: String,
    /// The lowercase hex SHA-256 of the bytes read. Sent back on `save_file`.
    pub version: String,
    /// The file as text or a picture, as `get_repository_file` answers it.
    pub file: RepositoryFile,
}

/// `save_file`'s body.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveFile {
    /// His checkout of this repository.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manifest_id: Option<ManifestId>,
    /// This Job's copy, its slot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
    /// Relative to the copy, or absolute inside it. With neither copy named, absolute or led by `~`.
    pub path: String,
    /// The whole file as it is to be.
    pub text: String,
    /// `FileRead::version` from the read the edit started from.
    pub version: String,
}

/// What `save_file` answers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileSaved {
    /// Where the file is on disk, absolute, links followed.
    pub path: String,
    /// The version of the bytes now on disk, for the next save.
    pub version: String,
    /// A save in a Job's copy: whether its agent was told. `false` for any other copy, and for a Job with
    /// nobody running to tell.
    #[serde(default)]
    pub told: bool,
}

/// `start_job_with_edit`'s body: an edit in his checkout, handed to a new Job.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartJobWithEdit {
    pub manifest_id: ManifestId,
    /// Relative to his checkout, or absolute inside it.
    pub path: String,
}

/// What `start_job_with_edit` answers: the Job started.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobWithEdit {
    pub session_id: SessionId,
}
