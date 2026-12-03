//! What a Job's message box keeps of a draft between runs: its words and the chips among them, in a file beside the
//! list's own, which the crash sheet reads too.

use std::collections::HashMap;
use std::path::PathBuf;

use gpui_component::input::{InlineToken, InputContent};
use serde::{Deserialize, Serialize};

/// A chip in a draft: its place in the text, and what it names.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct KeptTag {
    pub start: usize,
    pub end: usize,
    pub id: String,
    pub label: String,
}

/// What a box held: its words and the chips among them. Files are never kept (`keep.ts`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Kept {
    pub text: String,
    #[serde(default)]
    pub tags: Vec<KeptTag>,
}

impl Kept {
    /// The words and chips as the box takes them back.
    pub(crate) fn content(&self) -> InputContent {
        let mut content = InputContent::new(self.text.clone());
        for tag in &self.tags {
            let Some(shown) = self.text.get(tag.start..tag.end) else { continue };
            let token = InlineToken::new(tag.id.clone(), shown.to_string()).with_label(tag.label.clone());
            if let Ok(next) = content.clone().with_token(tag.start..tag.end, token) {
                content = next;
            }
        }
        content
    }
}

pub(crate) fn drafts_file() -> Option<PathBuf> {
    crate::jobs::deck_file().map(|deck| deck.with_file_name("native-drafts"))
}


/// The drafts a file holds, none where it is missing or not understood.
pub(crate) fn read_drafts(path: &std::path::Path) -> HashMap<String, Kept> {
    std::fs::read(path).ok().and_then(|bytes| ipc::decode::<HashMap<String, Kept>>("drafts", &bytes).ok()).unwrap_or_default()
}

/// What the live app's file holds now.
pub(crate) fn read_drafts_file() -> HashMap<String, Kept> {
    drafts_file().map(|path| read_drafts(&path)).unwrap_or_default()
}
