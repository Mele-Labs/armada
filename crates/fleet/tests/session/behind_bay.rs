//! A Session whose slot is far behind its base is told once how far behind it is, and again only after the
//! slot has caught up and fallen behind again. The readings are the pool's own list with `behind`
//! set by hand, since the fake pool counts nothing; the Session is a hosted one.

use std::sync::Arc;
use std::time::Duration;

use api::HostedSessions;
use ipc::{
    ManifestId, SessionId, SessionRow, SlotHolding, StartSession, WorktreeSlot, WorktreesHeld,
};
use testkit::FakeWorkProduct;

use fleet_support::rescuing::{rescuing_on, Rescued};
use fleet_support::session_host::{Shared, StandIn};
use fleet_support::daemon::fittings;
use fleet::test_support::tmp::TempDir;

async fn thread_of(fleet: &Arc<Rescued>, id: &str) -> Vec<String> {
    Arc::clone(fleet)
        .get_session(SessionId::carried(id))
        .await
        .unwrap()
        .rows
        .into_iter()
        .filter_map(|row| match row {
            SessionRow::Message { text, .. } => Some(text),
            _ => None,
        })
        .collect()
}

/// The pool as read, with one slot held as `held`, `behind` commits behind its base and one commit
/// of its own.
async fn pool_with(
    fleet: &Rescued,
    held: SlotHolding,
    behind: Option<u32>,
) -> (WorktreesHeld, WorktreeSlot) {
    let mut slot = fleet.worktrees_live().await.unwrap().slots.remove(0);
    slot.held = held;
    slot.behind = behind;
    slot.ahead = Some(1);
    slot.branch = Some(String::from("armada/x"));
    (WorktreesHeld { slots: vec![slot.clone()] }, slot)
}

/// **Told once at the threshold, and not again until it has caught up and fallen behind again.**
/// A slot just under the threshold is not told, and neither is one no Session holds.
#[tokio::test]
async fn a_session_far_behind_is_told_once_until_it_catches_up() {
    let home = TempDir::new();
    let stand_in = Arc::new(StandIn::default());
    let fleet = Arc::new(
        rescuing_on(&home, fittings(&home, FakeWorkProduct::changed(&[])))
            .hosting_sessions_on(Arc::new(Shared(stand_in)), Duration::from_secs(600)),
    );
    let manifest = fleet.repositories().first().expect("served").manifest().id().as_str().to_string();
    let session = fleet
        .start_session(StartSession {
            harness: None,
            project: None,
            manifest_id: ManifestId::carried(manifest),
            title: None,
            model: None,
            effort: None,
            mode: None,
            root: None,
            fork: None,
            request: None,
            after: None,
            held: false,
            project_rows: Vec::new(),
            on_your_words: None,
            workflow: None,
        })
        .await
        .expect("started")
        .id
        .as_str()
        .to_string();
    let held = || SlotHolding::HostedSession {
        session_id: session.clone(),
        session_title: None,
    };

    let (pool, slot) = pool_with(&fleet, held(), Some(19)).await;
    fleet.behind_bays_told(&pool).await;
    assert_eq!(thread_of(&fleet, &session).await.len(), 0, "19 is under the threshold");

    let (pool, _) = pool_with(&fleet, SlotHolding::Free, Some(684)).await;
    fleet.behind_bays_told(&pool).await;
    assert_eq!(thread_of(&fleet, &session).await.len(), 0, "no Session holds it");

    let (pool, _) = pool_with(&fleet, held(), Some(684)).await;
    fleet.behind_bays_told(&pool).await;
    let said = thread_of(&fleet, &session).await;
    assert_eq!(
        said,
        vec![format!(
            "slot-{} (branch armada/x) is 684 commits behind {base}.",
            slot.slot,
            base = slot.base
        )]
    );

    for behind in [684, 700, 20] {
        let (pool, _) = pool_with(&fleet, held(), Some(behind)).await;
        fleet.behind_bays_told(&pool).await;
    }
    assert_eq!(thread_of(&fleet, &session).await.len(), 1, "told once while behind");

    let (pool, _) = pool_with(&fleet, held(), Some(0)).await;
    fleet.behind_bays_told(&pool).await;
    let (pool, _) = pool_with(&fleet, held(), Some(25)).await;
    fleet.behind_bays_told(&pool).await;
    let said = thread_of(&fleet, &session).await;
    assert_eq!(said.len(), 2, "told again after catching up and falling behind: {said:?}");
    assert!(said[1].contains("25 commits behind"), "{said:?}");
}

/// **Slots one Session holds that are behind in the same pass are told in one message.**
#[tokio::test]
async fn slots_behind_in_one_pass_are_told_in_one_message() {
    let home = TempDir::new();
    let stand_in = Arc::new(StandIn::default());
    let fleet = Arc::new(
        rescuing_on(&home, fittings(&home, FakeWorkProduct::changed(&[])))
            .hosting_sessions_on(Arc::new(Shared(stand_in)), Duration::from_secs(600)),
    );
    let manifest = fleet.repositories().first().expect("served").manifest().id().as_str().to_string();
    let session = fleet
        .start_session(StartSession {
            harness: None,
            project: None,
            manifest_id: ManifestId::carried(manifest),
            title: None,
            model: None,
            effort: None,
            mode: None,
            root: None,
            fork: None,
            request: None,
            after: None,
            held: false,
            project_rows: Vec::new(),
            on_your_words: None,
            workflow: None,
        })
        .await
        .expect("started")
        .id
        .as_str()
        .to_string();
    let (_, first) = pool_with(
        &fleet,
        SlotHolding::HostedSession { session_id: session.clone(), session_title: None },
        Some(20),
    )
    .await;
    let mut second = first.clone();
    second.slot = first.slot + 1;
    second.branch = Some(String::from("armada/y"));
    second.behind = Some(21);
    let pool = WorktreesHeld { slots: vec![first.clone(), second.clone()] };

    fleet.behind_bays_told(&pool).await;

    let said = thread_of(&fleet, &session).await;
    assert_eq!(
        said,
        vec![format!(
            "slot-{} (branch armada/x) is 20 commits behind {base}. slot-{} (branch armada/y) is \
             21 commits behind {base}.",
            first.slot,
            second.slot,
            base = first.base
        )]
    );
}

/// A hosted Session, and the pool with its slot 20 commits behind.
async fn behind_with_a_holder() -> (TempDir, Arc<Rescued>, String, WorktreesHeld, WorktreeSlot) {
    behind_with_a_holder_under(None).await
}

/// As [`behind_with_a_holder`], over a settings.json holding `contents` where one is given.
async fn behind_with_a_holder_under(contents: Option<&str>) -> (TempDir, Arc<Rescued>, String, WorktreesHeld, WorktreeSlot) {
    let home = TempDir::new();
    let stand_in = Arc::new(StandIn::default());
    let mut fitted = fittings(&home, FakeWorkProduct::changed(&[]));
    if let Some(contents) = contents {
        let file = fleet_support::settings_json::settings_file_in(&home);
        std::fs::write(&file, contents).unwrap();
        fitted.settings = fleet::settings::MachineSettings::at(file, fleet_support::settings_json::supplied(), config::settings::Env::none());
    }
    let fleet = Arc::new(
        rescuing_on(&home, fitted)
            .hosting_sessions_on(Arc::new(Shared(stand_in)), Duration::from_secs(600)),
    );
    let manifest = fleet.repositories().first().expect("served").manifest().id().as_str().to_string();
    let session = fleet
        .start_session(StartSession {
            harness: None,
            project: None,
            manifest_id: ManifestId::carried(manifest),
            title: None,
            model: None,
            effort: None,
            mode: None,
            root: None,
            fork: None,
            request: None,
            after: None,
            held: false,
            project_rows: Vec::new(),
            on_your_words: None,
            workflow: None,
        })
        .await
        .expect("started")
        .id
        .as_str()
        .to_string();
    let held = SlotHolding::HostedSession { session_id: session.clone(), session_title: None };
    let (pool, slot) = pool_with(&fleet, held, Some(20)).await;
    (home, fleet, session, pool, slot)
}

/// **`limits.slotBehindCommits` is where a holder is told.** Saved at 100, a slot 99 behind is left and
/// one 100 behind is told; the twenty it shipped from would have told both.
#[tokio::test]
async fn a_session_is_told_from_the_commits_behind_the_setting_says() {
    let (_home, fleet, session, _, slot) = behind_with_a_holder_under(Some(r#"{"limits.slotBehindCommits": 100}"#)).await;
    let pool = |behind| WorktreesHeld { slots: vec![WorktreeSlot { behind: Some(behind), ..slot.clone() }] };
    fleet.behind_bays_told(&pool(99)).await;
    assert_eq!(thread_of(&fleet, &session).await.len(), 0, "99 is under the 100 saved");
    fleet.behind_bays_told(&pool(100)).await;
    let said = thread_of(&fleet, &session).await;
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("100 commits behind"), "{said:?}");
}

/// **The notice names the branch checked out in the slot**, where `behind` was counted, not the one
/// its lease was cut on.
#[tokio::test]
async fn the_notice_names_the_branch_checked_out_in_the_slot() {
    let (_home, fleet, session, _, mut slot) = behind_with_a_holder().await;
    let checkout = TempDir::new();
    std::fs::create_dir_all(checkout.path().join(".git")).unwrap();
    std::fs::write(checkout.path().join(".git/HEAD"), "ref: refs/heads/fix/moved\n").unwrap();
    slot.path = checkout.path().to_string_lossy().into_owned();

    fleet.behind_bays_told(&WorktreesHeld { slots: vec![slot.clone()] }).await;

    let said = thread_of(&fleet, &session).await;
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].starts_with(&format!("slot-{} (branch fix/moved) is 20", slot.slot)), "{said:?}");
}

/// **A slot whose branch has no commits of its own is not told**, however far behind: it can push
/// nothing stale. Once it has one, it is told.
#[tokio::test]
async fn a_slot_with_no_commits_of_its_own_is_not_told() {
    let (_home, fleet, session, _, slot) = behind_with_a_holder().await;
    for behind in [26, 42, 234] {
        let level = WorktreeSlot { behind: Some(behind), ahead: Some(0), ..slot.clone() };
        fleet.behind_bays_told(&WorktreesHeld { slots: vec![level] }).await;
    }
    assert_eq!(thread_of(&fleet, &session).await.len(), 0, "nothing of its own to push");

    let committed = WorktreeSlot { behind: Some(234), ahead: Some(1), ..slot.clone() };
    fleet.behind_bays_told(&WorktreesHeld { slots: vec![committed] }).await;
    let said = thread_of(&fleet, &session).await;
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("234 commits behind"), "{said:?}");
}

/// **A reading that cannot say whether the slot caught up forgets nothing**: a lease under way, or
/// a count git could not make, between two readings still behind is no new notice.
#[tokio::test]
async fn a_busy_or_uncounted_reading_is_not_a_new_notice() {
    let (_home, fleet, session, pool, slot) = behind_with_a_holder().await;
    fleet.behind_bays_told(&pool).await;

    let busy = WorktreeSlot { held: SlotHolding::Busy, ..slot.clone() };
    let uncounted = WorktreeSlot { behind: None, ..slot.clone() };
    let ahead_uncounted = WorktreeSlot { ahead: None, ..slot.clone() };
    let further = WorktreeSlot { behind: Some(40), ..slot.clone() };
    for reading in [busy, further.clone(), uncounted, further.clone(), ahead_uncounted, further] {
        fleet.behind_bays_told(&WorktreesHeld { slots: vec![reading] }).await;
    }
    let said = thread_of(&fleet, &session).await;
    assert_eq!(said.len(), 1, "told once: {said:?}");
}

async fn notices_of(fleet: &Arc<Rescued>, id: &str) -> Vec<Option<String>> {
    Arc::clone(fleet)
        .get_session(SessionId::carried(id))
        .await
        .unwrap()
        .rows
        .into_iter()
        .filter_map(|row| match row {
            SessionRow::Message { notice, .. } => Some(notice),
            _ => None,
        })
        .collect()
}

/// **A muted Job is not told, and is not marked told**, so lifting the mute resumes the notice.
#[tokio::test]
async fn a_muted_job_is_not_told_and_is_told_once_the_mute_is_lifted() {
    let (_home, fleet, session, pool, _) = behind_with_a_holder().await;
    fleet.store().lock().await.keep_mute("behind_base", "job", &session, None).unwrap();
    fleet.behind_bays_told(&pool).await;
    fleet.behind_bays_told(&pool).await;
    assert_eq!(thread_of(&fleet, &session).await.len(), 0, "muted for the Job");

    fleet.store().lock().await.lift_mute("behind_base", "job", &session).unwrap();
    fleet.behind_bays_told(&pool).await;
    assert_eq!(notices_of(&fleet, &session).await, vec![Some(String::from("behind_base"))]);
}

/// **A muted repository tells none of its Jobs.**
#[tokio::test]
async fn a_muted_repository_is_not_told() {
    let (_home, fleet, session, pool, slot) = behind_with_a_holder().await;
    let manifest = slot.manifest_id.as_str().to_string();
    fleet.store().lock().await.keep_mute("behind_base", "repo", &manifest, None).unwrap();
    fleet.behind_bays_told(&pool).await;
    assert_eq!(thread_of(&fleet, &session).await.len(), 0, "muted for the repository");
}

/// **An hour mute ends at its time**: one that has not ended holds the notice, one that has sends it.
#[tokio::test]
async fn an_hour_mute_holds_the_notice_until_it_ends() {
    let (_home, fleet, session, pool, _) = behind_with_a_holder().await;
    fleet.store().lock().await.keep_mute("behind_base", "job", &session, Some("2999-01-01T00:00:00.000Z")).unwrap();
    fleet.behind_bays_told(&pool).await;
    assert_eq!(thread_of(&fleet, &session).await.len(), 0, "an hour not yet up");

    fleet.store().lock().await.keep_mute("behind_base", "job", &session, Some("2000-01-01T00:00:00.000Z")).unwrap();
    fleet.behind_bays_told(&pool).await;
    assert_eq!(thread_of(&fleet, &session).await.len(), 1, "an hour that is up");
}

/// **A branch whose pull request has auto-merge on is not told**: merging the base in would only
/// restart what is about to land.
#[tokio::test]
async fn a_branch_with_auto_merge_on_is_not_told() {
    let (_home, fleet, session, pool, _) = behind_with_a_holder().await;
    let pull = adapter_traits::OpenPull {
        number: 7,
        title: adapter_traits::FromOutside::verbatim("x"),
        branch: adapter_traits::FromOutside::verbatim("armada/x"),
        url: adapter_traits::FromOutside::verbatim("https://forge.invalid/pull/7"),
        author: None,
        ci: None,
        head: None,
        failing: Vec::new(),
        auto_merge: true,
        facts: Default::default(),
    };
    fleet.sweeping().lock().await.pulls.insert(
        "root".to_string(),
        vec![fleet::main_hub::OpenPulled { pull, owner: None, mine: false }],
    );
    fleet.behind_bays_told(&pool).await;
    assert_eq!(thread_of(&fleet, &session).await.len(), 0, "about to land");
}
