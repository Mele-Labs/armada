//! Routes each offered tip to the previews affected by its changes from main.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use ipc::PreviewOfferRow;

use crate::previewing::MAIN;

const APPS: [&str; 3] = ["classic", "mac", "pocket"];
pub(crate) const TARGETS: [&str; 4] = ["classic", "mac", "pocket", "fleet"];

pub(crate) fn pocket_installed(support: &Path) -> BTreeMap<String, String> {
    std::fs::read_to_string(support.join("preview-pocket-held")).unwrap_or_default()
        .lines().skip(2).filter_map(|line| line.split_once('\t'))
        .map(|(branch, tip)| (branch.to_owned(), tip.to_owned())).collect()
}

pub(crate) async fn branches(root: Option<PathBuf>, rows: &[PreviewOfferRow]) -> BTreeMap<String, Vec<String>> {
    let Some(root) = root else {
        return BTreeMap::new();
    };
    let offers: Vec<_> = rows.iter().map(|row| (row.branch.clone(), row.tip.clone())).collect();
    tokio::task::spawn_blocking(move || {
        let mut by_app: BTreeMap<String, Vec<String>> =
            TARGETS.into_iter().map(|target| (target.to_owned(), Vec::new())).collect();
        for (branch, tip) in offers {
            // Disable rename detection so moves between apps count at both ends.
            let Ok(diff) = Command::new("git")
                .current_dir(&root)
                .args(["diff", "--name-only", "--no-renames", "-z", &format!("{MAIN}...{tip}"), "--"])
                .output()
            else {
                continue;
            };
            if !diff.status.success() {
                continue;
            }
            let paths = String::from_utf8_lossy(&diff.stdout);
            for app in targets(paths.split_terminator('\0')) {
                by_app.entry(app.to_owned()).or_default().push(branch.clone());
            }
        }
        by_app
    }).await.unwrap_or_default()
}

fn targets<'a>(paths: impl IntoIterator<Item = &'a str>) -> Vec<&'static str> {
    let mut apps = [false; 3];
    let mut fleet = false;
    for path in paths {
        if path.starts_with("crates/bridge-native/") {
            apps[0] = true;
        } else if path.starts_with("crates/armada-mac/") {
            apps[1] = true;
        } else if path.starts_with("apps/pocket/") || path.starts_with("crates/pocket/") {
            apps[2] = true;
        } else if path.starts_with("crates/") || path.starts_with("scripts/")
            || path.starts_with("plugins/armada/") || matches!(path, "Cargo.toml" | "Cargo.lock" | "armada.yml")
        {
            fleet = true;
        } else if path.starts_with("packages/tokens/") || path.starts_with("packages/brand/")
            || path.starts_with("packages/icons/")
        {
            apps.fill(true);
        }
    }
    if fleet && apps.iter().any(|changed| *changed) {
        APPS.to_vec()
    } else if fleet {
        vec!["fleet"]
    } else {
        APPS.into_iter().zip(apps).filter_map(|(app, changed)| changed.then_some(app)).collect()
    }
}
