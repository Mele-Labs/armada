//! A project's features are code in the repositories it holds: **Fleet seeds by itself only a project that is Armada's
//! alone, refuses a feature that is another repository's code, carries a merged project's catalog to the kept one, and
//! puts a catalog kept under the wrong project right once.** `docs/concepts/feature-catalog.md`, *Whose features they are*.

use api::{Features, Projects, Refusal};
use ipc::{AreaSeed, FeatureSeed, ManifestId, NewProject, Project, ProjectMember, UpsertFeatures};

use fleet::feature_library::Seed;
use fleet_support::feature_library::feature;
use fleet_support::projects::a_second_repository;
use fleet_support::session_host::{rig, Rig};

/// The id an Armada project had before a merge took it away, its catalog still under it.
const GONE: &str = "p-armada-before";

/// Armada's repository holds what the seed's marker names, and Storefront's, `sample-web`, holds `web/checkout`.
fn two_repositories(rig: &Rig) -> ManifestId {
    for path in Seed::armada().expect("reads").marker {
        std::fs::create_dir_all(std::path::Path::new(&rig.root).join(path)).expect("made");
    }
    let sample_web = a_second_repository(&rig.fleet, &rig._home);
    std::fs::create_dir_all(rig._home.path().join("second").join("web/checkout")).expect("made");
    sample_web
}

async fn a_project_of(rig: &Rig, name: &str, members: &[&ManifestId]) -> String {
    let members = Some(members.iter().map(|one| ProjectMember { manifest_id: (*one).clone(), folder: None }).collect());
    let added = rig.fleet.add_project(NewProject { name: name.to_string(), members, place: None, values: None }).await.expect("added");
    added.projects.iter().find(|one| one.name == name).expect("the project").id.clone()
}

/// A feature kept straight into the store under `project`, as a catalog from before the guard was.
async fn planted(rig: &Rig, project: &str, area: &str, slug: &str, paths: &[&str]) {
    let mut store = rig.fleet.store().lock().await;
    store.put_feature_area(&store::KeptArea { project: project.into(), slug: area.into(), title: area.into(), position: 0 }).expect("kept");
    let kept = store::KeptFeature { id: format!("{project}-{slug}"), project: project.into(), area: area.into(), ..feature("", slug, paths) };
    store.put_feature(&kept).expect("kept");
}

async fn slugs(rig: &Rig, project: &str) -> Vec<String> {
    let mut slugs: Vec<String> = rig.fleet.store().lock().await.features_in(project).expect("read").into_iter().map(|one| one.slug).collect();
    slugs.sort();
    slugs
}

async fn areas(rig: &Rig, project: &str) -> Vec<String> {
    rig.fleet.store().lock().await.feature_areas(project).expect("read").into_iter().map(|one| one.slug).collect()
}

fn code(refused: Refusal) -> (u16, String) {
    (refused.status(), refused.error().code.clone())
}

/// The cause: a project a Job's repository was joined to held Armada's repository beside its own, and Fleet's tick
/// seeded Armada's catalog and glossary into it.
#[tokio::test]
async fn fleet_seeds_no_project_that_holds_armadas_repository_beside_another() {
    let rig = rig();
    let sample_web = two_repositories(&rig);
    let storefront = a_project_of(&rig, "Storefront", &[&sample_web, &rig.manifest]).await;

    rig.fleet.projects_seeded().await;
    rig.fleet.glossaries_seeded().await;

    assert!(!rig.fleet.store().lock().await.project_has_features(&storefront).unwrap(), "Storefront is not Armada's");
    assert!(!rig.fleet.store().lock().await.glossary_seeded(&storefront).unwrap(), "nor is Armada's glossary its");
}

#[tokio::test]
async fn a_feature_that_is_another_repositorys_code_is_refused_and_nothing_is_kept() {
    let rig = rig();
    let sample_web = two_repositories(&rig);
    let armada = a_project_of(&rig, "Armada", &[&rig.manifest]).await;
    let one = |slug: &str, paths: &[&str], manifest_id: Option<&ManifestId>| FeatureSeed {
        slug: slug.to_string(),
        area: "shop".to_string(),
        title: slug.to_string(),
        summary: "One line.".to_string(),
        state: None,
        paths: paths.iter().map(|one| one.to_string()).collect(),
        entry_points: Vec::new(),
        manifest_id: manifest_id.map(|one| one.as_str().to_string()),
    };
    let upsert = |features: Vec<FeatureSeed>| UpsertFeatures {
        project: armada.clone(),
        areas: vec![AreaSeed { slug: "shop".into(), title: "Shop".into() }],
        features,
    };

    let refused = rig.fleet.upsert_features(None, upsert(vec![one("checkout", &["web/checkout"], None)])).await.expect_err("Storefront's code");
    assert_eq!(code(refused), (422, "fleet.feature_not_a_member".to_string()));
    let refused = rig.fleet.upsert_features(None, upsert(vec![one("cart", &[], Some(&sample_web))])).await.expect_err("names Storefront's repository");
    assert_eq!(code(refused), (422, "fleet.feature_not_a_member".to_string()));
    let refused = rig
        .fleet
        .upsert_features(None, upsert(vec![one("dispatch", &["crates/fleet"], None), one("checkout", &["web/checkout"], None)]))
        .await
        .expect_err("one of the call is Storefront's code");
    assert!(refused.error().message.contains("checkout"), "names the feature: {}", refused.error().message);
    assert!(slugs(&rig, &armada).await.is_empty() && areas(&rig, &armada).await.is_empty(), "nothing of a refused call was kept");

    rig.fleet
        .upsert_features(None, upsert(vec![one("dispatch", &["crates/fleet"], None), one("later", &["not/yet"], None)]))
        .await
        .expect("Armada's own code, and a path no checkout holds yet, are kept");
    assert_eq!(slugs(&rig, &armada).await, ["dispatch", "later"]);
}

/// The cause: the library read each repository whole, so a project that picks two folders of a monorepo listed, paged
/// and filed features from all of it.
#[tokio::test]
async fn a_project_that_picks_a_folder_lists_reads_and_keeps_only_features_with_code_in_it() {
    let rig = rig();
    for folder in ["crates/fleet/src", "apps/bridge"] {
        std::fs::create_dir_all(std::path::Path::new(&rig.root).join(folder)).expect("made");
    }
    let member = ProjectMember { manifest_id: rig.manifest.clone(), folder: Some("crates/fleet".to_string()) };
    let added = rig.fleet.add_project(NewProject { name: "Fleet part".into(), members: Some(vec![member]), place: None, values: None }).await.expect("added");
    let project = added.projects.iter().find(|one| one.name == "Fleet part").expect("the project").id.clone();
    planted(&rig, &project, "core", "dispatch", &["crates/fleet/src"]).await;
    planted(&rig, &project, "core", "crates", &["crates"]).await;
    planted(&rig, &project, "core", "bridge", &["apps/bridge"]).await;

    let listed = rig.fleet.list_features(None, Some(project.clone())).await.expect("listed");
    let mut slugs: Vec<String> = listed.areas.iter().flat_map(|area| area.features.iter().map(|one| one.slug.clone())).collect();
    slugs.sort();
    assert_eq!(slugs, ["crates", "dispatch"], "a feature that holds the folder stays, one outside it is not listed");
    rig.fleet.get_feature_page(None, Some(project.clone()), "dispatch".into(), None, false).await.expect("inside the folder");
    rig.fleet.get_feature_page(None, Some(project.clone()), "bridge".into(), None, false).await.expect_err("outside the folder");
    rig.fleet.get_feature_brief(None, Some(project.clone()), "bridge".into()).await.expect_err("outside the folder");
    let of_path = rig.fleet.get_features_of_path(None, Some(project.clone()), None, "apps/bridge/main.ts".into()).await.expect("read");
    assert!(of_path.features.is_empty(), "no feature outside the folder owns a path: {:?}", of_path.features);

    let upsert = UpsertFeatures {
        project: project.clone(),
        areas: vec![AreaSeed { slug: "core".into(), title: "Core".into() }],
        features: vec![FeatureSeed {
            slug: "pocket".into(),
            area: "core".into(),
            title: "Pocket".into(),
            summary: "One line.".into(),
            state: None,
            paths: vec!["apps/bridge".into()],
            entry_points: Vec::new(),
            manifest_id: None,
        }],
    };
    let refused = rig.fleet.upsert_features(None, upsert).await.expect_err("code outside the folder");
    assert_eq!(code(refused), (422, "fleet.feature_not_a_member".to_string()));
}

#[tokio::test]
async fn a_merge_carries_the_gone_projects_catalog_to_the_kept_one() {
    let rig = rig();
    two_repositories(&rig);
    let armada = a_project_of(&rig, "Armada", &[&rig.manifest]).await;
    planted(&rig, GONE, "fleet", "dispatch", &["crates/fleet"]).await;

    let gone = Project { id: GONE.to_string(), name: "Armada".to_string(), ..Project::default() };
    rig.fleet.absorb_run(&armada, gone, &[]).await.expect("merged");

    assert_eq!(slugs(&rig, &armada).await, ["dispatch"]);
    assert_eq!(areas(&rig, &armada).await, ["fleet"]);
    assert!(slugs(&rig, GONE).await.is_empty(), "nothing is left under the gone id");
}

#[tokio::test]
async fn the_repair_moves_an_orphaned_catalog_onto_armada_and_takes_the_stray_out_of_storefront() {
    let rig = rig();
    let sample_web = two_repositories(&rig);
    let armada = a_project_of(&rig, "Armada", &[&rig.manifest]).await;
    let storefront = a_project_of(&rig, "Storefront", &[&sample_web]).await;
    planted(&rig, GONE, "fleet", "dispatch", &["crates/fleet"]).await;
    planted(&rig, GONE, "fleet", "notices", &["crates/fleet/src"]).await;
    // Storefront's own, one with code and one with none, and a copy of Armada's that is not its code.
    planted(&rig, &storefront, "shop", "checkout", &["web/checkout"]).await;
    planted(&rig, &storefront, "shop", "returns", &[]).await;
    // Its own too: one path is gone from its code and the other is a folder Armada's repository also has.
    planted(&rig, &storefront, "shop", "pages", &["crates/fleet", "web/moved-away"]).await;
    planted(&rig, &storefront, "fleet", "dispatch", &["crates/fleet"]).await;

    assert!(rig.fleet.catalog_repaired().await, "settled");

    assert_eq!(slugs(&rig, &armada).await, ["dispatch", "notices"], "the orphaned catalog is Armada's again");
    assert_eq!(areas(&rig, &armada).await, ["fleet"]);
    assert!(slugs(&rig, GONE).await.is_empty() && areas(&rig, GONE).await.is_empty(), "nothing is left under the gone id");
    assert_eq!(slugs(&rig, &storefront).await, ["checkout", "pages", "returns"], "Storefront keeps its own, a stale path and all");
    assert_eq!(areas(&rig, &storefront).await, ["shop"], "the area the stray left empty went with it");

    // Once per store: a catalog planted after it stays where it was put.
    planted(&rig, &storefront, "fleet", "dispatch", &["crates/fleet"]).await;
    assert!(rig.fleet.catalog_repaired().await);
    assert_eq!(slugs(&rig, &storefront).await, ["checkout", "dispatch", "pages", "returns"]);
    assert_eq!(slugs(&rig, &armada).await, ["dispatch", "notices"]);
}
