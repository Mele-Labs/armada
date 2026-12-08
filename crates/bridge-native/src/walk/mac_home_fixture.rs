//! The native Mac Home fixture in the walk host.

use gpui::{App, Window};

use super::{press_on, step, Step, Verb};

#[path = "../../../armada-mac/src/home_fixture/mod.rs"]
mod fixture;

pub(super) static STEPS: &[Step] = &[
    step("Look across the workspace, Posts and Next sitting.", Verb::Widen(1440), "heading", "Home"),
    step("Hover over Open sitting to see the action highlight.", Verb::Hover, "button", "Open sitting"),
    press_on("Open the Sitting from Home.", "button", "Open sitting", "heading", "Sitting"),
    press_on("Return to the same Home.", "button", "Back to Home", "heading", "Home"),
    step("Tab to Open sitting.", Verb::Key("tab"), "button", "Open sitting"),
    step("Press Enter to open the same Sitting.", Verb::Key("enter"), "heading", "Sitting"),
];

pub(super) fn make(window: &mut Window, cx: &mut App) -> Result<super::stage::Stage, String> {
    let view = fixture::HomeFixture::create(cx)?;
    let keys = view.read(cx).focus.clone();
    keys.focus(window, cx);
    Ok(super::stage::Stage { view: view.into(), focus: super::stage::Focus { keys: keys.clone(), within: keys } })
}
