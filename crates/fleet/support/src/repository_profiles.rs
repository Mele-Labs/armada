//! Which profile a repository claims as: the organisations a sign-in keeps, the
//! login its project picks, the choice that overrides it, a repository owner that
//! binds nothing, and the store each repository is claimed in.
//!
//! The sign-ins are the scripted forge and store of `signing_in`'s tests over a
//! real machine directory, so what is on disk is what is read back.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use adapter_traits::{ClaimKind, Claimant, Store};
use ipc::{Accounts, BoundHow};
use store::{MainCi, MainState};
use testkit::{FakeSignIn, FakeStore, FakeWorkProduct};

use crate::red_claim::Viewed;
use crate::signing_in::{begin, files_under, holds, quickly, settled, Enrolled};
use fleet::profiles;
use fleet::red_claim::{keys_of, owner_key_of, Reaching, Taker};
use fleet::repositories::{Located, SetUp};
use fleet::repository_profiles::{Repo, FILE};
use fleet::signing_in::{Refused, SigningIn};
use crate::daemon::fittings;
use crate::planted::Ticking;
use fleet::test_support::tmp::TempDir;

pub const OCTOCAT: u64 = 583_231;
pub const HUBOT: u64 = 9_919;

pub fn sign_in(home: &TempDir, store: &Arc<Enrolled>, forge: FakeSignIn) -> SigningIn {
    let signing = SigningIn::new(home.path(), Arc::new(forge), store.clone(), Arc::new(Ticking::from_nine())).paced(quickly());
    signing.start(begin(), &[]).expect("begun");
    settled(&signing);
    signing
}

/// Two accounts that share the organisation `shared-co`; each has one of its own.
pub fn two_profiles(home: &TempDir) -> SigningIn {
    let store = Arc::new(Enrolled::new());
    sign_in(
        home,
        &store,
        FakeSignIn::new()
            .grants("tok-a", adapter_traits::SignedInAs { id: OCTOCAT, login: "octocat".into() })
            .in_organisations("tok-a", &["mele-labs", "shared-co"]),
    );
    sign_in(
        home,
        &store,
        FakeSignIn::new()
            .grants("tok-b", adapter_traits::SignedInAs { id: HUBOT, login: "hubot".into() })
            .in_organisations("tok-b", &["acme", "shared-co"]),
    )
}

pub fn repo(slug: &str) -> Repo {
    Repo::new(&format!("/work/{}", slug.replace('/', "-")))
}

/// The account `repo` is listed under and how. **Nothing is ever unmatched** since a project picks the login.
pub fn standing(accounts: &Accounts, repo: &Repo) -> Option<(u64, BoundHow)> {
    assert!(accounts.unmatched.is_empty(), "no repository is listed as bound to none");
    accounts.profiles.iter().find_map(|profile| {
        profile.repositories.iter().find(|bound| bound.root == repo.root).map(|bound| (profile.account_id, bound.how))
    })
}

/// The account `repo` claims as where its project picked `project`.
pub fn claims(signing: &SigningIn, repo: &Repo, project: Option<u64>) -> Option<u64> {
    signing.profile_for(&repo.root, project).map(|bound| bound.account_id)
}

/// A machine that answers for two accounts' views of the store, by the profile
/// directory the call opens, and for each repository's address by its root:
/// the folder called `site` is `acme/site`, any other `mele-labs/armada`.
pub struct PerProfile {
    pub stores: BTreeMap<String, Arc<FakeStore>>,
}

impl Reaching for PerProfile {
    fn slug(&self, root: &str) -> Option<String> {
        let site = Path::new(root).file_name().is_some_and(|name| name == "site");
        Some(if site { "acme/site" } else { "mele-labs/armada" }.to_string())
    }

    fn open(&self, _url: &str, directory: &Path) -> Result<Option<Box<dyn Store + Send>>, String> {
        // `<profile>/stores/<the store's>`: the profile's folder is two up.
        let profile = directory.parent().and_then(Path::parent).and_then(Path::file_name);
        let account = profile.and_then(|name| name.to_str()).unwrap_or_default();
        Ok(self.stores.get(account).map(|view| Box::new(Viewed(Arc::clone(view))) as Box<dyn Store + Send>))
    }

    fn bucket(&self, _address: &adapters::BucketAddress) -> Result<Box<dyn adapter_traits::Bucket + Send>, adapter_traits::BucketError> {
        Err(adapter_traits::BucketError::Unsigned(String::from("this fake machine has no bucket")))
    }
}

pub const SECOND_MANIFEST: &str = "version: 1\nid: 01SECONDMANIFEST\nbase: main\nchecks:\n  test:\n    run: cargo nextest run\npolicy:\n  pull_request_owners: true\n";
pub const RED: &str = "1111111111111111111111111111111111111111";

pub struct TwoRepositories {
    pub fleet: crate::main_ci::Fixture,
    pub first: String,
    pub second: String,
    pub octocat: Arc<FakeStore>,
    pub hubot: Arc<FakeStore>,
    pub _home: TempDir,
}

/// One Fleet serving `mele-labs/armada` and `acme/site`, each switched to the registry, with a store
/// of its own for each account, in a project whose login is octocat. `acme/site` overrides it with hubot.
pub async fn two_repositories() -> TwoRepositories {
    let home = TempDir::new();
    two_profiles(&home);
    let (octocat, hubot) = (Arc::new(FakeStore::new()), Arc::new(FakeStore::new()));
    let mut fittings = fittings(&home, FakeWorkProduct::changed(&["src/log.rs"]));
    let manifest = format!("{}policy:\n  pull_request_owners: true\n", crate::main_ci::MANIFEST);
    fittings.starting().manifest = config::Manifest::parse(Path::new("armada.yml"), &manifest).expect("parses");
    let second = home.path().join("site").to_string_lossy().to_string();
    fittings.reaching = Arc::new(PerProfile {
        stores: BTreeMap::from([(OCTOCAT.to_string(), Arc::clone(&octocat)), (HUBOT.to_string(), Arc::clone(&hubot))]),
    });
    let fleet = fleet::daemon::Fleet::assembled(fittings);
    let changes = [("machine.name", "mac-a")]
        .into_iter()
        .map(|(key, value)| (key.to_string(), Some(ipc::SettingValue::Text(value.to_string()))))
        .collect();
    api::Settings::save_settings(&fleet, ipc::SaveSettings { changes }).await.expect("saved");
    let parsed = config::Manifest::parse(&Path::new(&second).join("armada.yml"), SECOND_MANIFEST).expect("parses");
    fleet
        .repositories()
        .add(Located {
            root: second.clone(),
            records_root: home.path().join("site-records").to_string_lossy().to_string(),
            set_up: Some(SetUp::of(parsed, BTreeMap::new())),
        })
        .expect("served");
    crate::red_claim::in_a_project_storing_at(&fleet, "https://store.test").await;
    api::Accounts::set_repository_profile(&fleet, ipc::SetRepositoryProfile { root: second.clone(), account_id: Some(HUBOT) })
        .await
        .expect("chosen");
    let first = crate::main_fix::root(&fleet).await;
    TwoRepositories { fleet, first, second, octocat, hubot, _home: home }
}

pub fn red_at(root: &str, fleet: &crate::main_ci::Fixture) -> MainCi {
    MainCi {
        repository: root.to_string(),
        base: "main".to_string(),
        commit: RED.to_string(),
        state: MainState::Red,
        read_at: fleet.now(),
        red_at: Some(fleet.now()),
        red_commit: Some(RED.to_string()),
        decided_commit: Some(RED.to_string()),
        newer_running: 0,
        unfinished: 0,
        failed: Vec::new(),
        merge: None,
    }
}

pub fn claim_of(store: &FakeStore, slug: &str) -> Option<Claimant> {
    let (repository, red) = keys_of(slug, RED).expect("keys");
    store.read_claim(&repository, ClaimKind::Red, &red).expect("reads")
}

pub fn owner_of(store: &FakeStore, slug: &str, number: u64) -> bool {
    let key = owner_key_of(slug, number).expect("a key");
    !store.owners(&[key]).expect("reads").is_empty()
}
