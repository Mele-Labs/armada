//! The reminders a project's first mate keeps with Fleet: a time and its own words, once or daily. **Fleet holds the time
//! and the first mate never waits for it**, so it wakes only on events (`wakes` wakes it when one is due). Only the first
//! mate's own project, which the gate holds it to.

use api::Refusal;
use core_model::Timestamp;
use ipc::{FirstMateReminder, FirstMateReminders, SetReminder, WireError};
use store::KeptFirstMateReminder;

use crate::clock::{local_day_began, rfc3339_utc};
use crate::daemon::Fleet;

/// The refusal for a reminder that would not keep.
pub const REMINDER_REFUSED: &str = "fleet.reminder_refused";

/// The refusal for a reminder the project does not keep.
pub const NO_SUCH_REMINDER: &str = "fleet.no_such_reminder";

const DAY_MILLIS: i64 = 86_400_000;

fn reminder_of(kept: KeptFirstMateReminder) -> FirstMateReminder {
    FirstMateReminder {
        id: kept.id,
        project: kept.project,
        words: kept.words,
        next_at: kept.next_at,
        daily: kept.daily,
        daily_at: kept.at_time,
        set_at: kept.set_at,
        for_him: kept.for_him,
    }
}

/// `text`, an RFC 3339 instant with its zone (`Z` or `+hh:mm`), as milliseconds since the epoch, where it reads.
fn instant_of(text: &str) -> Option<i64> {
    let text = text.trim();
    let clock = Timestamp::from_rfc3339(text.get(..19)?);
    let number = |from: usize, to: usize| -> Option<i64> { text.get(from..to)?.parse().ok() };
    let (month, day, hour, minute, second) = (number(5, 7)?, number(8, 10)?, number(11, 13)?, number(14, 16)?, number(17, 19)?);
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 23 || minute > 59 || second > 60 || text.get(10..11)? != "T" {
        return None;
    }
    let mut rest = text.get(19..)?;
    let mut millis = 0;
    if let Some(after) = rest.strip_prefix('.') {
        let digits = after.len() - after.trim_start_matches(|one: char| one.is_ascii_digit()).len();
        if digits == 0 {
            return None;
        }
        millis = format!("{:0<3}", &after[..digits.min(3)]).parse::<i64>().ok()?;
        rest = &after[digits..];
    }
    let zone = match rest {
        "Z" | "z" => 0,
        _ => {
            let sign = match rest.get(..1)? {
                "+" => 1,
                "-" => -1,
                _ => return None,
            };
            let hours: i64 = rest.get(1..3)?.parse().ok()?;
            let minutes: i64 = rest.get(4..6)?.parse().ok()?;
            if rest.len() != 6 || rest.get(3..4)? != ":" || hours > 23 || minutes > 59 {
                return None;
            }
            sign * (hours * 60 + minutes) * 60_000
        }
    };
    Some(clock.epoch_millis()? + millis - zone)
}

/// `HH:MM` as its hour and minute, where it reads.
pub(super) fn clock_of(text: &str) -> Option<(i64, i64)> {
    let (hour, minute) = text.trim().split_once(':')?;
    if hour.len() != 2 || minute.len() != 2 {
        return None;
    }
    let (hour, minute): (i64, i64) = (hour.parse().ok()?, minute.parse().ok()?);
    (hour < 24 && minute < 60).then_some((hour, minute))
}

/// The first `hour:minute` of this machine's local clock after `after`, in milliseconds since the epoch. A day a clock
/// change falls in is read at its own midnight.
pub(super) async fn next_daily(after: i64, hour: i64, minute: i64) -> i64 {
    let mut day = local_day_began(after).await;
    for _ in 0..3 {
        let at = day + (hour * 60 + minute) * 60_000;
        if at > after {
            return at;
        }
        // Thirty hours on is inside the next local day, whatever a clock change did to this one.
        day = local_day_began(day + DAY_MILLIS * 5 / 4).await;
    }
    day
}

impl Fleet {
    /// `list_reminders`.
    pub async fn reminders_listed(&self, project: String) -> Result<FirstMateReminders, Refusal> {
        let project = self.operator_project_known(&project).await?;
        self.reminders_of(&project).await
    }

    /// `set_reminder`: the time and words kept, for the first mate or for him.
    pub async fn reminder_set(&self, project: String, set: SetReminder) -> Result<FirstMateReminder, Refusal> {
        let project = self.operator_project_known(&project).await?;
        let refuse = |why: &str| Refusal::Unacceptable(WireError::raised(REMINDER_REFUSED, format!("nothing was kept: {why}"), self.run_id()));
        let words = set.words.trim().to_string();
        if words.is_empty() {
            return Err(refuse("a reminder has blank words"));
        }
        let now = self.now().epoch_millis().ok_or_else(|| refuse("the clock does not read"))?;
        let (next, at_time) = match (set.at.as_deref(), set.daily_at.as_deref()) {
            (Some(at), None) => {
                let at = instant_of(at).ok_or_else(|| refuse("its time does not read as RFC 3339, such as 2026-12-03T09:00:00Z"))?;
                if at <= now {
                    return Err(refuse("its time is not in the future"));
                }
                (at, None)
            }
            (None, Some(daily)) => {
                let (hour, minute) = clock_of(daily).ok_or_else(|| refuse("its daily time is not HH:MM, such as 09:30"))?;
                (next_daily(now, hour, minute).await, Some(format!("{hour:02}:{minute:02}")))
            }
            _ => return Err(refuse("give exactly one of at and daily_at")),
        };
        let kept = KeptFirstMateReminder {
            id: self.mint().ulid().as_str().to_lowercase(),
            project,
            words,
            next_at: rfc3339_utc(next),
            daily: at_time.is_some(),
            at_time,
            set_at: self.now().as_str().to_string(),
            for_him: set.for_him,
        };
        self.store().lock().await.keep_first_mate_reminder(&kept).map_err(|why| self.ledger_fault(why))?;
        Ok(reminder_of(kept))
    }

    /// `drop_reminder`: the reminder dropped, and the reminders the project keeps now.
    pub async fn reminder_dropped(&self, project: String, reminder: String) -> Result<FirstMateReminders, Refusal> {
        let project = self.operator_project_known(&project).await?;
        let dropped = self.store().lock().await.drop_first_mate_reminder(&project, &reminder).map_err(|why| self.ledger_fault(why))?;
        if !dropped {
            return Err(Refusal::NotFound(WireError::raised(NO_SUCH_REMINDER, format!("project {project} keeps no reminder {reminder}"), self.run_id())));
        }
        self.reminders_of(&project).await
    }

    async fn reminders_of(&self, project: &str) -> Result<FirstMateReminders, Refusal> {
        let kept = self.store().lock().await.first_mate_reminders_of(project).map_err(|why| self.ledger_fault(why))?;
        Ok(FirstMateReminders { reminders: kept.into_iter().map(reminder_of).collect() })
    }
}

#[cfg(test)]
mod tests {
    use super::{clock_of, instant_of};

    #[test]
    fn an_instant_is_read_with_its_zone_and_a_bad_one_is_not() {
        assert_eq!(instant_of("1970-01-01T00:00:01Z"), Some(1_000));
        assert_eq!(instant_of("1970-01-01T01:00:00.5+01:00"), Some(500), "an hour ahead of UTC is an hour earlier");
        assert_eq!(instant_of("1970-01-01T00:00:00-02:30"), Some(9_000_000));
        for bad in ["", "tomorrow", "2026-12-03", "2026-12-03T09:00:00", "2026-13-03T09:00:00Z", "2026-12-03T25:00:00Z", "2026-12-03T09:00:00+0100"] {
            assert_eq!(instant_of(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_daily_time_is_two_digits_a_colon_and_two_digits() {
        assert_eq!(clock_of("09:30"), Some((9, 30)));
        assert_eq!(clock_of("23:59"), Some((23, 59)));
        for bad in ["9:30", "24:00", "09:60", "0930", "nine", ""] {
            assert_eq!(clock_of(bad), None, "{bad}");
        }
    }
}
