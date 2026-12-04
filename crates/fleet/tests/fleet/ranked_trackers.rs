//! The ranked lists over trackers that lack a token or answer slowly, and a tracker's token kept from Bridge.
//! Providers here are made-up words: what a provider's word means is `adapters`' to assert.
//! `docs/practices/protocol/projects.md`, *A tracker's token*.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use api::{Mods, Projects};
use ipc::{ManifestId, NewProject, ProjectMember, SaveTrackerToken, TrackerToken, ValuesSet};
use testkit::{FakeTracker, FakeTrackers, FakeWorkProduct};

use fleet::daemon::Fleet;
use fleet::repositories::{Located, SetUp};
use fleet::test_support::tmp::TempDir;
use fleet_support::daemon::fittings;
use fleet_support::main_ci::MANIFEST;
use fleet_support::requesting::Held as Keychain;
use fleet_support::session_host::{Shared, StandIn};

const TOKENLESS: &str = "acmeboard";
const SLOW: &str = "slowboard";
const SLOW_MANIFEST: &str = "01SLOWBOARDMANIFEST";

fn a_fleet(home: &TempDir, trackers: FakeTrackers) -> Arc<Fleet> {
    let mut fittings = fittings(home, FakeWorkProduct::changed(&["src/log.rs"]));
    fittings.trackers = Arc::new(trackers);
    fittings.starting().manifest = config::Manifest::parse(Path::new("armada.yml"), MANIFEST).expect("parses");
    Arc::new(Fleet::assembled(fittings).hosting_sessions_on(Arc::new(Shared(Arc::new(StandIn::default()))), Duration::from_secs(600)))
}

async fn a_project(fleet: &Fleet, members: &[&str], values: Option<ValuesSet>) -> String {
    let members = Some(members.iter().map(|one| ProjectMember { manifest_id: ManifestId::carried(*one), folder: None }).collect());
    let new = NewProject { name: "Shop".to_string(), members, place: None, values };
    fleet.add_project(new).await.expect("added").projects.last().expect("the project").id.clone()
}

fn first(fleet: &Fleet) -> String {
    fleet.repositories().first().expect("served").manifest().id().as_str().to_string()
}

#[tokio::test]
async fn a_project_tracker_without_this_macs_token_is_needs_token_and_not_a_failure() {
    let home = TempDir::new();
    let tokenless = Arc::new(FakeTracker::empty());
    tokenless.wants_token("An API token, made under Settings", "https://board.invalid");
    let fleet = a_fleet(&home, FakeTrackers::empty().tracker_named(TOKENLESS, tokenless));
    let block = BTreeMap::from([("provider".to_string(), TOKENLESS.to_string())]);
    let project = a_project(&fleet, &[&first(&fleet)], Some(ValuesSet { tracker: Some(block), ..ValuesSet::default() })).await;

    let ranked = fleet.list_ranked_issues(project).await.expect("an answer, and not a failure");

    let wanted = TrackerToken {
        tracker: TOKENLESS.to_string(),
        how: Some("An API token, made under Settings".to_string()),
        url: Some("https://board.invalid".to_string()),
    };
    assert_eq!(ranked.needs_token, [wanted]);
    assert!(ranked.might_pick_up.is_empty() && ranked.unanswered.is_empty());
}

#[tokio::test]
async fn one_slow_repository_is_named_unanswered_and_the_others_lists_come_back_in_time() {
    let home = TempDir::new();
    let slow = Arc::new(FakeTracker::listing(vec![FakeTracker::issue(9, "Slow board's issue")]));
    slow.takes(Duration::from_secs(1));
    let fast = Arc::new(FakeTracker::listing(vec![FakeTracker::issue(1, "Fast board's issue")]));
    let fleet = a_fleet(&home, FakeTrackers::empty().tracker(fast).tracker_named(SLOW, slow));
    let root = home.path().join("slow-repository").to_string_lossy().to_string();
    std::fs::create_dir_all(&root).expect("a folder");
    let text = format!("version: 1\nid: {SLOW_MANIFEST}\nbase: main\ntracker:\n  provider: {SLOW}\n");
    let manifest = config::Manifest::parse(&Path::new(&root).join("armada.yml"), &text).expect("parses");
    fleet
        .repositories()
        .add(Located { records_root: format!("{root}-records"), root, set_up: Some(SetUp::of(manifest, BTreeMap::new())) })
        .expect("served");
    let project = a_project(&fleet, &[SLOW_MANIFEST, &first(&fleet)], None).await;

    let began = Instant::now();
    let ranked = fleet.ranked_issues_within(project.clone(), Duration::from_millis(300)).await.expect("a partial answer");

    assert!(began.elapsed() < Duration::from_millis(900), "the fast list did not wait for the slow one: {:?}", began.elapsed());
    let titles: Vec<&str> = ranked.might_pick_up.iter().map(|one| one.issue.title.as_str()).collect();
    assert_eq!(titles, ["Fast board's issue"]);
    let unanswered: Vec<Option<&str>> = ranked.unanswered.iter().map(|one| one.manifest_id.as_ref().map(ManifestId::as_str)).collect();
    assert_eq!(unanswered, [Some(SLOW_MANIFEST)]);

    // The read nobody waited for still finished, so the next answer holds its list.
    tokio::time::sleep(Duration::from_millis(1500)).await;
    let again = fleet.ranked_issues_within(project, Duration::from_millis(300)).await.expect("read");
    let mut titles: Vec<&str> = again.might_pick_up.iter().map(|one| one.issue.title.as_str()).collect();
    titles.sort_unstable();
    assert_eq!(titles, ["Fast board's issue", "Slow board's issue"]);
    assert!(again.unanswered.is_empty());
}

/// A tracker mod whose credential is the keychain item `acme-token`. **It names no `-w`**, so the try a save starts
/// reads the item's attributes and never a value.
fn a_keychain_tracker_mod(mods: &Path) {
    let at = mods.join(TOKENLESS);
    std::fs::create_dir_all(&at).expect("a folder");
    std::fs::write(at.join("mod.toml"), format!("name = \"{TOKENLESS}\"\nkind = \"tracker\"\nversion = \"0.1.0\"\n")).expect("mod.toml");
    let tracker = "[guide]\nlanguage = \"Plain\"\nguide = \"Words.\"\nopen = \"open\"\nassigned_to_me = \"mine\"\n\n\
         [credential]\nargv = [\"security\", \"find-generic-password\", \"-s\", \"acme-token\"]\n\
         how = \"An API token, made under Settings\"\nurl = \"https://board.invalid\"\n\n\
         [search]\ntransport = \"cli\"\nargv = [\"/bin/sh\", \"-c\", \"echo []\", \"sh\", \"{credential}\", \"{query}\"]\nmap = \".\"\n\n\
         [read]\ntransport = \"cli\"\nargv = [\"/bin/sh\", \"-c\", \"echo null\", \"sh\", \"{reference}\"]\nmap = \".\"\n";
    std::fs::write(at.join("tracker.toml"), tracker).expect("tracker.toml");
}

#[tokio::test]
async fn a_pasted_tracker_token_is_kept_in_the_item_its_mod_reads_and_listed_as_kept_and_a_blank_one_is_refused() {
    let home = TempDir::new();
    a_keychain_tracker_mod(&home.path().join("mods"));
    let keychain = Arc::new(Keychain::default());
    let mut fittings = fittings(&home, FakeWorkProduct::changed(&[]));
    fittings.tracker_tokens = keychain.clone();
    let fleet = Fleet::assembled(fittings);
    let row = |listed: &ipc::TrackerTokens| listed.trackers.iter().find(|one| one.tracker == TOKENLESS).cloned().unwrap_or_else(|| panic!("not listed: {listed:?}"));

    let before = row(&fleet.list_tracker_tokens().await.expect("listed"));
    assert_eq!((before.kept, before.how.as_deref(), before.url.as_deref()), (false, Some("An API token, made under Settings"), Some("https://board.invalid")));

    let blank = fleet.save_tracker_token(SaveTrackerToken { tracker: TOKENLESS.to_string(), token: "  \n".to_string() }).await.expect_err("refused");
    assert_eq!((blank.error().code.as_str(), blank.error().message.as_str()), ("fleet.tracker_token_refused", "The token is blank"));
    let unknown = fleet.save_tracker_token(SaveTrackerToken { tracker: "nosuchboard".to_string(), token: "t0k".to_string() }).await.expect_err("refused");
    assert_eq!(unknown.error().code, "fleet.tracker_token_refused");
    assert!(keychain.accounts().is_empty(), "nothing was kept");

    let saved = fleet.save_tracker_token(SaveTrackerToken { tracker: TOKENLESS.to_string(), token: " t0k-pasted\n".to_string() }).await.expect("kept");
    assert_eq!(saved.tracker, TOKENLESS);
    assert_eq!(keychain.values.lock().unwrap().get("//acme-token").map(String::as_str), Some("t0k-pasted"), "kept under the mod's service");
    assert!(row(&fleet.list_tracker_tokens().await.expect("listed")).kept);
}

#[tokio::test]
async fn a_removed_tracker_token_leaves_the_keychain_and_the_list_says_none_is_kept() {
    let home = TempDir::new();
    a_keychain_tracker_mod(&home.path().join("mods"));
    let keychain = Arc::new(Keychain::default());
    let mut fittings = fittings(&home, FakeWorkProduct::changed(&[]));
    fittings.tracker_tokens = keychain.clone();
    let fleet = Fleet::assembled(fittings);
    let kept = |listed: &ipc::TrackerTokens| listed.trackers.iter().find(|one| one.tracker == TOKENLESS).map(|one| one.kept);

    fleet.save_tracker_token(SaveTrackerToken { tracker: TOKENLESS.to_string(), token: "t0k".to_string() }).await.expect("kept");
    let removed = fleet.remove_tracker_token(TOKENLESS.to_string()).await.expect("removed");
    assert_eq!(kept(&removed), Some(false), "the answer is the list read again");
    assert!(keychain.accounts().is_empty(), "the item is gone");

    let again = fleet.remove_tracker_token(TOKENLESS.to_string()).await.expect("one not kept is not an error");
    assert_eq!(kept(&again), Some(false));
    let unknown = fleet.remove_tracker_token("nosuchboard".to_string()).await.expect_err("refused");
    assert_eq!(unknown.error().code, "fleet.tracker_token_refused");
}
