//! **A built walk is played headless before he is asked about it**, every walk of the row, and one
//! that does not play fails the row and is told to the Job. `crates/fleet/src/walk_plays.rs`.
//!
//! The app is a stand-in shell script: `names` lists two walks, and `snap` plays one headless, where
//! `sidebar` plays and leaves a picture and `footer` stops at its second step.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use api::Sessions;
use ipc::{ShowWindow, WalkBuildState};

use fleet::approved_looks::{played_with, Played};
use fleet::walk_plays::{after_plays, failed_told, play_ended, Stopped};
use fleet_support::native_walk::{another_repositorys, build_of, builds_with, built_all, kept_at, leased, shown, until, waiting_ids, BUILD_SCRIPT, OTHER, URL};
use fleet_support::peer::Placing;
use fleet_support::session_gate::in_its_slot_fitted;
use fleet_support::session_host::Rig;

/// What the failing walk's player prints last.
const STEP: &str = "step 2: nothing named 'Done' to press";

/// The app itself, as a file: `snap footer` fails at its second step, `snap sidebar` leaves one picture,
/// its line, and the env it was played with.
const APP: &str = r#"#!/bin/sh
if [ "$1" = names ]; then echo sidebar; echo footer; exit 0; fi
if [ "$1" = snap ]; then
  if [ "$2" = footer ]; then echo "playing footer" >&2; echo "step 2: nothing named 'Done' to press" >&2; echo >&2; exit 1; fi
  printf png > "$3/$2-01.png"
  echo "The sidebar opens" > "$3/$2-steps.txt"
  printf '%s %s' "$ARMADA_SESSION" "$ARMADA_FLEETS_BUILD" > "$3/env.txt"
  exit 0
fi
echo "$$ $(pwd -P) $@" >> starts.txt
exec sleep 60
"#;

/// What the repository's `build` runs: it writes [`APP`] as `out/app.sh`.
fn building_the_app() -> String {
    format!("mkdir -p out && cat > out/app.sh <<'EOF'\n{APP}EOF\nchmod +x out/app.sh")
}

/// `walks:` with `snap` as its headless play, or with no headless play where `plays` is false.
fn declared(home: &str, plays: bool) -> config::Manifest {
    let manifest = another_repositorys(home, "  take: with ${name} as ${walk}\n");
    if plays {
        return manifest;
    }
    let text = format!(
        "version: 1\nid: 01FIXTUREMANIFEST\nwalks:\n  build: sh {home}/{BUILD_SCRIPT}\n  binary: out/app.sh\n  list: ${{binary}} names\n  \
         open: ${{binary}} play ${{walk}} for ${{job}} at ${{url}} on ${{fleet_port}}\n"
    );
    config::Manifest::parse(Path::new("armada.yml"), &text).expect("walks with no headless play")
}

async fn rig(plays: bool) -> (Rig, ipc::SessionId) {
    let (rig, id) = in_its_slot_fitted(&Placing::nothing(), |fittings| {
        let home = fittings.host.home.clone();
        fittings.starting_in.as_mut().expect("a served repository").manifest = declared(&home, plays);
    })
    .await;
    leased(&rig, &id).await;
    builds_with(&rig, building_the_app());
    (rig, id)
}

fn sent(rig: &Rig) -> Vec<String> {
    rig.stand_in.process(1).sent.lock().unwrap().clone()
}

/// On 2 Dec 2026 he opened a walk that stopped at its second step, after a long build.
#[tokio::test]
async fn a_walk_whose_step_does_not_play_fails_its_row_tells_the_job_the_step_and_never_asks_him() {
    let (rig, id) = rig(true).await;
    rig.fleet.show_window(None, shown(&id, OTHER)).await.expect("shown");

    built_all(&rig).await;

    let failed = build_of(&rig, &id, OTHER).await.expect("a build");
    assert_eq!(failed.state, WalkBuildState::Failed, "never Ready: {failed:?}");
    assert_eq!(failed.why.as_deref(), Some(format!("the walk footer did not play: {STEP}").as_str()));
    assert!(failed.shots.is_empty());
    assert!(!waiting_ids(&rig, &id).await.contains(&format!("walk:{OTHER}")), "never on his list");
    until(|| async { sent(&rig).iter().any(|line| line.contains(OTHER) && line.contains(STEP) && line.contains("not asked about it until it plays")) }).await;
}

#[tokio::test]
async fn a_walk_that_plays_is_ready_with_its_pictures_and_was_played_with_the_builds_env() {
    let (rig, id) = rig(true).await;
    rig.fleet.show_window(None, shown(&id, URL)).await.expect("shown");

    built_all(&rig).await;

    let ready = build_of(&rig, &id, URL).await.expect("a build");
    assert_eq!(ready.state, WalkBuildState::Ready, "{ready:?}");
    let folder = kept_at(&rig, &ready.commit).parent().expect("its folder").join("shots/sidebar");
    let shots: Vec<(String, PathBuf)> = ready.shots.iter().map(|shot| (shot.say.clone(), PathBuf::from(&shot.picture))).collect();
    assert_eq!(shots, [("The sidebar opens".to_string(), folder.join("sidebar-01.png"))]);
    let env = std::fs::read_to_string(folder.join("env.txt")).expect("the play wrote its env");
    assert_eq!(env, format!("{} 1", id.as_str()), "the Job's session and Fleet's own mark, as the build has");
    assert!(waiting_ids(&rig, &id).await.contains(&format!("walk:{URL}")));
}

#[tokio::test]
async fn a_take_whose_walk_does_not_play_fails_the_row_and_the_card_never_shows_the_walk_that_did() {
    let (rig, id) = rig(true).await;
    let takes = vec![ipc::WindowTake { name: "Sidebar".into(), url: URL.into() }, ipc::WindowTake { name: "Footer".into(), url: OTHER.into() }];
    rig.fleet.show_window(None, ShowWindow { variations: takes, ..shown(&id, URL) }).await.expect("shown");

    built_all(&rig).await;

    let failed = build_of(&rig, &id, URL).await.expect("a build");
    assert_eq!(failed.state, WalkBuildState::Failed, "{failed:?}");
    assert!(failed.why.as_deref().is_some_and(|why| why.contains("the walk footer did not play") && why.contains(STEP)), "{failed:?}");
    assert!(failed.shots.is_empty(), "a Failed row carries no pictures");
    assert!(!waiting_ids(&rig, &id).await.contains(&format!("walk:{URL}")));
}

#[tokio::test]
async fn an_app_with_no_headless_play_is_not_played_and_its_walk_is_ready_with_no_pictures() {
    let (rig, id) = rig(false).await;
    // Played, `footer` would fail: Ready says it was not.
    rig.fleet.show_window(None, shown(&id, OTHER)).await.expect("shown");

    built_all(&rig).await;

    let ready = build_of(&rig, &id, OTHER).await.expect("a build");
    assert_eq!((ready.state, ready.shots.len()), (WalkBuildState::Ready, 0), "{ready:?}");
}

/// The real play, of the app as a file, with the env Fleet adds.
#[tokio::test]
async fn a_play_that_stops_ends_on_the_last_line_it_printed_and_one_that_plays_ends_well() {
    let scratch = fleet::test_support::tmp::TempDir::new();
    let app = scratch.path().join("app.sh");
    std::fs::write(&app, APP).expect("the app");
    std::fs::set_permissions(&app, std::fs::Permissions::from_mode(0o755)).expect("runs");
    let shots = scratch.path().join("shots");
    std::fs::create_dir_all(&shots).expect("a folder");
    let words = |walk: &str| vec![app.display().to_string(), "snap".to_string(), walk.to_string(), shots.display().to_string()];
    let env = [("ARMADA_SESSION".to_string(), "job-1".to_string()), ("ARMADA_FLEETS_BUILD".to_string(), "1".to_string())];

    let stopped = played_with(&app, &words("footer"), &env, checks_runner::Priority::Low).await;
    assert_eq!(play_ended(stopped), Err(STEP.to_string()));

    let played = played_with(&app, &words("sidebar"), &env, checks_runner::Priority::Low).await;
    assert_eq!(play_ended(played), Ok(()));
    assert_eq!(std::fs::read_to_string(shots.join("env.txt")).expect("its env"), "job-1 1");
}

#[test]
fn a_play_that_could_not_start_or_said_nothing_still_says_why() {
    assert_eq!(play_ended(Err("the app could not be started: gone".into())), Err("the app could not be started: gone".into()));
    let silent = Played { code: Some(3), stderr: "\n  \n".into() };
    assert_eq!(play_ended(Ok(silent)), Err("it exited Some(3) and printed nothing on stderr".into()));
}

#[test]
fn a_play_that_logs_why_it_stopped_ends_on_that_why() {
    let logged = format!(r#"{{"ts":"2026-12-02T10:00:00Z","level":"warn","component":"bridge","msg":"the walk did not play","fields":{{"walk":"footer","why":"{STEP}"}}}}"#);
    let stopped = Played { code: Some(1), stderr: format!("playing footer\n{logged}\n") };
    assert_eq!(play_ended(Ok(stopped)), Err(STEP.to_string()));
}

#[test]
fn the_row_carries_the_first_walks_pictures_and_fails_at_the_first_walk_that_did_not_play() {
    let shot = |say: &str| ipc::WalkShot { say: say.into(), picture: format!("/{say}.png") };
    let both = after_plays([("sidebar".to_string(), Ok(vec![shot("one")])), ("footer".to_string(), Ok(vec![shot("two")]))], &[]);
    assert_eq!(both.map(|pictures| pictures.shots.into_iter().map(|shot| shot.say).collect::<Vec<_>>()), Ok(vec!["one".to_string()]));

    let failed = after_plays([("sidebar".to_string(), Ok(vec![shot("one")])), ("footer".to_string(), Err(STEP.to_string()))], &[]);
    assert_eq!(failed.map(|_| ()), Err(format!("the walk footer did not play: {STEP}")));
}

#[test]
fn every_takes_pictures_are_kept_under_its_name_in_the_takes_order() {
    let shot = |say: &str| ipc::WalkShot { say: say.into(), picture: format!("/{say}.png") };
    let takes = [("Week bar".to_string(), "week-bar".to_string()), ("Week curve".to_string(), "week-curve".to_string())];
    let plays = [
        ("week-bar".to_string(), Ok(vec![shot("bar one"), shot("bar two")])),
        ("week-curve".to_string(), Ok(vec![shot("curve one")])),
    ];
    let pictures = after_plays(plays, &takes).expect("both played");
    let says = |shots: &[ipc::WalkShot]| shots.iter().map(|shot| shot.say.as_str()).collect::<Vec<_>>().join(",");
    assert_eq!(says(&pictures.shots), "bar one,bar two", "the first walk's, as native's card draws them");
    let named: Vec<(&str, String)> = pictures.take_shots.iter().map(|take| (take.take.as_str(), says(&take.shots))).collect();
    assert_eq!(named, [("Week bar", "bar one,bar two".to_string()), ("Week curve", "curve one".to_string())]);
}

#[test]
fn a_take_that_is_the_walk_shown_keeps_the_pictures_of_the_one_play_and_no_pictures_leave_no_takes() {
    let shot = |say: &str| ipc::WalkShot { say: say.into(), picture: format!("/{say}.png") };
    let takes = [("Shown".to_string(), "sidebar".to_string()), ("Other".to_string(), "footer".to_string())];
    let pictures = after_plays([("sidebar".to_string(), Ok(vec![shot("one")])), ("footer".to_string(), Ok(vec![shot("two")]))], &takes).expect("played");
    assert_eq!(pictures.take_shots.iter().map(|take| (take.take.as_str(), take.shots[0].say.as_str())).collect::<Vec<_>>(), [("Shown", "one"), ("Other", "two")]);

    let none = after_plays([("sidebar".to_string(), Ok(Vec::new())), ("footer".to_string(), Ok(Vec::new()))], &takes).expect("played");
    assert!(none.take_shots.is_empty(), "an app with no headless play draws no empty headings: {none:?}");
}

#[test]
fn the_job_is_told_the_walk_the_step_and_to_fix_it_and_commit() {
    let why = format!("the walk footer did not play: {STEP}");
    let told = failed_told(OTHER, "abc1234", &why, Stopped::Play);
    for said in [OTHER, "abc1234", "footer", STEP, "not asked about it until it plays", "commit"] {
        assert!(told.contains(said), "{said}: {told}");
    }
    assert!(failed_told(URL, "abc1234", "it broke", Stopped::Build).contains("until it builds"));
}
