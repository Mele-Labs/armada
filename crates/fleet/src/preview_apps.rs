//! Routes each offered tip to the previews affected by its changes from main.

mod mac_update;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use ipc::PreviewOfferRow;

use crate::previewing::MAIN;

const APPS: [&str; 3] = ["classic", "mac", "pocket"];
pub(crate) const TARGETS: [&str; 4] = ["classic", "mac", "pocket", "fleet"];

pub(crate) fn installed(support: &Path, app: &str) -> Vec<(String, String)> {
    std::fs::read_to_string(support.join(format!("preview-{app}-held"))).unwrap_or_default()
        .lines().skip(2).filter_map(|line| line.split_once('\t'))
        .map(|(branch, tip)| (branch.to_owned(), tip.to_owned())).collect()
}

#[derive(Default)]
pub(crate) struct RoutedBranches {
    pub apps: BTreeMap<String, Vec<String>>,
    pub fleet: Vec<String>,
    pub mac_view_only: Vec<String>,
}

pub(crate) async fn branches(root: Option<PathBuf>, rows: &[PreviewOfferRow]) -> RoutedBranches {
    let Some(root) = root else {
        return Default::default();
    };
    let offers: Vec<_> = rows.iter().map(|row| (row.branch.clone(), row.tip.clone())).collect();
    tokio::task::spawn_blocking(move || {
        let mut routed = RoutedBranches {
            apps: TARGETS.into_iter().map(|target| (target.to_owned(), Vec::new())).collect(),
            ..RoutedBranches::default()
        };
        if offers.is_empty() {
            return routed;
        }
        let Some(base) = adapters::preview_check::commit_of(&root, MAIN)
            .or_else(|| adapters::preview_check::commit_of(&root, "main"))
        else {
            return routed;
        };
        for (branch, tip) in offers {
            // Disable rename detection so moves between apps count at both ends.
            let Ok(diff) = Command::new("git")
                .current_dir(&root)
                .args(["diff", "--name-only", "--no-renames", "-z", &format!("{base}...{tip}"), "--"])
                .output()
            else {
                continue;
            };
            if !diff.status.success() {
                continue;
            }
            let paths = String::from_utf8_lossy(&diff.stdout);
            let paths: Vec<_> = paths.split_terminator('\0').collect();
            let (targets, fleet) = targets(paths.iter().copied());
            if fleet {
                routed.fleet.push(branch.clone());
            }
            if mac_update::view_only(&paths) {
                routed.mac_view_only.push(branch.clone());
            }
            for app in targets {
                routed.apps.entry(app.to_owned()).or_default().push(branch.clone());
            }
        }
        routed
    }).await.unwrap_or_default()
}

fn targets<'a>(paths: impl IntoIterator<Item = &'a str>) -> (Vec<&'static str>, bool) {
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
        (APPS.to_vec(), true)
    } else if fleet {
        // A Classic or Mac refresh restarts Fleet too, so a Fleet-only offer goes in both.
        (vec!["classic", "mac", "fleet"], true)
    } else {
        (APPS.into_iter().zip(apps).filter_map(|(app, changed)| changed.then_some(app)).collect(), false)
    }
}

#[cfg(test)]
mod tests {
    use super::targets;

    #[test]
    fn a_fleet_only_offer_goes_in_the_classic_and_mac_previews_that_restart_fleet() {
        assert_eq!(targets(["crates/fleet/src/lib.rs"]), (vec!["classic", "mac", "fleet"], true));
        assert_eq!(targets(["crates/bridge-native/src/lib.rs"]), (vec!["classic"], false));
    }
}
