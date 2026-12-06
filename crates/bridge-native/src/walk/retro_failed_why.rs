//! A done card whose retro could not be written, on `done-card`: the line says Fleet's reason after the words.

use super::{press_on, step, Step, Verb};

const LINE: &str = "The retro could not be written: the answer would not read: not a readable a retro: trailing characters at line 3 column 1";

pub static STEPS: [Step; 2] = [
    press_on("A Job that said it is done holds a done card", "row", "Rename the Bays tab", "status", LINE),
    step("Its retro could not be written, and the line says why in Fleet's words", Verb::Look, "status", LINE),
];
