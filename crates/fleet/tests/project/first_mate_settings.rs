//! Each project's settings of the Operator, written once at start to `<machine>/first-mate/<project>.toml` for the first
//! mate's contract draft, and never written over.

use std::path::{Path, PathBuf};

use fleet_support::session_host::{rig_placing, Rig};

const AT: &str = "2026-11-20T10:00:00Z";

fn file_of(rig: &Rig, project: &str) -> PathBuf {
    let machine = Path::new(&rig.fleet.host().operator_journal_dir).parent().unwrap().parent().unwrap().to_path_buf();
    machine.join("first-mate").join(format!("{project}.toml"))
}

#[tokio::test]
async fn a_projects_operator_settings_are_written_once_with_its_roles_words_and_never_written_over() {
    let rig = rig_placing(None);
    {
        let mut store = rig.fleet.store().lock().await;
        for (key, word) in [("operator.role", "dispatcher"), ("operator.on", "false"), ("operator.name", "Mate"), ("operator.tool.merge", "true"), ("delivery", "open_pr")] {
            store.keep_project_learned("p1", key, word, AT).expect("kept");
        }
    }

    assert_eq!(rig.fleet.first_mate_settings_kept().await, 1, "one project kept any");
    let at = file_of(&rig, "p1");
    let text = std::fs::read_to_string(&at).expect("written");
    assert!(text.starts_with("# The Operator's settings for this project, kept for the first mate's contract draft.\n"), "{text}");
    let read: toml::Table = text.parse().expect("TOML");
    assert_eq!(read["project"].as_str(), Some("p1"));
    assert_eq!(read["role"].as_str(), Some("dispatcher"));
    assert_eq!(read["on"].as_bool(), Some(false));
    assert_eq!(read["name"].as_str(), Some("Mate"));
    assert_eq!(read["tool"]["merge"].as_bool(), Some(true));
    assert_eq!(read["role_words"].as_str(), adapters::role_rules("dispatcher").map(str::trim));
    assert!(!read.contains_key("delivery"), "only the Operator's rows");
    assert_eq!(rig.fleet.store().lock().await.project_learned("p1", "operator.role").expect("read").as_deref(), Some("dispatcher"), "no row is deleted");

    rig.fleet.store().lock().await.keep_project_learned("p1", "operator.name", "Other", AT).expect("kept");
    assert_eq!(rig.fleet.first_mate_settings_kept().await, 0, "the next start writes nothing");
    assert_eq!(std::fs::read_to_string(&at).expect("still there"), text, "the file is as it was");
}
