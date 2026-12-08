//! **A native walk is a screen of the native Bridge a Job shows on `armada://walk/<name>`**, built by
//! Fleet from the Job's own commit, opened by the person's press and owned by Fleet for as long as the
//! walk is. `crates/fleet/src/native_walks.rs`, `crates/fleet/src/walk_builds.rs`.

use std::path::{Path, PathBuf};
use std::time::Duration;

use api::{HostedSessions, Sessions};
use ipc::{OpenNativeWalk, SessionId, SessionRow, ShowWindow, WalkBuild, WalkBuildState};

use crate::session_gate::in_its_slot_fitted;
use crate::session_host::Rig;
use crate::peer::Placing;

pub const URL: &str = "armada://walk/sidebar";
pub const OTHER: &str = "armada://walk/footer";
pub const APP: &str = "Armada.app/Contents/MacOS/Armada";

/// The kept build he runs, under the rig's own home: never this Mac's.
pub fn build(rig: &Rig) -> PathBuf {
    let home = rig.fleet.host().home.clone();
    assert_ne!(Some(home.as_str()), std::env::var("HOME").ok().as_deref(), "a test's home, never his");
    fleet::native_walks::running_build(&home)
}

pub fn shown(id: &SessionId, url: &str) -> ShowWindow {
    ShowWindow { url: url.into(), title: None, session_id: Some(id.clone()), ..Default::default() }
}

pub fn press(id: &SessionId, url: &str) -> OpenNativeWalk {
    OpenNativeWalk { session_id: id.clone(), url: url.into() }
}

/// What a refusal says.
pub fn said<T: std::fmt::Debug>(answer: Result<T, api::Refusal>) -> String {
    format!("{:?}", answer.expect_err("refused"))
}

/// Wait for `check`, which may take git and a script: a minute.
pub async fn until<F: std::future::Future<Output = bool>>(mut check: impl FnMut() -> F) {
    for _ in 0..6000 {
        if check().await {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("it did not come true within a minute");
}

/// `git <args>` in `at`, as a test's own author.
pub fn git(at: &Path, args: &[&str]) -> String {
    let done = std::process::Command::new("git")
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "commit.gpgsign=false", "-c", "core.hooksPath=/dev/null"])
        .args(args)
        .current_dir(at)
        .output()
        .expect("git runs");
    assert!(done.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&done.stderr));
    String::from_utf8_lossy(&done.stdout).trim().to_string()
}

/// The slot the Job holds, a repository with one commit.
pub async fn leased(rig: &Rig, id: &SessionId) -> PathBuf {
    let mut hosting = rig.fleet.store().lock().await.hosting(id.as_str()).expect("read").expect("hosted");
    hosting.lease_slot = Some(1);
    rig.fleet.store().lock().await.keep_hosting(&hosting).expect("kept");
    let slot = PathBuf::from(adapter_traits::slot_path(&rig.root, 1));
    std::fs::create_dir_all(&slot).expect("a slot");
    git(&slot, &["init", "--quiet"]);
    commit(&slot, "first");
    slot
}

/// One more commit on the slot's branch: the Job moved on. Its sha.
pub fn commit(slot: &Path, name: &str) -> String {
    std::fs::write(slot.join(format!("{name}.txt")), name).expect("a file");
    git(slot, &["add", "."]);
    git(slot, &["commit", "--quiet", "-m", name]);
    git(slot, &["rev-parse", "HEAD"])
}

/// What a build writes as the native Bridge: it plays `walks`, records where and how each walk was
/// started, then stays up. A headless play (`--check`, as his approval takes a look) is no start: it
/// runs off the send, so a line of its own would race the press counted after it.
pub fn script(walks: &[&str]) -> String {
    let said: String = walks.iter().map(|walk| format!("echo {walk}; ")).collect();
    format!(
        "mkdir -p crates/bridge-native/target/release && cat > crates/bridge-native/target/release/bridge-native <<'EOF'\n\
         #!/bin/sh\n\
         if [ \"$1\" = --list-walks ]; then {said}exit 0; fi\n\
         case \" $* \" in *' --check '*) exit 0;; esac\n\
         echo \"$$ $(pwd -P) $@\" >> starts.txt\n\
         exec sleep 60\n\
         EOF\n\
         chmod +x crates/bridge-native/target/release/bridge-native"
    )
}

/// The script a repository's declared `build` runs, in its home: what a test writes to say how the build goes.
pub const BUILD_SCRIPT: &str = "walk-build.sh";

/// An `armada.yml` declaring `walks:` as this repository's does, but for `build`, which is `script` in the home
/// the test is given so the build is a stand-in and not cargo.
pub fn declared(home: &str) -> config::Manifest {
    let text = format!(
        "version: 1\nid: 01FIXTUREMANIFEST\nwalks:\n  build: sh {home}/{BUILD_SCRIPT}\n  binary: crates/bridge-native/target/release/bridge-native\n  \
         list: ${{binary}} --list-walks\n  open: ${{binary}} --walk ${{walk}} --job ${{job}} --url ${{url}} --fleet-port ${{fleet_port}}\n  \
         take: --take ${{name}}=${{walk}}\n  shots: ${{binary}} --walk ${{walk}} --check --shots ${{shots}} --hold 0\n  \
         against: ${{binary}} --walk ${{walk}} --check --shots ${{shots}} --against ${{against}} --out ${{out}} --hold 0\n  \
         seed: crates/bridge-native/target\n"
    );
    config::Manifest::parse(Path::new("armada.yml"), &text).expect("walks as armada.yml declares them")
}

/// [`in_its_slot`] in a repository whose Manifest declares its walks.
pub async fn walking_slot() -> (Rig, SessionId) {
    in_its_slot_fitted(&Placing::nothing(), |fittings| {
        let home = fittings.host.home.clone();
        fittings.starting_in.as_mut().expect("a served repository").manifest = declared(&home);
    })
    .await
}

/// Fleet builds as `script` says, in place of cargo: the script the declared `build` runs.
pub fn builds_with(rig: &Rig, script: String) {
    std::fs::write(Path::new(&rig.fleet.host().home).join(BUILD_SCRIPT), script).expect("a build script");
}

/// Where the build of `commit` is kept in the rig's repository.
pub fn kept_at(rig: &Rig, commit: &str) -> PathBuf {
    let id = rig.manifest.as_str();
    let walks = rig.fleet.walks_declared(id).expect("declared");
    fleet::walk_builds::binary_of(&rig.fleet.host().home, &fleet::walk_builds::key_of(id), commit, &walks)
}

/// The walk's build on the newest open row of `url`.
pub async fn build_of(rig: &Rig, id: &SessionId, url: &str) -> Option<WalkBuild> {
    rig.rows(id).await.into_iter().rev().find_map(|row| match row {
        SessionRow::Window { url: shown, ended_at: None, build, .. } if shown == url => Some(build),
        _ => None,
    })?
}

pub async fn state_of(rig: &Rig, id: &SessionId, url: &str) -> Option<WalkBuildState> {
    build_of(rig, id, url).await.map(|build| build.state)
}

/// The notice loop's looks, until no build is waiting or running.
pub async fn built_all(rig: &Rig) {
    until(|| async {
        rig.fleet.walk_builds_driven().await;
        !rig.fleet.walk_builds().busy()
    })
    .await;
}

/// Show the walk and let its build end.
pub async fn shown_ready(rig: &Rig, id: &SessionId, url: &str) {
    rig.fleet.show_window(None, shown(id, url)).await.expect("shown");
    built_all(rig).await;
    assert_eq!(state_of(rig, id, url).await, Some(WalkBuildState::Ready), "{:?}", build_of(rig, id, url).await);
}

/// The ids on his list.
pub async fn waiting_ids(rig: &Rig, id: &SessionId) -> Vec<String> {
    let record = std::sync::Arc::clone(&rig.fleet).get_session(id.clone()).await.expect("the Job").session;
    record.waiting_for.into_iter().map(|item| item.id).collect()
}

/// A job holding a slot with a commit, whose build plays both walks, with a native walk shown and built.
pub async fn walking() -> (Rig, SessionId) {
    let (rig, id) = walking_slot().await;
    leased(&rig, &id).await;
    builds_with(&rig, script(&["sidebar", "footer"]));
    shown_ready(&rig, &id, URL).await;
    (rig, id)
}

/// Every line the walks' apps wrote when they started, in every build kept.
pub fn starts(rig: &Rig) -> Vec<String> {
    let bins = fleet::runtime::support_dir(&rig.fleet.host().home).join(fleet::walk_builds::DIR);
    let mut lines = Vec::new();
    for repository in std::fs::read_dir(bins).into_iter().flatten().flatten() {
        for commit in std::fs::read_dir(repository.path().join("bins")).into_iter().flatten().flatten() {
            if let Ok(text) = std::fs::read_to_string(commit.path().join("starts.txt")) {
                lines.extend(text.lines().map(str::to_string));
            }
        }
    }
    lines
}

/// Press Open and wait for the app to say it is up, `nth` of them in all.
pub async fn opened(rig: &Rig, id: &SessionId, url: &str, nth: usize) {
    rig.fleet.open_native_walk(press(id, url)).await.expect("opened");
    until(|| async { starts(rig).len() == nth }).await;
}

pub fn running(rig: &Rig, id: &SessionId, url: &str) -> bool {
    rig.fleet.native_walks().running(id.as_str(), url)
}

/// The Manifest of another repository: its own app, built to `out/app.sh`, named and started in its own words.
pub fn another_repositorys(home: &str, take: &str) -> config::Manifest {
    let text = format!(
        "version: 1\nid: 01FIXTUREMANIFEST\nwalks:\n  build: sh {home}/{BUILD_SCRIPT}\n  binary: out/app.sh\n  list: ${{binary}} names\n  \
         open: ${{binary}} play ${{walk}} for ${{job}} at ${{url}} on ${{fleet_port}}\n{take}  shots: ${{binary}} snap ${{walk}} ${{shots}}\n  \
         against: ${{binary}} snap ${{walk}} ${{shots}} ${{against}} ${{out}}\n"
    );
    config::Manifest::parse(Path::new("armada.yml"), &text).expect("another repository's walks")
}

/// What that repository's build writes as its app: `names` lists two walks, `snap` plays one headless and leaves no
/// pictures, as Fleet does when a build turns Ready, and anything else records how it was started.
pub const ANOTHER_APP: &str = "mkdir -p out && cat > out/app.sh <<'EOF'\n\
     #!/bin/sh\n\
     if [ \"$1\" = names ]; then echo sidebar; echo footer; exit 0; fi\n\
     if [ \"$1\" = snap ]; then exit 0; fi\n\
     echo \"$$ $(pwd -P) $@\" >> starts.txt\n\
     exec sleep 60\n\
     EOF\n\
     chmod +x out/app.sh";

/// A plan of three groups, the first and last gated on his approval, so which gate a press closes shows.
pub async fn planned_on_his_approve(rig: &Rig, id: &SessionId) {
    let gated = |title: &str, gate| ipc::PlanGroupInput {
        gate,
        ..crate::session_plan::group(None, title, "rust-engineer", &["crates/fleet"], &[(None, &format!("Do {title}"))])
    };
    let groups = vec![gated("Walk", ipc::PlanGate::YouApproved), gated("Build", ipc::PlanGate::None), gated("Sign off", ipc::PlanGate::YouApproved)];
    rig.fleet.record_plan(None, crate::session_plan::plan(id, groups), false).await.expect("recorded");
    // The clock reads milliseconds: let the press land after the plan.
    tokio::time::sleep(Duration::from_millis(5)).await;
}

pub async fn closed_gates(rig: &Rig, id: &SessionId) -> Vec<bool> {
    let record = std::sync::Arc::clone(&rig.fleet).get_session(id.clone()).await.expect("the Job").session;
    record.plan.expect("a plan").groups.iter().map(|group| group.gate_closed.is_some()).collect()
}

pub const MESSAGE: &str = "{session_id: string, text: string, attachments?: [{name: string, media_type: string, data: string}], \
mentions?: [{kind: session|pull_request|branch|issue|report|terminal|tool|request|feature|design|artifact, id: string, title: string, url?: string}], \
sketches?: [{id: string, title: string}]}";

/// One note, as `send_session_note` takes it beside its `session_id` and `send_session_notes` takes a list of them.
pub const NOTE: &str = "{said: string, address: string, note_id?: string, \
place: {component?: string, owners?: [string], selector: string, \
element: {tag: string, text: string, label?: string}, nearby?: [string], stamp?: string, location: string, \
screen?: string, layer?: string}, \
state: {selected?: [string], walk?: {name: string, step: number, of: number}, take?: {letter: string, name: string}, \
scenario?: string}, crop?: {media_type: string, data: string}, job?: [string]}";
