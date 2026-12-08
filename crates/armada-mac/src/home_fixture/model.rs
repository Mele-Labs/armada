use std::collections::BTreeMap;

use serde::Deserialize;

#[derive(Deserialize)]
pub(super) struct Home {
    pub spec_version: u32,
    pub kind: String,
    pub parts: BTreeMap<String, Part>,
    pub focus: Vec<String>,
    pub tokens: BTreeMap<String, String>,
    pub slots: BTreeMap<String, Slot>,
    pub fields: Workspace,
}

#[derive(Deserialize)]
pub(super) struct Part {
    pub label: String,
    pub operation: Option<String>,
    pub keys: Option<Vec<String>>,
}

#[derive(Deserialize)]
pub(super) struct Slot {
    pub children: Vec<String>,
}

#[derive(Deserialize)]
pub(super) struct Workspace {
    pub project: String,
    pub context: String,
    pub day: String,
    pub summary: String,
    pub places: Vec<String>,
    pub pages: PageFolder,
    pub posts: Vec<Post>,
    pub posts_summary: String,
    pub next_sitting: Sitting,
    pub progress: Item,
    pub budget: Budget,
}

#[derive(Deserialize)]
pub(super) struct PageFolder {
    pub name: String,
    pub children: Vec<PageLink>,
}

#[derive(Deserialize)]
pub(super) struct PageLink {
    pub name: String,
    pub icon: String,
}

#[derive(Deserialize)]
pub(super) struct Post {
    pub name: String,
    pub state: String,
    pub trust: String,
    pub rank: usize,
    pub avatar: String,
}

#[derive(Deserialize)]
pub(super) struct Sitting {
    pub time: String,
    pub status: String,
    pub waiting: String,
    pub items: Vec<Item>,
}

#[derive(Deserialize)]
pub(super) struct Item {
    pub title: String,
    pub detail: String,
}

#[derive(Deserialize)]
pub(super) struct Budget {
    pub used: String,
    pub reset: String,
    pub shares: Vec<(String, u8)>,
}

impl Budget {
    pub fn fraction(&self) -> f32 {
        self.shares.iter().map(|(_, share)| f32::from(*share) / 100.).sum()
    }
}
