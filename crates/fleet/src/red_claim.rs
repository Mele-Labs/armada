//! A red main claimed in the central store, so a Fleet on another machine
//! knows it is held. `git show ecfffb2c1ebd:docs/capabilities/merge-line.md`, *Fixing a red across
//! machines*.
//!
//! **Every call is a blocking round trip**, so it is built, made and dropped on
//! one blocking thread ([`Fleet::at_the_store`]). Where the repository's switch
//! is off, it claims as no login or as one the machine is signed out of, or no
//! project holding it names a store, the call is never made:
//! [`Fleet::at_the_store`] answers `Ok(None)` and the take goes on locally as it
//! did before the store.
//!
//! **The store sees two hashes.** The repository's `owner/name` and the commit
//! main went red at, each as a sha256 in hex, so a name never leaves the
//! machine; the claim is of kind `red`. A pull request's owner row is under one:
//! `owner/name#number` ([`owner_key_of`]). **Who holds it is readable**: the
//! repository's login, this machine's name and the Session's title.
//!
//! **The holder is shared with the owner registry**, `crate::pull_registry`:
//! one gate (the switch, its project's store, and the login it claims as), one
//! blocking thread, one place a name becomes a hash. **The profile is the
//! repository's override, else its project's login** (`SigningIn::profile_for`),
//! never one the machine acts as.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use adapter_traits::{
    Bucket, BucketError, ClaimKey, ClaimKind, Claimant, Claimed, Holder, HolderKind, OwnerKey, RepositoryKey, Store,
    StoreError,
};
use config::settings as keys;
use sha2::{Digest, Sha256};
use store::MainCi;

use crate::daemon::Fleet;
use crate::main_fix::MainNotFixable;
use crate::project_store::StoreCalled;
use crate::signing_in::this_machine;

/// How long a call to the store may take. A take waits on it, so it is short.
pub const STORE_TIMEOUT: Duration = Duration::from_secs(5);

/// What the store call needs of the machine: a seam so a test can answer for
/// both, as [`Enrolling`](crate::signing_in::Enrolling) is for sign-in.
pub trait Reaching: Send + Sync {
    /// The repository at `root` as `owner/name` on its forge, or `None` where it
    /// has no remote. Reads the checkout, so off the async workers.
    fn slug(&self, root: &str) -> Option<String>;

    /// The store as the profile in `directory` is enrolled with it, or `None`
    /// where that profile never enrolled.
    fn open(&self, url: &str, directory: &Path) -> Result<Option<Box<dyn Store + Send>>, String>;

    /// The bucket at `address`, signed in with the person's own cloud credentials. Makes a
    /// request for one provider's token, so off the async workers.
    fn bucket(&self, address: &adapters::BucketAddress) -> Result<Box<dyn Bucket + Send>, BucketError>;
}

/// The store over HTTP and the remote the checkout has.
pub struct OverTheWire {
    timeout: Duration,
}

impl OverTheWire {
    pub fn within(timeout: Duration) -> OverTheWire {
        OverTheWire { timeout }
    }
}

impl Reaching for OverTheWire {
    fn slug(&self, root: &str) -> Option<String> {
        adapters::remote_of(Path::new(root)).map(|address| address.slug())
    }

    fn open(&self, url: &str, directory: &Path) -> Result<Option<Box<dyn Store + Send>>, String> {
        let opened = adapters::HttpStore::open(url, directory, self.timeout)?;
        Ok(opened.map(|store| Box::new(store) as Box<dyn Store + Send>))
    }

    fn bucket(&self, address: &adapters::BucketAddress) -> Result<Box<dyn Bucket + Send>, BucketError> {
        let opened = adapters::ObjectBucket::open(address, self.timeout)?;
        Ok(Box::new(opened))
    }
}

fn sha256_hex(text: &str) -> String {
    Sha256::digest(text.as_bytes()).iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The two keys a claim is under: both hashes, 64 hex characters.
pub fn keys_of(slug: &str, red_commit: &str) -> Option<(RepositoryKey, ClaimKey)> {
    Some((RepositoryKey::from_hash(&sha256_hex(slug))?, ClaimKey::from_hash(&sha256_hex(red_commit))?))
}

/// The key a repository's runs are under in the store: the same hash its claims are, in a table of
/// their own.
pub fn repository_key_of(slug: &str) -> Option<RepositoryKey> {
    RepositoryKey::from_hash(&sha256_hex(slug))
}

/// The key a pull request's owner row is under: the sha256 in hex of
/// `owner/name#number`, with the name as [`Reaching::slug`] gives it (lowercase,
/// the same on every machine). 64 hex characters, and the store sees nothing else.
pub fn owner_key_of(slug: &str, number: u64) -> Option<OwnerKey> {
    OwnerKey::from_hash(&sha256_hex(&format!("{slug}#{number}")))
}

/// Who takes a red: a Session that said so.
#[derive(Clone, Debug)]
pub enum Taker {
    Session(String),
}

impl Taker {
    pub fn parts(&self) -> (HolderKind, &str) {
        match self {
            Taker::Session(id) => (HolderKind::Session, id),
        }
    }
}

/// What a call made at the store has to hand: the store, this red's keys,
/// this machine's name and the login the repository is bound to.
pub struct Reach {
    pub store: Box<dyn Store + Send>,
    pub repository: RepositoryKey,
    pub red: ClaimKey,
    pub machine: String,
    pub login: String,
}

/// What a call that is not about a red has to hand: the store, the repository's
/// name as the forge spells it, this machine's name, and the login of the
/// profile the repository is bound to.
pub struct Opened {
    pub store: Box<dyn Store + Send>,
    pub slug: String,
    pub machine: String,
    pub login: String,
}

/// How long this Fleet's agents stay signed out before a red it holds is given back: long enough for a
/// sign-in he is making, short of a red that stands all evening.
pub const GIVEN_BACK_SIGNED_OUT: i64 = 10 * 60;

impl Fleet {
    /// Run `work` against the store for `root`'s red at `red_commit`. `Ok(None)`
    /// is **no store applies** and nothing was asked; an `Err` is a store that
    /// would not answer. **Naming a store in the project is the switch**, as for a
    /// Job's own claims: a red's fix always starts, so two Macs that skipped the
    /// claim would both fix it.
    async fn at_the_store<T: Send + 'static>(
        &self,
        root: &str,
        red_commit: &str,
        work: impl FnOnce(&Reach) -> Result<T, StoreError> + Send + 'static,
    ) -> Result<Option<T>, StoreError> {
        let red_commit = red_commit.to_string();
        self.at_the_store_switched(root, true, move |opened| {
            let Opened { store, slug, machine, login } = opened;
            let Some((repository, red)) = keys_of(&slug, &red_commit) else { return Ok(None) };
            work(&Reach { store, repository, red, machine, login }).map(Some)
        })
        .await
        .map(Option::flatten)
    }

    /// Run `work` against the store for `root`. **The gate every call passes**:
    /// the repository's switch is on, a project holding it names a store
    /// ([`Fleet::store_of_root`]) and the repository claims as a profile this
    /// machine is signed in to and enrolled with that store; otherwise `Ok(None)`
    /// and nothing was asked. **The store is opened as that profile**, so each
    /// repository claims in its own account's view.
    pub async fn at_the_store_of<T: Send + 'static>(
        &self,
        root: &str,
        work: impl FnOnce(Opened) -> Result<T, StoreError> + Send + 'static,
    ) -> Result<Option<T>, StoreError> {
        self.at_the_store_switched(root, self.registers_owners(root), work).await
    }

    /// [`Self::at_the_store_of`] with the repository's switch given. **A repository's runs pass
    /// `true`**: the place a person chose is the switch, and the Manifest's pull request owners
    /// are a different thing.
    pub async fn at_the_store_switched<T: Send + 'static>(
        &self,
        root: &str,
        switched_on: bool,
        work: impl FnOnce(Opened) -> Result<T, StoreError> + Send + 'static,
    ) -> Result<Option<T>, StoreError> {
        if !switched_on {
            return Ok(None);
        }
        let Some(StoreCalled { address, login: project_login, from_copy }) = self.store_of_root(root).await else { return Ok(None) };
        // A copy's store is joined by no one here, so the first call enrols this Mac as the login the copy carries.
        if from_copy {
            if let Err(refused) = self.copy_store_joined(vec![root.to_string()], &address, project_login).await {
                return Err(StoreError::Refused(refused.error().message.clone()));
            }
        }
        let configured: String = self.machine_settings().now().get(keys::MACHINE_NAME);
        let reaching = Arc::clone(self.reaching());
        let signing = self.signing_in().clone();
        let root = root.to_string();
        tokio::task::spawn_blocking(move || {
            let Some(slug) = reaching.slug(&root) else { return Ok(None) };
            let Some(bound) = signing.profile_for(&root, project_login) else { return Ok(None) };
            let directory = crate::project_store::store_directory(&bound.directory, &address);
            let Some(store) = reaching.open(address.as_str(), &directory).map_err(StoreError::Refused)? else {
                return Ok(None);
            };
            work(Opened { store, slug, machine: this_machine(&configured), login: bound.login }).map(Some)
        })
        .await
        .unwrap_or_else(|why| Err(StoreError::Refused(format!("the call to the store was abandoned: {why}"))))
    }

    /// Whether the Manifest of the repository at `root` turns the registry on.
    pub fn registers_owners(&self, root: &str) -> bool {
        self.repositories()
            .served()
            .into_iter()
            .find(|served| served.root() == root)
            .is_some_and(|served| served.manifest().pull_request_owners())
    }

    pub fn unix_seconds(&self) -> i64 {
        self.now().epoch_millis().map_or(0, |millis| millis / 1000)
    }

    /// Whether this Fleet's agents have been signed out for [`GIVEN_BACK_SIGNED_OUT`] seconds, so no Job
    /// here can act on a red.
    fn signed_out_too_long(&self) -> bool {
        let Some(since) = self.agent_sign_in().now().signed_out_since else {
            return false;
        };
        since.to_domain().epoch_millis().is_some_and(|millis| self.unix_seconds() - millis / 1000 >= GIVEN_BACK_SIGNED_OUT)
    }

    /// Whether `holder` is this machine's own row for a take that is over: its
    /// Session has ended or is unknown here, or [`Self::signed_out_too_long`].
    /// **The store cannot see it**: this Fleet still renews the claim, so it
    /// gives the red back itself for another Mac's sweep (armada-ajzo).
    async fn is_ours_and_over(&self, holder: &Holder, machine: &str) -> bool {
        if holder.machine != machine {
            return false;
        }
        if self.signed_out_too_long() {
            return true;
        }
        let store = self.store().lock().await;
        match holder.kind {
            HolderKind::Session => store.session(&holder.id).ok().flatten().map_or(true, |found| found.ended_at.is_some()),
        }
    }

    fn red_held_by(&self, holder: Holder) -> MainNotFixable {
        let held_for = (self.unix_seconds() - holder.since).max(0);
        MainNotFixable::TakenElsewhere { holder, held_for }
    }

    /// Whether this red is free to take, before anything is made for it. **A
    /// read, not the claim**: it spares a Session started for a red that is held
    /// the work of being stopped again. The claim itself is [`Self::claim_red`].
    pub async fn red_is_free(&self, main: &MainCi, take_over: bool) -> Result<(), MainNotFixable> {
        if take_over {
            return Ok(());
        }
        let read = self
            .at_the_store(&main.repository, main.red_commit(), |reach| {
                Ok((reach.store.read_claim(&reach.repository, ClaimKind::Red, &reach.red)?.map(|held| held.holder), reach.machine.clone()))
            })
            .await;
        match read {
            Err(why) => Err(MainNotFixable::ClaimNotMade(why.said())),
            Ok(Some((Some(holder), machine))) if !self.is_ours_and_over(&holder, &machine).await => Err(self.red_held_by(holder)),
            Ok(_) => Ok(()),
        }
    }

    /// Claim the red for `by`. **Before the Job is released or the work sent
    /// back**, and refused when the store holds it for someone else, cannot be
    /// reached or says no. `Ok(false)` is no store applying: nothing was written.
    /// `take_over` replaces whoever holds it.
    pub async fn claim_red(&self, main: &MainCi, by: &Taker, take_over: bool) -> Result<bool, MainNotFixable> {
        let since = self.unix_seconds();
        let (kind, id) = by.parts();
        let id = id.to_string();
        let title = self.store().lock().await.session(&id).ok().flatten().and_then(|session| session.title).unwrap_or_default();
        let claimed = |replacing: bool| {
            let (id, title) = (id.clone(), title.clone());
            self.at_the_store(&main.repository, main.red_commit(), move |reach| {
                let holder = Holder::new(kind, &id, &reach.machine, since)
                    .ok_or_else(|| StoreError::Refused("the holder's id could not be written to the store".to_string()))?;
                let claimant = Claimant::new(holder, &reach.login, &title);
                let won = match replacing {
                    true => reach.store.replace_claim(&reach.repository, ClaimKind::Red, &reach.red, &claimant)?,
                    false => reach.store.claim(&reach.repository, ClaimKind::Red, &reach.red, &claimant)?,
                };
                Ok((won, reach.machine.clone()))
            })
        };
        match claimed(take_over).await {
            Err(why) => Err(MainNotFixable::ClaimNotMade(why.said())),
            Ok(None) => Ok(false),
            Ok(Some((Claimed::Won, _))) => Ok(true),
            Ok(Some((Claimed::Held(Claimant { holder, .. }), machine))) => {
                // Asking again for what it already holds is the same take, not a refusal.
                if holder.kind == kind && holder.id == id && holder.machine == machine {
                    return Ok(true);
                }
                // This machine's own row for a take that ended is replaced, not refused.
                if !self.is_ours_and_over(&holder, &machine).await {
                    return Err(self.red_held_by(holder));
                }
                match claimed(true).await {
                    Ok(Some((Claimed::Won, _))) => Ok(true),
                    Ok(Some((Claimed::Held(held), _))) => Err(self.red_held_by(held.holder)),
                    Ok(None) => Ok(false),
                    Err(why) => Err(MainNotFixable::ClaimNotMade(why.said())),
                }
            }
        }
    }

    /// Give back this machine's claim on the red, for a take that could not go on.
    pub async fn release_red(&self, main: &MainCi) {
        let _ = self
            .at_the_store(&main.repository, main.red_commit(), |reach| reach.store.release_claim(&reach.repository, ClaimKind::Red, &reach.red))
            .await;
    }

    /// Read the claim on `root`'s red for the hub, and give back this machine's
    /// own once its take is over. **Rides the reading that finds the red**
    /// (`notice_main`), so a remote claim is seen as late as the rotation
    /// reaches its repository. A store that cannot be read leaves no field.
    pub async fn noticed_elsewhere(&self, root: &str) {
        let main = self.store().lock().await.main_ci(root).ok().flatten();
        let Some(main) = main.filter(|main| main.red_at.is_some()) else {
            self.sweeping().lock().await.elsewhere.remove(root);
            return;
        };
        let read = self
            .at_the_store(root, main.red_commit(), |reach| {
                Ok((reach.store.read_claim(&reach.repository, ClaimKind::Red, &reach.red)?.map(|held| held.holder), reach.machine.clone()))
            })
            .await;
        let elsewhere = match read {
            Ok(Some((Some(holder), machine))) if holder.machine != machine => Some(holder),
            Ok(Some((Some(holder), machine))) => {
                if self.is_ours_and_over(&holder, &machine).await {
                    let _ = self
                        .at_the_store(root, main.red_commit(), |reach| reach.store.release_claim(&reach.repository, ClaimKind::Red, &reach.red))
                        .await;
                }
                None
            }
            _ => None,
        };
        let mut sweep = self.sweeping().lock().await;
        match elsewhere {
            Some(holder) => sweep.elsewhere.insert(root.to_string(), holder),
            None => sweep.elsewhere.remove(root),
        };
    }

    /// Main is green: delete every red claim under the repository, its own or not,
    /// so one left by a machine that is asleep ends too. Its other claims stand.
    pub async fn cleared_elsewhere(&self, main: &MainCi) {
        let _ = self
            .at_the_store(&main.repository, main.red_commit(), |reach| reach.store.clear_kind(&reach.repository, ClaimKind::Red))
            .await;
        self.sweeping().lock().await.elsewhere.remove(&main.repository);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_and_a_commit_are_each_a_sha256_in_hex() {
        let (repository, red) = keys_of("mele-labs/armada", "0123abc").expect("keys");
        assert_eq!(repository.as_str(), "b0e2b94c91eef1f1bb6564cbd69c2a16774dca9ac90ffbadc692c96041369b7b");
        assert_eq!(red.as_str(), "d22ec3d900a8a525d81d390fe519c894a3890b5578ab2f2a975239f247cad0bf");
        assert_ne!(red.as_str(), repository.as_str());
        assert_eq!(sha256_hex("abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }

    #[test]
    fn a_pull_requests_key_is_the_sha256_of_its_name_and_number() {
        let key = owner_key_of("mele-labs/armada", 2300).expect("a key");
        assert_eq!(key.as_str(), "1fcae723f112b7f7cb256b89d3fe0843466cf2a39e94025653d9be65929afcdb");
        assert_eq!(key.as_str().len(), 64);
        assert_ne!(owner_key_of("mele-labs/armada", 2301).expect("a key"), key);
    }
}
