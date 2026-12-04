//! The System block on a project of two repositories: a frame for each, its database and stub inside it, the call from one to the
//! other drawn across. On the mock project of two repositories in `project_board/system/mock.rs`.

use super::{step, Step, Verb};

pub static STEPS: [Step; 5] = [
    step("Each repository is a frame, named in the band across its top", Verb::Look, "group", "billing-app"),
    step("Its database and its stub stand inside its frame", Verb::Look, "button", "PostgreSQL, store, in billing-app"),
    step("The other repository has its own frame, below the one that calls it", Verb::Look, "group", "rate-api"),
    step("Its PostgreSQL stands in its own frame, so the two read as two", Verb::Look, "button", "PostgreSQL, store, in rate-api"),
    step("Pressing the app lights its links, the call down into the other repository among them", Verb::Press, "button", "Billing app, service, in billing-app"),
];
