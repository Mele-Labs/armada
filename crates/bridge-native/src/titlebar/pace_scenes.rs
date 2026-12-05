//! The bar's scenes for the week's pace: the weekly ring on pace and ahead of it, and the table's rows with
//! the machine's own agent ahead. Fleet's reading goes through the same `usage_of` the live bar uses.

use super::face::{self, Face};
use super::pace::mark_of;
use super::scenes::harnesses_fixture;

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
        window("seven_day", week, 2 * 86_400 + 17 * 3600),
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
}

/// With the machine's own agent and two others beside it, the pace on the machine's own agent's weekly window.
fn nested(face: &mut Face, week: u32, pace_percent: u32, ahead: bool) {
    let (usage, now) = read(week, pace_percent, ahead);
    face.usage = face::usage_of(Some(&usage), now);
    face.downshift = None;
    let mark = mark_of(&usage);
    face.harnesses = harnesses_fixture();
    if let Some(own) = face.harnesses.first_mut() {
        own.week = own.week.take().map(|reading| reading.with_pace(mark));
    }
}

/// The scene of this name, if it is one of the pace's.
pub fn named(name: &str) -> Option<fn(&mut Face)> {
    Some(match name {
        "rings-paced" => |face| single(face, 40, 50, false),
        "rings-ahead" => |face| single(face, 71, 50, true),
        "rings-ahead-harnesses" => |face| nested(face, 71, 50, true),
        _ => return None,
    })
}
