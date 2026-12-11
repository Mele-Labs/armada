//! **A native walk is a screen of the native Bridge a Job shows on `armada://walk/<name>`**, built by
//! Fleet from the Job's own commit, opened by the person's press and owned by Fleet for as long as the
//! walk is. `crates/fleet/src/native_walks.rs`, `crates/fleet/src/walk_builds.rs`.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use api::Sessions;
use ipc::{SessionRow, ShowWindow, WalkBuildState, WalkStep, WindowClosed, WithdrawWindow};

use fleet_support::session_gate::{in_its_slot, in_its_slot_fitted};
use fleet_support::peer::Placing;
#[allow(unused_imports)]
use fleet_support::native_walk::*;


#[tokio::test]
async fn show_window_takes_a_native_walk_address_and_refuses_what_only_a_web_page_takes_on_it() {
    let (rig, id) = walking_slot().await;
    leased(&rig, &id).await;
    let record = rig.fleet.show_window(None, shown(&id, URL)).await.expect("a native walk is shown");
    assert!(record.attachments.iter().any(|one| one.target == URL), "kept on the ledger as any window is");
    assert_eq!(rig.fleet.walk_open(id.as_str()).await.as_deref(), Some(URL));

    let step: Vec<WalkStep> = ipc::decode("a step", br#"[{"say":"Look","look":{"role":"button","name":"Add"}}]"#).expect("a step");
    let steps = said(rig.fleet.show_window(None, ShowWindow { steps: step, ..shown(&id, OTHER) }).await);
    assert!(steps.contains("a native walk's steps live in the app that runs it"), "{steps}");
    let page = ipc::WindowTake { name: "A".into(), url: "http://localhost:5173/x".into() };
    let web = said(rig.fleet.show_window(None, ShowWindow { variations: vec![page], ..shown(&id, OTHER) }).await);
    assert!(web.contains("a native walk's address on every variation of a native walk"), "{web}");
    assert!(rig.fleet.show_window(None, ShowWindow { origins: vec!["https://login.example.com".into()], ..shown(&id, OTHER) }).await.is_err());
    assert!(rig.fleet.show_window(None, ShowWindow { sign_in: ipc::SignIn(vec![OTHER.into()]), ..shown(&id, OTHER) }).await.is_err());
    for bad in ["armada://walk/", "armada://walk/Sidebar", "armada://walk/a_b", "armada://walk/a/b"] {
        assert!(rig.fleet.show_window(None, shown(&id, bad)).await.is_err(), "{bad}");
    }
    assert_eq!(rig.fleet.walk_open(id.as_str()).await.as_deref(), Some(URL), "nothing refused was written");
}

#[tokio::test]
async fn a_repository_declaring_its_own_walk_is_built_readied_and_opened_through_the_declaration() {
    let (rig, id) = in_its_slot_fitted(&Placing::nothing(), |fittings| {
        let home = fittings.host.home.clone();
        fittings.starting_in.as_mut().expect("a served repository").manifest = another_repositorys(&home, "  take: with ${name} as ${walk}\n");
    })
    .await;
    leased(&rig, &id).await;
    builds_with(&rig, ANOTHER_APP.into());
    let takes = vec![ipc::WindowTake { name: "Sidebar".into(), url: URL.into() }, ipc::WindowTake { name: "Footer".into(), url: OTHER.into() }];
    rig.fleet.show_window(None, ShowWindow { variations: takes, ..shown(&id, URL) }).await.expect("shown");
    assert_eq!(state_of(&rig, &id, URL).await, Some(WalkBuildState::Building));

    built_all(&rig).await;

    assert_eq!(state_of(&rig, &id, URL).await, Some(WalkBuildState::Ready), "{:?}", build_of(&rig, &id, URL).await);
    opened(&rig, &id, URL, 1).await;
    let started = starts(&rig).remove(0);
    let said = format!("play sidebar for {} at {URL} on 12345 with Sidebar as sidebar with Footer as footer", id.as_str());
    assert!(started.ends_with(&said), "started as the declaration says: {started}");
    assert!(!started.contains("--walk"), "none of the native Bridge's own flags: {started}");
    let commit = build_of(&rig, &id, URL).await.expect("a build").commit;
    let kept = kept_at(&rig, &commit);
    assert_eq!(kept.file_name().and_then(|name| name.to_str()), Some("app.sh"), "kept under the name the declaration gives");
    assert!(kept.is_file());
}

#[tokio::test]
async fn mac_walks_keep_separate_builds_and_open_their_own_program() {
    const MAC: &str = "armada://walk/mac-home";
    let (rig, id) = in_its_slot_fitted(&Placing::nothing(), |fittings| {
        let home = &fittings.host.home;
        let text = format!(r#"version: 1
id: 01FIXTUREMANIFEST
walks:
  build: sh {home}/walk-build.sh
  binary: crates/bridge-native/target/release/bridge-native
  list: ${{binary}} --list-walks
  open: ${{binary}} --walk ${{walk}} --job ${{job}} --url ${{url}} --fleet-port ${{fleet_port}}
walk_targets:
  mac:
    build: sh {home}/mac-walk-build.sh
    binary: crates/other-app/target/debug/other-app
    list: ${{binary}} --list-walks
    open: ${{binary}} --walk ${{walk}} --job ${{job}} --url ${{url}} --fleet-port ${{fleet_port}}
"#);
        fittings.starting_in.as_mut().expect("a served repository").manifest =
            config::Manifest::parse(Path::new("armada.yml"), &text).expect("the walk manifest");
    }).await;
    leased(&rig, &id).await;
    builds_with(&rig, script(&["sidebar"]));
    let mac = script(&["mac-home"]).replace(
        "crates/bridge-native/target/release/bridge-native", "crates/other-app/target/debug/other-app",
    ).replace("crates/bridge-native/target/release", "crates/other-app/target/debug");
    std::fs::write(Path::new(&rig.fleet.host().home).join("mac-walk-build.sh"), mac).expect("the Mac build");
    rig.fleet.show_window(None, shown(&id, MAC)).await.expect("Mac walk shown");
    built_all(&rig).await;
    let held = build_of(&rig, &id, MAC).await.expect("Mac build");
    assert_eq!(held.state, WalkBuildState::Ready);
    let (key, selected) = rig.fleet.walks_declared(rig.manifest.as_str(), "mac-home").expect("Mac recipe");
    let mac = fleet::walk_builds::binary_of(&rig.fleet.host().home, &key, &held.commit, &selected);
    assert!(mac.is_file());
    assert!(!kept_at(&rig, &held.commit).exists(), "the Mac build never builds Classic");
    rig.fleet.open_native_walk(press(&id, MAC)).await.expect("Mac walk opened");
    let started = mac.parent().expect("cache directory").join("starts.txt");
    until(|| async { started.is_file() }).await;
    let args = std::fs::read_to_string(started).expect("Mac launch arguments");
    assert!(args.contains(" --walk mac-home "), "{args}");
    rig.fleet.show_window(None, shown(&id, URL)).await.expect("Classic walk shown");
    built_all(&rig).await;
    assert_eq!(state_of(&rig, &id, URL).await, Some(WalkBuildState::Ready));
    assert!(kept_at(&rig, &held.commit).is_file());
}

#[tokio::test]
async fn a_repository_whose_manifest_declares_no_walks_refuses_a_native_walk_and_names_the_field() {
    let (rig, id) = in_its_slot(&Placing::nothing()).await;
    leased(&rig, &id).await;

    let refused = said(rig.fleet.show_window(None, shown(&id, URL)).await);

    assert!(refused.contains("`walks:`") && refused.contains("armada.yml"), "{refused}");
    assert_eq!(rig.fleet.walk_open(id.as_str()).await, None, "nothing was written");
    rig.fleet.show_window(None, shown(&id, "http://localhost:5173/x")).await.expect("a page is still shown");
}

#[tokio::test]
async fn a_walk_with_takes_is_refused_where_the_declaration_has_no_take() {
    let (rig, id) = in_its_slot_fitted(&Placing::nothing(), |fittings| {
        let home = fittings.host.home.clone();
        fittings.starting_in.as_mut().expect("a served repository").manifest = another_repositorys(&home, "");
    })
    .await;
    leased(&rig, &id).await;
    let takes = vec![ipc::WindowTake { name: "Sidebar".into(), url: URL.into() }, ipc::WindowTake { name: "Footer".into(), url: OTHER.into() }];

    let refused = said(rig.fleet.show_window(None, ShowWindow { variations: takes, ..shown(&id, URL) }).await);

    assert!(refused.contains("walks.take"), "{refused}");
    rig.fleet.show_window(None, shown(&id, URL)).await.expect("a walk with no takes is shown");
}

#[tokio::test]
async fn a_native_walk_the_build_he_runs_lacks_reaches_him_at_once_marked_building_at_the_jobs_commit() {
    let (rig, id) = walking_slot().await;
    let slot = leased(&rig, &id).await;
    builds_with(&rig, script(&["sidebar"]));
    assert!(!build(&rig).join(APP).exists(), "he has no build that plays it");

    rig.fleet.show_window(None, shown(&id, URL)).await.expect("accepted");

    let building = build_of(&rig, &id, URL).await.expect("a build on the row");
    assert_eq!((building.state, building.commit.as_str()), (WalkBuildState::Building, git(&slot, &["rev-parse", "HEAD"]).as_str()));
    assert!(waiting_ids(&rig, &id).await.contains(&format!("walk:{URL}")), "it reaches him while it builds, marked Building");
    let short = &building.commit[..7];
    built_all(&rig).await;
    // The row says Building, so the Job is told nothing of it (owner, 10 Dec 2026).
    let sent = rig.stand_in.process(1).sent.lock().unwrap().clone();
    assert!(sent.iter().all(|line| !line.contains(&format!("is building from {short}"))), "{sent:?}");
}

#[tokio::test]
async fn a_build_that_plays_the_walk_and_its_takes_is_ready_and_keeps_asking_him() {
    let (rig, id) = walking_slot().await;
    leased(&rig, &id).await;
    builds_with(&rig, script(&["sidebar", "footer"]));
    let takes = vec![ipc::WindowTake { name: "Sidebar".into(), url: URL.into() }, ipc::WindowTake { name: "Footer".into(), url: OTHER.into() }];
    rig.fleet.show_window(None, ShowWindow { variations: takes, ..shown(&id, URL) }).await.expect("shown");
    assert!(waiting_ids(&rig, &id).await.contains(&format!("walk:{URL}")), "building, it asks him already");

    built_all(&rig).await;

    assert_eq!(state_of(&rig, &id, URL).await, Some(WalkBuildState::Ready));
    assert!(waiting_ids(&rig, &id).await.contains(&format!("walk:{URL}")), "ready: it asks him");
}

/// He said on 4 Dec 2026 that a Job read as having a question when it had none: its walk was still building.
#[tokio::test]
async fn a_job_whose_only_item_is_a_building_walk_is_working_and_asks_once_the_walk_is_built() {
    let (rig, id) = walking_slot().await;
    leased(&rig, &id).await;
    builds_with(&rig, script(&["sidebar"]));
    rig.fleet.show_window(None, shown(&id, URL)).await.expect("shown");
    assert_eq!(state_of(&rig, &id, URL).await, Some(WalkBuildState::Building));
    assert!(waiting_ids(&rig, &id).await.contains(&format!("walk:{URL}")), "it stands on his list, marked Building");
    let node = || async {
        let record = api::HostedSessions::get_session(std::sync::Arc::clone(&rig.fleet), id.clone()).await.expect("the Job").session;
        let mut root = record.clone();
        root.id = ipc::SessionId::carried("parent");
        let below = [fleet::job_map::Below { record, started_by: "parent".into(), steps: Vec::new() }];
        fleet::job_map::map_of(&root, &below, 1).nodes.into_iter().find(|one| one.id == id.as_str()).expect("its node")
    };

    let building = node().await;
    assert_eq!((building.state, building.ask.is_none()), (ipc::JobMapState::Working, true), "a walk still building asks him nothing");

    built_all(&rig).await;
    let ready = node().await;
    assert_eq!(ready.state, ipc::JobMapState::Asking, "built, the walk is his to look at");
    assert_eq!(ready.ask.map(|ask| ask.id), Some(format!("walk:{URL}")));
}

#[tokio::test]
async fn a_build_that_does_not_play_the_walk_fails_names_it_to_the_job_and_asks_him_nothing() {
    let (rig, id) = walking_slot().await;
    leased(&rig, &id).await;
    builds_with(&rig, script(&["footer"]));
    rig.fleet.show_window(None, shown(&id, URL)).await.expect("shown");

    built_all(&rig).await;

    let failed = build_of(&rig, &id, URL).await.expect("a build");
    assert_eq!(failed.state, WalkBuildState::Failed);
    assert!(failed.why.as_deref().is_some_and(|why| why.contains("has no walk named sidebar")), "{failed:?}");
    assert!(!waiting_ids(&rig, &id).await.contains(&format!("walk:{URL}")), "never a Needs you item for him");
    let sent = || rig.stand_in.process(1).sent.lock().unwrap().clone();
    until(|| async { sent().iter().any(|line| line.contains("has no walk named sidebar") && line.contains(URL)) }).await;
}

#[tokio::test]
async fn a_failed_cargo_build_is_told_as_its_last_twenty_lines() {
    let (rig, id) = walking_slot().await;
    leased(&rig, &id).await;
    builds_with(&rig, "for n in $(seq 1 30); do echo \"line $n\" >&2; done; exit 101".into());
    rig.fleet.show_window(None, shown(&id, URL)).await.expect("shown");

    built_all(&rig).await;

    let why = build_of(&rig, &id, URL).await.and_then(|build| build.why).expect("why it failed");
    assert!(why.contains("line 30") && why.contains("line 11") && !why.contains("line 10\n"), "{why}");
    assert_eq!(state_of(&rig, &id, URL).await, Some(WalkBuildState::Failed));
}

#[tokio::test]
async fn a_job_that_holds_no_slot_has_nothing_to_build_and_is_told() {
    let (rig, id) = walking_slot().await;
    let mut hosting = rig.fleet.store().lock().await.hosting(id.as_str()).expect("read").expect("hosted");
    hosting.lease_slot = None;
    rig.fleet.store().lock().await.keep_hosting(&hosting).expect("kept");
    // Nor does the pool lease it one, which the walk would build from in the ledger's place.
    let mut lease = PathBuf::from(adapter_traits::slot_path(&rig.root, 1)).into_os_string();
    lease.push(".lease");
    std::fs::remove_file(&lease).expect("the pool's lease");

    rig.fleet.show_window(None, shown(&id, URL)).await.expect("shown");
    rig.fleet.walk_builds_driven().await;

    let failed = build_of(&rig, &id, URL).await.expect("a build");
    assert_eq!(failed.state, WalkBuildState::Failed);
    assert!(failed.why.as_deref().is_some_and(|why| why.contains("holds no slot")), "{failed:?}");
    let sent = || rig.stand_in.process(1).sent.lock().unwrap().clone();
    until(|| async { sent().iter().any(|line| line.contains("holds no slot")) }).await;
}

#[tokio::test]
async fn a_branch_that_moved_is_built_again_where_the_jobs_turn_ends_and_the_press_opens_the_new_build() {
    let (rig, id) = walking().await;
    let slot = PathBuf::from(adapter_traits::slot_path(&rig.root, 1));
    opened(&rig, &id, URL, 1).await;
    let first = build_of(&rig, &id, URL).await.expect("a build").commit;

    let moved = commit(&slot, "second");
    rig.fleet
        .report_session(ipc::SessionReport { harness: adapters::HOSTED_HARNESS.into(), session_id: id.clone(), fact: ipc::SessionFact::TurnCompleted { said: None } })
        .await
        .expect("the turn ended");

    let building = build_of(&rig, &id, URL).await.expect("a build");
    assert_eq!((building.state, building.commit.as_str()), (WalkBuildState::Building, moved.as_str()), "no one asked");
    assert!(waiting_ids(&rig, &id).await.contains(&format!("walk:{URL}")), "it still reaches him while it builds again");
    let refused = said(rig.fleet.open_native_walk(press(&id, URL)).await);
    assert!(refused.contains("still building"), "{refused}");

    built_all(&rig).await;

    assert_eq!(build_of(&rig, &id, URL).await.map(|build| (build.state, build.commit)), Some((WalkBuildState::Ready, moved.clone())));
    assert_ne!(first, moved);
    let opened_again = rig.fleet.open_native_walk(press(&id, URL)).await.expect("opened");
    assert!(opened_again.started, "the newer commit stops the walk of the older and starts again");
    until(|| async { starts(&rig).len() == 2 }).await;
    for commit in [&first, &moved] {
        assert!(kept_at(&rig, commit).is_file(), "the first build stays beside the second: {commit}");
    }
}

/// The one build Fleet runs at a time went for 17 minutes on 28 Nov 2026 to a walk shown twice and then
/// withdrawn: the first showing's row was still open, so the Job's next commit built it again.
#[tokio::test]
async fn a_walk_shown_again_and_then_withdrawn_is_not_built_when_the_branch_moves() {
    let (rig, id) = walking().await;
    let slot = PathBuf::from(adapter_traits::slot_path(&rig.root, 1));
    shown_ready(&rig, &id, URL).await;
    rig.fleet.withdraw_window(None, WithdrawWindow { url: URL.into(), session_id: Some(id.clone()) }).await.expect("withdrawn");

    commit(&slot, "second");
    rig.fleet
        .report_session(ipc::SessionReport { harness: adapters::HOSTED_HARNESS.into(), session_id: id.clone(), fact: ipc::SessionFact::TurnCompleted { said: None } })
        .await
        .expect("the turn ended");

    assert!(rig.fleet.walk_builds().next_for_test().is_none(), "the walk he was shown first was built again");
}

#[tokio::test]
async fn a_walk_his_running_build_holds_at_the_jobs_commit_is_played_from_it_and_nothing_is_built() {
    let (rig, id) = walking_slot().await;
    let slot = leased(&rig, &id).await;
    let head = git(&slot, &["rev-parse", "HEAD"]);
    // His build is the preview, at the Job's very commit, and plays the walk.
    let root = Path::new(&rig.root);
    std::fs::create_dir_all(root.join("scripts")).expect("scripts");
    std::fs::write(root.join("scripts/restart-build"), "#!/bin/sh\n").expect("the wrapper");
    git(root, &["init", "--quiet"]);
    git(root, &["fetch", "--quiet", slot.to_str().expect("a path"), "HEAD"]);
    let support = fleet::runtime::support_dir(&rig.fleet.host().home);
    std::fs::create_dir_all(&support).expect("support");
    std::fs::write(support.join("restart-source"), format!("{}/.armada/preview", rig.root)).expect("source");
    std::fs::write(support.join("restart-commit"), &head).expect("commit");
    let app = build(&rig).join(APP);
    std::fs::create_dir_all(app.parent().expect("a folder")).expect("his build");
    std::fs::write(&app, "#!/bin/sh\necho sidebar\n").expect("his app");
    std::fs::set_permissions(&app, std::fs::Permissions::from_mode(0o755)).expect("runs");
    // A build would fail: Ready below is his build played, never one compiled.
    builds_with(&rig, "exit 101".into());

    rig.fleet.show_window(None, shown(&id, URL)).await.expect("shown");

    assert_eq!(build_of(&rig, &id, URL).await.map(|build| (build.state, build.commit)), Some((WalkBuildState::Building, head.clone())), "played before it is Ready");
    assert!(kept_at(&rig, &head).is_file(), "his build is kept as the build of the Job's commit");
    built_all(&rig).await;
    assert_eq!(build_of(&rig, &id, URL).await.map(|build| (build.state, build.commit)), Some((WalkBuildState::Ready, head.clone())));
    assert!(waiting_ids(&rig, &id).await.contains(&format!("walk:{URL}")));
}

#[tokio::test]
async fn a_walk_left_building_by_a_fleet_that_stopped_is_built_when_fleet_starts_again() {
    let (rig, id) = walking_slot().await;
    leased(&rig, &id).await;
    builds_with(&rig, script(&["sidebar", "footer"]));
    rig.fleet.show_window(None, shown(&id, URL)).await.expect("shown");
    // The queue is Fleet's memory alone: a restart loses the ask and leaves the row reading Building.
    let lost = rig.fleet.walk_builds().next_for_test().expect("the build was asked for");
    rig.fleet.walk_builds().done_for_test();
    assert_eq!(lost.url, URL);
    assert_eq!(state_of(&rig, &id, URL).await, Some(WalkBuildState::Building));

    built_all(&rig).await;

    assert_eq!(state_of(&rig, &id, URL).await, Some(WalkBuildState::Ready), "nothing built the walk a restart left Building");
    assert!(waiting_ids(&rig, &id).await.contains(&format!("walk:{URL}")), "it asks him once built");
}

#[tokio::test]
async fn a_walk_that_failed_is_refused_on_the_press_with_why() {
    let (rig, id) = walking_slot().await;
    leased(&rig, &id).await;
    builds_with(&rig, "echo broke >&2; exit 1".into());
    rig.fleet.show_window(None, shown(&id, URL)).await.expect("shown");

    let building = said(rig.fleet.open_native_walk(press(&id, URL)).await);
    assert!(building.contains("still building"), "{building}");
    built_all(&rig).await;
    let failed = said(rig.fleet.open_native_walk(press(&id, URL)).await);

    assert!(failed.contains("the build failed") && failed.contains("broke"), "{failed}");
    assert!(!running(&rig, &id, URL));
}

#[tokio::test]
async fn a_build_gone_since_the_walk_was_ready_is_built_again_and_the_press_is_refused() {
    let (rig, id) = walking().await;
    let commit = build_of(&rig, &id, URL).await.expect("a build").commit;
    std::fs::remove_file(kept_at(&rig, &commit)).expect("gone");

    let refused = said(rig.fleet.open_native_walk(press(&id, URL)).await);

    assert!(refused.contains("no longer kept"), "{refused}");
    assert_eq!(state_of(&rig, &id, URL).await, Some(WalkBuildState::Building));
    built_all(&rig).await;
    assert_eq!(state_of(&rig, &id, URL).await, Some(WalkBuildState::Ready));
    assert!(rig.fleet.open_native_walk(press(&id, URL)).await.expect("opened").started);
}

#[tokio::test]
async fn a_row_written_before_walks_were_built_runs_from_the_build_he_keeps() {
    let (rig, id) = walking_slot().await;
    leased(&rig, &id).await;
    builds_with(&rig, script(&["sidebar"]));
    rig.fleet.show_window(None, shown(&id, URL)).await.expect("shown");
    let row = rig.rows(&id).await.into_iter().rev().find(|row| matches!(row, SessionRow::Window { .. })).expect("the row");
    let SessionRow::Window { id: row_id, at, title, url, variations, steps, origins, brief, group, ended_at, .. } = row else { unreachable!() };
    rig.fleet.row_put(id.as_str(), SessionRow::Window { id: row_id, at, title, url, variations, steps, origins, brief, group, build: None, ended_at }).await;
    let binary = build(&rig).join(APP);
    std::fs::create_dir_all(binary.parent().unwrap()).expect("the app's folder");
    std::fs::write(&binary, "#!/bin/sh\necho \"$$ $(pwd -P) $@\" >> starts.txt\nexec sleep 60\n").expect("a build");
    std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o755)).expect("executable");

    rig.fleet.open_native_walk(press(&id, URL)).await.expect("opened");

    until(|| async { std::fs::read_to_string(build(&rig).join("starts.txt")).is_ok_and(|text| text.lines().count() == 1) }).await;
    assert!(running(&rig, &id, URL));
}

#[tokio::test]
async fn a_native_walk_he_closed_opens_again_and_one_withdrawn_or_never_shown_is_refused() {
    let (rig, id) = walking().await;
    assert!(rig.fleet.open_native_walk(press(&id, OTHER)).await.is_err(), "never shown");
    assert!(rig.fleet.open_native_walk(press(&id, "http://localhost:5173/x")).await.is_err(), "not a native walk's address");

    rig.fleet.window_closed(WindowClosed { session_id: id.clone(), url: URL.into() }).await.expect("closed");
    assert_eq!(rig.fleet.walk_open(id.as_str()).await.as_deref(), Some(URL), "closing it is not the end of the walk");
    assert!(rig.fleet.open_native_walk(press(&id, URL)).await.expect("his next Open opens it").started);
    // Waited for, so the withdraw cannot stop the app before it writes its line.
    until(|| async { starts(&rig).len() == 1 }).await;

    rig.fleet.withdraw_window(None, WithdrawWindow { url: URL.into(), session_id: Some(id.clone()) }).await.expect("withdrawn");
    assert!(!running(&rig, &id, URL), "the withdraw stopped it");
    assert!(rig.fleet.open_native_walk(press(&id, URL)).await.is_err(), "withdrawn");

    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(starts(&rig).len(), 1, "only his reopen started the app: {:?}", starts(&rig));
}

#[tokio::test]
async fn the_walk_runs_as_armada_from_a_bundle_of_its_own_around_the_jobs_built_app() {
    use std::os::unix::fs::MetadataExt;
    let (rig, id) = walking().await;
    opened(&rig, &id, URL, 1).await;
    let bundle = fleet::runtime::support_dir(&rig.fleet.host().home).join("walk/Armada.app/Contents");
    let info = std::fs::read_to_string(bundle.join("Info.plist")).expect("an Info.plist");
    assert!(info.contains("<key>CFBundleName</key><string>Armada</string>"), "{info}");
    assert!(info.contains("dev.armada.bridge.native.walk"), "apart from his running native Bridge: {info}");
    let linked = std::fs::metadata(bundle.join("MacOS/Armada")).expect("the executable");
    let commit = build_of(&rig, &id, URL).await.expect("a build").commit;
    let app = std::fs::metadata(kept_at(&rig, &commit)).expect("the built app");
    assert_eq!(linked.ino(), app.ino(), "a hard link to the Job's build, not a copy");
}

#[tokio::test]
async fn a_native_walk_opens_beside_a_page_shown_after_it() {
    let (rig, id) = walking().await;
    rig.fleet.show_window(None, shown(&id, "http://localhost:5792/?scenario=compare")).await.expect("a second tab");
    let opened = rig.fleet.open_native_walk(press(&id, URL)).await.expect("its tab is still open");
    assert!(opened.started);
}

#[tokio::test]
async fn two_presses_start_one_app_from_the_jobs_build_with_the_walk_the_job_the_address_and_fleets_port() {
    let (rig, id) = walking().await;

    let first = rig.fleet.open_native_walk(press(&id, URL)).await.expect("opened");
    let second = rig.fleet.open_native_walk(press(&id, URL)).await.expect("still ok");

    assert!(first.started && !second.started);
    until(|| async { starts(&rig).len() == 1 }).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    let line = starts(&rig);
    assert_eq!(line.len(), 1, "one process: {line:?}");
    let port = rig.fleet.host().port;
    let commit = build_of(&rig, &id, URL).await.expect("a build").commit;
    assert!(
        line[0].contains(&format!("/bins/{commit} --walk sidebar --job {} --url {URL} --fleet-port {port}", id.as_str())),
        "started in the Job's build, with the arguments the app reads: {line:?}"
    );
    assert!(running(&rig, &id, URL));
}

#[tokio::test]
async fn a_native_walks_variations_are_other_native_walks_and_the_app_starts_with_each_as_a_take() {
    let (rig, id) = walking_slot().await;
    leased(&rig, &id).await;
    builds_with(&rig, script(&["sidebar", "footer"]));
    let takes = vec![ipc::WindowTake { name: "Sidebar".into(), url: URL.into() }, ipc::WindowTake { name: "Footer".into(), url: OTHER.into() }];
    rig.fleet.show_window(None, ShowWindow { variations: takes, ..shown(&id, URL) }).await.expect("takes of one walk");
    built_all(&rig).await;

    opened(&rig, &id, URL, 1).await;

    let line = starts(&rig);
    assert!(line[0].contains(&format!("--url {URL} --fleet-port {} --take Sidebar=sidebar --take Footer=footer", rig.fleet.host().port)), "{line:?}");
}

#[tokio::test]
async fn the_app_goes_when_the_walk_is_closed_or_approved_and_stays_beside_another_tab() {
    let (rig, id) = walking().await;

    opened(&rig, &id, URL, 1).await;
    rig.fleet.window_closed(WindowClosed { session_id: id.clone(), url: URL.into() }).await.expect("closed");
    assert!(!running(&rig, &id, URL), "closed");

    shown_ready(&rig, &id, URL).await;
    opened(&rig, &id, URL, 2).await;
    shown_ready(&rig, &id, OTHER).await;
    assert!(running(&rig, &id, URL), "a page shown beside it leaves it running");

    opened(&rig, &id, OTHER, 3).await;
    rig.send(&id, &format!("Approved: {OTHER}")).await;
    assert!(!running(&rig, &id, OTHER), "approved");
    assert!(running(&rig, &id, URL), "approving one walk leaves the other");

    shown_ready(&rig, &id, OTHER).await;
    opened(&rig, &id, OTHER, 4).await;
    assert!(running(&rig, &id, OTHER), "opened again after its app went");
}

#[tokio::test]
async fn the_app_goes_when_the_job_ends_and_fleet_stops() {
    let (rig, id) = walking().await;

    opened(&rig, &id, URL, 1).await;
    rig.fleet.session_wound_up(id.as_str()).await;
    assert!(!running(&rig, &id, URL), "the job ended");

    shown_ready(&rig, &id, URL).await;
    opened(&rig, &id, URL, 2).await;
    assert!(running(&rig, &id, URL));
    rig.fleet.native_walks_stopped();
    assert!(!running(&rig, &id, URL), "fleet stopped");
}

#[tokio::test]
async fn ship_it_ends_the_walk_closes_the_first_you_approved_gate_and_tells_the_job_to_land_without_a_preview() {
    let (rig, id) = walking_slot().await;
    leased(&rig, &id).await;
    builds_with(&rig, script(&["sidebar", "footer"]));
    // The walk is shown once the plan is recorded: one shown before its gate opened closes none of it (armada-u25a).
    planned_on_his_approve(&rig, &id).await;
    shown_ready(&rig, &id, URL).await;
    opened(&rig, &id, URL, 1).await;

    rig.send(&id, &format!("Shipped: {URL}")).await;

    assert!(!running(&rig, &id, URL), "the walk ended");
    assert!(rig.fleet.walk_open(id.as_str()).await.is_none(), "the window is closed");
    assert_eq!(closed_gates(&rig, &id).await, [true, false, false], "the first open you_approved gate and no other");
    let sent = || rig.stand_in.process(1).sent.lock().unwrap().clone();
    until(|| async { sent().iter().any(|line| line.contains("He pressed Ship it: land the change without offering a preview.")) }).await;
    assert!(sent().iter().all(|line| !line.contains("then offer a preview")), "it was not told the other");
}

#[tokio::test]
async fn approve_ends_the_walk_closes_no_gate_and_tells_the_job_to_wire_it_then_offer_a_preview() {
    let (rig, id) = walking().await;
    planned_on_his_approve(&rig, &id).await;
    opened(&rig, &id, URL, 1).await;

    rig.send(&id, &format!("Approved: {URL}")).await;

    assert!(rig.fleet.walk_open(id.as_str()).await.is_none());
    assert_eq!(closed_gates(&rig, &id).await, [false, false, false], "Approve is not Ship it");
    let sent = || rig.stand_in.process(1).sent.lock().unwrap().clone();
    until(|| async { sent().iter().any(|line| line.contains("He approved the look: wire it, then offer a preview.")) }).await;
}

#[test]
fn ship_it_and_approve_both_name_the_address_in_the_two_shapes_the_bar_sends() {
    use fleet::session_host::walking::{approved_address, walk_pressed, Pressed};
    assert_eq!(walk_pressed("Shipped: armada://walk/sidebar"), Some((Pressed::ShipIt, "armada://walk/sidebar")));
    assert_eq!(walk_pressed("Shipped B, Needs you first: armada://walk/sidebar"), Some((Pressed::ShipIt, "armada://walk/sidebar")));
    assert_eq!(walk_pressed("Approved: armada://walk/sidebar\nmore"), Some((Pressed::Approve, "armada://walk/sidebar")));
    assert_eq!(approved_address("Shipped: armada://walk/sidebar"), Some("armada://walk/sidebar"));
    assert_eq!(approved_address("Shipped it, thanks"), None);
    assert_eq!(approved_address("Shipping: armada://walk/sidebar"), None);
}

/// **The wire the native app speaks in walk mode**: it skips the protocol-id check and uses these
/// three routes of Fleet and no other. They are written out whole, so a change to a path, a method
/// or a field of any of them fails here and not in a walk of a branch built before the change.
#[test]
fn the_routes_a_native_walk_speaks_keep_the_paths_methods_and_fields_older_builds_send() {
    let route = |operation: &str| {
        let found = api::SERVED.iter().find(|one| one.operation == operation).unwrap_or_else(|| panic!("{operation} is not served"));
        format!("{} {}", found.method, found.path)
    };
    assert_eq!(route("send_session_message"), "POST /sessions/message");
    assert_eq!(route("send_session_note"), "POST /sessions/note");
    assert_eq!(route("send_session_notes"), "POST /sessions/notes");
    assert_eq!(route("window_closed"), "POST /sessions/window/closed");

    // The approval: `text` is "Approved: <url>", which Fleet reads as the end of the walk. Body
    // types that flatten another read as `object`, so the inner type is pinned and the body decoded below.
    assert_eq!(ipc::shape::of::<ipc::SendSessionMessage>(), MESSAGE);
    assert_eq!(fleet::session_host::walking::approved_address("Approved: armada://walk/sidebar"), Some("armada://walk/sidebar"));
    // Ship it, as the bar sends it: Fleet reads it as the end of the walk too.
    assert_eq!(fleet::session_host::walking::approved_address("Shipped: armada://walk/sidebar"), Some("armada://walk/sidebar"));
    assert_eq!(ipc::shape::of::<ipc::SessionNote>(), NOTE);
    assert_eq!(ipc::shape::of::<ipc::SendSessionNotes>(), format!("{{session_id: string, notes: [{NOTE}]}}"));
    assert_eq!(ipc::shape::of::<ipc::WindowClosed>(), "{session_id: string, url: string}");

    let message: ipc::SendSessionMessageBody =
        ipc::decode_body("a message", br#"{"session_id":"S1","text":"Approved: armada://walk/sidebar"}"#).expect("the approval the app sends");
    assert_eq!(message.message.text, "Approved: armada://walk/sidebar");
    let note = br#"{"session_id":"S1","said":"too tight","address":"armada://walk/sidebar",
        "place":{"selector":"sidebar > row","element":{"tag":"row","text":"Jobs"},"location":"/"},"state":{}}"#;
    let note: ipc::SendSessionNote = ipc::decode_body("a note", note).expect("the note the app sends");
    assert_eq!((note.note.said.as_str(), note.note.address.as_str()), ("too tight", "armada://walk/sidebar"));
    let closed: ipc::WindowClosed =
        ipc::decode_body("a closed window", br#"{"session_id":"S1","url":"armada://walk/sidebar"}"#).expect("the close the app sends");
    assert_eq!(closed.url, "armada://walk/sidebar");
}

/// [`script`], with an app whose headless play leaves two pictures and their lines, as the native Bridge's `--shots` does.
fn script_with_shots(walks: &[&str]) -> String {
    script(walks).replacen(
        "case \" $* \" in *' --check '*) exit 0;; esac",
        "case \" $* \" in *' --shots '*) printf png > \"$5/$2-01.png\"; printf png > \"$5/$2-02.png\"; printf 'The row reads Building\\nPress Open\\n' > \"$5/$2-steps.txt\"; exit 0;; esac\n\
         case \" $* \" in *' --check '*) exit 0;; esac",
        1,
    )
}

/// He asked on 30 Nov 2026 to see what a walk holds before he opens it, and that the pictures never fill the Job's context.
#[tokio::test]
async fn a_ready_walk_carries_a_picture_and_the_line_of_each_step_and_the_job_is_told_neither() {
    let (rig, id) = walking_slot().await;
    leased(&rig, &id).await;
    builds_with(&rig, script_with_shots(&["sidebar", "footer"]));

    shown_ready(&rig, &id, URL).await;

    let build = build_of(&rig, &id, URL).await.expect("a build");
    let says: Vec<&str> = build.shots.iter().map(|shot| shot.say.as_str()).collect();
    assert_eq!(says, ["The row reads Building", "Press Open"]);
    let kept = kept_at(&rig, &build.commit);
    for (shot, name) in build.shots.iter().zip(["sidebar-01.png", "sidebar-02.png"]) {
        assert_eq!(PathBuf::from(&shot.picture), kept.parent().expect("its folder").join("shots/sidebar").join(name), "beside the kept build");
        assert!(Path::new(&shot.picture).is_file());
    }
    let told: Vec<String> = rig
        .rows(&id)
        .await
        .into_iter()
        .filter_map(|row| match row {
            SessionRow::Message { text, .. } => Some(text),
            _ => None,
        })
        .collect();
    assert!(told.iter().all(|text| !text.contains(".png") && !text.contains("The row reads Building")), "{told:?}");
}

/// He said on 30 Nov 2026 that after his notes a walk still read as needing him, with no way to tell whether the Job was
/// still changing it or it was ready again.
#[tokio::test]
async fn notes_on_a_walk_read_as_changing_until_the_turn_ends_and_a_build_of_a_new_commit_holds_them() {
    let (rig, id) = walking().await;
    let slot = PathBuf::from(adapter_traits::slot_path(&rig.root, 1));
    let first = build_of(&rig, &id, URL).await.expect("a build").commit;
    let turn_ended = || async {
        rig.fleet
            .report_session(ipc::SessionReport { harness: adapters::HOSTED_HARNESS.into(), session_id: id.clone(), fact: ipc::SessionFact::TurnCompleted { said: None } })
            .await
            .expect("the turn ended");
    };

    rig.fleet.walk_notes_reached(id.as_str(), URL).await;
    let noted = build_of(&rig, &id, URL).await.and_then(|build| build.noted).expect("noted");
    assert_eq!((noted.changing, noted.on.as_str()), (true, first.as_str()));

    turn_ended().await;
    let unchanged = build_of(&rig, &id, URL).await.expect("a build");
    assert_eq!((unchanged.state, unchanged.commit.as_str()), (WalkBuildState::Ready, first.as_str()));
    assert_eq!(unchanged.noted.map(|noted| (noted.changing, noted.on)), Some((false, first.clone())), "a turn with no commit changed nothing");

    rig.fleet.walk_notes_reached(id.as_str(), URL).await;
    let moved = commit(&slot, "second");
    turn_ended().await;
    let building = build_of(&rig, &id, URL).await.expect("a build");
    assert_eq!((building.state, building.noted.as_ref().map(|noted| noted.changing)), (WalkBuildState::Building, Some(false)));

    built_all(&rig).await;
    let ready = build_of(&rig, &id, URL).await.expect("a build");
    assert_eq!((ready.state, ready.commit.as_str()), (WalkBuildState::Ready, moved.as_str()));
    assert_eq!(ready.noted.map(|noted| noted.on), Some(first), "his notes stay through the build, on the commit he wrote them on");
}

/// A batch of one note is sent as a single note, and it marks the walk changing as a batch of two does.
#[tokio::test]
async fn one_note_sent_on_a_walk_marks_it_changing() {
    let (rig, id) = walking().await;
    let note = br#"{"session_id":"S1","said":"too tight","address":"armada://walk/sidebar",
        "place":{"selector":"sidebar > row","element":{"tag":"row","text":"Jobs"},"location":"/"},"state":{}}"#;
    let note: ipc::SendSessionNote = ipc::decode_body("a note", note).expect("the note the app sends");
    assert_eq!(note.note.address, URL);

    let notes = ipc::SendSessionNotes { session_id: id.clone(), notes: vec![note.note] };
    api::HostedSessions::send_session_notes(std::sync::Arc::clone(&rig.fleet), notes).await.expect("sent");

    let noted = build_of(&rig, &id, URL).await.and_then(|build| build.noted);
    assert_eq!(noted.map(|noted| noted.changing), Some(true), "the walk reads as being changed");
}

/// What pruning leaves: an open walk's build and its Job's tree, and nothing once the walk ends.
#[tokio::test]
async fn an_open_walk_holds_its_build_and_its_jobs_tree_until_it_ends() {
    let (rig, id) = walking().await;
    let commit = build_of(&rig, &id, URL).await.expect("a build").commit;

    let (commits, jobs) = rig.fleet.walk_builds_held().await;
    assert!(commits.contains(&commit), "{commits:?}");
    assert!(jobs.contains(&fleet::walk_builds::key_of(id.as_str())), "{jobs:?}");

    rig.fleet.withdraw_window(None, WithdrawWindow { url: URL.into(), session_id: Some(id.clone()) }).await.expect("withdrawn");
    let (commits, _) = rig.fleet.walk_builds_held().await;
    assert!(!commits.contains(&commit), "an ended walk holds nothing: {commits:?}");
}

/// A Job held two slots on 4 Dec 2026, the walk committed in the second, and its walk was built twice
/// from the first, which had no walk of that name.
#[tokio::test]
async fn a_walk_committed_in_the_jobs_second_slot_is_built_from_that_slot_and_moves_only_with_it() {
    let (rig, id) = walking_slot().await;
    let first = leased(&rig, &id).await;
    let second = adapter_traits::slot_path(&rig.root, 2);
    std::fs::create_dir_all(&second).expect("a slot");
    std::fs::write(format!("{second}.lease"), format!("branch sessions/walk\nholder job {}\nsince 1\n", id.as_str())).expect("a lease record");
    let second = PathBuf::from(second);
    git(&second, &["init", "--quiet"]);
    let walk = commit(&second, "sidebar");
    builds_with(&rig, script(&["sidebar"]));
    let turn_ended = || async {
        rig.fleet
            .report_session(ipc::SessionReport { harness: adapters::HOSTED_HARNESS.into(), session_id: id.clone(), fact: ipc::SessionFact::TurnCompleted { said: None } })
            .await
            .expect("the turn ended");
    };

    rig.fleet.show_window(None, shown(&id, URL)).await.expect("shown");
    built_all(&rig).await;
    let ready = build_of(&rig, &id, URL).await.expect("a build");
    assert_eq!((ready.state, ready.commit.as_str()), (WalkBuildState::Ready, walk.as_str()), "built from the slot that holds the walk: {ready:?}");

    commit(&first, "elsewhere");
    turn_ended().await;
    assert_eq!(build_of(&rig, &id, URL).await.map(|build| build.commit), Some(walk), "a commit in the other slot does not move it");

    let moved = commit(&second, "more");
    turn_ended().await;
    let building = build_of(&rig, &id, URL).await.expect("a build");
    assert_eq!((building.state, building.commit.as_str()), (WalkBuildState::Building, moved.as_str()));
}
