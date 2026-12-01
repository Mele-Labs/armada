//! One Fleet serving several repositories: adding one by folder, every
//! Manifest listed, a Job created in each against its own Checks, and a restart
//! that reconciles both.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use axum::http::StatusCode;
use ipc::{ManifestSummary, RepositoryList, RepositoryScan, RunId, WireError};
use testkit::{FakeHarness, FakeWorkProduct};

use fleet::daemon::Fleet;
use fleet::repositories::{
    Catalogued, Located, Locating, NotLocated, SavedWorkflow, SetUp, WorkflowNotRemoved, WorkflowNotSaved,
};
use fleet_support::daemon::fitted_with;
use fleet_support::daemon::manifest;
use fleet_support::daemon::one;
use fleet_support::http::call;
use fleet::test_support::tmp::TempDir;
#[allow(unused_imports)]
use fleet_support::repositories::*;


/// **A Fleet started in one repository adds a second by folder**, and both
/// Manifests list — the first one first.
#[tokio::test]
async fn a_fleet_adds_a_second_repository_by_folder_and_lists_both_manifests() {
    let home = TempDir::new();
    let second = second_repository(&home);
    let folder = second.root.clone();
    let planted = Arc::new(Planted::nothing().with(&folder, second));
    let fleet = Arc::new(a_fleet_reading(&home, &planted));
    let app = served(&fleet);

    let (status, body) = call(&app, "POST", "/repositories/add", &body_of(&folder)).await;
    assert_eq!(
        status,
        StatusCode::CREATED,
        "{}",
        String::from_utf8_lossy(&body)
    );
    let added: ipc::RepositorySummary = ipc::decode("the repository", &body).expect("a repository");
    assert_eq!(
        added.manifest.map(|held| held.id.as_str().to_string()),
        Some(SECOND.to_string())
    );
    assert_eq!(
        planted.served(),
        [folder.clone()],
        "and the composition root is told it is served"
    );

    let (_, body) = call(&app, "GET", "/manifests", "").await;
    let listed: Vec<ManifestSummary> = ipc::decode("manifests", &body).expect("manifests");
    let ids: Vec<&str> = listed.iter().map(|one| one.id.as_str()).collect();
    assert_eq!(ids, [FIRST, SECOND]);

    let (_, body) = call(
        &app,
        "GET",
        &format!("/workflows/left_out?manifest_id={SECOND}"),
        "",
    )
    .await;
    let left_out: Vec<ipc::LeftOutWorkflow> = ipc::decode("left out", &body).expect("a list");
    assert_eq!(left_out.len(), 1, "the second repository's own list");
    let (_, body) = call(&app, "GET", "/workflows/left_out", "").await;
    let left_out: Vec<ipc::LeftOutWorkflow> = ipc::decode("left out", &body).expect("a list");
    assert!(left_out.is_empty(), "and not the first's");

    let (_, body) = call(&app, "GET", "/repositories", "").await;
    let listed: RepositoryList = ipc::decode("repositories", &body).expect("repositories");
    let roots: Vec<&str> = listed
        .repositories
        .iter()
        .map(|one| one.root.as_str())
        .collect();
    assert_eq!(
        roots,
        [home.path().to_string_lossy().as_ref(), folder.as_str()]
    );
}

/// **Refused, and said why:** a folder that is not a repository, one already
/// served, and one whose Manifest id another served repository declares.
#[tokio::test]
async fn a_folder_that_is_not_a_repository_or_is_already_served_is_refused() {
    let home = TempDir::new();
    let second = second_repository(&home);
    let folder = second.root.clone();
    let copy = folder_at(&home, "copy", Some(SetUp::of(manifest(), BTreeMap::new())));
    let first = home.path().to_string_lossy().to_string();
    let planted = Arc::new(
        Planted::nothing()
            .with(&folder, second)
            .with(&copy.root.clone(), copy.clone())
            .with(&first, folder_at(&home, "", None)),
    );
    let fleet = Arc::new(a_fleet_reading(&home, &planted));
    let app = served(&fleet);

    for nowhere in ["/nowhere/at/all", "second"] {
        let (status, body) = call(&app, "POST", "/repositories/add", &body_of(nowhere)).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{nowhere}");
        assert_eq!(code(&body), "fleet.not_a_repository");
    }
    let (status, _) = call(&app, "POST", "/repositories/add", &body_of(&folder)).await;
    assert_eq!(status, StatusCode::CREATED);
    for served_already in [folder.as_str(), copy.root.as_str()] {
        let (status, body) =
            call(&app, "POST", "/repositories/add", &body_of(served_already)).await;
        assert_eq!(status, StatusCode::CONFLICT, "{served_already}");
        assert_eq!(code(&body), "fleet.repository_served");
    }
    assert_eq!(planted.served(), [folder], "and nothing refused was served");
}

/// **Each repository's main checkout claims its own span**, so two servers
/// with no Job never share a port.
#[tokio::test]
async fn two_repositories_main_checkouts_claim_separate_spans() {
    let home = TempDir::new();
    let ports = "version: 1\nid: {id}\nports:\n  web: {}\n";
    let declaring = |root: &str, id: &str| {
        let text = ports.replace("{id}", id);
        let at = Path::new(root).join("armada.yml");
        SetUp::of(
            config::Manifest::parse(&at, &text).expect("loads"),
            BTreeMap::new(),
        )
    };
    let other = folder_at(&home, "other", None);
    let set_up = declaring(&other.root, SECOND);
    let planted = Arc::new(Planted::nothing());
    let mut fittings = fitted_with(
        &home,
        FakeWorkProduct::untouched(),
        FakeHarness::that_listens(),
    );
    fittings.starting().manifest = declaring(&home.path().to_string_lossy(), FIRST)
        .manifest()
        .clone();
    fittings.locating = Arc::clone(&planted) as Arc<dyn Locating>;
    // A range no other case probes, since a probe binds for an instant.
    fittings.port_range = fleet_support::servers::a_range_of_its_own();
    let fleet = Fleet::assembled(fittings);
    fleet
        .repositories()
        .add(Located {
            set_up: Some(set_up),
            ..other
        })
        .expect("added");

    let first = fleet.main_checkout_ports(&fleet.first()).await;
    let second = fleet.repositories().serving(SECOND).expect("served");
    let second = fleet.main_checkout_ports(&second).await;
    assert!(first.get("web").is_some() && second.get("web").is_some());
    assert_ne!(first.get("web"), second.get("web"));
    fleet.released_checkout_ports().await;
    assert!(fleet
        .store()
        .lock()
        .await
        .every_port_claim()
        .expect("read")
        .is_empty());
}

/// **A folder with no `armada.yml` is served for Scan**, lists as a repository
/// and not a Manifest, and becomes one when an `armada.yml` loads at its root.
#[tokio::test]
async fn a_folder_with_no_manifest_is_scanned_and_set_up_once_one_loads() {
    let home = TempDir::new();
    let unset = folder_at(&home, "unset-up", None);
    std::fs::create_dir_all(&unset.root).expect("a checkout");
    let package = r#"{"scripts":{"test":"vitest run"}}"#;
    std::fs::write(Path::new(&unset.root).join("package.json"), package).expect("a package");
    let root = unset.root.clone();
    let planted = Arc::new(Planted::nothing().with(&root, unset));
    let fleet = Arc::new(a_fleet_reading(&home, &planted));
    let app = served(&fleet);

    let (status, body) = call(&app, "POST", "/repositories/add", &body_of(&root)).await;
    assert_eq!(
        status,
        StatusCode::CREATED,
        "{}",
        String::from_utf8_lossy(&body)
    );
    assert!(
        planted.served().is_empty(),
        "nothing to watch until a Manifest loads"
    );
    let (_, body) = call(&app, "GET", "/manifests", "").await;
    assert_eq!(
        ipc::decode::<Vec<ManifestSummary>>("manifests", &body)
            .expect("listed")
            .len(),
        1
    );

    let (status, body) = call(
        &app,
        "GET",
        &format!("/repository/scan?repository={root}"),
        "",
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{}", String::from_utf8_lossy(&body));
    let scan: RepositoryScan = ipc::decode("a scan", &body).expect("a scan");
    assert!(scan.workspaces[0]
        .runnables
        .iter()
        .any(|one| one.name == "test"));
    let (status, body) = call(&app, "GET", "/repository/scan?repository=/not/served", "").await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(code(&body), "fleet.no_such_repository");

    let text = "version: 1\nid: 01SETUPMANIFEST\n";
    let written =
        config::Manifest::parse(&Path::new(&root).join("armada.yml"), text).expect("loads");
    planted.plant(
        &root,
        folder_at(&home, "unset-up", Some(SetUp::of(written, BTreeMap::new()))),
    );
    let repository = fleet.repositories().at(&root).expect("served");
    fleet.set_up_after_write(&repository);
    let (_, body) = call(&app, "GET", "/manifests", "").await;
    assert_eq!(
        ipc::decode::<Vec<ManifestSummary>>("manifests", &body)
            .expect("listed")
            .len(),
        2
    );
    assert_eq!(
        planted.served(),
        [root],
        "and it is watched once it has one"
    );
}

/// **A relative root is refused, in words, and nothing is served.**
#[test]
fn a_relative_root_is_refused_and_nothing_is_served() {
    let repositories = fleet::repositories::Repositories::none();
    let why = repositories
        .add(Located {
            root: String::from("repos/one"),
            records_root: String::from("/records/repos/one"),
            set_up: None,
        })
        .err()
        .expect("a relative root is refused");
    assert!(
        why.to_string().starts_with("repos/one is a relative path"),
        "{why}"
    );
    assert!(repositories.served().is_empty());
}

/// **A repository only a link names is served, once, and never listed**: the second link finds the
/// stub the first made, and `list_repositories` still holds only what a person added.
#[tokio::test]
async fn a_linked_repository_is_served_once_and_left_out_of_the_list() {
    let home = TempDir::new();
    let planted = Arc::new(Planted::nothing());
    let fleet = Arc::new(a_fleet_reading(&home, &planted));
    let app = served(&fleet);

    let (status, body) = call(&app, "POST", "/repositories/link", &link_body("Acme", "Shop")).await;
    assert_eq!(status, StatusCode::CREATED, "{}", String::from_utf8_lossy(&body));
    let linked: ipc::RepositorySummary = ipc::decode("the repository", &body).expect("a repository");
    assert_eq!(linked.root, "/linked/Acme/Shop");
    assert!(linked.implicit_id.is_some(), "a stub has no Manifest, and a Job-free read names it by this");

    let (status, body) = call(&app, "POST", "/repositories/link", &link_body("acme", "shop")).await;
    assert_eq!(status, StatusCode::CREATED);
    let again: ipc::RepositorySummary = ipc::decode("the repository", &body).expect("a repository");
    assert_eq!(again.root, linked.root, "spelled in another case, it is the same repository");
    assert_eq!(planted.linking.lock().unwrap().len(), 1, "and no second stub was made");

    let (_, body) = call(&app, "GET", "/repositories", "").await;
    let listed: RepositoryList = ipc::decode("repositories", &body).expect("repositories");
    assert!(
        listed.repositories.iter().all(|one| !one.root.starts_with("/linked")),
        "a stub nobody added is not listed: {:?}",
        listed.repositories.iter().map(|one| &one.root).collect::<Vec<_>>()
    );
}

/// **An owner or a name that is not one segment is refused**, and nothing is made.
#[tokio::test]
async fn a_link_that_is_not_an_owner_and_a_name_is_refused() {
    let home = TempDir::new();
    let planted = Arc::new(Planted::nothing());
    let fleet = Arc::new(a_fleet_reading(&home, &planted));
    let app = served(&fleet);
    for (owner, name) in [("", "shop"), ("acme", ".."), ("a/b", "shop"), ("acme", "sh op")] {
        let (status, body) = call(&app, "POST", "/repositories/link", &link_body(owner, name)).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{owner}/{name}");
        assert_eq!(code(&body), "fleet.link_refused");
    }
    assert!(planted.linking.lock().unwrap().is_empty());
}

/// **No agent review runs on a stub**, which has no clone: it is told to add the repository.
#[tokio::test]
async fn an_agent_review_on_a_linked_repository_asks_for_it_to_be_added() {
    let home = TempDir::new();
    let planted = Arc::new(Planted::nothing());
    let fleet = Arc::new(a_fleet_reading(&home, &planted));
    let app = served(&fleet);
    let (_, body) = call(&app, "POST", "/repositories/link", &link_body("acme", "shop")).await;
    let linked: ipc::RepositorySummary = ipc::decode("the repository", &body).expect("a repository");
    let id = linked.implicit_id.expect("an implicit id");

    let asked = r#"{"number":7,"kind":"tool","name":"bugs"}"#;
    let (status, body) = call(&app, "POST", &format!("/review_runs/{}", id.as_str()), asked).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{}", String::from_utf8_lossy(&body));
    assert_eq!(code(&body), "fleet.repository_not_added");
    assert!(
        String::from_utf8_lossy(&body).contains("Add acme/shop to run an agent review."),
        "{}",
        String::from_utf8_lossy(&body)
    );
}

/// **Adding the repository for real drops its stub**, found by the `origin` both carry.
#[tokio::test]
async fn adding_a_repository_replaces_the_stub_a_link_made_for_it() {
    let home = TempDir::new();
    let real = home.path().join("shop");
    adapters::start_linked_repository(&real, "acme", "shop").expect("a repository with an origin");
    let located = folder_at(&home, "shop", None);
    let folder = located.root.clone();
    let planted = Arc::new(Planted::nothing().with(&folder, located));
    let fleet = Arc::new(a_fleet_reading(&home, &planted));
    let app = served(&fleet);

    call(&app, "POST", "/repositories/link", &link_body("acme", "shop")).await;
    assert!(fleet.repositories().every().iter().any(|one| one.linked_to().is_some()));
    let (status, body) = call(&app, "POST", "/repositories/add", &body_of(&folder)).await;
    assert_eq!(status, StatusCode::CREATED, "{}", String::from_utf8_lossy(&body));
    assert!(
        fleet.repositories().every().iter().all(|one| one.linked_to().is_none()),
        "the stub went with the real one's arrival"
    );

    let (status, body) = call(&app, "POST", "/repositories/link", &link_body("acme", "shop")).await;
    assert_eq!(status, StatusCode::CREATED);
    let found: ipc::RepositorySummary = ipc::decode("the repository", &body).expect("a repository");
    assert_eq!(found.root, folder, "a link now finds the repository served, by its origin");
}
