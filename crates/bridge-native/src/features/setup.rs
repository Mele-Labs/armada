//! The sheet that sets up a project's feature catalog, over an empty Features page: where the catalog lives, then what the
//! librarian learns from, then its drafting. It stands in for the start panel on mock data; Fleet serves none of it yet, so
//! what it found, what it drafts and where the catalog is kept are `mock.rs`'s. `docs/concepts/feature-catalog.md`.

use std::path::PathBuf;
use std::time::Duration;

use gpui::{prelude::*, App, ClipboardItem, Context, Entity, EventEmitter, FocusHandle, Focusable, KeystrokeEvent, PathPromptOptions, Subscription, Task, Window};
use gpui_component::input::{InputEvent, InputState, TextareaState};

use super::mock::{self, SetupFound};

/// Where the catalog is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Home {
    /// Files under `.armada/features`, committed.
    Repository,
    /// Kept by Fleet, never committed, synced to his linked Macs.
    Macs,
}

/// Which part of the sheet is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Where,
    Learn,
    Drafting,
}

/// What an attachment is, which sets its glyph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Folder,
    File,
    Link,
    Screenshot,
}

pub struct Attachment {
    pub key: u64,
    pub kind: Kind,
    pub said: String,
    /// The keys on its remove button.
    pub remove: FocusHandle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepState {
    Waiting,
    Running,
    Done,
}

pub struct DraftStep {
    pub said: String,
    pub state: StepState,
}

pub enum SetupEvent {
    /// Cancel, Esc or a press on the scrim.
    Closed,
    /// The librarian drafted: the catalog lives at `Home`, and its drafts stand as Pending rows.
    Drafted(Home),
}

/// The keys' stops, each a handle the sheet keeps.
pub struct Handles {
    pub frame: FocusHandle,
    pub repository: FocusHandle,
    pub macs: FocusHandle,
    pub cancel: FocusHandle,
    pub next: FocusHandle,
    pub modules: FocusHandle,
    pub docs: FocusHandle,
    pub files: FocusHandle,
    pub link: FocusHandle,
    pub screenshot: FocusHandle,
    pub back: FocusHandle,
    pub draft: FocusHandle,
}

pub struct SetupSheet {
    pub name: String,
    pub part: Part,
    pub home: Home,
    pub found: SetupFound,
    pub modules_on: bool,
    pub docs_on: bool,
    pub words: Entity<TextareaState>,
    pub link_box: Entity<InputState>,
    /// The Link field is open under the words.
    pub linking: bool,
    pub attachments: Vec<Attachment>,
    next_key: u64,
    pub steps: Vec<DraftStep>,
    pub at: Handles,
    /// Files are dropped on the box.
    pub dropping: bool,
    /// On mock data a picker has nobody to answer it, so its press adds a sample.
    mock: bool,
    _intercept: Subscription,
    work: Option<Task<()>>,
    _subs: Vec<Subscription>,
}

impl EventEmitter<SetupEvent> for SetupSheet {}

impl Focusable for SetupSheet {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.at.frame.clone()
    }
}

impl SetupSheet {
    pub fn new(project: &str, mock: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let keep = format!("features:setup:{project}");
        let words = cx.new(|cx| {
            let mut state = TextareaState::new(window, cx).auto_grow(3, 8).placeholder("What the project does, and where to look");
            if let Some(kept) = crate::drafts::kept(&keep, cx) {
                state.set_value(kept, window, cx);
            }
            state
        });
        let link_box = cx.new(|cx| InputState::new(window, cx).placeholder("https://"));
        let subs = vec![
            cx.subscribe_in(&words, window, move |_, words, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) {
                    let text = words.read(cx).value().to_string();
                    if text.is_empty() {
                        crate::drafts::clear(&keep, cx);
                    } else {
                        crate::drafts::keep(&keep, &text, cx);
                    }
                }
            }),
            cx.subscribe_in(&link_box, window, |this, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.add_link(window, cx);
                }
            }),
        ];
        let me = cx.entity().downgrade();
        let intercept = cx.intercept_keystrokes(move |event, window, cx| {
            let Some(me) = me.upgrade() else { return };
            me.update(cx, |this, cx| {
                if this.at.frame.contains_focused(window, cx) {
                    this.intercepted(event, window, cx);
                }
            });
        });
        let at = Handles {
            frame: cx.focus_handle(),
            repository: cx.focus_handle(),
            macs: cx.focus_handle(),
            cancel: cx.focus_handle(),
            next: cx.focus_handle(),
            modules: cx.focus_handle(),
            docs: cx.focus_handle(),
            files: cx.focus_handle(),
            link: cx.focus_handle(),
            screenshot: cx.focus_handle(),
            back: cx.focus_handle(),
            draft: cx.focus_handle(),
        };
        SetupSheet {
            name: mock::project_name(project),
            part: Part::Where,
            home: Home::Repository,
            found: mock::setup_found(),
            modules_on: true,
            docs_on: true,
            words,
            link_box,
            linking: false,
            attachments: Vec::new(),
            next_key: 0,
            steps: Vec::new(),
            at,
            dropping: false,
            mock,
            _intercept: intercept,
            work: None,
            _subs: subs,
        }
    }

    /// The keys go to the sheet: the picked card, or the words.
    pub fn focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.part {
            Part::Where => window.focus(if self.home == Home::Repository { &self.at.repository } else { &self.at.macs }, cx),
            Part::Learn => self.words.update(cx, |words, cx| words.focus(window, cx)),
            Part::Drafting => window.focus(&self.at.frame, cx),
        }
        cx.notify();
    }

    pub fn pick(&mut self, home: Home, cx: &mut Context<Self>) {
        self.home = home;
        cx.notify();
    }

    pub fn next(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.part = Part::Learn;
        self.focus(window, cx);
    }

    pub fn back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.part = Part::Where;
        self.linking = false;
        self.focus(window, cx);
    }

    pub fn close(&mut self, cx: &mut Context<Self>) {
        cx.emit(SetupEvent::Closed);
    }

    pub fn toggle_modules(&mut self, cx: &mut Context<Self>) {
        self.modules_on = !self.modules_on;
        cx.notify();
    }

    pub fn toggle_docs(&mut self, cx: &mut Context<Self>) {
        self.docs_on = !self.docs_on;
        cx.notify();
    }

    // ---- attachments ---------------------------------------------------------------------------

    fn attach(&mut self, kind: Kind, said: String, cx: &mut Context<Self>) {
        self.next_key += 1;
        self.attachments.push(Attachment { key: self.next_key, kind, said, remove: cx.focus_handle() });
        cx.notify();
    }

    pub fn remove(&mut self, key: u64, window: &mut Window, cx: &mut Context<Self>) {
        self.attachments.retain(|one| one.key != key);
        self.words.update(cx, |words, cx| words.focus(window, cx));
        cx.notify();
    }

    /// Files or folders: the Mac's picker, or on mock data a sample folder.
    pub fn pick_files(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.mock {
            self.attach(Kind::Folder, mock::SETUP_FOLDER.into(), cx);
            return;
        }
        self.prompt(true, window, cx);
    }

    /// Screenshot: the Mac's picker for pictures, or on mock data a sample screenshot.
    pub fn pick_screenshot(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.mock {
            self.attach(Kind::Screenshot, mock::SETUP_SCREENSHOT.into(), cx);
            return;
        }
        self.prompt(false, window, cx);
    }

    fn prompt(&mut self, directories: bool, window: &mut Window, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions { files: true, directories, multiple: true, prompt: None });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = picked.await {
                let _ = this.update(cx, |this, cx| this.take_paths(paths, cx));
            }
        })
        .detach();
    }

    /// Paths dropped or picked: each becomes a chip of its kind, read off the main thread.
    pub fn take_paths(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        self.dropping = false;
        let read = cx.background_executor().spawn(async move { paths.into_iter().map(|path| (kind_of(&path), shown_path(&path))).collect::<Vec<_>>() });
        cx.spawn(async move |this, cx| {
            let kinds = read.await;
            let _ = this.update(cx, |this, cx| {
                for (kind, said) in kinds {
                    this.attach(kind, said, cx);
                }
            });
        })
        .detach();
        cx.notify();
    }

    /// A paste into the words: a picture becomes a screenshot chip, and anything else is typed.
    pub fn paste(&mut self, item: &ClipboardItem, cx: &mut Context<Self>) -> bool {
        let picture = item.entries().iter().any(|entry| matches!(entry, gpui::ClipboardEntry::Image(_)));
        if picture {
            self.attach(Kind::Screenshot, "Pasted picture.png".into(), cx);
        }
        picture
    }

    pub fn open_link(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.linking = true;
        let field = self.link_box.clone();
        window.defer(cx, move |window, cx| field.update(cx, |field, cx| field.focus(window, cx)));
        cx.notify();
    }

    fn add_link(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let link = self.link_box.read(cx).value().trim().to_string();
        if link.is_empty() {
            return;
        }
        self.link_box.update(cx, |field, cx| field.set_value("", window, cx));
        self.linking = false;
        self.attach(Kind::Link, link, cx);
        window.focus(&self.at.link, cx);
    }

    // ---- drafting ------------------------------------------------------------------------------

    /// What the librarian reads, in order: what was found and ticked, the words, then each attachment.
    fn plan(&self, cx: &App) -> Vec<DraftStep> {
        let step = |said: String| DraftStep { said, state: StepState::Waiting };
        let mut steps = Vec::new();
        if self.modules_on {
            steps.push(step("Read the modules in the build files".into()));
        }
        if self.docs_on {
            steps.push(step(format!("Read {}", self.found.docs.join(" and "))));
        }
        if !self.words.read(cx).value().trim().is_empty() {
            steps.push(step("Read your words".into()));
        }
        for one in &self.attachments {
            steps.push(step(format!("Read {}", short(&one.said))));
        }
        steps.push(step("Draft features".into()));
        steps
    }

    /// Draft features: the steps run on the mock's clock, then the sheet says the drafts are in.
    pub fn draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.part != Part::Learn {
            return;
        }
        self.steps = self.plan(cx);
        self.part = Part::Drafting;
        self.linking = false;
        window.focus(&self.at.frame, cx);
        let count = self.steps.len();
        self.work = Some(cx.spawn(async move |this, cx| {
            for at in 0..=count {
                let gone = this
                    .update(cx, |this, cx| {
                        for (n, step) in this.steps.iter_mut().enumerate() {
                            step.state = if n < at { StepState::Done } else if n == at { StepState::Running } else { StepState::Waiting };
                        }
                        cx.notify();
                    })
                    .is_err();
                if gone {
                    return;
                }
                cx.background_executor().timer(Duration::from_millis(450)).await;
            }
            let _ = this.update(cx, |this, cx| cx.emit(SetupEvent::Drafted(this.home)));
        }));
        cx.notify();
    }

    // ---- keys ----------------------------------------------------------------------------------

    /// Every stop Tab reaches on the part drawn, in order.
    pub fn stops(&self, cx: &App) -> Vec<FocusHandle> {
        match self.part {
            Part::Where => vec![self.at.repository.clone(), self.at.macs.clone(), self.at.cancel.clone(), self.at.next.clone()],
            Part::Learn => {
                let mut stops = vec![self.at.modules.clone(), self.at.docs.clone(), Focusable::focus_handle(self.words.read(cx), cx)];
                stops.extend(self.attachments.iter().map(|one| one.remove.clone()));
                if self.linking {
                    stops.push(self.link_box.read(cx).focus_handle(cx));
                }
                stops.extend([self.at.files.clone(), self.at.link.clone(), self.at.screenshot.clone(), self.at.back.clone(), self.at.draft.clone()]);
                stops
            }
            Part::Drafting => Vec::new(),
        }
    }

    /// What the sheet takes before a box can: Esc, Tab, and Return or Space on a button, a card or a row.
    fn intercepted(&mut self, event: &KeystrokeEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        let plain = !key.modifiers.platform && !key.modifiers.control && !key.modifiers.alt;
        match key.key.as_str() {
            "escape" if self.linking && self.link_box.read(cx).focus_handle(cx).is_focused(window) => {
                self.linking = false;
                window.focus(&self.at.link, cx);
            }
            "escape" => self.close(cx),
            "tab" if plain => {
                let stops = self.stops(cx);
                if stops.is_empty() {
                    return;
                }
                let len = stops.len();
                let here = stops.iter().position(|stop| stop.contains_focused(window, cx));
                let next = match (here, key.modifiers.shift) {
                    (Some(at), false) => (at + 1) % len,
                    (Some(at), true) => (at + len - 1) % len,
                    (None, _) => 0,
                };
                window.focus(&stops[next], cx);
            }
            "left" | "right" | "up" | "down" if plain && self.part == Part::Where && (self.at.repository.is_focused(window) || self.at.macs.is_focused(window)) => {
                let to = if self.at.repository.is_focused(window) { &self.at.macs } else { &self.at.repository };
                crate::ui_sounds::moved();
                window.focus(to, cx);
            }
            "enter" | "space" if plain => {
                if !self.press_focused(window, cx) {
                    return;
                }
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// Return or Space on what has the keys, where it is a card, a row or a button. False where it is a box.
    fn press_focused(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let at = &self.at;
        if at.repository.is_focused(window) {
            self.pick(Home::Repository, cx);
        } else if at.macs.is_focused(window) {
            self.pick(Home::Macs, cx);
        } else if at.cancel.is_focused(window) {
            self.close(cx);
        } else if at.next.is_focused(window) {
            self.next(window, cx);
        } else if at.modules.is_focused(window) {
            self.toggle_modules(cx);
        } else if at.docs.is_focused(window) {
            self.toggle_docs(cx);
        } else if at.files.is_focused(window) {
            self.pick_files(window, cx);
        } else if at.link.is_focused(window) {
            self.open_link(window, cx);
        } else if at.screenshot.is_focused(window) {
            self.pick_screenshot(window, cx);
        } else if at.back.is_focused(window) {
            self.back(window, cx);
        } else if at.draft.is_focused(window) {
            self.draft(window, cx);
        } else if let Some(key) = self.attachments.iter().find(|one| one.remove.is_focused(window)).map(|one| one.key) {
            self.remove(key, window, cx);
        } else {
            return false;
        }
        true
    }
}

/// A picture by its extension is a screenshot, a folder is a folder, and anything else a file.
fn kind_of(path: &std::path::Path) -> Kind {
    let picture = path.extension().and_then(|one| one.to_str()).is_some_and(|ext| ["png", "jpg", "jpeg", "gif", "heic", "webp"].contains(&ext.to_ascii_lowercase().as_str()));
    if path.is_dir() {
        Kind::Folder
    } else if picture {
        Kind::Screenshot
    } else {
        Kind::File
    }
}

/// A path as he would read it: the home folder as `~`.
fn shown_path(path: &std::path::Path) -> String {
    let full = path.to_string_lossy().to_string();
    match std::env::var("HOME") {
        Ok(home) if full.starts_with(&home) => format!("~{}", &full[home.len()..]),
        _ => full,
    }
}

/// The last part of a path or a link, as a chip and a step name it.
pub fn short(said: &str) -> String {
    let trimmed = said.trim_end_matches('/');
    match trimmed.strip_prefix("https://").or_else(|| trimmed.strip_prefix("http://")) {
        Some(link) => link.to_string(),
        None => trimmed.rsplit('/').next().unwrap_or(trimmed).to_string(),
    }
}

// ---- on the Features screen ----------------------------------------------------------------------

/// Where the screen stands with setting up its catalog, on mock data. None on Fleet, where the start panel still draws.
pub struct SetupMode {
    /// Where the catalog lives, once he chose. None opens the sheet.
    pub home: Option<Home>,
    /// The Mac the catalog is kept on, where it is kept only on his Macs and nothing has reached this one.
    pub syncing_from: Option<&'static str>,
    /// He put the sheet away: the page offers it again.
    pub dismissed: bool,
    /// The keys on Set up features, on the page while the sheet is away.
    pub again: FocusHandle,
}

impl super::FeaturesScreen {
    /// On mock data with no catalog: the sheet opens on the empty page. With `syncing_from`, the catalog lives only on his Macs
    /// and this Mac has nothing of it yet.
    // The walk that mounts it is held until how it is shown is decided.
    #[allow(dead_code)]
    pub(crate) fn mock_setup(&mut self, syncing_from: Option<&'static str>, cx: &mut Context<Self>) {
        self.setup_mode = Some(SetupMode { home: syncing_from.map(|_| Home::Macs), syncing_from, dismissed: false, again: cx.focus_handle() });
        let project = self.library_project.clone().unwrap_or_else(|| mock::PROJECT.to_string());
        self.library = super::Load::Read(mock::blank(&project));
        self.library_project = Some(project);
        self.relist(cx);
    }

    /// The library the mock holds for `project` while the catalog is set up: empty until the librarian drafted.
    pub(super) fn setup_library(&self, project: &str) -> Option<ipc::FeatureLibrary> {
        let mode = self.setup_mode.as_ref()?;
        Some(if mode.home.is_some() && mode.syncing_from.is_none() { mock::setup_drafted(project) } else { mock::blank(project) })
    }

    /// Whether the page beside the list is the setup's own: the library holds nothing confirmed.
    pub(super) fn setting_up(&self) -> bool {
        self.setup_mode.is_some() && matches!(&self.library, super::Load::Read(library) if super::model::starts(library))
    }

    /// The sheet, made once while the catalog has no home and he has not put it away.
    pub(super) fn keep_setup(&mut self, cx: &mut Context<Self>) {
        let wanted = self.setting_up() && self.setup_mode.as_ref().is_some_and(|mode| mode.home.is_none() && !mode.dismissed);
        if !wanted {
            self.setup = None;
            self.setup_sub = None;
            return;
        }
        if self.setup.is_some() {
            return;
        }
        let (me, handle) = (cx.entity(), self.window);
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, window, cx| me.update(cx, |this, cx| this.open_setup(window, cx)));
        });
    }

    /// Set up features: the sheet over the page, the keys on it.
    pub(super) fn open_setup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mode) = self.setup_mode.as_mut() else { return };
        mode.dismissed = false;
        if self.setup.is_none() {
            let project = self.library_project.clone().unwrap_or_else(|| mock::PROJECT.to_string());
            let sheet = cx.new(|cx| SetupSheet::new(&project, true, window, cx));
            self.setup_sub = Some(cx.subscribe_in(&sheet, window, |this, _, event: &SetupEvent, window, cx| this.setup_said(event, window, cx)));
            self.setup = Some(sheet);
        }
        if self.entered {
            if let Some(sheet) = self.setup.clone() {
                sheet.update(cx, |sheet, cx| sheet.focus(window, cx));
            }
        }
        cx.notify();
    }

    fn setup_said(&mut self, event: &SetupEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mode) = self.setup_mode.as_mut() else { return };
        match event {
            SetupEvent::Closed => mode.dismissed = true,
            SetupEvent::Drafted(home) => {
                mode.home = Some(*home);
                let project = self.library_project.clone().unwrap_or_else(|| mock::PROJECT.to_string());
                self.library = super::Load::Read(mock::setup_drafted(&project));
            }
        }
        self.setup = None;
        self.setup_sub = None;
        self.relist(cx);
        self.focus_list(window, cx);
    }
}
