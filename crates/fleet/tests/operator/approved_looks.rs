//! **The look he approved is kept, and the screen that lands is checked against it.** His Ship it or
//! Approve takes the pictures of the walk from the build that was Ready; a Job's pull request does not
//! open on a screen that drifted from them. `crates/fleet/src/approved_looks.rs`,
//! `crates/fleet/src/approved_looks_checking.rs`.

use std::path::{Path, PathBuf};
use std::time::Duration;

use api::Sessions;
use ipc::{CheckBeforePr, PrePrChecked, SessionId};

use fleet_support::native_walk::{build_of, builds_with, built_all, commit, kept_at, leased, shown, shown_ready, until, walking_slot, OTHER, URL};
use fleet_support::session_host::Rig;

/// What a build writes as the native Bridge: it plays `walks`. For `--shots` it writes one picture of
/// fixed bytes and the name of the build's folder, and for `--against` it writes a report, drifted where
/// the file `drift` is, unless that file says `main` and the pictures are those of the approved look with main's
/// changes in. Each `--against` is logged in `log`, so a test can see nothing ran.
fn looking(drift: &Path, log: &Path) -> String {
    let (drift, log) = (drift.display(), log.display());
    format!(
        "mkdir -p crates/bridge-native/target/release && cat > crates/bridge-native/target/release/bridge-native <<'EOF'\n\
         #!/bin/sh\n\
         if [ \"$1\" = --list-walks ]; then echo sidebar; echo footer; exit 0; fi\n\
         shots=; against=; out=\n\
         while [ $# -gt 0 ]; do case \"$1\" in --shots) shots=$2;; --against) against=$2;; --out) out=$2;; esac; shift; done\n\
         if [ -n \"$shots\" ]; then mkdir -p \"$shots\"; printf 'PNG:%s' \"$(basename \"$(pwd -P)\")\" > \"$shots/step-01.png\"; fi\n\
         if [ -n \"$against\" ]; then\n\
           echo against >> {log}\n\
           if [ -f {drift} ] && ! {{ grep -q main {drift} && case \"$against\" in *.main) true;; *) false;; esac; }}; then\n\
             echo '{{\"walk\":\"sidebar\",\"steps\":[{{\"step\":1,\"file\":\"step-01.png\",\"drifted\":true,\"mean\":0.1,\"cells\":0.25,\"side_by_side\":\"step-01.side.png\",\"difference\":\"step-01.diff.png\"}}],\"drifted\":true}}' > \"$out/report.json\"\n\
             exit 1\n\
           fi\n\
           echo '{{\"walk\":\"sidebar\",\"steps\":[{{\"step\":1,\"file\":\"step-01.png\",\"drifted\":false,\"mean\":0.0,\"cells\":0.0}}],\"drifted\":false}}' > \"$out/report.json\"\n\
         fi\n\
         exit 0\n\
         EOF\n\
         chmod +x crates/bridge-native/target/release/bridge-native"
    )
}

struct Looking {
    rig: Rig,
    id: SessionId,
    slot: PathBuf,
    drift: PathBuf,
    log: PathBuf,
}

/// A Job whose native walk is built and Ready, in a build that plays the two walks.
async fn looking_at_a_walk() -> Looking {
    let (rig, id) = walking_slot().await;
    let slot = leased(&rig, &id).await;
    let marks = std::env::temp_dir().join(format!("looks-{}", id.as_str()));
    std::fs::create_dir_all(&marks).expect("a folder");
    let (drift, log) = (marks.join("drift"), marks.join("against.log"));
    builds_with(&rig, looking(&drift, &log));
    shown_ready(&rig, &id, URL).await;
    Looking { rig, id, slot, drift, log }
}

impl Looking {
    async fn kept(&self) -> Vec<store::KeptLook> {
        self.rig.fleet.store().lock().await.kept_looks(self.id.as_str()).expect("read")
    }

    /// The build the walk's row carries now.
    async fn built_at(&self, url: &str) -> String {
        build_of(&self.rig, &self.id, url).await.expect("a build").commit
    }

    /// Wait for the look of `walk` to be kept at `commit`.
    async fn kept_at(&self, walk: &str, commit: &str) -> store::KeptLook {
        until(|| async { self.kept().await.iter().any(|one| one.walk == walk && one.commit == commit) }).await;
        self.kept().await.into_iter().find(|one| one.walk == walk).expect("kept")
    }

    /// `work`, while the notice loop's looks drive the build queue.
    async fn driven<T>(&self, work: impl std::future::Future<Output = T>) -> T {
        let driver = async {
            loop {
                self.rig.fleet.walk_builds_driven().await;
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        };
        tokio::select! {
            done = work => done,
            () = driver => unreachable!("never ends"),
        }
    }

    async fn pre_pr(&self) -> PrePrChecked {
        let asked = CheckBeforePr { session_id: Some(self.id.clone()), ..CheckBeforePr::default() };
        self.driven(self.rig.fleet.pre_pr_checked(None, asked)).await.expect("answered")
    }

    /// What the Job was told, as the stand-in agent received it.
    fn told(&self) -> Vec<String> {
        self.rig.stand_in.process(1).sent.lock().unwrap().clone()
    }

    fn compared(&self) -> usize {
        std::fs::read_to_string(&self.log).map(|text| text.lines().count()).unwrap_or(0)
    }
}

fn picture(look: &store::KeptLook) -> String {
    std::fs::read_to_string(Path::new(&look.folder).join("step-01.png")).expect("a picture")
}

#[tokio::test]
async fn ship_it_keeps_the_pictures_of_the_walk_from_the_commit_of_the_build_that_was_ready() {
    let it = looking_at_a_walk().await;
    let commit = it.built_at(URL).await;

    it.rig.send(&it.id, &format!("Shipped: {URL}")).await;

    let look = it.kept_at("sidebar", &commit).await;
    assert_eq!((look.url.as_str(), look.session_id.as_str()), (URL, it.id.as_str()));
    assert_eq!(picture(&look), format!("PNG:{commit}"), "taken by the binary of that commit");
    assert!(look.folder.contains("approved-looks"), "{}", look.folder);
}

#[tokio::test]
async fn approve_keeps_them_too_and_a_take_keeps_the_walk_of_the_take_he_pressed_on() {
    let it = looking_at_a_walk().await;
    let commit = it.built_at(URL).await;
    it.rig.send(&it.id, &format!("Approved: {URL}")).await;
    it.kept_at("sidebar", &commit).await;

    let takes = vec![ipc::WindowTake { name: "Sidebar".into(), url: URL.into() }, ipc::WindowTake { name: "Footer".into(), url: OTHER.into() }];
    it.rig.fleet.show_window(None, ipc::ShowWindow { variations: takes, ..shown(&it.id, URL) }).await.expect("takes of one walk");
    built_all(&it.rig).await;
    it.rig.send(&it.id, &format!("Approved B, Footer: {URL}")).await;

    let look = it.kept_at("footer", &commit).await;
    assert_eq!(look.url, URL, "the address his press named");
    assert_eq!(it.kept().await.len(), 2, "the take's walk beside the first");
}

#[tokio::test]
async fn a_second_approval_of_the_same_walk_replaces_the_older_pictures() {
    let it = looking_at_a_walk().await;
    let first = it.built_at(URL).await;
    it.rig.send(&it.id, &format!("Approved: {URL}")).await;
    let older = it.kept_at("sidebar", &first).await;

    let second = commit(&it.slot, "second");
    shown_ready(&it.rig, &it.id, URL).await;
    assert_eq!(it.built_at(URL).await, second);
    it.rig.send(&it.id, &format!("Shipped: {URL}")).await;

    let newer = it.kept_at("sidebar", &second).await;
    assert_eq!(it.kept().await.len(), 1, "one look a walk");
    assert_eq!(newer.folder, older.folder, "in the same place");
    assert_eq!(picture(&newer), format!("PNG:{second}"), "the pictures are the newer build's");
}

/// An approved look that could not be kept is Row only: `docs/concepts/session/what-fleet-tells-a-job.md`, *Reach*.
#[tokio::test]
async fn pictures_that_could_not_be_taken_keep_nothing_and_the_job_gets_a_row_that_wakes_nothing() {
    let it = looking_at_a_walk().await;
    let commit = it.built_at(URL).await;
    let binary = kept_at(&it.rig, &commit);
    std::fs::write(&binary, "#!/bin/sh\nexit 2\n").expect("a binary that cannot play");

    it.rig.send(&it.id, &format!("Shipped: {URL}")).await;

    let noted = || async { fleet_support::session_stops::fleet_notes(&it.rig.rows(&it.id).await) };
    until(|| async { noted().await.iter().any(|note| note.contains("could not be kept")) }).await;
    let sent = it.rig.stand_in.process(1).sent.lock().unwrap().clone();
    assert!(sent.iter().all(|line| !line.contains("could not be kept")), "{sent:?}");
    assert!(it.kept().await.is_empty(), "nothing is kept");
}

#[tokio::test]
async fn two_presses_at_once_take_the_pictures_one_after_the_other_and_both_keep_them() {
    let it = looking_at_a_walk().await;
    let commit = it.built_at(URL).await;
    let binary = kept_at(&it.rig, &commit);
    let plays = it.log.with_file_name("plays.log");
    let slow = format!(
        "#!/bin/sh\nshots=\nwhile [ $# -gt 0 ]; do case \"$1\" in --shots) shots=$2;; esac; shift; done\n\
         mkdir -p \"$shots\"; sleep 0.3; printf 'PNG' > \"$shots/step-01.png\"; echo played >> {}\n",
        plays.display()
    );
    std::fs::write(&binary, slow).expect("a binary that takes its time");

    it.rig.fleet.look_kept(it.id.as_str(), &format!("Approved: {URL}")).await;
    it.rig.fleet.look_kept(it.id.as_str(), &format!("Shipped: {URL}")).await;

    let played = || std::fs::read_to_string(&plays).map(|text| text.lines().count()).unwrap_or(0);
    let staging = Path::new(&it.kept_at("sidebar", &commit).await.folder).with_file_name("sidebar.taking");
    until(|| async { played() == 2 && !staging.exists() }).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(!it.told().iter().any(|line| line.contains("could not be kept")), "{:?}", it.told());
    assert_eq!(picture(&it.kept_at("sidebar", &commit).await), "PNG");
}

#[tokio::test]
async fn the_pre_pr_check_passes_where_the_screen_is_as_he_approved_it() {
    let it = looking_at_a_walk().await;
    let approved = it.built_at(URL).await;
    it.rig.send(&it.id, &format!("Shipped: {URL}")).await;
    it.kept_at("sidebar", &approved).await;
    commit(&it.slot, "moved");

    let answered = it.pre_pr().await;

    assert!(answered.passed, "{}", answered.says);
    assert_eq!(answered.checks.iter().map(|one| (one.name.as_str(), one.passed)).collect::<Vec<_>>(), [("look:sidebar", true)]);
    assert_eq!(it.compared(), 1, "the walk was played against the pictures once");
}

#[tokio::test]
async fn the_pre_pr_check_fails_where_a_step_drifted_naming_the_pictures_to_look_at() {
    let it = looking_at_a_walk().await;
    let approved = it.built_at(URL).await;
    it.rig.send(&it.id, &format!("Shipped: {URL}")).await;
    it.kept_at("sidebar", &approved).await;
    commit(&it.slot, "moved");
    std::fs::write(&it.drift, "").expect("drift");

    let answered = it.pre_pr().await;

    assert!(!answered.passed);
    assert!(answered.says.contains("look:sidebar failed:"), "{}", answered.says);
    assert!(answered.says.contains("step 1 (step-01.png)"), "{}", answered.says);
    assert!(answered.says.contains("/step-01.side.png"), "{}", answered.says);
    assert!(answered.says.contains("/step-01.diff.png"), "{}", answered.says);
    assert!(answered.says.contains("show the walk again"), "{}", answered.says);
}

/// **A change that came from main is not the branch's own.** Bug armada-9lv3: the look he approved is set
/// against the walk at his commit with main's change merged in, so only what the branch changed can drift.
#[tokio::test]
async fn a_drift_that_main_explains_is_not_told_and_one_it_does_not_is() {
    let it = looking_at_a_walk().await;
    let approved = it.built_at(URL).await;
    it.rig.send(&it.id, &format!("Shipped: {URL}")).await;
    it.kept_at("sidebar", &approved).await;
    let branch = git(&it.slot, &["symbolic-ref", "--short", "HEAD"]);
    commit(&it.slot, "moved");
    git(&it.slot, &["checkout", "--quiet", "--detach", &approved]);
    let from_main = commit(&it.slot, "from-main");
    for name in ["refs/heads/main", "refs/remotes/origin/main"] {
        git(&it.slot, &["update-ref", name, &from_main]);
    }
    git(&it.slot, &["checkout", "--quiet", &branch]);
    std::fs::write(&it.drift, "main").expect("drift");

    let answered = it.pre_pr().await;

    assert!(answered.passed, "{}", answered.says);
    assert_eq!(it.compared(), 2, "drifted against his pictures, then set against them with main's change in");

    std::fs::write(&it.drift, "own").expect("drift");
    let answered = it.pre_pr().await;

    assert!(!answered.passed, "a drift main does not explain is the branch's own");
}

#[tokio::test]
async fn a_job_with_no_kept_look_has_nothing_run_before_its_pull_request_opens() {
    let it = looking_at_a_walk().await;
    commit(&it.slot, "moved");

    let answered = it.pre_pr().await;

    assert!(answered.passed, "{}", answered.says);
    assert!(answered.checks.is_empty());
    assert_eq!(it.compared(), 0);
    assert!(!it.rig.fleet.walk_builds().busy(), "no build was asked for");
}

/// A push to the pull request of the slot's branch, read at `head`: the look checked there, and what
/// the Job was told.
async fn pushed(it: &Looking, head: &str) {
    let branch = git(&it.slot, &["symbolic-ref", "--short", "HEAD"]);
    pushed_on(it, &branch, head).await;
}

async fn pushed_on(it: &Looking, branch: &str, head: &str) {
    let fleet = std::sync::Arc::clone(&it.rig.fleet);
    it.driven(fleet.pushed_looks_told(it.id.as_str(), 7, branch, head, Duration::from_secs(30))).await;
}

fn git(slot: &Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git").args(args).current_dir(slot).output().expect("git runs");
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// **A Job that holds two branches**: the walk he approved on one is not played at the tip of the
/// other's pull request, where it may not exist. Bug 01m8zkycz1003aredpbawdmpch.
#[tokio::test]
async fn a_push_to_another_branch_of_the_job_is_not_held_on_the_walk_approved_on_the_first() {
    let it = looking_at_a_walk().await;
    let approved = it.built_at(URL).await;
    it.rig.send(&it.id, &format!("Shipped: {URL}")).await;
    let look = it.kept_at("sidebar", &approved).await;
    let first = git(&it.slot, &["symbolic-ref", "--short", "HEAD"]);
    assert_eq!(look.branch.as_deref(), Some(first.as_str()), "kept with the branch it was approved on");

    // The approved commit is the slot's first, so the other branch shares none of its history.
    git(&it.slot, &["checkout", "--quiet", "--orphan", "armada/other"]);
    let other = commit(&it.slot, "other");
    pushed_on(&it, "armada/other", &other).await;

    assert_eq!(it.compared(), 0, "the walk was not played at the other branch's tip");
    assert!(it.told().iter().all(|line| !line.contains("was pushed")), "nothing told: {:?}", it.told());

    let answered = it.pre_pr().await;
    assert!(answered.checks.iter().all(|one| !one.name.starts_with("look:")), "{}", answered.says);
    assert_eq!(it.compared(), 0, "nor before the other branch's pull request opens");
}

/// A branch whose own diff adds the walk is compared with it, whichever branch it was approved on.
#[tokio::test]
async fn a_push_whose_diff_holds_the_walk_is_compared_with_it() {
    let it = looking_at_a_walk().await;
    let approved = it.built_at(URL).await;
    it.rig.send(&it.id, &format!("Shipped: {URL}")).await;
    it.kept_at("sidebar", &approved).await;
    // `main` is the base the served repository's work merges into.
    git(&it.slot, &["update-ref", "refs/heads/main", "HEAD"]);
    git(&it.slot, &["checkout", "--quiet", "-b", "armada/moved"]);
    std::fs::write(it.slot.join("walks.rs"), "walk(\"sidebar\", steps);\n").expect("a walk");
    let holds = commit(&it.slot, "holds");

    pushed_on(&it, "armada/moved", &holds).await;

    assert_eq!(it.compared(), 1, "the walk its diff holds was played");
}

/// A branch whose diff only mentions the walk, in a note or in backticks, does not hold it, so it is not
/// played on a build that has no such walk (bug armada-u5z5).
#[tokio::test]
async fn a_push_whose_diff_only_mentions_the_walk_in_a_note_is_not_compared_with_it() {
    let it = looking_at_a_walk().await;
    let approved = it.built_at(URL).await;
    it.rig.send(&it.id, &format!("Shipped: {URL}")).await;
    it.kept_at("sidebar", &approved).await;
    git(&it.slot, &["update-ref", "refs/heads/main", "HEAD"]);
    git(&it.slot, &["checkout", "--quiet", "-b", "armada/moved"]);
    std::fs::write(it.slot.join("notes.toml"), "note = \"drawn for the `sidebar` walk, and the sidebar beside it\"\n").expect("a note");
    let mentions = commit(&it.slot, "mentions");

    pushed_on(&it, "armada/moved", &mentions).await;

    assert_eq!(it.compared(), 0, "a mention is not the walk");
}

#[tokio::test]
async fn a_push_that_drifted_is_told_to_the_job_with_the_pictures_and_one_that_did_not_is_not() {
    let it = looking_at_a_walk().await;
    let approved = it.built_at(URL).await;
    it.rig.send(&it.id, &format!("Shipped: {URL}")).await;
    it.kept_at("sidebar", &approved).await;
    let same = commit(&it.slot, "same");

    pushed(&it, &same).await;
    assert_eq!(it.compared(), 1, "the walk was played");
    assert!(it.told().iter().all(|line| !line.contains("was pushed")), "a match is not news: {:?}", it.told());

    std::fs::write(&it.drift, "").expect("drift");
    let moved = commit(&it.slot, "moved");
    pushed(&it, &moved).await;
    until(|| async { it.told().iter().any(|line| line.contains("#7 was pushed") && line.contains("/step-01.side.png")) }).await;
}

#[tokio::test]
async fn a_push_that_could_not_be_compared_is_told_to_the_job_with_why_and_never_read_as_a_match() {
    let it = looking_at_a_walk().await;
    let approved = it.built_at(URL).await;
    it.rig.send(&it.id, &format!("Shipped: {URL}")).await;
    it.kept_at("sidebar", &approved).await;
    let broken = commit(&it.slot, "broken");
    builds_with(&it.rig, "echo no compiler >&2; exit 1".into());

    pushed(&it, &broken).await;

    until(|| async { it.told().iter().any(|line| line.contains("#7 was pushed") && line.contains("was not compared") && line.contains("no compiler")) }).await;
    assert_eq!(it.compared(), 0, "nothing was played");
}
