//! Tracker mods: checked without being run, tried against a repository Fleet serves, and handed to
//! a Manifest naming one only while the file it tried is the file that is there.
//! `docs/concepts/mods.md`, *Tracker mods*.

use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::sync::Arc;

use adapters::TaughtTrackers;
use api::Mods;
use ipc::{ManifestId, ModKind, TryTrackerMod};
use testkit::FakeWorkProduct;

use fleet::daemon::Fleet;
use fleet::mods::{scan, BuiltIn, BuiltIns, TrackerMods};
use fleet::repositories::{Located, SetUp};
use fleet_support::daemon::{a_fleet, fittings};
use fleet::test_support::tmp::TempDir;

const MOD_TOML: &str = "name = \"linear\"\nkind = \"tracker\"\nversion = \"0.1.0\"\n";

/// A fake tracker CLI in `dir` that touches `ran` whenever it runs, lists `LIN-1` and reads it.
fn fake_cli(dir: &Path) -> String {
    let path = dir.join("fake-tracker");
    let ran = dir.join("ran");
    let issue = r#"{"id":"LIN-1","title":"Fix it","url":"https://t.example/LIN-1","done":false}"#;
    std::fs::write(
        &path,
        format!(
            "#!/bin/sh\ntouch {}\ncase \"$1\" in\n  secret) echo tok ;;\n  search) echo '[{issue}]' ;;\n  show) echo '{issue}' ;;\nesac\n",
            ran.display()
        ),
    )
    .expect("the script");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("executable");
    path.display().to_string()
}

fn tracker_toml(program: &str) -> String {
    format!(
        "[guide]\nlanguage = \"Plain\"\nguide = \"Words.\"\nopen = \"open\"\nassigned_to_me = \"mine\"\n\n\
         [credential]\nargv = [\"{program}\", \"secret\"]\n\n\
         [search]\ntransport = \"cli\"\nargv = [\"{program}\", \"search\", \"{{query}}\"]\n\
         map = \"map({{reference: .id, title, url, closed: .done}})\"\n\n\
         [read]\ntransport = \"cli\"\nargv = [\"{program}\", \"show\", \"{{reference}}\"]\n\
         map = \"{{reference: .id, title, url, closed: .done}}\"\n"
    )
}

fn a_tracker_mod(mods: &Path, program: &str) {
    let at = mods.join("linear");
    std::fs::create_dir_all(&at).expect("a folder");
    std::fs::write(at.join("mod.toml"), MOD_TOML).expect("mod.toml");
    std::fs::write(at.join("tracker.toml"), tracker_toml(program)).expect("tracker.toml");
}

#[test]
fn scanning_a_tracker_mod_runs_none_of_its_commands() {
    let home = TempDir::new();
    let mods = home.path().join("mods");
    let program = fake_cli(home.path());
    a_tracker_mod(&mods, &program);

    let list = scan(&mods, &BTreeMap::new(), &Default::default());
    let row = &list.mods[0];
    assert_eq!((row.kind, row.valid, row.tried.is_some()), (Some(ModKind::Tracker), true, false), "{row:?}");
    let refused = TrackerMods::in_dir(mods.clone(), Default::default()).taught("linear").expect("a mod").expect_err("not tried");
    assert!(refused.said.contains("has not passed a try"), "{}", refused.said);
    assert!(!home.path().join("ran").exists(), "a scan or a lookup ran the tracker's command");
}

#[tokio::test]
async fn a_tracker_mod_is_used_only_while_the_file_it_tried_is_the_file_there() {
    let home = TempDir::new();
    let fleet = a_fleet(&home, FakeWorkProduct::changed(&[]));
    let mods = home.path().join("mods");
    a_tracker_mod(&mods, &fake_cli(home.path()));
    let manifest_id = ManifestId::carried(fleet.repositories().first().expect("served").manifest().id().as_str());

    let tried = fleet
        .try_tracker_mod(TryTrackerMod { name: "linear".into(), manifest_id: Some(manifest_id.clone()) })
        .await
        .expect("tried");
    assert!(tried.passed, "{tried:?}");
    assert_eq!((tried.listed, tried.read.as_deref()), (1, Some("LIN-1")));
    let listed = fleet.list_mods().await.expect("listed");
    assert_eq!(listed.mods[0].tried.as_ref().map(|it| it.passed), Some(true));
    let used = TrackerMods::in_dir(mods.clone(), Default::default()).taught("linear").expect("a mod").expect("tried");
    assert_eq!(used.guide().language, "Plain");

    let edited = format!("{}# edited\n", tracker_toml(&fake_cli(home.path())));
    std::fs::write(mods.join("linear/tracker.toml"), edited).expect("an edit");
    assert_eq!(fleet.list_mods().await.expect("listed").mods[0].tried, None, "an edit undoes the try");
    let refused = TrackerMods::in_dir(mods.clone(), Default::default()).taught("linear").expect("a mod").expect_err("untried");
    assert!(refused.said.contains("has not passed a try"), "{}", refused.said);

    std::fs::write(mods.join("linear/tracker.toml"), tracker_toml("/nowhere/tracker-cli")).expect("a broken one");
    let failed = fleet
        .try_tracker_mod(TryTrackerMod { name: "linear".into(), manifest_id: Some(manifest_id.clone()) })
        .await
        .expect("a failed try is an answer");
    assert!(!failed.passed);
    assert!(failed.reason.as_deref().unwrap_or_default().contains("`/nowhere/tracker-cli` is not installed"), "{failed:?}");
    let refused = TrackerMods::in_dir(mods.clone(), Default::default()).taught("linear").expect("a mod").expect_err("failed");
    assert!(refused.said.contains("failed its last try"), "{}", refused.said);
    assert_eq!(TrackerMods::in_dir(mods, Default::default()).taught("nothing-here"), None);
}

#[tokio::test]
async fn a_tracker_mod_edited_after_its_try_is_listed_stale_and_one_never_tried_is_not() {
    let home = TempDir::new();
    let fleet = a_fleet(&home, FakeWorkProduct::changed(&[]));
    let mods = home.path().join("mods");
    a_tracker_mod(&mods, &fake_cli(home.path()));
    let manifest_id = ManifestId::carried(fleet.repositories().first().expect("served").manifest().id().as_str());
    let row = || async { fleet.list_mods().await.expect("listed").mods.remove(0) };

    let never = row().await;
    assert_eq!((never.tried.is_some(), never.stale), (false, false), "never tried is not stale: {never:?}");

    fleet.try_tracker_mod(TryTrackerMod { name: "linear".into(), manifest_id: Some(manifest_id) }).await.expect("tried");
    let fresh = row().await;
    assert_eq!((fresh.tried.is_some(), fresh.stale), (true, false), "a try of this file is not stale: {fresh:?}");

    let edited = format!("{}# edited\n", tracker_toml(&fake_cli(home.path())));
    std::fs::write(mods.join("linear/tracker.toml"), edited).expect("an edit");
    let stale = row().await;
    assert_eq!((stale.tried.is_some(), stale.stale), (false, true), "an edit after the try is stale: {stale:?}");
}

#[tokio::test]
async fn a_try_that_names_no_repository_falls_back_to_the_first_served_where_no_manifest_names_the_mod() {
    let home = TempDir::new();
    let fleet = a_fleet(&home, FakeWorkProduct::changed(&[]));
    a_tracker_mod(&home.path().join("mods"), &fake_cli(home.path()));
    let first = fleet.repositories().first().expect("served").manifest().id().as_str().to_string();

    let tried = fleet.try_tracker_mod(TryTrackerMod { name: "linear".into(), manifest_id: None }).await.expect("tried");
    assert!(tried.passed, "{tried:?}");
    assert_eq!(tried.manifest_id.as_str(), first, "the answer names the repository it ran against");
}

#[tokio::test]
async fn a_try_that_names_no_repository_runs_against_the_first_whose_manifest_names_the_mod() {
    let home = TempDir::new();
    let fleet = a_fleet(&home, FakeWorkProduct::changed(&[]));
    a_tracker_mod(&home.path().join("mods"), &fake_cli(home.path()));
    let root = home.path().join("second");
    std::fs::create_dir_all(&root).expect("a checkout");
    let text = "version: 1\nid: 01SECONDMANIFEST\ntracker:\n  provider: linear\n";
    let manifest = config::Manifest::parse(&root.join("armada.yml"), text).expect("loads");
    fleet
        .repositories()
        .add(Located {
            root: root.to_string_lossy().to_string(),
            records_root: home.path().join("second-records").to_string_lossy().to_string(),
            set_up: Some(SetUp::of(manifest, Default::default())),
        })
        .expect("served");

    let tried = fleet.try_tracker_mod(TryTrackerMod { name: "linear".into(), manifest_id: None }).await.expect("tried");
    assert!(tried.passed, "{tried:?}");
    assert_eq!(tried.manifest_id.as_str(), "01SECONDMANIFEST", "the repository that uses the mod, not the first served");
}

#[tokio::test]
async fn a_scaffolded_tracker_validates_and_fails_its_try_until_it_names_a_real_command() {
    let home = TempDir::new();
    let fleet = a_fleet(&home, FakeWorkProduct::changed(&[]));
    fleet
        .scaffold_mod(ipc::ScaffoldMod { name: "teach".into(), description: None, kind: Some(ModKind::Tracker), session_id: None })
        .await
        .expect("scaffolded");
    let checked = fleet.validate_mod("teach".into()).await.expect("checked");
    assert!(checked.valid, "{:?}", checked.problems);
    let manifest_id = ManifestId::carried(fleet.repositories().first().expect("served").manifest().id().as_str());
    let tried = fleet
        .try_tracker_mod(TryTrackerMod { name: "teach".into(), manifest_id: Some(manifest_id.clone()) })
        .await
        .expect("tried");
    assert!(!tried.passed && tried.reason.as_deref().unwrap_or_default().contains("`tracker-cli` is not installed"), "{tried:?}");

    fleet
        .scaffold_mod(ipc::ScaffoldMod { name: "calm".into(), description: None, kind: None, session_id: None })
        .await
        .expect("a theme");
    let refused = fleet
        .try_tracker_mod(TryTrackerMod { name: "calm".into(), manifest_id: Some(manifest_id) })
        .await
        .expect_err("not a tracker");
    assert_eq!((refused.status(), refused.error().code.as_str()), (422, "fleet.unacceptable_mod"));
}

#[tokio::test]
async fn a_tracker_mod_switched_off_in_mods_is_not_used_by_a_manifest() {
    let home = TempDir::new();
    let fleet = a_fleet(&home, FakeWorkProduct::changed(&[]));
    let mods = home.path().join("mods");
    a_tracker_mod(&mods, &fake_cli(home.path()));
    let manifest_id = ManifestId::carried(fleet.repositories().first().expect("served").manifest().id().as_str());
    let tried = fleet.try_tracker_mod(TryTrackerMod { name: "linear".into(), manifest_id: Some(manifest_id) }).await.expect("tried");
    assert!(tried.passed, "{tried:?}");
    let lookup = TrackerMods::in_dir(mods, fleet.host().mod_switches.clone());

    fleet.set_mod_enabled(ipc::SetModEnabled { name: "linear".into(), enabled: false }).await.expect("off");
    let refused = lookup.taught("linear").expect("a mod").expect_err("switched off");
    assert_eq!(refused.said, "the tracker mod `linear` is switched off in Mods");

    fleet.set_mod_enabled(ipc::SetModEnabled { name: "linear".into(), enabled: true }).await.expect("on");
    assert!(lookup.taught("linear").expect("a mod").is_ok(), "on again, it is used");
}

/// **Tried here, kept here**: a built-in tracker is refused until a try on this machine passes, which
/// is kept in the machine's mods folder and never listed as a mod. A folder of its name wins.
#[tokio::test]
async fn a_built_in_tracker_is_used_once_a_try_here_passed_and_a_folder_of_its_name_wins() {
    let home = TempDir::new();
    let program = fake_cli(home.path());
    let text = tracker_toml(&program);
    let mut fitted = fittings(&home, FakeWorkProduct::changed(&[]));
    fitted.host.built_in_mods = BuiltIns::of(vec![BuiltIn::new("linear", &[("mod.toml", MOD_TOML), ("tracker.toml", &text)])]);
    let fleet = Arc::new(Fleet::assembled(fitted));
    let mods = fleet.mods_dir();
    let lookup = || TrackerMods::in_dir(mods.clone(), fleet.host().mod_switches.clone()).with_built_ins(fleet.host().built_in_mods.clone());

    assert_eq!(TrackerMods::in_dir(mods.clone(), Default::default()).taught("linear"), None, "no built-in mods, no tracker");
    let refused = lookup().taught("linear").expect("the built-in one").expect_err("not tried");
    assert!(refused.said.contains("has not passed a try"), "{}", refused.said);
    assert!(!home.path().join("ran").exists(), "a lookup ran the tracker's command");

    // By the bare name a Manifest's provider gives, and by its id.
    let manifest_id = ManifestId::carried(fleet.repositories().first().expect("served").manifest().id().as_str());
    for name in ["linear", "built-in:linear"] {
        let tried = fleet.try_tracker_mod(TryTrackerMod { name: name.into(), manifest_id: Some(manifest_id.clone()) }).await.expect("tried");
        assert!(tried.passed, "{name}: {tried:?}");
    }
    assert!(lookup().taught("linear").expect("the built-in one").is_ok(), "tried, it is used");
    assert!(mods.join(".built-in/linear/.tried.toml").is_file(), "the try is kept in this machine's mods folder");
    let listed = fleet.list_mods().await.expect("listed");
    assert_eq!(listed.mods.iter().map(|one| one.name.as_str()).collect::<Vec<_>>(), ["built-in:linear"], "the record is no mod");
    assert_eq!(listed.mods[0].tried.as_ref().map(|it| it.passed), Some(true));

    fleet.set_mod_enabled(ipc::SetModEnabled { name: "built-in:linear".into(), enabled: false }).await.expect("off");
    assert_eq!(lookup().taught("linear").expect("a mod").expect_err("off").said, "the tracker mod `linear` is switched off in Mods");
    fleet.set_mod_enabled(ipc::SetModEnabled { name: "built-in:linear".into(), enabled: true }).await.expect("on");

    // A folder of the same name is this machine's own, and untried it is refused though the built-in one passed.
    a_tracker_mod(&mods, &program);
    let refused = lookup().taught("linear").expect("the folder's").expect_err("the folder's own is untried");
    assert!(refused.said.contains("has not passed a try"), "{}", refused.said);
}

/// Shortcut ships: compiled in from `packages/mods/shortcut/`, and a valid tracker.
#[test]
fn the_shipped_shortcut_tracker_is_built_in_and_valid() {
    let compiled = BuiltIns::compiled();
    let shortcut = compiled.named("built-in:shortcut").expect("shortcut is built in");
    let checked = fleet::mods::examine_built_in(shortcut);
    assert!(checked.valid(), "{:?}", checked.problems);
    assert_eq!(checked.manifest.kind, Some(ModKind::Tracker));
}
