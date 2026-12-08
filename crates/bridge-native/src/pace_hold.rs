//! A Job held while the week is ahead of its pace, in the words its row's glyph says. Fleet sends the
//! hold (`SessionRecord.pace_held`) and when it lifts; nothing here works one out. `docs/concepts/machine.md`,
//! *Fleet paces the week*.

use chrono::{DateTime, Local};
use ipc::time_format::TimeFormat;

/// The glyph's tooltip: why the Job is held and when it resumes, in the time format he chose.
pub(crate) fn said(held: &ipc::PaceHeld, now: DateTime<Local>, format: TimeFormat) -> String {
    let when = held.resumes_at.as_ref().and_then(crate::snooze::local_of).map(|at| crate::snooze::when(at, now, format));
    match (when, held.at_reset) {
        (Some(when), true) => format!("Held: the week is ahead of pace, resumes at the reset, {when}"),
        (Some(when), false) => format!("Held: the week is ahead of pace, resumes {when}"),
        (None, _) => "Held: the week is ahead of pace".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn local(day: u32, hour: u32, minute: u32) -> DateTime<Local> {
        Local.with_ymd_and_hms(2026, 12, day, hour, minute, 0).single().expect("a time")
    }

    fn held(at: Option<DateTime<Local>>, at_reset: bool) -> ipc::PaceHeld {
        ipc::PaceHeld { resumes_at: at.map(|at| ipc::Instant::carried(at.with_timezone(&chrono::Utc).to_rfc3339_opts(chrono::SecondsFormat::Millis, true))), at_reset }
    }

    const FORMAT: TimeFormat = TimeFormat { hour12: false, seconds: false, date: false };

    #[test]
    fn a_hold_says_why_and_when_it_resumes() {
        let now = local(6, 9, 0);
        assert_eq!(said(&held(Some(local(6, 14, 0)), false), now, FORMAT), "Held: the week is ahead of pace, resumes 14:00");
    }

    #[test]
    fn a_hold_that_waits_for_the_reset_says_so() {
        let now = local(6, 9, 0);
        let said = said(&held(Some(local(6, 14, 0)), true), now, FORMAT);
        assert_eq!(said, "Held: the week is ahead of pace, resumes at the reset, 14:00");
    }

    #[test]
    fn a_hold_with_no_time_says_only_why() {
        assert_eq!(said(&held(None, false), local(6, 9, 0), FORMAT), "Held: the week is ahead of pace");
    }

    #[test]
    fn a_day_other_than_today_comes_with_the_time() {
        let said = said(&held(Some(local(8, 14, 0)), false), local(6, 9, 0), FORMAT);
        assert!(said.ends_with("14:00") && said.len() > "Held: the week is ahead of pace, resumes 14:00".len(), "{said}");
    }
}
