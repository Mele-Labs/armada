//! The bar's scenes for the week's pace: the weekly ring on pace and ahead of it, and the table's rows with
//! the machine's own agent ahead. Fleet's reading goes through the same `usage_of` the live bar uses.
//!
//! The card's week is in each take (`pace_card.rs`), on the walk's own clock: 14:02 on Friday 13 Nov 2026, half
//! the week gone, so with the whole week as the share the pace is 50%.

use chrono::{DateTime, Duration, Local, TimeZone};

use super::face::{self, Band, Face, Reading};
use super::pace::mark_of;
use super::pace_card::{Drawn, WeekPace};
use super::scenes::harnesses_fixture;

/// The week's reset is three and a half days off: half the week is gone.
const RESETS_IN: i64 = 3 * 86_400 + 12 * 3600;

/// A plan reading with the weekly window at `week` percent, the pace at `pace_percent` and `ahead` as Fleet judged it.
fn read(week: u32, pace_percent: u32, ahead: bool) -> (ipc::PlanUsage, chrono::DateTime<chrono::Utc>) {
    let now = chrono::Utc::now();
    // Half a minute on, so the countdown reads the whole minute it was set to.
    let at = |seconds: i64| (now + chrono::Duration::seconds(seconds + 30)).to_rfc3339();
    let window = |kind: &str, percent: u32, seconds: i64| format!(r#"{{"kind":"{kind}","percent_used":{percent},"resets_at":"{}","band":"normal"}}"#, at(seconds));
    let back = if ahead { format!(r#","back_on_pace_at":"{}""#, at(3 * 3600)) } else { String::new() };
    let json = format!(
        r#"{{"windows":[{},{}],"read_at":"{}","pace":{{"pace_percent":{pace_percent},"ahead":{ahead}{back}}}}}"#,
        window("five_hour", 42, 2 * 3600 + 14 * 60),
        window("seven_day", week, RESETS_IN),
        now.to_rfc3339()
    );
    let usage = ipc::decode::<ipc::PlanUsage>("PlanUsage", json.as_bytes()).unwrap_or_else(|why| panic!("the plan usage does not decode: {why}"));
    (usage, now)
}

fn single(face: &mut Face, week: u32, pace_percent: u32, ahead: bool) {
    let (usage, now) = read(week, pace_percent, ahead);
    face.usage = face::usage_of(Some(&usage), now);
    face.downshift = None;
    face.harnesses = Vec::new();
    face.week_pace = None;
}

/// With the machine's own agent and two others beside it, the pace on the machine's own agent's weekly window,
/// and the card's week drawn as `drawn`.
fn nested(face: &mut Face, week: u32, pace_percent: u32, ahead: bool, drawn: Drawn) {
    let (usage, now) = read(week, pace_percent, ahead);
    face.usage = face::usage_of(Some(&usage), now);
    face.downshift = None;
    let mark = mark_of(&usage);
    face.harnesses = harnesses_fixture();
    if let Some(own) = face.harnesses.first_mut() {
        own.week = Some(Reading::new(week, Band::Normal, Some("3d 12h")).with_pace(mark));
    }
    // Only an ahead week holds anything: Audit the docs index, as its row says, until four.
    let holding = ahead.then_some("Holding 1 background Job until 16:00");
    face.week_pace = Some(week_of(drawn, week, pace_percent, ahead, holding));
}

/// The card's week as Fleet would send it, worked out here from the reading on the walk's clock, with the whole
/// week as the share. Spend so far bends up to where it is now, so an ahead week crosses the pace midweek.
fn week_of(drawn: Drawn, week: u32, pace_percent: u32, ahead: bool, holding: Option<&str>) -> WeekPace {
    let length = Duration::days(7).num_seconds() as f32;
    let now_at = Local.with_ymd_and_hms(2026, 11, 13, 14, 2, 0).single().unwrap_or_else(Local::now);
    let (spent, pace, share) = (week as f32 / 100., pace_percent as f32 / 100., 1.);
    let now = pace / share;
    let start = now_at - Duration::seconds((length * now) as i64);
    let on_week = |at: DateTime<Local>| (at - start).num_seconds() as f32 / length;
    let at_week = |part: f32| start + Duration::seconds((length * part) as i64);
    let midnights: Vec<f32> = (1..=7)
        .filter_map(|day| (start.date_naive() + Duration::days(day)).and_hms_opt(0, 0, 0))
        .filter_map(|midnight| Local.from_local_datetime(&midnight).single())
        .map(on_week)
        .filter(|part| *part > 0. && *part < 1.)
        .collect();
    let edges: Vec<f32> = std::iter::once(0.).chain(midnights.iter().copied()).chain(std::iter::once(1.)).collect();
    // A day under half its length has no room for its name.
    let days: Vec<(f32, f32, gpui::SharedString)> = edges
        .windows(2)
        .filter(|pair| (pair[1] - pair[0]) * 7. >= 0.5)
        .map(|pair| (pair[0], pair[1], at_week(pair[0]).format("%a").to_string().into()))
        .collect();
    let spend = (0..=12).map(|step| step as f32 / 12. * now).map(|when| (when, spent * (when / now).powf(1.6))).collect();
    let at_reset = spent / now;
    let projected = if at_reset > 1. { (now / spent, 1.) } else { (1., at_reset) };
    let outlook = if at_reset > 1. { format!("At this rate: runs out {}", at_week(projected.0).format("%a %H:%M")) } else { "At this rate: lasts the week".to_string() };
    let points = (week as i64 - pace_percent as i64).unsigned_abs();
    let (delta, apart) = if ahead {
        (format!("+{points}% ahead"), format!("{points}% ahead"))
    } else if week < pace_percent {
        (format!("{points}% under"), format!("{points}% under"))
    } else {
        ("on pace".to_string(), "on pace".to_string())
    };
    WeekPace {
        drawn,
        spent,
        pace,
        now,
        share,
        ahead,
        delta: delta.into(),
        said: format!("Weekly limit {week}% used, pace {pace_percent}% by now, {apart}").into(),
        midnights,
        days,
        spend,
        projected,
        outlook: outlook.into(),
        holding: holding.map(Into::into),
    }
}

/// The scene of this name, if it is one of the pace's.
pub fn named(name: &str) -> Option<fn(&mut Face)> {
    Some(match name {
        "rings-paced" => |face| single(face, 40, 50, false),
        "rings-ahead" => |face| single(face, 71, 50, true),
        // The card's week, take A then take B: ahead of the pace, then on it.
        "rings-ahead-harnesses" => |face| nested(face, 71, 50, true, Drawn::Bar),
        "rings-ahead-harnesses-curve" => |face| nested(face, 71, 50, true, Drawn::Curve),
        "rings-paced-harnesses" => |face| nested(face, 40, 50, false, Drawn::Bar),
        "rings-paced-harnesses-curve" => |face| nested(face, 40, 50, false, Drawn::Curve),
        _ => return None,
    })
}
