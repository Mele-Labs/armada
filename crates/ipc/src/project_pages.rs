//! A project's pages: one for each idea, the notes he writes, and one for each sub project. `docs/practices/protocol/projects.md`,
//! *Pages*.
//!
//! **A page is a block document he writes in.** It is read and written as `BlockDocument` is, and Fleet keeps its
//! revisions. A page is addressed by its `id`: an idea's page by the row's id, a sub project's by the sub project's id,
//! and a note's by the id Fleet gave it.

use serde::{Deserialize, Serialize};

use crate::blocks::{BlockDocument, RawJson};
use crate::ids::Instant;

/// What a page is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectPageKind {
    Idea,
    Note,
    SubProject,
}

/// A page as the project lists it, without its blocks.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectPageRef {
    pub id: String,
    pub kind: ProjectPageKind,
    pub title: String,
    /// The idea's row id, for an `idea` page. Equal to `id`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub row: Option<String>,
    /// The sub project's id, for a `sub_project` page. Equal to `id`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sub_project: Option<String>,
    /// The newest revision's number. A write names the one it was made on as `base`.
    pub revision: u32,
    pub edited_at: Instant,
    /// The date a `sub_project` page's sub project is meant to release, `YYYY-MM-DD`. Absent on any other page and where he set none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release: Option<String>,
}

/// `get_project_page`' answer: the page and its newest revision.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProjectPage {
    pub page: ProjectPageRef,
    pub document: BlockDocument,
}

/// `write_project_page`: a page's title, its document, or both. **One of `document` and `patch`, as `write_document` takes
/// them**, so a problem in either is named by its place. `base` is the revision the edit was made on: a save on an older one
/// is refused with `fleet.page_moved_on` and overwrites nothing. Absent `base` writes over the newest, as a Job's does.
/// A write that changes nothing keeps no revision. Answers `ProjectPageRef`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WriteProjectPage {
    /// The page's title. Absent leaves it. **A sub project's page is titled by the sub project**, so one is refused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// The whole document.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub document: Option<RawJson>,
    /// Ops on the newest revision, by block id, as `write_document` takes them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub patch: Option<Vec<RawJson>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<u32>,
}

/// `add_project_note`: a note page at the end of the project's pages. Answers `ProjectPageRef`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewProjectNote {
    /// The project's id.
    pub project: String,
    pub title: String,
}
