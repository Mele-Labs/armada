//! Re-reading an `armada.yml` under a running Fleet: what moves, what does
//! not, and what a broken file does.
//!
//! **These write real files**, unlike the rest of this crate's tests, because
//! the subject is the second read rather than the parse. The temporary
//! directory is this module's own so the parser tests stay filesystem-free.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use core_model::{AutoMerge, ReviewGate};

use crate::live::Frozen;
use crate::manifest::Manifest;
use crate::LiveKey;

static NEXT: AtomicU64 = AtomicU64::new(0);

/// A directory holding one `armada.yml`, gone when the test ends.
struct Repository {
    path: PathBuf,
}

impl Repository {
    fn holding(text: &str) -> Repository {
        let path = std::env::temp_dir().join(format!(
            "armada-live-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&path).expect("a temporary directory");
        let repository = Repository { path };
        std::fs::write(repository.manifest(), text).expect("the file");
        repository
    }

    fn manifest(&self) -> PathBuf {
        self.path.join("armada.yml")
    }

    fn save(&self, text: &str) {
        std::fs::write(self.manifest(), text).expect("the file");
    }

    /// Write beside the target and rename over it — **the save a great many
    /// editors do**, and the one that leaves an inode subscription watching a
    /// file nothing will write to again. Here it is only proving that a
    /// re-read reads the new bytes and not a cached inode.
    fn save_by_replacing(&self, text: &str) {
        let beside = self.path.join("armada.yml.tmp");
        std::fs::write(&beside, text).expect("the file beside it");
        std::fs::rename(&beside, self.manifest()).expect("the rename over it");
    }
}

impl Drop for Repository {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn reloadable(path: &Path) -> (Manifest, crate::Reloads) {
    Manifest::reloadable(path).expect("it loads")
}

const PATIENT: &str = r#"
version: 1
id: armada
base: main
checks:
  build:
    run: cargo build --workspace
drone:
  quiet_after_seconds: 300
  poke_limit: 2
"#;

#[test]
fn an_edit_reaches_the_manifest_fleet_is_already_holding() {
    let repository = Repository::holding(PATIENT);
    let (manifest, reloads) = reloadable(&repository.manifest());
    assert_eq!(manifest.quiet_after_seconds(), Some(300));

    repository.save(&PATIENT.replace("quiet_after_seconds: 300", "quiet_after_seconds: 90"));
    let adopted = reloads.reread().expect("it reads");

    // The value moved on the Manifest handed out before the edit, which is the
    // whole of `#430`: Fleet holds that one and nothing hands it a second.
    assert_eq!(manifest.quiet_after_seconds(), Some(90));
    assert_eq!(manifest.poke_limit(), Some(2));
    assert_eq!(
        adopted.moved().iter().map(|m| m.key).collect::<Vec<_>>(),
        [LiveKey::QuietAfterSeconds]
    );
    // The value as `armada.yml` writes it, which is text for every live key
    // now that two of the four hold a word rather than a number.
    assert_eq!(adopted.moved()[0].before.as_deref(), Some("300"));
    assert_eq!(adopted.moved()[0].after.as_deref(), Some("90"));
    assert!(adopted.at_restart().is_empty());
    // The line a person reads on the daemon's console. It names the key as
    // `armada.yml` spells it, so it can be searched for in the file it is about.
    assert_eq!(
        adopted.moved()[0].to_string(),
        "drone.quiet_after_seconds 300 -> 90"
    );
}

#[test]
fn a_clone_of_the_manifest_sees_the_edit_too() {
    let repository = Repository::holding(PATIENT);
    let (manifest, reloads) = reloadable(&repository.manifest());
    // `Setup::into_parts` moves and `Fittings` moves again; a clone that saw a
    // stale number would be a reload reaching everything except Fleet.
    let held = manifest.clone();

    repository.save(&PATIENT.replace("poke_limit: 2", "poke_limit: 5"));
    reloads.reread().expect("it reads");

    assert_eq!(held.poke_limit(), Some(5));
}

#[test]
fn a_key_deleted_from_the_file_falls_back_rather_than_keeping_its_last_number() {
    let repository = Repository::holding(PATIENT);
    let (manifest, reloads) = reloadable(&repository.manifest());

    repository.save(&PATIENT.replace("  poke_limit: 2\n", ""));
    let adopted = reloads.reread().expect("it reads");

    // Absent is a repository deferring to what Fleet is running with. Keeping
    // the last number would make a deletion the one edit that cannot be made.
    assert_eq!(manifest.poke_limit(), None);
    assert_eq!(adopted.moved()[0].after, None);
    // Spelled, because a blank there reads as a value nobody wrote.
    assert_eq!(
        adopted.moved()[0].to_string(),
        "drone.poke_limit 2 -> unset"
    );
}

#[test]
fn a_rename_over_the_file_is_read_like_any_other_save() {
    let repository = Repository::holding(PATIENT);
    let (manifest, reloads) = reloadable(&repository.manifest());

    repository
        .save_by_replacing(&PATIENT.replace("quiet_after_seconds: 300", "quiet_after_seconds: 45"));
    reloads.reread().expect("it reads");

    assert_eq!(manifest.quiet_after_seconds(), Some(45));
}

#[test]
fn a_file_that_no_longer_parses_leaves_the_last_good_numbers_in_force() {
    let repository = Repository::holding(PATIENT);
    let (manifest, reloads) = reloadable(&repository.manifest());

    repository.save("version: 1\nid: armada\ndrone:\n  quiet_after_seconds: [not a number]\n");
    let why = reloads.reread().expect_err("a file that does not parse");

    assert_eq!(manifest.quiet_after_seconds(), Some(300));
    assert_eq!(manifest.poke_limit(), Some(2));
    // And it says which file, because the daemon's console is where this ends
    // up and a message naming no path is one nobody can act on.
    assert!(why.to_string().contains("armada.yml"), "{why}");
}

#[test]
fn a_value_out_of_range_leaves_the_last_good_numbers_in_force() {
    let repository = Repository::holding(PATIENT);
    let (manifest, reloads) = reloadable(&repository.manifest());

    // Zero is refused where it is written: a Drone quiet the instant it is
    // spawned is a sentence nobody means. It parses as YAML and is refused as a
    // value, which is the second of the two ways an edit can be wrong.
    repository.save(&PATIENT.replace("quiet_after_seconds: 300", "quiet_after_seconds: 0"));
    reloads
        .reread()
        .expect_err("a threshold of zero seconds is refused");

    assert_eq!(manifest.quiet_after_seconds(), Some(300));
}

#[test]
fn a_file_that_has_been_deleted_leaves_the_last_good_numbers_in_force() {
    let repository = Repository::holding(PATIENT);
    let (manifest, reloads) = reloadable(&repository.manifest());

    // What the middle of an atomic replace looks like if it is read too early,
    // and what a person deleting the file looks like. Neither is grounds for a
    // fleet to change its terms.
    std::fs::remove_file(repository.manifest()).expect("it is removed");
    reloads.reread().expect_err("a file that is not there");

    assert_eq!(manifest.quiet_after_seconds(), Some(300));
}

#[test]
fn a_changed_check_is_reported_and_not_adopted() {
    let repository = Repository::holding(PATIENT);
    let (manifest, reloads) = reloadable(&repository.manifest());

    repository.save(&PATIENT.replace(
        "checks:\n  build:",
        "checks:\n  lint:\n    run: cargo clippy\n  build:",
    ));
    let adopted = reloads.reread().expect("it reads");

    // Every workflow was resolved against the Checks the file declared at
    // start. Adopting a new registry here would leave a ResolvedWorkflow
    // pointing at a Check the Manifest no longer agrees with, and nothing would
    // fail until a step ran.
    assert_eq!(manifest.check_names(), ["build"]);
    assert_eq!(adopted.at_restart(), [Frozen::Checks]);
    assert!(adopted.moved().is_empty());
}

#[test]
fn a_save_that_changed_nothing_this_fleet_reads_says_nothing() {
    let repository = Repository::holding(PATIENT);
    let (_manifest, reloads) = reloadable(&repository.manifest());

    repository.save(&format!("# a comment somebody added\n{PATIENT}"));
    let adopted = reloads.reread().expect("it reads");

    assert!(adopted.is_quiet(), "{adopted:?}");
}

#[test]
fn a_manifest_loaded_the_ordinary_way_has_no_writer_anywhere() {
    // Not an assertion — a note about what the type system is doing. There is
    // no method on `Manifest` or on anything Fleet holds that produces a
    // `Reloads`, so this is the only way to get one and the only place it can
    // be kept. `Manifest::load` below compiles and yields nothing that can move
    // it.
    let repository = Repository::holding(PATIENT);
    let manifest = Manifest::load(&repository.manifest()).expect("it loads");
    assert_eq!(manifest.quiet_after_seconds(), Some(300));
}

/// **The third key in `drone:` is not live, and its neighbours are.** Every
/// `ResolvedWorkflow` took its copy of this list at boot, so adopting a new one
/// would leave a running Job fenced by something no record of it says. Reported
/// as a key rather than as the section, because saying `drone` would tell a
/// person that the `quiet_after_seconds` beside it also needs a restart.
#[test]
fn a_changed_fence_is_reported_as_a_key_and_the_patience_beside_it_still_moves() {
    let repository = Repository::holding(PATIENT);
    let (manifest, reloads) = reloadable(&repository.manifest());

    repository.save(
        &PATIENT
            .replace("quiet_after_seconds: 300", "quiet_after_seconds: 90")
            .replace(
                "  poke_limit: 2",
                "  poke_limit: 2\n  exclude_paths:\n    - vendor",
            ),
    );
    let adopted = reloads.reread().expect("it reads");

    assert!(manifest.exclude_paths().is_empty());
    assert_eq!(manifest.quiet_after_seconds(), Some(90));
    assert_eq!(adopted.at_restart(), [Frozen::DroneExcludePaths]);
    assert_eq!(
        adopted.at_restart()[0].as_str(),
        "drone.exclude_paths",
        "the key a person would search the file for, not the section it sits in"
    );
}

/// **The lever the whole tier exists for.** A Job refused for money is refused
/// again at every admission, so the number has to be movable while the Fleet
/// that is refusing it is running. A cap adopted only at restart would reach
/// every Job except the one that needs it.
#[test]
fn a_repositorys_cost_cap_moves_under_a_running_fleet() {
    let repository = Repository::holding(&format!("{PATIENT}  cost_cap_micros_per_job: 5000000\n"));
    let (manifest, reloads) = reloadable(&repository.manifest());
    assert_eq!(manifest.cost_cap_micros(), Some(5_000_000));

    repository.save(&format!("{PATIENT}  cost_cap_micros_per_job: 20000000\n"));
    let adopted = reloads.reread().expect("it reads");

    assert_eq!(manifest.cost_cap_micros(), Some(20_000_000));
    assert_eq!(
        adopted.moved().iter().map(|m| m.key).collect::<Vec<_>>(),
        [LiveKey::CostCapMicrosPerJob],
        "the two keys beside it did not move and are not reported as having"
    );
    assert_eq!(
        adopted.moved()[0].to_string(),
        "drone.cost_cap_micros_per_job 5000000 -> 20000000"
    );
}

/// A cap deleted is a repository handing its Jobs back to the machine's number,
/// which reads differently from any number — so the message spells it.
#[test]
fn a_cost_cap_deleted_from_the_file_is_reported_as_unset() {
    let repository = Repository::holding(&format!("{PATIENT}  cost_cap_micros_per_job: 5000000\n"));
    let (manifest, reloads) = reloadable(&repository.manifest());

    repository.save(PATIENT);
    let adopted = reloads.reread().expect("it reads");

    assert_eq!(manifest.cost_cap_micros(), None);
    assert_eq!(
        adopted.moved()[0].to_string(),
        "drone.cost_cap_micros_per_job 5000000 -> unset"
    );
}

/// **A person turning `auto_merge` off is answered on the next sweep, not on
/// the next restart.** That is the whole reason `crates/config/settings.toml`
/// files both policies `Live`: the moment somebody most wants to stop a machine
/// landing work is the moment a Job is about to land it, and asking them to
/// restart a daemon with Drones on it is not an answer.
///
/// The Manifest that moves is the one handed out before the edit, which is
/// `#430`'s own guarantee applied to two more keys.
#[test]
fn a_policy_moves_under_a_running_fleet_and_says_which_way() {
    let repository = Repository::holding(PATIENT);
    let (manifest, reloads) = reloadable(&repository.manifest());
    assert_eq!(manifest.auto_merge(), AutoMerge::Never);
    assert_eq!(manifest.review_gate(), ReviewGate::HumanAlways);

    repository.save(&format!(
        "{PATIENT}auto_merge: always\nreview_gate: auto_if_judge_passes\n"
    ));
    let adopted = reloads.reread().expect("it reads");

    assert_eq!(manifest.auto_merge(), AutoMerge::Always);
    assert_eq!(manifest.review_gate(), ReviewGate::AutoIfJudgePasses);
    assert_eq!(
        adopted.moved().iter().map(|m| m.key).collect::<Vec<_>>(),
        [LiveKey::AutoMerge, LiveKey::ReviewGate]
    );
    // **Neither end is `unset`.** A policy has no tier above it to defer to, so
    // an absent key is its own default and the sentence names the value that
    // was actually in force rather than a blank.
    assert_eq!(
        adopted.moved()[0].to_string(),
        "auto_merge never -> always",
        "the key undotted, because that is where `armada.yml` writes it and what \
         a `manifest_rule:` gate names"
    );
    assert_eq!(
        adopted.moved()[1].to_string(),
        "review_gate human_always -> auto_if_judge_passes"
    );
    assert!(adopted.at_restart().is_empty());
}

/// **`merge_by` moves under a running Fleet too.** It is read at the merge, so
/// a repository changing how it lands is answered at the next one.
#[test]
fn how_a_repository_lands_moves_under_a_running_fleet() {
    let repository = Repository::holding(PATIENT);
    let (manifest, reloads) = reloadable(&repository.manifest());
    assert_eq!(manifest.merge_by(), crate::MergeBy::Forge);

    repository.save(&format!("{PATIENT}merge_by: push\n"));
    let adopted = reloads.reread().expect("it reads");

    assert_eq!(manifest.merge_by(), crate::MergeBy::Push);
    assert_eq!(
        adopted.moved().iter().map(|m| m.key).collect::<Vec<_>>(),
        [LiveKey::MergeBy]
    );
    assert_eq!(adopted.moved()[0].to_string(), "merge_by forge -> push");
    assert!(adopted.at_restart().is_empty());
}

/// **`pr_mode` moves under a running Fleet too.** It is read at the approval, so
/// the next Job approved is answered by the file as it now stands.
#[test]
fn how_a_repository_offers_a_pull_request_moves_under_a_running_fleet() {
    let repository = Repository::holding(PATIENT);
    let (manifest, reloads) = reloadable(&repository.manifest());
    assert_eq!(manifest.pr_mode(), None);

    repository.save(&format!("{PATIENT}pr_mode: draft\n"));
    let adopted = reloads.reread().expect("it reads");

    assert_eq!(manifest.pr_mode(), Some(core_model::PrMode::Draft));
    assert_eq!(adopted.moved()[0].to_string(), "pr_mode unset -> draft");
    assert!(adopted.at_restart().is_empty());
}

/// **`policy.pull_request_owners` moves under a running Fleet too.** A person
/// turning it off is answered at the next take, not after a restart.
#[test]
fn the_central_store_switch_moves_under_a_running_fleet() {
    let repository = Repository::holding(&format!("{PATIENT}policy:\n  pull_request_owners: true\n"));
    let (manifest, reloads) = reloadable(&repository.manifest());
    assert!(manifest.pull_request_owners());

    repository.save(PATIENT);
    let adopted = reloads.reread().expect("it reads");

    assert!(!manifest.pull_request_owners());
    assert_eq!(
        adopted.moved()[0].to_string(),
        "policy.pull_request_owners true -> false"
    );
    assert!(adopted.at_restart().is_empty());
}

/// **Deleting the key puts the cautious value back**, and says so, rather than
/// leaving the last word in force. The other direction is the dangerous one: a
/// repository that removes `auto_merge: always` has stopped asking for it.
#[test]
fn a_deleted_policy_falls_back_to_the_cautious_value_rather_than_keeping_the_last_one() {
    let loose = format!("{PATIENT}auto_merge: always\n");
    let repository = Repository::holding(&loose);
    let (manifest, reloads) = reloadable(&repository.manifest());
    assert_eq!(manifest.auto_merge(), AutoMerge::Always);

    repository.save(PATIENT);
    let adopted = reloads.reread().expect("it reads");

    assert_eq!(manifest.auto_merge(), AutoMerge::Never);
    assert_eq!(adopted.moved()[0].to_string(), "auto_merge always -> never");
}

/// A file that no longer parses moves neither policy, which is
/// [`Reloads::reread`]'s standing rule seen from the one key where getting it
/// wrong lands code: a mistyped `poke_limit` must not take `auto_merge: never`
/// down with it.
#[test]
fn a_refused_file_leaves_the_policy_in_force() {
    let repository = Repository::holding(&format!("{PATIENT}auto_merge: checks-pass\n"));
    let (manifest, reloads) = reloadable(&repository.manifest());

    repository.save(&format!(
        "{PATIENT}auto_merge: checks-pass\nreview_gate: not-a-gate\n"
    ));
    reloads
        .reread()
        .expect_err("a live key whose value nothing reads");

    assert_eq!(manifest.auto_merge(), AutoMerge::ChecksPass);
}

/// **Five live keys move in one save, and each is reported on its own.** The
/// two the cell holds apart — `drone:`'s dials and the top-level policies —
/// are one adoption and one instant, which is what one cell rather than two
/// buys; the list a person reads is still key by key.
#[test]
fn every_live_key_moving_at_once_is_still_five_sentences() {
    let repository = Repository::holding(&format!(
        "{PATIENT}  cost_cap_micros_per_job: 5000000\nauto_merge: never\nreview_gate: human_always\n"
    ));
    let (manifest, reloads) = reloadable(&repository.manifest());

    repository.save(
        &format!("{PATIENT}  cost_cap_micros_per_job: 9000000\nauto_merge: always\nreview_gate: auto_if_judge_passes\n")
            .replace("quiet_after_seconds: 300", "quiet_after_seconds: 90")
            .replace("poke_limit: 2", "poke_limit: 4"),
    );
    let adopted = reloads.reread().expect("it reads");

    assert_eq!(
        adopted
            .moved()
            .iter()
            .map(|moved| moved.to_string())
            .collect::<Vec<_>>(),
        [
            "drone.quiet_after_seconds 300 -> 90",
            "drone.poke_limit 2 -> 4",
            "drone.cost_cap_micros_per_job 5000000 -> 9000000",
            "auto_merge never -> always",
            "review_gate human_always -> auto_if_judge_passes",
        ]
    );
    assert!(adopted.at_restart().is_empty());
    assert_eq!(manifest.cost_cap_micros(), Some(9_000_000));
    assert_eq!(manifest.auto_merge(), AutoMerge::Always);
}

/// Fleet picks a tracker and a gate when it starts, so a save that moves either
/// is reported as waiting for a restart rather than adopted. **The test map's
/// switch is read at the same time**, so it waits too.
#[test]
fn a_changed_tracker_gate_or_test_map_is_reported_and_not_adopted() {
    let repository = Repository::holding(PATIENT);
    let (manifest, reloads) = reloadable(&repository.manifest());

    repository.save(&format!(
        "{PATIENT}ci_gate: build\ntracker:\n  provider: jira\n  project: ABC\ntest_map:\n  shared: true\n"
    ));
    let adopted = reloads.reread().expect("it reads");

    assert_eq!(manifest.ci_gate(), "ci");
    assert_eq!(manifest.tracker(), None);
    assert!(!manifest.test_map_shared());
    assert_eq!(
        adopted.at_restart(),
        [Frozen::Tracker, Frozen::CiGate, Frozen::TestMapShared]
    );
}

/// A hosted Job's process is started with the connectors switch Fleet read when it started, so a
/// save that moves it waits for a restart too.
#[test]
fn a_changed_connectors_switch_is_reported_and_not_adopted() {
    let repository = Repository::holding(PATIENT);
    let (manifest, reloads) = reloadable(&repository.manifest());

    repository.save(&format!("{PATIENT}connectors: false\n"));
    let adopted = reloads.reread().expect("it reads");

    assert!(manifest.connectors());
    assert_eq!(adopted.at_restart(), [Frozen::Connectors]);
}

/// Fleet runs the Commands it resolved when it started, so a save that changes the list waits for
/// a restart.
#[test]
fn a_changed_when_base_moves_list_is_reported_and_not_adopted() {
    let declared = format!("{PATIENT}commands:\n  graph:\n    run: pnpm gitnexus:index\n");
    let repository = Repository::holding(&declared);
    let (manifest, reloads) = reloadable(&repository.manifest());

    repository.save(&format!("{declared}when_base_moves: [graph]\n"));
    let adopted = reloads.reread().expect("it reads");

    assert!(manifest.when_base_moves().is_empty());
    assert_eq!(adopted.at_restart(), [Frozen::WhenBaseMoves]);
}

/// The Check bay runs the Commands Fleet resolved when it started, so a save that changes the list
/// waits for a restart.
#[test]
fn a_changed_check_bay_list_is_reported_and_not_adopted() {
    let declared = format!("{PATIENT}commands:\n  check:\n    run: cargo check\n");
    let repository = Repository::holding(&declared);
    let (manifest, reloads) = reloadable(&repository.manifest());

    repository.save(&format!("{declared}check_bay: [check]\n"));
    let adopted = reloads.reread().expect("it reads");

    assert!(manifest.check_bay().is_empty());
    assert_eq!(adopted.at_restart(), [Frozen::CheckBay]);
}

/// Fleet builds a walk by the commands it read when it started, so a save that changes them waits
/// for a restart.
#[test]
fn a_changed_walks_declaration_is_reported_and_not_adopted() {
    let walks = "walks:\n  build: make app\n  binary: out/app\n  list: ${binary} --list\n  \
                 open: ${binary} ${walk} ${job} ${url} ${fleet_port}\n  \
                 shots: ${binary} ${walk} ${shots}\n  \
                 against: ${binary} ${walk} ${shots} ${against} ${out}\n";
    let repository = Repository::holding(PATIENT);
    let (manifest, reloads) = reloadable(&repository.manifest());

    repository.save(&format!("{PATIENT}{walks}"));
    let adopted = reloads.reread().expect("it reads");

    assert!(manifest.walks().is_none());
    assert_eq!(adopted.at_restart(), [Frozen::Walks]);
}

/// A walk named for a target is built by that target's recipe, picked at start like `walks:`, so a
/// save that adds one waits for a restart and says so (armada-xr1i: a Mac walk was built by the
/// default recipe after `walk_targets` landed, and the reread reported nothing).
#[test]
fn a_changed_walk_targets_declaration_is_reported_and_not_adopted() {
    let walks = "walks:\n  build: make app\n  binary: out/app\n  list: ${binary} --list\n  \
                 open: ${binary} ${walk} ${job} ${url} ${fleet_port}\n  \
                 shots: ${binary} ${walk} ${shots}\n  \
                 against: ${binary} ${walk} ${shots} ${against} ${out}\n";
    let target = "walk_targets:\n  mac:\n    build: make mac\n    binary: out/mac\n    list: ${binary} --list\n    \
                  open: ${binary} ${walk} ${job} ${url} ${fleet_port}\n    \
                  shots: ${binary} ${walk} ${shots}\n    \
                  against: ${binary} ${walk} ${shots} ${against} ${out}\n";
    let repository = Repository::holding(&format!("{PATIENT}{walks}"));
    let (manifest, reloads) = reloadable(&repository.manifest());

    repository.save(&format!("{PATIENT}{walks}{target}"));
    let adopted = reloads.reread().expect("it reads");

    assert_eq!(manifest.walk_recipe("mac-home").map(|(target, _)| target), Some(None));
    assert_eq!(adopted.at_restart(), [Frozen::Walks]);
}

/// An edit sent as a pull request is not in the file yet, so the text it holds
/// is read in place of the file until it is cleared, and the file after that.
#[test]
fn held_text_is_read_in_place_of_the_file_until_it_is_cleared() {
    let repository = Repository::holding(PATIENT);
    let (manifest, reloads) = reloadable(&repository.manifest());
    assert_eq!(manifest.auto_merge(), AutoMerge::Never);

    reloads.hold(Some(format!("{PATIENT}auto_merge: checks-pass\n")));
    reloads.reread().expect("the held text reads");
    assert_eq!(manifest.auto_merge(), AutoMerge::ChecksPass);

    // The file changing under it, as a catch-up does, does not undo it.
    repository.save(&PATIENT.replace("poke_limit: 2", "poke_limit: 5"));
    reloads.reread().expect("it reads");
    assert_eq!(manifest.auto_merge(), AutoMerge::ChecksPass);
    assert_eq!(manifest.poke_limit(), Some(2), "the file's own change waits");

    reloads.hold(None);
    reloads.reread().expect("the file reads");
    assert_eq!(manifest.auto_merge(), AutoMerge::Never);
    assert_eq!(manifest.poke_limit(), Some(5));
}
