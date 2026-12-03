//! Settings › First mate: a project's contract with its first mate, in rows. Whether it runs, its name and colour; what it
//! brings you before approving and the paths it flags; Off, Try or On for each thing it may do unasked; the rules you
//! taught it; and the whole of it as text. `.armada/documents/first-mate-bridge.html`, approved 2 and 3 Dec 2026.
//!
//! **Each change saves the contract whole** (`save_first_mate`), as Fleet keeps it, and the page draws what Fleet answers.
//! Limits holds how many Jobs build at once (`building_cap`), its daily token cap (`daily_tokens`) and what happens at
//! night (`nights`). Under each line of what
//! it brings stand the first mate's two examples, one it would bring and one it would not; he corrects one in place and it
//! is kept as his (`write_brings_example`), apart from the contract.

use std::collections::BTreeMap;

use std::cell::Cell;
use std::rc::Rc;

use gpui::{canvas, div, prelude::*, px, svg, AnyElement, Bounds, Context, Entity, FocusHandle, Focusable, FontWeight, Hsla, Keystroke, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Role, SharedString, Subscription, Task, Window};
use gpui_component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use ipc::{BringsExample, FirstMateContract, FirstMateNights, FirstMateSwitch, FirstMateSwitchMode as Mode, FirstMateSwitchName as Name};

use super::entries::Entry;
use super::wire::Wire;
use super::overlay::SettingsOverlay;
use super::rows::{rows_card, says, segment, segment_track, split_row, Pick, Row};
use super::view::{ghost_with, refusal, ringed, switch_track, tip};
use crate::assets::icon_path;
use crate::labels::labelled;
use crate::look::{token, Look, Token};

/// The slider's stops for Jobs building at once, the last no cap.
const CAPS: [Option<u32>; 9] = [Some(1), Some(2), Some(3), Some(4), Some(5), Some(6), Some(7), Some(8), None];

/// The stop a cap stands at: a cap past the slider's last number stands at that number.
fn cap_at(cap: Option<u32>) -> usize {
    match cap {
        None => CAPS.len() - 1,
        Some(n) => (n.clamp(1, 8) - 1) as usize,
    }
}

/// The time a night pause starts where none was set.
const NIGHT_AT: &str = "19:00";

/// A time as `HH:MM`, 00:00 to 23:59, or nothing.
fn night_at(typed: &str) -> Option<String> {
    let (hours, minutes) = typed.trim().split_once(':')?;
    let (hours, minutes) = (hours.parse::<u32>().ok()?, minutes.parse::<u32>().ok()?);
    (hours < 24 && minutes < 60 && typed.trim().len() <= 5).then(|| format!("{hours:02}:{minutes:02}"))
}

/// A daily token cap as typed: blank is no cap, and a figure may carry commas or spaces between its digits.
fn tokens_typed(typed: &str) -> Result<Option<u64>, ()> {
    let digits: String = typed.chars().filter(|one| !matches!(one, ',' | ' ' | '_')).collect();
    if digits.is_empty() {
        return Ok(None);
    }
    digits.parse::<u64>().map(Some).map_err(|_| ())
}

/// A figure with its thousands apart, as the field shows it.
fn tokens_said(tokens: u64) -> String {
    let digits = tokens.to_string();
    let mut said = String::new();
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at) % 3 == 0 {
            said.push(',');
        }
        said.push(digit);
    }
    said
}

fn cap_said(cap: Option<u32>) -> String {
    cap.map_or("No cap".to_string(), |n| n.to_string())
}

/// The kinds of change Fleet names in `brings`; any other line is his own words.
const KINDS: [(&str, &str); 3] = [("ui", "UI changes"), ("database", "Database changes"), ("api_contracts", "API contract changes")];

/// The things it may do unasked, in the order the page draws them, with what each covers.
const SWITCHES: [(Name, &str, &str); 3] = [
    (Name::AnswerSimpleAsks, "Answer simple asks", "Questions a Job could settle from the docs"),
    (Name::NudgeStuckJobs, "Nudge stuck Jobs", "Jobs looping or idle for 20 minutes"),
    (Name::FoldDuplicateWork, "Fold duplicate work", "Two Jobs doing the same thing"),
];

const MODES: [(Mode, &str); 3] = [(Mode::Off, "Off"), (Mode::Trial, "Try"), (Mode::Acting, "On")];

/// Its colours: blank is the first mate's own, and each other is a design-system token by name.
const COLOURS: [(&str, Token, &str); 4] = [("", token::OPERATOR, "Violet"), ("kind-setup", token::KIND_SETUP, "Teal"), ("kind-gate", token::KIND_GATE, "Rose"), ("kind-delivery", token::KIND_DELIVERY, "Green")];

/// The page's state: the contract read for the project picked, and its fields.
pub struct MatePage {
    project: Option<String>,
    state: Option<Result<FirstMateContract, String>>,
    saving: bool,
    refused: Option<String>,
    /// Edit as text is open, its words in `words`.
    text: bool,
    name: Entity<InputState>,
    add_brings: Entity<InputState>,
    add_path: Entity<InputState>,
    add_rule: Entity<InputState>,
    words: Entity<TextareaState>,
    keys: BTreeMap<String, FocusHandle>,
    /// Where the cap's slider is drawn, so a press or a drag on it picks the stop under the pointer.
    cap_track: Rc<Cell<Option<Bounds<Pixels>>>>,
    /// The time Jobs pause at night, while they do.
    night: Entity<InputState>,
    /// Its daily token cap, blank for none.
    tokens: Entity<InputState>,
    /// The first mate's examples under the lines it brings, and a field for each: the line, then whether it would bring it.
    examples: Vec<BringsExample>,
    example_fields: BTreeMap<(String, bool), Entity<InputState>>,
    _examples: Option<Task<()>>,
    _example_fields: Vec<Subscription>,
    _read: Option<Task<()>>,
    _save: Option<Task<()>>,
    _fields: Vec<Subscription>,
}

/// What a press does, by its name.
fn press_of(name: &str) -> Option<Press> {
    let (head, tail) = name.split_once(':').unwrap_or((name, ""));
    Some(match head {
        "runs" => Press::Runs,
        "colour" => Press::Colour(tail.parse().ok()?),
        "kind" => Press::Kind(tail.parse().ok()?),
        "remove-brings" => Press::Remove(List::Brings, tail.parse().ok()?),
        "remove-path" => Press::Remove(List::Paths, tail.parse().ok()?),
        "remove-rule" => Press::Remove(List::Rules, tail.parse().ok()?),
        "switch" => {
            let (at, mode) = tail.split_once(':')?;
            Press::Switch(at.parse().ok()?, mode.parse().ok()?)
        }
        "cap" => Press::Cap(CAPS.get(tail.parse::<usize>().ok()?).copied()?),
        "night" => Press::Night(tail.parse().ok()?),
        "edit-text" => Press::EditText,
        "save-text" => Press::SaveText,
        "cancel-text" => Press::CancelText,
        _ => return None,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum List {
    Brings,
    Paths,
    Rules,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Press {
    Runs,
    Colour(usize),
    Kind(usize),
    Remove(List, usize),
    Switch(usize, usize),
    Cap(Option<u32>),
    /// 0 keeps running, 1 pauses.
    Night(usize),
    EditText,
    SaveText,
    CancelText,
}

/// The mode a switch is in; one the contract leaves out is off.
fn mode_of(contract: &FirstMateContract, name: Name) -> Mode {
    contract.switches.iter().find(|one| one.name == name).map_or(Mode::Off, |one| one.mode)
}

/// The contract with one press applied, or `None` where the press changes nothing in it.
fn pressed(contract: &FirstMateContract, press: Press) -> Option<FirstMateContract> {
    let mut next = contract.clone();
    match press {
        Press::Runs => next.on = !next.on,
        Press::Colour(at) => next.accent = COLOURS.get(at)?.0.to_string(),
        Press::Kind(at) => {
            let kind = KINDS.get(at)?.0;
            match next.brings.iter().position(|line| line == kind) {
                Some(found) => {
                    next.brings.remove(found);
                }
                None => next.brings.insert(0, kind.to_string()),
            }
        }
        Press::Remove(list, at) => {
            let lines = match list {
                List::Brings => &mut next.brings,
                List::Paths => &mut next.pinned_paths,
                List::Rules => &mut next.rules,
            };
            // His own lines of what it brings are counted apart from the kinds Fleet names.
            let at = if list == List::Brings { own_lines(&contract.brings).nth(at)?.0 } else { at };
            if at >= lines.len() {
                return None;
            }
            lines.remove(at);
        }
        Press::Switch(at, mode) => {
            let name = SWITCHES.get(at)?.0;
            let mode = MODES.get(mode)?.0;
            next.switches.retain(|one| one.name != name);
            next.switches.push(FirstMateSwitch { name, mode });
            next.switches.sort_by_key(|one| SWITCHES.iter().position(|(name, ..)| *name == one.name));
        }
        Press::Cap(cap) if cap == contract.building_cap => return None,
        Press::Cap(cap) => next.building_cap = cap,
        Press::Night(0) if contract.nights == FirstMateNights::KeepRunning => return None,
        Press::Night(0) => next.nights = FirstMateNights::KeepRunning,
        Press::Night(1) if matches!(contract.nights, FirstMateNights::PauseAt { .. }) => return None,
        Press::Night(1) => next.nights = FirstMateNights::PauseAt { at: NIGHT_AT.to_string() },
        Press::Night(_) => return None,
        Press::EditText | Press::SaveText | Press::CancelText => return None,
    }
    Some(next)
}

/// His own lines of what it brings, with their place in `brings`.
fn own_lines(brings: &[String]) -> impl Iterator<Item = (usize, &String)> {
    brings.iter().enumerate().filter(|(_, line)| !KINDS.iter().any(|(kind, _)| kind == line))
}

impl MatePage {
    pub fn new(window: &mut Window, cx: &mut Context<SettingsOverlay>) -> MatePage {
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("First mate"));
        let add_brings = cx.new(|cx| InputState::new(window, cx).placeholder("Add what it brings you, in your words"));
        let add_path = cx.new(|cx| InputState::new(window, cx).placeholder("Add a file or folder, such as crates/ipc/**"));
        let add_rule = cx.new(|cx| InputState::new(window, cx).placeholder("Add a rule"));
        let night = cx.new(|cx| InputState::new(window, cx).placeholder(NIGHT_AT));
        let tokens = cx.new(|cx| InputState::new(window, cx).placeholder("No cap"));
        let words = cx.new(|cx| TextareaState::new(window, cx).auto_grow(6, 18));
        let enter = |field: &'static str| move |this: &mut SettingsOverlay, _: &Entity<InputState>, event: &InputEvent, window: &mut Window, cx: &mut Context<SettingsOverlay>| {
            match event {
                InputEvent::PressEnter { .. } => this.mate_typed(field, window, cx),
                InputEvent::Blur if matches!(field, "name" | "night" | "tokens") => this.mate_typed(field, window, cx),
                _ => {}
            }
        };
        let fields = vec![
            cx.subscribe_in(&name, window, enter("name")),
            cx.subscribe_in(&add_brings, window, enter("brings")),
            cx.subscribe_in(&add_path, window, enter("path")),
            cx.subscribe_in(&add_rule, window, enter("rule")),
            cx.subscribe_in(&night, window, enter("night")),
            cx.subscribe_in(&tokens, window, enter("tokens")),
        ];
        MatePage {
            project: None,
            state: None,
            saving: false,
            refused: None,
            text: false,
            name,
            add_brings,
            add_path,
            add_rule,
            words,
            keys: BTreeMap::new(),
            cap_track: Rc::default(),
            night,
            tokens,
            examples: Vec::new(),
            example_fields: BTreeMap::new(),
            _examples: None,
            _example_fields: Vec::new(),
            _read: None,
            _save: None,
            _fields: fields,
        }
    }

    /// Settings opened again: the contract is read again the next time the page is drawn.
    pub fn reopen(&mut self) {
        self.project = None;
        self.text = false;
    }

    fn contract(&self) -> Option<&FirstMateContract> {
        self.state.as_ref().and_then(|state| state.as_ref().ok())
    }

    /// The names of the presses the page draws, in the order Tab reaches them.
    fn presses(&self) -> Vec<String> {
        let Some(contract) = self.contract() else { return Vec::new() };
        let mut names = vec!["runs".to_string()];
        names.extend((0..COLOURS.len()).map(|at| format!("colour:{at}")));
        names.extend((0..KINDS.len()).map(|at| format!("kind:{at}")));
        names.extend((0..own_lines(&contract.brings).count()).map(|at| format!("remove-brings:{at}")));
        names.extend((0..contract.pinned_paths.len()).map(|at| format!("remove-path:{at}")));
        names.push("cap".to_string());
        names.extend(["night:0".to_string(), "night:1".to_string()]);
        for at in 0..SWITCHES.len() {
            names.extend((0..MODES.len()).map(|mode| format!("switch:{at}:{mode}")));
        }
        names.extend((0..contract.rules.len()).map(|at| format!("remove-rule:{at}")));
        if self.text {
            names.extend(["save-text".to_string(), "cancel-text".to_string()]);
        } else {
            names.push("edit-text".to_string());
        }
        names
    }
}

impl SettingsOverlay {
    /// Read the contract of the project picked, once each time the page is drawn for one.
    pub(super) fn read_mate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((id, _)) = self.scope.project.clone() else {
            self.mate.project = None;
            return;
        };
        if self.mate.project.as_deref() == Some(id.as_str()) {
            return;
        }
        self.mate.project = Some(id.clone());
        self.mate.state = None;
        self.mate.refused = None;
        self.mate.text = false;
        let read = self.wire.first_mate(&id, cx);
        self.mate._read = Some(cx.spawn_in(window, async move |this, cx| {
            let answer = read.await;
            let _ = this.update_in(cx, |this, window, cx| {
                if this.mate.project.as_deref() == Some(id.as_str()) {
                    this.mate_took(answer.map_err(|refused| refused.said), window, cx);
                }
            });
        }));
    }

    /// What Fleet answered: the contract is drawn, and its name put in its field.
    fn mate_took(&mut self, answer: Result<FirstMateContract, String>, window: &mut Window, cx: &mut Context<Self>) {
        if let Ok(contract) = &answer {
            // The switch beside the first mate's name reads what Settings last had from Fleet, and this from it.
            if let Some(project) = self.mate.project.clone() {
                crate::jobs::first_mate::contract_kept(&project, contract, cx);
            }
            let name = contract.name.clone();
            self.mate.name.update(cx, |state, cx| state.set_value(name, window, cx));
            let at = match &contract.nights {
                FirstMateNights::PauseAt { at } => at.clone(),
                FirstMateNights::KeepRunning => NIGHT_AT.to_string(),
            };
            self.mate.night.update(cx, |state, cx| state.set_value(at, window, cx));
            let tokens = contract.daily_tokens.map(tokens_said).unwrap_or_default();
            self.mate.tokens.update(cx, |state, cx| state.set_value(tokens, window, cx));
            self.read_examples(window, cx);
        }
        self.mate.state = Some(answer);
        self.mate_keys(cx);
        cx.notify();
    }

    /// A key for every press the page draws.
    pub(super) fn mate_keys(&mut self, cx: &mut Context<Self>) {
        for name in self.mate.presses() {
            self.mate.keys.entry(name).or_insert_with(|| cx.focus_handle().tab_stop(true));
        }
    }

    /// The page's stops, in the order it draws them, its fields among them.
    pub(super) fn mate_stops(&self, cx: &gpui::App) -> Vec<FocusHandle> {
        let page = &self.mate;
        let key = |name: &str| page.keys.get(name).cloned();
        let field = |input: &Entity<InputState>| input.read(cx).focus_handle(cx);
        let Some(contract) = page.contract() else { return Vec::new() };
        let mut stops: Vec<FocusHandle> = Vec::new();
        stops.extend(key("runs"));
        stops.push(field(&page.name));
        stops.extend((0..COLOURS.len()).filter_map(|at| key(&format!("colour:{at}"))));
        stops.extend((0..KINDS.len()).filter_map(|at| key(&format!("kind:{at}"))));
        let examples = |line: &String| [true, false].into_iter().filter_map(|bring| page.example_fields.get(&(line.clone(), bring)).map(|input| field(input))).collect::<Vec<_>>();
        for (kind, _) in KINDS.iter().filter(|(kind, _)| contract.brings.iter().any(|line| line == kind)) {
            stops.extend(examples(&kind.to_string()));
        }
        for (at, (_, line)) in own_lines(&contract.brings).enumerate() {
            stops.extend(key(&format!("remove-brings:{at}")));
            stops.extend(examples(line));
        }
        stops.push(field(&page.add_brings));
        stops.extend((0..contract.pinned_paths.len()).filter_map(|at| key(&format!("remove-path:{at}"))));
        stops.push(field(&page.add_path));
        for at in 0..SWITCHES.len() {
            stops.extend((0..MODES.len()).filter_map(|mode| key(&format!("switch:{at}:{mode}"))));
        }
        stops.extend(key("cap"));
        stops.push(field(&page.tokens));
        stops.extend(key("night:0"));
        stops.extend(key("night:1"));
        if matches!(contract.nights, FirstMateNights::PauseAt { .. }) {
            stops.push(field(&page.night));
        }
        stops.extend((0..contract.rules.len()).filter_map(|at| key(&format!("remove-rule:{at}"))));
        stops.push(field(&page.add_rule));
        if page.text {
            stops.push(page.words.read(cx).focus_handle(cx));
            stops.extend(key("save-text"));
            stops.extend(key("cancel-text"));
        } else {
            stops.extend(key("edit-text"));
        }
        stops
    }

    /// Enter or Space on a press presses it.
    pub(super) fn mate_key(&mut self, key: &Keystroke, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let mods = &key.modifiers;
        if mods.platform || mods.control || mods.alt {
            return false;
        }
        let on_cap = self.mate.keys.get("cap").is_some_and(|focus| focus.is_focused(window));
        match key.key.as_str() {
            "left" | "right" if on_cap => {
                let Some(contract) = self.mate.contract() else { return false };
                let at = cap_at(contract.building_cap);
                let next = if key.key == "left" { at.saturating_sub(1) } else { (at + 1).min(CAPS.len() - 1) };
                self.press_mate(&format!("cap:{next}"), window, cx);
                true
            }
            "escape" if self.mate.text => {
                self.press_mate("cancel-text", window, cx);
                true
            }
            "enter" | "space" if !on_cap => {
                let Some(name) = self.mate.keys.iter().find(|(name, focus)| focus.is_focused(window) && self.mate.presses().contains(name)).map(|(name, _)| name.clone()) else { return false };
                self.press_mate(&name, window, cx);
                true
            }
            _ => false,
        }
    }

    pub(super) fn press_mate(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(press) = press_of(name) else { return };
        let Some(contract) = self.mate.contract().cloned() else { return };
        match press {
            Press::EditText => {
                let words = contract.words.clone();
                self.mate.words.update(cx, |state, cx| state.set_value(words, window, cx));
                self.mate.text = true;
                self.mate_keys(cx);
                let focus = self.mate.words.read(cx).focus_handle(cx);
                window.focus(&focus, cx);
                cx.notify();
            }
            Press::CancelText => {
                self.mate.text = false;
                self.mate_keys(cx);
                if let Some(focus) = self.mate.keys.get("edit-text").cloned() {
                    window.focus(&focus, cx);
                }
                cx.notify();
            }
            Press::SaveText => {
                let words = self.mate.words.read(cx).value().to_string();
                self.mate.text = false;
                self.mate_keys(cx);
                self.save_mate(FirstMateContract { words, ..contract }, window, cx);
            }
            _ => {
                if let Some(next) = pressed(&contract, press) {
                    self.save_mate(next, window, cx);
                }
            }
        }
    }

    /// Enter in a field: the name is saved as typed, and an Add field adds its line and empties.
    fn mate_typed(&mut self, field: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(contract) = self.mate.contract().cloned() else { return };
        // His words stay in the field where the change cannot be sent.
        if self.held_elsewhere(cx) {
            return;
        }
        let input = match field {
            "name" => &self.mate.name,
            "brings" => &self.mate.add_brings,
            "path" => &self.mate.add_path,
            "night" => &self.mate.night,
            "tokens" => &self.mate.tokens,
            _ => &self.mate.add_rule,
        }
        .clone();
        let typed = input.read(cx).value().trim().to_string();
        let mut next = contract.clone();
        match field {
            "name" if typed != contract.name => next.name = typed,
            "name" => return,
            "tokens" => {
                let Ok(cap) = tokens_typed(&typed) else {
                    self.mate.refused = Some(format!("{typed} is not a number of tokens. Write it as 2,000,000, or leave it blank for no cap."));
                    cx.notify();
                    return;
                };
                if cap == contract.daily_tokens {
                    return;
                }
                next.daily_tokens = cap;
                self.save_mate(next, window, cx);
                return;
            }
            "night" => {
                let Some(at) = night_at(&typed) else {
                    self.mate.refused = Some(format!("{typed} is not a time. Write it as 19:00."));
                    cx.notify();
                    return;
                };
                if contract.nights == (FirstMateNights::PauseAt { at: at.clone() }) {
                    return;
                }
                next.nights = FirstMateNights::PauseAt { at };
                self.save_mate(next, window, cx);
                return;
            }
            _ if typed.is_empty() => return,
            "brings" => next.brings.push(typed),
            "path" => next.pinned_paths.push(typed),
            _ => next.rules.push(typed),
        }
        if field != "name" {
            input.update(cx, |state, cx| state.set_value("", window, cx));
        }
        self.save_mate(next, window, cx);
    }

    /// The Mac that keeps the project on show, by name, where this Mac holds only its copy: its first mate is changed there,
    /// since a copy takes no save of it yet.
    fn kept_on(&self, cx: &gpui::App) -> Option<String> {
        let (project, _) = self.scope.project.as_ref()?;
        let mac = match &self.wire {
            Wire::Live(fleet) => fleet.read(cx).held().projects.as_ref()?.projects.iter().find(|one| &one.id == project)?.mac.clone(),
            Wire::Mock(mock) => mock.projects.projects.iter().find(|one| &one.id == project)?.mac.clone(),
        }?;
        Some(crate::pairing::macs(cx).iter().find(|one| one.id == mac).map_or(mac, |one| one.name.clone()))
    }

    /// Where the project is another Mac's, a change is not sent, and the page says where to make it. True where it was held.
    fn held_elsewhere(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(mac) = self.kept_on(cx) else { return false };
        self.mate.refused = Some(format!("Kept on {mac}. Change its first mate there."));
        cx.notify();
        true
    }

    /// The contract saved whole; the page draws what Fleet kept, or says why it kept nothing.
    fn save_mate(&mut self, contract: FirstMateContract, window: &mut Window, cx: &mut Context<Self>) {
        let Some(project) = self.mate.project.clone() else { return };
        if self.held_elsewhere(cx) {
            return;
        }
        self.mate.saving = true;
        self.mate.refused = None;
        // Drawn at once as he left it, so a press answers under his finger; Fleet's answer replaces it.
        self.mate.state = Some(Ok(contract.clone()));
        self.mate_keys(cx);
        let save = self.wire.save_first_mate(&project, contract, cx);
        self.mate._save = Some(cx.spawn_in(window, async move |this, cx| {
            let answer = save.await;
            let _ = this.update_in(cx, |this, window, cx| {
                if this.mate.project.as_deref() != Some(project.as_str()) {
                    return;
                }
                this.mate.saving = false;
                match answer {
                    Ok(kept) => this.mate_took(Ok(kept), window, cx),
                    Err(refused) => {
                        this.mate.refused = Some(refused.said);
                        // What Fleet still keeps is read again, so the page never shows a change it refused.
                        this.mate.project = None;
                        this.read_mate(window, cx);
                        cx.notify();
                    }
                }
            });
        }));
        cx.notify();
    }

    /// Read the first mate's examples under the lines it brings, and give each a field with its words.
    fn read_examples(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(project) = self.mate.project.clone() else { return };
        let read = self.wire.brings_examples(&project, cx);
        self.mate._examples = Some(cx.spawn_in(window, async move |this, cx| {
            let answer = read.await;
            let _ = this.update_in(cx, |this, window, cx| {
                if this.mate.project.as_deref() != Some(project.as_str()) {
                    return;
                }
                match answer {
                    Ok(examples) => this.took_examples(examples.examples, window, cx),
                    Err(refused) => crate::log::Note::warn("the first mate's examples were not read").field("why", refused.said.as_str()).emit(),
                }
            });
        }));
    }

    fn took_examples(&mut self, examples: Vec<BringsExample>, window: &mut Window, cx: &mut Context<Self>) {
        for example in &examples {
            for (bring, words) in [(true, &example.would_bring), (false, &example.would_not)] {
                let key = (example.line.clone(), bring);
                let input = match self.mate.example_fields.get(&key) {
                    Some(input) => input.clone(),
                    None => {
                        let input = cx.new(|cx| InputState::new(window, cx));
                        let line = example.line.clone();
                        let saves = cx.subscribe_in(&input, window, move |this, _, event: &InputEvent, window, cx| match event {
                            InputEvent::PressEnter { .. } | InputEvent::Blur => this.save_example(&line, window, cx),
                            _ => {}
                        });
                        self.mate._example_fields.push(saves);
                        self.mate.example_fields.insert(key, input.clone());
                        input
                    }
                };
                let words = words.clone();
                input.update(cx, |state, cx| state.set_value(words, window, cx));
            }
        }
        self.mate.examples = examples;
        cx.notify();
    }

    /// His correction of a line's examples, kept as he wrote it; the first mate reads it the next time it reads the line.
    fn save_example(&mut self, line: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(project) = self.mate.project.clone() else { return };
        let Some(kept) = self.mate.examples.iter().find(|one| one.line == line).cloned() else { return };
        let typed = |bring: bool| self.mate.example_fields.get(&(line.to_string(), bring)).map(|input| input.read(cx).value().trim().to_string()).unwrap_or_default();
        let (would_bring, would_not) = (typed(true), typed(false));
        if would_bring == kept.would_bring && would_not == kept.would_not || self.held_elsewhere(cx) {
            return;
        }
        let write = ipc::WriteBringsExample { line: line.to_string(), would_bring, would_not };
        let save = self.wire.write_brings_example(&project, write, cx);
        self.mate.refused = None;
        self.mate._examples = Some(cx.spawn_in(window, async move |this, cx| {
            let answer = save.await;
            let _ = this.update_in(cx, |this, window, cx| {
                match answer {
                    Ok(kept) => {
                        let mut examples = this.mate.examples.clone();
                        examples.iter_mut().filter(|one| one.line == kept.line).for_each(|one| *one = kept.clone());
                        this.took_examples(examples, window, cx);
                    }
                    Err(refused) => {
                        this.mate.refused = Some(refused.said);
                        let examples = this.mate.examples.clone();
                        this.took_examples(examples, window, cx);
                    }
                }
            });
        }));
    }

    // ---- drawing --------------------------------------------------------------------------------

    pub(super) fn render_mate(&self, entry: &'static Entry, look: &Look, window: &Window, cx: &Context<Self>) -> AnyElement {
        let Some((_, project)) = &self.scope.project else {
            return self.rows_page(entry, "Each project has its own first mate.".into(), false, Vec::new(), Vec::new(), look, window, cx);
        };
        let purpose = SharedString::from(match self.kept_on(cx) {
            Some(mac) => format!("{project} is kept on {mac}, so its first mate is changed there."),
            None => format!("What {project}'s first mate brings you, and what it does on its own."),
        });
        let cards = match &self.mate.state {
            Some(Ok(contract)) => self.mate_cards(contract, look, window, cx),
            Some(Err(said)) => vec![labelled(refusal(look, said.clone()).id("mate-read-refused"), Role::Alert, said.clone()).into_any_element()],
            None => vec![self.row_bones(look, self.spread(look, window, cx))],
        };
        self.rows_page(entry, purpose, false, Vec::new(), cards, look, window, cx)
    }

    fn mate_cards(&self, contract: &FirstMateContract, look: &Look, window: &Window, cx: &Context<Self>) -> Vec<AnyElement> {
        let spread = self.spread(look, window, cx);
        let page = &self.mate;
        let own = look.color(COLOURS.iter().find(|(word, ..)| *word == contract.accent).map_or(token::OPERATOR, |(_, colour, _)| *colour));
        let row = |id: &str, title: &str, said: Option<&str>, control: AnyElement, first: bool| {
            let row = Row {
                id: SharedString::from(format!("mate-row-{id}")),
                title: SharedString::from(title.to_string()),
                tip: None,
                chips: Vec::new(),
                says: said.map(|said| says(look, said.to_string()).into_any_element()).into_iter().collect(),
                changed: false,
                glyph: None,
                control,
            };
            labelled(split_row(look, spread, row, first), Role::Row, title.to_string()).into_any_element()
        };
        let mut cards = Vec::new();

        // Whether it runs, and what it is called.
        let runs = self.mate_press(look, "runs", if contract.on { "On" } else { "Off" }, window, cx, |press| press.child(switch_track(look, contract.on, false)));
        let colours = div().flex().gap(look.length(token::SPACE_2)).children(COLOURS.iter().enumerate().map(|(at, (word, colour, said))| {
            let on = *word == contract.accent;
            self.mate_press(look, &format!("colour:{at}"), said, window, cx, |press| {
                press
                    .size(look.length(token::SPACE_6))
                    .rounded_full()
                    .border_2()
                    .border_color(if on { look.color(token::FG_DEFAULT) } else { gpui::transparent_black() })
                    .child(div().m(px(2.)).size_full().rounded_full().bg(look.color(*colour)))
                    .tooltip(tip(*said))
            })
        }));
        cards.push(
            rows_card(
                look,
                "mate-who",
                vec![
                    row("runs", "Runs", Some("Off ends its session; its row stays, grey."), div().flex().child(runs).into_any_element(), true),
                    row("name", "Name", Some("What its row and its items are called."), field(look, "mate-name", "Name", &page.name), false),
                    row("colour", "Colour", None, colours.into_any_element(), false),
                ],
            )
            .into_any_element(),
        );

        // What it brings you before approving, and the paths it flags.
        let kinds = div().flex().flex_wrap().gap(look.length(token::SPACE_2)).children(KINDS.iter().enumerate().map(|(at, (kind, said))| {
            let on = contract.brings.iter().any(|line| line == kind);
            self.mate_press(look, &format!("kind:{at}"), said, window, cx, |press| pill(look, press, on, own).child(*said))
        }));
        let kind_examples = KINDS.iter().filter(|(kind, _)| contract.brings.iter().any(|line| line == kind)).filter_map(|(kind, said)| self.examples_of(look, kind, Some(said))).collect::<Vec<_>>();
        let own_words = own_lines(&contract.brings)
            .enumerate()
            .map(|(at, (_, line))| div().flex().flex_col().gap(look.length(token::SPACE_1)).child(self.mate_line(look, &format!("remove-brings:{at}"), line, window, cx)).children(self.examples_of(look, line, None)).into_any_element())
            .collect::<Vec<_>>();
        let brings = div()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_2))
            .child(kinds)
            .children(kind_examples)
            .children(own_words)
            .child(field(look, "mate-add-brings", "Add what it brings you", &page.add_brings));
        let paths = div()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_2))
            .children(contract.pinned_paths.iter().enumerate().map(|(at, path)| self.mate_line(look, &format!("remove-path:{at}"), path, window, cx)))
            .child(field(look, "mate-add-path", "Add a file or folder", &page.add_path));
        cards.push(
            rows_card(
                look,
                "mate-brings",
                vec![
                    row("brings", "Brings you before approving", Some("It asks you about these and settles the rest."), brings.into_any_element(), true),
                    row("paths", "Files it flags", Some("A Job that changes any of these is brought to you."), paths.into_any_element(), false),
                ],
            )
            .into_any_element(),
        );

        // What it does on its own.
        let mut acts = vec![row("acts", "Does on its own", Some("Try: it tells you what it would have done, and does nothing."), div().into_any_element(), true)];
        acts.extend(SWITCHES.iter().enumerate().map(|(at, (name, title, said))| {
            let now = mode_of(contract, *name);
            let track = segment_track(look, SharedString::from(format!("mate-modes-{at}"))).children(MODES.iter().enumerate().map(|(n, (mode, word))| {
                let pick = if *mode == now { Pick::Set } else { Pick::No };
                let name = format!("switch:{at}:{n}");
                let focus = self.mate.keys.get(&name).cloned();
                let segment = segment(look, SharedString::from(format!("mate-{name}")), SharedString::from(*word), pick, false)
                    .on_click(cx.listener(move |this, _, window, cx| this.press_mate(&name, window, cx)));
                let segment = match focus {
                    Some(focus) => ringed(look, segment, &focus, window).track_focus(&focus),
                    None => segment,
                };
                labelled(segment, Role::RadioButton, format!("{title}: {word}")).into_any_element()
            }));
            row(&format!("switch-{at}"), title, Some(said), div().flex().child(labelled(track, Role::RadioGroup, title.to_string())).into_any_element(), false)
        }));
        cards.push(rows_card(look, "mate-acts", acts).into_any_element());

        // How far it lets the project run.
        cards.push(
            rows_card(
                look,
                "mate-limits",
                vec![
                    row("cap", "Jobs building at once", Some("Past this, it holds a Job's start and starts it once one lands."), self.cap_slider(contract, look, window, cx), true),
                    row("tokens", "Daily tokens", Some("Past this, it stops acting until midnight and Jobs ask you directly."), self.tokens_field(contract, look, window, cx), false),
                    row("night", "At night", Some("Paused Jobs resume in the morning when you are back."), self.night_choice(contract, look, window, cx), false),
                ],
            )
            .into_any_element(),
        );

        // The rules it was taught.
        let rules = div()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_2))
            .children(contract.rules.iter().enumerate().map(|(at, rule)| self.mate_line(look, &format!("remove-rule:{at}"), rule, window, cx)))
            .child(field(look, "mate-add-rule", "Add a rule", &page.add_rule));
        cards.push(rows_card(look, "mate-rules", vec![row("rules", "Rules you taught it", Some("It keeps to these over anything else."), rules.into_any_element(), true)]).into_any_element());

        // The whole of it as text.
        if page.text {
            let box_ = labelled(
                div().id("mate-words").key_context(crate::keymap::TEXT_BOX).text_size(look.length(token::TEXT_SM)).child(Textarea::new(&page.words)),
                Role::TextInput,
                "The contract as text",
            );
            let presses = div()
                .flex()
                .gap(look.length(token::SPACE_2))
                .child(self.mate_press(look, "save-text", "Save", window, cx, |press| button(look, press, true).child("Save")))
                .child(self.mate_press(look, "cancel-text", "Cancel", window, cx, |press| button(look, press, false).child("Cancel")));
            cards.push(
                rows_card(look, "mate-text", vec![div().id("mate-text-body").flex().flex_col().gap(look.length(token::SPACE_3)).p(look.length(token::SPACE_6)).child(box_).child(presses).into_any_element()])
                    .into_any_element(),
            );
        } else {
            let edit = self.mate_press(look, "edit-text", "Edit as text", window, cx, |press| {
                press.child(ghost_with(look, "mate-edit-text-face", Some("file"), "Edit as text", false))
            });
            cards.push(div().flex().child(edit).into_any_element());
        }
        if let Some(said) = &page.refused {
            cards.push(labelled(refusal(look, said.clone()).id("mate-refused"), Role::Alert, said.clone()).into_any_element());
        }
        cards
    }

    /// The stop under the pointer on the cap's slider, saved where it moved.
    fn slide_cap(&mut self, x: Pixels, window: &mut Window, cx: &mut Context<Self>) {
        let Some(bounds) = self.mate.cap_track.get() else { return };
        let share = ((x - bounds.origin.x) / bounds.size.width).clamp(0., 1.);
        let at = ((CAPS.len() - 1) as f32 * share).round() as usize;
        self.press_mate(&format!("cap:{at}"), window, cx);
    }

    /// Jobs building at once as a slider of stops, 1 to 8 and then no cap, its value at its right.
    fn cap_slider(&self, contract: &FirstMateContract, look: &Look, window: &Window, cx: &Context<Self>) -> AnyElement {
        let share = cap_at(contract.building_cap) as f32 / (CAPS.len() - 1) as f32;
        let rail = look.length(token::SPACE_1);
        let knob = look.length(token::SPACE_4);
        let tall = look.length(token::H_BADGE);
        let kept = self.mate.cap_track.clone();
        let focus = self.mate.keys.get("cap").cloned();
        let focused = focus.as_ref().is_some_and(|focus| focus.is_focused(window));
        let track = div()
            .id("mate-cap")
            .relative()
            .w(look.length(token::SPACE_12) * 4.)
            .h(tall)
            .cursor_pointer()
            .child(canvas(move |bounds, _, _| kept.set(Some(bounds)), |_, _, _, _| {}).absolute().left_0().top_0().size_full())
            .child(div().absolute().left_0().right_0().top(tall / 2. - rail / 2.).h(rail).rounded(look.length(token::RADIUS_SM)).bg(look.color(token::BG_HOVER)))
            .child(
                div()
                    .absolute()
                    .top(tall / 2. - knob / 2.)
                    .left(gpui::relative(share))
                    .ml(-knob * share)
                    .size(knob)
                    .rounded_full()
                    .bg(look.color(token::FG_DEFAULT))
                    .when(focused, |knob| knob.border(look.length(token::FOCUS_RING_WIDTH)).border_color(super::view::ring_colour(look))),
            )
            .on_mouse_down(MouseButton::Left, cx.listener(|this, event: &MouseDownEvent, window, cx| {
                if let Some(focus) = this.mate.keys.get("cap").cloned() {
                    window.focus(&focus, cx);
                }
                this.slide_cap(event.position.x, window, cx);
            }))
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, window, cx| {
                if event.pressed_button == Some(MouseButton::Left) {
                    this.slide_cap(event.position.x, window, cx);
                }
            }));
        let track = match &focus {
            Some(focus) => track.track_focus(focus),
            None => track,
        };
        div()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_3))
            .child(labelled(track, Role::Slider, format!("Jobs building at once: {}", cap_said(contract.building_cap))))
            .child(div().flex_none().w(look.length(token::SPACE_12)).text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_MUTED)).child(cap_said(contract.building_cap)))
            .into_any_element()
    }

    /// Its daily token cap as Settings' number field: the figure, its unit inside at the right, and Reached beside it once
    /// today's spend passed it, with when in its tooltip and no count.
    fn tokens_field(&self, contract: &FirstMateContract, look: &Look, window: &Window, cx: &Context<Self>) -> AnyElement {
        let state = &self.mate.tokens;
        let focus = state.read(cx).focus_handle(cx);
        let unit = div().text_size(look.length(token::TEXT_2XS)).line_height(look.length(token::LEADING_2XS)).text_color(look.color(token::FG_SUBTLE)).child("tokens");
        let frame = div()
            .id("mate-tokens")
            .key_context(crate::keymap::TEXT_BOX)
            .flex_none()
            .w(look.length(token::SPACE_12) * 4.)
            .h(look.length(token::H_CONTROL))
            .flex()
            .items_center()
            .rounded(look.length(token::RADIUS_MD))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_DEFAULT))
            .bg(look.color(token::BG_SUNKEN))
            .text_size(look.length(token::TEXT_BASE))
            .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
            .child(Input::new(state).appearance(false).bordered(false).suffix(unit));
        let reached = contract.past_cap_since.as_deref().map(|since| {
            let at = chrono::DateTime::parse_from_rfc3339(since).map(|at| at.with_timezone(&chrono::Local).format("%H:%M").to_string()).unwrap_or_else(|_| since.to_string());
            let said = format!("Reached at {at}. It stops acting until midnight, and Jobs ask you directly.");
            labelled(
                div()
                    .id("mate-tokens-reached")
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_1))
                    .px(look.length(token::SPACE_2))
                    .rounded_full()
                    .bg(look.color(token::STATUS_AWAITING_REVIEW).opacity(0.16))
                    .text_size(look.length(token::TEXT_XS))
                    .text_color(look.color(token::STATUS_AWAITING_REVIEW))
                    .child(svg().path(icon_path("gauge")).size(look.length(token::SPACE_3)).text_color(look.color(token::STATUS_AWAITING_REVIEW)))
                    .child("Reached")
                    .tooltip(tip(said.clone())),
                Role::Status,
                "Daily tokens reached",
            )
        });
        div().flex().items_center().gap(look.length(token::SPACE_2)).child(labelled(ringed(look, frame, &focus, window), Role::TextInput, "Daily tokens")).children(reached).into_any_element()
    }

    /// Keep running or Pause at a time, and the time while it pauses.
    fn night_choice(&self, contract: &FirstMateContract, look: &Look, window: &Window, cx: &Context<Self>) -> AnyElement {
        let pauses = matches!(contract.nights, FirstMateNights::PauseAt { .. });
        let track = segment_track(look, SharedString::from("mate-nights")).children([(0, "Keep running"), (1, "Pause at")].into_iter().map(|(n, word)| {
            let pick = if pauses == (n == 1) { Pick::Set } else { Pick::No };
            let name = format!("night:{n}");
            let focus = self.mate.keys.get(&name).cloned();
            let segment = segment(look, SharedString::from(format!("mate-{name}")), SharedString::from(word), pick, false).on_click(cx.listener(move |this, _, window, cx| this.press_mate(&name, window, cx)));
            let segment = match focus {
                Some(focus) => ringed(look, segment, &focus, window).track_focus(&focus),
                None => segment,
            };
            labelled(segment, Role::RadioButton, format!("At night: {word}")).into_any_element()
        }));
        div()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .child(labelled(track, Role::RadioGroup, "At night"))
            .when(pauses, |row| {
                row.child(labelled(div().id("mate-night-at").w(look.length(token::SPACE_12) * 1.5).key_context(crate::keymap::TEXT_BOX).text_size(look.length(token::TEXT_SM)).child(Input::new(&self.mate.night)), Role::TextInput, "Pause at"))
            })
            .into_any_element()
    }

    /// The first mate's two examples under a line it brings, each a field he corrects in place; nothing before it wrote them.
    fn examples_of(&self, look: &Look, line: &str, named: Option<&str>) -> Option<AnyElement> {
        self.mate.examples.iter().find(|one| one.line == line)?;
        let example = |bring: bool| -> Option<AnyElement> {
            let input = self.mate.example_fields.get(&(line.to_string(), bring))?;
            let (icon, hue, said) = if bring { ("check", token::STATUS_COMPLETED_SUCCESS, "Would bring") } else { ("x", token::FG_SUBTLE, "Would not") };
            Some(
                div()
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_2))
                    .child(svg().flex_none().path(icon_path(icon)).size(look.length(token::SPACE_3)).text_color(look.color(hue)))
                    .child(
                        labelled(
                            div().id(SharedString::from(format!("mate-example-{}-{line}", if bring { "bring" } else { "not" }))).flex_1().min_w_0().key_context(crate::keymap::TEXT_BOX).text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_MUTED)).child(Input::new(input).appearance(false)),
                            Role::TextInput,
                            format!("{said}, under {}", named.unwrap_or(line)),
                        ),
                    )
                    .into_any_element(),
            )
        };
        Some(
            div()
                .flex()
                .flex_col()
                .pl(look.length(token::SPACE_3))
                .children(named.map(|named| div().text_size(look.length(token::TEXT_2XS)).text_color(look.color(token::FG_SUBTLE)).child(named.to_string())))
                .children(example(true))
                .children(example(false))
                .into_any_element(),
        )
    }

    /// A press by name: its key, its ring, its click.
    fn mate_press(&self, look: &Look, name: &str, heard: &str, window: &Window, cx: &Context<Self>, face: impl FnOnce(gpui::Stateful<gpui::Div>) -> gpui::Stateful<gpui::Div>) -> AnyElement {
        let owned = name.to_string();
        let press = div()
            .id(SharedString::from(format!("mate-{name}")))
            .flex_none()
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, window, cx| this.press_mate(&owned, window, cx)));
        let press = face(press);
        let press = match self.mate.keys.get(name) {
            Some(focus) => ringed(look, press, focus, window).track_focus(focus),
            None => press,
        };
        labelled(press, Role::Button, heard.to_string()).into_any_element()
    }

    /// One line of a list, its words and the press that removes it.
    fn mate_line(&self, look: &Look, name: &str, line: &str, window: &Window, cx: &Context<Self>) -> AnyElement {
        let remove = self.mate_press(look, name, &format!("Remove {line}"), window, cx, |press| {
            press
                .flex()
                .items_center()
                .justify_center()
                .size(look.length(token::H_CONTROL_SM))
                .rounded(look.length(token::RADIUS_MD))
                .hover(|style| style.bg(look.color(token::BG_HOVER)))
                .child(svg().path(icon_path("x")).size(look.length(token::SPACE_3)).text_color(look.color(token::FG_MUTED)))
                .tooltip(tip("Remove"))
        });
        div()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .pl(look.length(token::SPACE_3))
            .pr(look.length(token::SPACE_1))
            .py(px(2.))
            .rounded(look.length(token::RADIUS_MD))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_DEFAULT))
            .bg(look.color(token::BG_SUNKEN))
            .text_size(look.length(token::TEXT_SM))
            .child(div().flex_1().min_w_0().text_color(look.color(token::FG_DEFAULT)).child(line.to_string()))
            .child(remove)
            .into_any_element()
    }
}

/// A text field as wide as its column.
fn field(look: &Look, id: &'static str, label: &'static str, input: &Entity<InputState>) -> AnyElement {
    labelled(div().id(id).w_full().key_context(crate::keymap::TEXT_BOX).text_size(look.length(token::TEXT_SM)).child(Input::new(input)), Role::TextInput, label).into_any_element()
}

/// A kind of change as a pill: filled in its colour while it brings you that kind.
fn pill(look: &Look, press: gpui::Stateful<gpui::Div>, on: bool, own: Hsla) -> gpui::Stateful<gpui::Div> {
    press
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_1))
        .px(look.length(token::SPACE_3))
        .h(look.length(token::H_CONTROL_SM))
        .rounded_full()
        .border(look.length(token::BORDER_WIDTH))
        .text_size(look.length(token::TEXT_XS))
        .when(on, |pill| pill.bg(Hsla { a: 0.16, ..own }).border_color(Hsla { a: 0.38, ..own }).text_color(own).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))))
        .when(!on, |pill| pill.border_color(look.color(token::BORDER_DEFAULT)).text_color(look.color(token::FG_MUTED)).hover(|style| style.text_color(look.color(token::FG_DEFAULT))))
}

/// Save and Cancel under the text.
fn button(look: &Look, press: gpui::Stateful<gpui::Div>, primary: bool) -> gpui::Stateful<gpui::Div> {
    press
        .flex()
        .items_center()
        .h(look.length(token::H_CONTROL_SM))
        .px(look.length(token::SPACE_3))
        .rounded(look.length(token::RADIUS_MD))
        .border(look.length(token::BORDER_WIDTH))
        .text_size(look.length(token::TEXT_XS))
        .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
        .when(primary, |button| button.bg(look.color(token::ACCENT)).border_color(look.color(token::ACCENT)).text_color(look.color(token::FG_INVERSE)))
        .when(!primary, |button| button.bg(look.color(token::BG_OVERLAY)).border_color(look.color(token::BORDER_STRONG)).text_color(look.color(token::FG_DEFAULT)))
}

/// The First mate page on `project` as it reads it from Fleet, for a test that sets a switch elsewhere and looks here.
#[cfg(test)]
impl SettingsOverlay {
    pub(crate) fn open_mate_page_on(&mut self, project: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.scope.project = Some((project.to_string(), project.to_string()));
        self.mate.project = None;
        self.read_mate(window, cx);
    }

    /// Whether the page's switch reads On; None before Fleet answered.
    pub(crate) fn mate_page_runs(&self) -> Option<bool> {
        self.mate.contract().map(|contract| contract.on)
    }

    /// Save the contract with one more taught rule, as Enter in its Add field does.
    pub(crate) fn mate_page_add_rule(&mut self, rule: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mut next) = self.mate.contract().cloned() else { return };
        next.rules.push(rule.to_string());
        self.save_mate(next, window, cx);
    }

    /// What the page says it could not do.
    pub(crate) fn mate_page_refused(&self) -> Option<&str> {
        self.mate.refused.as_deref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn armada() -> FirstMateContract {
        FirstMateContract { brings: vec!["ui".into(), "Anything that changes how a Job lands".into()], rules: vec!["Never approve a look".into()], ..Default::default() }
    }

    #[test]
    fn a_kind_turns_off_and_on_and_his_own_words_stay() {
        let off = pressed(&armada(), Press::Kind(0)).unwrap();
        assert_eq!(off.brings, vec!["Anything that changes how a Job lands"]);
        let on = pressed(&off, Press::Kind(1)).unwrap();
        assert_eq!(on.brings, vec!["database", "Anything that changes how a Job lands"]);
    }

    #[test]
    fn removing_his_first_own_line_skips_the_kinds() {
        let next = pressed(&armada(), Press::Remove(List::Brings, 0)).unwrap();
        assert_eq!(next.brings, vec!["ui"]);
    }

    #[test]
    fn a_switch_moves_to_the_mode_pressed_and_keeps_the_page_order() {
        let next = pressed(&armada(), Press::Switch(1, 2)).unwrap();
        let next = pressed(&next, Press::Switch(0, 1)).unwrap();
        assert_eq!(next.switches.iter().map(|one| (one.name, one.mode)).collect::<Vec<_>>(), vec![(Name::AnswerSimpleAsks, Mode::Trial), (Name::NudgeStuckJobs, Mode::Acting)]);
    }

    #[test]
    fn the_cap_moves_to_the_stop_pressed_and_the_last_stop_is_no_cap() {
        let contract = FirstMateContract { building_cap: Some(3), ..armada() };
        assert_eq!(cap_at(contract.building_cap), 2);
        assert_eq!(pressed(&contract, press_of("cap:4").unwrap()).unwrap().building_cap, Some(5));
        assert_eq!(pressed(&contract, press_of("cap:8").unwrap()).unwrap().building_cap, None);
        assert_eq!(pressed(&contract, press_of("cap:2").unwrap()), None);
        assert_eq!(cap_at(Some(20)), 7);
    }

    #[test]
    fn every_press_the_page_names_is_read_back() {
        for name in ["runs", "colour:3", "kind:2", "remove-brings:0", "remove-path:1", "remove-rule:0", "switch:2:1", "cap:8", "night:1", "edit-text", "save-text", "cancel-text"] {
            assert!(press_of(name).is_some(), "{name}");
        }
    }

    #[test]
    fn a_daily_cap_reads_with_its_commas_and_blank_is_no_cap() {
        assert_eq!(tokens_typed("2,000,000"), Ok(Some(2_000_000)));
        assert_eq!(tokens_typed(" "), Ok(None));
        assert_eq!(tokens_typed("lots"), Err(()));
        assert_eq!(tokens_said(2_000_000), "2,000,000");
        assert_eq!(tokens_said(950), "950");
    }

    #[test]
    fn pausing_at_night_starts_at_seven_and_keeps_a_time_he_set() {
        let paused = pressed(&armada(), press_of("night:1").unwrap()).unwrap();
        assert_eq!(paused.nights, FirstMateNights::PauseAt { at: "19:00".into() });
        assert_eq!(pressed(&paused, press_of("night:1").unwrap()), None);
        assert_eq!(pressed(&paused, press_of("night:0").unwrap()).unwrap().nights, FirstMateNights::KeepRunning);
        assert_eq!(night_at("7:30").as_deref(), Some("07:30"));
        assert_eq!(night_at("24:00"), None);
        assert_eq!(night_at("evening"), None);
    }
}

/// His other Mac keeps the project, so this Mac holds a copy whose first mate takes no save yet: the page says where to change
/// it and sends nothing.
#[cfg(test)]
mod other_mac {
    use super::*;
    use crate::settings::mock::MockFleet;

    #[gpui::test]
    fn a_copys_first_mate_is_changed_on_the_mac_that_keeps_it_and_nothing_is_sent(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            crate::look::init(cx);
            crate::pairing::hold(crate::pairing::mock_macs(true), cx);
        });
        let mut fleet = MockFleet::new();
        if let Some(armada) = fleet.projects.projects.iter_mut().find(|one| one.id == "armada") {
            armada.mac = Some("air".into());
        }
        let (overlay, cx) = cx.add_window_view(|window, cx| SettingsOverlay::new(Wire::Mock(Box::new(fleet)), window, cx));
        overlay.update_in(cx, |overlay, window, cx| overlay.open_mate_page_on("armada", window, cx));
        cx.run_until_parked();
        overlay.update_in(cx, |overlay, window, cx| overlay.mate_page_add_rule("Ask before ending a Job", window, cx));
        cx.run_until_parked();
        overlay.read_with(cx, |overlay, _| {
            assert_eq!(overlay.mate_page_refused(), Some("Kept on Air. Change its first mate there."), "the page says where");
            let Wire::Mock(mock) = &overlay.wire else { panic!("the mock wire") };
            assert!(!mock.first_mates.get("armada").is_some_and(|kept| kept.rules.iter().any(|rule| rule == "Ask before ending a Job")), "and nothing was saved");
        });
    }
}
