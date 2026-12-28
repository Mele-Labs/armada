//! The screen a dispatch is made from: the Jobs screen with the dispatch sheet and the annotation
//! layer over it. It opens the sheet on ⌘N (`new_job`) and on what the
//! title bar asks (`Search`, and `Dispatch` from the narrow menu), and answers the sheet's and the
//! layer's asks. **A walk answers them by scene** (`scene`), the way the title bar's walk changes
//! its face: Fleet is not on the other end, so a step names the answer it wants.

use std::cell::Cell;
use std::rc::Rc;

use std::time::Duration;

use gpui::{
    canvas, div, prelude::*, AnyView, AnyWindowHandle, App, Bounds, Context, Entity, FocusHandle, Global, Pixels, SharedString,
    Subscription, Task, WeakEntity, Window,
};
use ipc::{SessionId, SessionRecord, SessionTag, TagKind};

use super::face::Face;
use super::live;
use super::scenes;
use super::sheet::{Asked, DispatchSheet};
use crate::annotate::{self, Layer, Shoot, Toggle};
use crate::jobs::JobsScreen;
use crate::keymap::Act;
use crate::terminal::shells::{Place, Start};
use crate::titlebar::{self, Asked as BarAsked, AskedSink};

pub struct DispatchScreen {
    jobs: Entity<JobsScreen>,
    /// What the sheet stands over: the Jobs screen, or the Cockpit that holds it.
    under: AnyView,
    sheet: Entity<DispatchSheet>,
    /// The New project sheet, which the title bar's switcher opens over the window.
    new_project: Entity<crate::new_project::NewProjectSheet>,
    /// The In this build sheet: it opens on its own for a preview build with notes, and from the switcher.
    build_notes: Entity<crate::build_notes::BuildNotesSheet>,
    /// The presets' menu and the Custom sheet, which every door to Snooze asks for.
    snooze: Entity<crate::snooze::Snooze>,
    layer: Option<Entity<Layer>>,
    /// Where the notes are kept, once something says.
    kept_in: Option<std::path::PathBuf>,
    /// The repositories Fleet serves, as the sheet's chips name them, while the window is on a live Fleet.
    served: Vec<live::Served>,
    models: Option<ipc::ModelChoices>,
    models_asked: bool,
    /// Fleet's settings stamp when the models were last asked for: it goes up when they change.
    models_stamp: u64,
    /// What Fleet last read of the words that tag a Job, and the reads out for the repository and for the wait.
    wait_read: Option<WaitRead>,
    read_task: Option<Task<()>>,
    meaning_task: Option<Task<()>>,
    wait_task: Option<Task<()>>,
    pub within: FocusHandle,
    area: Rc<Cell<Option<Bounds<Pixels>>>>,
    _subs: Vec<Subscription>,
}

/// The words and picks a Job's Start is made from.
#[derive(Clone)]
struct Begin {
    words: String,
    repository: String,
    /// The project of the row picked, by Fleet's id.
    project: Option<String>,
    /// The workflow the sentence's kind starts on, empty for a talk Job; none for plain words.
    workflow: Option<String>,
    harness: Option<String>,
    model: Option<String>,
    effort: Option<String>,
    held: bool,
}

/// The first message of a Job started from the sheet: its words and tags, with the files and sketches the request holds.
fn first_message(text: String, mentions: Vec<SessionTag>, files: Vec<crate::job_view::composer::Attached>, drawn: &[crate::sketch::DrawnSketch]) -> ipc::DispatchMessage {
    let sketches = drawn.iter().map(|one| ipc::SentSketch { id: one.id.clone(), title: one.title.clone() }).collect();
    let attachments = crate::job_view::composer::encoded_files(files).into_iter().chain(drawn.iter().map(crate::sketch_png::upload)).collect();
    ipc::DispatchMessage { text, attachments, mentions, sketches }
}

/// The first message's tags: the Job the words name, where nothing waits on it, then the tools picked from the +.
fn first_mentions(named: Option<SessionTag>, tools: Vec<SessionTag>) -> Vec<SessionTag> {
    named.into_iter().chain(tools).collect()
}

/// Fleet's reading of the words that tag `job`, as it came: the sentence is drawn from it and the hand over it.
struct WaitRead {
    job: String,
    words: String,
    reading: ipc::WaitReading,
}

/// How long the words stay still before the repository is read, and before the wait is.
const READ_REPOSITORY_AFTER: Duration = Duration::from_millis(250);
/// How long typing in a feature blank rests before Fleet is asked what the words are about.
const READ_MEANING_AFTER: Duration = Duration::from_millis(250);
const READ_WAIT_AFTER: Duration = Duration::from_millis(400);

/// What the window is scoped to: a project, by Fleet's id, with the names of the repositories it holds in the
/// order its members name them, or one repository in no project, with no id. `None` on All.
pub(crate) fn scope(cx: &App) -> Option<(Option<SharedString>, Vec<SharedString>)> {
    scope_of(&titlebar::live(cx)?.read(cx).face)
}

/// [`scope`] of a bar's face.
fn scope_of(face: &titlebar::Face) -> Option<(Option<SharedString>, Vec<SharedString>)> {
    let Some(project) = face.scoped_to() else {
        return face.chosen.and_then(|at| face.repositories.get(at)).map(|one| (None, vec![one.name.clone()]));
    };
    let mut names: Vec<SharedString> = Vec::new();
    for member in &project.members {
        if let Some(one) = face.repositories.get(member.repository) {
            if !names.contains(&one.name) {
                names.push(one.name.clone());
            }
        }
    }
    Some((Some(project.id.clone()), names))
}

/// His projects as the title bar's picker lists them, each with its repositories, for the sheet's picker: his own,
/// then the copies of another Mac's, each saying the Mac it is from.
fn projects(cx: &App) -> Vec<live::Listed> {
    titlebar::live(cx).map_or_else(Vec::new, |bar| {
        let face = &bar.read(cx).face;
        let macs = crate::pairing::macs(cx);
        let own = live::projects_of(&face.projects, &face.repositories).into_iter().map(|one| (one, None));
        let copies = face.copies.iter().map(|copy| (live::project_repositories(&copy.project, &face.repositories), Some(titlebar::from_said(macs, &copy.mac).into())));
        own.chain(copies).collect()
    })
}

/// Where ⌘T starts a Job and the project it starts for, from the repository the sheet's picker named and what the
/// window is scoped to. A project's Job is sent with the project's id, so it stands under it; none where the window is
/// on All or one repository. A project that holds several repositories starts in its first, none having been picked.
fn terminal_place(picked: Option<String>, scoped: Option<(Option<SharedString>, Vec<SharedString>)>) -> Option<(Place, Option<String>)> {
    let (project, names) = scoped.unwrap_or_default();
    // A project of several repositories, none picked: the first, as ⌘T has always started it.
    let place = picked.or_else(|| names.first().map(|name| name.to_string()))?;
    Some((Place::Repository(place), project.map(|id| id.to_string())))
}

/// A dispatch of notes Fleet stopped partway through: Fleet may have made the Job before it stopped, and the layer
/// still holds the notes, so the toast says both.
fn stopped_mid_start(why: crate::refusal::Failed) -> crate::refusal::Failed {
    match why {
        crate::refusal::Failed::Unanswered(said) if said == crate::transport::STOPPED => {
            crate::refusal::Failed::Unanswered(format!("{said}. The Job may have started; the notes are still held"))
        }
        other => other,
    }
}

/// Where ⌘T would start a Job, as the card under the sheet names it: the project the title bar is scoped
/// to, else its repository, else the place one last started. None where ⌘T cannot start one.
fn here_name(cx: &App) -> Option<SharedString> {
    if !crate::terminal::shells::starts(cx) {
        return None;
    }
    let bar = titlebar::live(cx);
    let named = bar.and_then(|bar| {
        let face = &bar.read(cx).face;
        match face.scoped_to() {
            Some(project) => Some(project.name.clone()),
            None => face.chosen.and_then(|at| face.repositories.get(at)).map(|one| one.name.clone()),
        }
    });
    named.or_else(|| {
        crate::terminal::start::kept_place(cx).map(|place| match place {
            Place::Repository(name) => name.into(),
            Place::Folder(path) => std::path::Path::new(&path).file_name().map_or(path.clone(), |name| name.to_string_lossy().into_owned()).into(),
        })
    })
}

/// The screen in front, for a walk to move between scenes.
struct Live(WeakEntity<DispatchScreen>, AnyWindowHandle);

impl Global for Live {}

pub fn live(cx: &App) -> Option<Entity<DispatchScreen>> {
    cx.try_global::<Live>().and_then(|live| live.0.upgrade())
}

/// ⌘N, ⌥A, ⌥⌘A and ⌥⌘S, from any focus: the keys are bound with no context, so a bar popup, a menu or
/// nothing at all holding the keys does not lose them. Each reaches the screen in front.
pub fn bind(cx: &mut App) {
    cx.on_action(|key: &Act, cx: &mut App| {
        if key.is("new_terminal_job") {
            if !crate::terminal::shells::starts(cx) {
                return;
            }
            return reach(cx, |this, window, cx| {
                let picked = this.sheet.read(cx).is_open().then(|| this.sheet.read(cx).named_row()).flatten();
                this.new_terminal(picked, window, cx)
            });
        }
        let add = match key.id {
            "new_job" => "",
            "dispatch_after" => "@",
            // Not the screen's: the key goes on to whatever else listens.
            _ => return cx.propagate(),
        };
        reach(cx, move |this, window, cx| this.open_sheet(add, window, cx));
    });
    // ⌘Y redoes in the request's box, as ⇧⌘Z does, which the box binds itself.
    cx.bind_keys([gpui::KeyBinding::new("cmd-y", gpui_component::input::Redo, Some("dispatch > Input"))]);
    cx.on_action(|_: &Toggle, cx: &mut App| reach(cx, |this, window, cx| this.toggle_layer(window, cx)));
    cx.on_action(|_: &Shoot, cx: &mut App| reach(cx, |this, window, cx| this.shoot_layer(window, cx)));
    hand_in(cx);
}

/// The sheet's doors, for the screens below it (`crate::screens`).
pub fn hand_in(cx: &mut App) {
    let doors = cx.default_global::<crate::screens::Doors>();
    doors.dispatch_screen = Some(made);
    doors.sheet_scene = Some(walk_scene);
    doors.start_with = Some(start_with);
    doors.start_mod = Some(start_mod);
    doors.report_at = Some(report_at);
    doors.snooze_ask = Some(snooze_ask);
    doors.teach_row = Some(teach_row);
    doors.start_queued = Some(start_queued);
    doors.open_dispatch = Some(open_dispatch);
    doors.open_drafted = Some(open_drafted);
    doors.open_new_project = Some(open_new_project);
    doors.open_project_members = Some(open_project_members);
    doors.open_build_notes = Some(open_build_notes);
    doors.hold_build_notes = Some(hold_build_notes);
}

/// The screen the sheet is made from, over `jobs` and, where given, over `under`, and the focus its keys sit within.
fn made(jobs: Entity<JobsScreen>, records: &[SessionRecord], under: Option<AnyView>, window: &mut Window, cx: &mut App) -> (AnyView, FocusHandle) {
    let screen = cx.new(|cx| {
        let screen = DispatchScreen::new(jobs, records, window, cx);
        match under {
            Some(under) => screen.over(under),
            None => screen,
        }
    });
    let within = screen.read(cx).within.clone();
    (screen.into(), within)
}

/// A walk's scene of the screen in front.
fn walk_scene(name: &str, window: &mut Window, cx: &mut App) -> Result<(), String> {
    let screen = live(cx).ok_or_else(|| "no dispatch screen is drawn yet".to_string())?;
    screen.update(cx, |screen, cx| screen.scene(name, window, cx))
}

/// The palette's start row: the sheet opens holding the words typed (`one-bar.tsx`).
pub fn start_with(words: String, cx: &mut App) {
    crate::drafts::keep(super::sheet::KEEP_REQUEST, &words, cx);
    reach(cx, move |this, window, cx| {
        this.open_sheet("", window, cx);
    });
}

/// Mod on a point menu: a Mod Job is started, told what was pressed (`mod-job.ts` `startModJob`).
pub fn start_mod(pressed: &crate::labels::Drawn, cx: &mut App) {
    let Some(screen) = live(cx) else { return };
    let jobs = screen.read(cx).jobs.clone();
    let list = jobs.read(cx).list.clone();
    let port = list.read(cx).fleet().and_then(|fleet| fleet.read(cx).held().port());
    let name = crate::point::name_of(pressed);
    let role = crate::capture::role_word(pressed.role).unwrap_or("element");
    let note = ipc::SessionNote {
        said: String::new(),
        address: "bridge-native://jobs".into(),
        note_id: None,
        place: ipc::NotePlace {
            selector: format!("{role} \"{}\"", pressed.name),
            element: ipc::NoteElement { tag: role.to_string(), text: pressed.name.to_string(), label: Some(pressed.name.to_string()) },
            location: "bridge-native://jobs".into(),
            ..ipc::NotePlace::default()
        },
        state: ipc::NoteState::default(),
        crop: None,
        job: Vec::new(),
    };
    let start = ipc::StartModSession { title: Some(format!("Mod {name}")), model: None, effort: None, aim: None, note: Some(note), said: None, from_job: None, from_tab: None };
    crate::jobs::send(port, "/mods/session", ipc::encode(&start).map_err(|why| format!("{why:?}")), cx);
}

/// The deck's `d`: the sheet opens on the draft as it stands.
pub fn open_dispatch(cx: &mut App) {
    reach(cx, move |this, window, cx| this.open_sheet("", window, cx));
}

/// A red main's Dispatch a new Job: the sheet opens on the brief, with its repository chosen
/// (`useFixChoice`, `merge-line.tsx`).
pub fn open_drafted(request: String, repository: Option<String>, cx: &mut App) {
    reach(cx, move |this, window, cx| {
        this.open_sheet(&request, window, cx);
        if let Some(repository) = &repository {
            this.sheet.update(cx, |sheet, cx| sheet.pick_repository(repository, cx));
        }
    });
}

/// Teach on a Job's row: the Teach box opens on the row's words.
pub fn teach_row(text: String, cx: &mut App) {
    reach(cx, move |this, window, cx| this.jobs.update(cx, |jobs, cx| jobs.teach_row(text, window, cx)));
}

/// Report on a point menu: the annotation layer wakes and begins a note on what is under `at`.
pub fn report_at(at: gpui::Point<Pixels>, cx: &mut App) {
    reach(cx, move |this, window, cx| {
        if let Some(layer) = &this.layer {
            layer.update(cx, |layer, cx| layer.report_at(at, window, cx));
        }
    });
}

/// The switcher's New project: its sheet opens over the window, on what was typed last time.
pub fn open_new_project(cx: &mut App) {
    reach(cx, |this, window, cx| this.new_project.update(cx, |sheet, cx| sheet.show(window, cx)));
}

/// The switcher's Members: the New project sheet opens on the project, filled in, to edit.
pub fn open_project_members(at: usize, cx: &mut App) {
    reach(cx, move |this, window, cx| {
        let Some(bar) = titlebar::live(cx) else { return };
        let Some(id) = bar.read(cx).face.projects.get(at).map(|project| project.id.to_string()) else { return };
        this.new_project.update(cx, |sheet, cx| sheet.show_edit(&id, window, cx));
    });
}

/// The switcher's In this build: the sheet of the running build's notes opens again.
pub fn open_build_notes(cx: &mut App) {
    reach(cx, |this, window, cx| this.build_notes.update(cx, |sheet, cx| sheet.show(window, cx)));
}

/// The sheet of the running build's notes, open on the note of this offer's branch and tip, as a card that names
/// the offer asks.
pub fn open_build_note(branch: String, tip: String, cx: &mut App) {
    let key = crate::build_notes::NoteKey { branch, tip };
    reach(cx, move |this, window, cx| this.build_notes.update(cx, |sheet, cx| sheet.show_note(key, window, cx)));
}

/// The notes of the running build, as Fleet last said them: the sheet holds them, and opens on its own for a build
/// it has not opened for.
pub fn hold_build_notes(notes: ipc::BuildNotes, cx: &mut App) {
    reach(cx, move |this, window, cx| this.build_notes.update(cx, |sheet, cx| sheet.offer(notes, window, cx)));
}

/// Snooze on a Job's menu, a key or the palette: the presets' menu opens at `at`, or near the top of the window
/// where the door has no place to give.
pub fn snooze_ask(job: gpui::SharedString, title: gpui::SharedString, at: Option<gpui::Point<Pixels>>, cx: &mut App) {
    reach(cx, move |this, window, cx| this.snooze.update(cx, |snooze, cx| snooze.ask(job, title, at, window, cx)));
}

/// Run something on the screen in front. A key's handler runs inside a window update, so the work
/// waits until it is over.
/// Start a queued idea from its row in the Jobs list, through the screen that knows the repositories.
pub fn start_queued(idea: crate::queued::QueuedIdea, cx: &mut App) {
    reach(cx, move |this, window, cx| this.start_queued(idea, window, cx));
}

/// How a send of notes ended: into a Job, a new Job with the notes sent, or an idea Fleet kept for later.
enum Sent {
    Into { session: String, title: String },
    Started { session: String, title: String },
    Kept { title: String },
}

fn reach(cx: &mut App, run: impl FnOnce(&mut DispatchScreen, &mut Window, &mut Context<DispatchScreen>) + 'static) {
    let Some(live) = cx.try_global::<Live>() else { return };
    let (me, handle) = (live.0.clone(), live.1);
    cx.defer(move |cx| {
        let _ = handle.update(cx, |_, window, cx| {
            if let Some(me) = me.upgrade() {
                me.update(cx, |this, cx| run(this, window, cx));
            }
        });
    });
}

/// The ring's ink and the number's on a note's picture, from the look in force.
fn notes_ink(cx: &App) -> annotate::live::Ink {
    let look = crate::look::ActiveLook::look(cx);
    let bytes = |name| {
        let rgba = look.color(name).to_rgb();
        [rgba.r, rgba.g, rgba.b, rgba.a].map(|part| (part * 255.).round() as u8)
    };
    annotate::live::Ink(bytes(crate::look::token::ACCENT), bytes(crate::look::token::TEXT_ON_ACCENT))
}

/// The layer over this screen. `seeded` reads back the notes a walk starts with, which a layer read back from
/// its directory finds there instead.
fn new_layer(area: &Rc<Cell<Option<Bounds<Pixels>>>>, targets: Vec<super::face::Offered>, seeded: bool, cx: &mut Context<DispatchScreen>) -> Entity<Layer> {
    cx.new(|cx| {
        let mut layer = Layer::new(Rc::clone(area), targets, cx);
        layer.screen = Some("Jobs".into());
        if seeded {
            layer.read_again(scenes::saved_notes(), cx);
        }
        layer
    })
}

impl DispatchScreen {
    pub fn new(jobs: Entity<JobsScreen>, records: &[SessionRecord], window: &mut Window, cx: &mut Context<Self>) -> Self {
        let face = scenes::rest(records);
        let targets = face.mentions.jobs.clone();
        let sheet = cx.new(|cx| DispatchSheet::new(face, window, cx));
        let area: Rc<Cell<Option<Bounds<Pixels>>>> = Rc::default();
        // The layer is mounted in every build, shipped or not.
        annotate::forget_awake(cx);
        let layer = Some(new_layer(&area, targets, true, cx));
        // On a live Fleet the New project sheet sends to it; a walk's has the mock's answers.
        let wire = match jobs.read(cx).list.read(cx).fleet() {
            Some(fleet) => crate::new_project::wire::Wire::Live(fleet),
            None => crate::new_project::wire::Wire::Mock(Box::new(crate::new_project::wire::Mock::new())),
        };
        let new_project = cx.new(|cx| crate::new_project::NewProjectSheet::new(wire, window, cx));
        let fleet = jobs.read(cx).list.read(cx).fleet();
        let build_notes = cx.new(|cx| crate::build_notes::BuildNotesSheet::new(fleet.clone(), window, cx));
        let list = jobs.read(cx).list.clone();
        let snooze = cx.new(|_| crate::snooze::Snooze::new(list));
        let mut subs = vec![
            cx.subscribe_in(&sheet, window, |this, _, asked: &Asked, window, cx| this.sheet_asked(asked, window, cx)),
            cx.subscribe_in(&new_project, window, |this, _, made: &crate::new_project::Made, window, cx| this.project_made(made, window, cx)),
            cx.subscribe(&new_project, |_, _, edited: &crate::new_project::Edited, cx| {
                if let Some(bar) = titlebar::live(cx) {
                    bar.update(cx, |bar, cx| bar.set_projects(&edited.served, &edited.projects, cx));
                }
            }),
        ];
        if let Some(layer) = &layer {
            subs.push(cx.observe(layer, |_, _, cx| cx.notify()));
        }
        if let Some(fleet) = &fleet {
            subs.push(cx.observe(fleet, |this, fleet, cx| {
                let stamp = fleet.read(cx).held().settings_stamp;
                this.follow_models(stamp, cx);
            }));
        }
        cx.set_global(Live(cx.entity().downgrade(), window.window_handle()));
        // What the title bar asks: the narrow menu's Dispatch opens the sheet. The rest goes to the sink this
        // one stands in front of, the Jobs screen's, which opens its palette on search.
        let handle = window.window_handle();
        let me = cx.entity().downgrade();
        let behind = cx.try_global::<AskedSink>().cloned();
        cx.set_global(AskedSink(Rc::new(move |asked: &BarAsked, cx: &mut App| {
            if matches!(asked, BarAsked::Dispatch) {
                // Deferred: the bar asks from inside its own update, and opening the sheet reads the bar.
                let me = me.clone();
                cx.defer(move |cx| {
                    let _ = handle.update(cx, move |_, window, cx| {
                        if let Some(me) = me.upgrade() {
                            me.update(cx, |this, cx| this.open_sheet("", window, cx));
                        }
                    });
                });
            } else if let Some(behind) = &behind {
                (behind.0)(asked, cx);
            }
        })));
        DispatchScreen { under: jobs.clone().into(), jobs, sheet, new_project, build_notes, snooze, layer, kept_in: None, served: Vec::new(), models: None, models_asked: false, models_stamp: 0, wait_read: None, read_task: None, meaning_task: None, wait_task: None, within: cx.focus_handle(), area, _subs: subs }
    }

    /// The sheet over another screen that holds the Jobs screen it reads, as the Cockpit does.
    pub fn over(mut self, under: AnyView) -> Self {
        self.under = under;
        self
    }

    /// ⌘N and its other doors: the sheet opens on the draft as it stands.
    fn open_sheet(&mut self, add: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.refresh_face(window, cx);
        let here = here_name(cx);
        let voice = self.jobs.read(cx).area().map_or(crate::voice::Engine::Apple, |area| area.voice(cx));
        let live = self.jobs.read(cx).list.read(cx).fleet().is_some();
        let fleet = self.jobs.read(cx).list.read(cx).fleet();
        self.sheet.update(cx, |sheet, _| {
            sheet.set_voice(voice, live);
            sheet.fleet = fleet;
        });
        self.sheet.update(cx, |sheet, cx| sheet.set_here(here, cx));
        self.sheet.update(cx, |sheet, cx| sheet.show(add, window, cx));
        cx.notify();
    }

    /// What the sheet asks. On a live Fleet the acts are posted and the words are read; on mock data nothing is
    /// on the other end, and a walk answers by scene.
    fn sheet_asked(&mut self, asked: &Asked, window: &mut Window, cx: &mut Context<Self>) {
        // The card under the sheet: what ⌘T starts.
        if let Asked::JobHere(picked) = asked {
            self.new_terminal(picked.clone(), window, cx);
            return;
        }
        // A sentence's feature list: Fleet's catalog of the project, or the walks' own.
        if let Asked::ReadFeatures(project) = asked {
            self.read_features(project.clone(), cx);
            return;
        }
        // `@`'s design entries and artifacts: Fleet's, or the walks' own.
        if let Asked::ReadDesign(repository) = asked {
            self.read_design(repository.clone(), cx);
            return;
        }
        if let Asked::ReadArtifacts(project) = asked {
            self.read_artifacts(project.clone(), cx);
            return;
        }
        // The words in a feature blank, read by meaning once they rest.
        if let Asked::ReadMeaning { project, words } = asked {
            self.read_meaning(project.clone(), words.clone(), cx);
            return;
        }
        // Queue for later is kept here, on a live Fleet or not.
        if let Asked::Queue { words, repository, project, model, effort } = asked {
            self.queue_idea(words, repository, project.clone(), model.clone(), effort.clone(), window, cx);
            cx.notify();
            return;
        }
        if self.jobs.read(cx).list.read(cx).fleet().is_some() {
            match asked {
                Asked::ReadRepository(words) => self.read_repository(words.clone(), window, cx),
                Asked::ReadWait { job, words } => self.read_wait(job.clone(), words.clone(), window, cx),
                Asked::Start { words, repository, project, workflow, harness, model, effort, held } => {
                    let begin = Begin { words: words.clone(), repository: repository.clone(), project: project.clone(), workflow: workflow.clone(), harness: harness.clone(), model: model.clone(), effort: effort.clone(), held: *held };
                    self.start_job(begin, window, cx)
                }
                Asked::Queue { .. } | Asked::JobHere(_) | Asked::ReadFeatures(_) | Asked::ReadDesign(_) | Asked::ReadArtifacts(_) | Asked::ReadMeaning { .. } | Asked::Closed => {}
            }
        }
        cx.notify();
    }

    /// ⌘T, New Side Job: a Job where the window is, else where the last one started, with no sheet. With
    /// neither, the sheet opens to be told where.
    /// A row the sheet's picker named starts it in that repository, for that row's project; none, where the title bar is.
    fn new_terminal(&mut self, picked: Option<super::sheet::PickedRow>, window: &mut Window, cx: &mut Context<Self>) {
        // ⌘T over the sheet does what its card does: the sheet shuts first.
        if self.sheet.read(cx).is_open() && here_name(cx).is_some() {
            self.sheet.update(cx, |sheet, cx| sheet.close(window, cx));
        }
        let here = match picked {
            Some(row) => Some((Place::Repository(row.repository), row.project)),
            None => terminal_place(None, scope(cx)),
        };
        let size = crate::terminal::start::size(cx);
        match here.map(|(place, project)| Start { place, size, project }).or_else(|| crate::terminal::start::kept_place(cx).map(|place| Start { place, size, project: None })) {
            Some(start) => self.start_terminal(start, None, window, cx),
            None => self.open_sheet("", window, cx),
        }
    }

    /// A New project was made: the window goes to it, and a Job starts in its first repository as ⌘T starts one,
    /// with the line that says how its work lands over the box.
    fn project_made(&mut self, made: &crate::new_project::Made, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(bar) = titlebar::live(cx) {
            bar.update(cx, |bar, cx| bar.made_project(&made.served, &made.projects, &made.project, cx));
        }
        let Some(repository) = made.repository.clone() else { return };
        let start = Start { place: Place::Repository(repository), size: crate::terminal::start::size(cx), project: Some(made.project.clone()) };
        self.start_terminal(start, made.lands.clone(), window, cx);
    }

    /// Start Fleet's Side Job and open it on its thread, the keys in its message box. A refusal is a toast.
    /// `lands` is the line over its box, for a New project's first Job.
    fn start_terminal(&mut self, start: Start, lands: Option<SharedString>, window: &mut Window, cx: &mut Context<Self>) {
        let place = start.place.clone();
        let mut asked = start;
        // A repository goes to Fleet as its Manifest's id; a walk's has none and keeps the name.
        if let Place::Repository(name) = &place {
            if let Some(id) = self.served.iter().find(|one| one.name == *name).map(|one| one.id.clone()) {
                asked.place = Place::Repository(id.as_str().to_string());
            }
        }
        let task = crate::terminal::start::start(asked, cx);
        cx.spawn_in(window, async move |this, cx| {
            let answer = task.await;
            let _ = this.update_in(cx, |this, window, cx| {
                match answer {
                    Ok(started) => {
                        crate::terminal::start::keep_place(&place, cx);
                        if let Some(line) = lands {
                            crate::new_project::lands_on(&started.job, line, cx);
                        }
                        let list = this.jobs.read(cx).list.clone();
                        list.update(cx, |list, cx| list.open(started.job.clone().into(), cx));
                        // After the Job comes on screen, so the box that takes the keys is its own.
                        window.defer(cx, |window, cx| {
                            let Some(view) = crate::job_view::JobView::live(cx) else { return };
                            view.update(cx, |view, cx| view.onto_thread(window, cx));
                        });
                    }
                    Err(why) => crate::toasts::tell(why, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn fleet_port(&self, cx: &App) -> Option<u16> {
        self.jobs.read(cx).list.read(cx).fleet().and_then(|fleet| fleet.read(cx).held().port())
    }

    /// The sheet's face from what Fleet serves, each time it opens: his projects and the repositories,
    /// narrowed to what the window is scoped to, and the Jobs the `@` menu offers.
    fn refresh_face(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(fleet) = self.jobs.read(cx).list.read(cx).fleet() else { return };
        if self.sheet.read(cx).is_open() {
            return;
        }
        let repositories = fleet.read(cx).held().repositories.clone().unwrap_or_default();
        let port = fleet.read(cx).held().port();
        self.served = live::served(&repositories);
        let keep = scope(cx);
        let jobs = scenes::live(self.jobs.read(cx).list.read(cx).records());
        let keep = keep.as_ref().map(|(project, names)| (project.as_ref(), names.as_slice()));
        let face = live::face_of(&self.served, &projects(cx), keep, jobs, port.is_some(), live::tuning(self.models.as_ref()));
        self.sheet.update(cx, |sheet, cx| {
            // What was picked by hand last time does not stand over a face read again.
            sheet.face.reading = super::face::Reading::Idle;
            sheet.set_face(face, window, cx);
        });
        if !self.models_asked {
            self.read_models(cx);
        }
    }

    /// Fleet said its settings or its models changed: read the models again, the old ones drawn until they are in.
    fn follow_models(&mut self, stamp: u64, cx: &mut Context<Self>) {
        if stamp == self.models_stamp {
            return;
        }
        self.models_stamp = stamp;
        let asked = std::mem::replace(&mut self.models_asked, false);
        // Where the sheet was never opened, its first opening asks.
        if asked || self.models.is_some() {
            self.read_models(cx);
        }
    }

    fn read_models(&mut self, cx: &mut Context<Self>) {
        let Some(port) = self.fleet_port(cx) else { return };
        self.models_asked = true;
        let stamp = self.models_stamp;
        cx.spawn(async move |this, cx| {
            let answer = cx.background_executor().spawn(async move { live::call(port, "/models".into(), None) }).await;
            let _ = this.update(cx, |this, cx| {
                // Fleet's list moved while this was out, and it was asked again.
                if this.models_stamp != stamp {
                    return;
                }
                match answer.and_then(|bytes| ipc::decode::<ipc::ModelChoices>("ModelChoices", &bytes).map_err(|why| why.to_string())) {
                    Ok(models) => {
                        let tuning = live::tuning(Some(&models));
                        this.models = Some(models);
                        this.sheet.update(cx, |sheet, cx| {
                            sheet.face.tuning = tuning;
                            cx.notify();
                        });
                    }
                    Err(_) => this.models_asked = false,
                }
            });
        })
        .detach();
    }

    /// A sentence's feature blanks want the catalog of `project`: read from Fleet off the main thread, or the walks' own on the mock.
    /// A failed read answers with none, so the list holds the kind's own row.
    fn read_features(&mut self, project: String, cx: &mut Context<Self>) {
        let live = self.fleet_port(cx).map(|port| crate::features::wire::library(port, &project, cx));
        cx.spawn(async move |this, cx| {
            let features = match live {
                Some(asked) => asked.await.map(|library| super::story::catalog_of(&library)).unwrap_or_default(),
                None => scenes::features(&project),
            };
            let _ = this.update(cx, |this, cx| this.sheet.update(cx, |sheet, cx| sheet.set_features(project, features, cx)));
        })
        .detach();
    }

    /// `@` wants the design catalogue of the repository the picker names: read from Fleet by its root off the main thread, or the
    /// walks' own on the mock. A failed read answers with none.
    fn read_design(&mut self, repository: String, cx: &mut Context<Self>) {
        let root = self.served.iter().find(|one| one.name == repository).map(|one| one.root.clone());
        let live = self.fleet_port(cx).zip(root).map(|(port, root)| crate::job_view::offer::read_design(port, format!("repository={}", crate::link::percent_encoded(&root)), cx));
        let mock = self.fleet_port(cx).is_none();
        cx.spawn(async move |this, cx| {
            let design = match live {
                Some(asked) => asked.await.unwrap_or_default(),
                None if mock => crate::job_view::offer::mock_design(),
                None => Vec::new(),
            };
            let _ = this.update(cx, |this, cx| this.sheet.update(cx, |sheet, cx| sheet.set_design(repository, design, cx)));
        })
        .detach();
    }

    /// `@` wants the live artifacts of a project's Jobs: from Fleet off the main thread, or the walks' own on the mock.
    fn read_artifacts(&mut self, project: String, cx: &mut Context<Self>) {
        let live = self.fleet_port(cx).map(|port| crate::job_view::offer::read_artifacts(port, &project, cx));
        cx.spawn(async move |this, cx| {
            let artifacts = match live {
                Some(asked) => asked.await.unwrap_or_default(),
                None => crate::data_source::get().project_artifacts(&project),
            };
            let _ = this.update(cx, |this, cx| this.sheet.update(cx, |sheet, cx| sheet.set_artifacts(project, artifacts, cx)));
        })
        .detach();
    }

    /// Words rested in a feature blank: Fleet reads which features of the project they are about. Each rest replaces the read
    /// before it, which is let go, and a failed read adds nothing: the word match stands. A walk's mock has no model to ask.
    fn read_meaning(&mut self, project: String, words: String, cx: &mut Context<Self>) {
        let Some(port) = self.fleet_port(cx) else { return };
        let path = format!("/features/match?project={}&words={}", crate::link::percent_encoded(&project), crate::link::percent_encoded(&words));
        self.meaning_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(READ_MEANING_AFTER).await;
            let answer = cx.background_executor().spawn(async move { live::call(port, path, None) }).await;
            let Some(found) = answer.ok().and_then(|bytes| ipc::decode::<ipc::FeaturesByMeaning>("FeaturesByMeaning", &bytes).ok()) else { return };
            let _ = this.update(cx, |this, cx| this.sheet.update(cx, |sheet, cx| sheet.set_meaning(&project, &words, found.slugs, cx)));
        }));
    }

    /// The words rested: Fleet reads which repository they name, and the chip it names is chosen. Where it names
    /// none, or one the project does not hold, the sheet says so and the person picks.
    fn read_repository(&mut self, words: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(port) = self.fleet_port(cx) else { return };
        let path = format!("/repositories/of_request?q={}", crate::link::percent_encoded(&words));
        // Each rest of the words replaces the read before it, which is let go.
        self.read_task = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(READ_REPOSITORY_AFTER).await;
            let answer = cx.background_executor().spawn(async move { live::call(port, path, None) }).await;
            let _ = this.update_in(cx, |this, window, cx| this.repository_read(words, answer, window, cx));
        }));
    }

    fn repository_read(&mut self, words: String, answer: Result<Vec<u8>, String>, window: &mut Window, cx: &mut Context<Self>) {
        // Words typed since are read by their own ask.
        if self.sheet.read(cx).words(cx) != words {
            return;
        }
        let face = self.sheet.read(cx).face.clone();
        let read = answer.ok().and_then(|bytes| ipc::decode::<ipc::RequestRepository>("RequestRepository", &bytes).ok());
        let named = read
            .and_then(|read| read.manifest_id)
            .and_then(|id| self.served.iter().find(|one| one.id == id))
            .map(|one| one.name.clone())
            .filter(|name| face.chips.iter().chain(&face.more).any(|chip| chip.name == *name));
        let face = live::read(face, named.as_ref());
        self.sheet.update(cx, |sheet, cx| sheet.set_face(face, window, cx));
    }

    /// The words tag a Job: Fleet's proposer reads them for the wait they name, once the words have rested, and the
    /// sentence over the request is drawn from the answer (`readingWait`, `sessions-wired.tsx`).
    fn read_wait(&mut self, job: String, words: String, window: &mut Window, cx: &mut Context<Self>) {
        if self.wait_read.as_ref().is_some_and(|read| read.job == job && read.words == words) {
            return;
        }
        self.ask_wait(job, words, READ_WAIT_AFTER, None, window, cx);
    }

    /// `POST /sessions/read_wait`. `then` is a Start waiting on the reading: a Job is not started on the
    /// defaults while the proposer is still out.
    fn ask_wait(&mut self, job: String, words: String, after: Duration, then: Option<Begin>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(port) = self.fleet_port(cx) else { return };
        let body = ipc::encode(&ipc::ReadSessionWait { session_id: SessionId::carried(job.clone()), request: words.clone() }).map_err(|why| format!("{why:?}"));
        self.wait_task = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(after).await;
            let answer = cx.background_executor().spawn(async move { live::call_model(port, "/sessions/read_wait".into(), body?) }).await;
            let _ = this.update_in(cx, |this, window, cx| this.wait_answered(job, words, answer, then, window, cx));
        }));
    }

    /// A reading that cannot be had is the defaults, as Electron holds it: the Job ends, from main, asking nothing.
    fn wait_answered(&mut self, job: String, words: String, answer: Result<Vec<u8>, String>, then: Option<Begin>, window: &mut Window, cx: &mut Context<Self>) {
        // Words typed since are read by their own ask.
        if self.sheet.read(cx).words(cx) != words {
            return;
        }
        let Some(tagged) = self.sheet.read(cx).tagged().filter(|tagged| tagged.id == job) else { return };
        let read = answer.ok().and_then(|bytes| ipc::decode::<ipc::WaitReading>("WaitReading", &bytes).ok()).unwrap_or_else(live::defaults);
        // A tag that names no condition only refers to the Job: nothing waits.
        let wait = (!read.plain).then(|| {
            let sheet = self.sheet.read(cx);
            let others = sheet.face.mentions.jobs.iter().filter(|other| other.id != tagged.id).take(4).cloned().collect();
            let was = self.wait_read.as_ref().filter(|was| was.job == job).map(|was| &was.reading);
            let hand = sheet.wait.as_ref().zip(was);
            live::wait_of(tagged, others, &read, hand)
        });
        self.wait_read = Some(WaitRead { job, words, reading: read });
        self.sheet.update(cx, |sheet, cx| sheet.set_wait(wait, cx));
        if let Some(begin) = then {
            self.start_job(begin, window, cx);
        }
        cx.notify();
    }

    /// Start: the words go to Fleet with the repository's Manifest id, the model and effort picked, the project of
    /// the row picked, and the wait the words name. A Job started opens; a refusal is Fleet's sentence on the
    /// sheet, which keeps its words.
    fn start_job(&mut self, begin: Begin, window: &mut Window, cx: &mut Context<Self>) {
        let Some(port) = self.fleet_port(cx) else {
            self.sheet.update(cx, |sheet, cx| sheet.refused("Fleet is not connected".into(), cx));
            return;
        };
        let Some(manifest_id) = self.served.iter().find(|one| one.name == begin.repository).map(|one| one.id.clone()) else {
            let said = format!("Fleet serves no repository named {}", begin.repository);
            self.sheet.update(cx, |sheet, cx| sheet.refused(said.into(), cx));
            return;
        };
        let tagged = self.sheet.read(cx).tagged();
        if let Some(tagged) = &tagged {
            let settled = self.wait_read.as_ref().is_some_and(|read| read.job == tagged.id && read.words == begin.words);
            if !settled {
                self.ask_wait(tagged.id.to_string(), begin.words.clone(), Duration::ZERO, Some(begin), window, cx);
                return;
            }
        }
        let plain = self.wait_read.as_ref().is_some_and(|read| read.reading.plain);
        let after = tagged.as_ref().filter(|_| !plain).and_then(|_| self.sheet.read(cx).wait.as_ref().map(live::after_of));
        let named = tagged.filter(|_| plain).map(|tagged| SessionTag { kind: TagKind::Session, id: tagged.id.to_string(), title: tagged.title.to_string(), url: None });
        let held = self.sheet.read(cx);
        let mentions = first_mentions(named, [held.tools_held(), held.features_held(&begin.words), held.tags_held(&begin.words)].concat());
        // A wait's request is the brief it starts on, and nothing is sent to it.
        let send = after.is_none();
        let start = ipc::StartSession {
            harness: begin.harness,
            manifest_id,
            title: None,
            model: begin.model,
            effort: begin.effort,
            mode: None,
            fork: None,
            root: None,
            request: Some(begin.words.clone()),
            held: begin.held && send,
            after,
            project_rows: Vec::new(),
            on_your_words: None,
            project: begin.project,
            workflow: begin.workflow,
        };
        // His own work goes to Fleet as a dispatch, and what follows the start (his words as the first message) goes
        // in `then`, so nothing is lost.
        let (files, drawn) = self.sheet.read(cx).held();
        let first = send.then(|| (begin.words.clone(), mentions));
        let words = begin.words;
        cx.spawn_in(window, async move |this, cx| {
            // Files and sketches are read and drawn off the main thread, and go with the first message.
            let answer = cx
                .background_executor()
                .spawn(async move {
                    let then = first.map(|(text, mentions)| ipc::DispatchThen::Message(first_message(text, mentions, files, &drawn))).into_iter().collect();
                    let body = ipc::encode(&ipc::DispatchJob { start, kind: None, then }).map_err(|why| format!("{why:?}"))?;
                    live::ask(port, "/sessions/dispatch".into(), Some(body))
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| this.dispatched(answer, &words, window, cx));
        })
        .detach();
    }

    /// The repositories a queued idea is kept and started against: Fleet's, else the walks' own.
    fn served_now(&self, cx: &App) -> Vec<live::Served> {
        if self.jobs.read(cx).list.read(cx).fleet().is_some() {
            let repositories = self.jobs.read(cx).list.read(cx).fleet().and_then(|fleet| fleet.read(cx).held().repositories.clone()).unwrap_or_default();
            live::served(&repositories)
        } else {
            live::served(&crate::data_source::get().repositories())
        }
    }

    /// Queue for later (`queueSession`): the words, the repository's root and name, the project of the row picked,
    /// the model and effort picked, saved on this machine; the sheet clears and goes, and nothing starts.
    fn queue_idea(&mut self, words: &str, repository: &str, project: Option<String>, model: Option<String>, effort: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self.served_now(cx).into_iter().find(|one| one.name == repository).map(|one| one.root) else {
            let said = format!("Fleet serves no repository named {repository}");
            self.sheet.update(cx, |sheet, cx| sheet.refused(said.into(), cx));
            return;
        };
        let idea = crate::queued::QueuedIdea { id: crate::queued::new_id(), text: words.to_string(), root, repository: repository.to_string(), model, effort, project };
        crate::queued::add(idea, cx);
        self.sheet.update(cx, |sheet, cx| {
            sheet.answered(window, cx);
        });
    }

    /// Start a queued idea from its row (`startingQueued`): a plain start in its repository with its model and
    /// effort, its words the brief and the first message. It leaves the queue only once the Job exists, which opens;
    /// a refusal keeps it. A second press while the first is out is not a second Job.
    fn start_queued(&mut self, idea: crate::queued::QueuedIdea, window: &mut Window, cx: &mut Context<Self>) {
        let Some(port) = self.fleet_port(cx) else {
            crate::log::Note::warn("a queued idea did not start").field("why", "Fleet is not connected").emit();
            return;
        };
        let served = self.served_now(cx);
        let Some(manifest_id) = served.iter().find(|one| one.root == idea.root).or_else(|| served.iter().find(|one| one.name == idea.repository)).map(|one| one.id.clone()) else {
            crate::log::Note::warn("a queued idea did not start").field("why", format!("Fleet serves no repository at {}", idea.root)).emit();
            return;
        };
        if !crate::queued::set_starting(&idea.id, true, cx) {
            return;
        }
        let start = ipc::StartSession {
            harness: None,
            manifest_id,
            title: None,
            model: idea.model.clone(),
            effort: idea.effort.clone(),
            mode: None,
            fork: None,
            root: None,
            request: Some(idea.text.clone()),
            held: false,
            after: None,
            project_rows: Vec::new(),
            on_your_words: None,
            // The project of the row it was saved from, whatever the window is on now.
            project: idea.project.clone(),
            workflow: None,
        };
        // His idea is his work: it goes as a dispatch, unheld, its words the first message, answered as the sheet's Start is.
        let then = vec![ipc::DispatchThen::Message(ipc::DispatchMessage { text: idea.text.clone(), attachments: Vec::new(), mentions: Vec::new(), sketches: Vec::new() })];
        let body = ipc::encode(&ipc::DispatchJob { start, kind: None, then }).map_err(|why| format!("{why:?}"));
        cx.spawn_in(window, async move |this, cx| {
            let answer = cx.background_executor().spawn(async move { live::ask(port, "/sessions/dispatch".into(), Some(body?)) }).await;
            let _ = this.update_in(cx, |this, _window, cx| {
                match answer.and_then(|bytes| ipc::decode::<ipc::JobDispatched>("JobDispatched", &bytes).map_err(|why| crate::refusal::Failed::from(why.to_string()))) {
                    // Fleet took it: it leaves the queue. A Job started opens; kept as an idea, he stays where he was and
                    // a toast says so.
                    Ok(done) => {
                        crate::queued::remove(&idea.id, cx);
                        match done.session {
                            Some(record) => {
                                let list = this.jobs.read(cx).list.clone();
                                list.update(cx, |list, cx| list.open(record.id.as_str().to_string().into(), cx));
                            }
                            None => {
                                if done.parked.is_some() {
                                    crate::toasts::kept_for_later(&idea.text, cx);
                                }
                            }
                        }
                    }
                    Err(why) => {
                        crate::queued::set_starting(&idea.id, false, cx);
                        why.tell_refusal("The idea was not started", cx);
                        crate::log::Note::warn("a queued idea did not start").field("why", why.to_string()).emit();
                    }
                }
            });
        })
        .detach();
    }

    /// Fleet answered the dispatch. A Job started opens; kept as an idea, the sheet goes and he stays where he was, and
    /// a toast says so.
    /// A refusal also raises the failure toast, with what was sent and Fleet's facts; the sheet keeps its short line.
    fn dispatched(&mut self, answer: Result<Vec<u8>, crate::refusal::Failed>, words: &str, window: &mut Window, cx: &mut Context<Self>) {
        let done = answer.and_then(|bytes| ipc::decode::<ipc::JobDispatched>("JobDispatched", &bytes).map_err(|why| crate::refusal::Failed::from(why.to_string())));
        match done {
            Ok(ipc::JobDispatched { session: Some(record), .. }) => {
                let id = record.id.as_str().to_string();
                self.sheet.update(cx, |sheet, cx| {
                    sheet.answered(window, cx);
                });
                let list = self.jobs.read(cx).list.clone();
                list.update(cx, |list, cx| list.open(id.into(), cx));
            }
            Ok(held) => {
                if held.parked.is_some() {
                    crate::toasts::kept_for_later(words, cx);
                }
                self.sheet.update(cx, |sheet, cx| {
                    sheet.answered(window, cx);
                });
            }
            Err(why) => {
                why.tell_refusal("The Job was not dispatched", cx);
                self.sheet.update(cx, |sheet, cx| sheet.refused(why.to_string().into(), cx));
            }
        }
        cx.notify();
    }

    /// Keep the layer's notes in `dir`: what stands there is read, and each note is written as it is made.
    pub fn keep_notes(&mut self, dir: std::path::PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.kept_in = Some(dir.clone());
        if let Some(layer) = &self.layer {
            layer.update(cx, |layer, cx| layer.keep_in(dir, window, cx));
        }
    }

    /// The live app's notes: the walk's made-up ones go, and the layer keeps its notes where Classic keeps
    /// them (`.armada/annotations` in the tree this build came from), so either app lists the other's.
    pub fn live_notes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(layer) = self.layer.clone() else { return };
        layer.update(cx, |layer, cx| layer.forget_seeded(cx));
        if let Some(fleet) = self.jobs.read(cx).list.read(cx).fleet() {
            layer.update(cx, |layer, cx| layer.feature_source(crate::features::overlay::Source::Live(fleet), cx));
        }
        match crate::annotate::store::dir() {
            Some(dir) => self.keep_notes(dir, window, cx),
            None => crate::toasts::tell("Notes are not saved: no repository found for this build", cx),
        }
        // The picker lists the live Jobs Fleet hosts, as Classic's does, kept as the list changes.
        let list = self.jobs.read(cx).list.clone();
        let targets_of = |records: &[SessionRecord]| -> Vec<super::face::Offered> {
            records
                .iter()
                .filter(|record| record.state == ipc::SessionState::Live && (record.hosted.is_some() || record.terminal.is_some()))
                .map(|record| {
                    let id = record.id.as_str().to_string();
                    let title = crate::jobs::titled(record.title.as_deref());
                    super::face::Offered { id: id.into(), title: title.into() }
                })
                .collect()
        };
        // And the features each writes to, so the Jobs on a note's features are listed first.
        let worked_of = |records: &[SessionRecord]| -> std::collections::HashMap<SharedString, Vec<ipc::SessionFeature>> {
            records.iter().filter(|record| !record.features.is_empty()).map(|record| (record.id.as_str().to_string().into(), record.features.clone())).collect()
        };
        let (targets, worked) = (targets_of(list.read(cx).records()), worked_of(list.read(cx).records()));
        layer.update(cx, |layer, cx| {
            layer.set_targets(targets, cx);
            layer.set_worked(worked, cx);
        });
        let watched = layer.clone();
        self._subs.push(cx.observe(&list, move |_, list, cx| {
            let (targets, worked) = (targets_of(list.read(cx).records()), worked_of(list.read(cx).records()));
            watched.update(cx, |layer, cx| {
                layer.set_targets(targets, cx);
                layer.set_worked(worked, cx);
            });
        }));
        if let Some(fleet) = list.read(cx).fleet() {
            // The Job that took a note sent to a feature's Jobs, said on the note's card.
            let told = layer.clone();
            self._subs.push(cx.subscribe(&fleet, move |_, _, claimed: &crate::fleet::NotesClaimed, cx| {
                told.update(cx, |layer, cx| {
                    for one in &claimed.0 {
                        layer.claimed(&one.note_id, one.session_id.as_str(), &one.title, cx);
                    }
                })
            }));
        }
        self._subs.push(cx.subscribe_in(&layer, window, |this, layer, asked: &annotate::Asked, window, cx| this.send_notes(layer.clone(), asked, window, cx)));
    }

    /// A send from the layer, posted to the live Fleet: into the Job picked, or a new held Job started with the
    /// notes' words, as Classic's. The Job opens once Fleet took them; a refusal is said in the bar and a toast.
    fn send_notes(&mut self, layer: Entity<Layer>, asked: &annotate::Asked, window: &mut Window, cx: &mut Context<Self>) {
        let (to, notes) = match asked {
            annotate::Asked::Send { to, notes } => (to, notes),
            annotate::Asked::ToFeature { feature, project, paths, features, notes } => return self.send_to_feature(layer, feature, project, paths, features, notes, window, cx),
        };
        let Some(port) = self.fleet_port(cx) else {
            let title = to.as_ref().map_or_else(|| "a new Job".to_string(), |job| job.title.to_string());
            layer.update(cx, |layer, cx| layer.refused(&title, "Fleet is not connected", cx));
            return;
        };
        let manifest = match to {
            Some(_) => None,
            None => match self.notes_repository(cx) {
                Some(one) => Some(one),
                None => {
                    layer.update(cx, |layer, cx| layer.refused("a new Job", "Fleet serves no repository to start it in", cx));
                    return;
                }
            },
        };
        let ink = notes_ink(cx);
        let outgoing = layer.read(cx).outgoing();
        let to = to.clone();
        let words = notes.join("\n");
        let list = self.jobs.read(cx).list.clone();
        let task = cx.background_spawn(async move {
            match (to, manifest) {
                (Some(job), _) => {
                    let title = job.title.to_string();
                    annotate::live::deliver(port, job.id.as_ref(), outgoing, ink).map_err(|why| (title.clone(), why))?;
                    Ok::<_, (String, crate::refusal::Failed)>(Sent::Into { session: job.id.to_string(), title })
                }
                (None, Some(manifest)) => match annotate::live::dispatch(port, manifest, words, outgoing, ink).map_err(|why| ("a new Job".to_string(), stopped_mid_start(why)))? {
                    annotate::live::Dispatched::Started { id, title } => Ok(Sent::Started { session: id, title }),
                    annotate::live::Dispatched::Kept { title } => Ok(Sent::Kept { title }),
                },
                (None, None) => Err(("a new Job".to_string(), "no repository".to_string().into())),
            }
        });
        cx.spawn_in(window, async move |_, cx| {
            let answer = task.await;
            let _ = cx.update(|_, cx| match answer {
                Ok(Sent::Into { session, title }) => {
                    layer.update(cx, |layer, cx| {
                        layer.sending_to(session.clone().into());
                        layer.sent(&title, false, cx);
                    });
                    list.update(cx, |list, cx| list.open(session.into(), cx));
                }
                Ok(Sent::Started { session, title }) => {
                    layer.update(cx, |layer, cx| {
                        layer.sending_to(session.clone().into());
                        layer.sent(&title, true, cx);
                    });
                    list.update(cx, |list, cx| list.open(session.into(), cx));
                }
                // Fleet kept the work as an idea: the notes are sent, and he stays where he was; a toast says so.
                Ok(Sent::Kept { title }) => {
                    crate::toasts::kept_for_later(&title, cx);
                    layer.update(cx, |layer, cx| layer.sent(&title, true, cx));
                }
                Err((title, why)) => {
                    layer.update(cx, |layer, cx| layer.refused(&title, &why.to_string(), cx));
                    why.tell(format!("Notes not sent to \"{title}\""), cx);
                }
            });
        })
        .detach();
    }

    /// The repository the notes are kept in, which a Job started for them starts in: the one Fleet serves whose root holds
    /// the notes' directory, else the first it serves.
    fn notes_repository(&self, cx: &App) -> Option<ipc::ManifestId> {
        let repositories = self.jobs.read(cx).list.read(cx).fleet().and_then(|fleet| fleet.read(cx).held().repositories.clone()).unwrap_or_default();
        let served = live::served(&repositories);
        let dir = crate::annotate::store::dir();
        let here = served.iter().find(|one| dir.as_ref().is_some_and(|dir| dir.starts_with(&one.root))).or(served.first());
        here.map(|one| one.id.clone())
    }

    /// The default send of a note on a feature: Fleet sends it to the feature's live Jobs, the first to claim it taking
    /// it, or starts a Job for it at once, which opens.
    #[allow(clippy::too_many_arguments)]
    fn send_to_feature(&mut self, layer: Entity<Layer>, feature: &str, project: &str, paths: &[String], features: &[String], notes: &[String], window: &mut Window, cx: &mut Context<Self>) {
        let to = format!("{feature}'s Jobs");
        let (Some(port), Some(manifest)) = (self.fleet_port(cx), self.notes_repository(cx)) else {
            layer.update(cx, |layer, cx| layer.refused(&to, "Fleet is not connected", cx));
            return;
        };
        let ink = notes_ink(cx);
        let outgoing = layer.read(cx).outgoing();
        let (project, paths, features, words) = (project.to_string(), paths.to_vec(), features.to_vec(), notes.join("\n"));
        let task = cx.background_spawn(async move { annotate::live::to_features(port, manifest, project, paths, features, words, outgoing, ink) });
        let (list, feature) = (self.jobs.read(cx).list.clone(), feature.to_string());
        cx.spawn_in(window, async move |_, cx| {
            let answer = task.await;
            let _ = cx.update(|_, cx| match answer {
                Ok(ipc::NotesRouted { started: Some(job), .. }) => {
                    let session = job.session_id.as_str().to_string();
                    layer.update(cx, |layer, cx| {
                        layer.sending_to(session.clone().into());
                        layer.sent(&job.title, true, cx);
                    });
                    list.update(cx, |list, cx| list.open(session.into(), cx));
                }
                // The one Job on the feature is given it at once.
                Ok(ipc::NotesRouted { offered, .. }) if offered.len() == 1 => layer.update(cx, |layer, cx| {
                    layer.sending_to(offered[0].session_id.as_str().to_string().into());
                    layer.sent(&offered[0].title, false, cx);
                }),
                // He stays where he was: which Job takes the note is theirs to say, and the card says it when one does.
                Ok(_) => layer.update(cx, |layer, cx| layer.sent_to_feature(&feature, cx)),
                Err(why) => {
                    layer.update(cx, |layer, cx| layer.refused(&to, &why.to_string(), cx));
                    why.tell(format!("Notes not sent to \"{to}\""), cx);
                }
            });
        })
        .detach();
    }

    fn toggle_layer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(layer) = &self.layer {
            layer.update(cx, |layer, cx| layer.toggle(window, cx));
        }
    }

    fn shoot_layer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(layer) = &self.layer {
            layer.update(cx, |layer, cx| layer.shoot(window, cx));
        }
    }

    // -- scenes ----------------------------------------------------------------------------------

    /// Move the screen to a named scene: Fleet's answer to a send, or a state of the sheet's face. A
    /// scene changes data and presses nothing.
    pub fn scene(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) -> Result<(), String> {
        let face = self.sheet.read(cx).face.clone();
        let change: Option<fn(Face) -> Face> = match name {
            "found" => Some(scenes::found),
            "unresolved" => Some(scenes::unresolved),
            "scoped" => Some(scenes::scoped),
            "many" => Some(scenes::many),
            "offline" => Some(scenes::offline),
            "online" => Some(scenes::online),
            _ => None,
        };
        if name == "waiting" {
            let tagged = self.sheet.read(cx).tagged();
            self.sheet.update(cx, |sheet, cx| sheet.set_face(scenes::waiting(face, tagged), window, cx));
            return Ok(());
        }
        if let Some(change) = change {
            self.sheet.update(cx, |sheet, cx| sheet.set_face(change(face), window, cx));
            // The window tells one story: the title bar's Fleet dot goes with the sheet's.
            match name {
                "offline" => titlebar::scenes::apply("fleet-unreachable", cx)?,
                "online" => titlebar::scenes::apply("fleet-running", cx)?,
                _ => {}
            }
            return Ok(());
        }
        match name {
            "attach" => self.sheet.update(cx, |sheet, cx| sheet.attach("pasted-snippet.txt", cx)),
            "answer-start" => self.sheet.update(cx, |sheet, cx| sheet.answered(window, cx)),
            "refuse-start" => {
                // Fleet answered, so it is running again.
                titlebar::scenes::apply("fleet-running", cx)?;
                self.sheet.update(cx, |sheet, cx| {
                    let face = scenes::online(sheet.face.clone());
                    sheet.set_face(face, window, cx);
                    sheet.refused("Job not started: the repository has no free slot".into(), cx)
                });
            }
            "storefront" => {
                // The window is scoped to the project that holds two repositories: the picker offers those.
                if let Some(bar) = titlebar::live(cx) {
                    bar.update(cx, |bar, cx| {
                        bar.face.scoped = Some(1);
                        cx.notify();
                    });
                }
                let (project, keep) = scope(cx).ok_or("the title bar holds no project to scope to")?;
                let mut face = live::narrowed(face, project.as_ref(), &keep);
                face.refused = None;
                self.sheet.update(cx, |sheet, cx| sheet.set_face(face, window, cx));
            }
            "waiting-live" => {
                // What a live Fleet reads of a tag: a task of the Job's plan, from its PR branch.
                let tagged = self.sheet.read(cx).tagged().or_else(|| face.mentions.jobs.first().cloned()).ok_or("no Job to wait on")?;
                let others = face.mentions.jobs.iter().filter(|other| other.id != tagged.id).take(4).cloned().collect();
                let read = ipc::WaitReading {
                    condition: ipc::StartCondition::TaskDone { task: "t3".into() },
                    base: ipc::StartBase::Branch,
                    needs: "the schema change and the seed data".into(),
                    plain: false,
                };
                let wait = live::wait_of(tagged, others, &read, None);
                // A reading follows words typed, and typing has cleared any refusal before it.
                self.sheet.update(cx, |sheet, cx| {
                    sheet.face.refused = None;
                    sheet.set_wait(Some(wait), cx)
                });
            }
            "refuse-member" => {
                // Fleet's 404 for a start whose project was removed after the window was scoped to it.
                self.sheet.update(cx, |sheet, cx| {
                    sheet.refused("there is no project storefront".into(), cx)
                });
            }
            "layer-reload" => {
                // What a window reloaded does: the layer is built again, reads the notes back from where they were
                // kept, and is on again where it was on.
                let dir = std::env::temp_dir().join(format!("bridge-native-walk-notes-{}", std::process::id()));
                if self.kept_in.is_none() {
                    let _ = std::fs::remove_dir_all(&dir);
                    self.keep_notes(dir.clone(), window, cx);
                }
                if let Some(layer) = &self.layer {
                    layer.update(cx, |layer, cx| layer.round_trip_now(cx));
                }
                let targets = self.sheet.read(cx).face.mentions.jobs.clone();
                let layer = new_layer(&self.area, targets, false, cx);
                self._subs.push(cx.observe(&layer, |_, _, cx| cx.notify()));
                self.layer = Some(layer.clone());
                layer.update(cx, |layer, cx| {
                    layer.keep_in(dir, window, cx);
                    layer.round_trip_now(cx);
                });
            }
            "layer-picture" => {
                let layer = self.layer.clone().ok_or("the annotation layer is not in this build")?;
                layer.update(cx, |layer, cx| layer.picture_arrives(cx));
            }
            "answer-start-job" | "answer-draft" => {
                // Fleet's yes to a start from the sheet: a Start runs at once and its Job opens working, a Draft opens
                // held on its start card. The sheet goes with the words it held.
                let held = name == "answer-draft";
                let (words, repository) = self.sheet.read(cx).started(cx).ok_or("the sheet holds no start to answer")?;
                self.sheet.update(cx, |sheet, cx| sheet.answered(window, cx));
                let list = self.jobs.read(cx).list.clone();
                list.update(cx, |list, cx| list.hold_started_words(&words, &repository, held, cx));
            }
            "queued-started" => {
                // Fleet's yes to the first queued idea's start: it leaves the queue and its Job opens.
                let idea = crate::queued::ideas(cx).into_iter().next().ok_or("no idea is queued")?;
                crate::queued::remove(&idea.id, cx);
                let list = self.jobs.read(cx).list.clone();
                list.update(cx, |list, cx| list.hold_started(&idea, cx));
            }
            "layer-sent" | "layer-started" | "layer-refused" => {
                let layer = self.layer.clone().ok_or("the annotation layer is not in this build")?;
                layer.update(cx, |layer, cx| {
                    let title = layer.asked_of();
                    match name {
                        "layer-sent" => layer.sent(&title, false, cx),
                        "layer-started" => layer.sent(&title, true, cx),
                        _ => layer.refused(&title, "The Job has ended", cx),
                    }
                });
            }
            other => return Err(format!("no dispatch scene named {other}")),
        }
        cx.notify();
        Ok(())
    }
}

impl Render for DispatchScreen {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let area = Rc::clone(&self.area);
        let sheet = self.sheet.read(cx).is_open().then(|| self.sheet.clone());
        div()
            .id("dispatch-screen")
            .track_focus(&self.within)
            // Tab, for what nothing under the screen took: the annotation layer's pins are among the stops.
            .on_key_down(cx.listener(|_, event: &gpui::KeyDownEvent, window, cx| {
                if crate::keymap::traverse(event, window, cx) {
                    cx.stop_propagation();
                }
            }))
            .relative()
            .size_full()
            .child(self.under.clone())
            .child(canvas(move |bounds, _, _| area.set(Some(bounds)), |_, _, _, _| {}).absolute().top_0().left_0().size_full())
            .children(sheet)
            // Drawn always: it draws nothing while shut, so its own opening and closing need no redraw here.
            .child(self.new_project.clone())
            .child(self.build_notes.clone())
            .child(self.snooze.clone())
            // Over every overlay the screen draws, Settings among them, so a note can be made on it.
            .children(self.layer.clone().map(|layer| gpui::deferred(layer).with_priority(annotate::OVER)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::titlebar::scenes;

    #[test]
    fn notes_fleet_stopped_on_say_the_job_may_have_started_and_they_are_held() {
        let said = stopped_mid_start(crate::transport::STOPPED.to_string().into()).to_string();
        assert_eq!(said, "Fleet stopped before it answered. The Job may have started; the notes are still held");
        assert_eq!(stopped_mid_start("no answer in 30 seconds".to_string().into()).to_string(), "no answer in 30 seconds");
    }

    fn storefront() -> titlebar::Face {
        let mut face = scenes::rest();
        face.scoped = Some(1);
        face
    }

    #[test]
    fn a_job_started_with_a_project_picked_is_sent_for_that_project_in_its_first_repository() {
        let (place, project) = terminal_place(None, scope_of(&storefront())).expect("a place");
        assert_eq!(place, Place::Repository("sample-web".into()));
        assert_eq!(project.as_deref(), Some("storefront"));
        // One the sheet's picker named stays in the project it is a member of.
        let (place, project) = terminal_place(Some("sample-api".into()), scope_of(&storefront())).expect("a place");
        assert_eq!((place, project.as_deref()), (Place::Repository("sample-api".into()), Some("storefront")));
    }

    #[test]
    fn a_job_started_on_all_or_in_one_repository_is_sent_for_no_project() {
        let mut all = scenes::rest();
        all.scoped = None;
        assert_eq!(terminal_place(None, scope_of(&all)), None, "the place last started in is used, with no project");
        assert_eq!(terminal_place(Some("sample-api".into()), scope_of(&all)), Some((Place::Repository("sample-api".into()), None)));
        all.chosen = Some(1);
        assert_eq!(terminal_place(None, scope_of(&all)), Some((Place::Repository("sample-web".into()), None)));
    }

    #[gpui::test]
    fn a_live_layer_reads_its_features_from_fleet_once_live_notes_is_called(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            crate::init_app(cx);
            crate::terminal::shells::hold_walk(cx);
            crate::scene::mock_view::hold_walk(cx);
            crate::titlebar::scenes::begin(cx);
        });
        let records = crate::mock::jobs("job-view").expect("the fixture decodes");
        let fleet = cx.new(crate::fleet::FleetConnection::idle);
        let list = cx.new(|cx| crate::jobs::JobsList::mock_over(&records, fleet, cx));
        let (screen, cx) = cx.add_window_view(|window, cx| {
            let jobs = cx.new(|cx| JobsScreen::new(list, None, window, cx));
            DispatchScreen::new(jobs, &records, window, cx)
        });
        let layer = screen.read_with(cx, |screen, _| screen.layer.clone()).expect("every build mounts the layer");
        assert!(!layer.read_with(cx, |layer, cx| layer.has_feature_source(cx)), "the walk's layer has none until it goes live");
        screen.update_in(cx, |screen, window, cx| screen.live_notes(window, cx));
        assert!(layer.read_with(cx, |layer, cx| layer.has_feature_source(cx)), "a note's card reads its features from Fleet");
    }

    /// Fleet's list moves under a Bridge left open: the sheet's models are read again, with no restart.
    #[gpui::test]
    fn the_sheets_models_are_read_again_when_fleet_says_they_changed(cx: &mut gpui::TestAppContext) {
        use crate::job_view::test_stage::{models_fleet, settings_changed, shown_within};
        cx.update(|cx| {
            crate::init_app(cx);
            crate::terminal::shells::hold_walk(cx);
            crate::scene::mock_view::hold_walk(cx);
            crate::titlebar::scenes::begin(cx);
        });
        let records = crate::mock::jobs("job-view").expect("the fixture decodes");
        let fleet = cx.new(crate::fleet::FleetConnection::idle);
        let list = cx.new(|cx| crate::jobs::JobsList::mock_over(&records, fleet.clone(), cx));
        let (screen, cx) = cx.add_window_view(|window, cx| {
            let jobs = cx.new(|cx| JobsScreen::new(list, None, window, cx));
            DispatchScreen::new(jobs, &records, window, cx)
        });
        let (port, version) = models_fleet("Model 1");
        fleet.update(cx, |fleet, cx| fleet.connect_at(port, cx));
        screen.update(cx, |screen, cx| screen.read_models(cx));
        let shown = |cx: &mut gpui::VisualTestContext| {
            screen.read_with(cx, |screen, cx| {
                let choices = screen.sheet.read(cx).face.tuning.choices.as_ref();
                choices.map(|read| read.offered[0].display.clone())
            })
        };
        assert_eq!(shown_within(cx, "Model 1", shown).as_deref(), Some("Model 1"));

        *version.lock().unwrap() = "Model 2".into();
        settings_changed(&fleet, cx);
        assert_eq!(shown_within(cx, "Model 2", shown).as_deref(), Some("Model 2"));
    }

    #[gpui::test]
    fn a_picked_tool_leaves_in_the_first_message_mentions(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            crate::look::init(cx);
            crate::keymap::install(&crate::keymap::Rebinding::default(), cx);
        });
        let (sheet, cx) = cx.add_window_view(|window, cx| DispatchSheet::new(crate::dispatch::scenes::rest(&[]), window, cx));
        let tools = sheet.update_in(cx, |sheet, window, cx| {
            // Takes, picked twice, is held once.
            let takes = crate::job_view::ask_tools::rows().iter().position(|row| row.name == "Takes").expect("Takes is listed");
            for _ in 0..2 {
                sheet.open_tools(window, cx);
                sheet.pick_tool(takes, window, cx);
            }
            sheet.tools_held()
        });
        let message = first_message("Fix the login".into(), first_mentions(None, tools), Vec::new(), &[]);
        assert_eq!(message.mentions, [SessionTag { kind: TagKind::Tool, id: "takes".into(), title: "Takes".into(), url: None }]);
    }

    #[gpui::test]
    fn a_picked_feature_leaves_in_the_first_message_mentions_while_its_words_are_still_there(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            crate::look::init(cx);
            crate::keymap::install(&crate::keymap::Rebinding::default(), cx);
        });
        let (sheet, cx) = cx.add_window_view(|window, cx| DispatchSheet::new(crate::dispatch::scenes::rest(&[]), window, cx));
        let message = |sheet: &DispatchSheet, cx: &gpui::App| {
            let words = sheet.words(cx);
            first_message(words.clone(), first_mentions(None, [sheet.tools_held(), sheet.features_held(&words)].concat()), Vec::new(), &[])
        };
        let held = sheet.update_in(cx, |sheet, window, cx| {
            let row = sheet.face.chips.iter().find(|chip| chip.key == Some(2)).expect("a keyed row").id();
            sheet.face.pick(&row);
            let project = sheet.project().expect("the row's project is chosen");
            let catalog = vec![crate::dispatch::story::FeatureChoice { title: "Feature catalog".into(), area: "Library".into(), summary: Default::default(), slug: "feature-catalog".into(), kind: crate::dispatch::story::Kind::Feature }];
            sheet.set_features(project.clone(), catalog, cx);
            sheet.request.update(cx, |state, cx| state.insert("@Catalog", window, cx));
            project
        });
        // The sheet hears the typing once the update ends, and opens its list; the row is then chosen.
        sheet.update_in(cx, |sheet, window, cx| sheet.choose_row(0, window, cx));
        let (words, picked) = sheet.read_with(cx, |sheet, cx| (sheet.words(cx), message(sheet, cx)));
        assert_eq!(words, "@Feature catalog ", "the pick wrote its words");
        assert_eq!(picked.mentions, [SessionTag { kind: TagKind::Feature, id: format!("{held}/feature-catalog"), title: "Feature catalog".into(), url: None }]);

        sheet.update_in(cx, |sheet, window, cx| sheet.request.update(cx, |state, cx| state.set_value("Fix the login", window, cx)));
        let gone = sheet.read_with(cx, |sheet, cx| message(sheet, cx));
        assert_eq!(gone.text, "Fix the login");
        assert!(gone.mentions.is_empty(), "the words were taken out, so the tag is not sent: {:?}", gone.mentions);
    }

    #[test]
    fn the_first_message_carries_the_files_and_sketches() {
        let file = crate::job_view::composer::attached(1, "notes.md".into(), "text/markdown".into(), b"hi".to_vec());
        let sketch = crate::sketch::DrawnSketch { id: "d1".into(), title: "Login form".into(), drawing: Default::default() };
        let message = first_message("Fix the login".into(), Vec::new(), vec![file], &[sketch]);
        assert_eq!(message.text, "Fix the login");
        assert_eq!(message.sketches, [ipc::SentSketch { id: "d1".into(), title: "Login form".into() }]);
        let names: Vec<&str> = message.attachments.iter().map(|one| one.name.as_str()).collect();
        assert_eq!(names.len(), 2, "the file, then the sketch's picture: {names:?}");
        assert_eq!(names[0], "notes.md");
        assert_eq!(message.attachments[0].data, "aGk=");
    }
}
