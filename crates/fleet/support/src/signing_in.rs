//! Signing in, end to end over a scripted forge and a fake store and a real
//! machine directory: the profile a sign-in leaves, what is on disk after it,
//! and what each way of failing leaves behind. A sign-in enrols with no store, so a profile
//! joins one apart from it, with `join_store`, and those cases are here too.
//!
//! **Waits for the thread, never for time.** The poll runs on a thread of its
//! own and a test reads what it left once it has said it is done, so no case
//! sleeps for a length it tuned on a quiet machine.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use adapter_traits::{Secret, SignedInAs, StoreError};
use core_model::StoreAddress;
use ipc::{AccountFlow, Accounts, SignInOutcome};
use testkit::{FakeSignIn, FakeStore};

use fleet::profiles;
use fleet::signing_in::{Begin, Enrolling, Pacing, Refused, SigningIn};
use crate::planted::Ticking;
use fleet::test_support::tmp::TempDir;

/// A store that enrols a key the way the real one does and holds its devices
/// in memory: the device id is the folder's name, a dot and 32 hex characters. It records what
/// it was asked, and `gh` is a login's token unless it is made to refuse.
pub struct Enrolled {
    pub store: FakeStore,
    pub minted: AtomicU64,
    pub refusing: AtomicBool,
    pub gh_signed_out: AtomicBool,
    pub tokens: Mutex<Vec<String>>,
    pub machines: Mutex<Vec<String>>,
    pub logins: Mutex<Vec<String>>,
    pub enrolled_at: Mutex<Vec<String>>,
    pub deleted_at: Mutex<Vec<(String, String)>>,
}

impl Enrolled {
    pub fn new() -> Enrolled {
        Enrolled {
            store: FakeStore::new(),
            minted: AtomicU64::new(0),
            refusing: AtomicBool::new(false),
            gh_signed_out: AtomicBool::new(false),
            tokens: Mutex::new(Vec::new()),
            machines: Mutex::new(Vec::new()),
            logins: Mutex::new(Vec::new()),
            enrolled_at: Mutex::new(Vec::new()),
            deleted_at: Mutex::new(Vec::new()),
        }
    }

    /// The tokens a store was given to enrol with.
    pub fn tokens(&self) -> Vec<String> {
        self.tokens.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// The logins whose token was asked of `gh`.
    pub fn logins_asked(&self) -> Vec<String> {
        self.logins.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// The stores an enrolment was tried at.
    pub fn enrolled_at(&self) -> Vec<String> {
        self.enrolled_at.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// The stores a device was signed out of, as the store's address and the device.
    pub fn deleted_at(&self) -> Vec<(String, String)> {
        self.deleted_at.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// The token this double answers for `login`.
    pub fn token_of(login: &str) -> String {
        format!("gh-token-of-{login}")
    }
}

impl Enrolling for Enrolled {
    fn enrol(&self, url: &str, directory: &Path, token: &Secret<String>, machine: &str) -> Result<String, StoreError> {
        self.tokens.lock().unwrap_or_else(PoisonError::into_inner).push(token.expose().clone());
        self.machines.lock().unwrap_or_else(PoisonError::into_inner).push(machine.to_string());
        self.enrolled_at.lock().unwrap_or_else(PoisonError::into_inner).push(url.to_string());
        // The key is made before the store is asked, as the real client does.
        adapters::DeviceKey::open(directory).map_err(StoreError::Refused)?;
        if self.refusing.load(Ordering::SeqCst) {
            return Err(StoreError::Refused("the forge refused the token".to_string()));
        }
        let folder = directory.file_name().and_then(|name| name.to_str()).unwrap_or("0");
        let device = format!("{folder}.{:032x}", self.minted.fetch_add(1, Ordering::SeqCst) + 1);
        adapters::remember_device(directory, &device).map_err(StoreError::Refused)?;
        self.store.enrol(&device);
        Ok(device)
    }

    fn delete_device(&self, url: &str, _directory: &Path, device: &str) -> Result<(), StoreError> {
        use adapter_traits::Store;
        self.deleted_at.lock().unwrap_or_else(PoisonError::into_inner).push((url.to_string(), device.to_string()));
        self.store.delete_device(device)
    }

    fn token_for(&self, login: &str) -> Result<Secret<String>, String> {
        self.logins.lock().unwrap_or_else(PoisonError::into_inner).push(login.to_string());
        if self.gh_signed_out.load(Ordering::SeqCst) {
            return Err(format!("gh is not signed in as {login}."));
        }
        Ok(Secret::new(Enrolled::token_of(login)))
    }
}

pub struct Rig {
    pub home: TempDir,
    pub forge: Arc<FakeSignIn>,
    pub store: Arc<Enrolled>,
    pub signing: SigningIn,
}

pub fn quickly() -> Pacing {
    Pacing { floor: Duration::from_millis(1), slow_down: Duration::from_millis(1) }
}

pub fn rig(forge: FakeSignIn) -> Rig {
    let home = TempDir::new();
    let forge = Arc::new(forge);
    let store = Arc::new(Enrolled::new());
    let signing = SigningIn::new(home.path(), forge.clone(), store.clone(), Arc::new(Ticking::from_nine())).paced(quickly());
    Rig { home, forge, store, signing }
}

pub fn begin() -> Begin {
    Begin { client_id: "Iv1.abc".into() }
}

pub fn octocat() -> SignedInAs {
    SignedInAs { id: 583_231, login: "octocat".into() }
}

pub fn hubot() -> SignedInAs {
    SignedInAs { id: 9_919, login: "hubot".into() }
}

/// The sign-in once its thread has finished: the flow is idle again.
pub fn settled(signing: &SigningIn) -> Accounts {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let read = signing.accounts(&[]).expect("reads");
        if matches!(read.flow, AccountFlow::Idle { .. }) {
            return read;
        }
        assert!(Instant::now() < deadline, "the sign-in never finished: {read:?}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

pub fn ended(read: &Accounts) -> SignInOutcome {
    match &read.flow {
        AccountFlow::Idle { ended: Some(ended) } => ended.outcome,
        other => panic!("not ended: {other:?}"),
    }
}

pub fn files_under(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else { return found };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            found.extend(files_under(&path));
        } else {
            found.push(path);
        }
    }
    found
}

pub fn holds(dir: &Path, needle: &str) -> bool {
    files_under(dir)
        .iter()
        .any(|file| std::fs::read(file).is_ok_and(|bytes| bytes.windows(needle.len()).any(|window| window == needle.as_bytes())))
}

pub fn profile_dir(home: &TempDir, account: u64) -> PathBuf {
    home.path().join(profiles::DIRECTORY).join(account.to_string())
}

pub fn store_a() -> StoreAddress {
    StoreAddress::new("https://store-a.test").expect("an address")
}

pub fn store_b() -> StoreAddress {
    StoreAddress::new("https://store-b.test").expect("an address")
}

/// Where a profile keeps what it holds for `address`.
pub fn folder_of(home: &TempDir, account: u64, address: &StoreAddress) -> PathBuf {
    fleet::project_store::store_directory(&profile_dir(home, account), address)
}

pub fn read(folder: &Path, file: &str) -> String {
    std::fs::read_to_string(folder.join(file)).unwrap_or_else(|why| panic!("{} has no {file}: {why}", folder.display()))
}

/// A rig whose forge has granted `octocat`, signed in and settled.
pub fn signed_in_octocat() -> Rig {
    let rig = rig(FakeSignIn::new().grants("tok-secret-1", octocat()));
    rig.signing.start(begin(), &[]).expect("begun");
    settled(&rig.signing);
    rig
}

/// Both accounts signed in on one machine, over the one `store`. Answers the second's sign-in,
/// which reads the same list as the first's.
pub fn both_signed_in(home: &TempDir, store: &Arc<Enrolled>) -> SigningIn {
    let sign_in = |forge: FakeSignIn| {
        SigningIn::new(home.path(), Arc::new(forge), store.clone(), Arc::new(Ticking::from_nine())).paced(quickly())
    };
    let first = sign_in(FakeSignIn::new().grants("tok-a", octocat()));
    first.start(begin(), &[]).expect("begun");
    settled(&first);
    let second = sign_in(FakeSignIn::new().grants("tok-b", hubot()));
    second.start(begin(), &[]).expect("begun");
    settled(&second);
    second
}
