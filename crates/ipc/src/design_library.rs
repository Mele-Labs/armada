//! The Design place's library: the components a project keeps in `.armada/catalogue/components.toml`,
//! the ones a Job proposed with `propose_component` and he has not settled, and his answer to one.
//! `get_design_library`, `propose_component`, `answer_component`.

use serde::{Deserialize, Serialize};

use crate::{Instant, ManifestId, SessionId};

/// The file a project keeps its components in, relative to its repository's root.
pub const COMPONENTS_FILE: &str = ".armada/catalogue/components.toml";

/// What a component is: a block of a document, a card, or a part the others are built of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ComponentKind {
    Block,
    Card,
    #[default]
    Part,
}

/// One file a component lives in, and what that file holds of it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComponentFile {
    pub path: String,
    pub holds: String,
}

/// One state a component is drawn in. `specimen` is the key Bridge draws it by, such as `chip:merged`,
/// `button:primary` or `page:<title>`; a key a build has no drawing for is drawn as a line saying so.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComponentState {
    pub label: String,
    pub specimen: String,
}

/// A component as the library file keeps it, and as a Job proposes it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComponentEntry {
    pub name: String,
    pub kind: ComponentKind,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<ComponentFile>,
    /// Design token names, without the leading `--`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tokens: Vec<String>,
    /// Feature slugs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub used_in: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub states: Vec<ComponentState>,
}

/// `propose_component`: a Job puts a component to the person for his library. A new proposal of the
/// same name from the same Job replaces its last.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProposeComponent {
    #[serde(flatten)]
    pub component: ComponentEntry,
    /// Which Job proposes it. **Read only where the connection places no hosted session**, as `ProposeDraft`'s.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
}

/// His answer to a proposed component.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ComponentVerdict {
    Approve,
    /// Ask for changes, in his words.
    Changes { words: String },
}

/// `answer_component`: Approve or Ask for changes on a proposed component's page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnswerComponent {
    /// The project the component was proposed in.
    pub project: String,
    pub name: String,
    pub verdict: ComponentVerdict,
}

/// Whether a component is in the library or waits on him.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ComponentStanding {
    /// A Job proposed it and he has not approved it. `changes_asked` once he asked for changes and
    /// the Job has not proposed it again.
    Proposed {
        by_job_id: SessionId,
        by_title: String,
        at: Instant,
        #[serde(default)]
        changes_asked: bool,
    },
    /// In the library file on main, or approved and on its way there.
    Library,
}

/// One merged pull request that touched a component's files.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComponentChange {
    pub number: u64,
    pub title: String,
    pub merged_at: Instant,
    /// The title of the Job that made it where Fleet knows the branch's Job, else the branch's name.
    pub job: String,
    /// As the forge names it: `owner/name`. Empty where the repository has no forge remote.
    pub repository: String,
    pub manifest: ManifestId,
}

/// One component as the Design place draws it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DesignComponent {
    #[serde(flatten)]
    pub component: ComponentEntry,
    pub standing: ComponentStanding,
    /// The newest merged pull requests that touched its files, newest first, at most five.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<ComponentChange>,
}

/// `get_design_library`: a project's library and the components proposed in it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DesignLibrary {
    pub components: Vec<DesignComponent>,
}
