//! A slot whose branch merged: marked free with its holder told nothing, and given back when the holder's
//! next turn ends with nothing new in it; what keeps it is a row that wakes nothing (owner, 10 Dec 2026).
//! `docs/concepts/fleet.md`, *Worktree slots*.

use adapter_traits::{FromOutside, RecentlyMerged, SlotAfterMerge};
use ipc::SessionId;

use fleet::main_hub::MergedPulled;

use fleet_support::session_host::{eventually, rig_placing, Rig};
use fleet_support::slot_leases::{leased, By};

const BRANCH: &str = "armada/9";

/// A session idle after a turn, holding slot 3 on `armada/9`, whose pull request has merged and been
/// seen to. The slot has been marked free once.
///
/// `held` is what the slot holds when the next turn ends.
async fn a_session_whose_slot_is_marked_free(held: SlotAfterMerge) -> (Rig, SessionId) {
    a_session_whose_slot_branch_merged(held, BRANCH).await
}

async fn a_session_whose_slot_branch_merged(held: SlotAfterMerge, branch: &str) -> (Rig, SessionId) {
    a_session_whose_slot_branch_merged_or_reused(held, branch, false).await
}

/// As above; `reused` is a branch whose name a merged pull request had, now holding commits the base lacks.
async fn a_session_whose_slot_branch_merged_or_reused(held: SlotAfterMerge, branch: &str, reused: bool) -> (Rig, SessionId) {
    let rig = rig_placing(None);
    rig.fleet.fake_vcs().slot_holds_after_merge(3, held);
    if reused {
        rig.fleet.fake_vcs().branch_has_unmerged_commits(branch);
    }
    let id = rig.start().await;
    rig.send(&id, "do the thing").await;
    rig.stand_in.init(0);
    rig.stand_in.finishes(0, "done");
    eventually(|| async { rig.turn(&id).await == ipc::SessionTurn::Idle }).await;
    // The end of that first turn looks at the session's slots too, behind it: let it finish
    // before there is a slot to find.
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;

    leased(&rig.root, 3, branch, By::Job(id.as_str()));
    rig.fleet.fake_vcs().main_ci.followed_are(Some(Vec::new()));
    let merged = merged_pull(branch, &rig);
    rig.fleet.sweeping().lock().await.merged.insert(rig.root.clone(), vec![merged]);
    let served = rig.fleet.repositories().served().remove(0);
    rig.fleet.pulls_told(&served).await;
    assert_eq!(rig.fleet.fake_vcs().parked_slots(), Vec::new(), "the mark alone gives nothing back");
    (rig, id)
}

/// The merged listing a visit reads, as a repository with a base would leave it.
fn merged_pull(branch: &str, rig: &Rig) -> MergedPulled {
    MergedPulled {
        pull: RecentlyMerged {
            number: 9,
            title: FromOutside::verbatim("Fix the reader"),
            branch: FromOutside::verbatim(branch),
            url: FromOutside::verbatim("https://forge.invalid/armada/pull/9"),
            author: None,
            merged_at: FromOutside::verbatim(rig.fleet.now().as_str()),
            commit: None,
        },
    }
}

fn said_to_the_session(rig: &Rig) -> Vec<String> {
    let started = rig.stand_in.starts().len();
    (0..started)
        .flat_map(|at| rig.stand_in.process(at).sent.lock().unwrap().clone())
        .filter(|line| line.contains("slot-3"))
        .collect()
}

/// The rows on the session's thread that name the slot, which the agent is not sent.
async fn noted_on_the_thread(rig: &Rig, id: &SessionId) -> Vec<String> {
    fleet_support::rule_acting::notices_in(rig, id).await.into_iter().map(|(_, text)| text).filter(|text| text.contains("slot-3")).collect()
}

/// A turn the person's word starts, run and ended: the merge marked the slot and woke nothing, so it is
/// the next turn's end that gives it back.
async fn the_turn_ends(rig: &Rig, id: &SessionId) {
    rig.send(id, "carry on").await;
    rig.stand_in.init(0);
    rig.stand_in.finishes(0, "noted");
}

#[tokio::test]
async fn the_holder_of_a_slot_whose_branch_merged_is_told_nothing() {
    let (rig, id) = a_session_whose_slot_is_marked_free(SlotAfterMerge::Idle).await;

    assert_eq!(said_to_the_session(&rig), Vec::<String>::new(), "the merge word already woke it");
    assert_eq!(noted_on_the_thread(&rig, &id).await, Vec::<String>::new());

    let served = rig.fleet.repositories().served().remove(0);
    rig.fleet.pulls_told(&served).await;
    assert_eq!(said_to_the_session(&rig), Vec::<String>::new(), "a second reading tells nothing either");
}

#[tokio::test]
async fn an_idle_turn_after_the_merge_gives_the_slot_back() {
    let (rig, id) = a_session_whose_slot_is_marked_free(SlotAfterMerge::Idle).await;

    the_turn_ends(&rig, &id).await;

    eventually(|| async { rig.fleet.fake_vcs().parked_slots() == vec![(3, id.as_str().to_string())] }).await;
}

#[tokio::test]
async fn a_slot_is_kept_when_the_session_started_new_work_in_it() {
    let (rig, id) = a_session_whose_slot_is_marked_free(SlotAfterMerge::Moved).await;

    the_turn_ends(&rig, &id).await;
    // The release runs behind the turn's end: give it the time a release would take.
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;

    assert_eq!(rig.fleet.fake_vcs().parked_slots(), Vec::new());
    assert_eq!(said_to_the_session(&rig), Vec::<String>::new(), "new work is not told anything");
    assert_eq!(noted_on_the_thread(&rig, &id).await, Vec::<String>::new());
}

#[tokio::test]
async fn a_dirty_slot_is_kept_and_its_holder_shown_what_keeps_it_once_in_a_row() {
    let held = SlotAfterMerge::Dirty(vec!["src/a.rs".into(), "b.rs".into()]);
    let (rig, id) = a_session_whose_slot_is_marked_free(held).await;

    the_turn_ends(&rig, &id).await;
    eventually(|| async { noted_on_the_thread(&rig, &id).await.len() == 1 }).await;
    assert!(noted_on_the_thread(&rig, &id).await[0].contains("slot-3 is kept: 2 uncommitted, first src/a.rs."));
    assert_eq!(said_to_the_session(&rig), Vec::<String>::new(), "the row wakes nothing");
    assert_eq!(rig.fleet.fake_vcs().parked_slots(), Vec::new());

    // Another turn ends with the slot as it was: nothing is said again.
    the_turn_ends(&rig, &id).await;
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert_eq!(noted_on_the_thread(&rig, &id).await.len(), 1);
    assert_eq!(rig.fleet.fake_vcs().parked_slots(), Vec::new());
}

#[tokio::test]
async fn unpushed_commits_keep_the_slot_and_are_named() {
    let (rig, id) = a_session_whose_slot_is_marked_free(SlotAfterMerge::Unpushed(1)).await;

    the_turn_ends(&rig, &id).await;

    eventually(|| async { noted_on_the_thread(&rig, &id).await.len() == 1 }).await;
    assert!(noted_on_the_thread(&rig, &id).await[0].contains("slot-3 is kept: 1 commit on no remote or base."));
    assert_eq!(said_to_the_session(&rig), Vec::<String>::new(), "the row wakes nothing");
    assert_eq!(rig.fleet.fake_vcs().parked_slots(), Vec::new());
}

#[tokio::test]
async fn a_slot_nobody_told_is_not_given_back_at_a_turn_s_end() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    leased(&rig.root, 3, BRANCH, By::Job(id.as_str()));
    // Merged, and seen to by no reading: the holder has not been told.
    rig.fleet.sweeping().lock().await.merged.insert(rig.root.clone(), vec![merged_pull(BRANCH, &rig)]);
    rig.send(&id, "do the thing").await;
    rig.stand_in.init(0);
    rig.stand_in.finishes(0, "done");
    eventually(|| async { rig.turn(&id).await == ipc::SessionTurn::Idle }).await;
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;

    assert_eq!(rig.fleet.fake_vcs().parked_slots(), Vec::new());
}

/// A branch name reused after its pull request merged holds commits the base lacks: the slot on it
/// is the next pull request's, and is neither told it merged nor given back (`armada-x3l7`).
#[tokio::test]
async fn a_slot_on_a_reused_branch_is_neither_told_nor_given_back() {
    let (rig, id) = a_session_whose_slot_branch_merged_or_reused(SlotAfterMerge::Idle, BRANCH, true).await;
    assert_eq!(said_to_the_session(&rig), Vec::<String>::new(), "no notice for a reused branch");

    the_turn_ends(&rig, &id).await;
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;

    assert_eq!(rig.fleet.fake_vcs().parked_slots(), Vec::new());
}

/// A slot marked free at its branch's merge, then given new commits on the same name before its turn
/// ended, is kept.
#[tokio::test]
async fn a_marked_slot_whose_branch_gained_commits_is_kept() {
    let (rig, id) = a_session_whose_slot_is_marked_free(SlotAfterMerge::Idle).await;
    rig.fleet.fake_vcs().branch_has_unmerged_commits(BRANCH);

    the_turn_ends(&rig, &id).await;
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;

    assert_eq!(rig.fleet.fake_vcs().parked_slots(), Vec::new());
}

/// A review bay sits on a private `review/<holder>` branch and is never a session's to be offered or
/// given back, whatever merged under that name.
#[tokio::test]
async fn a_review_bay_is_neither_told_nor_given_back() {
    let (rig, id) = a_session_whose_slot_branch_merged(SlotAfterMerge::Idle, "review/s-1234").await;
    assert_eq!(said_to_the_session(&rig), Vec::<String>::new(), "no notice for a review bay");

    the_turn_ends(&rig, &id).await;
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;

    assert_eq!(rig.fleet.fake_vcs().parked_slots(), Vec::new());
}
