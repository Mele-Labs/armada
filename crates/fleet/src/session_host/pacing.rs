//! How the weekly window stands against its pace. `docs/concepts/machine.md`, *Fleet paces the week*.
//!
//! **Fleet's reading, never a session's.** The pace is the setting's share of the week times the
//! part of the week gone, and the week is ahead when spend is past it by the margin. It is worked out
//! from the window's reset time, so the clock is an argument and a test sets it.

use super::*;

/// The weekly window's length, which its `resets_at` ends.
pub const WEEK_MS: i64 = 604_800_000;

/// The two settings the pace reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Terms {
    /// The part of the week Armada may use, whole percent.
    pub share: u32,
    /// How far past the pace spend may run before it is ahead, whole percent.
    pub margin: u32,
}

/// `percent_used` of a window that resets at `resets_at_ms`, against the pace at `now_ms`. `None`
/// where the window has already reset, since nothing is spent against a week that is gone.
pub fn paced(percent_used: u32, resets_at_ms: i64, now_ms: i64, terms: Terms) -> Option<ipc::PlanPace> {
    if resets_at_ms <= now_ms || terms.share == 0 {
        return None;
    }
    let share = i64::from(terms.share);
    // A reset further off than a week is a window that has not begun: no part of it is gone.
    let gone = (WEEK_MS - (resets_at_ms - now_ms)).clamp(0, WEEK_MS);
    let pace_percent = u32::try_from((share * gone + WEEK_MS / 2) / WEEK_MS).unwrap_or(100);
    // Compared in percent times milliseconds, so no rounding decides it.
    let ahead = i64::from(percent_used) * WEEK_MS > share * gone + i64::from(terms.margin) * WEEK_MS;
    let mut pace = ipc::PlanPace { pace_percent, ahead, back_on_pace_at: None, at_reset: false };
    if ahead {
        // The part of the week that has to be gone for the pace plus the margin to reach what is used.
        let needed = (i64::from(percent_used) - i64::from(terms.margin)) * WEEK_MS;
        let needed = (needed + share - 1) / share;
        let back_at = resets_at_ms - WEEK_MS + needed;
        pace.at_reset = needed >= WEEK_MS;
        pace.back_on_pace_at = Some(ipc::Instant::carried(crate::clock::rfc3339_utc(back_at.clamp(now_ms, resets_at_ms))));
    }
    Some(pace)
}

impl Hosts {
    /// Work the pace out of the weekly window held and keep it on the reading. `Some` of the reading
    /// where the pace changed, which is when it is to be published.
    pub fn pace_judged(&self, now_ms: Option<i64>, terms: Terms) -> Option<ipc::PlanUsage> {
        let mut held = self.plan.lock().expect("the reading is not held across a panic");
        let pace = now_ms.and_then(|now| {
            let weekly = held.windows.iter().find(|window| window.kind == crate::model_downshifting::WEEKLY)?;
            let resets = weekly.resets_at.as_ref()?.to_domain().epoch_millis()?;
            paced(weekly.percent_used, resets, now, terms)
        });
        if held.pace == pace {
            return None;
        }
        held.pace = pace;
        Some(held.clone())
    }

    /// The pace held, whether or not it is ahead.
    pub fn pace(&self) -> Option<ipc::PlanPace> {
        self.plan.lock().expect("the reading is not held across a panic").pace.clone()
    }

    /// The pace held where the week is ahead of it.
    pub fn pace_ahead(&self) -> Option<ipc::PlanPace> {
        self.pace().filter(|pace| pace.ahead)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: i64 = 3_600_000;
    const NOW: i64 = 1_800_000_000_000;
    const FULL: Terms = Terms { share: 100, margin: 5 };

    /// The reset that leaves `left` of the week to run.
    fn resetting_in(left: i64) -> i64 {
        NOW + left
    }

    #[test]
    fn a_window_that_has_reset_has_no_pace() {
        assert_eq!(paced(90, NOW - 1, NOW, FULL), None);
        assert_eq!(paced(90, NOW, NOW, FULL), None, "resetting this instant is reset");
    }

    #[test]
    fn a_share_of_nothing_has_no_pace() {
        assert_eq!(paced(10, resetting_in(WEEK_MS / 2), NOW, Terms { share: 0, margin: 5 }), None);
    }

    #[test]
    fn the_last_millisecond_of_the_week_paces_at_the_whole_share() {
        let pace = paced(94, resetting_in(1), NOW, FULL).expect("a pace");
        assert_eq!(pace.pace_percent, 100);
        assert!(!pace.ahead, "94 is inside the margin of 100");
    }

    #[test]
    fn a_window_further_off_than_a_week_has_not_begun() {
        let pace = paced(6, resetting_in(WEEK_MS + HOUR), NOW, FULL).expect("a pace");
        assert_eq!(pace.pace_percent, 0);
        assert!(pace.ahead, "6 is past 0 plus the margin");
        assert!(!pace.at_reset);
    }

    #[test]
    fn the_week_is_ahead_only_past_the_pace_and_the_margin() {
        let half = resetting_in(WEEK_MS / 2);
        let on = paced(55, half, NOW, FULL).expect("a pace");
        assert_eq!(on.pace_percent, 50);
        assert!(!on.ahead, "exactly pace plus margin is on pace");
        assert_eq!(on.back_on_pace_at, None);
        assert!(paced(56, half, NOW, FULL).expect("a pace").ahead, "one point over is ahead");
    }

    #[test]
    fn an_ahead_week_says_when_it_is_back_on_pace() {
        let pace = paced(80, resetting_in(WEEK_MS / 2), NOW, FULL).expect("a pace");
        assert!(pace.ahead);
        assert!(!pace.at_reset);
        // 75 percent of the week gone is a quarter of it, forty-two hours, before the reset.
        let back = pace.back_on_pace_at.expect("a time").to_domain().epoch_millis().expect("readable");
        assert_eq!(back, resetting_in(WEEK_MS / 2) - 42 * HOUR);
    }

    #[test]
    fn a_week_spent_past_what_the_share_allows_waits_for_the_reset() {
        let sixty = Terms { share: 60, margin: 5 };
        // 60 percent of a week is the most the share allows, so 70 used is never back on pace in it.
        let pace = paced(70, resetting_in(WEEK_MS / 2), NOW, sixty).expect("a pace");
        assert_eq!(pace.pace_percent, 30);
        assert!(pace.ahead);
        assert!(pace.at_reset);
        let back = pace.back_on_pace_at.expect("a time").to_domain().epoch_millis().expect("readable");
        assert_eq!(back, resetting_in(WEEK_MS / 2), "the hold is told at the reset");
    }
}
