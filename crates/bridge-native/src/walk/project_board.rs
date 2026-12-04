//! The Project tab's proposals walk: a panel a Job proposed, dashed with its name, Approve and Dismiss; a pinned command
//! a Job proposed; a pinned command that shows its line before its first run; Open decisions, settled from a field, with
//! one a Job proposed to settle; and the Settings tab's choice of what Jobs may change. On the mock project Shop.

use super::{step, Step, Verb};

pub static STEPS: [Step; 20] = [
    step("Needs you lists each proposal like any other item, under the Job's title", Verb::Lead("group", "Board"), "button", "Add order metrics, Add the panel Orders per hour to the Shop board?"),
    step("Pinned commands lead Checks and commands; a proposed one is a dashed row with the Job's name", Verb::Lead("group", "Board"), "button", "Approve the pinned command Clear the cache"),
    step("Run on a pinned command that asks first shows the exact line before it runs", Verb::Open("button", "Run Seed the shop"), "dialog", "Run Seed the shop?"),
    step("The line it runs", Verb::Look, "label", "npm run seed -- --products 50"),
    step("Run runs it, and from now on one press does", Verb::Gone, "button", "Run"),
    step("A Job proposed a live panel: it stands on the board in a dashed outline", Verb::Lead("group", "Board"), "region", "Orders per hour"),
    step("The chip names the Job that proposed it", Verb::Look, "label", "Proposed by Add order metrics"),
    step("Its body is the call it would make, what it reads from the answer, and how often", Verb::Look, "group", "GET http://localhost:4000/admin/orders/hourly, Reads every 5 minutes"),
    step("Approve puts it on the board; Dismiss takes it away", Verb::Look, "button", "Approve the panel Orders per hour"),
    step("Open decisions: each question, who noted it and when, and Settle", Verb::Lead("group", "Board"), "region", "Open decisions"),
    step("A Job proposed an outcome for this one: dashed, with the Job's name, Approve and Dismiss", Verb::Look, "button", "Approve settling Do guest carts expire after a day or a week?"),
    step("Settle opens a field under the question for the outcome", Verb::Open("button", "Settle Which payment provider takes refunds?"), "textbox", "Outcome of Which payment provider takes refunds?"),
    step("The outcome", Verb::Typed("The provider that took the payment"), "textbox", "Outcome of Which payment provider takes refunds?"),
    step("Enter settles it, and it goes behind Show settled", Verb::Key("enter"), "button", "Show settled"),
    step("Show settled lists what is settled, with its outcome", Verb::Open("button", "Show settled"), "listitem", "Which payment provider takes refunds?, The provider that took the payment"),
    step("Settings holds what Jobs may change on the Project tab", Verb::Open("tab", "Settings"), "radio", "Customize"),
    step("One choice per kind of change: Noting an open decision is added straight away, the rest ask", Verb::Lead("radiogroup", "Settings"), "button", "Panels and layout"),
    step("Each is Ask me, Add straight away or Not allowed", Verb::Open("button", "Pinned commands"), "menuitemcheckbox", "Not allowed"),
    step("Picked, it is in full colour with the modified dot", Verb::PressOn("menuitemcheckbox", "Not allowed"), "img", "Pinned commands set for this project"),
    step("Settling an open decision asks him, as a Job's settle is a proposal", Verb::Look, "button", "Settling an open decision"),
];
