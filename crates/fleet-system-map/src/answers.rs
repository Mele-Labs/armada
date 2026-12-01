//! What Fleet knows of one part, in the nine sections Bridge shows. **Read from what Fleet already holds**: the feature
//! catalog, the Jobs' observed writes, git's own log, the issue lists and open pull requests kept. No forge call, no model.
//! Here are the reads of the checkout and the store; Fleet's `system_map::answers` puts the sections together.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use ipc::{PartOwner, PartPull};

use super::model::{holds, Mapped};
use super::repo::{extension_of, text_at};
use super::scanning::literals;
use crate::SystemMaps;

/// The window commits are counted over, in days.
pub const OWNER_DAYS: u32 = 30;
const MOST_OWNERS: usize = 6;
pub const MOST_DOCS: usize = 20;
/// The most documents read, and the largest one.
const DOCS_READ: usize = 300;
const DOC_LARGEST: u64 = 100_000;
/// The most files read for a log folder, and the most such folders named.
const LOGS_READ: usize = 120;
const MOST_LOGS: usize = 3;

fn is_doc(path: &str) -> bool {
    matches!(extension_of(path), "md" | "mdx" | "rst" | "txt") && (path.starts_with("docs/") || !path.contains('/') || path.to_ascii_lowercase().ends_with("readme.md"))
}

/// Whether `text` names the part: one of its folders, or its name as a whole word.
fn names(text: &str, name: &str, paths: &[String]) -> bool {
    let folder = |path: &String| {
        let path = path.trim_matches('/');
        path.len() >= 4 && path != "." && text.contains(path)
    };
    if paths.iter().any(folder) {
        return true;
    }
    let lower = text.to_ascii_lowercase();
    let name = name.to_ascii_lowercase();
    name.len() >= 4 && lower.match_indices(&name).any(|(at, _)| {
        let before = lower[..at].chars().next_back();
        let after = lower[at + name.len()..].chars().next();
        before.is_none_or(|c| !c.is_alphanumeric()) && after.is_none_or(|c| !c.is_alphanumeric())
    })
}

/// The commits each author made over `paths` in the last `OWNER_DAYS` days.
pub fn commit_counts(root: &Path, paths: &[String]) -> BTreeMap<String, u32> {
    let mut counts: BTreeMap<String, u32> = BTreeMap::new();
    let mut git = crate::git_in(root);
    git.args(["log", &format!("--since={OWNER_DAYS}.days"), "--format=%aN", "--"]);
    let specs: Vec<&str> = paths.iter().map(|path| path.trim_end_matches('/')).filter(|path| !path.is_empty() && *path != ".").collect();
    if specs.is_empty() && !paths.is_empty() {
        git.arg(".");
    }
    git.args(specs);
    let Ok(out) = git.output() else { return counts };
    if !out.status.success() {
        return counts;
    }
    for author in String::from_utf8_lossy(&out.stdout).lines().filter(|line| !line.is_empty()) {
        *counts.entry(author.to_string()).or_default() += 1;
    }
    counts
}

/// The share of the commits each author made, most first.
pub fn owners_from(counts: BTreeMap<String, u32>) -> Vec<PartOwner> {
    let total: u32 = counts.values().sum();
    let mut owners: Vec<(String, u32)> = counts.into_iter().collect();
    owners.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    owners.into_iter().take(MOST_OWNERS).map(|(name, count)| PartOwner { name, share: u8::try_from((count * 100 + total / 2) / total.max(1)).unwrap_or(100) }).collect()
}

/// The documents of the repository that name the part, as repository-relative paths.
pub fn docs_naming(root: &Path, map: &Mapped, name: &str, paths: &[String]) -> Vec<String> {
    let mut found = Vec::new();
    for (file, _) in map.files.iter().filter(|(file, _)| is_doc(file)).take(DOCS_READ) {
        if paths.iter().any(|path| holds(path, file)) && !paths.iter().any(|path| path.trim_matches('/') == ".") {
            // A document inside the part's own folder names it by being there.
            if !file.to_ascii_lowercase().ends_with("readme.md") {
                continue;
            }
        }
        if let Some(text) = text_at(root, file, DOC_LARGEST) {
            if names(&text, name, paths) {
                found.push(file.clone());
                if found.len() >= MOST_DOCS {
                    break;
                }
            }
        }
    }
    found
}

/// The documents at the root of the repository, README first and then `docs/`, as repository-relative paths.
pub fn root_docs(map: &Mapped) -> Vec<String> {
    let mut found: Vec<String> = map.files.iter().map(|(file, _)| file.clone()).filter(|file| is_doc(file)).collect();
    found.sort_by(|a, b| a.contains('/').cmp(&b.contains('/')).then_with(|| a.cmp(b)));
    found.truncate(MOST_DOCS);
    found
}

/// The folders of logs the part's code names: a quoted path that holds `log`.
pub fn logs_named(root: &Path, map: &Mapped, paths: &[String]) -> Vec<String> {
    let mut found: BTreeSet<String> = BTreeSet::new();
    let files = map.files.iter().map(|(file, _)| file).filter(|file| paths.iter().any(|path| holds(path, file)) && matches!(extension_of(file), "rs" | "py" | "js" | "ts" | "go" | "yml" | "yaml" | "toml")).take(LOGS_READ);
    for file in files {
        let Some(text) = text_at(root, file, 200_000) else { continue };
        for literal in literals(&text) {
            let lower = literal.to_ascii_lowercase();
            if (literal.starts_with("~/") || literal.starts_with('/')) && lower.contains("log") && !literal.contains(' ') && !literal.contains('{') && literal.len() < 120 && literal.matches('/').count() >= 2 {
                found.insert(literal.to_string());
            }
        }
        if found.len() >= MOST_LOGS {
            break;
        }
    }
    found.into_iter().take(MOST_LOGS).collect()
}

impl SystemMaps {
    /// Every open pull request of the repository `manifest`, from those the review lists kept.
    pub async fn pulls_open(&self, manifest: &str) -> Vec<PartPull> {
        let pulls = self.ctx.store().lock().await.open_pulls_kept().unwrap_or_default();
        pulls.into_iter().filter(|pull| pull.manifest_id == manifest).map(|pull| PartPull { number: pull.number, title: pull.title, author: pull.author }).collect()
    }

    /// The documents the Jobs that changed the feature's files read first, newest first, each once.
    pub async fn feature_docs(&self, feature_id: &str) -> Vec<String> {
        let links = self.ctx.store().lock().await.feature_links(feature_id).unwrap_or_default();
        let mut docs: Vec<String> = Vec::new();
        for link in links.iter().rev().filter(|link| link.kind == store::feature_link_kind::DOC) {
            if !docs.contains(&link.target) {
                docs.push(link.target.clone());
            }
        }
        docs
    }

    /// The open pull requests whose files fall in `paths` of the repository `manifest`, from those the review lists kept.
    pub async fn pulls(&self, manifest: &str, paths: &[String]) -> Vec<PartPull> {
        let pulls = self.ctx.store().lock().await.open_pulls_kept().unwrap_or_default();
        pulls
            .into_iter()
            .filter(|pull| pull.manifest_id == manifest && pull.files.iter().any(|file| paths.iter().any(|path| holds(path, file))))
            .map(|pull| PartPull { number: pull.number, title: pull.title, author: pull.author })
            .collect()
    }
}
