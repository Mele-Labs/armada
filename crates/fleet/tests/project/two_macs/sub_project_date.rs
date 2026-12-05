//! A sub project is kept only on the Mac that keeps its project, so **a release date set from a copy is made on that Mac**:
//! sent where it answers, refused here where it is not a date, and queued while that Mac sleeps.

use std::sync::Arc;

use api::{Features, Projects as _};
use ipc::{MacLink, SetSubProjectRelease, WriteProjectPage};
use store::KeptSubProject;

use super::{paired, project, shared, until, OneMac, Ticking};

fn release(date: Option<&str>) -> SetSubProjectRelease {
    SetSubProjectRelease { release: date.map(str::to_string) }
}

/// The date `mac` keeps for sub project `id`.
async fn dated(mac: &OneMac, id: &str) -> Option<String> {
    mac.rig.fleet.store().lock().await.sub_project(id).expect("reads").and_then(|one| one.release)
}

/// Whether `mac`'s copy of project `id` lists a page of sub project `sub`.
async fn lists_page_of(mac: &OneMac, id: &str, sub: &str) -> bool {
    let (_, projects) = mac.projects().await;
    projects.projects.iter().find(|one| one.id == id).is_some_and(|one| one.pages.iter().any(|page| page.sub_project.as_deref() == Some(sub)))
}

/// The date the copy's page list gives sub project `sub`, `None` where it lists none or the page has no date.
async fn page_date(mac: &OneMac, id: &str, sub: &str) -> Option<String> {
    let (_, projects) = mac.projects().await;
    projects.projects.iter().find(|one| one.id == id)?.pages.iter().find(|page| page.sub_project.as_deref() == Some(sub))?.release.clone()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_release_date_set_on_a_copy_is_kept_by_the_mac_that_keeps_the_project_and_a_wrong_one_is_refused_where_it_is_set() {
    let clock = Arc::new(Ticking::from_nine());
    let (home, work) = (OneMac::new("Home", "01HMAC", &clock).await, OneMac::new("Work", "01WMAC", &clock).await);
    let shop = project(&home.rig, "Shop").await;
    shared(&home.rig, &shop, true).await;
    let now = home.rig.fleet.now().as_str().to_string();
    let sub = KeptSubProject {
        id: "sub-rank".to_string(),
        project: shop.clone(),
        name: "Rank votes".to_string(),
        goal: "Votes rank takes".to_string(),
        jobs: Vec::new(),
        features: Vec::new(),
        orchestrator: Some("a-lead".to_string()),
        started_at: now,
        not_yet_at: None,
        ended_at: None,
        release: None,
    };
    home.rig.fleet.store().lock().await.put_sub_project(&sub).expect("kept");
    let page: WriteProjectPage = ipc::decode("a page", br#"{"document":{"title":"Page","kind":"notes","blocks":[{"id":"a","type":"prose","text":"Goal."}]}}"#).expect("a page");
    home.rig.fleet.write_project_page(None, shop.clone(), "sub-rank".to_string(), page).await.expect("its page");
    paired(&home, &work).await;
    until("the copy lists the sub project's page", || async { lists_page_of(&work, &shop, "sub-rank").await }).await;

    let answered = Arc::clone(&work.rig.fleet).set_sub_project_release("sub-rank".to_string(), release(Some("2026-12-24"))).await.expect("sent to Home");
    assert!(answered.sub_projects.is_empty(), "this Mac keeps none: Home's list is Home's");
    assert_eq!(dated(&home, "sub-rank").await.as_deref(), Some("2026-12-24"), "Home keeps the date");
    assert_eq!(dated(&work, "sub-rank").await, None, "and Work keeps no sub project");
    until("the copy's page list shows the date it set", || async { page_date(&work, &shop, "sub-rank").await.as_deref() == Some("2026-12-24") }).await;

    let wrong = Arc::clone(&work.rig.fleet).set_sub_project_release("sub-rank".to_string(), release(Some("2026-02-30"))).await.expect_err("not a date");
    assert_eq!(wrong.error().code, "fleet.release_not_a_date");
    assert_eq!(dated(&home, "sub-rank").await.as_deref(), Some("2026-12-24"), "nothing was sent");

    // Asleep, the date waits on Work and is made on Home when it speaks.
    let mut home = home;
    let home_id = home.id.clone();
    home.stop().await;
    until("Home shows asleep on Work", || async { matches!(work.mac(&home_id).await.and_then(|mac| mac.link), Some(MacLink::Asleep { .. })) }).await;
    Arc::clone(&work.rig.fleet).set_sub_project_release("sub-rank".to_string(), release(None)).await.expect("queued");
    assert_eq!(dated(&home, "sub-rank").await.as_deref(), Some("2026-12-24"), "Home has not heard it yet");
    home.restart();
    until("the date is cleared on Home", || async { dated(&home, "sub-rank").await.is_none() }).await;
    until("and off the copy's page list", || async { page_date(&work, &shop, "sub-rank").await.is_none() && lists_page_of(&work, &shop, "sub-rank").await }).await;
}
