//! The trust-this-job walk: a Job in auto asks to write past its slots, and its Permission card offers Trust this job
//! beside Reject once, outside the folder box, since it names no folder. Its tooltip says what stays refused.

use super::{press_on, step, Step, Verb};

pub static STEPS: [Step; 3] = [
    press_on("The Job asks to write to the Desktop, and Trust this job stands beside Reject once", "row", "Audit the docs index", "group", "Trust this job"),
    step("Its tooltip says it runs every call the Job asks for until it closes, and what stays refused", Verb::Hover, "group", "Trust this job"),
    step("The folder box below holds the answers that name a folder", Verb::Look, "group", "Always allow"),
];
