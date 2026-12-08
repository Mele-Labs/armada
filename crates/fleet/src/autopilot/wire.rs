//! An Autopilot as the store keeps it, gathered with what its Sessions say now, and as the wire
//! carries it. **The figures are read, never kept**: what its Sessions spent and which hold a place
//! change without Autopilot doing anything. The gathered record and the wire's words are
//! `fleet_autopilot::wire`; what is left here reads the Sessions.

use std::collections::BTreeMap;

use store::KeptAutopilot;

use super::bounds::{PickState, Spent, Standing};
use crate::adrift::Adrift;
use crate::daemon::Fleet;

pub use fleet_autopilot::wire::{decision_from_word, decision_word, Gathered};

impl Fleet {
    /// `kept`, with this run's picks and what each started Session says now.
    ///
    /// **Spend is each Session's own reported cost**, summed. **Started counts a pick that started
    /// a Session**, and a withdrawn one too: it was started, and the cap is on starts.
    pub async fn autopilot_gathered(&self, kept: KeptAutopilot) -> Result<Gathered, Adrift> {
        let picks = self
            .store()
            .lock()
            .await
            .autopilot_picks(&kept.run_id)
            .map_err(Adrift::Writing)?;
        let mut standing = BTreeMap::new();
        let mut spent = Spent {
            weekly_percent: self.weekly_reading().await,
            ..Spent::default()
        };
        for one in &picks {
            let Some(started) = one.started_session.as_deref() else {
                continue;
            };
            if matches!(
                PickState::from_stored(&one.state),
                Some(PickState::Started | PickState::Withdrawn)
            ) {
                spent.started += 1;
            }
            // A Session forgotten since it was picked is no longer anybody's to count.
            let Some((cost, standing_now)) = self.pick_session_standing(started).await else {
                continue;
            };
            spent.micros += cost;
            standing.insert(one.pick_id.clone(), standing_now);
        }
        Ok(Gathered {
            kept,
            picks,
            standing,
            spent,
        })
    }

    /// The account's weekly usage in percent, where a window of it is read and has not reset.
    /// **No reading is `None`, never zero**: an account with no window, or a reading from before the
    /// window reset, must not pause or refuse anything. The held reading is not trimmed of reset
    /// windows as the restored one is, so the reset is checked here.
    pub async fn weekly_reading(&self) -> Option<u32> {
        let held = self.hosts().plan_usage();
        let usage = if held.windows.is_empty() { self.plan_usage_restored().await } else { held };
        let now = self.now().epoch_millis();
        usage
            .windows
            .iter()
            .find(|window| window.kind == crate::model_downshifting::WEEKLY)
            .filter(|window| {
                let reset = window.resets_at.as_ref().and_then(|at| at.to_domain().epoch_millis());
                !matches!((reset, now), (Some(reset), Some(now)) if reset <= now)
            })
            .map(|window| window.percent_used)
    }

    /// What the Session `id` has cost and how it stands, as room and Stop read it. `None` where the
    /// ledger holds no such Session.
    async fn pick_session_standing(&self, id: &str) -> Option<(u64, Standing)> {
        let store = self.store().lock().await;
        let session = store.session(id).ok().flatten()?;
        let ever_ran = store
            .hosting(id)
            .ok()
            .flatten()
            .is_some_and(|hosting| hosting.ran);
        let record = self.ledger_row(&store, &session).ok();
        let waiting = record.as_ref().is_some_and(|record| !record.waiting_for.is_empty());
        let working = record.as_ref().is_some_and(|record| {
            matches!(
                record.standing,
                Some(ipc::SessionStanding::Working | ipc::SessionStanding::Stuck)
            )
        });
        Some((
            session.figures.cost_micros.unwrap_or(0),
            Standing {
                live: session.state == store::SessionState::Live,
                waiting_on_a_person: waiting,
                working,
                ever_ran,
            },
        ))
    }
}
