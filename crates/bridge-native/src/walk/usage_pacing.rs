//! `usage-pacing`: Fleet paces the week's usage. The weekly ring on pace and then ahead of it, with the pace tick; the
//! table's row for an agent that is ahead; a Job Fleet holds for it, and the tooltip that says why and until when; and the
//! share and margin rows in Settings. On fixtures.

use super::{scene, Screen, Step, Target, Verb};

pub const NAME: &str = "usage-pacing";

const fn step(say: &'static str, verb: Verb, role: &'static str, name: &'static str) -> Step {
    Step { id: None, say, verb, target: Target { role, name } }
}

const fn press_on(say: &'static str, role: &'static str, name: &'static str, then_role: &'static str, then: &'static str) -> Step {
    step(say, Verb::PressOn(role, name), then_role, then)
}

const fn part(say: &'static str, screen: Screen, scenario: &'static str, role: &'static str, name: &'static str) -> Step {
    step(say, Verb::FreshIn(screen, scenario), role, name)
}

/// The title bar's meter, on pace and ahead of it.
const ON_PACE: &str = "5-hour limit 42%, Weekly limit 40%";
const AHEAD: &str = "5-hour limit 42%, Weekly limit 71%, ahead of pace";
const OWN_ROW: &str = "Agent CLI, 5-hour limit 42%, resets in 2h 14m, Weekly limit 71%, resets in 2d 17h, ahead of pace, 4 Jobs";
const HELD: &str = "Held: the week is ahead of pace, resumes 16:00";

pub static STEPS: &[Step] = &[
    // The ring.
    scene("The weekly ring at 40% with the week half gone: a tick marks where the pace is, and the ring is under it", "rings-paced", "button", ON_PACE),
    scene("At 71% the ring is ahead of the pace and the margin: it turns amber, the tick stays where the pace is, and the meter's name says so", "rings-ahead", "button", AHEAD),
    scene("With every agent drawn the arcs keep their colour: the weekly figure in the middle and the table's weekly cell take the amber", "rings-ahead-harnesses", "button", AHEAD),
    step("Hover opens the card", Verb::Hover, "button", AHEAD),
    step("The row for the agent that is ahead says so after its weekly cell", Verb::Look, "row", OWN_ROW),
    step("Esc shuts the card", Verb::Key("escape"), "button", AHEAD),
    // The Job.
    part("A Job Fleet holds while the week is ahead of its pace wears the plan's battery beside its state", Screen::Jobs, "usage-pacing", "img", HELD),
    step("Its tooltip says why and when it resumes. A turn he starts himself is never held", Verb::Hover, "img", HELD),
    // Settings.
    part("Settings", Screen::Settings, "jobs-many", "button", "Menu"),
    step("\u{2318}, opens Settings", Verb::Key("cmd-,"), "dialog", "Settings"),
    press_on("Plan: how much of the week Armada may use", "button", "Plan", "slider", "Weekly share slider"),
    step("The margin: how far past the pace the week may run before Fleet holds", Verb::Look, "slider", "Pace margin slider"),
    step("Esc closes Settings", Verb::Key("escape"), "button", "Menu"),
];
