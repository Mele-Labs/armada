//! Fleet telling two agents their changes conflict, against real git in worktrees of one repository:
//! a file both wrote that merges clean says nothing, the same lines are named to both sides once,
//! a holder that ends takes its clashes with it, and main moving is told to the holder it conflicts
//! with. What git decides is `adapters`' to assert; under test here is who is told what, and when.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use api::{HostedSessions as _, Clashing as _, Sessions as _};
use core_model::Timestamp;
use ipc::{ManifestId, SessionFact, SessionId, SessionOrigin, SessionReport, SessionRow, StartSession, TakeHeld};
use testkit::FakeWorkProduct;

use fleet_support::daemon::fittings;
use fleet_support::session_host::{Shared, StandIn};
use fleet_support::slot_leases::{lease_record, By};
use fleet::test_support::tmp::TempDir;
use fleet::clashing::{Opposed, Side, Who, Writes};
use fleet::daemon::Fleet;
use fleet::slots::Concurrency;

type Hosted = Fleet;

fn twenty_lines() -> String {
    (1..=20).map(|n| format!("line {n}\n")).collect()
}

struct Rig {
    fleet: Arc<Hosted>,
    home: TempDir,
}

fn a_rig() -> Rig {
    let (home, fleet) = a_repository();
    Rig { fleet: Arc::new(fleet), home }
}

/// [`a_rig`] where Fleet hosts the Sessions it starts.
fn a_hosted_rig() -> Rig {
    let (home, fleet) = a_repository();
    let hosted = fleet.hosting_sessions_on(Arc::new(Shared(Arc::new(StandIn::default()))), Duration::from_secs(600));
    Rig { fleet: Arc::new(hosted), home }
}

fn a_repository() -> (TempDir, Hosted) {
    let home = TempDir::new();
    git(home.path(), &["-c", "init.defaultBranch=main", "init", "--quiet"]);
    std::fs::write(home.path().join("f.txt"), twenty_lines()).unwrap();
    std::fs::write(home.path().join("g.txt"), "g\n").unwrap();
    std::fs::write(home.path().join("h.txt"), "h\n").unwrap();
    git(home.path(), &["add", "f.txt", "g.txt", "h.txt"]);
    git(home.path(), &["commit", "--quiet", "-m", "start"]);
    let mut fittings = fittings(&home, FakeWorkProduct::changed(&["src/log.rs"]));
    fittings.concurrency = Concurrency::of(2);
    (home, Fleet::assembled(fittings))
}

impl Rig {

    fn slot(&self, n: u32) -> PathBuf {
        let root = self.fleet.repositories().first().expect("served").root().to_string();
        PathBuf::from(adapter_traits::slot_path(&root, n))
    }

    /// A terminal Session standing in a new slot, listening.
    async fn a_session_in_slot(&self, id: &str, n: u32) {
        self.a_session_in_slot_cut_from(id, n, "main").await;
    }

    /// [`Rig::a_session_in_slot`], its branch cut from `from`.
    async fn a_session_in_slot_cut_from(&self, id: &str, n: u32, from: &str) {
        let at = self.slot(n);
        git(
            self.home.path(),
            &["worktree", "add", "--quiet", "-b", &format!("branch-{n}"), &at.to_string_lossy(), from],
        );
        let root = self.fleet.repositories().first().expect("served").root().to_string();
        lease_record(&root, n, &format!("branch-{n}"), By::Session(id));
        self.report(id, SessionFact::Started {
            cwd: at.to_string_lossy().to_string(),
            title: Some(format!("session {n}")),
            origin: SessionOrigin::Terminal,
            mod_version: None,
        })
        .await;
        assert!(self.the_mod_asks(id).await.is_empty(), "now it is listening");
    }

    /// A hosted Session standing in a new slot, which has written `file`.
    async fn a_hosted_session_in_slot(&self, n: u32, file: &str, line: usize, to: &str) -> String {
        let at = self.slot(n);
        git(
            self.home.path(),
            &["worktree", "add", "--quiet", "-b", &format!("branch-{n}"), &at.to_string_lossy()],
        );
        let root = self.fleet.repositories().first().expect("served").root().to_string();
        let manifest = self.fleet.repositories().first().expect("served").manifest().id().as_str().to_string();
        let id = Arc::clone(&self.fleet)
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
        lease_record(&root, n, &format!("branch-{n}"), By::Session(&id));
        self.writes(&id, n, file, line, to).await;
        id
    }

    async fn notices_of(&self, id: &str) -> Vec<Option<String>> {
        let rows = Arc::clone(&self.fleet).get_session(SessionId::carried(id)).await.unwrap().rows;
        rows.into_iter()
            .filter_map(|row| match row {
                SessionRow::Message { notice, .. } => Some(notice),
                _ => None,
            })
            .collect()
    }

    async fn report(&self, id: &str, fact: SessionFact) {
        self.fleet
            .report_session(SessionReport {
                harness: adapters::HOSTED_HARNESS.into(),
                session_id: SessionId::carried(id),
                fact,
            })
            .await
            .expect("reported");
    }

    async fn writes(&self, id: &str, n: u32, file: &str, line: usize, to: &str) {
        self.edited(n, file, line, to);
        self.report(id, SessionFact::Touched { paths: vec![file.to_string()], by: None, act: None }).await;
    }

    /// A change on disk that nothing reported, as before Fleet restarted.
    fn edited(&self, n: u32, file: &str, line: usize, to: &str) {
        let path = self.slot(n).join(file);
        let mut text: Vec<String> =
            std::fs::read_to_string(&path).unwrap().lines().map(str::to_string).collect();
        text[line - 1] = to.to_string();
        std::fs::write(&path, text.join("\n") + "\n").unwrap();
    }

    async fn the_mod_asks(&self, id: &str) -> Vec<String> {
        self.fleet
            .take_held_messages(TakeHeld { session_id: id.into(), wait_ms: None })
            .await
            .unwrap()
            .messages
    }

    async fn checks(&self, one: &str, other: &str) {
        let pair = Opposed::pair(&Who::Session(one.into()), &Who::Session(other.into()));
        self.fleet.pair_checked(&pair).await;
    }

    async fn clashes(&self) -> ipc::WriteClashes {
        self.fleet.list_write_clashes(None, None).await.unwrap()
    }
}

#[tokio::test]
async fn a_file_both_wrote_that_merges_clean_says_nothing() {
    let rig = a_rig();
    rig.a_session_in_slot("sess-a", 1).await;
    rig.a_session_in_slot("sess-b", 2).await;
    rig.writes("sess-a", 1, "f.txt", 1, "a's first").await;
    rig.writes("sess-b", 2, "f.txt", 20, "b's last").await;

    rig.checks("sess-a", "sess-b").await;

    assert!(rig.clashes().await.clashes.is_empty());
    assert!(rig.the_mod_asks("sess-a").await.is_empty());
    assert!(rig.the_mod_asks("sess-b").await.is_empty());
}

#[tokio::test]
async fn a_file_is_named_to_both_sides_once_and_a_later_file_is_named_alone() {
    let rig = a_rig();
    rig.a_session_in_slot("sess-a", 1).await;
    rig.a_session_in_slot("sess-b", 2).await;
    rig.writes("sess-a", 1, "f.txt", 5, "a").await;
    rig.writes("sess-b", 2, "f.txt", 5, "b").await;

    rig.checks("sess-a", "sess-b").await;

    let told_a = rig.the_mod_asks("sess-a").await;
    let told_b = rig.the_mod_asks("sess-b").await;
    let [said] = told_a.as_slice() else { panic!("one message: {told_a:?}") };
    assert!(said.starts_with("Fleet: Git finds a conflict in `f.txt` between your changes and "), "{said}");
    assert!(said.contains("Job s-sess-b"), "{said}");
    // The writes are uncommitted, and the words say git read them (armada-0nlu).
    assert!(said.ends_with("Git read the worktrees as they stand, uncommitted changes included."), "{said}");
    assert!(!said.contains("SendMessage"), "no instruction: {said}");
    let [said] = told_b.as_slice() else { panic!("one message: {told_b:?}") };
    assert!(said.contains("Job s-sess-a") && !said.contains("SendMessage"), "{said}");
    let clashes = rig.clashes().await.clashes;
    let [clash] = clashes.as_slice() else { panic!("one clash: {clashes:?}") };
    assert_eq!(clash.paths, vec!["f.txt".to_string()]);
    assert_eq!(clash.one.label, "session 1");

    rig.checks("sess-a", "sess-b").await;
    assert!(rig.the_mod_asks("sess-a").await.is_empty(), "the same files are not said twice");
    assert!(rig.the_mod_asks("sess-b").await.is_empty());

    rig.writes("sess-a", 1, "g.txt", 1, "a's g").await;
    rig.writes("sess-b", 2, "g.txt", 1, "b's g").await;
    rig.checks("sess-a", "sess-b").await;
    let again = rig.the_mod_asks("sess-a").await;
    let [said] = again.as_slice() else { panic!("told again: {again:?}") };
    assert!(said.contains("`g.txt`") && !said.contains("`f.txt`"), "only the new file: {said}");

    rig.writes("sess-a", 1, "h.txt", 1, "a's h").await;
    rig.writes("sess-b", 2, "h.txt", 1, "b's h").await;
    rig.checks("sess-a", "sess-b").await;
    let last = rig.the_mod_asks("sess-a").await;
    let [said] = last.as_slice() else { panic!("told again: {last:?}") };
    assert!(said.contains("`h.txt`") && !said.contains("`f.txt`") && !said.contains("`g.txt`"), "{said}");
}

/// **A reading older than a rebase names no file the holder no longer changes**: the notice is
/// built from what each side's worktree changes now, not from what the last check found.
#[tokio::test]
async fn a_file_a_rebase_dropped_is_not_named_from_an_older_reading() {
    let rig = a_rig();
    rig.a_session_in_slot("sess-a", 1).await;
    rig.a_session_in_slot("sess-b", 2).await;
    rig.writes("sess-a", 1, "g.txt", 1, "a's g").await;
    rig.writes("sess-b", 2, "g.txt", 1, "b's g").await;
    // The last check also found `f.txt`, which neither side's head changes any more.
    let pair = Opposed::pair(&Who::Session("sess-a".into()), &Who::Session("sess-b".into()));
    let found = ["f.txt", "g.txt"].map(String::from).into_iter().collect();
    rig.fleet.writes().found(&pair, Some(found), None, &Timestamp::from_rfc3339("2026-12-04T00:00:00Z"));

    rig.fleet.clash_announced(&pair).await;

    let told = rig.the_mod_asks("sess-a").await;
    let [said] = told.as_slice() else { panic!("one message: {told:?}") };
    assert!(said.contains("`g.txt`") && !said.contains("`f.txt`"), "{said}");
}

/// **The clash a hosted Session is told is a write clash on its thread**, so a person can name it.
#[tokio::test]
async fn a_clash_told_to_a_hosted_session_carries_its_kind() {
    let rig = a_hosted_rig();
    let one = rig.a_hosted_session_in_slot(1, "f.txt", 5, "a").await;
    let other = rig.a_hosted_session_in_slot(2, "f.txt", 5, "b").await;

    rig.checks(&one, &other).await;

    assert_eq!(rig.notices_of(&one).await, vec![Some(String::from("write_clash"))]);
    assert_eq!(rig.notices_of(&other).await, vec![Some(String::from("write_clash"))]);
}

/// **A write clash is one of the nine**: a row on the thread of an idle Job, and the head of its next turn, never a
/// turn of its own (owner, 10 Dec 2026).
#[tokio::test]
async fn a_clash_told_to_an_idle_job_is_a_row_that_rides_its_next_turn_and_wakes_nothing() {
    let (home, fleet) = a_repository();
    let stand_in = Arc::new(StandIn::default());
    let rig = Rig { fleet: Arc::new(fleet.hosting_sessions_on(Arc::new(Shared(Arc::clone(&stand_in))), Duration::from_secs(600))), home };
    let one = rig.a_hosted_session_in_slot(1, "f.txt", 5, "a").await;
    let other = rig.a_hosted_session_in_slot(2, "f.txt", 5, "b").await;
    let said = |text: &str| ipc::SendSessionMessage { session_id: SessionId::carried(&one), text: text.into(), attachments: Vec::new(), mentions: Vec::new(), sketches: Vec::new() };
    Arc::clone(&rig.fleet).send_session_message(said("go")).await.expect("taken");
    fleet_support::session_host::eventually(|| async { stand_in.starts().len() == 1 }).await;
    stand_in.init(0);
    stand_in.finishes(0, "It is written.");
    let idle = || matches!(rig.fleet.hosts().of(&one).state().turn, ipc::SessionTurn::Idle);
    fleet_support::session_host::eventually(|| async { idle() }).await;
    let sent = || stand_in.process(0).sent.lock().unwrap().clone();
    let before = sent().len();

    rig.checks(&one, &other).await;

    let clashes = rig.notices_of(&one).await.into_iter().filter(|notice| notice.as_deref() == Some("write_clash")).count();
    assert_eq!(clashes, 1, "the row is written");
    assert_eq!(sent().len(), before, "no line reached the agent: {:?}", sent());
    assert!(idle(), "the Job was not woken");

    Arc::clone(&rig.fleet).send_session_message(said("Carry on.")).await.expect("taken");
    fleet_support::session_host::eventually(|| async { sent().len() == before + 1 }).await;
    let turn = sent().pop().expect("his message");
    assert!(turn.contains("while you were idle") && turn.contains("f.txt") && turn.contains("Carry on."), "{turn}");
}

#[tokio::test]
async fn a_clash_that_no_longer_reproduces_is_cleared_without_a_word() {
    let rig = a_rig();
    rig.a_session_in_slot("sess-a", 1).await;
    rig.a_session_in_slot("sess-b", 2).await;
    rig.writes("sess-a", 1, "f.txt", 5, "a").await;
    rig.writes("sess-b", 2, "f.txt", 5, "b").await;
    rig.checks("sess-a", "sess-b").await;
    rig.the_mod_asks("sess-a").await;
    assert_eq!(rig.clashes().await.clashes.len(), 1);

    rig.writes("sess-b", 2, "f.txt", 5, "a").await;
    rig.checks("sess-a", "sess-b").await;

    assert!(rig.clashes().await.clashes.is_empty());
    assert!(rig.the_mod_asks("sess-a").await.is_empty());
}

#[tokio::test]
async fn a_holder_that_ends_takes_its_clashes_with_it() {
    let rig = a_rig();
    rig.a_session_in_slot("sess-a", 1).await;
    rig.a_session_in_slot("sess-b", 2).await;
    rig.writes("sess-a", 1, "f.txt", 5, "a").await;
    rig.writes("sess-b", 2, "f.txt", 5, "b").await;
    rig.checks("sess-a", "sess-b").await;
    assert_eq!(rig.clashes().await.clashes.len(), 1);

    rig.report("sess-a", SessionFact::Ended { reason: "prompt_input_exit".into() }).await;

    assert!(rig.clashes().await.clashes.is_empty());
    assert!(!rig.fleet.writes().holders().iter().any(|(who, ..)| *who == Who::Session("sess-a".into())));
}

/// Mark `id` paused, or resumed, as the person's press keeps it.
async fn paused(rig: &Rig, id: &str, paused: bool) {
    let mut hosting = rig.fleet.store().lock().await.hosting(id).expect("read").expect("hosted");
    hosting.paused_at = paused.then(|| String::from("2026-12-03T09:00:00Z"));
    rig.fleet.store().lock().await.keep_hosting(&hosting).expect("kept");
}

/// The owner's ruling, 3 Dec 2026: **Fleet tells no Job of a clash with a paused Job**, and a paused Job
/// is told of none. Its Resume checks it again as if new, and only then is the clash told.
#[tokio::test]
async fn a_paused_job_is_in_no_clash_until_its_resume_checks_it_again() {
    let rig = a_hosted_rig();
    let one = rig.a_hosted_session_in_slot(1, "f.txt", 5, "a").await;
    let other = rig.a_hosted_session_in_slot(2, "f.txt", 5, "b").await;
    paused(&rig, &other, true).await;

    rig.checks(&one, &other).await;

    assert!(rig.notices_of(&one).await.is_empty(), "nothing about a paused Job");
    assert!(rig.notices_of(&other).await.is_empty(), "nothing to a paused Job");
    assert!(rig.clashes().await.clashes.is_empty());
    assert!(!rig.fleet.writes().holders().iter().any(|(who, ..)| *who == Who::Session(other.clone())));

    paused(&rig, &other, false).await;
    rig.fleet.pause_lifted(&other).await;
    assert!(
        rig.fleet.writes().holders().iter().any(|(who, ..)| *who == Who::Session(other.clone())),
        "the Resume credits what it changed"
    );
    rig.checks(&one, &other).await;

    assert_eq!(rig.notices_of(&one).await, vec![Some(String::from("write_clash"))]);
}

/// The next `write_clashes.changed` within `wait`, passing every other event by.
async fn pushed(watching: &mut api::Subscription, wait: Duration) -> Option<ipc::AllWriteClashes> {
    tokio::time::timeout(wait, async {
        loop {
            match watching.next().await {
                Some(api::Next::Send(delivered)) => {
                    if let ipc::Event::WriteClashesChanged(all) = delivered.event {
                        return all;
                    }
                }
                other => panic!("the stream ended or dropped: {other:?}"),
            }
        }
    })
    .await
    .ok()
}

/// A clash found, and the holder ending that took it away, are each pushed once as every repository's
/// set, and the read across repositories says what the push did.
#[tokio::test]
async fn a_clash_found_and_one_that_ended_are_pushed_as_the_set_of_every_repository() {
    let rig = a_rig();
    rig.a_session_in_slot("sess-a", 1).await;
    rig.a_session_in_slot("sess-b", 2).await;
    rig.fleet.clashes_published().await;
    let mut watching = rig.fleet.events().subscribe();
    rig.writes("sess-a", 1, "f.txt", 5, "a").await;
    rig.writes("sess-b", 2, "f.txt", 5, "b").await;
    rig.checks("sess-a", "sess-b").await;

    rig.fleet.clashes_published().await;
    let found = pushed(&mut watching, Duration::from_secs(5)).await.expect("the clash is pushed");
    assert_eq!(found.repositories.len(), 1);
    assert_eq!(found.repositories[0].clashes.len(), 1);
    assert_eq!(found.repositories[0].clashes[0].paths, vec!["f.txt".to_string()]);
    assert_eq!(rig.fleet.list_all_write_clashes().await.unwrap(), found, "the read says what the push did");

    rig.fleet.clashes_published().await;
    assert_eq!(pushed(&mut watching, Duration::from_millis(300)).await, None, "the same set says nothing");

    rig.report("sess-a", SessionFact::Ended { reason: "prompt_input_exit".into() }).await;
    rig.fleet.clashes_published().await;
    let cleared = pushed(&mut watching, Duration::from_secs(5)).await.expect("the end is pushed");
    assert_eq!(cleared, ipc::AllWriteClashes::default());
}

/// The table is memory only, and the owner restarts Fleet often: the first pass fills it from what
/// each holder's worktree changed, so two that already clash are paired without writing again.
#[tokio::test]
async fn the_first_pass_after_a_start_credits_each_holder_with_what_its_worktree_changed() {
    let rig = a_rig();
    rig.a_session_in_slot("sess-a", 1).await;
    rig.a_session_in_slot("sess-b", 2).await;
    rig.edited(1, "f.txt", 5, "a");
    rig.edited(2, "f.txt", 5, "b");

    rig.fleet.clashes_checked().await;

    let held = rig.fleet.writes().holders();
    for id in ["sess-a", "sess-b"] {
        let paths = held.iter().find(|(who, ..)| *who == Who::Session(id.into())).map(|(.., paths)| paths.clone());
        assert_eq!(paths, Some(["f.txt".to_string()].into()), "{id}: {held:?}");
    }
    rig.checks("sess-a", "sess-b").await;
    assert_eq!(rig.the_mod_asks("sess-a").await.len(), 1);
    assert_eq!(rig.the_mod_asks("sess-b").await.len(), 1);

    // Once only: a later pass leaves the table as the writes made it.
    rig.fleet.writes().left(&Who::Session("sess-a".into()));
    rig.fleet.clashes_checked().await;
    assert!(!rig.fleet.writes().holders().iter().any(|(who, ..)| *who == Who::Session("sess-a".into())));
}

/// **A branch cut from another holder's branch did not write what it inherited** (12 Nov 2026: a
/// Job stacked on another was named over files only the stack's commits had changed). The commits
/// below the live branch it stands on are that holder's, and the clash is told to it alone.
#[tokio::test]
async fn a_branch_stacked_on_another_holders_is_not_told_of_what_it_inherited() {
    let rig = a_rig();
    rig.a_session_in_slot("sess-a", 1).await;
    rig.writes("sess-a", 1, "f.txt", 5, "the stack's five").await;
    git(&rig.slot(1), &["commit", "--quiet", "-am", "the stack's five"]);
    rig.a_session_in_slot_cut_from("sess-b", 2, "branch-1").await;
    rig.writes("sess-b", 2, "g.txt", 1, "b's own g").await;
    git(&rig.slot(2), &["commit", "--quiet", "-am", "b's own g"]);
    rig.a_session_in_slot("sess-c", 3).await;
    rig.writes("sess-c", 3, "f.txt", 5, "c's five").await;

    rig.fleet.clashes_checked().await;
    let held = rig.fleet.writes().holders();
    let of_b = held.iter().find(|(who, ..)| *who == Who::Session("sess-b".into())).map(|(.., paths)| paths.clone());
    assert_eq!(of_b, Some(["g.txt".to_string()].into()), "the first pass credits b only its own: {held:?}");

    rig.checks("sess-b", "sess-c").await;
    assert!(rig.the_mod_asks("sess-b").await.is_empty(), "b wrote no line of f.txt");
    assert!(rig.the_mod_asks("sess-c").await.is_empty());

    rig.checks("sess-a", "sess-c").await;
    let told = rig.the_mod_asks("sess-c").await;
    let [said] = told.as_slice() else { panic!("one message: {told:?}") };
    assert!(said.contains("branch branch-1 (Job s-sess-a)") && said.contains("`f.txt`"), "{said}");
}

/// A holder in several worktrees is named by **the branch of the one that clashed**, not the one it
/// was cut on.
#[tokio::test]
async fn a_holder_in_several_slots_is_named_by_the_branch_that_clashed() {
    let rig = a_rig();
    rig.a_session_in_slot("sess-a", 1).await;
    rig.writes("sess-a", 1, "g.txt", 1, "a's g").await;
    let root = rig.fleet.repositories().first().expect("served").root().to_string();
    git(rig.home.path(), &["worktree", "add", "--quiet", "-b", "branch-3", &rig.slot(3).to_string_lossy()]);
    lease_record(&root, 3, "branch-3", By::Session("sess-a"));
    rig.edited(3, "f.txt", 5, "a's five, in its other slot");
    rig.a_session_in_slot("sess-b", 2).await;
    rig.writes("sess-b", 2, "f.txt", 5, "b's five").await;

    rig.checks("sess-a", "sess-b").await;

    let told = rig.the_mod_asks("sess-b").await;
    let [said] = told.as_slice() else { panic!("one message: {told:?}") };
    assert!(said.contains("branch branch-3 (Job s-sess-a)"), "{said}");
    let told = rig.the_mod_asks("sess-a").await;
    let [said] = told.as_slice() else { panic!("one message: {told:?}") };
    assert!(said.contains("branch branch-2 (Job s-sess-b)"), "{said}");
}

impl Rig {
    async fn file_of(&self, id: &str, other: (ipc::ClashSide, &str), path: &str) -> Result<ipc::ClashFile, api::Refusal> {
        self.fleet.read_clash_file(id.into(), other.0, other.1.into(), path.into()).await
    }
}

fn code_of(refusal: &api::Refusal) -> &str {
    &refusal.error().code
}

fn status_of(repo: &std::path::Path) -> String {
    let run = std::process::Command::new("git").arg("-C").arg(repo).args(["status", "--porcelain"]).output().unwrap();
    String::from_utf8_lossy(&run.stdout).into_owned()
}

#[tokio::test]
async fn a_clashing_file_is_read_as_each_sides_patch_from_where_they_split() {
    let rig = a_rig();
    rig.a_session_in_slot("sess-a", 1).await;
    rig.a_session_in_slot("sess-b", 2).await;
    rig.writes("sess-a", 1, "f.txt", 5, "a's five").await;
    rig.writes("sess-b", 2, "f.txt", 5, "b's five").await;
    // One side committed and one not: the read is of the worktree as it stands.
    git(&rig.slot(2), &["add", "f.txt"]);
    git(&rig.slot(2), &["commit", "--quiet", "-m", "b's five"]);
    rig.writes("sess-b", 2, "g.txt", 1, "b's g").await;
    rig.checks("sess-a", "sess-b").await;
    let (before_a, before_b) = (status_of(&rig.slot(1)), status_of(&rig.slot(2)));

    let read = rig.file_of("sess-a", (ipc::ClashSide::Session, "sess-b"), "f.txt").await.expect("read");
    assert!(read.ours.starts_with("diff --git a/f.txt b/f.txt\n"), "{}", read.ours);
    assert!(read.ours.contains("@@") && read.ours.contains("-line 5\n+a's five\n"), "{}", read.ours);
    assert!(read.theirs.contains("@@") && read.theirs.contains("-line 5\n+b's five\n"), "{}", read.theirs);
    assert!(!read.ours.contains("b's") && !read.theirs.contains("a's"), "each side only its own: {read:?}");
    assert!(!read.theirs.contains("g.txt"), "one file only: {}", read.theirs);

    let from_b = rig.file_of("sess-b", (ipc::ClashSide::Session, "sess-a"), "f.txt").await.expect("read");
    assert_eq!((from_b.ours, from_b.theirs), (read.theirs, read.ours), "either side asks and finds its own as ours");
    assert_eq!((status_of(&rig.slot(1)), status_of(&rig.slot(2))), (before_a, before_b), "no worktree written");
}

#[tokio::test]
async fn a_file_is_refused_where_the_clash_does_not_stand_or_does_not_list_it() {
    let rig = a_rig();
    rig.a_session_in_slot("sess-a", 1).await;
    rig.a_session_in_slot("sess-b", 2).await;
    rig.a_session_in_slot("sess-c", 3).await;
    rig.writes("sess-a", 1, "f.txt", 5, "a").await;
    rig.writes("sess-b", 2, "f.txt", 5, "b").await;
    rig.writes("sess-a", 1, "g.txt", 1, "a's g").await;
    rig.writes("sess-b", 2, "g.txt", 1, "a's g").await;
    rig.checks("sess-a", "sess-b").await;
    let with_b = (ipc::ClashSide::Session, "sess-b");

    let other_file = rig.file_of("sess-a", with_b, "g.txt").await.expect_err("g.txt merges clean");
    assert_eq!((code_of(&other_file), other_file.status()), ("fleet.clash_path_not_in_clash", 422));
    let unlisted = rig.file_of("sess-a", with_b, "nowhere.txt").await.expect_err("not listed");
    assert_eq!(code_of(&unlisted), "fleet.clash_path_not_in_clash");
    let stranger = rig.file_of("sess-a", (ipc::ClashSide::Session, "sess-c"), "f.txt").await.expect_err("no clash with c");
    assert_eq!((code_of(&stranger), stranger.status()), ("fleet.clash_not_standing", 409));
    let itself = rig.file_of("sess-a", (ipc::ClashSide::Session, "sess-a"), "f.txt").await.expect_err("not with itself");
    assert_eq!(code_of(&itself), "fleet.clash_not_standing");
    let main = rig.file_of("sess-a", (ipc::ClashSide::Main, "main"), "f.txt").await.expect_err("none with main");
    assert_eq!(code_of(&main), "fleet.clash_not_standing");

    rig.writes("sess-b", 2, "f.txt", 5, "a").await;
    rig.checks("sess-a", "sess-b").await;
    let cleared = rig.file_of("sess-a", with_b, "f.txt").await.expect_err("cleared");
    assert_eq!(code_of(&cleared), "fleet.clash_not_standing");

    rig.writes("sess-b", 2, "f.txt", 5, "b").await;
    rig.checks("sess-a", "sess-b").await;
    rig.report("sess-b", SessionFact::Ended { reason: "prompt_input_exit".into() }).await;
    let gone = rig.file_of("sess-a", with_b, "f.txt").await.expect_err("b is over");
    assert_eq!(code_of(&gone), "fleet.clash_not_standing");
}

#[tokio::test]
async fn a_clash_with_main_reads_mains_change_since_the_branch_met_it() {
    let rig = a_rig();
    rig.a_session_in_slot("sess-a", 1).await;
    rig.writes("sess-a", 1, "f.txt", 5, "a's five").await;
    // Main moves after the Session's branch was cut, on the same line.
    let text = twenty_lines().replace("line 5\n", "main's five\n");
    std::fs::write(rig.home.path().join("f.txt"), text).unwrap();
    git(rig.home.path(), &["add", "f.txt"]);
    git(rig.home.path(), &["commit", "--quiet", "-m", "main's five"]);
    let tip = String::from_utf8(
        std::process::Command::new("git").arg("-C").arg(rig.home.path()).args(["rev-parse", "HEAD"]).output().unwrap().stdout,
    )
    .unwrap();
    let manifest = rig.fleet.repositories().first().expect("served").manifest().id().as_str().to_string();
    rig.fleet.writes().main_seen(&manifest, tip.trim());
    rig.fleet.holder_against_main(&Who::Session("sess-a".into())).await;
    let clashes = rig.clashes().await.clashes;
    let [clash] = clashes.as_slice() else { panic!("one clash with main: {clashes:?}") };
    assert_eq!(clash.other.kind, ipc::ClashSide::Main);

    let read = rig.file_of("sess-a", (ipc::ClashSide::Main, &clash.other.id), "f.txt").await.expect("read");
    assert!(read.ours.contains("-line 5\n+a's five\n"), "{}", read.ours);
    assert!(read.theirs.contains("-line 5\n+main's five\n"), "{}", read.theirs);
    let unlisted = rig.file_of("sess-a", (ipc::ClashSide::Main, "main"), "g.txt").await.expect_err("not listed");
    assert_eq!(code_of(&unlisted), "fleet.clash_path_not_in_clash");
}

impl Rig {
    async fn change_of(&self, id: &str, path: &str, seen: Option<&str>) -> Result<ipc::SessionFileChange, api::Refusal> {
        self.fleet.get_session_file_change(id.into(), path.into(), seen.map(str::to_string)).await
    }
}

#[tokio::test]
async fn a_file_the_job_wrote_reads_as_its_change_since_the_base_uncommitted_edits_and_new_files_included() {
    let rig = a_rig();
    rig.a_session_in_slot("sess-a", 1).await;
    rig.writes("sess-a", 1, "f.txt", 5, "committed five").await;
    git(&rig.slot(1), &["add", "f.txt"]);
    git(&rig.slot(1), &["commit", "--quiet", "-m", "five"]);
    rig.writes("sess-a", 1, "f.txt", 15, "uncommitted fifteen").await;
    std::fs::write(rig.slot(1).join("new [x].txt"), "brand new\n").unwrap();
    rig.report("sess-a", SessionFact::Touched { paths: vec!["new [x].txt".into()], by: None, act: None }).await;
    let before = status_of(&rig.slot(1));

    let read = rig.change_of("sess-a", "f.txt", None).await.expect("read");
    assert!(read.diff.starts_with("diff --git a/f.txt b/f.txt\n"), "{}", read.diff);
    assert!(read.diff.contains("-line 5\n+committed five\n"), "the committed hunk: {}", read.diff);
    assert!(read.diff.contains("-line 15\n+uncommitted fifteen\n"), "the uncommitted hunk: {}", read.diff);
    assert!(!read.cut && !read.unchanged && !read.stamp.is_empty(), "{read:?}");
    let new = rig.change_of("sess-a", "new [x].txt", None).await.expect("read");
    assert!(new.diff.contains("+++ b/new [x].txt") && new.diff.contains("+brand new\n"), "untracked, literal: {}", new.diff);
    assert_eq!(status_of(&rig.slot(1)), before, "nothing in the worktree written");

    let again = rig.change_of("sess-a", "f.txt", Some(&read.stamp)).await.expect("read");
    assert!(again.unchanged && again.diff.is_empty() && again.stamp == read.stamp, "{again:?}");
    rig.writes("sess-a", 1, "f.txt", 16, "and sixteen, longer").await;
    let moved = rig.change_of("sess-a", "f.txt", Some(&read.stamp)).await.expect("read");
    assert!(!moved.unchanged && moved.stamp != read.stamp, "{moved:?}");
    assert!(moved.diff.contains("+and sixteen, longer\n"), "{}", moved.diff);
}

#[tokio::test]
async fn a_file_the_job_was_not_seen_writing_is_refused_without_asking_git() {
    let rig = a_rig();
    rig.a_session_in_slot("sess-a", 1).await;
    rig.writes("sess-a", 1, "f.txt", 5, "a").await;
    // Changed on disk, but nothing reported it.
    rig.edited(1, "g.txt", 1, "unseen");

    let unseen = rig.change_of("sess-a", "g.txt", None).await.expect_err("not seen writing it");
    assert_eq!((code_of(&unseen), unseen.status()), ("fleet.session_path_not_edited", 409));
    let outside = rig.change_of("sess-a", "../f.txt", None).await.expect_err("not a path it wrote");
    assert_eq!(code_of(&outside), "fleet.session_path_not_edited");
    let stranger = rig.change_of("sess-nobody", "f.txt", None).await.expect_err("no such job");
    assert_eq!((code_of(&stranger), stranger.status()), ("fleet.no_such_session", 404));

    rig.report("sess-a", SessionFact::Ended { reason: "prompt_input_exit".into() }).await;
    let ended = rig.change_of("sess-a", "f.txt", None).await.expect_err("ended");
    assert_eq!((code_of(&ended), ended.status()), ("fleet.session_no_worktree", 409));
}

#[tokio::test]
async fn a_long_change_is_cut_to_whole_lines_and_says_so() {
    let rig = a_rig();
    rig.a_session_in_slot("sess-a", 1).await;
    let long: String = (1..=3000).map(|n| format!("written {n}\n")).collect();
    std::fs::write(rig.slot(1).join("long.txt"), long).unwrap();
    rig.report("sess-a", SessionFact::Touched { paths: vec!["long.txt".into()], by: None, act: None }).await;

    let read = rig.change_of("sess-a", "long.txt", None).await.expect("read");
    assert!(read.cut, "past 2,000 lines");
    assert_eq!(read.diff.lines().count(), 2000);
    assert!(read.diff.ends_with('\n'), "whole lines");
}

/// A terminal Job started at the repository's root writes in a slot it holds: the write is credited
/// from the slot's root and the lens reads its change there. One in the main checkout credits nothing.
#[tokio::test]
async fn a_terminal_job_at_the_root_is_credited_its_writes_in_a_slot_and_none_outside_one() {
    let rig = a_rig();
    let root = rig.fleet.repositories().first().expect("served").root().to_string();
    let at = rig.slot(2);
    git(rig.home.path(), &["worktree", "add", "--quiet", "-b", "branch-2", &at.to_string_lossy()]);
    lease_record(&root, 2, "branch-2", By::Session("sess-r"));
    rig.report("sess-r", SessionFact::Started {
        cwd: root.clone(),
        title: Some("at the root".into()),
        origin: SessionOrigin::Terminal,
        mod_version: None,
    })
    .await;
    assert!(rig.the_mod_asks("sess-r").await.is_empty(), "now it is listening");
    std::fs::create_dir_all(at.join("crates/x/src")).unwrap();
    std::fs::write(at.join("crates/x/src/y.rs"), "fn y() {}\n").unwrap();
    let touched = |path: &str| SessionFact::Touched { paths: vec![path.to_string()], by: None, act: None };
    rig.report("sess-r", touched(".armada/slots/slot-2/crates/x/src/y.rs")).await;
    std::fs::write(rig.home.path().join("g.txt"), "changed in the main checkout\n").unwrap();
    rig.report("sess-r", touched("g.txt")).await;

    let who = Who::Session("sess-r".into());
    assert_eq!(rig.fleet.writes().written_by(&who), ["crates/x/src/y.rs".to_string()].into(), "from the slot, and not g.txt");
    let read = rig.change_of("sess-r", "crates/x/src/y.rs", None).await.expect("read");
    assert!(read.diff.contains("+fn y() {}\n"), "{}", read.diff);
    let main = rig.change_of("sess-r", "g.txt", None).await.expect_err("not credited");
    assert_eq!(code_of(&main), "fleet.session_path_not_edited");
}

/// A terminal Job working from a folder below its slot names its files three ways; the Field asks a
/// diff for the touch as it is kept, so each must be kept from the worktree's root.
#[tokio::test]
async fn a_terminal_jobs_touches_are_named_from_the_worktree_root_and_each_reads_as_a_change() {
    let rig = a_rig();
    rig.a_session_in_slot("sess-a", 1).await;
    let slot = rig.slot(1);
    for file in ["apps/desktop/src/a.ts", "packages/b.ts", "apps/desktop/c.ts"] {
        std::fs::create_dir_all(slot.join(file).parent().unwrap()).unwrap();
        std::fs::write(slot.join(file), format!("// {file}\n")).unwrap();
    }
    let working = format!("{}/apps/desktop", slot.to_string_lossy());
    rig.report("sess-a", SessionFact::Moved { cwd: working }).await;

    let touched = |path: String| SessionFact::Touched { paths: vec![path], by: None, act: None };
    rig.report("sess-a", touched("src/a.ts".into())).await;
    rig.report("sess-a", touched(format!("{}/packages/b.ts", slot.to_string_lossy()))).await;
    rig.report("sess-a", touched("~/.armada/slots/slot-1/apps/desktop/c.ts".into())).await;
    rig.report("sess-a", touched("/elsewhere/d.ts".into())).await;

    let record = Arc::clone(&rig.fleet).get_session(SessionId::carried("sess-a")).await.unwrap().session;
    let kept: Vec<String> = record.touches.into_iter().map(|one| one.path).collect();
    assert_eq!(kept, ["apps/desktop/src/a.ts", "packages/b.ts", "apps/desktop/c.ts"]);
    for path in &kept {
        let read = rig.change_of("sess-a", path, None).await.unwrap_or_else(|why| panic!("{path}: {why:?}"));
        assert!(read.diff.contains(&format!("+// {path}\n")), "{path}: {}", read.diff);
    }
}

#[test]
fn a_second_holder_on_a_file_is_due_a_check_after_the_wait_and_not_before() {
    let writes = Writes::default();
    let (a, b) = (Who::Session("a".into()), Who::Session("b".into()));
    let at = Timestamp::from_rfc3339("2026-10-12T09:00:00.000Z");
    writes.wrote(&a, "m", ["f.txt".to_string()], &at);
    assert!(writes.due(&Timestamp::from_rfc3339("2026-10-12T09:10:00.000Z")).is_empty(), "alone on it");

    writes.wrote(&b, "m", ["f.txt".to_string()], &at);
    assert!(writes.due(&Timestamp::from_rfc3339("2026-10-12T09:00:10.000Z")).is_empty(), "inside the wait");
    let due = writes.due(&Timestamp::from_rfc3339("2026-10-12T09:00:31.000Z"));
    assert_eq!(due, vec![Opposed::pair(&a, &b)]);

    writes.taken(&due[0]);
    assert!(writes.due(&Timestamp::from_rfc3339("2026-10-12T09:05:00.000Z")).is_empty(), "taken");
    writes.wrote(&a, "m", ["other.txt".to_string()], &at);
    assert_eq!(writes.due(&Timestamp::from_rfc3339("2026-10-12T09:05:00.000Z")).len(), 1, "a later write by either asks again");
}

#[test]
fn different_repositories_never_pair_and_a_holder_leaving_forgets_its_pairs() {
    let writes = Writes::default();
    let (a, b, c) = (Who::Session("a".into()), Who::Session("b".into()), Who::Session("c".into()));
    let at = Timestamp::from_rfc3339("2026-10-12T09:00:00.000Z");
    let late = Timestamp::from_rfc3339("2026-10-12T10:00:00.000Z");
    writes.wrote(&a, "one", ["f.txt".to_string()], &at);
    writes.wrote(&b, "two", ["f.txt".to_string()], &at);
    assert!(writes.due(&late).is_empty());

    writes.wrote(&c, "one", ["f.txt".to_string()], &at);
    let pair = Opposed::pair(&a, &c);
    writes.found(&pair, Some(["f.txt".to_string()].into()), None, &at);
    writes.left(&a);
    assert!(writes.due(&late).is_empty());
    assert!(writes.reading(&pair).is_none());
    assert!(matches!(pair.1, Side::Holder(_)));
}

fn git(repo: &std::path::Path, args: &[&str]) {
    let run = std::process::Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(args)
        .output()
        .expect("git on PATH");
    assert!(run.status.success(), "git {args:?}: {run:?}");
}
