//! Settings › Operator: the project picked's own Operator, every setting it has, each beside a live preview (the take
//! "B" he approved, 28 Nov 2026). Read through `GET /operator/settings` and changed through `POST /operator/settings`
//! (`crates/ipc/operations/list_operator_settings.toml`, `set_operator_settings.toml`).
//!
//! **A value he has not set draws grey**: `set` holds only what he set, so a field absent from it is a default. Each
//! value he set offers a reset that sends its name in `unset`. This Mac's own Operator model and effort stay on Models.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use gpui::{div, prelude::*, px, svg, AnyElement, App, Context, Entity, FocusHandle, Focusable, FontWeight, HighlightStyle, Hsla, Keystroke, Rgba, Role, SharedString, StyledText, Subscription, Task, Toggled, Window};
use gpui_component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use ipc::{OperatorDecisions, OperatorRole, OperatorSettingsList, OperatorSettingsSet, OperatorToolsSet, ProjectOperatorSettings, SetOperatorSettings};

use super::entries::Entry;
use super::models::{effort_said, efforts_of, Read};
use super::overlay::{Picking, SettingsOverlay};
use super::rows::{rows_card, segment, segment_track, Pick, FIELD_W, SELECT_W};
use super::store::refused_line;
use super::view::{bone, bounds_of, ringed, switch_track, tip};
use crate::assets::icon_path;
use crate::labels::labelled;
use crate::look::{token, Look};
use crate::operator::hue::Hue;

/// What the glyph on a row that hands the live Operator on says.
const HANDS_ON: &str = "A change here hands the live Operator on to a fresh one.";
/// What a reset's tooltip says.
const RESET: &str = "Back to the default";

/// The four tools: the name `unset` takes, its words, its registry glyph and the line under it.
const TOOLS: [(&str, &str, &str, &str); 4] = [
    ("tools.start_jobs", "Start Jobs", "play", "Starts a Job for work it finds or you ask for"),
    ("tools.merge", "Merge pull requests", "git-merge", "Lands a Job's pull request on main"),
    ("tools.end_jobs", "End Jobs", "circle-x", "Ends a Job that is done or stuck"),
    ("tools.file_issues", "File issues", "ticket", "Files an issue for work nobody does now"),
];

/// What "Before it acts" offers, by the word its focus key and Fleet take: the part's words.
const ACTS: [(&str, ipc::OperatorActs, &str); 3] = [
    ("act_then_tell", ipc::OperatorActs::ActThenTell, "Acts, then tells you"),
    ("ask_before_starting", ipc::OperatorActs::AskBeforeStarting, "Asks before starting a Job"),
    ("only_when_told", ipc::OperatorActs::OnlyWhenTold, "Waits until you say"),
];

/// What "How it asks you" offers: the value, its words and the line under them.
const ASKS: [(OperatorDecisions, &str, &str); 2] = [(OperatorDecisions::Cards, "On a card", "In front of you, with buttons to answer"), (OperatorDecisions::Chat, "In the talk", "As a question in its replies")];

/// Every field a reset can send, by the name `unset` takes.
const FIELDS: [&str; 15] = ["on", "name", "accent", "role", "words", "tools.start_jobs", "tools.merge", "tools.end_jobs", "tools.file_issues", "acts", "decisions", "output_style", "model", "effort", "prompt"];

/// The four boxes he types into, by their field.
const TEXTS: [&str; 4] = ["name", "accent", "words", "prompt"];

/// The hues a swatch offers, from the tokens: the sidebar's six tile hues, as the dark theme writes them, so a pick
/// is the same colour under any theme.
const SWATCHES: [crate::look::Token; 6] = [token::STATUS_RUNNING, token::STATUS_COMPLETED_SUCCESS, token::STATUS_AWAITING_REVIEW, token::KIND_DELIVERY, token::STATUS_ESCALATED, token::STATUS_COMPLETED_FAILED];

/// A list the page opens, by the control that opens it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Role,
    Style,
    Model,
    Effort,
}

impl Choice {
    fn key(self) -> &'static str {
        match self {
            Choice::Role => "role",
            Choice::Style => "style",
            Choice::Model => "model",
            Choice::Effort => "effort",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Choice::Role => "Role",
            Choice::Style => "Output style",
            Choice::Model => "Model",
            Choice::Effort => "Effort",
        }
    }

    fn of_key(key: &str) -> Option<Choice> {
        [Choice::Role, Choice::Style, Choice::Model, Choice::Effort].into_iter().find(|one| one.key() == key)
    }
}

/// The page's own state: what Fleet listed, the four boxes, the change out and what each refusal said.
pub struct OperatorPage {
    pub(super) read: Option<Result<OperatorSettingsList, String>>,
    asked: bool,
    /// The project whose values the boxes hold.
    filled: Option<String>,
    pub(super) name: Entity<InputState>,
    pub(super) accent: Entity<InputState>,
    pub(super) words: Entity<TextareaState>,
    pub(super) prompt: Entity<TextareaState>,
    /// The field whose change is out. One at a time.
    pub(super) out: Option<&'static str>,
    /// Fleet's refusal of a change, by its field.
    pub(super) refused: BTreeMap<&'static str, String>,
    pub(super) prompt_open: bool,
    /// What the Operator is called where he names none, as Fleet last said it: the name box's grey placeholder.
    pub(super) default_name: Option<String>,
    keys: BTreeMap<String, FocusHandle>,
    _read: Option<Task<()>>,
    _save: Option<Task<()>>,
    _fields: Vec<Subscription>,
}

impl OperatorPage {
    pub fn new(window: &mut Window, cx: &mut Context<SettingsOverlay>) -> OperatorPage {
        let name = cx.new(|cx| InputState::new(window, cx));
        let accent = cx.new(|cx| InputState::new(window, cx));
        let words = cx.new(|cx| TextareaState::new(window, cx).auto_grow(2, 6));
        let prompt = cx.new(|cx| TextareaState::new(window, cx).auto_grow(4, 16));
        let fields = vec![
            cx.subscribe_in(&name, window, |this, _, event: &InputEvent, window, cx| this.operator_typed("name", event, window, cx)),
            cx.subscribe_in(&accent, window, |this, _, event: &InputEvent, window, cx| this.operator_typed("accent", event, window, cx)),
            cx.subscribe_in(&words, window, |this, _, event: &InputEvent, window, cx| this.operator_typed("words", event, window, cx)),
            cx.subscribe_in(&prompt, window, |this, _, event: &InputEvent, window, cx| this.operator_typed("prompt", event, window, cx)),
        ];
        OperatorPage { read: None, asked: false, filled: None, name, accent, words, prompt, out: None, refused: BTreeMap::new(), prompt_open: false, default_name: None, keys: BTreeMap::new(), _read: None, _save: None, _fields: fields }
    }

    /// Settings opened again, or the page left: the list is read again and the boxes filled again next time it is drawn.
    pub fn reopen(&mut self) {
        self.asked = false;
        self.filled = None;
    }
}

/// `#rrggbb`, as Fleet takes an accent.
fn is_hex(word: &str) -> bool {
    word.len() == 7 && word.starts_with('#') && word[1..].chars().all(|c| c.is_ascii_hexdigit())
}

/// A `#rrggbb` as a colour, `None` for any other word.
pub(super) fn colour_of(word: &str) -> Option<Hsla> {
    is_hex(word).then(|| Rgba::try_from(word).ok()).flatten().map(Hsla::from)
}

fn hex_of(colour: Hsla) -> String {
    let rgba = Rgba::from(colour);
    let byte = |part: f32| (part.clamp(0., 1.) * 255.).round() as u8;
    format!("#{:02X}{:02X}{:02X}", byte(rgba.r), byte(rgba.g), byte(rgba.b))
}

/// The swatches' colours as Fleet keeps them, worked out once.
fn swatches() -> &'static [String] {
    static HELD: OnceLock<Vec<String>> = OnceLock::new();
    HELD.get_or_init(|| {
        let dark = Look::dark();
        SWATCHES.iter().map(|hue| hex_of(dark.color(*hue))).collect()
    })
}

/// The ink of a value: his own in full, a default grey.
pub(super) fn value_ink(look: &Look, set: bool) -> Hsla {
    if set {
        look.color(token::FG_DEFAULT)
    } else {
        look.color(token::FG_MUTED)
    }
}

/// A word as a sentence starts it: `partner` is `Partner`.
fn sentence(word: &str) -> String {
    let mut letters = word.chars();
    letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}

fn tool_on(tools: &ipc::OperatorTools, name: &str) -> bool {
    match name {
        "tools.start_jobs" => tools.start_jobs,
        "tools.merge" => tools.merge,
        "tools.end_jobs" => tools.end_jobs,
        _ => tools.file_issues,
    }
}

fn tool_set(set: Option<OperatorToolsSet>, name: &str) -> Option<bool> {
    let set = set?;
    match name {
        "tools.start_jobs" => set.start_jobs,
        "tools.merge" => set.merge,
        "tools.end_jobs" => set.end_jobs,
        _ => set.file_issues,
    }
}

fn tools_with(name: &str, on: bool) -> OperatorToolsSet {
    let mut tools = OperatorToolsSet::default();
    match name {
        "tools.start_jobs" => tools.start_jobs = Some(on),
        "tools.merge" => tools.merge = Some(on),
        "tools.end_jobs" => tools.end_jobs = Some(on),
        _ => tools.file_issues = Some(on),
    }
    tools
}

/// Whether he set a field, by the name `unset` takes.
fn is_set(set: &OperatorSettingsSet, field: &str) -> bool {
    match field {
        "on" => set.on.is_some(),
        "name" => set.name.is_some(),
        "accent" => set.accent.is_some(),
        "role" => set.role.is_some(),
        "words" => set.words.is_some(),
        "acts" => set.acts.is_some(),
        "decisions" => set.decisions.is_some(),
        "output_style" => set.output_style.is_some(),
        "model" => set.model.is_some(),
        "effort" => set.effort.is_some(),
        "prompt" => set.prompt.is_some(),
        tool => tool_set(set.tools, tool).is_some(),
    }
}

/// The words a box saves as he set them.
fn saved_text(set: &OperatorSettingsSet, field: &str) -> String {
    match field {
        "name" => set.name.clone(),
        "accent" => set.accent.clone(),
        "words" => set.words.clone(),
        _ => set.prompt.clone(),
    }
    .unwrap_or_default()
}

fn draft_key(project: &str, field: &str) -> String {
    format!("operator:{project}:{field}")
}

/// What the previews draw: the saved values, with what is typed in Name, the accent and Its job over them.
pub(super) struct Live {
    pub name: String,
    /// The accent as `#rrggbb`, as typed or saved; none where it is Bridge's own.
    pub accent: Option<String>,
    pub words: String,
}

impl Live {
    /// The swatch whose colour the accent is, however its letters were typed.
    fn ringed_swatch(&self) -> Option<usize> {
        let shown = self.accent.as_deref()?;
        swatches().iter().position(|hex| hex.eq_ignore_ascii_case(shown))
    }

    /// Whether Bridge's own is the pick: no accent is set.
    fn own(&self) -> bool {
        self.accent.is_none()
    }
}

/// One row of the card: its words and controls at the left, its preview at the right.
struct Line {
    id: &'static str,
    title: &'static str,
    field: &'static str,
    hands_on: bool,
    reset: Option<AnyElement>,
    controls: Vec<AnyElement>,
    preview: Option<AnyElement>,
}

impl SettingsOverlay {
    // ---- reading ----------------------------------------------------------------------------------

    /// The project picked as Fleet listed its Operator.
    pub(super) fn operator_now(&self) -> Option<&ProjectOperatorSettings> {
        let (id, _) = self.scope.project.as_ref()?;
        self.operator.read.as_ref()?.as_ref().ok()?.projects.iter().find(|one| one.project == *id)
    }

    /// Every project's Operator, as Fleet listed them.
    fn operator_listed(&self) -> Vec<&ProjectOperatorSettings> {
        self.operator.read.as_ref().and_then(|read| read.as_ref().ok()).map(|list| list.projects.iter().collect()).unwrap_or_default()
    }

    /// A row of the list picks its project in the picker, as the picker's own choice does, and the keys go to the
    /// picker, since the row is gone.
    fn open_operator_of(&mut self, project: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(picked) = self.operator_listed().into_iter().find(|one| one.project == project).map(|one| (one.project.clone(), one.project_name.clone())) else { return };
        self.edit(Some(picked), window, cx);
        window.focus(&self.scope.picker, cx);
    }

    /// Read the list once each time the page is drawn, and fill the boxes for the project picked, each from a kept
    /// draft where he left one.
    pub(super) fn read_operator(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.operator.asked {
            self.operator.asked = true;
            let read = self.wire.operator_settings(cx);
            self.operator._read = Some(cx.spawn_in(window, async move |this, cx| {
                let answer = read.await;
                let _ = this.update_in(cx, |this, _, cx| {
                    match answer {
                        Ok(list) => this.operator.read = Some(Ok(list)),
                        Err(refused) if !matches!(this.operator.read, Some(Ok(_))) => this.operator.read = Some(Err(refused.said)),
                        Err(_) => {}
                    }
                    cx.notify();
                });
            }));
        }
        self.read_models(cx);
        let Some(now) = self.operator_now().cloned() else { return };
        if self.operator.filled.as_deref() == Some(now.project.as_str()) {
            return;
        }
        self.operator.filled = Some(now.project.clone());
        self.operator.refused.clear();
        self.operator.prompt_open = false;
        for field in TEXTS {
            let words = crate::drafts::kept(&draft_key(&now.project, field), cx).unwrap_or_else(|| saved_text(&now.set, field));
            self.operator_box_set(field, &words, window, cx);
        }
        self.operator_placeholder(&now, window, cx);
    }

    fn operator_box_set(&mut self, field: &str, words: &str, window: &mut Window, cx: &mut Context<Self>) {
        let words = words.to_string();
        match field {
            "name" => self.operator.name.update(cx, |state, cx| state.set_value(words, window, cx)),
            "accent" => self.operator.accent.update(cx, |state, cx| state.set_value(words, window, cx)),
            "words" => self.operator.words.update(cx, |state, cx| state.set_value(words, window, cx)),
            _ => self.operator.prompt.update(cx, |state, cx| state.set_value(words, window, cx)),
        }
    }

    /// The name box reads the default name, grey, where he named none.
    fn operator_placeholder(&mut self, now: &ProjectOperatorSettings, window: &mut Window, cx: &mut Context<Self>) {
        if now.set.name.is_none() {
            self.operator.default_name = Some(now.settings.name.clone());
        }
        let shown = self.operator.default_name.clone().unwrap_or_default();
        self.operator.name.update(cx, |state, cx| state.set_placeholder(shown, window, cx));
    }

    fn operator_text(&self, field: &str, cx: &App) -> String {
        match field {
            "name" => self.operator.name.read(cx).value().to_string(),
            "accent" => self.operator.accent.read(cx).value().to_string(),
            "words" => self.operator.words.read(cx).value().to_string(),
            _ => self.operator.prompt.read(cx).value().to_string(),
        }
    }

    fn operator_box_focus(&self, field: &str, cx: &App) -> FocusHandle {
        match field {
            "name" => self.operator.name.read(cx).focus_handle(cx),
            "accent" => self.operator.accent.read(cx).focus_handle(cx),
            "words" => self.operator.words.read(cx).focus_handle(cx),
            _ => self.operator.prompt.read(cx).focus_handle(cx),
        }
    }

    /// What the previews draw now, unsaved typing included.
    pub(super) fn operator_live(&self, cx: &App) -> Option<Live> {
        let now = self.operator_now()?;
        let typed = self.operator_text("name", cx);
        let name = match typed.trim() {
            "" => self.operator.default_name.clone().unwrap_or_else(|| now.settings.name.clone()),
            typed => typed.to_string(),
        };
        let typed = self.operator_text("accent", cx);
        let accent = match typed.trim() {
            "" => None,
            typed => Some(typed.to_string()).filter(|typed| is_hex(typed)).or_else(|| now.settings.accent.clone().filter(|saved| is_hex(saved))),
        };
        Some(Live { name, accent, words: self.operator_text("words", cx) })
    }

    // ---- typing -----------------------------------------------------------------------------------

    /// A box changed, was left or had Enter pressed: its words are kept as a draft while they differ from what is
    /// saved, and leaving it or Enter saves them. In Its job and the prompt, Enter is a new line and ⌘Enter saves.
    pub(super) fn operator_typed(&mut self, field: &'static str, event: &InputEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            InputEvent::Change => {
                let Some(now) = self.operator_now() else { return };
                let (project, saved) = (now.project.clone(), saved_text(&now.set, field));
                let typed = self.operator_text(field, cx);
                if typed == saved {
                    crate::drafts::clear(&draft_key(&project, field), cx);
                } else {
                    crate::drafts::keep(&draft_key(&project, field), &typed, cx);
                }
                cx.notify();
            }
            InputEvent::PressEnter { secondary, .. } if matches!(field, "name" | "accent") || *secondary => self.operator_save_text(field, window, cx),
            InputEvent::Blur => self.operator_save_text(field, window, cx),
            _ => {}
        }
    }

    /// Save what a box holds where it differs from what is saved: empty is the default again.
    pub(super) fn operator_save_text(&mut self, field: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(now) = self.operator_now() else { return };
        let saved = saved_text(&now.set, field);
        let typed = self.operator_text(field, cx);
        let typed = if matches!(field, "name" | "accent") { typed.trim().to_string() } else { typed };
        if typed == saved {
            return;
        }
        if typed.trim().is_empty() {
            self.send_operator(field, OperatorSettingsSet::default(), vec![field.to_string()], window, cx);
            return;
        }
        let mut set = OperatorSettingsSet::default();
        match field {
            "name" => set.name = Some(typed),
            "accent" => set.accent = Some(typed),
            "words" => set.words = Some(typed),
            _ => set.prompt = Some(typed),
        }
        self.send_operator(field, set, Vec::new(), window, cx);
    }

    // ---- saving -----------------------------------------------------------------------------------

    /// `POST /operator/settings` for the project picked, one change at a time. The answer is the whole list; a box the
    /// change was about reads what Fleet kept, and its draft goes.
    pub(super) fn send_operator(&mut self, field: &'static str, set: OperatorSettingsSet, unset: Vec<String>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(project) = self.operator_now().map(|now| now.project.clone()) else { return };
        self.send_operator_to(project, field, set, unset, window, cx);
    }

    /// As [`Self::send_operator`], for any project: the list with no project picked switches each row's Operator.
    fn send_operator_to(&mut self, project: String, field: &'static str, set: OperatorSettingsSet, unset: Vec<String>, window: &mut Window, cx: &mut Context<Self>) {
        if self.operator.out.is_some() {
            return;
        }
        self.operator.out = Some(field);
        self.operator.refused.remove(field);
        let sent = self.wire.set_operator_settings(SetOperatorSettings { project: project.clone(), set, unset }, cx);
        self.operator._save = Some(cx.spawn_in(window, async move |this, cx| {
            let answer = sent.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.operator.out = None;
                match answer {
                    Ok(list) => {
                        this.operator.read = Some(Ok(list));
                        if TEXTS.contains(&field) {
                            if let Some(now) = this.operator_now().cloned().filter(|now| now.project == project) {
                                crate::drafts::clear(&draft_key(&project, field), cx);
                                this.operator_box_set(field, &saved_text(&now.set, field), window, cx);
                                this.operator_placeholder(&now, window, cx);
                            }
                        }
                    }
                    Err(refused) => {
                        this.operator.refused.insert(field, refused.said);
                    }
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn choose_role(&mut self, role: OperatorRole, window: &mut Window, cx: &mut Context<Self>) {
        let Some(now) = self.operator_now() else { return };
        if now.set.role == Some(role) {
            return;
        }
        self.send_operator("role", OperatorSettingsSet { role: Some(role), ..Default::default() }, Vec::new(), window, cx);
    }

    fn choose_decisions(&mut self, decisions: OperatorDecisions, window: &mut Window, cx: &mut Context<Self>) {
        let Some(now) = self.operator_now() else { return };
        if now.set.decisions == Some(decisions) {
            return;
        }
        self.send_operator("decisions", OperatorSettingsSet { decisions: Some(decisions), ..Default::default() }, Vec::new(), window, cx);
    }

    fn choose_acts(&mut self, acts: ipc::OperatorActs, window: &mut Window, cx: &mut Context<Self>) {
        let Some(now) = self.operator_now() else { return };
        if now.set.acts == Some(acts) {
            return;
        }
        self.send_operator("acts", OperatorSettingsSet { acts: Some(acts), ..Default::default() }, Vec::new(), window, cx);
    }

    /// The models the Models page offers, on, and the effort steps the same way.
    fn operator_models(&self) -> Vec<super::models::Model> {
        match self.kit_models() {
            Read::Read(models) => models.into_iter().filter(|one| one.on).collect(),
            _ => Vec::new(),
        }
    }

    fn operator_efforts(&self, now: &ProjectOperatorSettings) -> Vec<String> {
        efforts_of(&self.operator_models(), [now.settings.effort.clone()])
    }

    /// The words a list offers, by its place, and which one is in force.
    fn operator_options(&self, choice: Choice) -> Vec<(SharedString, bool)> {
        let Some(now) = self.operator_now() else { return Vec::new() };
        let said = |word: &str| SharedString::from(word.to_string());
        match choice {
            Choice::Role => OperatorRole::ALL.iter().map(|role| (said(&sentence(role.as_wire())), *role == now.settings.role)).collect(),
            Choice::Style => self.operator.read.as_ref().and_then(|read| read.as_ref().ok()).map(|list| list.styles.iter().map(|one| (said(&one.name), one.name == now.settings.output_style)).collect()).unwrap_or_default(),
            Choice::Model => self.operator_models().iter().map(|one| (said(&one.display), one.name == now.settings.model)).collect(),
            Choice::Effort => self.operator_efforts(now).iter().map(|one| (said(&effort_said(one)), *one == now.settings.effort)).collect(),
        }
    }

    fn open_operator_choice(&mut self, choice: Choice, from_keys: bool, window: &mut Window, cx: &mut Context<Self>) {
        let options = self.operator_options(choice);
        if options.is_empty() || self.operator.out.is_some() {
            return;
        }
        let role = if matches!(choice, Choice::Role) { Role::RadioGroup } else { Role::ComboBox };
        let at = bounds_of(window, cx, role, choice.label()).map(|bounds| bounds.bottom_left()).unwrap_or_default();
        self.open_choice(Picking::Operator(choice), choice.label().into(), options, at, from_keys, window, cx);
    }

    /// A list's pick, by its place: sent where it differs from what he set.
    pub(super) fn chose_operator(&mut self, choice: Choice, n: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(now) = self.operator_now().cloned() else { return };
        let mut set = OperatorSettingsSet::default();
        let field = match choice {
            Choice::Role => {
                let Some(role) = OperatorRole::ALL.get(n) else { return };
                return self.choose_role(*role, window, cx);
            }
            Choice::Style => {
                let Some(style) = self.operator.read.as_ref().and_then(|read| read.as_ref().ok()).and_then(|list| list.styles.get(n)).map(|one| one.name.clone()) else { return };
                if now.set.output_style.as_deref() == Some(style.as_str()) {
                    return;
                }
                set.output_style = Some(style);
                "output_style"
            }
            Choice::Model => {
                let Some(model) = self.operator_models().get(n).map(|one| one.name.clone()) else { return };
                if now.set.model.as_deref() == Some(model.as_str()) {
                    return;
                }
                set.model = Some(model);
                "model"
            }
            Choice::Effort => {
                let Some(effort) = self.operator_efforts(&now).get(n).cloned() else { return };
                if now.set.effort.as_deref() == Some(effort.as_str()) {
                    return;
                }
                set.effort = Some(effort);
                "effort"
            }
        };
        self.send_operator(field, set, Vec::new(), window, cx);
    }

    /// A press, by its key's name.
    pub(super) fn press_operator(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(project) = name.strip_prefix("every:") {
            return self.open_operator_of(project, window, cx);
        }
        if let Some(project) = name.strip_prefix("every-on:") {
            let Some(one) = self.operator_listed().into_iter().find(|one| one.project == project) else { return };
            let (project, on) = (one.project.clone(), one.settings.on);
            return self.send_operator_to(project, "on", OperatorSettingsSet { on: Some(!on), ..Default::default() }, Vec::new(), window, cx);
        }
        let Some(now) = self.operator_now().cloned() else { return };
        if let Some(field) = name.strip_prefix("reset:").and_then(|field| FIELDS.iter().find(|one| **one == field)) {
            if is_set(&now.set, field) {
                self.send_operator(field, OperatorSettingsSet::default(), vec![field.to_string()], window, cx);
            }
            // The reset is gone once its field is a default, so the keys go to the field's own control.
            if let Some(focus) = self.operator_field_focus(field, cx) {
                window.focus(&focus, cx);
            }
            return;
        }
        if let Some(at) = name.strip_prefix("swatch:").and_then(|at| at.parse::<usize>().ok()) {
            let Some(hex) = swatches().get(at).cloned() else { return };
            if now.set.accent.as_deref() != Some(hex.as_str()) {
                self.send_operator("accent", OperatorSettingsSet { accent: Some(hex), ..Default::default() }, Vec::new(), window, cx);
            }
            return;
        }
        if let Some(word) = name.strip_prefix("acts:") {
            if let Some((_, acts, _)) = ACTS.iter().find(|(one, _, _)| *one == word) {
                self.choose_acts(*acts, window, cx);
            }
            return;
        }
        if let Some(word) = name.strip_prefix("decide:") {
            if let Some((one, _, _)) = ASKS.iter().find(|(one, _, _)| one.as_wire() == word) {
                self.choose_decisions(*one, window, cx);
            }
            return;
        }
        if let Some(tool) = name.strip_prefix("tool:").and_then(|tool| TOOLS.iter().find(|(one, ..)| *one == tool)).map(|(one, ..)| *one) {
            let on = tool_on(&now.settings.tools, tool);
            self.send_operator(tool, OperatorSettingsSet { tools: Some(tools_with(tool, !on)), ..Default::default() }, Vec::new(), window, cx);
            return;
        }
        match name {
            "on" => self.send_operator("on", OperatorSettingsSet { on: Some(!now.settings.on), ..Default::default() }, Vec::new(), window, cx),
            "bridge-own" => {
                self.operator_box_set("accent", "", window, cx);
                if now.set.accent.is_some() {
                    self.send_operator("accent", OperatorSettingsSet::default(), vec!["accent".into()], window, cx);
                }
                cx.notify();
            }
            "fold" => {
                self.operator.prompt_open = !self.operator.prompt_open;
                // The prompt is the page's last row: its box opens below the fold unless the page follows it.
                if self.operator.prompt_open {
                    self.scope.page_scroll.scroll_to_bottom();
                }
                cx.notify();
            }
            other => {
                if let Some(choice) = Choice::of_key(other) {
                    self.open_operator_choice(choice, true, window, cx);
                }
            }
        }
    }

    // ---- keys -------------------------------------------------------------------------------------

    pub(super) fn operator_keys(&mut self, cx: &mut Context<Self>) {
        let every: Vec<String> = self.operator_listed().iter().flat_map(|one| [format!("every:{}", one.project), format!("every-on:{}", one.project)]).collect();
        let mut names: Vec<String> = ["on", "bridge-own", "role", "style", "model", "effort", "fold"].iter().map(|one| one.to_string()).collect();
        names.extend(FIELDS.iter().map(|field| format!("reset:{field}")));
        names.extend(TOOLS.iter().map(|(tool, ..)| format!("tool:{tool}")));
        names.extend(ACTS.iter().map(|(word, ..)| format!("acts:{word}")));
        names.extend(ASKS.iter().map(|(one, ..)| format!("decide:{}", one.as_wire())));
        names.extend((0..swatches().len()).map(|at| format!("swatch:{at}")));
        names.extend(every);
        for name in names {
            self.operator.keys.entry(name).or_insert_with(|| cx.focus_handle().tab_stop(true));
        }
    }

    /// The control a field is set with, by the name `unset` takes.
    fn operator_field_focus(&self, field: &str, cx: &App) -> Option<FocusHandle> {
        match field {
            "name" | "accent" | "words" => Some(self.operator_box_focus(field, cx)),
            "prompt" if self.operator.prompt_open => Some(self.operator_box_focus(field, cx)),
            "prompt" => self.operator_key_of("fold"),
            "acts" => self.operator_key_of(&format!("acts:{}", ACTS[0].0)),
            "decisions" => self.operator_key_of(&format!("decide:{}", OperatorDecisions::default().as_wire())),
            "output_style" => self.operator_key_of("style"),
            tool if tool.starts_with("tools.") => self.operator_key_of(&format!("tool:{tool}")),
            other => self.operator_key_of(other),
        }
    }

    fn operator_key_of(&self, name: &str) -> Option<FocusHandle> {
        self.operator.keys.get(name).cloned()
    }

    /// The page's stops, in the order it draws them.
    pub(super) fn operator_stops(&self, cx: &App) -> Vec<FocusHandle> {
        let key = |name: &str| self.operator_key_of(name);
        let mut stops = Vec::new();
        if self.scope.project.is_none() {
            for one in self.operator_listed() {
                stops.extend(key(&format!("every:{}", one.project)));
                stops.extend(key(&format!("every-on:{}", one.project)));
            }
            return stops;
        }
        let Some(now) = self.operator_now() else { return stops };
        let reset = |stops: &mut Vec<FocusHandle>, field: &str| {
            if is_set(&now.set, field) {
                stops.extend(key(&format!("reset:{field}")));
            }
        };
        reset(&mut stops, "on");
        stops.extend(key("on"));
        reset(&mut stops, "name");
        stops.push(self.operator_box_focus("name", cx));
        reset(&mut stops, "accent");
        stops.extend((0..swatches().len()).filter_map(|at| key(&format!("swatch:{at}"))));
        stops.push(self.operator_box_focus("accent", cx));
        stops.extend(key("bridge-own"));
        reset(&mut stops, "role");
        stops.extend(key("role"));
        reset(&mut stops, "words");
        stops.push(self.operator_box_focus("words", cx));
        for (tool, ..) in TOOLS {
            reset(&mut stops, tool);
            stops.extend(key(&format!("tool:{tool}")));
        }
        for (word, ..) in ACTS {
            stops.extend(key(&format!("acts:{word}")));
        }
        reset(&mut stops, "acts");
        reset(&mut stops, "decisions");
        for (one, ..) in ASKS {
            stops.extend(key(&format!("decide:{}", one.as_wire())));
        }
        reset(&mut stops, "output_style");
        stops.extend(key("style"));
        for field in ["model", "effort"] {
            stops.extend(key(field));
            reset(&mut stops, field);
        }
        stops.extend(key("fold"));
        reset(&mut stops, "prompt");
        if self.operator.prompt_open {
            stops.push(self.operator_box_focus("prompt", cx));
        }
        stops
    }

    /// The page's own keys: ← and → move a segment's pick, ↓ opens a list, Enter and Space press.
    pub(super) fn operator_key(&mut self, key: &Keystroke, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let mods = &key.modifiers;
        if mods.platform || mods.control || mods.alt || self.in_text(window) {
            return false;
        }
        let Some(name) = self.operator.keys.iter().find(|(_, focus)| focus.is_focused(window)).map(|(name, _)| name.clone()) else { return false };
        let word = key.key.as_str();
        // The list with no project picked: ↑ and ↓ move between its rows, from a row or its switch.
        if let Some(project) = name.strip_prefix("every:").or_else(|| name.strip_prefix("every-on:")) {
            if matches!(word, "up" | "down") {
                let listed: Vec<String> = self.operator_listed().iter().map(|one| one.project.clone()).collect();
                let at = listed.iter().position(|one| one == project).unwrap_or(0);
                let to = if word == "up" { at.checked_sub(1) } else { Some(at + 1).filter(|to| *to < listed.len()) };
                if let Some(focus) = to.and_then(|to| self.operator_key_of(&format!("every:{}", listed[to]))) {
                    crate::ui_sounds::moved();
                    window.focus(&focus, cx);
                    cx.notify();
                }
                return true;
            }
        }
        match (word, name.as_str()) {
            ("left" | "right", "role") => {
                let Some(now) = self.operator_now() else { return true };
                let at = OperatorRole::ALL.iter().position(|one| *one == now.settings.role).unwrap_or(0);
                let to = if word == "left" { at.checked_sub(1) } else { Some(at + 1).filter(|to| *to < OperatorRole::ALL.len()) };
                if let Some(to) = to {
                    crate::ui_sounds::moved();
                    self.choose_role(OperatorRole::ALL[to], window, cx);
                }
                true
            }
            ("left" | "right", name) if name.starts_with("acts:") => {
                let at = ACTS.iter().position(|(one, ..)| *one == &name["acts:".len()..]).unwrap_or(0);
                let to = if word == "left" { at.checked_sub(1) } else { Some(at + 1).filter(|to| *to < ACTS.len()) };
                if let Some(to) = to {
                    crate::ui_sounds::moved();
                    if let Some(focus) = self.operator_key_of(&format!("acts:{}", ACTS[to].0)) {
                        window.focus(&focus, cx);
                    }
                    self.choose_acts(ACTS[to].1, window, cx);
                }
                true
            }
            ("down", name) if Choice::of_key(name).is_some() => {
                self.press_operator(name, window, cx);
                true
            }
            ("enter" | "space", name) => {
                self.press_operator(name, window, cx);
                true
            }
            _ => false,
        }
    }

    // ---- drawn ------------------------------------------------------------------------------------

    pub(super) fn render_operator(&self, entry: &'static Entry, look: &Look, window: &Window, cx: &Context<Self>) -> AnyElement {
        let Some((_, project)) = &self.scope.project else {
            let band = super::rows::band(look, entry, "Each project has its own Operator.".into(), "page", true, None);
            let body = match &self.operator.read {
                Some(Ok(list)) => self.operator_every(list, look, window, cx),
                Some(Err(said)) => refused_line(look, "operator-read-refused", said),
                None => self.operator_bones(look, window, cx),
            };
            return self.operator_scroll(entry, band, vec![body], look);
        };
        let purpose = SharedString::from(format!("{project}'s own Operator. Runs while This Mac's Operator switch is on."));
        let Some(now) = self.operator_now() else {
            let band = super::rows::band(look, entry, purpose, "page", true, None);
            let body = match &self.operator.read {
                Some(Err(said)) => refused_line(look, "operator-read-refused", said),
                _ => self.operator_bones(look, window, cx),
            };
            return self.operator_scroll(entry, band, vec![body], look);
        };
        let band = super::rows::band(look, entry, purpose, "page", true, Some(self.operator_switch(now, look, window, cx)));
        let cards = self.operator_card(now, project, look, window, cx);
        self.operator_scroll(entry, band, cards, look)
    }

    fn operator_scroll(&self, entry: &Entry, band: AnyElement, cards: Vec<AnyElement>, look: &Look) -> AnyElement {
        let scroll = labelled(
            div().id("settings-page-scroll").size_full().overflow_y_scroll().track_scroll(&self.scope.page_scroll).flex().flex_col().gap(look.length(token::SPACE_4)).child(band).children(cards),
            Role::Region,
            entry.label,
        );
        div().id("settings-page").flex_1().min_w_0().h_full().child(scroll).into_any_element()
    }

    /// How wide the preview cell is beside the controls.
    fn preview_w(look: &Look) -> gpui::Pixels {
        look.length(token::SPACE_12) * 7.
    }

    /// While Fleet has not answered: rows of bones, each with its preview cell.
    fn operator_bones(&self, look: &Look, window: &Window, cx: &Context<Self>) -> AnyElement {
        let stacked = self.spread(look, window, cx).stacked;
        let rows = (0..4).map(|n| {
            let left = div().flex().flex_col().gap(look.length(token::SPACE_2)).child(bone(look, px(120.), look.length(token::LEADING_SM))).child(bone(look, px(SELECT_W), look.length(token::H_CONTROL)));
            let cell = preview_cell(look, SharedString::from(format!("operator-bone-preview-{n}")), Some(bone(look, px(200.), look.length(token::LEADING_SM)).into_any_element()), stacked);
            labelled(line_frame(look, SharedString::from(format!("operator-bone-{n}")), n == 0, stacked, left.into_any_element(), cell), Role::Image, "Loading").into_any_element()
        });
        rows_card(look, "operator-bones", rows.collect()).into_any_element()
    }

    fn operator_line(&self, look: &Look, line: Line, first: bool, stacked: bool) -> AnyElement {
        let busy = self.operator.out == Some(line.field);
        let title = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .min_h(look.length(token::H_CONTROL_SM))
            .child(div().text_size(look.length(token::TEXT_SM)).line_height(look.length(token::LEADING_SM)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).text_color(look.color(token::FG_DEFAULT)).child(line.title))
            .children(line.hands_on.then(|| hands_on_mark(look, SharedString::from(format!("operator-hands-on-{}", line.id)))))
            .children(line.reset)
            .children(busy.then(|| saving_mark(look, line.id)));
        let refused = self.operator.refused.get(line.field).map(|said| refused_line(look, "operator-refused", said));
        let left = div().flex().flex_col().gap(look.length(token::SPACE_2)).child(title).children(line.controls).children(refused);
        let cell = preview_cell(look, SharedString::from(format!("operator-preview-{}", line.id)), line.preview, stacked);
        labelled(line_frame(look, SharedString::from(format!("operator-row-{}", line.id)), first, stacked, left.into_any_element(), cell), Role::Group, line.title).into_any_element()
    }

    /// The header's switch: whether this project has an Operator, and its reset where he set it.
    fn operator_switch(&self, now: &ProjectOperatorSettings, look: &Look, window: &Window, cx: &Context<Self>) -> AnyElement {
        let Some(focus) = self.operator_key_of("on") else { return div().into_any_element() };
        let off = self.operator.out.is_some();
        let on = now.settings.on;
        let switch = ringed(
            look,
            div()
                .id("operator-on")
                .track_focus(&focus)
                .flex_none()
                .rounded(look.length(token::RADIUS_MD))
                .child(switch_track(look, on, off))
                .when(!off, |switch| switch.cursor_pointer().on_click(cx.listener(|this, _, window, cx| this.press_operator("on", window, cx)))),
            &focus,
            window,
        )
        .aria_toggled(if on { Toggled::True } else { Toggled::False });
        div()
            .flex_none()
            .ml_auto()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .children((self.operator.out == Some("on")).then(|| saving_mark(look, "on")))
            .children(self.operator_reset(look, now, "on", "Operator switch", window, cx))
            .child(labelled(switch, Role::Switch, format!("{}'s Operator", now.project_name)))
            .children(self.operator.refused.get("on").map(|said| refused_line(look, "operator-on-refused", said)))
            .into_any_element()
    }

    fn operator_card(&self, now: &ProjectOperatorSettings, project: &str, look: &Look, window: &Window, cx: &Context<Self>) -> Vec<AnyElement> {
        let stacked = self.spread(look, window, cx).stacked;
        let live = self.operator_live(cx).unwrap_or(Live { name: now.settings.name.clone(), accent: None, words: String::new() });
        let hue = Hue::of(look, live.accent.as_deref());
        let off = self.operator.out.is_some();
        let list = self.operator.read.as_ref().and_then(|read| read.as_ref().ok());
        let mut lines: Vec<Line> = Vec::new();

        // Name
        lines.push(Line {
            id: "name",
            title: "Name",
            field: "name",
            hands_on: false,
            reset: self.operator_reset(look, now, "name", "Name", window, cx),
            controls: vec![div().w(px(SELECT_W)).child(line_box(look, "operator-name", "Name", &self.operator.name, window, cx)).into_any_element()],
            preview: Some(reply_head(look, hue, &live.name, project).into_any_element()),
        });

        // Accent: the swatches, the colour typed, and Bridge's own, which gives it back
        let ringed_at = live.ringed_swatch();
        let mut swatches_row = div().id("operator-swatches").flex().flex_wrap().items_center().gap(look.length(token::SPACE_2));
        for (at, hex) in swatches().iter().enumerate() {
            swatches_row = swatches_row.children(self.swatch(look, at, hex, ringed_at == Some(at), off, window, cx));
        }
        let own = live.own();
        let own_press = self.operator_key_of("bridge-own").map(|focus| {
            let edge = look.length(token::BORDER_WIDTH);
            let chip = div()
                .id("operator-bridge-own")
                .track_focus(&focus)
                .flex_none()
                .flex()
                .items_center()
                .h(look.length(token::H_CONTROL))
                .px(look.length(token::SPACE_3))
                .rounded(look.length(token::RADIUS_MD))
                .border(if own { edge * 2. } else { edge })
                .border_color(if own { look.color(token::FG_DEFAULT) } else { look.color(token::BORDER_DEFAULT) })
                .bg(look.color(token::BG_SUNKEN))
                .text_size(look.length(token::TEXT_SM))
                .text_color(if off { look.color(token::FG_SUBTLE) } else if own { look.color(token::FG_DEFAULT) } else { look.color(token::FG_MUTED) })
                .when(!off, |chip| chip.cursor_pointer().on_click(cx.listener(|this, _, window, cx| this.press_operator("bridge-own", window, cx))))
                .child("Bridge's own");
            let press = ringed(look, chip, &focus, window).aria_toggled(if own { Toggled::True } else { Toggled::False });
            labelled(press, Role::RadioButton, "Bridge's own").into_any_element()
        });
        let accent_line = div().flex().flex_wrap().items_center().gap(look.length(token::SPACE_3)).child(div().w(px(FIELD_W)).child(line_box(look, "operator-accent", "Accent colour", &self.operator.accent, window, cx))).children(own_press);
        lines.push(Line {
            id: "accent",
            title: "Accent",
            field: "accent",
            hands_on: false,
            reset: self.operator_reset(look, now, "accent", "Accent", window, cx),
            controls: vec![labelled(swatches_row, Role::RadioGroup, "Accent").into_any_element(), accent_line.into_any_element()],
            preview: Some(mini_thread(look, hue).into_any_element()),
        });

        // Role, with Its job under it
        let mut track = segment_track(look, "operator-role");
        for role in OperatorRole::ALL {
            let said = sentence(role.as_wire());
            let pick = if role != now.settings.role { Pick::No } else if now.set.role.is_some() { Pick::Set } else { Pick::Muted };
            let segment = segment(look, SharedString::from(format!("operator-role-{}", role.as_wire())), said.clone().into(), pick, off)
                .aria_toggled(if role == now.settings.role { Toggled::True } else { Toggled::False })
                .when(!off, |segment| segment.on_click(cx.listener(move |this, _, window, cx| this.choose_role(role, window, cx))));
            track = track.child(labelled(segment, Role::RadioButton, said));
        }
        let track = match self.operator_key_of("role") {
            Some(focus) => ringed(look, track.track_focus(&focus), &focus, window),
            None => track,
        };
        let words_head = div()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .child(caption(look, "Its job"))
            .child(hands_on_mark(look, "operator-hands-on-words".into()))
            .children(self.operator_reset(look, now, "words", "Its job", window, cx))
            .children((self.operator.out == Some("words")).then(|| saving_mark(look, "words")));
        let role_words = list.and_then(|list| list.roles.iter().find(|one| one.role == now.settings.role)).map(|one| one.words.clone()).unwrap_or_default();
        lines.push(Line {
            id: "role",
            title: "Role",
            field: "role",
            hands_on: true,
            reset: self.operator_reset(look, now, "role", "Role", window, cx),
            controls: vec![
                div().flex().child(labelled(track, Role::RadioGroup, "Role")).into_any_element(),
                div()
                    .flex()
                    .flex_col()
                    .gap(look.length(token::SPACE_1))
                    .child(words_head)
                    .child(lines_box(look, "operator-words", "Its job", &self.operator.words, window, cx))
                    .children(self.operator.refused.get("words").map(|said| refused_line(look, "operator-words-refused", said)))
                    .into_any_element(),
            ],
            preview: prompt_top(look, &live.words, &role_words),
        });

        // What it may do, when it acts and how it asks: three cards of their own between Role and Output style
        let first: Vec<Line> = std::mem::take(&mut lines);
        let middle = [self.tools_card(now, look, window, cx), self.acts_card(now, stacked, look, window, cx), self.asks_card(now, project, &live, hue, stacked, look, window, cx)];

        // Output style, with what the style's file says of it
        let style = list.and_then(|list| list.styles.iter().find(|one| one.name == now.settings.output_style));
        let sample = style.and_then(|one| one.sample.clone()).filter(|sample| !sample.trim().is_empty());
        let mut controls = vec![self.operator_select(look, Choice::Style, now.settings.output_style.clone(), now.set.output_style.is_some(), off, window, cx)];
        controls.extend(style.and_then(|one| one.description.clone()).filter(|said| !said.trim().is_empty()).map(|said| div().max_w(px(SELECT_W) * 2.).text_size(look.length(token::TEXT_2XS)).line_height(look.length(token::LEADING_2XS)).text_color(look.color(token::FG_MUTED)).child(said).into_any_element()));
        lines.push(Line {
            id: "style",
            title: "Output style",
            field: "output_style",
            hands_on: true,
            reset: self.operator_reset(look, now, "output_style", "Output style", window, cx),
            controls,
            preview: sample.map(|sample| div().flex().flex_col().gap(look.length(token::SPACE_2)).child(reply_head(look, hue, &live.name, project)).child(reply_line(look, &sample)).into_any_element()),
        });

        // Model and effort
        let models = self.operator_models();
        let model_said = models.iter().find(|one| one.name == now.settings.model).map_or_else(|| now.settings.model.clone(), |one| one.display.clone());
        let effort_shown = effort_said(&now.settings.effort);
        let mut pair = div().flex().flex_wrap().items_center().gap(look.length(token::SPACE_3));
        for (choice, field, said) in [(Choice::Model, "model", model_said.clone()), (Choice::Effort, "effort", effort_shown.clone())] {
            let set = is_set(&now.set, field);
            pair = pair.child(
                div()
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_2))
                    .child(self.operator_select(look, choice, said, set, off, window, cx))
                    .children((!set).then(|| this_macs(look, field)))
                    .children(self.operator_reset(look, now, field, choice.label(), window, cx))
                    .children((self.operator.out == Some(field)).then(|| saving_mark(look, field))),
            );
        }
        let mut controls = vec![pair.into_any_element()];
        controls.extend(self.operator.refused.get("effort").map(|said| refused_line(look, "operator-effort-refused", said)));
        lines.push(Line { id: "model", title: "Model and effort", field: "model", hands_on: true, reset: None, controls, preview: Some(composer_bar(look, &live.name, &model_said, &effort_shown).into_any_element()) });

        // Prompt after the rules, folded
        let open = self.operator.prompt_open;
        let mut head: Vec<AnyElement> = Vec::new();
        if let Some(focus) = self.operator_key_of("fold") {
            let said = if open { "Fold the prompt" } else { "Unfold the prompt" };
            let press = ringed(
                look,
                div()
                    .id("operator-fold")
                    .track_focus(&focus)
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(look.length(token::H_CONTROL_SM))
                    .rounded(look.length(token::RADIUS_MD))
                    .cursor_pointer()
                    .hover(|style| style.bg(look.color(token::BG_HOVER)))
                    .tooltip(tip(said))
                    .on_click(cx.listener(|this, _, window, cx| this.press_operator("fold", window, cx)))
                    .child(svg().path(icon_path(if open { "chevron-down" } else { "chevron-right" })).size(look.length(token::SPACE_4)).text_color(look.color(token::FG_MUTED))),
                &focus,
                window,
            )
            .aria_expanded(open);
            head.push(labelled(press, Role::Button, said).into_any_element());
        }
        head.extend(self.operator_reset(look, now, "prompt", "Prompt after the rules", window, cx));
        lines.push(Line {
            id: "prompt",
            title: "Prompt after the rules",
            field: "prompt",
            hands_on: true,
            reset: Some(div().flex().items_center().gap(look.length(token::SPACE_1)).children(head).into_any_element()),
            controls: open.then(|| lines_box(look, "operator-prompt", "Prompt after the rules", &self.operator.prompt, window, cx)).into_iter().collect(),
            preview: None,
        });

        let rows = |id: &'static str, lines: Vec<Line>| rows_card(look, id, lines.into_iter().enumerate().map(|(at, line)| self.operator_line(look, line, at == 0, stacked)).collect()).into_any_element();
        let mut cards = vec![rows("operator-rows", first)];
        cards.extend(middle);
        cards.push(rows("operator-rows-more", lines));
        cards
    }

    /// The ✕ that gives a field he set back to its default, where he set it.
    fn operator_reset(&self, look: &Look, now: &ProjectOperatorSettings, field: &'static str, of: &str, window: &Window, cx: &Context<Self>) -> Option<AnyElement> {
        self.operator_reset_said(look, now, field, of, RESET, look.length(token::RADIUS_MD), window, cx)
    }

    /// As [`Self::operator_reset`], with its own words for the tooltip and the corners its hover fill takes.
    #[allow(clippy::too_many_arguments)]
    fn operator_reset_said(&self, look: &Look, now: &ProjectOperatorSettings, field: &'static str, of: &str, said: &str, corner: gpui::Pixels, window: &Window, cx: &Context<Self>) -> Option<AnyElement> {
        if !is_set(&now.set, field) {
            return None;
        }
        let focus = self.operator_key_of(&format!("reset:{field}"))?;
        let off = self.operator.out.is_some();
        let press = ringed(
            look,
            div()
                .id(SharedString::from(format!("operator-reset-{field}")))
                .track_focus(&focus)
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .size(look.length(token::H_CONTROL_SM))
                .rounded(corner)
                .tooltip(tip(said.to_string()))
                .when(!off, |press| press.cursor_pointer().hover(|style| style.bg(look.color(token::BG_HOVER))).on_click(cx.listener(move |this, _, window, cx| this.press_operator(&format!("reset:{field}"), window, cx))))
                .child(svg().path(icon_path("x")).size(look.length(token::SPACE_3) + look.length(token::SPACE_1) / 2.).text_color(if off { look.color(token::FG_SUBTLE) } else { look.color(token::FG_MUTED) })),
            &focus,
            window,
        );
        Some(labelled(press, Role::Button, format!("{said}: {of}")).into_any_element())
    }

    /// A card of its own: its title and the muted line beside it, anything after them, then its body.
    fn take_card(&self, look: &Look, id: &'static str, title: SharedString, aside: Option<String>, tail: Vec<AnyElement>, field: &'static str, body: Vec<AnyElement>) -> AnyElement {
        let said = div().text_size(look.length(token::TEXT_SM)).line_height(look.length(token::LEADING_SM)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).text_color(look.color(token::FG_DEFAULT)).child(title.clone());
        let head = div()
            .id(SharedString::from(format!("{id}-head")))
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(look.length(token::SPACE_3))
            .gap_y(look.length(token::SPACE_1))
            .px(look.length(token::SPACE_6))
            .pt(look.length(token::SPACE_4))
            .pb(look.length(token::SPACE_2))
            .child(said)
            .children(aside.map(|aside| div().min_w_0().text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_XS)).text_color(look.color(token::FG_MUTED)).child(SharedString::from(aside))))
            .children(tail)
            .children((self.operator.out == Some(field)).then(|| saving_mark(look, field)));
        let refused = self.operator.refused.get(field).map(|said| div().px(look.length(token::SPACE_6)).pb(look.length(token::SPACE_3)).child(refused_line(look, if field == "acts" { "operator-acts-refused" } else { "operator-decisions-refused" }, said)).into_any_element());
        let mut rows = vec![head.into_any_element()];
        rows.extend(body);
        rows.extend(refused);
        labelled(rows_card(look, id, rows), Role::Group, title).into_any_element()
    }

    /// "What <name> may do": a row a tool, each with its glyph, words, tag and switch in fixed columns.
    fn tools_card(&self, now: &ProjectOperatorSettings, look: &Look, window: &Window, cx: &Context<Self>) -> AnyElement {
        let off = self.operator.out.is_some();
        let role = sentence(now.settings.role.as_wire());
        let name = self.operator_live(cx).map_or_else(|| now.settings.name.clone(), |live| live.name);
        let mut rows: Vec<AnyElement> = TOOLS.iter().map(|(tool, said, glyph, line)| self.tool_row(look, now, &role, tool, said, glyph, line, off, window, cx)).collect();
        rows.extend(TOOLS.iter().find_map(|(tool, ..)| self.operator.refused.get(*tool)).map(|said| div().px(look.length(token::SPACE_6)).py(look.length(token::SPACE_3)).child(refused_line(look, "operator-tools-refused", said)).into_any_element()));
        self.take_card(look, "operator-tools", format!("What {name} may do").into(), Some(format!("{role} sets these. A switch you change is marked Set here.")), self.operator.out.filter(|out| out.starts_with("tools.")).map(|out| saving_mark(look, out)).into_iter().collect(), "tools", rows)
    }

    /// One tool: a round glyph lit while it is on, its words and line, a tag saying whose value it is, and its switch.
    #[allow(clippy::too_many_arguments)]
    fn tool_row(&self, look: &Look, now: &ProjectOperatorSettings, role: &str, tool: &'static str, said: &'static str, glyph: &'static str, line: &'static str, off: bool, window: &Window, cx: &Context<Self>) -> AnyElement {
        let Some(focus) = self.operator_key_of(&format!("tool:{tool}")) else { return div().into_any_element() };
        let on = tool_on(&now.settings.tools, tool);
        let set = tool_set(now.set.tools, tool).is_some();
        let why = match (on, set) {
            (true, true) => "On, set here".to_string(),
            (false, true) => "Off, set here".to_string(),
            (true, false) => format!("On, as {role} has it"),
            (false, false) => format!("Off, as {role} has it"),
        };
        let mark = div()
            .id(SharedString::from(format!("operator-glyph-{tool}")))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .size(look.length(token::SPACE_8))
            .rounded_full()
            .bg(look.color(if on { token::STATUS_COMPLETED_SUCCESS_BG } else { token::BG_SUNKEN }))
            .tooltip(tip(why.clone()))
            .child(svg().path(icon_path(glyph)).size(look.length(token::SPACE_4)).text_color(look.color(if on { token::STATUS_COMPLETED_SUCCESS } else { token::FG_MUTED })));
        let words = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .child(div().text_size(look.length(token::TEXT_SM)).line_height(look.length(token::LEADING_SM)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).text_color(look.color(token::FG_DEFAULT)).child(said))
            .child(labelled(div().id(SharedString::from(format!("operator-line-{tool}"))).text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_XS)).text_color(look.color(token::FG_MUTED)).child(line), Role::Label, line));
        let back = format!("Back to {role}'s");
        let tag = if set {
            let word = labelled(div().id(SharedString::from(format!("operator-tag-said-{tool}"))).child("Set here"), Role::Label, "Set here");
            div()
                .id(SharedString::from(format!("operator-tag-{tool}")))
                .flex_none()
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_1) / 2.)
                .h(look.length(token::H_CONTROL_SM))
                .pl(look.length(token::SPACE_3))
                .rounded_full()
                .bg(look.color(token::ACCENT_FAINT))
                .text_size(look.length(token::TEXT_XS))
                .line_height(look.length(token::LEADING_XS))
                .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                .text_color(look.color(token::ACCENT))
                .child(word)
                .children(self.operator_reset_said(look, now, tool, said, &back, look.length(token::H_CONTROL_SM), window, cx))
        } else {
            let word = labelled(
                div()
                    .id(SharedString::from(format!("operator-tag-said-{tool}")))
                    .flex()
                    .items_center()
                    .h(look.length(token::H_CONTROL_SM))
                    .px(look.length(token::SPACE_3))
                    .rounded_full()
                    .bg(look.color(token::BG_SUNKEN))
                    .text_size(look.length(token::TEXT_XS))
                    .line_height(look.length(token::LEADING_XS))
                    .text_color(look.color(token::FG_MUTED))
                    .child(SharedString::from(role.to_string())),
                Role::Label,
                role.to_string(),
            );
            div().id(SharedString::from(format!("operator-tag-{tool}"))).flex_none().child(word)
        };
        let tag = div().id(SharedString::from(format!("operator-tag-cell-{tool}"))).flex_none().w(look.length(token::SPACE_12) * 3.).flex().justify_end().child(tag);
        let switch = ringed(
            look,
            div()
                .id(SharedString::from(format!("operator-{tool}")))
                .track_focus(&focus)
                .flex_none()
                .rounded(look.length(token::RADIUS_MD))
                .child(switch_track(look, on, off))
                .when(!off, |switch| switch.cursor_pointer().on_click(cx.listener(move |this, _, window, cx| this.press_operator(&format!("tool:{tool}"), window, cx)))),
            &focus,
            window,
        )
        .aria_toggled(if on { Toggled::True } else { Toggled::False });
        div()
            .id(SharedString::from(format!("operator-tool-row-{tool}")))
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_4))
            .px(look.length(token::SPACE_6))
            .py(look.length(token::SPACE_3))
            .border_t(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_SUBTLE))
            .child(labelled(mark, Role::Image, format!("{said}: {why}")))
            .child(words)
            .child(tag)
            .child(labelled(switch, Role::Switch, said))
            .into_any_element()
    }

    /// "Before it acts": three parts, none picked while he has said nothing, and a ✕ beside them once he has.
    fn acts_card(&self, now: &ProjectOperatorSettings, stacked: bool, look: &Look, window: &Window, cx: &Context<Self>) -> AnyElement {
        let off = self.operator.out.is_some();
        let mut track = segment_track(look, "operator-acts");
        for (word, acts, said) in ACTS {
            let Some(focus) = self.operator_key_of(&format!("acts:{word}")) else { continue };
            let picked = now.set.acts == Some(acts);
            let part = segment(look, SharedString::from(format!("operator-acts-{word}")), said.into(), if picked { Pick::Set } else { Pick::No }, off)
                .track_focus(&focus)
                .aria_toggled(if picked { Toggled::True } else { Toggled::False })
                .when(!off, |part| part.on_click(cx.listener(move |this, _, window, cx| this.press_operator(&format!("acts:{word}"), window, cx))));
            track = track.child(labelled(ringed(look, part, &focus, window), Role::RadioButton, said));
        }
        // Where the page is narrow the three parts stack, and the ✕ goes beside the title.
        let back = self.operator_reset_said(look, now, "acts", "Before it acts", "Back to not said", look.length(token::RADIUS_MD), window, cx);
        let track = if stacked { track.flex_col().items_stretch() } else { track };
        let (beside, tail) = if stacked { (None, back.into_iter().collect()) } else { (back, Vec::new()) };
        let row = div().id("operator-acts-row").flex().items_center().gap(look.length(token::SPACE_2)).px(look.length(token::SPACE_6)).pb(look.length(token::SPACE_4)).child(labelled(track, Role::RadioGroup, "Before it acts")).children(beside);
        self.take_card(look, "operator-acts-card", "Before it acts".into(), None, tail, "acts", vec![row.into_any_element()])
    }

    /// "How it asks you": two option rows, and the preview of the one in force at the right.
    #[allow(clippy::too_many_arguments)]
    fn asks_card(&self, now: &ProjectOperatorSettings, project: &str, live: &Live, hue: Hue, stacked: bool, look: &Look, window: &Window, cx: &Context<Self>) -> AnyElement {
        let off = self.operator.out.is_some();
        let edge = look.length(token::BORDER_WIDTH);
        let mut options = div().id("operator-asks").flex().flex_col().gap(look.length(token::SPACE_2));
        for (one, said, line) in ASKS {
            let Some(focus) = self.operator_key_of(&format!("decide:{}", one.as_wire())) else { continue };
            let picked = one == now.settings.decisions;
            let set = now.set.decisions.is_some();
            let (edge_ink, wash, dot_ink) = match (picked, set) {
                (true, true) => (look.color(token::ACCENT), look.color(token::ACCENT_FAINT), look.color(token::ACCENT)),
                (true, false) => (look.color(token::BORDER_DEFAULT), look.color(token::BG_OVERLAY), look.color(token::FG_MUTED)),
                (false, _) => (look.color(token::BORDER_DEFAULT), gpui::transparent_black(), look.color(token::FG_SUBTLE)),
            };
            let dot = div()
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .size(look.length(token::SPACE_4))
                .rounded_full()
                .border(edge * 2.)
                .border_color(dot_ink)
                .children(picked.then(|| div().size(look.length(token::SPACE_2)).rounded_full().bg(dot_ink)));
            let words = div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(div().text_size(look.length(token::TEXT_SM)).line_height(look.length(token::LEADING_SM)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).text_color(look.color(token::FG_DEFAULT)).child(said))
                .child(div().text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_XS)).text_color(look.color(token::FG_MUTED)).child(line));
            let row = div()
                .id(SharedString::from(format!("operator-asks-{}", one.as_wire())))
                .track_focus(&focus)
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_3))
                .px(look.length(token::SPACE_4))
                .py(look.length(token::SPACE_3))
                .rounded(look.length(token::RADIUS_LG))
                .border(edge)
                .border_color(edge_ink)
                .bg(wash)
                .when(!off, |row| row.cursor_pointer().when(!picked, |row| row.hover(|style| style.bg(look.color(token::BG_HOVER)))).on_click(cx.listener(move |this, _, window, cx| this.press_operator(&format!("decide:{}", one.as_wire()), window, cx))))
                .child(dot)
                .child(words);
            options = options.child(labelled(ringed(look, row, &focus, window).aria_toggled(if picked { Toggled::True } else { Toggled::False }), Role::RadioButton, said));
        }
        let asks = match now.settings.decisions {
            OperatorDecisions::Cards => mini_card(look, hue).into_any_element(),
            OperatorDecisions::Chat => div().flex().flex_col().gap(look.length(token::SPACE_2)).child(reply_head(look, hue, &live.name, project)).child(reply_line(look, "Start one Job to merge both paging.rs changes?")).into_any_element(),
        };
        let cell = preview_cell(look, "operator-preview-decisions".into(), Some(asks), stacked);
        let body = line_frame(look, "operator-row-decisions".into(), false, stacked, labelled(options, Role::RadioGroup, "How it asks you").into_any_element(), cell);
        let reset = self.operator_reset(look, now, "decisions", "How it asks you", window, cx);
        self.take_card(look, "operator-asks-card", "How it asks you".into(), None, reset.into_iter().collect(), "decisions", vec![body.into_any_element()])
    }

    /// A select: what is in force, grey where it is a default, and the list it opens.
    #[allow(clippy::too_many_arguments)]
    fn operator_select(&self, look: &Look, choice: Choice, shown: String, set: bool, off: bool, window: &Window, cx: &Context<Self>) -> AnyElement {
        let Some(focus) = self.operator_key_of(choice.key()) else { return div().into_any_element() };
        let trigger = ringed(
            look,
            div()
                .id(SharedString::from(format!("operator-{}", choice.key())))
                .track_focus(&focus)
                .flex_none()
                .w(px(if matches!(choice, Choice::Effort) { FIELD_W } else { SELECT_W }))
                .flex()
                .items_center()
                .justify_between()
                .gap(look.length(token::SPACE_2))
                .h(look.length(token::H_CONTROL))
                .px(look.length(token::SPACE_3))
                .rounded(look.length(token::RADIUS_MD))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_DEFAULT))
                .bg(look.color(token::BG_SUNKEN))
                .text_size(look.length(token::TEXT_SM))
                .text_color(if off { look.color(token::FG_SUBTLE) } else { value_ink(look, set) })
                .child(div().min_w_0().truncate().child(SharedString::from(shown)))
                .child(svg().path(icon_path("chevron-down")).flex_none().size(look.length(token::SPACE_4)).text_color(look.color(token::FG_MUTED)))
                .when(!off, |trigger| trigger.cursor_pointer().on_click(cx.listener(move |this, _, window, cx| this.open_operator_choice(choice, false, window, cx)))),
            &focus,
            window,
        );
        labelled(trigger, Role::ComboBox, choice.label()).into_any_element()
    }

    /// One swatch: its colour in a round, ringed where it is the accent.
    #[allow(clippy::too_many_arguments)]
    fn swatch(&self, look: &Look, at: usize, hex: &str, picked: bool, off: bool, window: &Window, cx: &Context<Self>) -> Option<AnyElement> {
        let focus = self.operator_key_of(&format!("swatch:{at}"))?;
        let colour = colour_of(hex)?;
        let edge = look.length(token::BORDER_WIDTH);
        let press = ringed(
            look,
            div()
                .id(SharedString::from(format!("operator-swatch-{at}")))
                .track_focus(&focus)
                .flex_none()
                .size(look.length(token::SPACE_4) + look.length(token::SPACE_1) / 2.)
                .rounded_full()
                .bg(colour)
                .border(edge * 2.)
                .border_color(if picked { look.color(token::FG_DEFAULT) } else { gpui::transparent_black() })
                .tooltip(tip(hex.to_string()))
                .when(!off, |press| press.cursor_pointer().on_click(cx.listener(move |this, _, window, cx| this.press_operator(&format!("swatch:{at}"), window, cx)))),
            &focus,
            window,
        )
        .aria_toggled(if picked { Toggled::True } else { Toggled::False });
        Some(labelled(press, Role::RadioButton, hex.to_string()).into_any_element())
    }

    /// With no project picked: every project's Operator, a row each, in fixed columns. A press or Enter on a row
    /// picks its project; its switch turns that project's Operator on or off where it stands.
    fn operator_every(&self, list: &OperatorSettingsList, look: &Look, window: &Window, cx: &Context<Self>) -> AnyElement {
        let off = self.operator.out.is_some();
        let rows = list
            .projects
            .iter()
            .enumerate()
            .filter_map(|(at, one)| {
                let focus = self.operator_key_of(&format!("every:{}", one.project))?;
                let switch_focus = self.operator_key_of(&format!("every-on:{}", one.project))?;
                let hue = Hue::of(look, one.settings.accent.as_deref());
                let (opens, toggles) = (format!("every:{}", one.project), format!("every-on:{}", one.project));
                let name = div()
                    .flex_shrink(1.)
                    .w(px(FIELD_W))
                    .min_w_0()
                    .truncate()
                    .text_size(look.length(token::TEXT_SM))
                    .line_height(look.length(token::LEADING_SM))
                    .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                    .text_color(look.color(token::FG_DEFAULT))
                    .child(SharedString::from(one.project_name.clone()));
                let chip = div().flex_shrink(1.).w(px(SELECT_W)).min_w_0().flex().child(name_chip(look, hue, &one.settings.name, &one.project));
                let role = sentence(one.settings.role.as_wire());
                let role = labelled(
                    div()
                        .id(SharedString::from(format!("operator-every-role-{}", one.project)))
                        .flex_none()
                        .w(look.length(token::SPACE_12) * 2.)
                        .text_size(look.length(token::TEXT_XS))
                        .line_height(look.length(token::LEADING_XS))
                        .text_color(look.color(token::FG_MUTED))
                        .child(SharedString::from(role.clone())),
                    Role::Label,
                    role,
                );
                let on = one.settings.on;
                let switch = ringed(
                    look,
                    div()
                        .id(SharedString::from(format!("operator-every-on-{}", one.project)))
                        .track_focus(&switch_focus)
                        .flex_none()
                        .rounded(look.length(token::RADIUS_MD))
                        .child(switch_track(look, on, off))
                        .when(!off, |switch| {
                            switch.cursor_pointer().on_click(cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                this.press_operator(&toggles, window, cx);
                            }))
                        }),
                    &switch_focus,
                    window,
                )
                .aria_toggled(if on { Toggled::True } else { Toggled::False });
                let row = div()
                    .id(SharedString::from(format!("operator-every-{}", one.project)))
                    .track_focus(&focus)
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_4))
                    .px(look.length(token::SPACE_6))
                    .py(look.length(token::SPACE_3))
                    .when(at > 0, |row| row.border_t(look.length(token::BORDER_WIDTH)).border_color(look.color(token::BORDER_SUBTLE)))
                    .cursor_pointer()
                    .hover(|style| style.bg(look.color(token::BG_HOVER)))
                    .on_click(cx.listener(move |this, _, window, cx| this.press_operator(&opens, window, cx)))
                    .child(name)
                    .child(chip)
                    .child(role)
                    .child(div().ml_auto().flex_none().child(labelled(switch, Role::Switch, format!("{}'s Operator", one.project_name))));
                Some(labelled(ringed(look, row, &focus, window), Role::Row, one.project_name.clone()).into_any_element())
            })
            .collect();
        labelled(rows_card(look, "operator-every", rows), Role::List, "Operators").into_any_element()
    }
}

// ---- pieces -----------------------------------------------------------------------------------------

/// A row: its words and controls at the left, its preview cell at the right, or under them where the page is narrow.
fn line_frame(look: &Look, id: SharedString, first: bool, stacked: bool, left: AnyElement, cell: AnyElement) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .flex()
        .when(stacked, |line| line.flex_col())
        .gap(if stacked { look.length(token::SPACE_3) } else { look.length(token::SPACE_6) })
        .px(look.length(token::SPACE_6))
        .py(look.length(token::SPACE_4))
        .when(!first, |line| line.border_t(look.length(token::BORDER_WIDTH)).border_color(look.color(token::BORDER_SUBTLE)))
        .child(div().flex_1().min_w_0().child(left))
        .child(cell)
}

/// The sunken cell a preview is drawn in. A row with none keeps the column's width, so the column holds down the card.
fn preview_cell(look: &Look, id: SharedString, preview: Option<AnyElement>, stacked: bool) -> AnyElement {
    let cell = div()
        .id(id.clone())
        .flex_none()
        .when(stacked, |cell| cell.w_full())
        .when(!stacked, |cell| cell.w(SettingsOverlay::preview_w(look)))
        .when(preview.is_some(), |cell| cell.flex().flex_col().justify_center().p(look.length(token::SPACE_3)).rounded(look.length(token::RADIUS_LG)).bg(look.color(token::BG_SUNKEN)))
        .children(preview);
    labelled(cell, Role::Image, "Preview").into_any_element()
}

/// The refresh glyph on a row whose change hands the live Operator on.
fn hands_on_mark(look: &Look, id: SharedString) -> AnyElement {
    let mark = div().id(id).flex_none().tooltip(tip(HANDS_ON)).child(svg().path(icon_path("refresh-cw")).size(look.length(token::SPACE_3) + look.length(token::SPACE_1) / 2.).text_color(look.color(token::FG_SUBTLE)));
    labelled(mark, Role::Image, HANDS_ON).into_any_element()
}

fn saving_mark(look: &Look, id: &str) -> AnyElement {
    let mark = div().id(SharedString::from(format!("operator-saving-{id}"))).text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_XS)).text_color(look.color(token::FG_MUTED)).child("Saving\u{2026}");
    labelled(mark, Role::Status, "Saving\u{2026}").into_any_element()
}

/// "This Mac's", beside a model or effort that follows This Mac's own.
fn this_macs(look: &Look, field: &str) -> AnyElement {
    let mark = div().id(SharedString::from(format!("operator-this-macs-{field}"))).text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_XS)).text_color(look.color(token::FG_MUTED)).child("This Mac's");
    labelled(mark, Role::Status, format!("This Mac's {field}")).into_any_element()
}

fn caption(look: &Look, said: &'static str) -> gpui::Div {
    div().text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_XS)).font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM))).text_color(look.color(token::FG_MUTED)).child(said)
}

/// A one-line box, as Settings draws its line fields.
fn line_box(look: &Look, id: &'static str, label: &'static str, state: &Entity<InputState>, window: &Window, cx: &App) -> AnyElement {
    let focus = state.read(cx).focus_handle(cx);
    let field = div()
        .id(id)
        .key_context(crate::keymap::TEXT_BOX)
        .w_full()
        .flex()
        .items_center()
        .h(look.length(token::H_CONTROL))
        .px(look.length(token::SPACE_1))
        .rounded(look.length(token::RADIUS_MD))
        .border(look.length(token::BORDER_WIDTH))
        .border_color(look.color(token::BORDER_DEFAULT))
        .bg(look.color(token::BG_SUNKEN))
        .text_size(look.length(token::TEXT_SM))
        .child(Input::new(state).appearance(false).bordered(false));
    labelled(ringed(look, field, &focus, window), Role::TextInput, label).into_any_element()
}

/// A box of several lines, as Settings draws its prompts.
fn lines_box(look: &Look, id: &'static str, label: &'static str, state: &Entity<TextareaState>, window: &Window, cx: &App) -> AnyElement {
    let focus = state.read(cx).focus_handle(cx);
    let frame = div()
        .id(id)
        .key_context(crate::keymap::TEXT_BOX)
        .w_full()
        .px(look.length(token::SPACE_2))
        .py(look.length(token::SPACE_1))
        .rounded(look.length(token::RADIUS_LG))
        .border(look.length(token::BORDER_WIDTH))
        .border_color(look.color(token::BORDER_DEFAULT))
        .bg(look.color(token::BG_SUNKEN))
        .text_size(look.length(token::TEXT_SM))
        .child(Textarea::new(state).appearance(false).bordered(false));
    labelled(ringed(look, frame, &focus, window), Role::TextInput, label).into_any_element()
}

/// A reply's head: a round tinted mark, the name bold in the hue, then the project and a stamp, muted.
fn reply_head(look: &Look, hue: Hue, name: &str, project: &str) -> gpui::Div {
    let mark = div().flex_none().flex().items_center().justify_center().size(look.length(token::SPACE_6)).rounded_full().bg(hue.muted).child(svg().path(icon_path("bot")).size(look.length(token::SPACE_3) + look.length(token::SPACE_1) / 2.).text_color(hue.ink));
    let said = div()
        .id("operator-preview-name")
        .min_w_0()
        .truncate()
        .text_size(look.length(token::TEXT_SM))
        .line_height(look.length(token::LEADING_SM))
        .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
        .text_color(hue.ink)
        .child(SharedString::from(name.to_string()));
    div()
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_2))
        .min_w_0()
        .child(mark)
        .child(labelled(said, Role::Label, name.to_string()))
        .child(div().flex_none().text_size(look.length(token::TEXT_2XS)).line_height(look.length(token::LEADING_2XS)).text_color(look.color(token::FG_MUTED)).child(SharedString::from(format!("{project} \u{b7} 2m"))))
}

/// An Operator's name as its replies head it, in a chip: the bot glyph and the name in its hue, on its tint.
fn name_chip(look: &Look, hue: Hue, name: &str, project: &str) -> AnyElement {
    let said = div().min_w_0().truncate().text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_XS)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).text_color(hue.ink).child(SharedString::from(name.to_string()));
    let chip = div()
        .id(SharedString::from(format!("operator-every-name-{project}")))
        .flex_none()
        .max_w_full()
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_1))
        .h(look.length(token::H_CONTROL_SM))
        .pl(look.length(token::SPACE_2))
        .pr(look.length(token::SPACE_3))
        .rounded_full()
        .border(look.length(token::BORDER_WIDTH))
        .border_color(hue.edge)
        .bg(hue.muted)
        .child(svg().flex_none().path(icon_path("bot")).size(look.length(token::SPACE_3) + look.length(token::SPACE_1) / 2.).text_color(hue.ink))
        .child(said);
    labelled(chip, Role::Label, name.to_string()).into_any_element()
}

/// A reply's words, under its head.
fn reply_line(look: &Look, said: &str) -> gpui::Div {
    div().pl(look.length(token::SPACE_8)).text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_XS)).text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(said.to_string()))
}

/// A small Operator card: a header band in the hue's tint with the question in the hue, a hairline in the hue, and two
/// presses, the first filled with it.
fn mini_card(look: &Look, hue: Hue) -> gpui::Div {
    let press = |said: &'static str, filled: bool| {
        div()
            .flex_none()
            .h(look.length(token::H_CONTROL_SM))
            .flex()
            .items_center()
            .px(look.length(token::SPACE_3))
            .rounded(look.length(token::RADIUS_MD))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(if filled { hue.ink } else { look.color(token::BORDER_DEFAULT) })
            .when(filled, |press| press.bg(hue.ink))
            .text_size(look.length(token::TEXT_2XS))
            .line_height(look.length(token::LEADING_2XS))
            .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
            .text_color(if filled { look.color(token::TEXT_ON_ACCENT) } else { look.color(token::FG_DEFAULT) })
            .child(said)
    };
    let band = div()
        .px(look.length(token::SPACE_3))
        .py(look.length(token::SPACE_2))
        .bg(hue.muted)
        .text_size(look.length(token::TEXT_XS))
        .line_height(look.length(token::LEADING_XS))
        .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
        .text_color(hue.ink)
        .child("Start a Job?");
    div()
        .w_full()
        .flex()
        .flex_col()
        .overflow_hidden()
        .rounded(look.length(token::RADIUS_LG))
        .border(look.length(token::BORDER_WIDTH))
        .border_color(hue.edge)
        .bg(look.color(token::BG_RAISED))
        .child(band)
        .child(div().flex().gap(look.length(token::SPACE_2)).px(look.length(token::SPACE_3)).py(look.length(token::SPACE_2)).child(press("Start", true)).child(press("Not now", false)))
}

/// A muted reply over a small card, as the talk shows one.
fn mini_thread(look: &Look, hue: Hue) -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .gap(look.length(token::SPACE_2))
        .child(div().text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_XS)).text_color(look.color(token::FG_MUTED)).child("Two Jobs are changing paging.rs."))
        .child(mini_card(look, hue))
}

/// The top of its prompt: his words first, then the role's, muted, cut at three lines. Nothing where neither is held.
fn prompt_top(look: &Look, his: &str, role: &str) -> Option<AnyElement> {
    let (his, role) = (his.trim(), role.trim());
    if his.is_empty() && role.is_empty() {
        return None;
    }
    let text = [his, role].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" ");
    let start = if his.is_empty() { 0 } else { his.len() + 1 };
    let muted = HighlightStyle { color: Some(look.color(token::FG_MUTED)), ..Default::default() };
    let spans: Vec<_> = (!role.is_empty()).then_some((start..text.len(), muted)).into_iter().collect();
    let words = div().text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_XS)).text_color(look.color(token::FG_DEFAULT)).line_clamp(3).text_ellipsis().child(StyledText::new(SharedString::from(text)).with_highlights(spans));
    Some(
        div()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_1))
            .child(div().text_size(look.length(token::TEXT_2XS)).line_height(look.length(token::LEADING_2XS)).font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM))).text_color(look.color(token::FG_SUBTLE)).child("Top of its prompt"))
            .child(words)
            .into_any_element(),
    )
}

/// The Operator's box as its composer draws it: who it talks to, muted, and the model and effort chip.
fn composer_bar(look: &Look, name: &str, model: &str, effort: &str) -> gpui::Div {
    let talk = format!("Talk to {name}");
    let said = div().id("operator-preview-talk").min_w_0().truncate().text_size(look.length(token::TEXT_SM)).text_color(look.color(token::FG_SUBTLE)).child(SharedString::from(talk.clone()));
    let chip = div()
        .flex_none()
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_1))
        .h(look.length(token::H_CONTROL))
        .px(look.length(token::SPACE_2))
        .rounded(look.length(token::RADIUS_MD))
        .text_size(look.length(token::TEXT_XS))
        .text_color(look.color(token::FG_MUTED))
        .child(SharedString::from(format!("{model} \u{b7} {effort}")))
        .child(svg().flex_none().path(icon_path("chevron-down")).size(look.length(token::SPACE_4)).text_color(look.color(token::FG_SUBTLE)));
    div()
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .gap(look.length(token::SPACE_2))
        .h(look.length(token::H_CONTROL_LG))
        .pl(look.length(token::SPACE_3))
        .pr(look.length(token::SPACE_1))
        .rounded(look.length(token::RADIUS_LG))
        .border(look.length(token::BORDER_WIDTH))
        .border_color(look.color(token::BORDER_DEFAULT))
        .bg(look.color(token::BG_RAISED))
        .child(labelled(said, Role::Label, talk))
        .child(chip)
}

#[cfg(test)]
mod tests {
    use gpui::{TestAppContext, VisualTestContext};

    use super::super::mock::MockFleet;
    use super::super::wire::Wire;
    use super::*;

    fn opened<'a>(cx: &'a mut TestAppContext, project: (&str, &str)) -> (Entity<SettingsOverlay>, &'a mut VisualTestContext) {
        opened_on(cx, Some(project))
    }

    fn opened_on<'a>(cx: &'a mut TestAppContext, project: Option<(&str, &str)>) -> (Entity<SettingsOverlay>, &'a mut VisualTestContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            crate::look::init(cx);
            crate::keymap::install(&crate::keymap::Rebinding::default(), cx);
        });
        let (overlay, cx) = cx.add_window_view(|window, cx| SettingsOverlay::new(Wire::Mock(Box::new(MockFleet::new())), window, cx));
        cx.update(|window, cx| {
            overlay.update(cx, |this, cx| {
                this.open = true;
                this.picked = "project:operator";
                this.scope.project = project.map(|(id, name)| (id.to_string(), name.to_string()));
                this.operator_keys(cx);
                this.read_operator(window, cx);
            })
        });
        cx.run_until_parked();
        cx.update(|window, cx| {
            overlay.update(cx, |this, cx| {
                this.read_operator(window, cx);
                this.operator_keys(cx);
            })
        });
        cx.run_until_parked();
        (overlay, cx)
    }

    fn focus_key(overlay: &Entity<SettingsOverlay>, name: &str, cx: &mut VisualTestContext) {
        cx.update(|window, cx| {
            let focus = overlay.read(cx).operator.keys.get(name).cloned().unwrap_or_else(|| panic!("a key {name}"));
            window.focus(&focus, cx);
        });
    }

    fn key(overlay: &Entity<SettingsOverlay>, word: &'static str, cx: &mut VisualTestContext) -> bool {
        let stroke = Keystroke::parse(word).expect("a key");
        let taken = cx.update(|window, cx| overlay.update(cx, |this, cx| this.operator_key(&stroke, window, cx)));
        cx.run_until_parked();
        taken
    }

    #[gpui::test]
    fn with_no_project_picked_every_projects_operator_is_listed(cx: &mut TestAppContext) {
        let (overlay, cx) = opened_on(cx, None);
        for name in ["Armada", "Storefront", "Ledger"] {
            assert!(on_page(Role::Row, name, cx), "{name} has its row");
            assert!(on_page(Role::Switch, &format!("{name}'s Operator"), cx), "and its switch");
        }
        assert!(on_page(Role::Label, "Ops", cx), "Armada's reads its own name");
        assert!(on_page(Role::Label, "Dispatcher", cx), "and its role");
        assert!(!on_page(Role::Button, "Pick a project", cx), "no press asks for a project first");
        assert!(overlay.read_with(cx, |this, _| this.scope.project.is_none()));
    }

    #[gpui::test]
    fn enter_on_a_projects_row_picks_that_project(cx: &mut TestAppContext) {
        let (overlay, cx) = opened_on(cx, None);
        focus_key(&overlay, "every:armada", cx);
        assert!(key(&overlay, "down", cx), "↓ moves to the next row");
        let focused = cx.update(|window, cx| overlay.read(cx).operator.keys.get("every:storefront").is_some_and(|focus| focus.is_focused(window)));
        assert!(focused, "Storefront's row has the keys");
        assert!(key(&overlay, "up", cx) && key(&overlay, "down", cx), "↑ moves back");
        assert!(key(&overlay, "enter", cx), "Enter opens it");
        let picked = overlay.read_with(cx, |this, _| this.scope.project.clone());
        assert_eq!(picked, Some(("storefront".into(), "Storefront".into())), "the picker reads Storefront");
        assert!(on_page(Role::Heading, "Operator", cx) && on_page(Role::TextInput, "Name", cx), "the page is Storefront's own");
        assert!(calls(&overlay, cx).is_empty(), "opening one sends nothing");
    }

    fn calls(overlay: &Entity<SettingsOverlay>, cx: &mut VisualTestContext) -> Vec<SetOperatorSettings> {
        overlay.read_with(cx, |this, _| match &this.wire {
            Wire::Mock(mock) => mock.operator.calls.clone(),
            Wire::Live(_) => Vec::new(),
        })
    }

    fn press(overlay: &Entity<SettingsOverlay>, name: &str, cx: &mut VisualTestContext) {
        cx.update(|window, cx| overlay.update(cx, |this, cx| this.press_operator(name, window, cx)));
        cx.run_until_parked();
    }

    fn type_into(overlay: &Entity<SettingsOverlay>, field: &str, words: &str, cx: &mut VisualTestContext) {
        cx.update(|window, cx| overlay.update(cx, |this, cx| this.operator_box_set(field, words, window, cx)));
        cx.run_until_parked();
    }

    fn enter(overlay: &Entity<SettingsOverlay>, field: &'static str, cx: &mut VisualTestContext) {
        cx.update(|window, cx| overlay.update(cx, |this, cx| this.operator_typed(field, &InputEvent::PressEnter { secondary: false, shift: false }, window, cx)));
        cx.run_until_parked();
    }

    /// Draws Settings and says whether a labelled element is on the page.
    fn on_page(role: Role, name: &str, cx: &mut VisualTestContext) -> bool {
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            cx.try_global::<crate::labels::LabelBook>().is_some_and(|book| book.find(window.window_handle().window_id(), role, name).is_some())
        })
    }

    fn set_of(overlay: &Entity<SettingsOverlay>, cx: &mut VisualTestContext) -> OperatorSettingsSet {
        overlay.read_with(cx, |this, _| this.operator_now().map(|now| now.set.clone()).unwrap_or_default())
    }

    #[gpui::test]
    fn saving_a_field_sends_only_that_field_in_set(cx: &mut TestAppContext) {
        let (overlay, cx) = opened(cx, ("storefront", "Storefront"));
        cx.update(|window, cx| {
            let focus = overlay.read(cx).operator.keys.get("role").cloned().expect("a key");
            window.focus(&focus, cx);
        });
        let taken = cx.update(|window, cx| overlay.update(cx, |this, cx| this.operator_key(&Keystroke::parse("right").expect("a key"), window, cx)));
        assert!(taken, "→ on the role moves it");
        cx.run_until_parked();
        type_into(&overlay, "name", "Scout", cx);
        enter(&overlay, "name", cx);
        press(&overlay, "tool:tools.merge", cx);
        let storefront = |set: OperatorSettingsSet| SetOperatorSettings { project: "storefront".into(), set, unset: Vec::new() };
        assert_eq!(
            calls(&overlay, cx),
            [
                storefront(OperatorSettingsSet { role: Some(OperatorRole::Dispatcher), ..Default::default() }),
                storefront(OperatorSettingsSet { name: Some("Scout".into()), ..Default::default() }),
                storefront(OperatorSettingsSet { tools: Some(OperatorToolsSet { merge: Some(true), ..Default::default() }), ..Default::default() }),
            ]
        );
        let set = set_of(&overlay, cx);
        assert_eq!((set.role, set.name.as_deref()), (Some(OperatorRole::Dispatcher), Some("Scout")), "the page reads what Fleet kept");
        enter(&overlay, "name", cx);
        assert_eq!(calls(&overlay, cx).len(), 3, "nothing is sent for a box that holds what is saved");
    }

    #[gpui::test]
    fn a_reset_sends_the_fields_name_in_unset(cx: &mut TestAppContext) {
        let (overlay, cx) = opened(cx, ("armada", "Armada"));
        assert!(on_page(Role::Button, "Back to the default: Name", cx), "a name he set offers its reset");
        press(&overlay, "reset:name", cx);
        press(&overlay, "reset:tools.merge", cx);
        press(&overlay, "bridge-own", cx);
        let armada = |field: &str| SetOperatorSettings { project: "armada".into(), set: OperatorSettingsSet::default(), unset: vec![field.into()] };
        assert_eq!(calls(&overlay, cx), [armada("name"), armada("tools.merge"), armada("accent")]);
        let set = set_of(&overlay, cx);
        assert!(set.name.is_none() && set.accent.is_none() && set.tools.and_then(|tools| tools.merge).is_none(), "Fleet kept none of them");
        overlay.read_with(cx, |this, cx| {
            assert!(this.operator.name.read(cx).value().is_empty(), "the box is empty");
            assert_eq!(this.operator.default_name.as_deref(), Some("Operator"), "and reads the default, grey");
        });
        press(&overlay, "reset:name", cx);
        assert_eq!(calls(&overlay, cx).len(), 3, "a default has no reset to send");
    }

    #[gpui::test]
    fn a_default_draws_grey_and_says_this_macs(cx: &mut TestAppContext) {
        let look = Look::dark();
        assert_eq!(value_ink(&look, false), look.color(token::FG_MUTED), "a default is grey");
        assert_eq!(value_ink(&look, true), look.color(token::FG_DEFAULT), "his own value is not");
        let (overlay, cx) = opened(cx, ("storefront", "Storefront"));
        assert!(on_page(Role::Status, "This Mac's model", cx), "a model left alone follows This Mac's");
        assert!(on_page(Role::Status, "This Mac's effort", cx));
        assert!(!on_page(Role::Button, "Back to the default: Name", cx), "nothing he did not set offers a reset");
        cx.update(|window, cx| {
            overlay.update(cx, |this, cx| {
                this.scope.project = Some(("armada".into(), "Armada".into()));
                this.read_operator(window, cx);
            })
        });
        // The book keeps earlier frames' labels in tests, so a missing label is read from the state.
        let armada = set_of(&overlay, cx);
        assert!(armada.model.is_some() && armada.effort.is_some(), "Armada sets both, so neither says This Mac's");
    }

    #[gpui::test]
    fn the_previews_follow_unsaved_typing(cx: &mut TestAppContext) {
        let (overlay, cx) = opened(cx, ("armada", "Armada"));
        assert!(on_page(Role::Label, "Talk to Ops", cx), "the saved name first");
        type_into(&overlay, "name", "Scout", cx);
        assert!(on_page(Role::Label, "Talk to Scout", cx), "what is typed, before it is saved");
        assert!(on_page(Role::Label, "Scout", cx), "in the reply's head too");
        type_into(&overlay, "accent", "#33AA77", cx);
        let live = overlay.read_with(cx, |this, cx| this.operator_live(cx).and_then(|live| live.accent));
        assert_eq!(live.as_deref(), Some("#33AA77"), "the accent typed");
        type_into(&overlay, "accent", "#33A", cx);
        let live = overlay.read_with(cx, |this, cx| this.operator_live(cx).and_then(|live| live.accent));
        assert_eq!(live.as_deref(), Some("#E0A458"), "half a colour keeps the saved one");
        assert!(calls(&overlay, cx).is_empty(), "nothing is sent while typing");
    }

    #[gpui::test]
    fn a_bad_accent_shows_fleets_refusal_under_the_field(cx: &mut TestAppContext) {
        let (overlay, cx) = opened(cx, ("storefront", "Storefront"));
        type_into(&overlay, "accent", "red", cx);
        enter(&overlay, "accent", cx);
        let said = "the accent red is not a colour written #rrggbb";
        assert_eq!(overlay.read_with(cx, |this, _| this.operator.refused.get("accent").cloned()).as_deref(), Some(said));
        assert!(on_page(Role::Alert, said, cx), "drawn under the accent");
        assert!(set_of(&overlay, cx).accent.is_none(), "nothing is kept");
    }

    #[gpui::test]
    fn a_typed_accent_that_is_a_swatch_rings_it_and_no_accent_selects_bridges_own(cx: &mut TestAppContext) {
        let (overlay, cx) = opened(cx, ("armada", "Armada"));
        let live = |overlay: &Entity<SettingsOverlay>, cx: &mut VisualTestContext| overlay.read_with(cx, |this, cx| this.operator_live(cx)).expect("a live look");
        for at in 0..swatches().len() {
            for typed in [swatches()[at].to_uppercase(), swatches()[at].to_lowercase()] {
                type_into(&overlay, "accent", &typed, cx);
                let now = live(&overlay, cx);
                assert_eq!(now.ringed_swatch(), Some(at), "{typed} rings swatch {at}");
                assert!(!now.own(), "{typed} is not Bridge's own");
            }
        }
        type_into(&overlay, "accent", "#010203", cx);
        let now = live(&overlay, cx);
        assert_eq!(now.ringed_swatch(), None, "a colour that is no swatch rings none");
        assert!(!now.own());
        type_into(&overlay, "accent", "", cx);
        let now = live(&overlay, cx);
        assert!(now.own(), "no accent selects Bridge's own");
        assert_eq!(now.ringed_swatch(), None, "and rings no swatch");
    }

    #[gpui::test]
    fn a_tools_switch_sends_its_tool_in_set(cx: &mut TestAppContext) {
        let (overlay, cx) = opened(cx, ("storefront", "Storefront"));
        for (tool, said) in [("Start Jobs", "Starts a Job for work it finds or you ask for"), ("Merge pull requests", "Lands a Job's pull request on main"), ("End Jobs", "Ends a Job that is done or stuck"), ("File issues", "Files an issue for work nobody does now")] {
            assert!(on_page(Role::Switch, tool, cx), "{tool} has its switch");
            assert!(on_page(Role::Label, said, cx), "and its line");
        }
        assert!(on_page(Role::Label, "Partner", cx), "a value that follows the role says the role");
        focus_key(&overlay, "tool:tools.merge", cx);
        assert!(key(&overlay, "space", cx), "Space on a switch toggles it");
        let storefront = |set: OperatorSettingsSet| SetOperatorSettings { project: "storefront".into(), set, unset: Vec::new() };
        assert_eq!(calls(&overlay, cx), [storefront(OperatorSettingsSet { tools: Some(OperatorToolsSet { merge: Some(false), ..Default::default() }), ..Default::default() })]);
        assert!(on_page(Role::Label, "Set here", cx), "what he set says so");
    }

    #[gpui::test]
    fn a_role_change_moves_the_tools_card_and_every_unset_switch_with_it(cx: &mut TestAppContext) {
        let (overlay, cx) = opened(cx, ("armada", "Armada"));
        assert!(on_page(Role::Image, "Start Jobs: On, as Dispatcher has it", cx), "Dispatcher has Start Jobs on");
        focus_key(&overlay, "role", cx);
        assert!(key(&overlay, "right", cx), "→ on the role picks Reviewer");
        assert_eq!(set_of(&overlay, cx).role, Some(OperatorRole::Reviewer));
        for tool in ["Start Jobs", "End Jobs"] {
            assert!(on_page(Role::Image, &format!("{tool}: Off, as Reviewer has it"), cx), "{tool} was never set, so it reads Reviewer and off");
        }
        assert!(on_page(Role::Label, "Reviewer", cx), "the tag follows the role");
        assert!(on_page(Role::Image, "Merge pull requests: On, set here", cx), "a switch he set keeps what he set");
        let now = overlay.read_with(cx, |this, _| this.operator_now().cloned()).expect("a project");
        assert!(!now.settings.tools.start_jobs && !now.settings.tools.end_jobs, "the page reads Reviewer's defaults for the unset ones");
    }

    #[gpui::test]
    fn a_tools_cross_sends_the_unset_and_goes_back_to_the_role(cx: &mut TestAppContext) {
        let (overlay, cx) = opened(cx, ("armada", "Armada"));
        assert!(on_page(Role::Button, "Back to Dispatcher's: Merge pull requests", cx), "a tool he set offers its way back, naming the role");
        focus_key(&overlay, "reset:tools.merge", cx);
        assert!(key(&overlay, "enter", cx), "Enter on the cross sends it");
        let armada = SetOperatorSettings { project: "armada".into(), set: OperatorSettingsSet::default(), unset: vec!["tools.merge".into()] };
        assert_eq!(calls(&overlay, cx), [armada]);
        assert!(set_of(&overlay, cx).tools.and_then(|tools| tools.merge).is_none(), "Fleet kept none of it");
    }

    #[gpui::test]
    fn before_it_acts_sends_acts_and_its_cross_unsets_it(cx: &mut TestAppContext) {
        let (overlay, cx) = opened(cx, ("storefront", "Storefront"));
        assert!(on_page(Role::RadioGroup, "Before it acts", cx));
        for said in ["Acts, then tells you", "Asks before starting a Job", "Waits until you say"] {
            assert!(on_page(Role::RadioButton, said, cx), "{said} is a part");
        }
        assert!(set_of(&overlay, cx).acts.is_none() && !on_page(Role::Button, "Back to not said: Before it acts", cx), "unsaid: none picked and no cross");
        focus_key(&overlay, "acts:only_when_told", cx);
        assert!(key(&overlay, "enter", cx));
        assert!(key(&overlay, "left", cx), "← moves to the part before");
        assert_eq!(set_of(&overlay, cx).acts, Some(ipc::OperatorActs::AskBeforeStarting));
        let storefront = |set: OperatorSettingsSet, unset: &[&str]| SetOperatorSettings { project: "storefront".into(), set, unset: unset.iter().map(|one| one.to_string()).collect() };
        let acts = |acts| OperatorSettingsSet { acts: Some(acts), ..Default::default() };
        assert_eq!(calls(&overlay, cx), [storefront(acts(ipc::OperatorActs::OnlyWhenTold), &[]), storefront(acts(ipc::OperatorActs::AskBeforeStarting), &[])]);
        assert!(on_page(Role::Button, "Back to not said: Before it acts", cx), "once set it has its cross");
        press(&overlay, "reset:acts", cx);
        assert_eq!(calls(&overlay, cx).last(), Some(&storefront(OperatorSettingsSet::default(), &["acts"])));
    }

    #[gpui::test]
    fn an_option_row_sends_decisions(cx: &mut TestAppContext) {
        let (overlay, cx) = opened(cx, ("storefront", "Storefront"));
        assert!(on_page(Role::RadioGroup, "How it asks you", cx));
        for said in ["On a card", "In the talk"] {
            assert!(on_page(Role::RadioButton, said, cx), "{said} is a row");
        }
        focus_key(&overlay, "decide:chat", cx);
        assert!(key(&overlay, "space", cx), "Space picks the row");
        let storefront = SetOperatorSettings { project: "storefront".into(), set: OperatorSettingsSet { decisions: Some(OperatorDecisions::Chat), ..Default::default() }, unset: Vec::new() };
        assert_eq!(calls(&overlay, cx), [storefront]);
        assert!(on_page(Role::Button, "Back to the default: How it asks you", cx), "its cross stays");
    }

    #[test]
    fn the_swatches_are_colours_fleet_takes() {
        for hex in swatches() {
            assert!(is_hex(hex) && colour_of(hex).is_some(), "{hex}");
        }
    }
}
