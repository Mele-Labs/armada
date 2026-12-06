//! `harness-picker`: the agent a Job runs on, picked from the composer's one button, Codex installed and signed in
//! from Bridge, a pull request's review runs asked on another agent, the agent rows in Settings, and the title bar's usage
//! rings with an arc and a table row for each agent. On fixtures.

use super::{scene, Screen, Step, Target, Verb};

pub const NAME: &str = "harness-picker";

const fn step(say: &'static str, verb: Verb, role: &'static str, name: &'static str) -> Step {
    Step { id: None, say, verb, target: Target { role, name } }
}

const fn press_on(say: &'static str, role: &'static str, name: &'static str, then_role: &'static str, then: &'static str) -> Step {
    step(say, Verb::PressOn(role, name), then_role, then)
}

const fn part(say: &'static str, screen: Screen, scenario: &'static str, role: &'static str, name: &'static str) -> Step {
    step(say, Verb::FreshIn(screen, scenario), role, name)
}

/// The composer's button on the Job the walk opens, before and after Codex is picked.
const ON_DEFAULT: &str = concat!(crate::settings::mock::own_agent!(), ", model Sonnet 5.5, effort low");
const ON_CODEX: &str = "Codex, model GPT-5 Codex, effort auto";
const PROXY: &str = "https://litellm.example.com";

/// The title bar's meter, and the rows of the table its card opens with, on `rings-harnesses`.
const METER: &str = super::title_bar::FIVE_WEEK;
const OWN_ROW: &str = "Agent CLI, 5-hour limit 42%, resets in 2h 14m, Weekly limit 71%, resets in 2d 17h, 4 Jobs";
const SECOND_ROW: &str = "Codex, 5-hour limit 18%, resets in 3h 40m, Weekly limit 9%, resets in 5d 4h, 2 Jobs";
const PROXY_ROW: &str = "LiteLLM, Weekly limit 28%, resets in 9d 6h, 1 Job";

pub static STEPS: &[Step] = &[
    // The composer's menu.
    press_on("A Job's composer: one button names its agent, model and effort", "row", "Audit the docs index", "button", ON_DEFAULT),
    press_on("It opens the menu: the agents on the left, the default one ticked", "button", ON_DEFAULT, "menuitemcheckbox", crate::settings::mock::own_agent!()),
    step("Its models and effort on the right", Verb::Look, "menu", "Model"),
    step("Codex is not installed on this Mac: greyed, with Install", Verb::Look, "button", "Install Codex"),
    press_on("A press on Codex says so on the right, and offers Install there too", "menuitemcheckbox", "Codex, not installed", "label", "Codex is not installed"),
    // Install and sign in.
    press_on("Install opens the setup sheet, and the install starts", "button", "Install Codex", "progressbar", "Installing Codex with Homebrew"),
    step("Once installed, it asks how Codex signs in", Verb::Later(2600), "button", "ChatGPT"),
    press_on("ChatGPT runs codex login, which opens the browser", "button", "ChatGPT", "status", "Waiting for ChatGPT in the browser"),
    press_on("Back goes to the two ways", "button", "Back", "button", "LiteLLM"),
    press_on("LiteLLM asks for the proxy's address and a key", "button", "LiteLLM", "textbox", "Proxy address"),
    step("The proxy's address", Verb::Type(PROXY), "textbox", "Proxy address"),
    step("The key is masked, and kept nowhere once sent", Verb::Type("sk-walk-key"), "textbox", "Key"),
    press_on("Sign in asks the proxy for its models", "button", "Sign in", "button", "Sign in"),
    step("Codex is signed in through LiteLLM", Verb::Later(1800), "status", "Codex is signed in through LiteLLM at https://litellm.example.com"),
    press_on("Done: back to the composer", "button", "Done", "button", ON_DEFAULT),
    // Codex picked.
    press_on("The menu again: Codex is installed now", "button", ON_DEFAULT, "menuitemcheckbox", "Codex"),
    press_on("Picking Codex moves the Job to it, and the right side holds Codex's models", "menuitemcheckbox", "Codex", "menuitemcheckbox", "Default, GPT-5 Codex"),
    step("Esc shuts it. The button names Codex, and the next message runs on it", Verb::Key("escape"), "button", ON_CODEX),
    step("The Job's row names no agent", Verb::Look, "row", "Audit the docs index"),
    // A pull request's review runs.
    part("A Job with pull requests", Screen::Jobs, "job-pulls", "row", "Fix the merge line freshness chip"),
    press_on("Its top pane's +", "row", "Fix the merge line freshness chip", "button", "Add tab: Job column"),
    press_on("Pull Requests", "button", "Add tab: Job column", "menuitem", "Pull Requests"),
    press_on("The list", "menuitem", "Pull Requests", "list", "Pull requests"),
    press_on("#2209 opens in a tab of its own", "button", "Pull request #2209 Open pull requests in Armada", "tab", "Job column: Pull request #2209"),
    step("[ goes round to Review. The rail's agent button runs on the project's choice", Verb::Key("["), "combobox", "Review agent Project's choice"),
    press_on("It opens the same menu, with no effort", "combobox", "Review agent Project's choice", "menuitemcheckbox", crate::settings::mock::own_agent!()),
    step("Codex is greyed with Install here too", Verb::Look, "button", "Install Codex"),
    press_on("Sonnet for these runs alone", "menuitemcheckbox", "Sonnet 5.5", "combobox", concat!("Review agent ", crate::settings::mock::own_agent!(), " \u{b7} Sonnet 5.5")),
    step("Esc shuts the menu", Verb::Key("escape"), "button", "Use the project's choice"),
    press_on("The arrow puts the project's choice back", "button", "Use the project's choice", "combobox", "Review agent Project's choice"),
    // Settings.
    part("Settings", Screen::Settings, "jobs-many", "button", "Menu"),
    step("\u{2318}, opens Settings", Verb::Key("cmd-,"), "dialog", "Settings"),
    press_on("Models: Reviews names the agent it runs on, above its model", "button", "Models", "combobox", "Review agent"),
    step("The Judge agent sits above the Judge model", Verb::Look, "combobox", "Judge agent"),
    press_on("Review agent lists the agents this Mac has installed", "combobox", "Review agent", "menuitemcheckbox", "Codex"),
    press_on("Picking Codex saves it", "menuitemcheckbox", "Codex", "combobox", "Review agent"),
    step("\u{2318}P opens the project picker", Verb::Key("cmd-p"), "menu", "Editing"),
    press_on("Armada", "menuitem", "Armada", "group", "For Armada"),
    press_on("Pull requests: Review agent is Armada's alone. Where it names none, reviews run on this Mac's", "button", "Pull requests", "combobox", "Review agent for Armada"),
    press_on("It offers the same agents", "combobox", "Review agent for Armada", "menuitemcheckbox", "Codex"),
    press_on("Picking Codex sets it for Armada, and the cross clears it", "menuitemcheckbox", "Codex", "button", "Clear Review agent for Armada"),
    step("Esc closes Settings", Verb::Key("escape"), "button", "Menu"),
    // The usage rings.
    scene("The title bar's rings with all three agents: each ring is a band of thin arcs, orange for the machine's own agent, blue for Codex, green for LiteLLM in the weekly band only", "rings-harnesses", "button", METER),
    step("Hover opens the card: a table with a row for each agent", Verb::Hover, "button", METER),
    step("The machine's own agent first: its two limits, when each resets, and the Jobs on it", Verb::Look, "row", OWN_ROW),
    step("Codex has both limits too", Verb::Look, "row", SECOND_ROW),
    step("LiteLLM has a weekly budget and no five-hour window, so that cell stays empty", Verb::Look, "row", PROXY_ROW),
    step("A row's mark is its agent's logo in the colour of its arcs, and its tooltip names the agent", Verb::Hover, "img", "LiteLLM"),
    step("Esc shuts the card and the keys go back to the meter", Verb::Key("escape"), "button", METER),
];
