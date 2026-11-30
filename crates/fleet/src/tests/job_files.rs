//! `search_files` with a `session_id`: a Job's Files tab reads the Job's own folder, not the checkout
//! Fleet serves. **No terminal and no agent**: a session reported as started in a folder the test makes,
//! and the search asked through the route's own trait method.

use std::sync::Arc;
use std::time::Duration;

use api::{HostedSessions, Queries, Refusal, Sessions};
use ipc::{FilesFound, SessionFact, SessionId, SessionOrigin, SessionReport};
use testkit::{FakeHarness, FakeVcs, FakeWorkProduct};

use super::session_host::{Shared, StandIn};
use crate::daemon::Fleet;
use crate::tests::daemon::a_fleet;
use crate::tests::tmp::TempDir;

type Hosted = Fleet<FakeHarness, FakeVcs, FakeWorkProduct>;

const ID: &str = "jf-1111";

/// A Fleet serving `home`, and a Job started in `job`, a folder of its own holding `FILES` files.
struct Rig {
    fleet: Arc<Hosted>,
    home: TempDir,
    _base: TempDir,
}

const FILES: usize = 60;

async fn rig() -> Rig {
    let home = TempDir::new();
    let base = TempDir::new();
    let fleet = a_fleet(&home, FakeWorkProduct::changed(&[])).hosting_sessions_on(
        Arc::new(Shared(Arc::new(StandIn::default()))),
        Duration::from_secs(600),
    );
    let job = std::fs::canonicalize(base.path()).unwrap().join("job");
    std::fs::create_dir_all(&job).unwrap();
    for ix in 0..FILES {
        std::fs::write(job.join(format!("file-{ix:02}.txt")), b"").unwrap();
    }
    std::fs::write(home.path().join("only-in-served.txt"), b"").unwrap();
    fleet
        .report_session(SessionReport {
            harness: adapters::HOSTED_HARNESS.into(),
            session_id: SessionId::carried(ID),
            fact: SessionFact::Started { cwd: job.to_string_lossy().into_owned(), title: None, origin: SessionOrigin::Terminal, mod_version: None },
        })
        .await
        .unwrap();
    Rig { fleet: Arc::new(fleet), home, _base: base }
}

impl Rig {
    async fn searches(&self, query: &str, session: Option<&str>) -> Result<FilesFound, Refusal> {
        self.fleet.search_files(query.into(), None, false, None, session.map(SessionId::carried)).await
    }
}

/// With nothing typed the tab draws the whole tree, so every file answers; with a query that matches
/// every file it is the best fifty.
#[tokio::test]
async fn a_jobs_search_answers_every_file_with_nothing_typed_and_the_best_fifty_with_a_query() {
    let rig = rig().await;

    let all = rig.searches("", Some(ID)).await.unwrap();
    assert_eq!(all.paths.len(), FILES, "{:?}", all.paths);

    let typed = rig.searches("file", Some(ID)).await.unwrap();
    assert_eq!(typed.paths.len(), 50, "a typed query is cut to fifty");
}

/// The answer is the Job's folder, not the checkout Fleet serves.
#[tokio::test]
async fn a_jobs_search_reads_the_jobs_folder_and_not_the_checkout_fleet_serves() {
    let rig = rig().await;
    assert!(rig.home.path().join("only-in-served.txt").exists());

    let by_job = rig.searches("", Some(ID)).await.unwrap();
    assert!(by_job.paths.contains(&"file-00.txt".to_string()), "a file only the Job's folder holds");
    assert!(!by_job.paths.iter().any(|path| path == "only-in-served.txt"), "not the served checkout's");

    let by_checkout = rig.searches("", None).await.unwrap();
    assert!(by_checkout.paths.iter().any(|path| path == "only-in-served.txt"), "without a session the served checkout answers");
    assert!(!by_checkout.paths.iter().any(|path| path == "file-00.txt"));
}

#[tokio::test]
async fn a_search_in_a_job_nobody_started_is_not_found() {
    let rig = rig().await;
    let refusal = rig.searches("", Some("jf-nobody")).await.expect_err("refused");
    assert!(matches!(refusal, Refusal::NotFound(_)), "{refusal:?}");
    assert_eq!((refusal.status(), refusal.error().code.as_str()), (404, "fleet.no_such_session"));
}

/// A Job and a manifest, or a Job and a root, name two places to search.
#[tokio::test]
async fn a_job_named_with_a_manifest_or_a_root_is_unacceptable() {
    let rig = rig().await;
    let with_manifest = rig.fleet.search_files("".into(), Some(ipc::ManifestId::carried("anything")), false, None, Some(SessionId::carried(ID))).await;
    let with_root = rig.fleet.search_files("".into(), None, false, Some(rig.home.path().to_string_lossy().into_owned()), Some(SessionId::carried(ID))).await;
    for refused in [with_manifest, with_root] {
        let refusal = refused.expect_err("refused");
        assert!(matches!(refusal, Refusal::Unacceptable(_)), "{refusal:?}");
        assert_eq!((refusal.status(), refusal.error().code.as_str()), (422, "fleet.unacceptable_proposal"));
    }
}
