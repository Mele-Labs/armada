//! How much of the account's plan windows this machine has used. `docs/concepts/machine.md`, *Quota*.

use serde::{Deserialize, Serialize};

use crate::ids::Instant;
use crate::ring_band::RingBand;

/// One window of the account's plan, as a session's mod last read it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanWindow {
    /// `five_hour`, `seven_day`, or a gateway's `spend_limit`. Text and not a closed set: Bridge
    /// draws the two it knows and leaves the rest.
    pub kind: String,
    /// How much of the window is used, whole percent. Past 100 on an exceeded spend limit.
    pub percent_used: u32,
    /// When the window resets. Absent where the reading carried none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resets_at: Option<Instant>,
    /// How full the window is, for a ring: Fleet's reading of `percent_used`. **Fleet's, never a
    /// session's**: a report that names one is overwritten, and a reading kept before the field
    /// existed is read again.
    #[serde(default)]
    pub band: RingBand,
}

/// `get_plan_usage`, and `plan_usage.changed` whole: the newest reading of the account's windows,
/// from whichever session reported last. **The windows belong to the account**, so no session is
/// named. Empty `windows` with a `read_at` is an account off a subscription: a session reported
/// none. Without one, none has reported yet. Fleet keeps the last one, so a restarted Fleet serves
/// it without the windows already reset.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanUsage {
    pub windows: Vec<PlanWindow>,
    /// When Fleet took the reading. Absent while no session has reported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read_at: Option<Instant>,
    /// Every harness besides the agent CLI that is signed in on this Mac, each with its own windows,
    /// in the order Bridge draws them. **`windows` stay the agent CLI's**: empty here is that CLI
    /// alone, as before 5 Dec 2026.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub harnesses: Vec<HarnessUsage>,
    /// The agent CLI whose `windows` these are, as a person knows it, from the adapter. Set while
    /// `harnesses` has a row, so Bridge names the first row without spelling it. Empty otherwise.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub agent: String,
    /// The glyph id for `agent`, which Bridge draws as it is handed. Empty where `agent` is.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub agent_icon: String,
    /// How the agent CLI's weekly window stands against its pace, from Fleet. Absent while the
    /// window is unread or has no reset time. `docs/concepts/machine.md`, *Fleet paces the week*.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pace: Option<PlanPace>,
}

/// The weekly window against the pace Fleet holds it to: `plan.paceShare` times the fraction of the
/// week elapsed. **Fleet's, never a session's**: it is worked out on every read of the window and
/// every tick, so a change of setting or the passing of time reaches Bridge.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanPace {
    /// Where the pace sits on the window now, whole percent from 0 to 100. Bridge draws a tick there.
    pub pace_percent: u32,
    /// Spend is past the pace plus `plan.paceMargin`: Fleet holds what it starts in the lowest Jobs.
    pub ahead: bool,
    /// When the week is back on pace at the rate it has been spent, or the reset where that comes
    /// first. Absent while not ahead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub back_on_pace_at: Option<Instant>,
    /// `back_on_pace_at` is the window's reset, not the pace catching up. False while not ahead.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub at_reset: bool,
}

/// Why a Job's row says it is held for the week's pace: Fleet holds the notices it would start a turn
/// with, and tells them when the week is back on pace or at the reset. A running turn and a turn a
/// person starts are never held.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaceHeld {
    /// When they are told, at the rate the week has been spent. Absent where the reading names no time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resumes_at: Option<Instant>,
    /// `resumes_at` is the window's reset.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub at_reset: bool,
}

/// One harness's windows: a second agent CLI's plan, or a proxy's spend.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HarnessUsage {
    /// As a person knows it, from the adapter, so Bridge names it without spelling it.
    pub name: String,
    /// Which mark and colour Bridge draws it in.
    pub mark: HarnessMark,
    /// The glyph id Bridge draws it as, from the adapter, so Bridge spells no vendor. Empty where the
    /// adapter names none, and Bridge draws no glyph.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub icon: String,
    /// The harness a running Job names in `SessionRecord.harness` whose turns spend these windows.
    /// Empty where no Job's do now, as an account's while Jobs run through a proxy.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub jobs_on: String,
    /// `five_hour` and `seven_day` for a plan, `spend_limit` for a proxy's budget. Banded by Fleet.
    /// Empty until the harness is first read.
    #[serde(default)]
    pub windows: Vec<PlanWindow>,
    /// A proxy's spend, beside its `spend_limit` window. Absent on a plan.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spend: Option<PlanSpend>,
    /// When Fleet last read it. Absent until it has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read_at: Option<Instant>,
}

/// Which of the harnesses besides the agent CLI a row is. A closed set, so Bridge draws each in its
/// own mark and colour without naming whose it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HarnessMark {
    /// The second agent CLI a Job may run on, on its own account's plan.
    SecondAgent,
    /// The proxy that agent may run through instead, on a spend budget.
    SpendProxy,
}

/// What a proxy's key has spent and may, in cents.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanSpend {
    pub spent_cents: u64,
    /// Absent where the key has no budget, when its `spend_limit` window is absent too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget_cents: Option<u64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reading_without_harnesses_reads_and_writes_as_before() {
        let before = r#"{"windows":[{"kind":"five_hour","percent_used":12,"band":"normal"}],"read_at":"2026-12-05T10:00:00Z"}"#;
        let read: PlanUsage = crate::decode("a reading", before.as_bytes()).expect("it reads");
        assert!(read.harnesses.is_empty());
        assert_eq!(crate::encode(&read).expect("it writes"), before);
    }

    #[test]
    fn a_proxys_row_carries_its_spend_beside_its_window() {
        let row = HarnessUsage {
            name: String::from("Proxy"),
            mark: HarnessMark::SpendProxy,
            icon: String::from("train-front"),
            jobs_on: String::from("second"),
            windows: vec![PlanWindow { kind: "spend_limit".into(), percent_used: 28, resets_at: None, band: Default::default() }],
            spend: Some(PlanSpend { spent_cents: 1_400, budget_cents: Some(5_000) }),
            read_at: None,
        };
        let usage = PlanUsage { harnesses: vec![row], ..Default::default() };
        let written = crate::encode(&usage).expect("it writes");
        assert!(written.contains(r#""mark":"spend_proxy""#), "{written}");
        let read: PlanUsage = crate::decode("a reading", written.as_bytes()).expect("it reads");
        assert_eq!(read, usage);
    }

    #[test]
    fn the_own_agent_and_each_icon_are_carried_and_left_off_when_empty() {
        let usage = PlanUsage { agent: String::from("Agent"), agent_icon: String::from("bot"), ..Default::default() };
        let written = crate::encode(&usage).expect("it writes");
        assert!(written.contains(r#""agent":"Agent""#) && written.contains(r#""agent_icon":"bot""#), "{written}");
        let read: PlanUsage = crate::decode("a reading", written.as_bytes()).expect("it reads");
        assert_eq!(read, usage);
        let bare = crate::encode(&PlanUsage::default()).expect("it writes");
        assert!(!bare.contains("agent"), "{bare}");
    }

    #[test]
    fn the_pace_is_carried_when_set_and_a_reading_without_one_reads_as_before() {
        let pace = PlanPace { pace_percent: 40, ahead: true, back_on_pace_at: Some(Instant::carried("2026-12-06T14:00:00Z")), at_reset: false };
        let usage = PlanUsage { pace: Some(pace), ..Default::default() };
        let written = crate::encode(&usage).expect("it writes");
        assert!(written.contains(r#""pace_percent":40"#) && !written.contains("at_reset"), "{written}");
        let read: PlanUsage = crate::decode("a reading", written.as_bytes()).expect("it reads");
        assert_eq!(read, usage);
        let bare = crate::encode(&PlanUsage::default()).expect("it writes");
        assert!(!bare.contains("pace"), "{bare}");
    }
}
