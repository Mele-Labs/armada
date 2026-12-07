//! Detects which Mac changes fit inside the reloadable view boundary.

/// The Voyage page is the first page with a separately loaded view. Its
/// state, crate entry point and dependencies belong to the running host.
const VOYAGE_VIEW: &str = "crates/armada-mac/parts/voyage/src/view/";

pub(super) fn view_only(paths: &[&str]) -> bool {
    !paths.is_empty() && paths.iter().all(|path| {
        path.strip_prefix(VOYAGE_VIEW).is_some_and(|view| {
            view.ends_with(".rs") && !view.split('/').any(|part| matches!(part, "" | "." | ".."))
        })
    })
}

#[cfg(test)]
mod tests {
    use super::view_only;

    #[test]
    fn mac_preview_push_reloads_only_the_page_view() {
        assert!(view_only(&[
            "crates/armada-mac/parts/voyage/src/view/mod.rs",
            "crates/armada-mac/parts/voyage/src/view/crew.rs",
        ]));
    }

    #[test]
    fn mac_preview_push_requires_restart_when_the_view_and_host_change() {
        let view = "crates/armada-mac/parts/voyage/src/view/mod.rs";
        for host in [
            "crates/armada-mac/parts/voyage/src/lib.rs",
            "crates/armada-mac/parts/voyage/Cargo.toml",
            "crates/armada-mac/parts/model/src/lib.rs",
            "crates/ipc/src/preview.rs",
            "crates/fleet/src/previewing.rs",
        ] {
            assert!(!view_only(&[view, host]), "{host}");
        }
    }

    #[test]
    fn mac_preview_push_does_not_reload_an_empty_change_or_an_unregistered_page() {
        assert!(!view_only(&[]));
        assert!(!view_only(&["crates/armada-mac/parts/kit/src/view/mod.rs"]));
    }
}
