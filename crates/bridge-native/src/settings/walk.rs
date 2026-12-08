//! `native-settings`: the overlay opened each way, searched, and each kind of control used, on the mock Fleet in
//! `mock.rs`. Its rows are Classic's mock settings, so the shots compare against Classic's on the same values.

use super::gateway::MOCK_OTHER_LINK;
use crate::walk::{Step, Target, Verb};

const fn step(say: &'static str, verb: Verb, role: &'static str, name: &'static str) -> Step {
    Step { id: None, say, verb, target: Target { role, name } }
}

const fn press_on(say: &'static str, role: &'static str, name: &'static str, then_role: &'static str, then: &'static str) -> Step {
    step(say, Verb::PressOn(role, name), then_role, then)
}

/// `native-settings-no-funnel`: Macs on a Mac Tailscale Funnel does not serve, so phones and the other Macs both
/// wait on the tunnel.
pub const NO_FUNNEL: &str = "native-settings-no-funnel";

pub static NO_FUNNEL_STEPS: &[Step] = &[
    step("⌘, opens Settings", Verb::Key("cmd-,"), "dialog", "Settings"),
    press_on("Account: this Mac, its tunnel, then every Mac and phone that reaches it", "button", "Account", "region", "Tunnel"),
    step("With no Funnel, phones and the other Macs both wait on the tunnel, and its press is Set up tunnel", Verb::Look, "button", "Set up tunnel"),
    press_on("A press downloads cloudflared and waits on the sign-in, and the one press opens Cloudflare's page", "button", "Set up tunnel", "button", "Open Cloudflare sign-in"),
    step("Once he has signed in there, phones and the other Macs reach this Mac at the tunnel's address", Verb::Later(5500), "button", "Copy address"),
    step("Esc closes Settings", Verb::Key("escape"), "button", "Menu"),
    step("Opened again later, a tunnel that dropped says since when and why, and Set up tunnel signs in again", Verb::Key("cmd-,"), "button", "Set up tunnel"),
    step("Esc closes Settings, and the keys go back", Verb::Key("escape"), "button", "Menu"),
];

/// `native-settings-keys-stay-in-text`: a letter typed into a box on Workflows is typed there, and the keys stay in it.
pub const KEYS_STAY_IN_TEXT: &str = "native-settings-keys-stay-in-text";

pub static KEYS_STAY_IN_TEXT_STEPS: &[Step] = &[
    step("\u{2318}, opens Settings", Verb::Key("cmd-,"), "dialog", "Settings"),
    press_on("Workflows: every workflow Fleet runs", "button", "Workflows", "group", "Shipped with Armada"),
    press_on("A press on a workflow draws it", "button", "prototype", "textbox", "Tell an agent what to change"),
    press_on("A press goes into the box that asks an agent", "textbox", "Tell an agent what to change", "textbox", "Tell an agent what to change"),
    step("F typed in it lands in it", Verb::Typed("f"), "textbox", "Tell an agent what to change"),
    step("A second F follows the first: the box reads ff, and the keys never left", Verb::Typed("f"), "textbox", "Tell an agent what to change"),
];

/// `native-settings-macs-setup`: Macs on a Mac nothing is set up on. One card press runs the setup, and Find my
/// Mac waits for the other Mac, with a link to pair by instead.
pub const MACS_SETUP: &str = "native-settings-macs-setup";

pub static MACS_SETUP_STEPS: &[Step] = &[
    step("⌘, opens Settings", Verb::Key("cmd-,"), "dialog", "Settings"),
    press_on("Account: nothing set up yet, two ways to start", "button", "Account", "button", "Find my Mac"),
    press_on("Find my Mac turns the Gateway on and signs in to Cloudflare", "button", "Find my Mac", "button", "Open it again"),
    step("Once he has signed in, the tunnel is made and it waits", Verb::Later(12000), "status", "Waiting for your other Mac"),
    press_on("A link pairs them instead", "button", "Pair with a link instead", "button", "Claim"),
    step("Esc closes Settings", Verb::Key("escape"), "button", "Menu"),
];

/// `native-settings-macs-phone`: Pair a phone on the Devices card. The link and its QR code, the phone's claim, and
/// Confirm putting the phone in the list.
pub const MACS_PHONE: &str = "native-settings-macs-phone";

pub static MACS_PHONE_STEPS: &[Step] = &[
    step("⌘, opens Settings", Verb::Key("cmd-,"), "dialog", "Settings"),
    press_on("Account: Devices has Pair a Mac and Pair a phone", "button", "Account", "button", "Pair a phone"),
    press_on("Pair a phone: a QR code for the camera, and the link", "button", "Pair a phone", "img", "QR code for the pairing link"),
    step("The link, with Copy link and how long it has left", Verb::Look, "button", "Copy link"),
    step("The phone opens it and waits on Confirm here", Verb::Later(4500), "button", "Confirm"),
    press_on("Confirm pairs it, and the panel closes", "button", "Confirm", "button", "Unpair iPhone 15"),
    step("The phone is in the list, with Unpair", Verb::Wheel("region", "Devices", 600), "button", "Unpair iPhone 15"),
    step("Esc closes Settings", Verb::Key("escape"), "button", "Menu"),
];

/// `native-settings-pages`: each Settings page drawn as split rows, one step a page, then a project's own values beside every project's.
pub const PAGES: &str = "native-settings-pages";

pub static PAGES_STEPS: &[Step] = &[
    step("⌘, opens Settings", Verb::Key("cmd-,"), "dialog", "Settings"),
    press_on("Pull requests: how work lands, per project", "button", "Pull requests", "button", "Pull requests"),
    press_on("Starting Jobs: Jobs that Jobs start, per project", "button", "Starting Jobs", "button", "Starting Jobs"),
    press_on("Look: the look, per project", "button", "Look", "button", "Look"),
    press_on("Prompts: the Drone's prompts", "button", "Prompts", "button", "Prompts"),
    press_on("Harness: the agent program", "button", "Harness", "button", "Harness"),
    press_on("Timeouts: how long Fleet waits", "button", "Timeouts", "button", "Timeouts"),
    press_on("Retention: what Fleet keeps, and for how long", "button", "Retention", "button", "Retention"),
    press_on("Plan: stepping down on the weekly plan", "button", "Plan", "button", "Plan"),
    press_on("Machine: this Mac's name", "button", "Machine", "button", "Machine"),
    press_on("Account: the sign-in app", "button", "Account", "button", "Account"),
    press_on("Features: switches and folders", "button", "Features", "button", "Features"),
    press_on("Spacing: density", "button", "Spacing", "button", "Spacing"),
    press_on("Time: how stamps are written", "button", "Time", "button", "Time"),
    press_on("Editor: where code opens", "button", "Editor", "button", "Editor"),
    press_on("Terminal: which terminal opens", "button", "Terminal", "button", "Terminal"),
    press_on("Links: where pull requests open", "button", "Links", "button", "Links"),
    press_on("Ways of working: Take Jobs in and Answer Jobs side by side where the page is wide", "button", "Ways of working", "region", "Answer Jobs"),
    press_on("Theme: the theme and the theme mods in two columns", "button", "Theme", "region", "Theme"),
    step("\u{2318}P opens the picker", Verb::Key("cmd-p"), "menu", "Editing"),
    step("\u{2193} twice and Enter pick Storefront", Verb::Keys(&["down", "down", "enter"]), "combobox", "Editing Storefront"),
    press_on("Pull requests under a project: its own value beside every project's", "button", "Pull requests", "radiogroup", "Merging for Storefront"),
    step("Esc closes Settings", Verb::Key("escape"), "button", "Menu"),
];

/// `native-settings-meter`: a figure that slides is one meter you drag or type. Plan's "Offer a lower default at":
/// hover says how, a drag and the arrows move it, a click types 65, Save keeps it and Reset puts it back.
pub const METER: &str = "native-settings-meter";

pub static METER_STEPS: &[Step] = &[
    step("\u{2318}, opens Settings", Verb::Key("cmd-,"), "dialog", "Settings"),
    press_on("Plan: one meter holds the figure, its unit and its most", "button", "Plan", "slider", "Offer a lower default at slider"),
    step("Hovering it says how it takes a value", Verb::Hover, "slider", "Offer a lower default at slider"),
    step("Dragging across sets the value by where the pointer is", Verb::DragBy("slider", "Offer a lower default at slider", -100, 0), "slider", "Offer a lower default at slider"),
    step("\u{2192} steps one, and Shift with it ten", Verb::Keys(&["right", "right", "right", "shift-right"]), "slider", "Offer a lower default at slider"),
    press_on("A click without a drag types: the figure is the field, the fill stays behind it", "slider", "Offer a lower default at slider", "textbox", "Offer a lower default at"),
    step("\u{2318}A takes what is there", Verb::Key("cmd-a"), "textbox", "Offer a lower default at"),
    step("65 replaces it", Verb::Typed("65"), "textbox", "Offer a lower default at"),
    step("Enter ends the typing and the keys stay on the meter; Save keeps the figure", Verb::Key("enter"), "button", "Save Offer a lower default at"),
    press_on("Saved: the Changed chip stands, and Reset puts back what ships", "button", "Save Offer a lower default at", "button", "Reset to 80%: Offer a lower default at"),
    press_on("Reset puts it back to 80", "button", "Reset to 80%: Offer a lower default at", "slider", "Offer a lower default at slider"),
    step("Esc closes Settings", Verb::Key("escape"), "button", "Menu"),
];

/// `native-settings-limits`: Settings › Limits as tiles, group by group, then a count stepped and put back.
pub const LIMITS: &str = "native-settings-limits";

pub static LIMITS_STEPS: &[Step] = &[
    step("⌘, opens Settings", Verb::Key("cmd-,"), "dialog", "Settings"),
    press_on("Limits: a band in the page's hue, then tiles in groups", "button", "Limits", "heading", "At once"),
    step("Memory and disk: sizes typed with their unit inside", Verb::Wheel("region", "Limits", 330), "heading", "Memory and disk"),
    step("Agents: a switch among the figures", Verb::Wheel("region", "Limits", 440), "heading", "Agents"),
    step("Its switch, among the figures", Verb::Wheel("region", "Limits", 700), "switch", "Tell a Job its context is large"),
    step("Ports", Verb::Wheel("region", "Limits", 900), "heading", "Ports"),
    step("The page ends at Ports", Verb::Wheel("region", "Limits", 3000), "heading", "Ports"),
    step("Back at the top, a count has Fewer and More either side of its figure", Verb::Wheel("region", "Limits", -3000), "button", "More Drones at once"),
    press_on("More steps Drones at once and saves it", "button", "More Drones at once", "status", "Drones at once: 4"),
    press_on("Reset puts back what ships, and what was beside the figure goes", "button", "Reset: Drones at once", "status", "Drones at once: 2"),
    step("Esc closes Settings", Verb::Key("escape"), "button", "Menu"),
];

/// `native-settings-tuning`: Settings › Tuning, the values no other page shows, as tiles by area, then a changed value put back.
pub const TUNING: &str = "native-settings-tuning";

pub static TUNING_STEPS: &[Step] = &[
    step("⌘, opens Settings", Verb::Key("cmd-,"), "dialog", "Settings"),
    press_on("Tuning: a band in the page's hue, then tiles in areas", "button", "Tuning", "heading", "Agents"),
    step("A changed value is in the accent, with what ships and a Reset beside it", Verb::PressOn("group", "Repair time limit"), "button", "Reset: Repair time limit"),
    step("GitHub: seconds and minutes typed with their unit inside", Verb::Lead("region", "Tuning"), "heading", "GitHub"),
    step("Autopilot: a wait and a count, the count with Fewer and More either side of its figure", Verb::Lead("region", "Tuning"), "heading", "Autopilot"),
    step("Disk: sizes and hours", Verb::Lead("region", "Tuning"), "heading", "Disk"),
    step("History: days, and counts of Sessions", Verb::Lead("region", "Tuning"), "heading", "History"),
    step("Bridge: the waits and counts Bridge keeps itself, and the volume of its sounds", Verb::Lead("region", "Tuning"), "heading", "Bridge"),
    step("Back at the top", Verb::Lead("region", "Tuning"), "heading", "Agents"),
    press_on("Reset puts back what ships, and what was beside the figure goes", "button", "Reset: Repair time limit", "textbox", "Repair time limit"),
    step("Esc closes Settings", Verb::Key("escape"), "button", "Menu"),
];

/// `native-settings-macs-claim`: the other Mac claims while Macs is open here, and its Confirm turns up without
/// reopening Settings.
pub const MACS_CLAIM: &str = "native-settings-macs-claim";

pub static MACS_CLAIM_STEPS: &[Step] = &[
    step("⌘, opens Settings", Verb::Key("cmd-,"), "dialog", "Settings"),
    press_on("Account: no claim from the other Mac yet", "button", "Account", "list", "Devices"),
    step("The other Mac claims while the page is open", Verb::Later(5000), "button", "Confirm Mac Pro"),
    step("Its row turns up with Confirm, and Settings was never reopened", Verb::Wheel("region", "Devices", 600), "button", "Confirm Mac Pro"),
    step("Esc closes Settings", Verb::Key("escape"), "button", "Menu"),
];

/// `native-settings-macs-build`: two Macs run other builds. Update moves the older one onto this Mac's build, and Forget
/// stays on a menu the keys open.
pub const MACS_BUILD: &str = "native-settings-macs-build";

pub static MACS_BUILD_STEPS: &[Step] = &[
    step("⌘, opens Settings", Verb::Key("cmd-,"), "dialog", "Settings"),
    press_on("Account: a Mac on an older build and one on a newer build, each edged in amber", "button", "Account", "list", "Devices"),
    step("Update takes the place of Forget on both rows", Verb::Wheel("region", "Devices", 600), "button", "Update Mac mini"),
    press_on("Update moves Mac mini onto this Mac's build", "button", "Update Mac mini", "button", "Updating Mac mini"),
    step("Once the list reads it on the same build, its row is linked", Verb::Later(5500), "button", "Forget Mac mini"),
    step("Tab goes on to Mac Pro, which runs a newer build", Verb::Key("tab"), "button", "Update this Mac onto Mac Pro"),
    step("Shift+F10 opens its menu: Forget stays one key away", Verb::Key("shift-f10"), "menuitem", "Forget Mac Pro"),
    step("Esc shuts the menu, and the keys go back to the press", Verb::Key("escape"), "button", "Update this Mac onto Mac Pro"),
    step("Esc closes Settings", Verb::Key("escape"), "button", "Menu"),
];

/// `native-settings-macs-models`: Macs and Models laid out across the overlay's width.
pub const MACS_MODELS: &str = "native-settings-macs-models";

pub static MACS_MODELS_STEPS: &[Step] = &[
    step("⌘, opens Settings", Verb::Key("cmd-,"), "dialog", "Settings"),
    press_on("Account: This Mac and Tunnel are on the left and Devices on the right", "button", "Account", "list", "Devices"),
    press_on("Models: each row is a name, its version and a plain switch", "button", "Models", "region", "Default models"),
    press_on("A press on a row picks it and gives the list the keys", "button", "Fable", "article", "Fable"),
    step("↓ picks Sonnet: its detail and the default models fill the right side", Verb::Key("down"), "article", "Sonnet"),
    step("Esc closes Settings", Verb::Key("escape"), "button", "Menu"),
];

/// `native-settings-macs-long`: names and an address far wider than their cards.
pub const MACS_LONG: &str = "native-settings-macs-long";

pub static MACS_LONG_STEPS: &[Step] = &[
    step("⌘, opens Settings", Verb::Key("cmd-,"), "dialog", "Settings"),
    press_on("Account: a name stops in an ellipsis at the edge of its card, and a tooltip holds the whole name", "button", "Account", "list", "Devices"),
    step("The tunnel's address stops in an ellipsis on its own line, and Copy address copies all of it", Verb::Look, "button", "Copy address"),
    step("A Mac found nearby stops in an ellipsis too, with its chip and its Pair in their columns", Verb::Look, "list", "Found Macs"),
    press_on("Pair a phone: its link stops on one line, and Copy link copies all of it", "button", "Pair a phone", "button", "Copy link"),
    press_on("Pair a Mac: its link stops on one line too", "button", "Pair a Mac", "textbox", "Paste the link from your other Mac"),
    step("Esc closes Settings", Verb::Key("escape"), "button", "Menu"),
];

/// `native-nearby-macs`: his other Macs found on this network and on his account, each with where it is reached and a
/// Pair. Pair on the one nearby asks it with no link, and its row waits on Confirm; the one only on his account refuses.
/// A Mac on an older build has Pair off, and one his store lists pairs at once.
pub const MACS_NEARBY: &str = "native-nearby-macs";

pub static MACS_NEARBY_STEPS: &[Step] = &[
    step("⌘, opens Settings", Verb::Key("cmd-,"), "dialog", "Settings"),
    press_on("Account: the paired Macs come first", "button", "Account", "list", "Devices"),
    step("Work MacBook is paired and on this network, so it carries a green Nearby", Verb::Wheel("region", "Devices", 600), "label", "Work MacBook is nearby"),
    step("Found Macs follow: one on this network, one on his account, one asleep, each with one chip and a Pair", Verb::Look, "list", "Found Macs"),
    step("Pair is off while a Mac is asleep, and its tooltip says why", Verb::Hover, "button", "Pair Old iMac"),
    press_on("Pair on the Mac nearby asks it, with no link: its row waits on Confirm and shows the four digits", "button", "Pair Office iMac", "img", "Confirm on Office iMac if it shows 4821."),
    press_on("The Mac only on his account does not answer, and the Gateway's sentence stands under its row", "button", "Pair MacBook Pro", "alert", "MacBook Pro did not answer. Check Armada is open there, then press Pair again."),
    step("Tab goes on to the next Pair", Verb::Key("tab"), "button", "Pair Old iMac"),
    step("Studio mini runs an older build and updates on itself: its row says so in amber and its Pair is off", Verb::Look, "label", "Studio mini runs an older build. Update Armada on it to pair."),
    step("The tooltip on its Pair says why", Verb::Hover, "button", "Pair Studio mini"),
    press_on("Home laptop is one his store lists: Pair pairs it at once, with no Confirm, and the keys go to its Forget", "button", "Pair Home laptop", "button", "Forget Home laptop"),
    step("Den iMac is only in his store and has no tunnel: its Pair pairs it the same way", Verb::Wheel("region", "Devices", 900), "button", "Pair Den iMac"),
    step("Esc closes Settings", Verb::Key("escape"), "button", "Menu"),
];

/// `native-layout-time`: what Layout and Time set, read on the app behind Settings.
pub const LAYOUT_TIME: &str = "native-layout-time";

pub static LAYOUT_TIME_STEPS: &[Step] = &[
    step("⌘, opens Settings", Verb::Key("cmd-,"), "dialog", "Settings"),
    press_on("Layout lists each panel and place with its switch", "button", "Layout", "region", "Layout"),
    step("A Job's panels are not listed: Done and Open went into the Plan tab", Verb::Absent("switch", "Done"), "switch", "Merge queue"),
    press_on("Off hides the merge queue", "switch", "Merge queue", "switch", "Merge queue"),
    press_on("Time: how every stamp is written", "button", "Time", "region", "Time"),
    press_on("24-hour clock off writes the 12-hour clock", "switch", "24-hour clock", "switch", "24-hour clock"),
    step("Esc closes Settings", Verb::Key("escape"), "button", "Menu"),
    step("The merge queue is gone from the foot of the window", Verb::Absent("region", "Merge queue"), "button", "Menu"),
    step("A press opens a Job", Verb::Press, "row", "Fix the merge line freshness chip"),
    press_on("Its column's + lists what it offers: Plan, which holds what Done and Open did", "button", "Add tab: Job column", "menuitem", "Plan"),
    step("Done is not offered", Verb::Absent("menuitem", "Done"), "menuitem", "Plan"),
    step("Esc shuts the menu", Verb::Key("escape"), "button", "Add tab: Job column"),
    step("A press on its band folds Needs you", Verb::Press, "button", "Needs you"),
    step("A press in the thread gives it the keys", Verb::Press, "region", "Thread"),
    step("Up the thread, each stamp is on the 12-hour clock", Verb::Keys(&["pageup", "pageup", "pageup"]), "region", "Thread"),
];

/// `native-hidden-and-off`: a tab and the merge queue hidden from a right press, Quizzes switched off, and each
/// brought back from Settings › Hidden and off.
pub const HIDDEN: &str = "native-hidden-and-off";

pub static HIDDEN_STEPS: &[Step] = &[
    // The merge queue is drawn under the Jobs list, so it is hidden before a Job is opened.
    step("A right press on the merge queue offers Hide merge queue", Verb::RightOpen("region", "Merge queue"), "menuitem", "Hide merge queue"),
    press_on("Hide takes it from the foot of the window", "menuitem", "Hide merge queue", "row", "Fix the merge line freshness chip"),
    step("The merge queue is gone", Verb::Absent("region", "Merge queue"), "row", "Fix the merge line freshness chip"),
    press_on("A Job with a workflow", "row", "Fix the merge line freshness chip", "button", "Add tab: Done"),
    press_on("Its column's + offers Workflow", "button", "Add tab: Done", "menuitem", "Workflow"),
    press_on("Workflow opens as a tab", "menuitem", "Workflow", "tab", "Job column: Workflow"),
    step("A right press on the tab offers Hide Workflow", Verb::RightOpen("tab", "Job column: Workflow"), "menuitem", "Hide Workflow"),
    press_on("Hide takes Workflow off every Job's panes", "menuitem", "Hide Workflow", "button", "Add tab: Done"),
    step("Its tab is gone", Verb::Absent("tab", "Job column: Workflow"), "button", "Add tab: Done"),
    step("⌘, opens Settings", Verb::Key("cmd-,"), "dialog", "Settings"),
    press_on("Features", "button", "Features", "switch", "Quizzes"),
    press_on("Quizzes off", "switch", "Quizzes", "switch", "Quizzes"),
    press_on("Hidden and off lists what is hidden and what is switched off", "button", "Hidden and off", "region", "Hidden"),
    step("Workflow under Job tabs, each row with its state and Show", Verb::Look, "list", "Job tabs"),
    step("The merge queue under Cockpit panels", Verb::Look, "button", "Show Merge queue"),
    step("Quizzes under Features, with Switch on", Verb::Look, "button", "Switch on Quizzes"),
    press_on("Show brings Workflow back", "button", "Show Workflow", "button", "Show Merge queue"),
    press_on("Show brings the merge queue back", "button", "Show Merge queue", "label", "Nothing is hidden."),
    press_on("Switch on brings Quizzes back", "button", "Switch on Quizzes", "label", "Nothing is switched off."),
    step("Esc closes Settings", Verb::Key("escape"), "button", "Add tab: Done"),
    press_on("The column's + offers Workflow again", "button", "Add tab: Done", "menuitem", "Workflow"),
];

/// `native-ways`: the first-run screen played by keys, then Settings › Ways of working with each way picked in turn.
pub const WAYS: &str = "native-ways";

pub static WAYS_STEPS: &[Step] = &[
    step("The first time the app opens, a screen asks how he likes to work with Jobs, over everything", Verb::Look, "dialog", "How do you like to work with Jobs?"),
    step("Two rows of cards: how he takes Jobs in, then how he answers them. Read and Type are chosen", Verb::Look, "radiogroup", "Take Jobs in"),
    step("→ chooses the next card in the row: Look", Verb::Key("right"), "radio", "Look"),
    step("→ again: Listen, which brings its Hear a sample press", Verb::Key("right"), "button", "Hear a sample"),
    press_on("Hear a sample speaks a sentence in the Mac's voice, and says so while it does", "button", "Hear a sample", "status", "Speaking"),
    step("Tab goes on from the press to the next row", Verb::Key("tab"), "radiogroup", "Answer Jobs"),
    step("→ twice chooses Buttons", Verb::Keys(&["right", "right"]), "radio", "Buttons"),
    step("Tab reaches Start", Verb::Key("tab"), "button", "Start"),
    step("Return presses Start: both choices are saved, and the screen goes", Verb::Key("enter"), "button", "Menu"),
    step("⌘, opens Settings", Verb::Key("cmd-,"), "dialog", "Settings"),
    press_on("Ways of working is first under Bridge, with the same two rows of cards, smaller", "button", "Ways of working", "region", "Take Jobs in"),
    step("The choices made at first run stand: Listen, with its options under the row", Verb::Look, "group", "Listen options"),
    press_on("A press on a card saves at once. Read: the options under the row are its", "radio", "Read", "group", "Read options"),
    step("The ways not chosen fold into one line each under Also set, with what they are set to", Verb::Look, "group", "Also set"),
    press_on("A press on a chip opens that way's options", "button", "Open Look options", "group", "Look options"),
    press_on("Results open on: a picture for every result, only for screen work, or a walk for anything visible", "radio", "Pictures only for screen work", "radio", "Pictures only for screen work"),
    press_on("A press on the chosen card brings its own options back, and gives the row the keys", "radio", "Read", "group", "Read options"),
    step("→ chooses the next way and saves it: Look", Verb::Key("right"), "group", "Look options"),
    step("→ again: Listen", Verb::Key("right"), "group", "Listen options"),
    press_on("Listen: three switches for what is read aloud", "switch", "Progress at each step", "switch", "Progress at each step"),
    press_on("Voice opens the voices the Mac has, Premium first", "combobox", "Voice", "menuitemcheckbox", "Zoe (en-US)"),
    press_on("A voice picked is saved at once", "menuitemcheckbox", "Zoe (en-US)", "combobox", "Voice"),
    press_on("Hear a sample speaks the sentence in that voice", "button", "Hear a sample", "status", "Speaking"),
    press_on("Under Answer Jobs, a press on Buttons opens its options", "radio", "Buttons", "switch", "Answer in words too"),
    step("Buttons has one switch: a box for words under a question's options", Verb::Hover, "switch", "Answer in words too"),
    press_on("Off takes the box away", "switch", "Answer in words too", "switch", "Answer in words too"),
    press_on("Talk shows the engine in force, whether the microphone is on for Armada Voice, and Whisper", "radio", "Talk", "group", "Talk options"),
    step("The microphone says why it is off, with the press that fixes it", Verb::Wheel("group", "Talk options", 400), "button", "Open Microphone settings"),
    press_on("Whisper comes down only when he presses Install", "button", "Install Whisper", "progressbar", "Installing Whisper"),
    press_on("Look again, to ask for a choice Fleet refuses", "radio", "Look", "group", "Look options"),
    press_on("A choice Fleet refuses is put back, and says why", "radio", "Pictures side by side, whole only", "alert", "`pictures_whole` is not a choice of `look_questions`"),
    step("Esc closes Settings", Verb::Key("escape"), "button", "Menu"),
];

/// `native-delete-project`: the picker's Delete on the project being edited, its confirm, and the fall back to Every project.
pub const DELETE_PROJECT: &str = "native-delete-project";

pub static DELETE_PROJECT_STEPS: &[Step] = &[
    step("\u{2318}, opens Settings editing every project", Verb::Key("cmd-,"), "combobox", "Editing Every project"),
    step("\u{2318}P opens the picker", Verb::Key("cmd-p"), "menu", "Editing"),
    step("Every project has no Delete", Verb::Absent("menuitem", "Delete Armada"), "menuitem", "New project"),
    step("\u{2193} twice and Enter pick Storefront", Verb::Keys(&["down", "down", "enter"]), "combobox", "Editing Storefront"),
    step("\u{2318}P again: under New project, Delete Storefront", Verb::Key("cmd-p"), "menuitem", "Delete Storefront"),
    step("Only the project being edited has a Delete", Verb::Absent("menuitem", "Delete Armada"), "menuitem", "Armada"),
    press_on("Delete Storefront asks first, naming its tasks", "menuitem", "Delete Storefront", "dialog", "Delete Storefront? Its 4 tasks go with it."),
    step("The keys start on Cancel; Tab goes to Delete", Verb::Key("tab"), "button", "Delete"),
    step("Esc cancels, and Storefront is still edited", Verb::Key("escape"), "combobox", "Editing Storefront"),
    step("\u{2318}P opens the picker again", Verb::Key("cmd-p"), "menuitem", "Delete Storefront"),
    press_on("Delete Storefront asks again", "menuitem", "Delete Storefront", "dialog", "Delete Storefront? Its 4 tasks go with it."),
    step("Tab, Enter: Fleet deletes it, and the picker is on Every project", Verb::Keys(&["tab", "enter"]), "combobox", "Editing Every project"),
    step("\u{2318}P: Storefront is gone from the picker", Verb::Key("cmd-p"), "menuitem", "Armada"),
    step("Storefront's row went with it", Verb::Absent("menuitem", "Storefront"), "menuitem", "Pricing"),
    press_on("Pricing is another Mac's copy", "menuitem", "Pricing", "combobox", "Editing Pricing"),
    step("\u{2318}P: that Mac keeps it, so it has no Delete", Verb::Key("cmd-p"), "menuitem", "New project"),
    step("No Delete Pricing under New project", Verb::Absent("menuitem", "Delete Pricing"), "menuitem", "New project"),
    step("Esc shuts the picker", Verb::Key("escape"), "combobox", "Editing Pricing"),
];

/// `native-merge-project`: the picker's Merge on this Mac's Pricing beside mac-air's copy, the share switch it waits on, and the merge.
pub const MERGE_PROJECT: &str = "native-merge-project";

pub static MERGE_PROJECT_STEPS: &[Step] = &[
    step("\u{2318}, opens Settings editing every project", Verb::Key("cmd-,"), "combobox", "Editing Every project"),
    step("\u{2318}P opens the picker, each project with its Mac", Verb::Key("cmd-p"), "menu", "Editing"),
    press_on("Pricing is this Mac's own", "menuitem", "Pricing", "combobox", "Editing Pricing"),
    step("\u{2318}P again: its acts open beside it, Merge first", Verb::Key("cmd-p"), "menuitem", "Merge with Pricing on mac-air"),
    press_on("Merge asks which stays, and what comes over", "menuitem", "Merge with Pricing on mac-air", "dialog", "Merge the two Pricing projects"),
    step("Merge waits until Pricing is shared", Verb::Key("tab"), "switch", "Share with your other Macs"),
    press_on("Sharing it turns Merge on", "switch", "Share with your other Macs", "button", "Merge"),
    press_on("Merge makes the two one, and Pricing stays edited", "button", "Merge", "combobox", "Editing Pricing"),
];

/// `native-take`: a copy Armada has changed since it began, and choosing what to take from Armada's lanes beside its own.
pub const TAKE: &str = "native-take";

pub static TAKE_STEPS: &[Step] = &[
    step("\u{2318}, opens Settings over the app", Verb::Key("cmd-,"), "dialog", "Settings"),
    press_on("Workflows lists every workflow Fleet runs", "button", "Workflows", "group", "Shipped with Armada"),
    step("armada's copy of feature wears the band, with Choose what to take", Verb::PressWithin("group", "armada repository", "feature"), "button", "Choose what to take"),
    press_on("It opens Armada's lanes beside yours, where the canvas was", "button", "Choose what to take", "region", "Choose what to take"),
    step("Stacked: side by side, each lane would draw at 0.39 of its size", Verb::Look, "group", "Armada's lanes"),
    step("Under both sides, a row names each mark, then Take and Cancel", Verb::Wheel("heading", "Armada's", 700), "button", "Take"),
    step("Back up: Armada's marks Propose, Walk and Refine", Verb::Wheel("heading", "Armada's", -700), "group", "Armada's lanes"),
    step("A press on the Propose node chooses it: it takes a check", Verb::PressWithin("group", "Armada's lanes", "Step: Propose"), "button", "Step: Propose, chosen"),
    step("The page scrolls down to its row, now ticked, and the buttons", Verb::Wheel("heading", "Armada's", 700), "checkbox", "Propose renamed from Plan"),
    step("Tab, then Space, chooses the next row from the keys", Verb::Keys(&["tab", "space"]), "checkbox", "Walk added after Propose"),
    step("Space and Shift-Tab take both back off: nothing is chosen, so Take is dim", Verb::Keys(&["space", "shift-tab", "space"]), "button", "Take"),
    step("Every row chosen again from the keys: Take is ready", Verb::Keys(&["space", "tab", "space", "tab", "space"]), "button", "Take"),
    step("Take lays them in the draft as one change, and Armada's lanes close", Verb::Open("button", "Take"), "button", "Changes"),
    press_on("Changes names what was taken, with its Undo", "button", "Changes", "button", "Undo Took from Armada: Propose's name, Walk added, Refine's words"),
    step("\u{2318}Z takes it back", Verb::Key("cmd-z"), "button", "Choose what to take"),
    press_on("Choose what to take opens again, with nothing chosen", "button", "Choose what to take", "region", "Choose what to take"),
    step("Cancel shuts it and changes nothing", Verb::Open("button", "Cancel"), "button", "Choose what to take"),
];

/// `native-learned-links`: a value Fleet learned from his first answer says so beside its setting, and a press on that
/// takes the keys to the setting, so he can change it where he disagrees. So does Fleet's line in a Job's thread that says
/// the work lands as the project's setting.
pub const LEARNED_LINKS: &str = "native-learned-links";

pub static LEARNED_LINKS_STEPS: &[Step] = &[
    step("\u{2318}, opens Settings, editing every project", Verb::Key("cmd-,"), "dialog", "Settings"),
    step("\u{2318}P opens the Editing picker, and Armada is under it", Verb::Key("cmd-p"), "menu", "Editing"),
    step("\u{2193} and Enter pick Armada", Verb::Keys(&["down", "enter"]), "group", "For Armada"),
    press_on("Pull requests: How work lands is Armada's own word, and Learned marks it as the one Fleet kept from his first answer", "button", "Pull requests", "button", "Learned: How work lands"),
    step("Learned is a press: its tooltip says what it is and that it takes him to the setting", Verb::Hover, "button", "Learned: How work lands"),
    step("Its tooltip", Verb::Later(800), "button", "Learned: How work lands"),
    press_on("A press takes the keys to How work lands for Armada, ringed", "button", "Learned: How work lands", "combobox", "How work lands for Armada"),
    step("Enter opens its choices, where he changes it", Verb::Key("enter"), "menuitemcheckbox", "Auto land"),
    step("Esc shuts them, and the keys stay on the setting", Verb::Key("escape"), "combobox", "How work lands for Armada"),
    step("Shift-Tab twice goes back to Learned from the keys", Verb::Keys(&["shift-tab", "shift-tab"]), "button", "Learned: How work lands"),
    step("Enter on it takes the keys to the setting as a press does", Verb::Key("enter"), "combobox", "How work lands for Armada"),
    step("Esc closes Settings", Verb::Key("escape"), "button", "Menu"),
    press_on("A Job in Armada: Fleet says in its thread that the work lands as Armada's setting", "row", "Native Bridge foundation", "link", "Change it in Settings, in the project's settings."),
    step("The line is quiet, in Fleet's words, and its last sentence is a link", Verb::Hover, "link", "Change it in Settings, in the project's settings."),
    step("Its tooltip", Verb::Later(800), "link", "Change it in Settings, in the project's settings."),
    press_on("A press opens Settings on How work lands for Armada, ringed", "link", "Change it in Settings, in the project's settings.", "combobox", "How work lands for Armada"),
    step("Esc closes Settings, and the keys go back to the link", Verb::Key("escape"), "link", "Change it in Settings, in the project's settings."),
    step("Enter on the link opens it the same way", Verb::Key("enter"), "combobox", "How work lands for Armada"),
    step("Esc closes Settings", Verb::Key("escape"), "button", "Menu"),
];

/// `native-workflows-follow-picker`: the Workflows list headed for what the Editing picker has, and F typed into a box.
pub const FOLLOWS_PICKER: &str = "native-workflows-follow-picker";

pub static FOLLOWS_PICKER_STEPS: &[Step] = &[
    step("\u{2318}, opens Settings over the app, editing every project", Verb::Key("cmd-,"), "dialog", "Settings"),
    press_on("Workflows is headed for every project", "button", "Workflows", "heading", "Workflows for every project"),
    step("Each repository is under the project that keeps it", Verb::Look, "group", "Storefront"),
    step("\u{2318}P opens the Editing picker", Verb::Key("cmd-p"), "menu", "Editing"),
    press_on("Armada picked: the list is headed Workflows for Armada", "menuitem", "Armada", "heading", "Workflows for Armada"),
    step("Its repository first, its own copies, then what it inherits", Verb::Look, "group", "Shipped with Armada"),
    press_on("A switch under Armada turns bug off for Armada's Jobs", "switch", "bug: On in Armada", "switch", "bug: Off in Armada"),
    press_on("What Armada inherits switches for Armada too", "switch", "prototype: On in Armada", "switch", "prototype: Off in Armada"),
    step("\u{2318}P opens the picker again", Verb::Key("cmd-p"), "menu", "Editing"),
    press_on("Storefront picked: only its own repository is listed", "menuitem", "Storefront", "heading", "Workflows for Storefront"),
    step("What Armada switched off is on for Storefront", Verb::Look, "switch", "prototype: On in Storefront"),
    step("\u{2318}P, then Every project", Verb::Key("cmd-p"), "menu", "Editing"),
    press_on("Every project: the repositories' switches again", "menuitem", "Every project", "heading", "Workflows for every project"),
    press_on("sample-web's switch turns bug off in that repository", "switch", "bug: On in sample-web", "switch", "bug: Off in sample-web"),
    step("\u{2318}P opens the picker", Verb::Key("cmd-p"), "menu", "Editing"),
    press_on("Storefront again: sample-web's bug is off there, with no switch. Its sample-api still runs Armada's bug", "menuitem", "Storefront", "label", "bug: Off in sample-web"),
    step("A press on its bug draws it, with the box that asks an agent", Verb::PressWithin("group", "sample-web", "bug"), "textbox", "Tell an agent what to change"),
    step("F typed in the box lands in the box", Verb::Type("f"), "textbox", "Tell an agent what to change"),
    step("The keys stay in it: a second F is typed after the first", Verb::Typed("f"), "textbox", "Tell an agent what to change"),
];

/// `native-workflows-off-everywhere`: a workflow off in every repository a project keeps is off for the project, with
/// no switch. sample-api has bug off from the start; sample-web's switch turns it off there too.
pub const OFF_EVERYWHERE: &str = "native-workflows-off-everywhere";

pub static OFF_EVERYWHERE_STEPS: &[Step] = &[
    step("\u{2318}, opens Settings over the app, editing every project", Verb::Key("cmd-,"), "dialog", "Settings"),
    press_on("Workflows is headed for every project", "button", "Workflows", "heading", "Workflows for every project"),
    press_on("sample-web's switch turns bug off there. sample-api, Storefront's other repository, has it off already", "switch", "bug: On in sample-web", "switch", "bug: Off in sample-web"),
    step("\u{2318}P opens the Editing picker", Verb::Key("cmd-p"), "menu", "Editing"),
    press_on("Storefront: bug is off in every repository it keeps, so the bug Armada ships is off for Storefront too, with no switch", "menuitem", "Storefront", "label", "bug: Off in every repository"),
    step("Esc closes Settings", Verb::Key("escape"), "button", "Menu"),
];

/// `native-lanes-add`: Add lifecycle, its menu of what a lane follows, the lane a kind draws and a blank lane named from nothing.
pub const LANES_ADD: &str = "native-lanes-add";

pub static LANES_ADD_STEPS: &[Step] = &[
    step("\u{2318}, opens Settings over the app", Verb::Key("cmd-,"), "dialog", "Settings"),
    press_on("Workflows lists every workflow Fleet runs", "button", "Workflows", "group", "Shipped with Armada"),
    step("armada's own copy of feature draws, with Add lifecycle over its lanes", Verb::PressWithin("group", "armada repository", "feature"), "button", "Add lifecycle"),
    press_on("Add lifecycle opens a menu: what does this lane follow?", "button", "Add lifecycle", "menu", "What does this lane follow?"),
    step("\u{2193} moves the row under the keys: Ticket", Verb::Key("down"), "menuitem", "Ticket"),
    step("\u{2191} goes back: Pull request, from your forge", Verb::Key("up"), "menuitem", "Pull request"),
    step("Enter picks it: a lane under the others, its name box ready", Verb::Key("enter"), "textbox", "Lane name"),
    step("Its name is selected, so typing renames the lane", Verb::Typed("Review"), "textbox", "Lane name"),
    step("Enter lands the name: a change in the draft", Verb::Key("enter"), "textbox", "Lane name"),
    step("The page scrolls up to the bar, where Changes names it", Verb::Wheel("button", "Zoom in", -1200), "button", "Changes"),
    press_on("Changes names both changes, each with its Undo", "button", "Changes", "button", "Undo Renamed the lane Pull request to Review"),
    step("\u{2318}Z takes back the rename", Verb::Key("cmd-z"), "button", "Undo Added the lane Pull request"),
    step("\u{2318}Z again takes the lane out", Verb::Key("cmd-z"), "button", "Add lifecycle"),
    press_on("Add lifecycle again: Blank lane is the last row", "button", "Add lifecycle", "menuitem", "Blank lane"),
    step("\u{2193} four times reaches Blank lane", Verb::Keys(&["down", "down", "down", "down"]), "menuitem", "Blank lane"),
    step("Enter picks it: an empty name box holds the keys", Verb::Key("enter"), "textbox", "Lane name"),
    step("Under it its source, Your own, and Add a state", Verb::Look, "button", "Add a state"),
    step("A long name wraps in the box. Nothing is drafted until it has a state", Verb::Typed("Reviews waiting on others"), "textbox", "Lane name"),
    step("Enter lands the name, and the keys go to Add a state", Verb::Key("enter"), "button", "Add a state"),
    step("Enter adds a state, its name open where it stands", Verb::Key("enter"), "textbox", "Name"),
    step("The state is named", Verb::Typed("Waiting"), "textbox", "Name"),
    step("Enter names it: the lane is in the draft", Verb::Key("enter"), "button", "Changes"),
    step("The page scrolls up to Add lifecycle", Verb::Wheel("button", "Zoom in", -1200), "button", "Add lifecycle"),
    press_on("Add lifecycle opens the menu once more", "button", "Add lifecycle", "menu", "What does this lane follow?"),
    step("Esc shuts it, and the keys are back on the button", Verb::Key("escape"), "button", "Add lifecycle"),
    press_on("Publish writes the lane where the draft applies", "button", "Publish", "button", "Add rule"),
    step("The published lane is kept, drawn as any other", Verb::Wheel("button", "Zoom in", 700), "group", "Reviews waiting on others"),
    step("The page scrolls up to the top", Verb::Wheel("button", "Zoom in", -1200), "button", "Add lifecycle"),
    step("Back to the list, where sample-web's bug is", Verb::PressOnFirst(&[("button", "Back to Workflows"), ("button", "Workflows")]), "group", "sample-web repository"),
    step("Fleet holds a lane for it from before: it draws, with Add lifecycle over it", Verb::PressWithin("group", "sample-web repository", "bug"), "button", "Add lifecycle"),
    step("It has the same head: a name box, and its source under it", Verb::Wheel("button", "Zoom in", 1200), "textbox", "Lane name"),
];

/// `native-rules`: a rule opened as one sentence where its chip stands, each field set from its menu, and the changes
/// kept in the draft like a step's.
pub const RULES: &str = "native-rules";

pub static RULES_STEPS: &[Step] = &[
    step("⌘, opens Settings over the app", Verb::Key("cmd-,"), "dialog", "Settings"),
    press_on("Workflows lists every workflow Fleet runs", "button", "Workflows", "group", "Shipped with Armada"),
    step("A press on armada's own copy of feature draws it, so an edit here changes armada only", Verb::PressWithin("group", "armada repository", "feature"), "button", "Add rule"),
    step("Beside Add lifecycle is Add rule. Nothing is drafted yet", Verb::Look, "button", "Add lifecycle"),
    press_on("A press on a rule's chip opens its sentence under it, where the rule sits", "button", "Ticket to In Progress", "group", "Ticket to In Progress"),
    step("When a moment, if a condition, do an act, then Ask me first. Each is a field, and Ask me first is a switch", Verb::Look, "combobox", "When"),
    step("Tab goes into the sentence, on When", Verb::Key("tab"), "combobox", "When"),
    step("Three more Tabs go through If and Add condition to Do", Verb::Keys(&["tab", "tab", "tab"]), "combobox", "Do"),
    step("Tab again reaches Ask me first, and Shift-Tab comes back to Do", Verb::Keys(&["tab", "shift-tab"]), "combobox", "Do"),
    press_on("A press on When opens its choices in a small menu under it", "combobox", "When", "menu", "When choices"),
    press_on("A choice that needs a value opens a second choice in the same menu", "menuitem", "A step starts", "menuitem", "Walk starts"),
    press_on("Walk starts is picked, and the field reads it: one change in the draft", "menuitem", "Walk starts", "button", "Changes"),
    press_on("Add condition opens an empty If with its choices", "button", "Add condition", "menu", "If 2 choices"),
    press_on("A choice with no value sets the field at once", "menuitem", "The Job has opened a pull request", "combobox", "If 2"),
    step("⌫ on a condition drops it from the sentence and the rule", Verb::Key("backspace"), "combobox", "If"),
    press_on("Add condition again opens an empty If with its choices", "button", "Add condition", "menu", "If 2 choices"),
    step("Esc shuts the menu, and the field stays empty", Verb::Key("escape"), "combobox", "If 2"),
    step("⌫ on the empty field drops it, with no change to the draft", Verb::Key("backspace"), "combobox", "If"),
    press_on("Do opens the acts Fleet offers", "combobox", "Do", "menu", "Do choices"),
    press_on("An act that needs words opens a box in the same menu", "menuitem", "Tell the agent", "textbox", "Message"),
    step("The words go in the box: Say what changed", Verb::Typed("Say what changed"), "textbox", "Message"),
    step("Enter sets the act: one more change", Verb::Key("enter"), "combobox", "Do"),
    press_on("A press on Ask me first turns it on, which is the rule's autonomy set to asks", "switch", "Ask me first", "switch", "Ask me first"),
    press_on("Changes lists each change with its own Undo", "button", "Changes", "region", "Changes"),
    step("The history opens with the change of trigger, and its Undo", Verb::Look, "button", "Undo Changed the trigger of Ticket to In Progress to Walk starts"),
    step("⌘Z takes back the last change, Ask me first, and shuts the sentence", Verb::Key("cmd-z"), "button", "Undo Changed the act of Ticket to In Progress to tell the agent: Say what changed"),
    press_on("Add rule opens an empty sentence at the top of the canvas, with When's choices open", "button", "Add rule", "menu", "When choices"),
    press_on("A step ends opens the steps it can end", "menuitem", "A step ends", "menuitem", "Walk ends"),
    press_on("Walk ends is picked, and Do is the next field", "menuitem", "Walk ends", "combobox", "Do"),
    press_on("Nothing is drafted until it has a moment and an act. Do opens the acts", "combobox", "Do", "menu", "Do choices"),
    press_on("Move each ticket opens the states a ticket moves to", "menuitem", "Move each ticket", "menuitem", "move each ticket to Done"),
    press_on("The rule is named for what it does, and joins the draft as a change of its own", "menuitem", "move each ticket to Done", "button", "Move each ticket to Done"),
    step("Changes lists it, with its Undo", Verb::Look, "button", "Undo Added the rule Move each ticket to Done"),
    step("Esc shuts the new sentence, and what it set stays in the draft", Verb::Key("escape"), "button", "Ticket to In Progress"),
    step("The page scrolls down to the canvas, where the chips sit", Verb::Wheel("textbox", "Tell an agent what to change", 260), "button", "Ticket to In Progress"),
    press_on("A press on the rule's chip opens it again, as any rule's", "button", "Ticket to In Progress", "group", "Ticket to In Progress"),
    press_on("Do opens the acts again", "combobox", "Do", "menu", "Do choices"),
    press_on("Run a command opens a box for the command", "menuitem", "Run a command", "textbox", "Command"),
    step("Enter on an empty box: Fleet refuses, and its sentence shows under the rule", Verb::Key("enter"), "alert", "`do[0].run_command.command` is empty: say what it is"),
    press_on("Do opens the acts again, and Fleet's refusal stays under the rule", "combobox", "Do", "menu", "Do choices"),
    press_on("Run a command opens the box again", "menuitem", "Run a command", "textbox", "Command"),
    step("The command goes in the box: pnpm test", Verb::Typed("pnpm test"), "textbox", "Command"),
    step("Enter sets it, and the refusal goes", Verb::Key("enter"), "button", "Publish"),
    step("The page scrolls up to Add rule", Verb::Wheel("textbox", "Tell an agent what to change", -1200), "button", "Add rule"),
    press_on("Add rule again, and the choices for When: a gate sets this one off", "button", "Add rule", "menu", "When choices"),
    press_on("A gate closes opens the gates", "menuitem", "A gate closes", "menuitem", "the plan is approved"),
    press_on("When the plan is approved is picked, and Do is the next field", "menuitem", "the plan is approved", "combobox", "Do"),
    press_on("Do opens the acts", "combobox", "Do", "menu", "Do choices"),
    press_on("Tell the agent opens a box for the words", "menuitem", "Tell the agent", "textbox", "Message"),
    step("The words go in the box: Plan approved, start", Verb::Typed("Plan approved, start"), "textbox", "Message"),
    step("Enter sets the act, and the rule is complete", Verb::Key("enter"), "combobox", "Do"),
    step("Esc shuts it. The rule has no edge, so its chip sits over the canvas", Verb::Key("escape"), "button", "Tell the agent: Plan approved, start"),
    press_on("A press on that chip opens the rule's sentence again, under the chip", "button", "Tell the agent: Plan approved, start", "group", "Tell the agent: Plan approved, start"),
    press_on("Publish writes each rule's draft where it applies", "button", "Publish", "button", "Add rule"),
    step("The rules are kept: the new rule's chip is drawn as any other", Verb::Look, "button", "Move each ticket to Done"),
];

/// F reaches the Workflows search: where the page is narrow it brings the list back in the detail's place first.
const LIST: Verb = Verb::Key("f");

pub static STEPS: &[Step] = &[
    step("⌘, opens Settings over the app, at nine tenths of the window, on Limits", Verb::Key("cmd-,"), "dialog", "Settings"),
    step("Search sits at the top left, over the groups", Verb::Look, "searchbox", "Search Settings"),
    step("A count is stepped, a size typed with its unit inside", Verb::Look, "textbox", "Memory to keep free"),
    step("A setting changed from what ships says so, with Reset", Verb::Look, "button", "Reset: Drones at once"),
    press_on("A press on More steps the count and saves it", "button", "More Drones at once", "status", "Drones at once: 4"),
    step("Type past the range", Verb::Type("9"), "textbox", "Memory to keep free"),
    step("A figure out of range says the range, and Save does not send it", Verb::Look, "alert", "Between 0 and 50."),
    step("⌘F goes to the search", Verb::Key("cmd-f"), "searchbox", "Search Settings"),
    step("Typing finds a page by any setting it holds", Verb::Typed("ghostty"), "region", "Terminal"),
    step("Only the pages it found are listed", Verb::Absent("button", "Limits"), "button", "Terminal"),
    press_on("A choice opens its options under it", "combobox", "Terminal", "menuitemcheckbox", "Ghostty"),
    press_on("Picking one saves it", "menuitemcheckbox", "Ghostty", "combobox", "Terminal"),
    step("Esc clears the search first, and the page picked before comes back", Verb::Key("escape"), "region", "Limits"),
    press_on("Features: a switch per feature, then the folders a Job's card always allows or blocks", "button", "Features", "region", "Folders jobs reach"),
    press_on("A switch saves when pressed", "switch", "Interface sounds", "switch", "Interface sounds"),
    press_on("A setting Fleet reads at start says it waits for a restart", "button", "Timeouts", "status", "Restart Fleet to apply"),
    press_on(
        "A setting set where Fleet runs says the value here is not the one in force",
        "button",
        "Harness",
        "status",
        "Overridden by $ARMADA_AGENT_BINARY where Fleet runs, so the value here is not the one in force.",
    ),
    step("A list is typed a line each", Verb::Look, "textbox", "Drone PATH"),
    press_on("A prompt is a box of its own", "button", "Prompts", "textbox", "Drone baseline"),
    press_on("Models: the models the harness offers, whether Jobs may use each, then the model each run starts on", "button", "Models", "region", "Default models"),
    step("The model picked is drawn beside: its version, what it is for, and the efforts it takes", Verb::Look, "article", "Opus"),
    press_on("A press on a row draws that one", "button", "Fable", "article", "Fable"),
    step("↓ moves to the row under it", Verb::Key("down"), "article", "Sonnet"),
    press_on("Switching one off moves every run on it to a model still on, in the same save", "switch", "Sonnet may be used", "combobox", "Drones"),
    press_on("Switched on again", "switch", "Sonnet may be used", "switch", "Sonnet may be used"),
    press_on("A run's model opens the models that are on", "combobox", "Judge", "menuitemcheckbox", "Sonnet"),
    press_on("Picking one saves it", "menuitemcheckbox", "Sonnet", "combobox", "Judge"),
    step("Tab reaches the effort under it, and → steps it", Verb::Keys(&["tab", "right", "right"]), "combobox", "Judge"),
    press_on("The filter narrows the rows", "searchbox", "Filter Models", "searchbox", "Filter Models"),
    step("Typing keeps the models whose name holds it", Verb::Typed("fa"), "button", "Fable"),
    step("The rest are left out", Verb::Absent("button", "Opus"), "button", "Fable"),
    step("Esc clears the filter, before it closes anything", Verb::Key("escape"), "button", "Opus"),
    step("The pages every project shares are at the top of the list", Verb::Wheel("button", "Models", -2000), "button", "Workflows"),
    press_on("Workflows: every workflow Fleet runs, under where it is kept, each with its switch", "button", "Workflows", "group", "Shipped with Armada"),
    step("A repository's own copy is marked, and says what it replaces", Verb::Look, "img", "armada's own copy, replaces Armada's"),
    press_on("A switch in a repository's group turns the workflow off there", "switch", "bug: On in armada", "switch", "bug: Off in armada"),
    press_on("Armada's switch turns it off on the whole machine, and each repository says so", "switch", "bug: On on this machine", "switch", "bug: Off on this machine"),
    press_on("On again on the machine, and the repository's own switch is back", "switch", "bug: Off on this machine", "switch", "bug: Off in armada"),
    press_on("And on again there", "switch", "bug: Off in armada", "switch", "bug: On in armada"),
    press_on("A press on a row draws it beside, with what it is for", "button", "prototype", "article", "prototype"),
    step("Over its lanes is the line that says what an edit changes, with Add lifecycle at its right", Verb::Look, "button", "Add lifecycle"),
    step("Under it is the box that tells an agent what to change, on Armada's own workflow too", Verb::Look, "textbox", "Tell an agent what to change"),
    step("Under the box are its lanes: the default's, and the line over them says an edit changes everything that keeps it", Verb::Look, "region", "Workflow"),
    press_on("Make my copy puts Armada's under Yours and opens it", "button", "Make my copy", "group", "Delete"),
    press_on("Reset takes the copy back to Armada's, and says so", "button", "Reset to Armada's", "status", "Matches Armada's"),
    press_on("Delete removes Yours, and Armada's is drawn again", "button", "Delete", "button", "Make my copy"),
    press_on("Propose to Armada starts a Job on Armada's repository that lands it", "button", "Propose to Armada", "status", "Sent. A Job started on the Armada repository"),
    press_on("On Armada's own workflow the box is there too", "textbox", "Tell an agent what to change", "textbox", "Tell an agent what to change"),
    step("The change, in his words", Verb::Typed("Add a Review step after Build"), "button", "Send to agent"),
    step("Enter sends it on Armada's own workflow, and no copy is made: the agent is working", Verb::Key("enter"), "img", "The agent is working"),
    step("Its change lands in the draft, and the canvas draws the step it adds, marked", Verb::Later(1500), "button", "Step: Review"),
    step("Armada's own workflow is not his to change in place, so the draft asks where it applies", Verb::Look, "radiogroup", "Where does this apply?"),
    press_on("This repository or Every project: the two places it can be kept", "radio", "Every project", "radio", "Every project"),
    press_on("Changes lists each change, the agent's marked with the bot, each with its own Undo", "button", "Changes", "region", "Changes"),
    step("Each change carries its Undo", Verb::Look, "button", "Undo Add a Review step after Build"),
    step("⌘Z drops the last change: the draft is empty and the step is off the canvas", Verb::Key("cmd-z"), "textbox", "Tell an agent what to change"),
    step("Nothing is left to publish", Verb::Absent("button", "Publish"), "textbox", "Tell an agent what to change"),
    press_on("The same words asked again", "textbox", "Tell an agent what to change", "textbox", "Tell an agent what to change"),
    step("Asked", Verb::Typed("Add a Review step after Build"), "button", "Send to agent"),
    step("Sent", Verb::Key("enter"), "img", "The agent is working"),
    step("It lands in the draft again, and the question with it", Verb::Later(1500), "radiogroup", "Where does this apply?"),
    press_on("Every project", "radio", "Every project", "button", "Publish"),
    press_on("Publish makes his copy and writes the draft to it: the page is Yours, with the change", "button", "Publish", "button", "Delete"),
    press_on("Delete removes the copy, and Armada's is drawn again", "button", "Delete", "button", "Make my copy"),
    step("F reaches the search", Verb::Key("f"), "searchbox", "Search workflows"),
    step("Typing keeps the workflows whose name holds it", Verb::Typed("docs"), "group", "Yours"),
    step("The groups it emptied are left out", Verb::Absent("group", "Shipped with Armada"), "group", "Yours"),
    step("Esc clears the search", Verb::Key("escape"), "group", "Shipped with Armada"),
    step("Tab goes from the search past the switches to the picked workflow", Verb::Keys(&["tab", "tab", "tab", "tab"]), "button", "prototype"),
    step("↓ picks the next, the armada repository's own copy of feature", Verb::Key("down"), "button", "feature"),
    step("Enter opens it: the same page, over a repository's own copy", Verb::Key("enter"), "textbox", "Tell an agent what to change"),
    step("Its lanes are armada's: an edit here changes armada only", Verb::Look, "region", "Workflow"),
    press_on("A press on a rule picks it, the keys on the lanes", "button", "Ticket to In Progress", "button", "Ticket to In Progress"),
    step("] goes round the rules to Mark ready, where the Workspaces Platform and Mobile tie", Verb::Keys(&["]", "]", "]"]), "img", "Platform and Mobile differ"),
    step("Esc lets go", Verb::Key("escape"), "button", "Mark ready for review"),
    step("Over its lanes is the box that tells an agent what to change", Verb::Look, "textbox", "Tell an agent what to change"),
    press_on("A press goes into it", "textbox", "Tell an agent what to change", "textbox", "Tell an agent what to change"),
    step("The change, in his words", Verb::Typed("Split Refine into Wire and Tests"), "button", "Send to agent"),
    step("Enter sends it, and the agent is working", Verb::Key("enter"), "img", "The agent is working"),
    step("It comes back into the draft; the copy is a repository's own, so nothing asks where it applies", Verb::Later(1500), "button", "Changes"),
    press_on("Changes lists it, marked as the agent's", "button", "Changes", "region", "Changes"),
    step("Esc shuts the list, and the keys stay on Changes", Verb::Key("escape"), "button", "Changes"),
    press_on("Publish asks which running Jobs move to the new version, and writes nothing until he answers", "button", "Publish", "group", "Running Jobs on this workflow"),
    step("One row for each Job, none ticked: one stays on Walk, one moves from Refine to Deliver", Verb::Look, "checkbox", "Export invoices as CSV"),
    step("The one that edited its own copy cannot be ticked", Verb::Hover, "checkbox", "Fix the date picker"),
    step("Its tooltip says it edited its own copy, so it can't move", Verb::Later(800), "checkbox", "Fix the date picker"),
    press_on("A press ticks the Job that moves", "checkbox", "Export invoices as CSV", "checkbox", "Export invoices as CSV"),
    step("Publish writes the draft to the repository's own copy, then moves the Job he ticked: that move failed, so the ask stays and says why under its row", Verb::PressWithin("group", "Running Jobs on this workflow", "Publish"), "alert", "This Job is no longer live."),
    press_on("Done shuts the ask, and the box is back", "button", "Done", "textbox", "Tell an agent what to change"),
    step("Nothing is left to publish: the draft went when it was written", Verb::Absent("button", "Publish"), "textbox", "Tell an agent what to change"),
    press_on("A press on a step picks it, and its Name and Words open under it", "button", "Step: Walk", "textbox", "Name"),
    step("Enter puts the keys in its Name, all of it selected", Verb::Key("enter"), "textbox", "Name"),
    step("What is typed replaces the name", Verb::Typed("Review"), "textbox", "Name"),
    step("Tab goes to its Words", Verb::Key("tab"), "textbox", "Words"),
    step("⌘A selects the words", Verb::Key("cmd-a"), "textbox", "Words"),
    step("What is typed replaces them", Verb::Typed("Walk it end to end."), "textbox", "Words"),
    step("Enter lands each field changed as a change of its own, and the keys go back to the lanes", Verb::Key("enter"), "button", "Step: Review"),
    press_on("Changes lists the two, each marked as yours, each with its Undo", "button", "Changes", "button", "Undo Renamed Walk to Review"),
    press_on("The rename's Undo takes the name back and leaves the words", "button", "Undo Renamed Walk to Review", "button", "Step: Walk"),
    press_on("A press on the step it picked lets it go", "button", "Step: Walk", "button", "Step: Walk"),
    press_on("A press picks it again, and its Name and Words open", "button", "Step: Walk", "textbox", "Name"),
    step("Enter puts the keys in its Name", Verb::Key("enter"), "textbox", "Name"),
    step("Tab goes to its Words", Verb::Key("tab"), "textbox", "Words"),
    step("⌘A selects the words", Verb::Key("cmd-a"), "textbox", "Words"),
    step("A second change to the same words", Verb::Typed("Walk it twice."), "textbox", "Words"),
    step("Enter lands it", Verb::Key("enter"), "button", "Step: Walk"),
    step("Changes lists both changes to the words", Verb::Look, "button", "Undo Changed the words of Walk"),
    step("The first change's Undo is off under the pointer", Verb::Hover, "button", "Undo Changed the words of Review"),
    step("Its tooltip says a later change edits the same words", Verb::Later(800), "button", "Undo Changed the words of Review"),
    step("A + stands in each gap between steps", Verb::Look, "button", "Add after Walk"),
    press_on("A press adds a step there, with its Name open and the keys in it", "button", "Add after Walk", "textbox", "Name"),
    step("What is typed names it", Verb::Typed("Notes"), "textbox", "Name"),
    step("Enter lands the name", Verb::Key("enter"), "button", "Step: Notes"),
    step("With a step picked, A adds one after it", Verb::Key("a"), "textbox", "Name"),
    step("Esc closes the fields with no change to the name, and the keys go back to the lanes", Verb::Key("escape"), "button", "Step: New step"),
    step("\u{2192} from the last step brings the box past it into view, with its ring", Verb::Keys(&["right", "right"]), "button", "Add after Land"),
    step("Enter adds a step after it, with its Name open", Verb::Key("enter"), "textbox", "Name"),
    step("What is typed names it", Verb::Typed("Ship"), "textbox", "Name"),
    step("Enter saves it, and the keys go back to the lanes", Verb::Key("enter"), "button", "Step: Ship"),
    press_on("Changes folds the list away", "button", "Changes", "button", "Step: New step"),
    step("The page scrolls down to the Ticket lane", Verb::Wheel("button", "Send to agent", 240), "button", "Fit"),
    press_on("Fit takes the lanes back to where they start", "button", "Fit", "button", "Ticket: In Progress"),
    press_on("A press on a state picks it, and its Name opens under it", "button", "Ticket: In Progress", "textbox", "Name"),
    step("Enter puts the keys in its Name, all of it selected", Verb::Key("enter"), "textbox", "Name"),
    step("What is typed replaces the name", Verb::Typed("Working"), "textbox", "Name"),
    step("Enter lands the rename as a change of yours, and the keys go back to the lanes", Verb::Key("enter"), "button", "Ticket: Working"),
    press_on("Changes lists the rename with its Undo, apart from the steps", "button", "Changes", "button", "Undo Renamed In Progress to Working"),
    press_on("Discard drops every change, and the lanes are as saved", "button", "Discard", "button", "Step: Walk"),
    press_on("The box asks again", "textbox", "Tell an agent what to change", "textbox", "Tell an agent what to change"),
    step("A change Armada can't make yet", Verb::Typed("Propose should end when a walk, a sketch or a document is approved"), "button", "Send to agent"),
    step("Sent", Verb::Key("enter"), "img", "The agent is working"),
    step("The agent answers that Armada can't do it yet", Verb::Later(1500), "region", "Proposed change"),
    step("And says what Armada lacks", Verb::Look, "list", "Missing"),
    step("Start a job to build it starts one on Armada's repository, and the change closes", Verb::PressWithin("region", "Proposed change", "Start a job to build it"), "status", "A job started to build it"),
    press_on("A change the agent can't draft", "textbox", "Tell an agent what to change", "textbox", "Tell an agent what to change"),
    step("Asked", Verb::Typed("Make it faster"), "button", "Send to agent"),
    step("Sent", Verb::Key("enter"), "img", "The agent is working"),
    step("It fails, and says why", Verb::Later(1500), "alert", "The drafted workflow is the same as the one it was made from"),
    step("Dismiss puts it aside, and the box is back", Verb::PressWithin("group", "Tell an agent what to change", "Dismiss"), "textbox", "Tell an agent what to change"),
    step("The page scrolls back up to the acts: beside Compare and Reset is Versions, drawn because this copy has had versions", Verb::Wheel("textbox", "Tell an agent what to change", -1200), "button", "Versions"),
    press_on("Versions opens them newest first, each with its time, the newest published one marked Published now", "button", "Versions", "menu", "Versions"),
    step("The one Fleet kept from the file before the first publish says it was found there", Verb::Look, "menuitem", "Version 1, found in the file"),
    step("\u{2193} goes down the list, and Enter picks the older version: it goes into the draft and nothing is published", Verb::Keys(&["down", "down", "enter"]), "button", "Changes"),
    press_on("Changes lists Back to version 1 as a change of his, with its Undo", "button", "Changes", "button", "Undo Back to version 1"),
    step("Over the Changes card is the band that says Armada changed this workflow since it was copied", Verb::Look, "group", "Armada changed this workflow since you copied it"),
    step("The entries scroll to the ones under the fold", Verb::Wheel("button", "Limits", 2000), "button", "Keyboard shortcuts"),
    press_on("Keyboard shortcuts: every act with a key, under where you stand when you press it", "button", "Keyboard shortcuts", "region", "Keyboard shortcuts"),
    press_on("A press on a key waits for the next one", "button", "Command palette: ⌘K", "button", "Command palette: press a key, Esc to cancel, Delete to unbind"),
    step("A key another act answers is kept, and the row says which", Verb::Key("cmd-,"), "button", "Command palette: ⌘,"),
    press_on("Reset puts the shipped key back", "button", "Reset Command palette", "button", "Command palette: ⌘K"),
    step("⌘F, then words find an act inside the page", Verb::Key("cmd-f"), "searchbox", "Search Settings"),
    step("Only the acts it found are drawn", Verb::Typed("palette"), "group", "Command palette"),
    step("Esc clears the search, and every act is back", Verb::Key("escape"), "group", "Open Settings"),
    press_on("Theme: one field holding the theme in force, with its colours, and the theme mods under it", "button", "Theme", "region", "Theme"),
    step("A theme mod is a row of its own: its kind, its switch, and Promote", Verb::Look, "switch", "dusk"),
    press_on("The field opens the themes by tone, each with its colours", "combobox", "Theme", "group", "Dark"),
    step("Typing narrows them to the titles that hold it", Verb::Typed("nord"), "option", "Nord"),
    step("Enter picks it, and the window takes it at once", Verb::Key("enter"), "combobox", "Theme"),
    step("↓ opens the list again, on the theme in force", Verb::Key("down"), "option", "Nord"),
    step("⌘A selects what the field holds, so typing replaces it", Verb::Key("cmd-a"), "combobox", "Theme"),
    step("The mods' themes are a group of their own", Verb::Typed("dusk"), "group", "From mods"),
    step("Enter picks a mod's theme as it does any", Verb::Key("enter"), "combobox", "Theme"),
    step("Typed again, and Dark is back", Verb::Keys(&["cmd-a", "d", "a", "r", "k", "enter"]), "combobox", "Theme"),
    press_on("A mod's switch saves at once", "switch", "dusk", "switch", "dusk"),
    press_on("Promote puts the mod into Armada by a Job of its own, which goes under the row", "button", "Promote dusk", "button", "Job dusk"),
    press_on("All: the theme in force, then the Fleet and tracker mods, the ones on first, with Create mod", "button", "All", "region", "All"),
    step("A tracker row says how its try went and whether it is valid, and is framed in how it stands", Verb::Look, "img", "Tried 10 Nov on armada"),
    press_on("A Fleet mod opens to its rules", "button", "Details of quiet-ci", "group", "Details of quiet-ci"),
    step("↓ goes to the same column in the row below", Verb::Key("down"), "button", "Try acme-issues"),
    press_on("Try runs the tracker against the repository, and the mark says how it went", "button", "Try acme-issues", "img", "Tried 12 Nov on armada"),
    step("↑ goes back, and ← shuts what the row holds", Verb::Keys(&["up", "left"]), "button", "Details of quiet-ci"),
    step("The rules are put away", Verb::Absent("group", "Details of quiet-ci"), "group", "quiet-ci"),
    press_on("A press on a mod's name opens its panel beside the page", "button", "Open quiet-ci", "region", "quiet-ci"),
    step("Esc puts the panel away, and the keys go back to the row", Verb::Key("escape"), "button", "Open quiet-ci"),
    step("Enter on the name opens it again", Verb::Key("enter"), "region", "quiet-ci"),
    press_on("Tracker lists the tracker mods", "button", "Tracker", "region", "Tracker"),
    press_on("Fleet lists the Fleet mods", "button", "Fleet", "region", "Fleet"),
    press_on("The panel's close puts it away", "button", "Close", "button", "Open quiet-ci"),
    press_on("Layout: each Cockpit panel and place a layout arranges, each with its switch", "button", "Layout", "region", "Layout"),
    step("A place a layout mod hid carries the puzzle", Verb::Wheel("region", "Layout", 300), "img", "Hidden by hide-guides"),
    step("Under the pointer it names the mod", Verb::Hover, "img", "Hidden by hide-guides"),
    step("Its tooltip is the mod's name", Verb::Later(800), "img", "Hidden by hide-guides"),
    press_on("A switch shows it again: his own choice outranks every layout mod", "switch", "Guides", "switch", "Guides"),
    step("The mod's puzzle is gone", Verb::Absent("img", "Hidden by hide-guides"), "switch", "Guides"),
    press_on("Off hides a panel", "switch", "Activity", "switch", "Activity"),
    step("Under the switches, the layout mods", Verb::Wheel("region", "Layout", 1400), "group", "Layout mods"),
    press_on("A layout mod's chevron opens its details", "button", "Details of hide-guides", "group", "Details of hide-guides"),
    step("They say what it hides, and where", Verb::Wheel("region", "Layout", 600), "group", "Details of hide-guides"),
    press_on("Reset to defaults takes his choices back and switches the layout mods off", "button", "Reset to defaults", "switch", "Activity"),
    press_on("Words: the mods that turn words such as a Jira key into links", "button", "Words", "region", "Words"),
    press_on("A Words mod opens to its pattern, and where a match goes in each repository and where that was found", "button", "Details of jira-keys", "group", "Details of jira-keys"),
    press_on("Time: how every stamp Bridge draws is written", "button", "Time", "region", "Time"),
    step("The sample under the switches is now, as they write it", Verb::Look, "switch", "24-hour clock"),
    press_on("24-hour clock off writes the 12-hour clock", "switch", "24-hour clock", "switch", "24-hour clock"),
    press_on("Date adds the day", "switch", "Date", "switch", "Date"),
    step("Account holds this Mac's devices, under This Mac", Verb::Wheel("button", "Time", -2000), "button", "Account"),
    press_on("Account: this Mac, its tunnel, then every Mac and phone that reaches it", "button", "Account", "region", "Tunnel"),
    step("Tailscale Funnel already reaches phones, and Copy address copies where", Verb::Look, "button", "Copy address"),
    step("The other Macs need the tunnel, and its press is Set up tunnel", Verb::Look, "button", "Set up tunnel"),
    press_on("A press Cloudflare refuses says why under it; cloudflared is downloaded by then", "button", "Set up tunnel", "alert", "Cloudflare did not answer the sign-in request."),
    press_on("Pressed again, it waits on the sign-in, and the one press opens Cloudflare's page", "button", "Set up tunnel", "button", "Open Cloudflare sign-in"),
    step("A sign-in that found no domain says so, with Set up tunnel beside it", Verb::Later(5500), "button", "Set up tunnel"),
    press_on("Set up again waits on the sign-in", "button", "Set up tunnel", "button", "Open Cloudflare sign-in"),
    step("Once he has signed in there, the tunnel runs and new phones pair at its address", Verb::Later(5500), "button", "Copy address"),
    step("Devices: each Mac with its colour and build, and how its link stands", Verb::Look, "img", "Linked"),
    step("A build's short hash says what it is under the pointer", Verb::Hover, "label", "Build 1d199a1"),
    step("Its tooltip says so", Verb::Later(800), "label", "Build 1d199a1"),
    step("Every Mac's build says so, as this one's does", Verb::Hover, "label", "Build 2930ac0"),
    step("Its tooltip says so", Verb::Later(800), "label", "Build 2930ac0"),
    step("A Mac that is asleep is dimmed, says why under its name, and its mark says since when", Verb::Hover, "img", "Asleep since Nov 12 9:12:00 AM"),
    step("Its tooltip says so, in his clock", Verb::Later(800), "img", "Asleep since Nov 12 9:12:00 AM"),
    step("A Mac that claimed this one's link waits for Confirm here", Verb::Wheel("region", "Devices", 320), "button", "Confirm Mac Pro"),
    step("One that this Mac claimed says where to press Confirm, and has no press here", Verb::Look, "img", "Confirm on MacBook Air"),
    step("It can be forgotten here too, in the same column", Verb::Hover, "button", "Forget MacBook Air"),
    step("Its tooltip says Withdraws this pairing", Verb::Later(800), "button", "Forget MacBook Air"),
    press_on("Pair a Mac makes a link for the other Mac, with its time left", "button", "Pair a Mac", "button", "Copy link"),
    press_on("Copy link puts it on the clipboard", "button", "Copy link", "button", "Copy link"),
    step("On the other Mac, the link goes in the box", Verb::Type("hello"), "textbox", "Paste the link from your other Mac"),
    press_on("Words that are not a link: Claim says why under it, as the Gateway said it", "button", "Claim", "alert", "This is not a pairing link from another Mac. Copy it again from Settings, Macs on that Mac."),
    step("A press in the box gives it the keys", Verb::Press, "textbox", "Paste the link from your other Mac"),
    step("⌘A takes what is in it", Verb::Keys(&["cmd-a"]), "textbox", "Paste the link from your other Mac"),
    step("The other Mac's link goes in its place", Verb::Typed(MOCK_OTHER_LINK), "textbox", "Paste the link from your other Mac"),
    step("Enter claims it: that Mac joins the list, and says to press Confirm on it", Verb::Key("enter"), "img", "Confirm on Office iMac"),
    press_on("Confirm on the Mac waiting here: that Mac did not answer, and the Gateway says so under the row", "button", "Confirm Mac Pro", "alert", "Mac Pro did not answer. Press Confirm again."),
    press_on("Confirm again links it, and its press is Forget", "button", "Confirm Mac Pro", "button", "Forget Mac Pro"),
    press_on("Forget takes a Mac off the list at one press; the Gateway forgets it on that Mac too", "button", "Forget Work MacBook", "list", "Devices"),
    step("It is gone", Verb::Absent("button", "Forget Work MacBook"), "list", "Devices"),
    press_on("Unpair takes a phone off the list", "button", "Unpair iPad", "button", "Unpair iPhone"),
    step("The phone is gone", Verb::Absent("button", "Unpair iPad"), "list", "Devices"),
    step("Esc closes Settings", Verb::Key("escape"), "button", "Menu"),
    step("Opened again later, a tunnel that dropped says since when and why, and Set up tunnel signs in again", Verb::Key("cmd-,"), "button", "Set up tunnel"),
    step("Esc with nothing searched closes Settings, and the keys go back", Verb::Key("escape"), "button", "Menu"),
    press_on("The menu at the top right holds Settings", "button", "Menu", "menuitem", "Settings"),
    press_on("It opens Settings again, its search empty", "menuitem", "Settings", "dialog", "Settings"),
    step("Esc closes it", Verb::Key("escape"), "button", "Menu"),
    step("⌘, opens Settings editing every project; the picker sits at the top of the sidebar", Verb::Key("cmd-,"), "combobox", "Editing Every project"),
    step("⌘P opens the picker from anywhere in Settings: Every project, each project, then New project and a Delete for each", Verb::Key("cmd-p"), "menu", "Editing"),
    step("New project opens its sheet over the app", Verb::Look, "menuitem", "New project"),
    step("↓ moves to Armada, and Enter picks it", Verb::Keys(&["down", "enter"]), "group", "For Armada"),
    step("The pages Armada can set are under its name; everything else is under This Mac", Verb::Look, "group", "This Mac"),
    step("Models stays under This Mac; the sketch had it under the project", Verb::Look, "button", "Models"),
    press_on("Pull requests: every project beside Armada. Plans is set for Armada; Pull requests and Walks follow every project", "button", "Pull requests", "radiogroup", "Plans for Armada"),
    step("Where Armada sets a key, the every project cell beside it says what Armada overrides; nothing below sets Plans, so it reads the default, muted", Verb::Hover, "radiogroup", "Plans for every project"),
    step("Its tooltip says it is Armada's default", Verb::Later(800), "radiogroup", "Plans for every project"),
    step("A cell of every project's can still be changed from here", Verb::Hover, "radiogroup", "Pull requests for every project"),
    step("Its tooltip says it changes every project", Verb::Later(800), "radiogroup", "Pull requests for every project"),
    step("How work lands: Armada lands on its own, the word Fleet learned from his first answer", Verb::Look, "button", "Learned: How work lands"),
    step("⌘P again shows Armada ticked, with what it sets", Verb::Key("cmd-p"), "menuitem", "Armada"),
    step("Esc shuts the picker", Verb::Key("escape"), "combobox", "Editing Armada"),
    press_on("✕ clears Merging for Armada, so it follows every project again", "button", "Clear Merging for Armada", "radiogroup", "Merging for Armada"),
    step("A cell that follows every project is a row of words, and a press on one sets it for Armada", Verb::PressWithin("radiogroup", "Walks for Armada", "Review"), "button", "Clear Walks for Armada"),
    press_on("Starting Jobs: whether a Job that a Job starts runs at once, or waits on his start card", "button", "Starting Jobs", "radiogroup", "Jobs a Job starts for Armada"),
    step("Ask me sets it for Armada: what a Job starts there waits on his start card", Verb::PressWithin("radiogroup", "Jobs a Job starts for Armada", "Ask me"), "button", "Clear Jobs a Job starts for Armada"),
    press_on("Other Macs: Armada's share switch", "button", "Other Macs", "switch", "Share with your other Macs"),
    press_on("A press turns it on; the switch takes what Fleet answers", "switch", "Share with your other Macs", "switch", "Share with your other Macs"),
    press_on("Workflows, editing Armada", "button", "Workflows", "region", "Workflow"),
    step("F goes to the list: Armada's own copies are a group named for it, above Yours", LIST, "group", "Armada project"),
    step("A press on Armada's copy draws it beside: an edit there changes Armada only", Verb::PressWithin("group", "Armada project", "design_plan"), "label", "Edits here change Armada only"),
    step("F goes back to the list", LIST, "group", "Shipped with Armada"),
    step("A press on Armada's own prototype draws it beside", Verb::PressWithin("group", "Shipped with Armada", "prototype"), "article", "prototype"),
    press_on("The box asks an agent", "textbox", "Tell an agent what to change", "textbox", "Tell an agent what to change"),
    step("The change, in his words", Verb::Typed("Add a Review step after Build"), "button", "Send to agent"),
    step("Sent", Verb::Key("enter"), "img", "The agent is working"),
    step("It lands in the draft, and where it applies offers Armada first", Verb::Later(1500), "radio", "Armada"),
    press_on("Discard drops the draft", "button", "Discard", "textbox", "Tell an agent what to change"),
    step("⌘P opens the picker on Every project", Verb::Key("cmd-p"), "menu", "Editing"),
    step("Enter picks it", Verb::Key("enter"), "group", "For every project"),
    press_on("Every project: one column, the values every project uses, each one editable", "button", "Pull requests", "radiogroup", "Plans for every project"),
    step("Esc closes it", Verb::Key("escape"), "button", "Menu"),
    step("The project switcher is on the wide bar", Verb::Widen(1100), "button", "Project"),
    press_on("The project switcher's Settings opens it on that project", "button", "Project", "button", "Settings"),
    press_on("It opens on Pull requests, editing that project", "button", "Settings", "group", "For Armada"),
    step("Esc closes it", Verb::Key("escape"), "button", "Project"),
    step("⌘, opens Settings again", Verb::Key("cmd-,"), "dialog", "Settings"),
    step("All is under Mods, down the list", Verb::Wheel("button", "Pull requests", 450), "button", "All"),
    press_on("All again", "button", "All", "region", "All"),
    press_on("The panel's maker opens the Job that made the mod", "button", "Open quiet-ci", "button", "Native Bridge foundation"),
    press_on("Opening a Job from the panel closes Settings onto it", "button", "Native Bridge foundation", "button", "Menu"),
    step("⌘, opens Settings editing Armada, the project of the Job on screen", Verb::Key("cmd-,"), "combobox", "Editing Armada"),
    step("It opens where it was, on All", Verb::Look, "region", "All"),
    press_on("Create mod starts an empty Mod Job and gets Settings out of the way", "button", "Create mod", "button", "Menu"),
];

/// `tracker-setting`: Starting Jobs › Tracker under Storefront is a menu of every tracker Fleet has, then this Mac's
/// tracker mods with their state, and Jira picked bare says the keys it lacks. On the mock Fleet the forge's own reads
/// Forge; a real Fleet names it.
pub const TRACKER: &str = "tracker-setting";

pub static TRACKER_STEPS: &[Step] = &[
    step("\u{2318}, opens Settings", Verb::Key("cmd-,"), "dialog", "Settings"),
    step("\u{2318}P opens the picker", Verb::Key("cmd-p"), "menu", "Editing"),
    step("\u{2193} twice and Enter pick Storefront", Verb::Keys(&["down", "down", "enter"]), "combobox", "Editing Storefront"),
    press_on("Starting Jobs: Tracker is a menu, on the forge's own", "button", "Starting Jobs", "combobox", "Tracker for Storefront"),
    press_on("The menu: the forge's own ticked, then Jira and Beads", "combobox", "Tracker for Storefront", "menuitemcheckbox", "Forge"),
    step("Then the tracker mods: Shortcut ships with Armada and was never tried", Verb::Look, "menuitemcheckbox", "Shortcut, Not tried"),
    step("acme-issues passed its try; acme-legacy is switched off in Mods, and still pickable", Verb::Look, "menuitemcheckbox", "acme-legacy, Off"),
    press_on("Jira picked with no keys: one line under the row names the keys it lacks", "menuitemcheckbox", "Jira", "alert", "The jira tracker needs `site`, and `project` or `jql` to say which issues it lists"),
    step("Esc closes Settings", Verb::Key("escape"), "button", "Menu"),
];

/// `first-mate-contract`: Settings › First mate under Armada. A kind of change it brings turns on, a file it flags is added,
/// its example under UI changes is corrected in place, a thing it does on its own moves from Try to On, a daily token cap it passed is raised, Jobs pause at night,
/// and the whole contract opens as text.
pub const FIRST_MATE: &str = "first-mate-contract";

pub static FIRST_MATE_STEPS: &[Step] = &[
    step("\u{2318}, opens Settings editing every project", Verb::Key("cmd-,"), "combobox", "Editing Every project"),
    press_on("The picker", "combobox", "Editing Every project", "menu", "Editing"),
    step("\u{2193} twice and Enter pick Armada", Verb::Keys(&["down", "down", "enter"]), "combobox", "Editing Armada"),
    press_on("First mate, under Project: whether it runs, its name and its colour", "button", "First mate", "row", "Runs"),
    step("What it brings you before approving: UI changes, and a line in your own words", Verb::Lead("region", "First mate"), "row", "Brings you before approving"),
    step("Under each line, its two examples: one it would bring you and one it would not", Verb::Lead("region", "First mate"), "textbox", "Would bring, under UI changes"),
    press_on("An example it got wrong changes in place", "textbox", "Would not, under UI changes", "textbox", "Would not, under UI changes"),
    step("Its words chosen", Verb::Keys(&["cmd-a"]), "textbox", "Would not, under UI changes"),
    step("Your own", Verb::Typed("A spacing change under 4px"), "textbox", "Would not, under UI changes"),
    step("Enter keeps it; the first mate reads the line again", Verb::Key("enter"), "textbox", "Would not, under UI changes"),
    press_on("Database changes turns on", "button", "Database changes", "row", "Brings you before approving"),
    step("The files it flags", Verb::Lead("region", "First mate"), "row", "Files it flags"),
    step("A file typed", Verb::Type("packages/tokens/**"), "textbox", "Add a file or folder"),
    step("Enter adds it to the list", Verb::Key("enter"), "button", "Remove packages/tokens/**"),
    step("What it does on its own: Off, Try or On for each", Verb::Lead("region", "First mate"), "row", "Does on its own"),
    press_on("Answer simple asks moves from Try to On", "radio", "Answer simple asks: On", "radio", "Answer simple asks: On"),
    step("Limits: how many Jobs build at once, no cap until you set one", Verb::Lead("region", "First mate"), "slider", "Jobs building at once: No cap"),
    press_on("A press on the slider sets it there", "slider", "Jobs building at once: No cap", "slider", "Jobs building at once: 5"),
    step("\u{2192} steps it one", Verb::Key("right"), "slider", "Jobs building at once: 6"),
    step("Daily tokens: today's spend passed it, and Reached says since when", Verb::Lead("region", "First mate"), "status", "Daily tokens reached"),
    press_on("A higher cap", "textbox", "Daily tokens", "textbox", "Daily tokens"),
    step("Its figure chosen", Verb::Keys(&["cmd-a"]), "textbox", "Daily tokens"),
    step("A figure typed", Verb::Typed("3000000"), "textbox", "Daily tokens"),
    step("Enter keeps it, its thousands set apart, and it acts again", Verb::Key("enter"), "textbox", "Daily tokens"),
    step("At night: Jobs keep running, or pause at a time", Verb::Lead("region", "First mate"), "radio", "At night: Keep running"),
    press_on("Pause at pauses them at seven", "radio", "At night: Pause at", "textbox", "Pause at"),
    step("The rules you taught it, each with a press that removes it", Verb::Lead("region", "First mate"), "row", "Rules you taught it"),
    press_on("Edit as text opens the whole contract as words", "button", "Edit as text", "textbox", "The contract as text"),
    step("Under the rules, with Save and Cancel", Verb::Lead("region", "First mate"), "textbox", "The contract as text"),
    step("Esc puts the text away", Verb::Key("escape"), "button", "Edit as text"),
];

/// `native-claims-store`: Settings › Claims store under Storefront. Deploy asks for a Cloudflare token, a paste Cloudflare cannot
/// read asks again, a token typed and Deploy again put a store up with the Macs signed in to it and the Deploy row reads Update the store, Use none takes it away, and Join by address is refused in
/// Fleet's words.
pub const CLAIMS_STORE: &str = "native-claims-store";

pub static CLAIMS_STORE_STEPS: &[Step] = &[
    step("\u{2318}, opens Settings editing every project", Verb::Key("cmd-,"), "combobox", "Editing Every project"),
    press_on("Claims store, with every project picked: each project picks its own store", "button", "Claims store", "button", "Pick a project"),
    press_on("Its press opens the picker", "button", "Pick a project", "menu", "Editing"),
    step("\u{2193} twice and Enter pick Storefront", Verb::Keys(&["down", "down", "enter"]), "combobox", "Editing Storefront"),
    step("Storefront names no store: None, and Deploy, which has a sign-in to try", Verb::Look, "button", "Deploy"),
    press_on("Deploy: Cloudflare refused every sign-in this Mac has, so a token is asked for in place", "button", "Deploy", "textbox", "Cloudflare token"),
    step("The ask says what a token needs and the three steps to make one", Verb::Look, "status", "Cloudflare needs a token that can make Workers on your account."),
    step("The test command under the token is pasted by mistake", Verb::Type("curl https://api.cloudflare.com/client/v4/user/tokens/verify"), "textbox", "Cloudflare token"),
    press_on("Deploy again: Cloudflare cannot read it as a token, so the ask comes back with a sentence that says so", "button", "Deploy again", "status", "Cloudflare could not read that as an API token. Paste the token it shows once after Create Token."),
    step("The token is typed into the emptied masked field", Verb::Type("cfut_mock_token"), "textbox", "Cloudflare token"),
    press_on("Deploy again puts the store up, and the Macs signed in to it are listed", "button", "Deploy again", "list", "Macs signed in"),
    step("The Deploy row now reads Update the store: the address it is on, and that claims and joined Macs stay", Verb::Look, "button", "Update"),
    press_on("Copy writes the store's address to the clipboard and reads Copied for a moment", "button", "Copy the address", "button", "Copied"),
    press_on("Use none: its Jobs send nothing, and the Macs go with the store", "button", "Use none", "status", "None"),
    step("Join by address: the address typed", Verb::Type("https://armada-store-acme-platform.mele.workers.dev"), "textbox", "Address"),
    step("And the team", Verb::Type("acme/platform"), "textbox", "Team"),
    press_on("Join is refused", "button", "Join", "alert", "GitHub says you are not a member of acme/platform."),
    step("Fleet's words stand under the press, the press is back, and what was typed is kept", Verb::Wheel("region", "Claims store", 600), "alert", "GitHub says you are not a member of acme/platform."),
    step("Esc closes Settings", Verb::Key("escape"), "button", "Menu"),
];

/// `native-account`: the title bar's Account row opens Settings on Account. Two logins signed in, Add a GitHub login
/// with its code and Cancel, the devices, and each project's store with the login that joins it, opening its Claims
/// store, where Joins as and a repository's own login are picked.
pub const ACCOUNT: &str = "native-account";

pub static ACCOUNT_STEPS: &[Step] = &[
    press_on("The menu at the top right holds Account", "button", "Menu", "menuitem", "Account"),
    press_on("Account opens Settings on Account: who he is, his devices, and what signing in turns on", "menuitem", "Account", "region", "Who you are"),
    step("A card for each GitHub login, signed in here, each with Sign out in the same place", Verb::Look, "button", "Sign out nmele-work"),
    step("Signed in says so under the pointer", Verb::Hover, "status", "Signed in"),
    step("Its tooltip", Verb::Later(800), "status", "Signed in"),
    press_on("Add a GitHub login: the address to type the code at, the code with Copy, and its time left", "button", "Add a GitHub login", "button", "Copy the code"),
    press_on("Copy puts the code on the clipboard and reads Copied", "button", "Copy the code", "button", "Copied"),
    press_on("Cancel puts the code away", "button", "Cancel", "button", "Add a GitHub login"),
    step("Your devices: this Mac, its tunnel, and every Mac and phone that reaches it", Verb::Wheel("region", "Account", 500), "region", "Your devices"),
    step("What it turns on: each project's store, the login that joins it, and whether this Mac has joined", Verb::Wheel("region", "Account", 2000), "list", "Project stores"),
    step("Kit comes first: whether his Kit is in step with his other Macs, and pressing it opens Kit", Verb::Look, "button", "Kit, Differs from Work Mac"),
    step("Ledger picks no login, so it has not joined, and the store's sentence says why", Verb::Hover, "status", "Not joined"),
    step("Its tooltip", Verb::Later(800), "status", "Not joined"),
    press_on("Its row opens Ledger's Claims store", "link", "Claims store for Ledger", "combobox", "Joins as, none picked"),
    press_on("Joins as lists the logins signed in here", "combobox", "Joins as, none picked", "menu", "Joins as, none picked"),
    step("Picking one joins the store as it", Verb::Keys(&["down", "enter"]), "combobox", "Joins as nickmele"),
    step("Esc closes Settings", Verb::Key("escape"), "button", "Menu"),
];

/// `native-account-repositories`: Armada's Claims store, opened from its row on Account. Armada joins as one login and
/// its repository claims as the other, which a press changes.
pub const ACCOUNT_REPOSITORIES: &str = "native-account-repositories";

pub static ACCOUNT_REPOSITORIES_STEPS: &[Step] = &[
    press_on("The menu at the top right holds Account", "button", "Menu", "menuitem", "Account"),
    press_on("Account opens Settings on Account", "menuitem", "Account", "region", "Who you are"),
    step("What it turns on", Verb::Wheel("region", "Account", 2000), "list", "Project stores"),
    press_on("Armada's row opens its Claims store", "link", "Claims store for Armada", "combobox", "Joins as nickmele"),
    step("Armada joins as nickmele; its repository armada claims as nmele-work", Verb::Look, "combobox", "armada joins as nmele-work"),
    press_on("Its press lists the logins, and None", "combobox", "armada joins as nmele-work", "menu", "armada joins as nmele-work"),
    step("Picking nickmele makes it claim as the project's login", Verb::Keys(&["down", "enter"]), "combobox", "armada joins as nickmele"),
    step("Esc closes Settings", Verb::Key("escape"), "button", "Menu"),
];

/// `native-account-ended`: the last sign-in's code ran out. Fleet's sentence and Try again stand in the dashed card,
/// and Try again shows a new code.
pub const ACCOUNT_ENDED: &str = "native-account-ended";

pub static ACCOUNT_ENDED_STEPS: &[Step] = &[
    press_on("The menu at the top right holds Account", "button", "Menu", "menuitem", "Account"),
    press_on("The last sign-in ended: Fleet's sentence, and Try again, in the dashed card", "menuitem", "Account", "status", super::mock_account::EXPIRED_SAID),
    press_on("Try again shows a new code", "button", "Try again", "button", "Copy the code"),
    step("Esc closes Settings", Verb::Key("escape"), "button", "Menu"),
];

/// `native-sign-in-app`: Settings › Account with no sign-in app yet. The one press asks GitHub to make the app on his
/// account and opens its settings page, and draws busy while Fleet answers.
pub const SIGN_IN_APP: &str = "native-sign-in-app";

pub static SIGN_IN_APP_STEPS: &[Step] = &[
    step("\u{2318}, opens Settings", Verb::Key("cmd-,"), "dialog", "Settings"),
    press_on("Account: no sign-in app is registered, so the page opens with the press that registers one", "button", "Account", "button", "Register on GitHub"),
    step("The pointer rests on it: GitHub makes the app on his account and opens its settings page, where he ticks Enable Device Flow", Verb::Hover, "button", "Register on GitHub"),
    press_on("The press asks Fleet for the page that carries the app to GitHub, and draws busy while it answers", "button", "Register on GitHub", "button", "Opening"),
];

/// `native-review-tools-rule`: a project's review tools with a switch each for running on every pull request, the rule they
/// make open in the workflow editor, and the card the Job's thread draws when the tools have run.
pub const REVIEW_RULE: &str = "native-review-tools-rule";

pub static REVIEW_RULE_STEPS: &[Step] = &[
    step("\u{2318}, opens Settings, editing every project", Verb::Key("cmd-,"), "dialog", "Settings"),
    step("\u{2318}P opens the Editing picker", Verb::Key("cmd-p"), "menu", "Editing"),
    press_on("work-api picked", "menuitem", "work-api", "button", "Pull requests"),
    press_on("Pull requests: the review tools of the project, each with its switch", "button", "Pull requests", "group", "Review tools"),
    step("Where a tool came from stands under its name, and a tool the rule narrows says how", Verb::Wheel("region", "Pull requests", 1400), "link", "Only when the PR touches the billing feature"),
    step("Possible bugs is off", Verb::Look, "switch", "Possible bugs, on"),
    press_on("A switch on adds the tool to the project's rule", "switch", "Possible bugs, on", "switch", "Possible bugs, on"),
    press_on("A switch off takes it out again", "switch", "Possible bugs, on", "switch", "Possible bugs, on"),
    press_on("The line that narrows a tool opens the rule in the workflow editor", "link", "Only when the PR touches the billing feature", "group", "Review my PRs"),
    step("Each tool of the act is a chip, with Add tool after them", Verb::Look, "combobox", "Add review tool"),
    step("A row under the sentence says what narrows each tool", Verb::Look, "combobox", "Add workflow, files or feature to Adversarial review"),
    press_on("Add tool lists the tools the rule does not run yet", "combobox", "Add review tool", "menu", "Add review tool choices"),
    step("Esc shuts the choices", Verb::Key("escape"), "combobox", "Add review tool"),
    step("Esc shuts the sentence", Verb::Key("escape"), "button", "Pull requests"),
    step("Esc closes Settings", Verb::Key("escape"), "button", "Menu"),
    press_on("A Job in the project: its pull request's checks are one card in the thread", "row", "Native Bridge foundation", "region", "PR checks finished"),
    step("Under each tool, its findings, and at the right what became of each", Verb::Look, "group", "Adversarial review"),
    step("Fixed says the commit", Verb::Hover, "listitem", "Empty cart reaches the total with no guard, Fixed \u{b7} e81b0d4"),
    step("A finding the Job left is For you", Verb::Look, "listitem", "Retry loop has no cap in sync_orders, For you"),
    step("The card links to the pull request's Review tab", Verb::Look, "link", "Open in the PR panel"),
];

/// `native-review-checks`: Pull requests › Review checks. The header holds New check, and under the title the cap per PR
/// and where the rule is kept. Every check says under its name, in one line of words, the moments it runs at, whether its
/// findings block the merge, whether it runs on its own or asks first, and the files it reads; a check switched off says
/// the same, quieter. Edit opens every setting in place: name, prompt, model, Runs on, Findings, Starts and Files, and
/// the line reads what Save kept. New check opens the same form under the header.
pub const REVIEW_CHECKS: &str = "native-review-checks";

pub static REVIEW_CHECKS_STEPS: &[Step] = &[
    step("\u{2318}, opens Settings, editing every project", Verb::Key("cmd-,"), "dialog", "Settings"),
    step("\u{2318}P opens the Editing picker", Verb::Key("cmd-p"), "menu", "Editing"),
    press_on("work-api picked", "menuitem", "work-api", "button", "Pull requests"),
    press_on("Pull requests: the review checks of the project", "button", "Pull requests", "group", "Review tools"),
    step("The header: New check beside the title, the switches' column at the right", Verb::Lead("region", "Pull requests"), "button", "New check"),
    step("Under the title, the cap per PR in dollars, and where the rule is kept", Verb::Look, "textbox", "Cap per PR"),
    step("Each check says where it came from, its model and its effort, with Edit and its switch at the right", Verb::Look, "switch", "Possible bugs, on"),
    step("Its line says when it runs, that its findings block the merge, that it runs on its own, and on all files", Verb::Look, "label", "When a PR opens and on push \u{b7} Blocks the merge \u{b7} Runs on its own \u{b7} All files"),
    step("SQL safety runs on push, on its files", Verb::Look, "label", "On push \u{b7} Blocks the merge \u{b7} Runs on its own \u{b7} src/db/**"),
    step("API breaking changes is advisory and asks you first", Verb::Look, "label", "When the Job is ready \u{b7} Advisory \u{b7} Asks you first \u{b7} api/**"),
    step("Risks is off: the same line, quieter", Verb::Look, "label", "When a PR opens \u{b7} Advisory \u{b7} Runs on its own \u{b7} All files"),
    press_on("Edit opens every setting of SQL safety in place", "button", "Edit SQL safety", "textbox", "Prompt of SQL safety"),
    step("Name, prompt and model, then Runs on, Findings, Starts and Files", Verb::Look, "group", "Runs on"),
    press_on("When the Job is ready ticked", "checkbox", "When the Job is ready", "checkbox", "When the Job is ready"),
    press_on("Findings: Advisory", "radio", "Advisory", "radio", "Advisory"),
    press_on("Starts: Ask me waits for your OK on the PR", "radio", "Ask me", "radio", "Ask me"),
    step("Another glob, after a comma", Verb::Type(", migrations/**"), "textbox", "Files SQL safety reads"),
    press_on("Save keeps them, and the line reads what was saved", "button", "Save", "label", "On push and when the Job is ready \u{b7} Advisory \u{b7} Asks you first \u{b7} src/db/**, migrations/**"),
    press_on("Edit opens on a check switched off too", "button", "Edit Risks", "textbox", "Prompt of Risks"),
    step("Esc puts it away", Verb::Key("escape"), "button", "Edit Risks"),
    press_on("New check opens the same form under the header", "button", "New check", "textbox", "New check's name"),
    step("Its name", Verb::Typed("Migrations"), "textbox", "New check's name"),
    step("Its prompt", Verb::Type("Read the migrations for a lock held across a long write."), "textbox", "New check's prompt"),
    press_on("Model opens the harness, model and effort panel, the review model first", "button", "New check's model", "menuitemcheckbox", "Review model"),
    press_on("Sonnet picked", "menuitemcheckbox", "Sonnet 5.5", "menuitemcheckbox", "Sonnet 5.5"),
    step("Esc puts the panel away, and the field says Sonnet", Verb::Key("escape"), "button", "New check's model"),
    press_on("Push ticked", "checkbox", "On push", "checkbox", "On push"),
    press_on("Findings: Block the merge", "radio", "Block the merge", "radio", "Block the merge"),
    step("The files it reads, on every trigger", Verb::Type("migrations/**"), "textbox", "New check's files"),
    press_on("Save writes it in Kit, and it joins the list switched off", "button", "Save", "switch", "Migrations, on"),
    step("Its line reads what the form set", Verb::Look, "label", "When a PR opens and on push \u{b7} Blocks the merge \u{b7} Runs on its own \u{b7} migrations/**"),
];

/// `native-judge-rules`: a project's judges drawn as the review checks are, a line of words each saying which pull requests
/// it reads, the switch that makes its rule, and Edit, which opens that rule in Lifecycles where its files are picked.
pub const JUDGE_RULES: &str = "native-judge-rules";

pub static JUDGE_RULES_STEPS: &[Step] = &[
    step("\u{2318}, opens Settings, editing every project", Verb::Key("cmd-,"), "dialog", "Settings"),
    step("\u{2318}P opens the Editing picker", Verb::Key("cmd-p"), "menu", "Editing"),
    press_on("work-api picked", "menuitem", "work-api", "button", "Pull requests"),
    press_on("Pull requests: the review checks, and under them the judges of the project", "button", "Pull requests", "group", "Judges"),
    step("Each judge has its name over where it came from, a line that says which PRs it reads, and its switch", Verb::Lead("region", "Pull requests"), "group", "Judges"),
    step("API review is off, and reads every PR once on", Verb::Look, "switch", "API review, on"),
    step("System design's rule waits for files, said in its line", Verb::Look, "label", "When the PR changes db/migrations/, except db/migrations/README.md"),
    press_on("A switch on makes a rule of that judge's own, and Edit stands beside it", "switch", "API review, on", "button", "Edit API review"),
    press_on("A switch off takes the rule away again", "switch", "API review, on", "switch", "API review, on"),
    press_on("Edit opens the judge's rule in Lifecycles, where its files are picked", "button", "Edit System design", "group", "System design on my PRs"),
    step("The rule says it changes folders and an exception, each a chip, with + Files under the chips", Verb::Look, "combobox", "Add files to If"),
    press_on("+ Files opens the picker straight under it", "combobox", "Add files to If", "textbox", "Search files"),
    step("Typing finds the files and folders of the repository, with the matched letters lit", Verb::Typed("schem"), "listitem", "db/schema.sql"),
    press_on("Add puts the file in the rule, and the picker stays open", "button", "Add db/schema.sql", "textbox", "Search files"),
    step("Esc shuts the picker, and the keys are back on + Files", Verb::Key("escape"), "combobox", "Add files to If"),
    step("Under the sentence, the files the lines pick, and the one the exception takes out struck through", Verb::Look, "listitem", "db/migrations/README.md, excepted"),
    press_on("+ Judge lists the judges the rule does not run yet", "combobox", "Add judge", "menu", "Add judge choices"),
    step("Esc shuts the choices", Verb::Key("escape"), "combobox", "Add judge"),
    step("Esc shuts the sentence", Verb::Key("escape"), "button", "Pull requests"),
    step("Esc closes Settings", Verb::Key("escape"), "button", "Menu"),
];
