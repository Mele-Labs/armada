use std::collections::BTreeMap;

use serde::Deserialize;

#[derive(Deserialize)]
pub struct Home {
    pub spec_version: u32,
    pub kind: String,
    pub parts: BTreeMap<String, Part>,
    pub focus: Vec<String>,
    pub tokens: BTreeMap<String, String>,
    pub slots: BTreeMap<String, Slot>,
    pub block_kinds: BTreeMap<String, String>,
    pub fields: Workspace,
}

#[derive(Deserialize)]
pub struct Part {
    pub label: String,
    pub operation: Option<String>,
    pub keys: Option<Vec<String>>,
}

#[derive(Deserialize)]
pub struct Slot {
    pub children: Vec<String>,
    pub accepts: Vec<String>,
}

#[derive(Deserialize)]
pub struct Workspace {
    pub project: String,
    pub context: String,
    pub day: String,
    pub summary: String,
    pub places: Vec<String>,
    pub pages: Vec<PageFolder>,
    pub posts: Vec<Post>,
    pub posts_summary: String,
    pub next_sitting: Sitting,
    pub progress: Item,
    pub budget: Budget,
}

#[derive(Deserialize)]
pub struct PageFolder {
    pub name: String,
    pub children: Vec<PageLink>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "kebab-case")]
pub enum PageId {
    FileViewerNotes,
    OfflineRecovery,
    SequoiaFocusSpec,
    ChangelogDraft,
}

#[derive(Deserialize)]
pub struct PageLink {
    pub route: PageId,
    pub name: String,
    pub icon: String,
}

#[derive(Deserialize)]
pub struct Post {
    pub name: String,
    pub state: String,
    pub trust: String,
    pub rank: usize,
    pub avatar: String,
}

#[derive(Deserialize)]
pub struct Sitting {
    pub waiting: String,
    pub items: Vec<Item>,
}

#[derive(Deserialize)]
pub struct Item {
    pub title: String,
    pub detail: String,
}

#[derive(Deserialize)]
pub struct Budget {
    pub harnesses: Vec<HarnessBudget>,
}

#[derive(Deserialize)]
pub struct HarnessBudget {
    pub name: String,
    pub used_percent: u8,
    pub reset: String,
}

impl HarnessBudget {
    pub fn fraction(&self) -> f32 {
        f32::from(self.used_percent.min(100)) / 100.
    }
}
