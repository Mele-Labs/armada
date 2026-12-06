//! The send-now walk: a message of his waits behind the turn a Job is running, and Send now stands beside Send. Its press and
//! its key (⇧⌘↵ with the caret in the box) both cut the turn off, so the message goes next. The key sends what is in the box
//! first. In a narrow box the button is its glyph alone. The mock Fleet's stand-in is the composer's own, which takes the
//! queued mark off his messages as the agent reading them would.

use super::{part, press_on, step, Screen, Step, Verb};

pub static STEPS: [Step; 9] = [
    press_on("His message waits behind the turn, and Send now stands beside Send", "row", "Audit the docs index", "button", "Send now"),
    step("Its tooltip says what it does, and its key", Verb::Hover, "button", "Send now"),
    step("A press cuts the turn off: the message is read and goes next", Verb::PressOn("button", "Send now"), "button", "Send"),
    step("With nothing queued the button is gone", Verb::Absent("button", "Send now"), "button", "Send"),
    part("Another message waits behind the turn", Screen::JobsInApp, "send-now", "row", "Audit the docs index"),
    press_on("Open the Job", "row", "Audit the docs index", "textbox", "Message"),
    step("More words, typed with the caret in the box", Verb::Type("Use the short index."), "textbox", "Message"),
    step("⇧⌘↵ sends them and cuts the turn off", Verb::Key("shift-cmd-enter"), "button", "Send"),
    step("Nothing waits now, so Send now is gone", Verb::Absent("button", "Send now"), "button", "Send"),
];
