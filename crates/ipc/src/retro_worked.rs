//! The retro's *What it worked with* part: the features and design entries a Job read or changed, each with
//! the one update its retro suggests, and the person handing the ones he ticks to the Job. `docs/concepts/retro.md`,
//! *What it worked with*.

use serde::de::IgnoredAny;
use serde::{Deserialize, Deserializer, Serialize};

/// `get_retro_worked_with` and `hand_retro_worked_with`: the newest retro's entries, each with its suggestion.
/// **Empty until the retro is written**, and an entry its retro suggested nothing for is left out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkedWith {
    pub entries: Vec<WorkedEntry>,
    /// The names of the entries it read or changed that its retro suggested nothing for, in the record's order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub nothing_to_add: Vec<String>,
}

/// One feature or design entry the Job worked with, read off Fleet's record.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkedEntry {
    /// `feature:<slug>`, or `design:<component|pattern>/<name>`.
    pub id: String,
    pub kind: WorkedKind,
    pub name: String,
    pub touched: WorkedTouched,
    /// The fact of the record that says so, in one line.
    pub how: String,
    pub suggestion: WorkedSuggestion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkedKind {
    Feature,
    Design,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkedTouched {
    Read,
    Changed,
}

/// The update the retro suggests for one entry.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkedSuggestion {
    pub id: String,
    pub kind: WorkedOffer,
    /// The feature page's section, on a `section` only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<String>,
    pub words: String,
    /// A feature's slug for a `section`, a file for a `pattern` or a `doc`.
    pub place: String,
    pub lands: WorkedLands,
    /// Handed to the Job already. Absent is not handed.
    #[serde(default)]
    pub handed: bool,
    /// What the change does to the page: adds lines, takes lines out, or both.
    #[serde(default)]
    pub change: WorkedChange,
    /// The change drawn in place: the section's lines as they read now, the ones it takes out and the ones it adds, in
    /// page order. Empty where Fleet could not read the page, and the change is then [`Self::words`] alone.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<WorkedLine>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkedChange {
    #[default]
    Add,
    Remove,
    Replace,
}

/// One line of a section with a suggestion drawn in it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkedLine {
    pub text: String,
    pub mark: WorkedMark,
}

/// Whether a line stays, goes, or comes with the change.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkedMark {
    Kept,
    Removed,
    Added,
}

/// What a suggestion writes: a section of a feature page, a house pattern, or a doc.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkedOffer {
    Section,
    Pattern,
    Doc,
}

/// Where the update lands: Armada's feature library, or a file in the repository.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkedLands {
    Armada,
    Repository,
}

/// `hand_retro_worked_with`'s body: the suggestions he ticked, by [`WorkedSuggestion::id`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HandWorked {
    pub suggestion_ids: Vec<String>,
}

/// One suggestion of what the retro call answers with, for an entry it was handed. **Not
/// [`WorkedSuggestion`]**: the model names the entry, and Fleet fills in the id and where it lands.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkedAnswered {
    /// [`WorkedEntry::id`] of an entry it was handed.
    pub entry: String,
    pub kind: WorkedOffer,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<String>,
    pub words: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<String>,
    /// Lines of the section, word for word, that the change takes out. Empty adds [`Self::words`] alone; with
    /// empty words it only takes them out.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub removes: Vec<String>,
}

/// One suggestion of a model's answer, or whatever it wrote in that place instead.
#[derive(Deserialize)]
#[serde(untagged)]
enum Answered {
    Suggestion(WorkedAnswered),
    Unread(IgnoredAny),
}

/// The suggestions that read. **One that will not read is left out**, and costs neither the others nor the items.
pub(crate) fn readable<'de, D: Deserializer<'de>>(input: D) -> Result<Vec<WorkedAnswered>, D::Error> {
    Ok(Option::<Vec<Answered>>::deserialize(input)?
        .unwrap_or_default()
        .into_iter()
        .filter_map(|answered| match answered {
            Answered::Suggestion(one) => Some(one),
            Answered::Unread(_) => None,
        })
        .collect())
}
