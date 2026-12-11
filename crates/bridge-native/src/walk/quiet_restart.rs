//! The quiet-restart walk: a Job's process ended in a turn and Fleet started it again with a continue the
//! thread does not show. Each restart is one quiet row, and the fourth inside five minutes says Fleet stopped.

use super::{press_on, step, Step, Verb};

pub static STEPS: [Step; 2] = [
    press_on("Each restart is one quiet row in the thread, with no message from Fleet", "row", "Audit the docs index", "region", "Process restarted"),
    step("The fourth end inside five minutes leaves the Job stopped, and the row says so", Verb::Look, "region", "Process stopped after 3 restarts"),
];
