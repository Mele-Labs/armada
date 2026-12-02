//! How a native walk's build is made and kept: the tree, the seed, the queue and what stays.
//! `crates/fleet/src/walk_builds.rs`. What a build does to a walk's row is `native_walk.rs`'s.

use std::path::{Path, PathBuf};

use fleet::walk_builds::{head_of, limits, pruned, pruned_for_test, tree_at_for_test, Ask, Place, WalkBuilds};

fn git(at: &Path, args: &[&str]) -> String {
    let done = std::process::Command::new("git")
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "commit.gpgsign=false", "-c", "core.hooksPath=/dev/null"])
        .args(args)
        .current_dir(at)
        .output()
        .expect("git runs");
    assert!(done.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&done.stderr));
    String::from_utf8_lossy(&done.stdout).trim().to_string()
}

fn repository(at: &Path) -> String {
    std::fs::create_dir_all(at).expect("a folder");
    git(at, &["init", "--quiet"]);
    std::fs::write(at.join("one.txt"), "one").expect("a file");
    git(at, &["add", "."]);
    git(at, &["commit", "--quiet", "-m", "one"]);
    git(at, &["rev-parse", "HEAD"])
}

/// The `walks:` a repository declares as this one does.
fn walks() -> config::Walks {
    fleet_support::native_walk::declared("/nowhere").walks().cloned().expect("declared")
}

fn ask(session: &str, url: &str, commit: &str) -> Ask {
    let place = Place { key: "armada".into(), slot: PathBuf::from("/nowhere"), preview: PathBuf::from("/nowhere"), walks: walks() };
    Ask { session: session.into(), url: url.into(), commit: commit.into(), place, answer: None }
}

#[test]
fn a_new_tree_is_a_worktree_at_the_commit_with_its_target_cloned_from_the_preview_and_moves_to_the_next_commit() {
    let scratch = fleet::test_support::tmp::TempDir::new();
    let slot = scratch.path().join("slot");
    let first = repository(&slot);
    let preview = scratch.path().join("preview");
    std::fs::create_dir_all(preview.join("crates/bridge-native/target/release")).expect("a target");
    std::fs::write(preview.join("crates/bridge-native/target/release/seed"), "built").expect("a seed");
    let place = Place { key: "armada".into(), slot: slot.clone(), preview, walks: walks() };
    let root = scratch.path().join("walk-builds/armada");

    let tree = tree_at_for_test(&root, &place, "job-1", &first).expect("made");

    assert_eq!(head_of(&tree).expect("a head"), first);
    assert_eq!(std::fs::read_to_string(tree.join("crates/bridge-native/target/release/seed")).ok().as_deref(), Some("built"), "seeded");
    assert!(git(&slot, &["worktree", "list"]).contains("walk-builds/armada/trees/job-1"), "a worktree of the Job's repository");

    let second = committed(&slot, "two");
    let again = tree_at_for_test(&root, &place, "job-1", &second).expect("moved");

    assert_eq!((again, head_of(&tree).expect("a head")), (tree.clone(), second));
    assert!(tree.join("crates/bridge-native/target/release/seed").is_file(), "the warm target stays");
}

/// Six trees each with a target of their own held 48 GB on 1 Dec 2026, and each new Job compiled
/// every dependency again.
#[test]
fn every_jobs_tree_builds_into_one_shared_target_and_a_tree_with_its_own_gives_it_up() {
    let scratch = fleet::test_support::tmp::TempDir::new();
    let slot = scratch.path().join("slot");
    let first = repository(&slot);
    let preview = scratch.path().join("preview");
    std::fs::create_dir_all(preview.join("crates/bridge-native/target/release")).expect("a target");
    std::fs::write(preview.join("crates/bridge-native/target/release/seed"), "built").expect("a seed");
    let place = Place { key: "armada".into(), slot: slot.clone(), preview, walks: walks() };
    let root = scratch.path().join("walk-builds/armada");

    let one = tree_at_for_test(&root, &place, "job-1", &first).expect("made");
    std::fs::write(one.join("crates/bridge-native/target/release/dep"), "compiled once").expect("a build's output");
    let two = tree_at_for_test(&root, &place, "job-2", &first).expect("made");

    assert_eq!(std::fs::read_to_string(two.join("crates/bridge-native/target/release/dep")).ok().as_deref(), Some("compiled once"), "the second Job's tree reads what the first built");

    let own = two.join("crates/bridge-native/target");
    std::fs::remove_file(&own).expect("the link");
    std::fs::create_dir_all(own.join("release")).expect("a target of its own");
    std::fs::write(own.join("release/old"), "8 GB").expect("its output");
    tree_at_for_test(&root, &place, "job-2", &first).expect("used again");

    assert!(std::fs::symlink_metadata(&own).expect("there").file_type().is_symlink(), "it builds into the shared target again");
    assert!(!root.join("shared/crates/bridge-native/target/release/old").exists(), "and what it held alone is gone");
}

fn committed(slot: &Path, name: &str) -> String {
    std::fs::write(slot.join(format!("{name}.txt")), name).expect("a file");
    git(slot, &["add", "."]);
    git(slot, &["commit", "--quiet", "-m", name]);
    git(slot, &["rev-parse", "HEAD"])
}

/// One tree shared by every Job moved between their branches, and each build compiled the whole
/// difference: 25 minutes of CPU on 28 Nov 2026, where a Job's next commit in its own tree took 17
/// seconds to 6 minutes.
#[test]
fn each_job_builds_in_a_tree_of_its_own_and_the_three_used_last_are_kept() {
    let scratch = fleet::test_support::tmp::TempDir::new();
    let slot = scratch.path().join("slot");
    let first = repository(&slot);
    let place = Place { key: "armada".into(), slot: slot.clone(), preview: scratch.path().join("no-preview"), walks: walks() };
    let root = scratch.path().join("walk-builds/armada");
    std::fs::create_dir_all(root.join("tree")).expect("the tree every Job shared");

    let one = tree_at_for_test(&root, &place, "job-1", &first).expect("made");
    let second = committed(&slot, "two");
    let two = tree_at_for_test(&root, &place, "job-2", &second).expect("made");

    assert_ne!(one, two);
    assert_eq!(head_of(&one).expect("a head"), first, "another Job's commit never moves this Job's tree");
    assert!(!root.join("tree").exists(), "the tree every Job shared is gone");

    tree_at_for_test(&root, &place, "job-3", &second).expect("made");
    tree_at_for_test(&root, &place, "job-1", &second).expect("moved");
    tree_at_for_test(&root, &place, "job-4", &second).expect("made");

    let mut kept: Vec<String> = std::fs::read_dir(root.join("trees")).unwrap().map(|one| one.unwrap().file_name().to_string_lossy().into_owned()).collect();
    kept.sort();
    assert_eq!(kept, ["job-1", "job-3", "job-4"], "job-2's was used longest ago");
    assert!(!git(&slot, &["worktree", "list"]).contains("trees/job-2"), "its worktree is gone from the repository");
}

#[test]
fn a_repository_with_no_preview_to_seed_from_builds_from_a_cold_target() {
    let scratch = fleet::test_support::tmp::TempDir::new();
    let slot = scratch.path().join("slot");
    let first = repository(&slot);
    let place = Place { key: "armada".into(), slot, preview: scratch.path().join("no-preview"), walks: walks() };

    let tree = tree_at_for_test(&scratch.path().join("walk-builds/armada"), &place, "job-1", &first).expect("made");

    let target = tree.join("crates/bridge-native/target");
    assert_eq!(std::fs::read_dir(&target).map(|dir| dir.count()).ok(), Some(0), "the shared target starts empty");
}

#[test]
fn the_newest_three_builds_of_a_repository_stay_and_the_one_just_made_is_never_pruned() {
    let scratch = fleet::test_support::tmp::TempDir::new();
    for (n, name) in ["a", "b", "c", "d", "e"].into_iter().enumerate() {
        let dir = scratch.path().join(name);
        std::fs::create_dir_all(&dir).expect("a build");
        std::fs::File::create(dir.join("bridge-native")).expect("a binary");
        let at = std::time::SystemTime::now() - std::time::Duration::from_secs(100 - n as u64);
        std::fs::File::open(&dir).expect("opens").set_modified(at).expect("aged");
    }
    // `a` is the oldest, and is the one just made.
    pruned_for_test(scratch.path(), "a", &[]);

    let mut kept: Vec<String> = std::fs::read_dir(scratch.path()).unwrap().map(|one| one.unwrap().file_name().to_string_lossy().into_owned()).collect();
    kept.sort();
    assert_eq!(kept, ["a", "d", "e"]);
}

/// `limits.walkBuildsKept` and `timeouts.walkBuildMinutes` as settings.json holds them: five builds stay
/// where three did, and a build is given two hours.
#[test]
fn the_builds_kept_and_the_budget_of_a_build_are_what_the_settings_say() {
    let home = fleet::test_support::tmp::TempDir::new();
    let file = fleet_support::settings_json::settings_file_in(&home);
    std::fs::write(&file, r#"{"limits.walkBuildsKept": 5, "timeouts.walkBuildMinutes": 120}"#).unwrap();
    let settings = fleet::settings::MachineSettings::at(file, fleet_support::settings_json::supplied(), config::settings::Env::none());
    let (kept, budget) = limits(&settings.now());
    assert_eq!((kept, budget), (5, std::time::Duration::from_secs(120 * 60)));

    let scratch = fleet::test_support::tmp::TempDir::new();
    for (n, name) in ["a", "b", "c", "d", "e", "f", "g"].into_iter().enumerate() {
        let dir = scratch.path().join(name);
        std::fs::create_dir_all(&dir).expect("a build");
        let at = std::time::SystemTime::now() - std::time::Duration::from_secs(100 - n as u64);
        std::fs::File::open(&dir).expect("opens").set_modified(at).expect("aged");
    }
    pruned(scratch.path(), "a", kept, &std::collections::HashSet::new());
    let mut left: Vec<String> = std::fs::read_dir(scratch.path()).unwrap().map(|one| one.unwrap().file_name().to_string_lossy().into_owned()).collect();
    left.sort();
    assert_eq!(left, ["a", "d", "e", "f", "g"], "the one just made and the newest four");
}

#[test]
fn a_newer_commit_of_a_job_and_address_replaces_the_one_waiting_and_builds_go_one_at_a_time() {
    let queue = WalkBuilds::default();
    queue.asked(ask("job-1", "armada://walk/a", "c1"));
    queue.asked(ask("job-1", "armada://walk/b", "c1"));
    queue.asked(ask("job-1", "armada://walk/a", "c2"));

    let first = queue.next_for_test().expect("one is next");
    assert_eq!((first.url.as_str(), first.commit.as_str()), ("armada://walk/b", "c1"), "the replaced ask went, the newer took its place at the back");
    assert!(queue.next_for_test().is_none(), "one at a time: nothing starts while one runs");
    queue.done_for_test();
    let second = queue.next_for_test().expect("then the next");
    assert_eq!((second.url.as_str(), second.commit.as_str()), ("armada://walk/a", "c2"));
}

#[test]
fn an_ask_for_the_commit_that_is_running_is_not_queued_again() {
    let queue = WalkBuilds::default();
    queue.asked(ask("job-1", "armada://walk/a", "c1"));
    queue.next_for_test().expect("running");

    queue.asked(ask("job-1", "armada://walk/a", "c1"));
    queue.done_for_test();

    assert!(queue.next_for_test().is_none());
}

#[test]
fn the_pictures_a_walk_left_are_in_name_order_each_with_its_line_and_a_picture_with_no_line_says_nothing() {
    let scratch = fleet::test_support::tmp::TempDir::new();
    for name in ["sidebar-02.png", "sidebar-01.png", "sidebar-03.png"] {
        std::fs::write(scratch.path().join(name), "png").expect("a picture");
    }
    std::fs::write(scratch.path().join("sidebar-steps.txt"), "One\nTwo\n").expect("the lines");

    let shots = fleet::walk_builds::shots_in(scratch.path(), "sidebar");

    let read: Vec<(String, String)> = shots.into_iter().map(|shot| (shot.say, PathBuf::from(shot.picture).file_name().unwrap().to_string_lossy().into_owned())).collect();
    assert_eq!(read, [("One".into(), "sidebar-01.png".into()), ("Two".into(), "sidebar-02.png".into()), (String::new(), "sidebar-03.png".into())]);
}

/// On 30 Nov 2026 three other Jobs' walks built after his and deleted his walk's build before he opened it, twice.
#[test]
fn a_build_an_open_walk_points_at_is_kept_whatever_its_age() {
    let scratch = fleet::test_support::tmp::TempDir::new();
    for (n, name) in ["a", "b", "c", "d", "e"].into_iter().enumerate() {
        let dir = scratch.path().join(name);
        std::fs::create_dir_all(&dir).expect("a build");
        let at = std::time::SystemTime::now() - std::time::Duration::from_secs(100 - n as u64);
        std::fs::File::open(&dir).expect("opens").set_modified(at).expect("aged");
    }
    // `e` is the newest and just made; `b` is old, and his open walk points at it.
    pruned_for_test(scratch.path(), "e", &["b"]);

    let mut kept: Vec<String> = std::fs::read_dir(scratch.path()).unwrap().map(|one| one.unwrap().file_name().to_string_lossy().into_owned()).collect();
    kept.sort();
    assert_eq!(kept, ["b", "c", "d", "e"]);
}
