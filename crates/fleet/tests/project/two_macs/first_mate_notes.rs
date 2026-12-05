//! **A bug reported on his other Mac goes to Armada's first mate on the Mac that holds its shared project**, and is held
//! for it as a report made there is: kept off his list on both Macs, told to it once, and settled by it. What it did
//! crosses back to the report's own row. With the link down the report waits and crosses when it opens; with the home
//! Mac away past the first mate's hold, or its first mate off or stopped, it takes the direct way on the Mac it was made
//! on, and is never also sent to that first mate later. `fleet::project_session::notes_across`.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use api::{Caller, HostedSessions as _, Projects as _};
use core_model::Timestamp;
use ipc::{BugReport, FirstMateContract, MacLink, ManifestId, NoteOutcome, ProjectMember, ReportBug, SessionId, SettleNote, StartSession};

use fleet::clock::Clock;
use fleet::repositories::{Located, SetUp};
use fleet::test_support::tmp::TempDir;
use fleet_support::peer::Placing;
use fleet_support::planted::Ticking;
use fleet_support::session_host::{eventually, Rig};
use fleet_support::share::shared;

use super::{paired, until, OneMac};

/// A clock both Macs read: a millisecond a reading, so the link's own traffic does not run out a fifteen-minute hold,
/// and moved on when the test says.
struct Moved {
    reads: AtomicU64,
    pushed: AtomicU64,
}

impl Moved {
    fn on(&self, seconds: u64) {
        self.pushed.fetch_add(seconds * 1000, Ordering::SeqCst);
    }
}

impl Clock for Moved {
    fn now(&self) -> Timestamp {
        let at = self.reads.fetch_add(1, Ordering::SeqCst) + self.pushed.load(Ordering::SeqCst);
        let (seconds, millis) = (at / 1000, at % 1000);
        Timestamp::from_rfc3339(format!("2026-08-26T{:02}:{:02}:{:02}.{millis:03}Z", 9 + seconds / 3_600, (seconds / 60) % 60, seconds % 60))
    }
}

/// Home, holding the shared project with Armada's repository and its first mate running; Work, paired, holding its copy
/// and a Job in it.
struct Pair {
    home: OneMac,
    work: OneMac,
    clock: Arc<Moved>,
    project: String,
    mate: String,
    caller: Caller,
    job: SessionId,
    _folders: (TempDir, TempDir),
}

/// Serves a repository whose manifest is Armada's own, `armada`.
fn armadas_own_repository(rig: &Rig, home: &TempDir) -> ManifestId {
    let root = home.path().join("armada").to_string_lossy().to_string();
    std::fs::create_dir_all(&root).expect("a folder");
    let manifest = config::Manifest::parse(&std::path::Path::new(&root).join("armada.yml"), "version: 1\nid: armada\n").expect("a Manifest");
    rig.fleet
        .repositories()
        .add(Located { root: root.clone(), records_root: root, set_up: Some(SetUp::of(manifest, Default::default())) })
        .expect("served");
    ManifestId::carried("armada")
}

/// A caller whose connection `session`'s process holds, as the door places one.
fn caller_on(rig: &Rig, peers: &Placing, session: &str, from: u16) -> Caller {
    let pid = rig.fleet.hosts().of(session).state().process.as_ref().and_then(|process| process.pid()).expect("a running process");
    let relay = 40_000 + u32::from(from);
    peers.holding(relay, from, rig.fleet.host().port);
    peers.started(pid, relay);
    Caller::at(format!("127.0.0.1:{from}").parse().expect("an address"))
}

async fn switched(rig: &Rig, project: &str, on: bool) {
    let contract = FirstMateContract { on, ..FirstMateContract::default() };
    rig.fleet.save_first_mate(project.to_string(), contract).await.expect("kept");
}

async fn pair() -> Pair {
    let clock = Arc::new(Moved { reads: AtomicU64::new(0), pushed: AtomicU64::new(0) });
    let peers = Placing::nothing();
    let unused = Arc::new(Ticking::from_nine());
    let (on_home, planted) = (Arc::clone(&clock), Arc::clone(&peers));
    let home = OneMac::fitted("Home", "01HMAC", &unused, move |fittings| {
        fittings.clock = on_home;
        fittings.peers = planted;
    })
    .await;
    let on_work = Arc::clone(&clock);
    let work = OneMac::fitted("Work", "01WMAC", &unused, move |fittings| fittings.clock = on_work).await;
    let (home_folder, work_folder) = (TempDir::new(), TempDir::new());
    let armada = armadas_own_repository(&home.rig, &home_folder);
    armadas_own_repository(&work.rig, &work_folder);

    let members = Some(vec![ProjectMember { manifest_id: armada.clone(), folder: None }]);
    let added = home.rig.fleet.add_project(ipc::NewProject { name: "Shipyard".into(), members, place: None, values: None }).await.expect("added");
    let project = added.projects.into_iter().find(|one| one.name == "Shipyard").expect("the project").id;
    shared(&home.rig, &project, true).await;
    switched(&home.rig, &project, true).await;
    let mate = home.rig.fleet.project_session_started(&project).await.expect("started");
    eventually(|| async { home.rig.stand_in.process_of(&mate).is_some() }).await;
    let caller = caller_on(&home.rig, &peers, &mate, 52_600);

    paired(&home, &work).await;
    until("Work holds the copy of Shipyard", || async { work.projects().await.1.projects.iter().any(|one| one.id == project) }).await;
    let start = StartSession {
        harness: None,
        project: Some(project.clone()),
        manifest_id: armada,
        title: Some("Work's Job".into()),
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
    };
    let job = work.rig.fleet.start_session(start).await.expect("started in the copy").id;
    Pair { home, work, clock, project, mate, caller, job, _folders: (home_folder, work_folder) }
}

impl Pair {
    /// A bug reported by Work's Job, by its id.
    async fn reported(&self, title: &str) -> String {
        let report = ReportBug {
            title: title.into(),
            what: "The preview restart dropped the slot's lease.".into(),
            steps: Vec::new(),
            errors: Vec::new(),
            logs: Vec::new(),
            session_id: Some(self.job.clone()),
        };
        self.work.rig.fleet.bug_reported(None, report).await.expect("kept").report_id
    }

    /// The notes Home's first mate is waiting on.
    async fn held_for_mate(&self) -> Vec<String> {
        let listed = api::asked_by(Some(self.caller), self.home.rig.fleet.list_notes()).await.expect("listed");
        listed.notes.into_iter().map(|one| one.id).collect()
    }

    /// Every note Home holds, as he reads them.
    async fn held_on_home(&self) -> Vec<String> {
        let listed = api::asked_by(None, self.home.rig.fleet.list_notes()).await.expect("listed");
        listed.notes.into_iter().map(|one| one.id).collect()
    }

    /// Report `id` on Work's own list, where it is his.
    async fn on_works_list(&self, id: &str) -> Option<BugReport> {
        let reports = self.work.rig.fleet.bug_reports_listed().await.expect("listed").reports;
        reports.into_iter().find(|one| one.id == id && one.mac.is_none())
    }

    fn told_to_mate(&self, id: &str) -> usize {
        let marker = format!("(note {id})");
        let sent = self.home.rig.stand_in.process_of(&self.mate).expect("running").sent.lock().unwrap().clone();
        sent.iter().filter(|one| one.contains(&marker)).count()
    }

    /// Whether anything still waits on Work to cross to Home.
    async fn waiting_on_work(&self) -> bool {
        !self.work.rig.fleet.store().lock().await.queued_acts(None, true).expect("reads").is_empty()
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_bug_reported_on_the_other_mac_waits_for_the_link_is_held_for_the_home_first_mate_and_what_it_did_crosses_back() {
    let mut pair = pair().await;

    // 1. Work's link down: the report waits on Work, off his list there, and Home has not heard of it.
    pair.work.stop().await;
    let first = pair.reported("Preview restart drops the lease").await;
    assert!(pair.on_works_list(&first).await.is_none(), "it waits for Home's first mate, off his list on Work");
    assert!(pair.held_on_home().await.is_empty(), "Home has not heard of it");
    assert!(pair.waiting_on_work().await, "it waits on the link");

    // 2. The link opens: it crosses, and Home holds it for its first mate, who is told it once.
    pair.work.restart();
    until("the report crosses when the link opens", || async { pair.held_for_mate().await == [first.clone()] }).await;
    pair.home.rig.fleet.first_mate_notes_moved().await;
    pair.home.rig.fleet.first_mate_notes_moved().await;
    eventually(|| async { pair.told_to_mate(&first) == 1 }).await;
    let sent = pair.home.rig.stand_in.process_of(&pair.mate).expect("running").sent.lock().unwrap().clone();
    let told = sent.iter().find(|one| one.contains(&format!("(note {first})"))).expect("told");
    assert!(told.contains("Preview restart drops the lease") && told.contains("Work's Job") && told.contains("on his other Mac"), "{told}");
    assert!(pair.on_works_list(&first).await.is_none(), "still off his list on Work while the first mate holds it");

    // 3. It settles it with Work's own Job, which Home holds from Work: the outcome crosses back to the report's row there.
    until("Home lists Work's Job", || async { pair.home.rig.fleet.mac_holding(pair.job.as_str()).await.is_some() }).await;
    let outcome = NoteOutcome::Job { session_id: pair.job.as_str().to_string() };
    let settle = SettleNote { outcome: outcome.clone() };
    api::asked_by(Some(pair.caller), pair.home.rig.fleet.settle_note(first.clone(), settle)).await.expect("settled");
    until("what it did crosses back to Work", || async {
        pair.on_works_list(&first).await.and_then(|one| one.settled).is_some_and(|settled| settled.outcome == outcome && settled.mac.as_deref() == Some(pair.home.id.as_str()))
    })
    .await;

    // 4. A second report crosses at once; its first mate stopped, it takes the direct way on Work.
    let second = pair.reported("Toast covers the composer").await;
    assert_eq!(pair.held_for_mate().await, [second.clone()], "held at once while the link is up");
    assert!(pair.on_works_list(&second).await.is_none());
    switched(&pair.home.rig, &pair.project, false).await;
    pair.home.rig.fleet.first_mate_notes_moved().await;
    until("it is his on Work once Home's first mate stops", || async {
        pair.on_works_list(&second).await.is_some_and(|one| one.settled.is_none())
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn with_the_home_mac_away_past_the_hold_a_report_takes_the_direct_way_and_never_reaches_its_first_mate_after() {
    let mut pair = pair().await;
    pair.home.stop().await;
    let id = pair.reported("Preview restart drops the lease").await;
    assert!(pair.on_works_list(&id).await.is_none(), "it waits on the link, at most the hold");

    // The hold passes with Home still away: the report is his on Work, and nothing waits to cross any more.
    pair.clock.on(15 * 60 + 1);
    pair.work.rig.fleet.first_mate_notes_moved().await;
    assert!(pair.on_works_list(&id).await.is_some(), "the direct way, once the hold passed");
    assert!(!pair.waiting_on_work().await, "what waited to cross is taken back");

    // Home wakes: its first mate never holds it.
    pair.home.restart();
    until("the link is back", || async { pair.work.mac(&pair.home.id).await.and_then(|mac| mac.link) == Some(MacLink::Linked) }).await;
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    assert!(!pair.held_on_home().await.contains(&id), "settled once: it never reaches Home's first mate");
    assert_eq!(pair.told_to_mate(&id), 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn with_the_home_macs_first_mate_off_a_report_takes_the_direct_way_at_once() {
    let pair = pair().await;
    switched(&pair.home.rig, &pair.project, false).await;
    let id = pair.reported("Preview restart drops the lease").await;
    assert!(pair.on_works_list(&id).await.is_some(), "his on Work at once");
    assert!(pair.held_on_home().await.is_empty(), "Home holds nothing");
    assert!(!pair.waiting_on_work().await, "and nothing waits to cross");
}
