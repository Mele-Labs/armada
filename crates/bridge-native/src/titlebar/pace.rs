//! The weekly ring against its pace. `docs/concepts/machine.md`, *Fleet paces the week*.
//!
//! **Fleet judges it and this file only draws it.** `PlanUsage.pace` says where the pace stands and
//! whether the week is ahead; the ring takes the warning tone while it is, and a tick sits where the
//! pace is. A harness's arcs keep their own colour, so the nested rings leave the tone to the weekly
//! percent in the middle and the table's weekly cell.

use super::face::{Band, Limit, Reading};

/// Where the pace is on a weekly ring, and whether spend is past it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaceMark {
    /// How far round the ring the pace is, 0 to 1.
    pub at: f32,
    pub ahead: bool,
}

/// The pace Fleet's reading carries, if it carries one.
pub fn mark_of(read: &ipc::PlanUsage) -> Option<PaceMark> {
    read.pace.as_ref().map(|pace| PaceMark { at: pace.pace_percent.min(100) as f32 / 100., ahead: pace.ahead })
}

/// A band that is ahead of its pace is at least a warning.
fn warmed(band: Band, mark: Option<PaceMark>) -> Band {
    match (band, mark) {
        (Band::Normal, Some(PaceMark { ahead: true, .. })) => Band::Warning,
        _ => band,
    }
}

impl Limit {
    pub fn with_pace(mut self, mark: Option<PaceMark>) -> Limit {
        self.band = warmed(self.band, mark);
        self.pace = mark;
        self
    }

    /// Whether the weekly percent is drawn in the warning tone for being ahead.
    pub fn ahead(&self) -> bool {
        self.pace.is_some_and(|mark| mark.ahead)
    }
}

impl Reading {
    pub fn with_pace(mut self, mark: Option<PaceMark>) -> Reading {
        self.band = warmed(self.band, mark);
        self.pace = mark;
        self
    }
}

/// What the meter's name adds for VoiceOver where the week is ahead.
pub fn ahead_said(limits: &[Limit]) -> Option<&'static str> {
    limits.iter().any(Limit::ahead).then_some("ahead of pace")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(percent: u32, ahead: bool) -> ipc::PlanUsage {
        ipc::PlanUsage { pace: Some(ipc::PlanPace { pace_percent: percent, ahead, back_on_pace_at: None, at_reset: false }), ..Default::default() }
    }

    #[test]
    fn a_week_ahead_of_its_pace_is_warned_and_one_on_pace_keeps_its_band() {
        let on = Limit::weekly(40, Band::Normal, "3d 2h").with_pace(mark_of(&read(50, false)));
        assert_eq!(on.band, Band::Normal);
        assert!(!on.ahead());
        assert_eq!(on.pace.map(|mark| mark.at), Some(0.5));
        let ahead = Limit::weekly(70, Band::Normal, "3d 2h").with_pace(mark_of(&read(50, true)));
        assert_eq!(ahead.band, Band::Warning);
        assert!(ahead.ahead());
    }

    #[test]
    fn a_danger_band_stays_danger_when_ahead() {
        let limit = Limit::weekly(97, Band::Danger, "3d 2h").with_pace(mark_of(&read(50, true)));
        assert_eq!(limit.band, Band::Danger);
    }

    #[test]
    fn no_pace_on_the_reading_draws_as_before() {
        assert_eq!(mark_of(&ipc::PlanUsage::default()), None);
        let limit = Limit::weekly(70, Band::Normal, "3d 2h").with_pace(None);
        assert_eq!(limit.band, Band::Normal);
        assert_eq!(limit.pace, None);
    }

    #[test]
    fn the_meter_says_it_is_ahead_only_when_the_weekly_limit_is() {
        let ahead = vec![Limit::five_hour(10, Band::Normal, "1h"), Limit::weekly(70, Band::Normal, "3d").with_pace(mark_of(&read(50, true)))];
        assert_eq!(ahead_said(&ahead), Some("ahead of pace"));
        let on = vec![Limit::weekly(40, Band::Normal, "3d").with_pace(mark_of(&read(50, false)))];
        assert_eq!(ahead_said(&on), None);
    }

    #[test]
    fn a_harness_reading_is_warmed_the_same_way() {
        let cell = Reading::new(70, Band::Normal, Some("3d")).with_pace(mark_of(&read(50, true)));
        assert_eq!(cell.band, Band::Warning);
    }
}
