//! A tracker mod's token, pasted in Bridge and kept in this Mac's keychain **in the item the mod's `[credential]`
//! reads**, so the mod reads it without changing how it reads. `docs/practices/protocol/projects.md`, *A tracker's token*.
//!
//! **The token crosses the wire once, inward**, and is in no answer: the list says only whether one is kept, asked
//! without reading it.

use std::sync::Arc;

use adapter_traits::{Secret, SecretVariable};
use api::{Mods, Refusal};
use ipc::{SaveTrackerToken, TrackerTokenRow, TrackerTokenSaved, TrackerTokens, TryTrackerMod, WireError};

use super::TrackerMods;
use crate::daemon::Fleet;

/// A blank token, a tracker no mod is called, a credential Fleet cannot write, or a token the keychain will not keep.
/// A 422.
pub const TOKEN_REFUSED: &str = "fleet.tracker_token_refused";

/// The keychain item a service names. Only `name` is read.
fn item(service: &str) -> SecretVariable {
    SecretVariable { repository: String::new(), environment: String::new(), name: service.to_string() }
}

impl Fleet {
    /// The tracker mods as a Manifest naming one reaches them.
    fn tracker_mods(&self) -> TrackerMods {
        TrackerMods::in_dir(self.mods_dir(), self.host().mod_switches.clone()).with_built_ins(self.host().built_in_mods.clone())
    }

    fn token_refused(&self, tracker: &str, said: String) -> Refusal {
        Refusal::Unacceptable(
            WireError::raised(TOKEN_REFUSED, said, self.run_id()).with_field("tracker", ipc::WireValue::Str(tracker.to_string())),
        )
    }

    /// The keychain service the tracker mod `tracker`'s `[credential]` reads, or why Fleet cannot write it.
    async fn service_of(&self, tracker: &str) -> Result<String, Refusal> {
        let (mods, named) = (self.tracker_mods(), tracker.to_string());
        let credential = tokio::task::spawn_blocking(move || mods.credential_of(&named))
            .await
            .map_err(|why| self.token_refused(tracker, format!("The tracker mod was not read: {why}")))?;
        match credential.as_ref().and_then(|it| it.keychain_service()) {
            Some(service) => Ok(service.to_string()),
            None => Err(self.token_refused(tracker, match credential {
                None => format!("No tracker mod called {tracker} reads a token"),
                Some(_) => format!("The tracker mod {tracker} reads its token by a command other than the keychain's, so Fleet cannot keep it"),
            })),
        }
    }

    /// `save_tracker_token`: the token into the item the mod reads, and the mod tried again with it, so a try that failed
    /// for want of it passes and the mod is used again.
    pub async fn tracker_token_saved(&self, save: SaveTrackerToken) -> Result<TrackerTokenSaved, Refusal> {
        let tracker = save.tracker.trim().to_string();
        if save.token.trim().is_empty() {
            return Err(self.token_refused(&tracker, "The token is blank".to_string()));
        }
        let service = self.service_of(&tracker).await?;
        let token = Secret::new(save.token.trim().to_string());
        let tokens = Arc::clone(self.tracker_tokens());
        let kept = tokio::task::spawn_blocking(move || tokens.keep(&item(&service), token)).await;
        match kept {
            Ok(Ok(())) => {}
            Ok(Err(why)) => return Err(self.token_refused(&tracker, why.said())),
            Err(_) => return Err(self.token_refused(&tracker, "The keychain was not written".to_string())),
        }
        // Where Fleet serves no repository to try it against, the token is kept and the try waits for one.
        let tried = self.try_tracker_mod(TryTrackerMod { name: tracker.clone(), manifest_id: None }).await.ok();
        Ok(TrackerTokenSaved { tracker, tried })
    }

    /// `list_tracker_tokens`: each tracker whose token Fleet can keep, and whether the keychain holds one.
    pub async fn tracker_tokens_listed(&self) -> Result<TrackerTokens, Refusal> {
        let (mods, tokens) = (self.tracker_mods(), Arc::clone(self.tracker_tokens()));
        let trackers = tokio::task::spawn_blocking(move || {
            let rows = mods.keychain_credentials().into_iter().map(|(tracker, credential)| {
                let kept = credential.keychain_service().is_some_and(|service| tokens.is_kept(&item(service)).unwrap_or(false));
                let needed = credential.needed();
                TrackerTokenRow { tracker, how: needed.how, url: needed.url, kept }
            });
            rows.collect()
        })
        .await
        .map_err(|why| self.mod_fault(format!("the tracker mods were not read: {why}")))?;
        Ok(TrackerTokens { trackers })
    }

    /// `remove_tracker_token`: the item the mod reads goes from the keychain, and the list is read again. One that is not
    /// kept is not an error.
    pub async fn tracker_token_removed(&self, tracker: String) -> Result<TrackerTokens, Refusal> {
        let tracker = tracker.trim().to_string();
        let service = self.service_of(&tracker).await?;
        let tokens = Arc::clone(self.tracker_tokens());
        match tokio::task::spawn_blocking(move || tokens.forget(&item(&service))).await {
            Ok(Ok(())) => {}
            Ok(Err(why)) => return Err(self.token_refused(&tracker, why.said())),
            Err(_) => return Err(self.token_refused(&tracker, "The keychain was not written".to_string())),
        }
        self.tracker_tokens_listed().await
    }
}
