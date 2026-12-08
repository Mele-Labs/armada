//! Which Jobs hold a listed issue comes off the ledger's `issue` rows, so it is the same for every
//! tracker; what the tracker said of the issue rides beside it.

use std::collections::BTreeMap;
use std::sync::Arc;

use adapter_traits::FromOutside;
use api::Issues;
use ipc::{IssueReference, IssueState, ManifestId};
use store::Holder;
use testkit::{FakeTracker, FakeTrackers, FakeWorkProduct};

use fleet::daemon::Fleet;
use fleet::session_issues::issue_held;
use fleet_support::daemon::fittings;
use fleet::test_support::tmp::TempDir;

type Hosted = Fleet;

const AT: &str = "2026-10-23T10:00:00.000Z";

fn manifest(fleet: &Hosted) -> ManifestId {
    let served = fleet.repositories().first().expect("a served repository");
    ManifestId::carried(served.manifest().id().as_str())
}

fn a_fleet(home: &TempDir, tracker: Arc<FakeTracker>) -> Hosted {
    let mut fittings = fittings(home, FakeWorkProduct::changed(&[]));
    fittings.trackers = Arc::new(FakeTrackers::empty().tracker(tracker));
    Fleet::assembled(fittings)
}

async fn held_by(fleet: &Hosted, job: &str, issue: &str) {
    let mut store = fleet.store().lock().await;
    let issue = IssueReference::read(issue).expect("an issue");
    issue_held(&mut store, &Holder::session(job), manifest(fleet).as_str(), &issue, &BTreeMap::new(), AT)
        .expect("held");
}

#[tokio::test]
async fn a_listed_issue_names_the_jobs_holding_it_off_the_ledger() {
    let home = TempDir::new();
    let tracker = Arc::new(FakeTracker::listing(vec![
        FakeTracker::issue(7, "Worked by two"),
        FakeTracker::issue(8, "Worked by none"),
    ]));
    let fleet = a_fleet(&home, tracker);
    held_by(&fleet, "job-b", "7").await;
    held_by(&fleet, "job-a", "#7").await;
    held_by(&fleet, "job-c", "9").await;

    let list = fleet.list_issues(manifest(&fleet), true).await.expect("listed");

    let holders: Vec<(&str, Vec<&str>)> = list
        .issues
        .iter()
        .map(|one| (one.reference.as_str(), one.holders.iter().map(String::as_str).collect()))
        .collect();
    assert_eq!(holders, [("#7", vec!["job-a", "job-b"]), ("#8", vec![])]);
}

#[tokio::test]
async fn a_job_that_gave_an_issue_back_no_longer_holds_it_and_a_read_issue_names_its_holders() {
    let home = TempDir::new();
    let tracker = Arc::new(FakeTracker::listing(vec![FakeTracker::issue(7, "Worked")]));
    let fleet = a_fleet(&home, tracker);
    held_by(&fleet, "job-a", "7").await;
    held_by(&fleet, "job-b", "7").await;
    let read = fleet.get_issue(manifest(&fleet), "7".to_string()).await.expect("read");
    assert_eq!(read.holders, ["job-a", "job-b"]);

    fleet.store().lock().await.give_back(&Holder::session("job-a"), Some("issue"), AT).expect("given back");

    let list = fleet.list_issues(manifest(&fleet), true).await.expect("listed");
    assert_eq!(list.issues[0].holders, ["job-b"]);
}

#[tokio::test]
async fn a_listed_issue_carries_its_author_state_and_the_tracker_s_fields() {
    let home = TempDir::new();
    let mut open = FakeTracker::issue(7, "Open one");
    open.author = FromOutside::verbatim("sam");
    open.fields = vec![adapter_traits::IssueField {
        name: "Labels".to_string(),
        values: vec![FromOutside::verbatim("bug"), FromOutside::verbatim("web")],
    }];
    let mut closed = FakeTracker::issue(8, "Closed one");
    closed.closed = true;
    let fleet = a_fleet(&home, Arc::new(FakeTracker::listing(vec![open, closed])));

    let list = fleet.list_issues(manifest(&fleet), true).await.expect("listed");

    let (first, second) = (&list.issues[0], &list.issues[1]);
    assert_eq!((first.author.as_deref(), first.state), (Some("sam"), IssueState::Open));
    assert_eq!(first.fields.len(), 1);
    assert_eq!((first.fields[0].name.as_str(), first.fields[0].values.clone()), ("Labels", vec!["bug".to_string(), "web".to_string()]));
    assert_eq!((second.author.clone(), second.state, second.fields.len()), (None, IssueState::Closed, 0));
}

#[tokio::test]
async fn a_held_issue_carries_the_priority_the_tracker_ranks_it_at() {
    let home = TempDir::new();
    let tracker = Arc::new(FakeTracker::empty());
    let ranked = |reference: &str, priority: &str| {
        let mut read = adapter_traits::ReadIssue::bare(reference.into(), FromOutside::verbatim("t"), FromOutside::verbatim("u"), false);
        read.fields.push(adapter_traits::IssueField { name: "Priority".into(), values: vec![FromOutside::verbatim(priority)] });
        read
    };
    tracker.now_knows(ranked("#7", "P0"));
    tracker.now_knows(ranked("#8", "2"));
    tracker.now_knows(ranked("#9", "High"));
    let fleet = a_fleet(&home, Arc::clone(&tracker));
    for issue in ["7", "8", "9"] {
        held_by(&fleet, "job-a", issue).await;
    }
    let root = fleet.repositories().first().expect("a served repository").root().to_string();

    fleet.issue_ledger_kept_current(&manifest(&fleet), &root).await;

    let store = fleet.store().lock().await;
    let priority = |issue: &str| {
        store.attachments_at("issue", issue, Some(manifest(&fleet).as_str())).expect("read")[0].detail.get("priority").cloned()
    };
    assert_eq!(priority("7").as_deref(), Some("P0"), "beads' P0, as it says it");
    assert_eq!(priority("8").as_deref(), Some("P2"), "a bare digit reads as its P");
    assert_eq!(priority("9"), None, "a word is no rank Bridge can tag");
}

async fn pull_of(fleet: &Hosted, job: &str, number: &str, state: &str) {
    let held = store::KeptAttachment {
        holder: Holder::session(job),
        kind: "pr".into(),
        manifest_id: manifest(fleet).as_str().into(),
        target: number.into(),
        state: store::AttachmentState::Standing,
        detail: BTreeMap::from([
            ("state".to_string(), state.to_string()),
            ("title".to_string(), format!("Pull {number}")),
            ("address".to_string(), format!("https://forge/pull/{number}")),
        ]),
        since: AT.into(),
        changed_at: AT.into(),
    };
    fleet.store().lock().await.attach(&held, false).expect("kept");
}

async fn held_as(fleet: &Hosted, job: &str, issue: &str, known: &[(&str, &str)]) {
    let mut store = fleet.store().lock().await;
    let issue = IssueReference::read(issue).expect("an issue");
    let known = known.iter().map(|(key, value)| (key.to_string(), value.to_string())).collect();
    issue_held(&mut store, &Holder::session(job), manifest(fleet).as_str(), &issue, &known, AT).expect("held");
}

/// armada-m87.2: beads keeps no pull requests, so the one working an issue comes off Fleet's own record:
/// the pull requests an issue's row names, and the holding Job's own where it claimed the issue.
#[tokio::test]
async fn an_issue_is_linked_to_the_open_pull_requests_working_it_and_not_to_its_filer_s() {
    let home = TempDir::new();
    let tracker = Arc::new(FakeTracker::listing(
        (7..=10).map(|number| FakeTracker::issue(number, "Worked")).collect(),
    ));
    let fleet = a_fleet(&home, tracker);
    held_as(&fleet, "job-a", "7", &[("claimed", "true")]).await;
    pull_of(&fleet, "job-a", "42", "open").await;
    held_as(&fleet, "job-b", "8", &[("claimed", "true"), ("pull_requests", "43")]).await;
    pull_of(&fleet, "job-b", "43", "merged").await;
    held_by(&fleet, "job-c", "9").await;
    pull_of(&fleet, "job-c", "44", "open").await;
    held_as(&fleet, "job-d", "10", &[("pull_requests", "45")]).await;
    pull_of(&fleet, "job-d", "45", "open").await;

    let list = fleet.list_issues(manifest(&fleet), true).await.expect("listed");
    let linked: Vec<(&str, bool)> = list.issues.iter().map(|one| (one.reference.as_str(), one.linked_pull_request)).collect();
    assert_eq!(
        linked,
        [("#7", true), ("#8", false), ("#9", false), ("#10", true)],
        "claimed with an open pull, its named pull merged, only filed by a Job with an open pull, named by an open pull"
    );

    let read = fleet.get_issue(manifest(&fleet), "7".to_string()).await.expect("read");
    let pulls: Vec<(u64, &str, &str)> =
        read.linked_pull_requests.iter().map(|one| (one.number, one.title.as_str(), one.url.as_str())).collect();
    assert_eq!(pulls, [(42, "Pull 42", "https://forge/pull/42")]);

    pull_of(&fleet, "job-a", "42", "merged").await;
    let list = fleet.list_issues(manifest(&fleet), true).await.expect("listed");
    assert!(!list.issues[0].linked_pull_request, "a merged pull request no longer works the issue");
}
