//! What a project's first mate's reads answer where it names nothing narrower. **Small answers**: one past 64 KB is cut
//! at the door, and a first mate handed a cut one spends a subagent reading it whole. Filled into the call's query
//! before the route runs, so Bridge's own calls answer as before.

use ipc::door::{encoded, Call};

use crate::clock::{day_began, local_offset_secs, rfc3339_utc};
use crate::daemon::Fleet;

/// The most issues a first mate's `list_issues` answers where it names no `limit`.
pub const ISSUES_LISTED: usize = 30;

/// The query names `path` carries.
fn named_in(path: &str) -> Vec<&str> {
    let query = path.split_once('?').map(|(_, query)| query).unwrap_or_default();
    query.split('&').filter_map(|pair| pair.split('=').next()).filter(|name| !name.is_empty()).collect()
}

impl Fleet {
    /// `call` with the first mate's defaults filled in where it left them out: `get_vitals` a summary, `list_issues` the
    /// open ones and at most [`ISSUES_LISTED`], and `list_first_mate_acts` today's, from local midnight. `None` where
    /// there is nothing to fill.
    pub(super) async fn first_mate_defaulted(&self, call: &Call) -> Option<Call> {
        let named = named_in(&call.path);
        let wanted: Vec<(&str, String)> = match call.operation {
            "get_vitals" => vec![("summary", "true".to_string())],
            "list_issues" => vec![("state", "open".to_string()), ("limit", ISSUES_LISTED.to_string())],
            "list_first_mate_acts" if !named.contains(&"since") => {
                let now = self.now().epoch_millis()?;
                vec![("since", rfc3339_utc(day_began(now, local_offset_secs(now).await)))]
            }
            _ => return None,
        };
        let added: Vec<String> = wanted
            .into_iter()
            .filter(|(name, _)| !named.contains(name))
            .map(|(name, value)| format!("{name}={}", encoded(&value)))
            .collect();
        if added.is_empty() {
            return None;
        }
        let joined = match (call.path.contains('?'), call.path.ends_with(['?', '&'])) {
            (false, _) => "?",
            (true, true) => "",
            (true, false) => "&",
        };
        Some(Call { path: format!("{}{joined}{}", call.path, added.join("&")), ..call.clone() })
    }
}
