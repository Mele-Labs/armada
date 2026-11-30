//! Starting a repair for a Job, and what its end does to the Job.
//!
//! **Fleet reads the end, the agent does not announce it**: the first line of the last message, or the
//! limit, or the Job moving on. A repair that put things right wakes the Job once, in Fleet's own words;
//! one that did not leaves a note and, for a Job that is dead, the row amber as it was.

use std::sync::Arc;

use adapter_traits::{slot_path, AgentHarness, Delivery, SlotLeased, SlotPool, Vcs, WorkProduct, WorktreeSpec};
use api::Refusal;

use super::hosting::Running;
use super::{brief, verdict_of, RepairBreak, Verdict, NOT_REPAIRED, REPAIRED, STARTED};
use crate::daemon::Fleet;

/// A repair already running for the Job, or one is not allowed to start.
const REPAIR_RUNNING: &str = "fleet.repair_running";
/// The Job holds no checkout to repair in, or a slot for one could not be had.
const REPAIR_NO_CHECKOUT: &str = "fleet.repair_no_checkout";
/// Fleet is unhealthy, so a repair would fail the way the Job did.
pub(crate) const REPAIR_UNHEALTHY: &str = "fleet.repair_unhealthy";

/// A slot leased for a repair, given back when it ends. **A repair never runs in the repository's own
/// checkout**, which is the main checkout and is never written: it has a slot of its own. `cut` is
/// the spec of a branch cut for it, which goes with it, and `None` for a pull request's own branch.
struct Leased {
    pool: SlotPool,
    slot: u32,
    cut: Option<WorktreeSpec>,
}

/// What a slot is leased on for a repair.
enum Lease {
    /// A branch that exists, at its tip.
    Existing(String),
    /// A branch cut for the repair.
    Cut(WorktreeSpec),
}

/// The name a repair's own branch is cut under: the end of its id, which is the part that differs.
fn cut_name(repair: &str) -> String {
    format!("repair-{}", &repair[repair.len().saturating_sub(8)..])
}

/// A slot given back by the pool's rules, or kept for what the repair left in it. **Released first**,
/// which refuses where something would be lost, and parked then, which commits what is there to its
/// branch. A branch cut for the repair goes only with a slot that was released clean.
fn slot_returned<V: Vcs>(vcs: &V, pool: &SlotPool, slot: u32, repair: &str, cut: Option<&WorktreeSpec>) -> bool {
    if vcs.release_slot(pool, slot, repair).is_ok() {
        if let Some(spec) = cut {
            let _ = vcs.delete_repair_branch(spec);
        }
        return true;
    }
    vcs.park_hosted_slot(pool, slot, repair).is_ok()
}

/// Everything a started repair is run with.
struct Prepared {
    repair: String,
    job: String,
    broke: RepairBreak,
    directory: String,
    told: String,
    leased: Option<Leased>,
}

impl<H, V, W> Fleet<H, V, W>
where
    H: AgentHarness + Send + Sync + 'static,
    H::Error: std::error::Error + Send + Sync + 'static,
    V: Vcs + Delivery + Send + Sync + 'static,
    V::Error: std::error::Error + Send + Sync + 'static,
    V::CommitError: std::error::Error + Send + Sync + 'static,
    W: WorkProduct + Send + Sync + 'static,
    W::Error: std::error::Error + Send + Sync + 'static,
{
    /// Start a repair for `job`, hidden: no session row, no entry in the Jobs list, no start card.
    /// **The one call every trigger makes.** It refuses while Fleet is unhealthy and while a repair is
    /// already running for the Job, picks the checkout the break asks for, writes the start note and
    /// starts the host. `saw` is what Fleet saw, each as a label and a value, told to the repair last.
    pub(crate) async fn repair_started(
        self: &Arc<Self>,
        job: &str,
        broke: RepairBreak,
        saw: Vec<(String, String)>,
    ) -> Result<(), Refusal> {
        let repair = self.mint().ulid().as_str().to_lowercase();
        let Some(running) = self.repairs().listed(job, &repair, broke.words(), self.now().as_str().to_string()) else {
            return Err(self.hosted_refusal(REPAIR_RUNNING, &format!("a repair is already running for job {job}")));
        };
        match self.repair_prepared(job, &repair, broke, &saw).await {
            Ok(prepared) => {
                let fleet = Arc::clone(self);
                tokio::spawn(async move { fleet.repair_run(prepared, running).await });
                Ok(())
            }
            Err(why) => {
                self.repairs().ended(job);
                Err(why)
            }
        }
    }

    async fn repair_prepared(&self, job: &str, repair: &str, broke: RepairBreak, saw: &[(String, String)]) -> Result<Prepared, Refusal> {
        let healthy = self.health().await.is_ok_and(|health| !health.probes.iter().any(|one| one.outcome == "fail"));
        if !healthy {
            return Err(self.hosted_refusal(REPAIR_UNHEALTHY, "Fleet is unhealthy, so a repair would fail the same way"));
        }
        let (session, hosting) = self.session_and_hosting(job).await?;
        let served = self.served_named(Some(&ipc::ManifestId::carried(&hosting.manifest_id)))?;
        let no_checkout = |why: String| self.hosted_refusal(REPAIR_NO_CHECKOUT, &why);
        let (directory, leased) = match broke {
            RepairBreak::Stranded { slot } => (slot_path(served.root(), slot), None),
            // An ended Job gave its slot back: a slot is leased onto the pull request's own branch.
            RepairBreak::RedPull { number } if session.state == store::SessionState::Ended || hosting.lease_slot.is_none() => {
                let branch = self.pull_request_branch(job, number).await.or(hosting.lease_branch.clone());
                let branch = branch.ok_or_else(|| no_checkout(format!("pull request #{number} names no branch to repair on")))?;
                self.repair_slot_leased(&served, Lease::Existing(branch), repair).await.map_err(no_checkout).map(|(at, leased)| (at, Some(leased)))?
            }
            _ => match hosting.lease_slot {
                Some(slot) => (slot_path(served.root(), slot), None),
                // A Job that holds no slot has its process in the repository's own checkout, which is
                // the main checkout and is never written. The repair gets a slot of its own.
                None if broke != RepairBreak::Checkout => {
                    let spec = WorktreeSpec::for_job(served.root(), &cut_name(repair))
                        .map_err(|why| no_checkout(format!("no slot could be named: {}", why.said())))?;
                    self.repair_slot_leased(&served, Lease::Cut(spec), repair).await.map_err(no_checkout).map(|(at, leased)| (at, Some(leased)))?
                }
                None => return Err(no_checkout(format!("job {job} holds no checkout"))),
            },
        };
        let title = session.title.clone().unwrap_or_else(|| job.to_string());
        let told = brief::told(
            &self.prompts(),
            &broke,
            &brief::Material { job, title: &title, branch: hosting.lease_branch.as_deref(), checkout: &directory, saw: &saw },
        );
        let at = self.now().as_str().to_string();
        let kept = self.store().lock().await.keep_repair_started(job, repair, broke.key(), &at);
        if let Err(why) = kept {
            self.repair_slot_given_back(&leased, repair).await;
            return Err(self.ledger_fault(why));
        }
        if let Some(Leased { slot, cut, .. }) = &leased {
            // So a Fleet that restarts under the repair knows the slot to give back.
            let _ = self.store().lock().await.keep_repair_slot(repair, *slot, cut.is_some());
        }
        self.fleet_note(job, format!("{STARTED}{}", broke.words())).await;
        let _ = self.published_hosted(job).await;
        Ok(Prepared { repair: repair.to_string(), job: job.to_string(), broke, directory, told, leased })
    }

    /// The branch the Job's pull request `number` is on, as its attachment recorded it.
    async fn pull_request_branch(&self, job: &str, number: u64) -> Option<String> {
        let held = self.store().lock().await.attachments_of(&store::Holder::session(job)).ok()?;
        held.iter()
            .find(|one| one.kind == crate::pull_requesting::PR && one.target == number.to_string())
            .and_then(|one| one.detail.get("branch").cloned())
    }

    /// A slot leased for `repair` on `lease`, and the directory it is in.
    async fn repair_slot_leased(&self, served: &crate::repositories::Served, lease: Lease, repair: &str) -> Result<(String, Leased), String> {
        let pool = crate::leasing::pool_of(served);
        let (vcs, held, by) = (Arc::clone(self.vcs()), pool.clone(), repair.to_string());
        let on = match &lease {
            Lease::Existing(branch) => Lease::Existing(branch.clone()),
            Lease::Cut(spec) => Lease::Cut(spec.clone()),
        };
        let leased = tokio::task::spawn_blocking(move || match &on {
            Lease::Existing(branch) => vcs.lease_existing_slot(&held, branch, &by),
            Lease::Cut(spec) => vcs.lease_slot(&held, spec, &by),
        })
        .await
        .map_err(|_| "the lease of a slot panicked".to_string())?;
        match leased {
            Ok(SlotLeased::Took { slot, worktree, .. }) => {
                let cut = match lease {
                    Lease::Cut(spec) => Some(spec),
                    Lease::Existing(_) => None,
                };
                Ok((worktree.path().to_string(), Leased { pool, slot, cut }))
            }
            Ok(SlotLeased::Full) => Err("every slot is held, so there is none to repair in".to_string()),
            Err(why) => Err(format!("a slot could not be leased for it: {why}")),
        }
    }

    /// Give a slot a repair leased back. **Called on every ending**, before the repair leaves the list,
    /// so a slot never reads as stranded after it. What is kept of it is cleared once it is back.
    async fn repair_slot_given_back(&self, leased: &Option<Leased>, repair: &str) {
        let Some(Leased { pool, slot, cut }) = leased else { return };
        let (vcs, pool, slot, by, cut) = (Arc::clone(self.vcs()), pool.clone(), *slot, repair.to_string(), cut.clone());
        let back = tokio::task::spawn_blocking(move || slot_returned(vcs.as_ref(), &pool, slot, &by, cut.as_ref())).await;
        if back.unwrap_or(false) {
            let _ = self.store().lock().await.keep_repair_slot_given_back(repair);
        }
    }

    /// Give back every slot a repair held when Fleet stopped. **Called once at boot**, before those
    /// repairs are ended as abandoned: a repair does not outlive the Fleet, so nothing holds the slot.
    pub(crate) async fn open_repair_slots_given_back(&self) {
        let open = self.store().lock().await.open_repairs().unwrap_or_default();
        for one in open {
            let Some(slot) = one.slot else { continue };
            let Ok((_, hosting)) = self.session_and_hosting(&one.session_id).await else { continue };
            let Ok(served) = self.served_named(Some(&ipc::ManifestId::carried(&hosting.manifest_id))) else { continue };
            let cut = if one.cut { WorktreeSpec::for_job(served.root(), &cut_name(&one.id)).ok() } else { None };
            let leased = Some(Leased { pool: crate::leasing::pool_of(&served), slot, cut });
            self.repair_slot_given_back(&leased, &one.id).await;
        }
    }

    /// How long a repair runs before it is stopped: `timeouts.repairMinutes`, as it stands when the repair starts.
    pub(crate) fn repair_limit(&self) -> std::time::Duration {
        std::time::Duration::from_secs(60 * u64::try_from(self.machine_settings().now().get(config::settings::REPAIR_MINUTES)).unwrap_or(0))
    }

    /// Run the repair to its end, then say how it went and, where it put things right, wake the Job.
    async fn repair_run(self: Arc<Self>, prepared: Prepared, running: Arc<Running>) {
        let Prepared { repair, job, broke, directory, told, leased } = prepared;
        let limit = self.repair_limit();
        let ended = self.repairs().host().run(&directory, &told, &running, limit).await;
        // The slot first: while the repair is listed its slot reads as an open holder's, and once it is
        // not, the slot must be back already or it would read as stranded.
        self.repair_slot_given_back(&leased, &repair).await;
        // Out of the list before the Job is woken: its next turn stops a repair still listed.
        self.repairs().ended(&job);
        let verdict = verdict_of(&ended, limit);
        self.repair_ended(&job, &repair, broke, &verdict).await;
    }

    async fn repair_ended(self: &Arc<Self>, job: &str, repair: &str, broke: RepairBreak, verdict: &Verdict) {
        let at = self.now().as_str().to_string();
        let _ = self.store().lock().await.keep_repair_ended(repair, &at, verdict.outcome, &verdict.said);
        let note = match (verdict.repaired, verdict.said.is_empty()) {
            (true, false) => format!("{REPAIRED}{}", verdict.said),
            (true, true) => REPAIRED.trim_end().to_string(),
            (false, _) => format!("{NOT_REPAIRED}{}", verdict.said),
        };
        self.fleet_note(job, note).await;
        if let (true, Some(did)) = (verdict.repaired, broke.woke_with()) {
            let _ = self.told_of_a_repair(job, &format!("Fleet: a repair {did}. Carry on.")).await;
        }
        let _ = self.published_hosted(job).await;
    }
}
