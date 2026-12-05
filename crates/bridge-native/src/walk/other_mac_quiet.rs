//! The other-Mac quiet walk: a Job that runs on Air offers Pause and Snooze from its row's menu, as a Job here does,
//! since Fleet carries both to Air. Snooze for an hour takes it out of All Jobs, and Snoozed lists it with the quiet
//! glyph. The mock Fleet's stand-in is the Jobs list's own, which snoozes the record it holds.

use super::{press_on, step, Step, Verb};

/// The Job the walk quiets, which runs on Air (`crate::mock::AIR_JOBS`).
const ON_AIR: &str = "Fix the merge line freshness chip";

pub static STEPS: [Step; 8] = [
    step("A right press on a Job that runs on Air opens its menu. Pause is on", Verb::RightPress(ON_AIR), "menuitem", "Pause"),
    step("Snooze is on too. Fleet sends both to Air", Verb::Look, "menuitem", "Snooze"),
    step("Prioritise stays off, and says where the Job runs", Verb::Hover, "menuitem", "Prioritise"),
    press_on("Snooze opens its presets", "menuitem", "Snooze", "menuitem", "1 hour"),
    press_on("1 hour snoozes the Job, so it leaves All Jobs", "menuitem", "1 hour", "button", "By state"),
    step("Its row is gone", Verb::Absent("row", ON_AIR), "button", "By state"),
    step("The view button opens the views", Verb::Press, "button", "By state"),
    // The row and not its quiet glyph is ringed: the glyph is named by the hour, which this scenario's clock does not fix.
    step("Snoozed lists the Job, with Air's mark and the quiet glyph beside its state", Verb::Open("menuitemcheckbox", "Snoozed"), "row", ON_AIR),
];
