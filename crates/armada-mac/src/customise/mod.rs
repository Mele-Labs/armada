//! Customise: the person moves and resizes the window's modules, hides and reorders their buttons, renames
//! their words and sets the values they draw with. Each change is drawn at once, saved at once beside
//! words.toml, kept as a version, and can be undone while Customise is on.
//!
//! The setup is three files in the support folder: `layout.json` (the named layouts, each a dock tree and its
//! slots), `look.toml` (values over the theme) and `words.toml` (renamed words). They are watched, so a hand edit is
//! drawn at once. The dock moves and resizes (`skin`); everything else here is Armada's own.

pub mod blocks;
pub mod colour;
pub mod export;
pub mod field_panel;
pub mod fields;
pub mod kit;
pub mod note;
pub use armada_mac_customise_layout as layout;
pub mod panel;
pub mod pick;
pub mod pickable;
pub mod placed;
pub mod skin;
pub mod tokens;
pub mod toolbar;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use gpui::{prelude::*, App, Context, Div, Entity, EventEmitter, Global, Pixels, Point, Stateful, Subscription, Task, Window};
use gpui_base::dock::DockAreaState;
use gpui_component::input::{InputEvent, InputState};
use serde::{Deserialize, Serialize};

use crate::look::{token, ActiveLook as _, Look};
use crate::{fleet, prefs, words};
use layout::{Buttons, Layouts};
use tokens::{Looks, Tokens};

pub const LAYOUTS_FILE: &str = "layout.json";
pub const TOKENS_FILE: &str = "look.toml";
/// One file per change, the newest last by name.
const VERSIONS: &str = "versions";
/// How long a burst of file events is let settle before the files are read again: an editor's save is
/// several events.
const SETTLE: Duration = Duration::from_millis(150);

/// Everything Customise keeps.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Setup {
    pub layouts: Layouts,
    #[serde(default)]
    pub tokens: Tokens,
    #[serde(default)]
    pub words: BTreeMap<String, String>,
}

impl Setup {
    /// As Armada ships: its two layouts, no values and no words of the person's own.
    pub fn shipped() -> Setup {
        Setup { layouts: Layouts::shipped(), tokens: Tokens::default(), words: BTreeMap::new() }
    }
}

/// Which setup a change is kept in. Only everywhere is built. A project's own would be `Project(folder)`,
/// read over this one, with a Store of its own in the project; nothing reads or writes one yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    Everywhere,
}

/// Each of the three files as it was found: not there, read, or why it does not read (the parser's own words,
/// with the line and column).
pub struct Parts {
    layouts: Result<Option<Layouts>, String>,
    tokens: Result<Option<Tokens>, String>,
    words: Result<Option<BTreeMap<String, String>>, String>,
}

/// The files that do not read, by name, each with why.
pub type Unread = BTreeMap<&'static str, String>;

impl Parts {
    /// The setup the files make over `base`: a file that is not there is the shipped part, and one that does not
    /// read keeps `base`'s part and is named in what comes back.
    pub fn over(self, base: &Setup) -> (Setup, Unread) {
        let mut unread = Unread::new();
        let setup = Setup {
            layouts: kept(LAYOUTS_FILE, self.layouts, &base.layouts, Layouts::shipped, &mut unread),
            tokens: kept(TOKENS_FILE, self.tokens, &base.tokens, Tokens::default, &mut unread),
            words: kept(words::OVERRIDES_FILE, self.words, &base.words, BTreeMap::new, &mut unread),
        };
        (setup, unread)
    }
}

/// One file's part: what it read, the shipped part where it is not there, `base`'s where it does not read.
fn kept<T: Clone>(file: &'static str, found: Result<Option<T>, String>, base: &T, shipped: impl FnOnce() -> T, unread: &mut Unread) -> T {
    match found {
        Ok(Some(found)) => found,
        Ok(None) => shipped(),
        Err(why) => {
            crate::log::warn("a Customise file has a line that does not read", [("file", file.into()), ("why", why.clone().into())]);
            unread.insert(file, why);
            base.clone()
        }
    }
}

/// The folder a setup is kept in.
#[derive(Clone, Debug)]
pub struct Store {
    dir: PathBuf,
}

impl Store {
    /// The store for `reach`. None without a home folder.
    pub fn at(reach: Reach) -> Option<Store> {
        match reach {
            Reach::Everywhere => fleet::support_dir().map(Store::in_folder),
        }
    }

    pub fn in_folder(dir: PathBuf) -> Store {
        Store { dir }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The three files as they are now.
    pub fn parts(&self) -> Parts {
        Parts {
            layouts: read_file(&self.dir.join(LAYOUTS_FILE), |text| {
                let layouts: Layouts = ipc::decode("layouts", text.as_bytes()).map_err(|why| why.to_string())?;
                if layouts.layouts.is_empty() {
                    return Err(format!("{LAYOUTS_FILE} holds no layout"));
                }
                Ok(layouts)
            }),
            tokens: read_file(&self.dir.join(TOKENS_FILE), |text| toml::from_str(text).map_err(|why| why.to_string())),
            words: read_file(&self.dir.join(words::OVERRIDES_FILE), words::parse_overrides),
        }
    }

    /// The setup the folder holds, over the shipped one.
    pub fn read(&self) -> (Setup, Unread) {
        self.parts().over(&Setup::shipped())
    }

    /// Write `setup` over the three files, but those in `unread`, which wait for the person to fix them. Then
    /// keep it as a new version, the newest `keep` kept.
    pub fn write(&self, setup: &Setup, keep: usize, unread: &Unread) -> Result<(), String> {
        std::fs::create_dir_all(&self.dir).map_err(|why| why.to_string())?;
        let files = [
            (LAYOUTS_FILE, serde_json::to_string_pretty(&setup.layouts).map_err(|why| why.to_string())?),
            (TOKENS_FILE, toml::to_string(&setup.tokens).map_err(|why| why.to_string())?),
            (words::OVERRIDES_FILE, words::overrides_text(&setup.words)?),
        ];
        for (file, text) in files.iter().filter(|(file, _)| !unread.contains_key(file)) {
            write_file(&self.dir.join(file), text)?;
        }
        self.write_version(setup, keep)
    }

    /// `setup` as the newest version, the oldest past `keep` taken away.
    pub fn write_version(&self, setup: &Setup, keep: usize) -> Result<(), String> {
        static SEQ: AtomicU32 = AtomicU32::new(0);
        let folder = self.dir.join(VERSIONS);
        std::fs::create_dir_all(&folder).map_err(|why| why.to_string())?;
        let millis = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_millis());
        let name = format!("{millis:013}-{:04}.toml", SEQ.fetch_add(1, Ordering::Relaxed) % 10_000);
        write_file(&folder.join(name), &toml::to_string(setup).map_err(|why| why.to_string())?)?;
        let kept = self.versions();
        let extra = kept.len().saturating_sub(keep);
        for old in &kept[..extra] {
            let _ = std::fs::remove_file(old);
        }
        Ok(())
    }

    /// The versions kept, oldest first.
    pub fn versions(&self) -> Vec<PathBuf> {
        let mut kept: Vec<PathBuf> = std::fs::read_dir(self.dir.join(VERSIONS))
            .map(|entries| entries.flatten().map(|entry| entry.path()).filter(|path| path.extension().is_some_and(|ext| ext == "toml")).collect())
            .unwrap_or_default();
        kept.sort();
        kept
    }
}

/// A file read by `parse`: None where it is not there.
fn read_file<T>(path: &Path, parse: impl Fn(&str) -> Result<T, String>) -> Result<Option<T>, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => parse(&text).map(Some),
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(why) => Err(why.to_string()),
    }
}

/// Written beside, then moved into place, so a file is never half written.
fn write_file(path: &Path, text: &str) -> Result<(), String> {
    let beside = path.with_extension("writing");
    std::fs::write(&beside, text).map_err(|why| why.to_string())?;
    std::fs::rename(&beside, path).map_err(|why| why.to_string())
}

/// What the window must do after a change: load a layout into the dock, or lock and unlock it.
pub enum Change {
    Load(DockAreaState),
    Mode(bool),
}

/// Which values the token panel shows: every module's, or one module's over them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelFor {
    Everywhere,
    Module(&'static str),
}

/// A word being renamed: its id, where it was pressed, and the box its new word is typed in.
pub struct Renaming {
    pub id: &'static str,
    pub at: Point<Pixels>,
    pub input: Entity<InputState>,
    _events: Subscription,
}

pub struct Customise {
    on: bool,
    setup: Setup,
    /// What each change replaced, newest last.
    undo: Vec<Setup>,
    store: Option<Store>,
    /// The person's own setup, set aside because the window opened on the defaults. Nothing is written
    /// while it is held, so his files stay as they were.
    held: Option<Setup>,
    panel: Option<PanelFor>,
    renaming: Option<Renaming>,
    /// A block whose fields are open, beside it.
    editing: Option<fields::Editing>,
    /// The part picked to change, and what stands over it.
    pick: pick::Picking,
    said: Option<String>,
    /// The files with a line that does not read. They are not written over until he fixes them.
    unread: Unread,
    /// The last write, which the next one waits for, so the files are written in order.
    saving: Option<Task<()>>,
    /// Writes not finished, whose file events are Customise's own and not a hand edit.
    pending: usize,
    exporting: Option<Task<()>>,
    watching: Option<(notify::RecommendedWatcher, Task<()>)>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<Change> for Customise {}

/// The one Customise, for the parts that draw differently while it is on.
pub struct Handle(pub Entity<Customise>);

impl Global for Handle {}

pub fn handle(cx: &App) -> Option<Entity<Customise>> {
    cx.try_global::<Handle>().map(|handle| handle.0.clone())
}

impl Customise {
    /// Draw with `setup` from now on. `held` is the person's own, set aside by a safe start.
    pub fn new(store: Option<Store>, setup: Setup, held: Option<Setup>, unread: Unread, cx: &mut Context<Self>) -> Self {
        let theme = cx.observe_global::<Look>(|this, cx| this.apply(cx));
        let mut this = Customise {
            on: false,
            setup,
            undo: Vec::new(),
            store,
            held,
            panel: None,
            renaming: None,
            editing: None,
            pick: pick::Picking::new(cx),
            said: None,
            unread,
            saving: None,
            pending: 0,
            exporting: None,
            watching: None,
            _subscriptions: vec![theme],
        };
        this.apply(cx);
        this
    }

    pub fn on(&self) -> bool {
        self.on
    }

    pub fn setup(&self) -> &Setup {
        &self.setup
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn panel(&self) -> Option<PanelFor> {
        self.panel
    }

    pub fn renaming(&self) -> Option<&Renaming> {
        self.renaming.as_ref()
    }

    pub fn said(&self) -> Option<&str> {
        self.said.as_deref()
    }

    pub fn unread(&self) -> &Unread {
        &self.unread
    }

    pub fn holding(&self) -> bool {
        self.held.is_some()
    }

    pub fn buttons(&self, module: &str) -> Option<&Buttons> {
        self.setup.layouts.current().buttons.get(module)
    }

    pub fn toggle(&mut self, cx: &mut Context<Self>) {
        self.on = !self.on;
        if !self.on {
            self.shut_fields(cx);
            self.panel = None;
            self.renaming = None;
            self.said = None;
            self.drop_pick(cx);
        }
        cx.emit(Change::Mode(self.on));
        cx.notify();
    }

    /// Shut what stands over the window: a block's fields, the rename popover, or the picked part's menu, bar or
    /// toolbar first, then the token panel.
    pub fn close(&mut self, cx: &mut Context<Self>) {
        if !self.shut_fields(cx) && self.renaming.take().is_none() && !self.shut_pick_layer(cx) {
            self.panel = None;
        }
        cx.notify();
    }

    pub fn choose_panel(&mut self, panel: PanelFor, cx: &mut Context<Self>) {
        if self.on {
            self.panel = Some(panel);
            cx.notify();
        }
    }

    /// The dock was rearranged or resized: keep what it dumped as the layout in force.
    pub fn layout_moved(&mut self, dock: DockAreaState, cx: &mut Context<Self>) {
        if self.setup.layouts.current().dock == dock {
            return;
        }
        let before = self.setup.clone();
        self.setup.layouts.current_mut().dock = dock;
        self.commit(before, false, cx);
    }

    pub fn next_layout(&mut self, cx: &mut Context<Self>) {
        self.change(|setup| setup.layouts.next(), cx);
    }

    pub fn choose_layout(&mut self, name: String, cx: &mut Context<Self>) {
        self.change(|setup| setup.layouts.current = name, cx);
    }

    /// The layout in force back as Armada ships it, its buttons with it.
    pub fn reset_layout(&mut self, cx: &mut Context<Self>) {
        self.change(
            |setup| {
                let name = setup.layouts.current().name.clone();
                if let Some(shipped) = Layouts::shipped().layouts.into_iter().find(|one| one.name == name) {
                    *setup.layouts.current_mut() = shipped;
                }
            },
            cx,
        );
    }

    /// `name` set to `value` in `module`'s values, or everywhere's. An empty value is a reset.
    pub fn set_token(&mut self, module: Option<&str>, name: &str, value: &str, cx: &mut Context<Self>) {
        let value = value.trim().to_string();
        if value.is_empty() {
            return self.reset_token(module, name, cx);
        }
        self.change(|setup| _ = setup.tokens.layer_mut(module).insert(name.to_string(), value), cx);
    }

    pub fn reset_token(&mut self, module: Option<&str>, name: &str, cx: &mut Context<Self>) {
        self.change(
            |setup| {
                setup.tokens.layer_mut(module).remove(name);
                setup.tokens.modules.retain(|_, own| !own.is_empty());
            },
            cx,
        );
    }

    pub fn rename(&mut self, id: &str, word: &str, cx: &mut Context<Self>) {
        let shipped = words::shipped(id);
        self.change(
            |setup| {
                if shipped.as_deref() == Some(word) {
                    setup.words.remove(id);
                } else {
                    setup.words.insert(id.to_string(), word.to_string());
                }
            },
            cx,
        );
    }

    pub fn reset_word(&mut self, id: &str, cx: &mut Context<Self>) {
        self.renaming = None;
        self.change(|setup| _ = setup.words.remove(id), cx);
    }

    pub fn toggle_button(&mut self, module: &str, id: &str, cx: &mut Context<Self>) {
        self.change(|setup| setup.layouts.current_mut().buttons.entry(module.to_string()).or_default().toggle_hidden(id), cx);
    }

    /// `moved` put just before `before`, given the order `module` draws now.
    pub fn reorder_button(&mut self, module: &str, drawn: &[&'static str], moved: &str, before: &str, cx: &mut Context<Self>) {
        if moved == before {
            return;
        }
        self.change(|setup| setup.layouts.current_mut().buttons.entry(module.to_string()).or_default().reorder(drawn, moved, before), cx);
    }

    /// The blocks each slot the layout in force names holds, by slot id.
    pub fn slots(&self) -> &BTreeMap<String, Vec<String>> {
        &self.setup.layouts.current().slots
    }

    /// Slots as he left them by a drag or a move: kept like any other change, with Customise on or off. Slots
    /// `kept` does not name stay as they were.
    pub fn place_slots(&mut self, kept: BTreeMap<String, Vec<String>>, cx: &mut Context<Self>) {
        self.change(|setup| setup.layouts.current_mut().slots.extend(kept), cx);
    }

    pub fn undo(&mut self, cx: &mut Context<Self>) {
        let Some(before) = self.undo.pop() else { return };
        let moved = before.layouts.current().dock != self.setup.layouts.current().dock;
        self.setup = before;
        self.settle(moved, cx);
    }

    /// Press `id`'s word to rename it, at `at`.
    pub fn open_rename(&mut self, id: &'static str, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        self.shut_fields(cx);
        let input = cx.new(|cx| InputState::new(window, cx).default_value(words::get(id)));
        let events = cx.subscribe_in(&input, window, |this, _, event: &InputEvent, _, cx| {
            if let InputEvent::PressEnter { .. } = event {
                this.commit_rename(cx);
            }
        });
        input.update(cx, |input, cx| input.focus(window, cx));
        self.renaming = Some(Renaming { id, at, input, _events: events });
        cx.notify();
    }

    /// Keep what the rename box holds, and shut it. An empty box or the same word changes nothing.
    pub fn commit_rename(&mut self, cx: &mut Context<Self>) {
        let Some(renaming) = self.renaming.take() else { return };
        let word = renaming.input.read(cx).value().trim().to_string();
        if !word.is_empty() && word != words::get(renaming.id) {
            self.rename(renaming.id, &word, cx);
        }
        cx.notify();
    }

    /// Write the layout in force, the values and the words as one mod-shaped file.
    pub fn export(&mut self, cx: &mut Context<Self>) {
        let Some(dir) = self.store.as_ref().map(|store| store.dir().to_path_buf()) else { return };
        let setup = self.setup.clone();
        let write = cx.background_executor().spawn(async move { export::write(&dir, &setup) });
        self.exporting = Some(cx.spawn(async move |this, cx| {
            let written = write.await;
            let _ = this.update(cx, |this, cx| {
                this.said = Some(match written {
                    Ok(path) => format!("{} {}", words::get("customise.exported"), path.display()),
                    Err(why) => {
                        crate::log::warn("the export was not written", [("why", why.into())]);
                        words::get("customise.export_failed").to_string()
                    }
                });
                cx.notify();
            });
        }));
    }

    /// Back to the person's own setup after a safe start.
    pub fn open_held(&mut self, cx: &mut Context<Self>) {
        let Some(held) = self.held.take() else { return };
        self.undo.clear();
        self.setup = held;
        self.settle(true, cx);
    }

    /// Keep the defaults after a safe start: his setup goes in as a version, then the defaults are saved.
    pub fn drop_held(&mut self, cx: &mut Context<Self>) {
        let Some(held) = self.held.take() else { return };
        if let Some(store) = self.store.clone() {
            let keep = prefs::get().history.keep;
            self.chain(move || store.write_version(&held, keep), cx);
        }
        self.save(cx);
        cx.notify();
    }

    /// Read the files again whenever one changes, so a hand edit is drawn at once and shows in the panel.
    pub fn watch(&mut self, cx: &mut Context<Self>) {
        use notify::Watcher as _;
        let Some(dir) = self.store.as_ref().map(|store| store.dir().to_path_buf()) else { return };
        let (tell, told) = smol::channel::bounded(1);
        let watcher = notify::RecommendedWatcher::new(
            move |event: notify::Result<notify::Event>| {
                let ours = event.is_ok_and(|event| event.need_rescan() || event.paths.iter().any(|path| path.file_name().is_some_and(|name| [LAYOUTS_FILE, TOKENS_FILE, words::OVERRIDES_FILE].iter().any(|file| name == *file))));
                if ours {
                    let _ = tell.try_send(());
                }
            },
            notify::Config::default().with_follow_symlinks(false),
        );
        let mut watcher = match watcher {
            Ok(watcher) => watcher,
            Err(why) => return crate::log::warn("Customise's files are not watched", [("why", why.to_string().into())]),
        };
        if let Err(why) = std::fs::create_dir_all(&dir).map_err(|why| why.to_string()).and_then(|()| watcher.watch(&dir, notify::RecursiveMode::NonRecursive).map_err(|why| why.to_string())) {
            return crate::log::warn("Customise's files are not watched", [("why", why.into())]);
        }
        let task = cx.spawn(async move |this, cx| {
            while told.recv().await.is_ok() {
                cx.background_executor().timer(SETTLE).await;
                if this.update(cx, |this, cx| this.reread(cx)).is_err() {
                    break;
                }
            }
        });
        self.watching = Some((watcher, task));
    }

    /// Read the three files and take in what changed in them by hand.
    pub fn reread(&mut self, cx: &mut Context<Self>) {
        let Some(store) = self.store.clone() else { return };
        let read = cx.background_executor().spawn(async move { store.parts() });
        cx.spawn(async move |this, cx| {
            let parts = read.await;
            let _ = this.update(cx, |this, cx| this.hand_edited(parts, cx));
        })
        .detach();
    }

    /// The files as he left them. A change is drawn and can be undone; a file that does not read keeps what was
    /// drawn and is named in the panel. While a safe start holds his setup, the fix goes to what is held.
    fn hand_edited(&mut self, parts: Parts, cx: &mut Context<Self>) {
        if self.pending > 0 {
            return;
        }
        let base = self.held.as_ref().unwrap_or(&self.setup);
        let (found, unread) = parts.over(base);
        self.unread = unread;
        if let Some(held) = self.held.as_mut() {
            *held = found;
        } else if found != self.setup {
            let moved = found.layouts.current().dock != self.setup.layouts.current().dock;
            self.undo.push(std::mem::replace(&mut self.setup, found));
            self.apply(cx);
            if moved {
                cx.emit(Change::Load(self.setup.layouts.current().dock.clone()));
            }
        }
        cx.notify();
    }

    fn change(&mut self, edit: impl FnOnce(&mut Setup), cx: &mut Context<Self>) {
        let before = self.setup.clone();
        edit(&mut self.setup);
        let moved = before.layouts.current().dock != self.setup.layouts.current().dock;
        self.commit(before, moved, cx);
    }

    /// `before` onto the undo list, then draw and save. `load` puts the layout in force into the dock, which
    /// a change the dock made itself does not need.
    fn commit(&mut self, before: Setup, load: bool, cx: &mut Context<Self>) {
        if before == self.setup {
            return;
        }
        self.undo.push(before);
        let extra = self.undo.len().saturating_sub(prefs::get().history.keep);
        self.undo.drain(..extra);
        self.said = None;
        self.settle(load, cx);
    }

    fn settle(&mut self, load: bool, cx: &mut Context<Self>) {
        self.apply(cx);
        if load {
            cx.emit(Change::Load(self.setup.layouts.current().dock.clone()));
        }
        self.save(cx);
        cx.notify();
    }

    /// The words and values in force, drawn by every window from the next frame.
    fn apply(&mut self, cx: &mut Context<Self>) {
        words::set_overrides(&self.setup.words);
        let looks = Looks::work_out(cx.look(), &self.setup.tokens);
        cx.set_global(looks);
        cx.refresh_windows();
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        if self.held.is_some() {
            return;
        }
        let Some(store) = self.store.clone() else { return };
        let setup = self.setup.clone();
        let unread = self.unread.clone();
        let keep = prefs::get().history.keep;
        self.chain(move || store.write(&setup, keep, &unread), cx);
    }

    /// Run `write` off the main thread once the writes before it are done, so the newest change lands last,
    /// and say so if it fails.
    fn chain(&mut self, write: impl FnOnce() -> Result<(), String> + Send + 'static, cx: &mut Context<Self>) {
        let before = self.saving.take();
        self.pending += 1;
        self.saving = Some(cx.spawn(async move |this, cx| {
            if let Some(before) = before {
                before.await;
            }
            let written = cx.background_executor().spawn(async move { write() }).await;
            let _ = this.update(cx, |this, cx| {
                this.pending -= 1;
                if let Err(why) = written {
                    crate::log::warn("a Customise change was not saved", [("why", why.into())]);
                    this.said = Some(words::get("customise.not_saved").to_string());
                    cx.notify();
                }
            });
        }));
    }
}

/// `element`, drawn with its word `id`: while Customise is on, pressing it opens the rename popover.
pub fn renameable(element: Stateful<Div>, id: &'static str, look: &Look, cx: &App) -> Stateful<Div> {
    let Some(handle) = handle(cx).filter(|handle| handle.read(cx).on) else { return element };
    let tint = look.color(token::ACCENT_FAINT);
    element.cursor_pointer().rounded(look.length(token::RADIUS_SM)).hover(move |style| style.bg(tint)).on_click(move |event, window, cx| {
        cx.stop_propagation();
        handle.update(cx, |this, cx| this.open_rename(id, event.position(), window, cx));
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> Store {
        let dir = std::env::temp_dir().join(format!("armada-mac-customise-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Store::in_folder(dir)
    }

    fn setup_of(store: &Store) -> Setup {
        store.read().0
    }

    #[test]
    fn an_empty_folder_reads_as_shipped_and_a_setup_written_reads_back() {
        let store = scratch("round");
        assert_eq!(setup_of(&store), Setup::shipped());
        let mut setup = Setup::shipped();
        setup.layouts.next();
        setup.tokens.layer_mut(Some("rail")).insert("--accent".into(), "#FFFFFF".into());
        setup.words.insert("rail.voyages".into(), "Trips".into());
        store.write(&setup, 50, &Unread::new()).expect("the setup is written");
        assert_eq!(store.read(), (setup, Unread::new()));
    }

    #[test]
    fn a_file_that_does_not_read_keeps_what_was_drawn_names_its_line_and_is_not_written_over() {
        let store = scratch("unread");
        store.write(&Setup::shipped(), 50, &Unread::new()).expect("the setup is written");
        let broken = "--accent = \"#FFFFFF\"\nthis line is not TOML\n";
        std::fs::write(store.dir().join(TOKENS_FILE), broken).expect("his edit is written");
        let mut drawn = Setup::shipped();
        drawn.tokens.everywhere.insert("--accent".into(), "#000000".into());
        let (found, unread) = store.parts().over(&drawn);
        assert_eq!(found.tokens, drawn.tokens);
        assert!(unread[TOKENS_FILE].contains("line 2"), "{}", unread[TOKENS_FILE]);
        store.write(&found, 50, &unread).expect("the rest is written");
        assert_eq!(std::fs::read_to_string(store.dir().join(TOKENS_FILE)).expect("his file is there"), broken);
    }

    #[test]
    fn versions_keep_only_the_newest() {
        let store = scratch("versions");
        for _ in 0..5 {
            store.write(&Setup::shipped(), 3, &Unread::new()).expect("the setup is written");
        }
        assert_eq!(store.versions().len(), 3);
    }

    #[gpui::test]
    fn a_change_is_drawn_saved_and_undone(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            crate::look::init(cx);
        });
        let store = scratch("undo");
        let customise = cx.new(|cx| Customise::new(Some(store.clone()), Setup::shipped(), None, Unread::new(), cx));
        customise.update(cx, |this, cx| this.rename("rail.voyages", "Trips", cx));
        assert_eq!(words::get("rail.voyages"), "Trips");
        customise.update(cx, |this, cx| this.next_layout(cx));
        cx.run_until_parked();
        assert_eq!(setup_of(&store).layouts.current().name, "Wide");
        assert_eq!(setup_of(&store).words.get("rail.voyages").map(String::as_str), Some("Trips"));
        customise.update(cx, |this, cx| this.undo(cx));
        customise.update(cx, |this, cx| this.undo(cx));
        cx.run_until_parked();
        assert_eq!(words::get("rail.voyages"), "Voyages");
        assert_eq!(setup_of(&store), Setup::shipped());
        assert!(!customise.read_with(cx, |this, _| this.can_undo()));
    }

    #[gpui::test]
    fn a_hand_edit_is_drawn_and_undone(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            crate::look::init(cx);
        });
        let store = scratch("hand");
        let customise = cx.new(|cx| Customise::new(Some(store.clone()), Setup::shipped(), None, Unread::new(), cx));
        std::fs::create_dir_all(store.dir()).expect("the folder is made");
        std::fs::write(store.dir().join(words::OVERRIDES_FILE), "[bar]\npost = \"Send\"\n").expect("his edit is written");
        customise.update(cx, |this, cx| this.reread(cx));
        cx.run_until_parked();
        assert_eq!(words::get("bar.post"), "Send");
        customise.update(cx, |this, cx| this.undo(cx));
        cx.run_until_parked();
        assert_eq!(words::get("bar.post"), "Post");
        assert_eq!(setup_of(&store).words.get("bar.post"), None);
    }

    #[gpui::test]
    fn a_safe_start_writes_nothing_until_the_defaults_are_kept(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            crate::look::init(cx);
        });
        let store = scratch("safe");
        let mut mine = Setup::shipped();
        mine.words.insert("bar.post".into(), "Send".into());
        store.write(&mine, 50, &Unread::new()).expect("his setup is written");
        let customise = cx.new(|cx| Customise::new(Some(store.clone()), Setup::shipped(), Some(mine.clone()), Unread::new(), cx));
        customise.update(cx, |this, cx| this.next_layout(cx));
        cx.run_until_parked();
        assert_eq!(setup_of(&store), mine, "his files stay as they were");
        customise.update(cx, |this, cx| this.drop_held(cx));
        cx.run_until_parked();
        assert_eq!(setup_of(&store).words.get("bar.post"), None);
        let newest_but_one = store.versions().into_iter().rev().nth(1).expect("his setup is a version");
        let kept: Setup = toml::from_str(&std::fs::read_to_string(newest_but_one).expect("the version reads")).expect("a setup");
        assert_eq!(kept, mine);
    }
}
