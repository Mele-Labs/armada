//! `change_limit`: one of the Vitals page's limits set, or a logged change undone, written as `save_settings` writes
//! and logged with who called. Any Job may, the owner's decision of 28 Nov 2026, because the log has Undo.

use std::collections::BTreeMap;

use adapter_traits::{AgentHarness, Delivery, Vcs, WorkProduct};
use api::Refusal;
use ipc::{ChangeLimit, Event, LimitChanged, SaveSettings, SettingValue, VitalsChanged, WireError};
use store::KeptChanger;

use super::{gate_of, kept, now_ms, CHANGES_SHOWN, KEYS};
use crate::daemon::Fleet;

/// A key the Vitals page does not draw.
const NOT_A_LIMIT: &str = "fleet.not_a_limit";
/// An `undo` the log does not hold.
const CHANGE_UNKNOWN: &str = "fleet.limit_change_unknown";
/// An `undo` of a change already undone.
const CHANGE_UNDONE: &str = "fleet.limit_change_undone";
/// A body with neither a key and value nor an undo, or with both.
const CHANGE_ASKED: &str = "fleet.limit_change_asked";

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
    fn limit_refusal(&self, code: &'static str, why: String) -> Refusal {
        Refusal::Unacceptable(WireError::raised(code, why, self.run_id()))
    }

    /// Who is calling: the Job whose process holds a door's connection, an agent's door Fleet cannot place, or, through
    /// no door, the owner from Bridge.
    async fn changer(&self, caller: Option<api::Caller>) -> KeptChanger {
        let Some(caller) = caller else { return KeptChanger::Owner };
        let Some(id) = self.session_holding(&caller) else { return KeptChanger::Agent };
        let title = self.store().lock().await.session(&id).ok().flatten().and_then(|session| session.title);
        KeptChanger::Job { title: title.unwrap_or_else(|| id.clone()), id }
    }

    /// The whole number `key` holds in force now.
    fn limit_in_force(&self, key: &str) -> Option<i64> {
        match self.machine_settings().now().effective(key) {
            store::settings_file::SettingValue::Integer(n) => Some(n),
            _ => None,
        }
    }

    /// `change_limit`.
    pub(crate) async fn limit_changed(&self, caller: Option<api::Caller>, change: ChangeLimit) -> Result<LimitChanged, Refusal> {
        // `restore` is what the save writes: the value, or `None` to drop a key that held no value before the change undone.
        let (key, to, restore, undoes) = match change {
            ChangeLimit { key: None, value: None, undo: Some(id) } => {
                let logged = self.store().lock().await.limit_change(id).map_err(|why| self.ledger_fault(why))?;
                let logged = logged.ok_or_else(|| self.limit_refusal(CHANGE_UNKNOWN, format!("the log holds no change {id}")))?;
                if let Some(by) = logged.undone_by {
                    return Err(self.limit_refusal(CHANGE_UNDONE, format!("change {id} was already undone, by change {by}")));
                }
                let restore = logged.from_saved.then_some(SettingValue::Integer(logged.from));
                (logged.key, logged.from, restore, Some(id))
            }
            ChangeLimit { key: Some(key), value: Some(value), undo: None } => {
                if !KEYS.contains(&key.as_str()) {
                    return Err(self.limit_refusal(NOT_A_LIMIT, format!("`{key}` is not a limit the Vitals page draws: {}", KEYS.join(", "))));
                }
                let SettingValue::Integer(to) = value else {
                    return Err(self.limit_refusal(NOT_A_LIMIT, format!("`{key}` takes a whole number")));
                };
                (key, to, Some(SettingValue::Integer(to)), None)
            }
            _ => return Err(self.limit_refusal(CHANGE_ASKED, "give `key` and `value`, or `undo` with a change's id".into())),
        };
        let from = self.limit_in_force(&key).ok_or_else(|| self.limit_refusal(NOT_A_LIMIT, format!("`{key}` holds no whole number")))?;
        let from_saved = self.machine_settings().now().saved().get(&key).is_some();
        let by = self.changer(caller).await;
        // Written first, so a value the table refuses is neither in force nor logged.
        self.save_settings_now(SaveSettings { changes: BTreeMap::from([(key.clone(), restore)]) }).await?;
        // A dropped key is whatever ships now, which may have moved since the change undone.
        let to = self.limit_in_force(&key).unwrap_or(to);
        let (logged, changes, newest) = {
            let mut store = self.store().lock().await;
            let logged = store.log_limit_change(now_ms(), &key, from, from_saved, to, &by, undoes).map_err(|why| self.ledger_fault(why))?;
            let changes = store.limit_changes(CHANGES_SHOWN).map_err(|why| self.ledger_fault(why))?;
            // The gate after the change, read against the newest reading of the last minute.
            let newest = store.vitals_readings(now_ms() - 60_000).ok().and_then(|mut readings| readings.pop());
            (logged, changes, newest)
        };
        let gate = gate_of(newest.as_ref().map(kept::wire).as_ref(), &self.machine_settings().now());
        self.publish(Event::VitalsChanged(VitalsChanged { reading: None, gate, changes: changes.iter().map(kept::change).collect() }));
        Ok(LimitChanged { change: kept::change(&logged), limits: self.vitals_limits() })
    }
}
