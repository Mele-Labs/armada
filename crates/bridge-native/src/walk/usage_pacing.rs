//! `usage-pacing`: Fleet paces the week's usage. The weekly ring on pace and then ahead of it, with the pace tick; the
//! card's week against its pace, how far ahead, when it runs out at this rate and what Fleet holds; the table's row for
//! an agent that is ahead; a Job Fleet holds for it, and the tooltip that says why and until when; and the share and
//! margin rows in Settings. On fixtures.
//!
//! The card's week comes in two takes, each a walk of its own on the same steps: `usage-pacing` draws it as a bar
//! from reset to reset, `usage-pacing-curve` as a curve of the week.

use super::{scene, Screen, Step, Target, Verb};

pub const NAME: &str = "usage-pacing";
pub const CURVE: &str = "usage-pacing-curve";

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
const OWN_ROW: &str = "Agent CLI, 5-hour limit 42%, resets in 2h 14m, Weekly limit 71%, resets in 3d 12h, ahead of pace, 4 Jobs";
const HELD: &str = "Held: the week is ahead of pace, resumes 16:00";

/// The card's week, ahead and on pace: the picture, and the lines under it.
const WEEK_AHEAD: &str = "Weekly limit 71% used, pace 50% by now, 21% ahead";
const WEEK_ON: &str = "Weekly limit 40% used, pace 50% by now, 10% under";
const RUNS_OUT: &str = "At this rate: runs out Sun 00:20";
const LASTS: &str = "At this rate: lasts the week";
const HOLDING: &str = "Holding 1 background Job until 16:00";

/// What differs between the takes: the scenes that draw the card's week, and what is said of its picture.
struct Take {
    ahead: &'static str,
    paced: &'static str,
    drawn: &'static str,
    under: &'static str,
}

const fn steps(take: Take) -> [Step; 18] {
    [
        // The ring.
        scene("The weekly ring at 40% with the week half gone: a tick marks where the pace is, and the ring is under it", "rings-paced", "button", ON_PACE),
        scene("At 71% the ring is ahead of the pace and the margin: it turns amber, the tick stays where the pace is, and the meter's name says so", "rings-ahead", "button", AHEAD),
        scene("With every agent drawn the arcs keep their colour: the weekly figure in the middle and the table's weekly cell take the amber", take.ahead, "button", AHEAD),
        // The card.
        step("Hover opens the card, the week at its head", Verb::Hover, "button", AHEAD),
        step(take.drawn, Verb::Look, "img", WEEK_AHEAD),
        step("At the rate the week has been spent, it runs out before the reset", Verb::Look, "label", RUNS_OUT),
        step("What Fleet does about it: the Job it holds, until the time that Job's row says", Verb::Look, "label", HOLDING),
        step("The row for the agent that is ahead says so after its weekly cell", Verb::Look, "row", OWN_ROW),
        scene(take.under, take.paced, "img", WEEK_ON),
        step("At this rate the week lasts to the reset, and Fleet holds nothing", Verb::Look, "label", LASTS),
        step("Esc shuts the card", Verb::Key("escape"), "button", ON_PACE),
        // The Job.
        part("A Job Fleet holds while the week is ahead of its pace wears the plan's battery beside its state", Screen::Jobs, "usage-pacing", "img", HELD),
        step("Its tooltip says why and when it resumes. A turn he starts himself is never held", Verb::Hover, "img", HELD),
        // Settings.
        part("Settings", Screen::Settings, "jobs-many", "button", "Menu"),
        step("\u{2318}, opens Settings", Verb::Key("cmd-,"), "dialog", "Settings"),
        press_on("Plan: how much of the week Armada may use", "button", "Plan", "slider", "Weekly share slider"),
        step("The margin: how far past the pace the week may run before Fleet holds", Verb::Look, "slider", "Pace margin slider"),
        step("Esc closes Settings", Verb::Key("escape"), "button", "Menu"),
    ]
}

/// Take A, the week bar.
pub static STEPS: [Step; 18] = steps(Take {
    ahead: "rings-ahead-harnesses",
    paced: "rings-paced-harnesses",
    drawn: "A bar from reset to reset, filled to what is spent, the pace's mark across it: the stretch past the mark is amber, 21% ahead",
    under: "On pace the same card: the fill stops short of the mark, 10% under, in the plain hue",
});

/// Take B, the week curve.
pub static CURVE_STEPS: [Step; 18] = steps(Take {
    ahead: "rings-ahead-harnesses-curve",
    paced: "rings-paced-harnesses-curve",
    drawn: "A curve of the week: spend so far solid, the pace the diagonal, the rate dotted on from now, and amber where spend is over the pace, 21% ahead",
    under: "On pace the same card: the line stays under the diagonal, 10% under, and the dotted rate ends under the top at the reset",
});
