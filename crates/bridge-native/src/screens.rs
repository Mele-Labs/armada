//! The doors into the two screens that sit above the rest of the app: the open Job's view and the Start-a-Job sheet. A
//! screen below them opens, drives or holds one only through a door here, and never names either. Each hands its doors
//! in as it binds (`Doors`); a door not handed in yet does nothing, and one that answers says so.
//!
//! What a door carries is plain data, kept here beside it: what a mod's panel and a Story ask of whoever hosts them,
//! and who is told which Job comes on screen.

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui::{AnyView, App, Entity, FocusHandle, KeyDownEvent, Pixels, Point, SharedString, Subscription, Window};

use crate::fleet::FleetConnection;
use crate::jobs::{JobsList, JobsScreen};
use crate::keymap::Act;
use crate::queued::QueuedIdea;

/// The open Job's view as the Jobs screen holds it: drawn as a view, and handed the acts the screen passes on.
pub(crate) trait JobArea {
    fn view(&self) -> AnyView;
    /// Its count of draws, which the screen's cache of it reads.
    fn drawn(&self, cx: &App) -> Rc<Cell<u64>>;
    /// Draw it again: what moves the screen moves the open Job.
    fn redraw(&self, cx: &mut App);
    /// Whether the Review panel it holds is up.
    fn review_up(&self, cx: &App) -> bool;
    /// The voice Talk hears with, which the sheet hears with too.
    fn voice(&self, cx: &App) -> crate::voice::Engine;
    fn teach_row(&self, text: String, window: &mut Window, cx: &mut App);
    fn close_review(&self, window: &mut Window, cx: &mut App);
    fn to_composer(&self, window: &mut Window, cx: &mut App);
    /// ⌘J: true where the open Job took it.
    fn side_chat_act(&self, act: &Act, window: &mut Window, cx: &mut App) -> bool;
    /// A key that arranges the open Job's panes: true where it took it.
    fn pane_act(&self, act: &Act, window: &mut Window, cx: &mut App) -> bool;
    /// A toolbelt act's key, from anywhere on the deck: true where it took it.
    fn tile_key(&self, event: &KeyDownEvent, window: &mut Window, cx: &mut App) -> bool;
}

/// A screen above, made for one below to host: drawn as a view, where the keys go in it, and what it says heard for as
/// long as this is kept.
pub(crate) struct Hosted {
    pub view: AnyView,
    pub focus: FocusHandle,
    pub heard: Subscription,
}

/// What a mod's panel asks of the surface that hosts it.
#[derive(Clone, Debug, PartialEq)]
pub enum ModPanelAsked {
    /// Its close was pressed, or Esc: the host takes it away.
    Close,
    /// A Job opened from it, Change it's or the one that made the mod: the host gets out of the way.
    OpenedJob,
}

/// Opens a Job in the Job view, with words kept in its message box where there are some, and names a Job by its id. Set
/// by the Job view.
#[derive(Clone)]
pub struct OpenJobFrom(pub Rc<dyn Fn(String, Option<String>, &mut App)>, pub Rc<dyn Fn(&str, &App) -> Option<String>>);

impl gpui::Global for OpenJobFrom {}

/// What a Story tells whoever holds it.
pub enum StoryEvent {
    /// Esc, with nothing in the tab left to put away: the keys go back to where the tab was opened from.
    Escape,
    /// A feature opened from a row of the tab. A tab inside an overlay says this, and so does one a Job view holds in its panes, which opens the page as a tab.
    Feature { slug: String, title: String },
    /// A pull request row opened: its commits are wanted.
    ReadPull { number: u64 },
    /// A press on a pull request, or on one of its commits: the Pull Requests tab opens on it.
    OpenPull { number: u64, commit: Option<(String, String)> },
    /// A press on the Job an ask was handed to.
    OpenJob(String),
    /// A press on his doc: it opens in its tab on the Job.
    OpenDoc,
}

/// Told the Job that comes on screen, or none.
#[derive(Clone, Default)]
pub struct JobShown(pub Vec<Rc<dyn Fn(Option<String>, &mut Window, &mut App)>>);

impl gpui::Global for JobShown {}

/// Hear which Job comes on screen, or that none does.
pub fn on_job_shown(hook: impl Fn(Option<String>, &mut Window, &mut App) + 'static, cx: &mut App) {
    cx.default_global::<JobShown>().0.push(Rc::new(hook));
}

type Answered = Result<(), String>;
/// What a host hears from a screen it holds.
pub(crate) type Heard<E> = Rc<dyn Fn(&E, &mut Window, &mut App)>;

/// Every door, as the Job view and the sheet hand them in.
#[derive(Clone, Copy, Default)]
pub(crate) struct Doors {
    // The Job view's.
    pub job_area: Option<fn(Entity<JobsList>, Option<HashMap<String, ipc::JobThread>>, &mut Window, &mut App) -> Rc<dyn JobArea>>,
    pub open_over: Option<fn(&mut Window, &mut App, ipc::ItemRef)>,
    pub choose_to_judge: Option<fn(&mut Window, &mut App)>,
    pub ask_judge_tab: Option<fn(&str, &mut Window, &mut App)>,
    pub ask_judge_choice: Option<fn(&str, &mut Window, &mut App)>,
    pub redraw_job_view: Option<fn(&mut App)>,
    pub hand_over_place: Option<fn(&mut App)>,
    pub listen_scene: Option<fn(&str, &mut App) -> Answered>,
    pub walk_scene: Option<fn(&str, &mut Window, &mut App) -> Answered>,
    pub try_scene: Option<fn(&str, &mut App) -> Answered>,
    pub aim_page: Option<fn(ipc::WalkTarget, bool, &mut App) -> Option<async_channel::Receiver<bool>>>,
    pub select_page: Option<fn(&mut App) -> Option<async_channel::Receiver<bool>>>,
    pub mod_panel: Option<fn(String, Option<Entity<FleetConnection>>, Heard<ModPanelAsked>, &mut Window, &mut App) -> Hosted>,
    pub story: Option<fn(Option<Entity<FleetConnection>>, String, String, Heard<StoryEvent>, &mut Window, &mut App) -> Hosted>,
    // The sheet's.
    pub dispatch_screen: Option<fn(Entity<JobsScreen>, &[ipc::SessionRecord], Option<AnyView>, &mut Window, &mut App) -> (AnyView, FocusHandle)>,
    pub sheet_scene: Option<fn(&str, &mut Window, &mut App) -> Answered>,
    pub start_with: Option<fn(String, &mut App)>,
    pub start_mod: Option<fn(&crate::labels::Drawn, &mut App)>,
    pub report_at: Option<fn(Point<Pixels>, &mut App)>,
    pub snooze_ask: Option<fn(SharedString, SharedString, Option<Point<Pixels>>, &mut App)>,
    pub teach_row: Option<fn(String, &mut App)>,
    pub start_queued: Option<fn(QueuedIdea, &mut App)>,
    pub open_dispatch: Option<fn(&mut App)>,
    pub open_drafted: Option<fn(String, Option<String>, &mut App)>,
    pub open_new_project: Option<fn(&mut App)>,
    pub open_project_members: Option<fn(usize, &mut App)>,
    pub open_build_notes: Option<fn(&mut App)>,
    pub hold_build_notes: Option<fn(ipc::BuildNotes, &mut App)>,
}

impl gpui::Global for Doors {}

fn doors(cx: &App) -> Doors {
    cx.try_global::<Doors>().copied().unwrap_or_default()
}

fn missing(door: &str) -> String {
    format!("no {door} is handed in")
}

// ---- the Job view's doors ----------------------------------------------------------------------

/// The open Job's view for a Jobs screen to hold, on `list`, with a walk's threads where there are some.
pub(crate) fn job_area(list: Entity<JobsList>, threads: Option<HashMap<String, ipc::JobThread>>, window: &mut Window, cx: &mut App) -> Option<Rc<dyn JobArea>> {
    doors(cx).job_area.map(|door| door(list, threads, window, cx))
}

/// The review panel over the screen, on `item`.
pub(crate) fn open_over(window: &mut Window, cx: &mut App, item: ipc::ItemRef) {
    if let Some(door) = doors(cx).open_over {
        door(window, cx, item);
    }
}

/// Judge, from the palette: the Job view's choice of what to judge.
pub(crate) fn choose_to_judge(window: &mut Window, cx: &mut App) {
    if let Some(door) = doors(cx).choose_to_judge {
        door(window, cx);
    }
}

/// The Judge tab of Job `job`.
pub(crate) fn ask_judge_tab(job: &str, window: &mut Window, cx: &mut App) {
    if let Some(door) = doors(cx).ask_judge_tab {
        door(job, window, cx);
    }
}

/// The judge's choice on Job `job`.
pub(crate) fn ask_judge_choice(job: &str, window: &mut Window, cx: &mut App) {
    if let Some(door) = doors(cx).ask_judge_choice {
        door(job, window, cx);
    }
}

/// The Job view drawn again, as a run drawn in it grows.
pub(crate) fn redraw_job_view(cx: &mut App) {
    if let Some(door) = doors(cx).redraw_job_view {
        door(cx);
    }
}

/// Where the Job view stands now, held for the screen a walk's reopen builds next.
pub(crate) fn hand_over_place(cx: &mut App) {
    if let Some(door) = doors(cx).hand_over_place {
        door(cx);
    }
}

/// A walk's listening scene, played on the Job view.
pub(crate) fn listen_scene(name: &str, cx: &mut App) -> Answered {
    let door = doors(cx).listen_scene.ok_or_else(|| missing("Job view"))?;
    door(name, cx)
}

/// A walk's scene of the review sheet.
pub(crate) fn walk_scene(name: &str, window: &mut Window, cx: &mut App) -> Answered {
    let door = doors(cx).walk_scene.ok_or_else(|| missing("Job view"))?;
    door(name, window, cx)
}

/// A walk's scene of a Ready to try card: what Fleet says of its steps once Try it was pressed.
pub(crate) fn try_scene(name: &str, cx: &mut App) -> Answered {
    let door = doors(cx).try_scene.ok_or_else(|| missing("Job view"))?;
    door(name, cx)
}

/// A walk's step aimed into the page in front: whether it found, and pressed where asked, the element. None where no page
/// is open.
pub(crate) fn aim_page(target: ipc::WalkTarget, press: bool, cx: &mut App) -> Option<async_channel::Receiver<bool>> {
    doors(cx).aim_page.and_then(|door| door(target, press, cx))
}

/// The words of what the last aim found, selected in the page in front.
pub(crate) fn select_page(cx: &mut App) -> Option<async_channel::Receiver<bool>> {
    doors(cx).select_page.and_then(|door| door(cx))
}

/// A mod's panel on mod `name`, with what it asks heard by `asked`.
pub(crate) fn mod_panel(name: String, fleet: Option<Entity<FleetConnection>>, asked: Heard<ModPanelAsked>, window: &mut Window, cx: &mut App) -> Option<Hosted> {
    doors(cx).mod_panel.map(|door| door(name, fleet, asked, window, cx))
}

/// The Story of Job `job` at the ask `ask`, read from `fleet` or the mock with none, with what it says heard by `heard`.
pub(crate) fn story(fleet: Option<Entity<FleetConnection>>, job: String, ask: String, heard: Heard<StoryEvent>, window: &mut Window, cx: &mut App) -> Option<Hosted> {
    doors(cx).story.map(|door| door(fleet, job, ask, heard, window, cx))
}

// ---- the sheet's doors ---------------------------------------------------------------------------

/// The screen the sheet is made from, over `jobs` and, where given, over `under`: the screen, and the focus its keys sit
/// within.
pub(crate) fn dispatch_screen(jobs: Entity<JobsScreen>, records: &[ipc::SessionRecord], under: Option<AnyView>, window: &mut Window, cx: &mut App) -> Option<(AnyView, FocusHandle)> {
    doors(cx).dispatch_screen.map(|door| door(jobs, records, under, window, cx))
}

/// A walk's scene of the sheet's screen.
pub(crate) fn sheet_scene(name: &str, window: &mut Window, cx: &mut App) -> Answered {
    let door = doors(cx).sheet_scene.ok_or_else(|| missing("Start-a-Job sheet"))?;
    door(name, window, cx)
}

/// The palette's start row: the sheet opens holding the words typed.
pub(crate) fn start_with(words: String, cx: &mut App) {
    if let Some(door) = doors(cx).start_with {
        door(words, cx);
    }
}

/// Mod on a point menu: a Mod Job is started, told what was pressed.
pub(crate) fn start_mod(pressed: &crate::labels::Drawn, cx: &mut App) {
    if let Some(door) = doors(cx).start_mod {
        door(pressed, cx);
    }
}

/// Report on a point menu: a note begins on what is under `at`.
pub(crate) fn report_at(at: Point<Pixels>, cx: &mut App) {
    if let Some(door) = doors(cx).report_at {
        door(at, cx);
    }
}

/// Snooze: the presets' menu opens at `at`, or near the top of the window.
pub(crate) fn snooze_ask(job: SharedString, title: SharedString, at: Option<Point<Pixels>>, cx: &mut App) {
    if let Some(door) = doors(cx).snooze_ask {
        door(job, title, at, cx);
    }
}

/// Teach on a Job's row: the Teach box opens on the row's words.
pub(crate) fn teach_row(text: String, cx: &mut App) {
    if let Some(door) = doors(cx).teach_row {
        door(text, cx);
    }
}

/// A queued idea started from its row.
pub(crate) fn start_queued(idea: QueuedIdea, cx: &mut App) {
    if let Some(door) = doors(cx).start_queued {
        door(idea, cx);
    }
}

/// The deck's `d`: the sheet opens on the draft as it stands.
pub(crate) fn open_dispatch(cx: &mut App) {
    if let Some(door) = doors(cx).open_dispatch {
        door(cx);
    }
}

/// A red main's Dispatch a new Job: the sheet opens on the brief, with its repository chosen.
pub(crate) fn open_drafted(request: String, repository: Option<String>, cx: &mut App) {
    if let Some(door) = doors(cx).open_drafted {
        door(request, repository, cx);
    }
}

/// The switcher's New project.
pub(crate) fn open_new_project(cx: &mut App) {
    if let Some(door) = doors(cx).open_new_project {
        door(cx);
    }
}

/// The switcher's Members, on the project at `at`.
pub(crate) fn open_project_members(at: usize, cx: &mut App) {
    if let Some(door) = doors(cx).open_project_members {
        door(at, cx);
    }
}

/// The switcher's In this build.
pub(crate) fn open_build_notes(cx: &mut App) {
    if let Some(door) = doors(cx).open_build_notes {
        door(cx);
    }
}

/// The running build's notes, as Fleet last said them.
pub(crate) fn hold_build_notes(notes: ipc::BuildNotes, cx: &mut App) {
    if let Some(door) = doors(cx).hold_build_notes {
        door(notes, cx);
    }
}
