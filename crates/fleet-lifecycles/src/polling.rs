//! Which Jobs a source's reading is for: the live Jobs that hold a thing, and the pull requests they
//! still hold. Asking the source is Fleet's, in `crate::lifecycles::polling`.

use core_model::Lifecycle;
use store::Store;

use super::kinds::PULL_REQUEST;
use super::LifecycleBook;

impl LifecycleBook {
    /// The live Jobs in `manifest_id` that hold `lifecycle` `key`.
    pub async fn holders_of(&self, lifecycle: &str, manifest_id: &str, key: &str) -> Vec<String> {
        let store = self.ctx.store().lock().await;
        let Ok(holders) = store.live_lifecycle_holders(lifecycle) else { return Vec::new() };
        holders
            .into_iter()
            .filter(|job| {
                let here = store.session(job).ok().flatten().and_then(|one| one.manifest_id);
                here.as_deref() == Some(manifest_id)
                    && store
                        .lifecycle_instances_of(job)
                        .is_ok_and(|held| held.iter().any(|one| one.lifecycle == lifecycle && one.key == key))
            })
            .collect()
    }

    /// The pull requests live Jobs in `manifest_id` hold that no end state has taken, for the pull
    /// reading to go on asking about. **A ledger row settled says nothing of them**: the mod's own
    /// `gh pr view` or a press here settles it, and neither moves the instance. `lifecycles_of` is
    /// Fleet's `lifecycles_of_job`.
    pub async fn pulls_in_flight(&self, manifest_id: &str, lifecycles_of: &(dyn Fn(&Store, &str, &str) -> Vec<Lifecycle> + Sync)) -> Vec<u64> {
        let store = self.ctx.store().lock().await;
        let Ok(holders) = store.live_lifecycle_holders(PULL_REQUEST) else { return Vec::new() };
        holders
            .iter()
            .filter(|job| store.session(job).ok().flatten().and_then(|one| one.manifest_id).as_deref() == Some(manifest_id))
            .flat_map(|job| self.flying(&store, job, lifecycles_of))
            .filter(|one| one.lifecycle == PULL_REQUEST)
            .filter_map(|one| one.key.parse().ok())
            .collect()
    }
}
