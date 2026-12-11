//! The native Bridge: one window titled "Armada".
//!
//! | Run with | What opens |
//! |---|---|
//! | nothing | The Jobs list on the owner's running Fleet |
//! | `--mock <scenario>` | The same window on mock data (`mock.rs`), with no Fleet |
//! | `--walk <name>` | A native walk in its own window with a walk bar (`walk/`). Fleet adds `--job <id> --url <url> --fleet-port <port>` when the owner presses Open, and `--take <name>=<walk>` for each of its variations |
//! | `--shot-check <scene.html> --out <dir> [--fixtures-dir <dir>] [--against <scene.html>]` | A scene's states drawn with no window on screen and set against the steps of the walk it names; writes `report.json` and a pair of pictures for each state, exits 1 when any has drifted or has no step (`shot_check/`) |
//! | `--walk <name> --check --shots <dir> --against <dir> --out <dir>` | The walk's pictures set against the look he approved, by file name; writes `<out>/report.json` (`ipc::LookReport`), exits 1 when a step drifted or is missing, 2 when the walk did not play (`shot_check/look.rs`) |
//! | `--prototype-pictures <part.json> <dir> [--width <points>]` | One prototype part (`ipc::PrototypePart`) drawn with no window on screen, a PNG a state and `states.json` in `<dir>`, for Fleet to show the phone; exits 1 with one line in `<dir>/trouble.txt` when the scene does not parse (`prototype/pictures.rs`) |
//! | `--walk <name> --check [--shots <dir>] [--hold <ms>] [--pace <ms>] [--width <points>]` | The walk played with no window on screen, 1100 points wide unless `--width` says; exits 1 naming the first step that failed. `--hold` lets each step's animations run before its picture. `--pace` presses Next that long after each step, as a person reading it would |
//!
//! `BRIDGE_NATIVE_EXIT_AFTER_SECS` closes the app after that many seconds, for a run that must not
//! leave a window on someone's screen.
//!
//! `ARMADA_LOG_FILE` names the file launchd points standard output and error at. The app keeps it under
//! `log_file::MAX_BYTES`, rotating it to `.1` and `.2`, because launchd itself cannot.
//!
//! `ARMADA_BRIDGE_QUIT_MARK` names a file the app writes when it quits after its window opened. `scripts/restart`
//! runs the app under launchd through `scripts/bridge-launch`, which reopens it unless that file is there.
//!
//! Only one live app runs: it holds a lock on `bridge-native.lock` in the support folder (`instance.rs`), and a
//! second start brings the first forward. A walk, a mock and a check take no lock.

mod annotate;
#[cfg(test)]
mod as_app;
mod assets;
mod banner;
mod build_notes;
mod capture;
mod card;
mod cockpit;
mod chrome;
mod clash_mark;
mod context_ring;
mod crash;
mod data_source;
mod deep_link;
mod design;
mod dictation;
mod diff;
mod dispatch;
mod dropdown;
mod drafts;
// No screen opens a file yet; the first one that does calls it.
#[allow(dead_code)]
mod editor;
mod features;
mod first_run;
mod fleet;
mod fleet_asks;
mod frames;
mod grid;
mod graph;
mod harness_setup;
mod hiding;
mod history;
// Nothing draws the Cockpit's home grid yet; its blocks wait for it.
#[allow(dead_code)]
mod home;
mod job_parts;
mod job_tokens;
mod job_view;
mod judge_chips;
mod judge_types;
mod ideas;
mod inspect;
mod instance;
mod jobs;
mod keymap;
mod kit;
mod labels;
mod launch_services;
mod lanes_canvas;
mod lanes_editor;
mod link;
mod listen;
mod live_wait;
mod log;
// A screen reads only some of what `look` offers so far.
#[allow(dead_code)]
mod look;
mod menu;
mod merge_strip;
mod option_pictures;
mod page_note;
mod mock;
mod mock_parts;
mod mock_margin;
mod mock_pull_files;
mod move_to_mac;
mod move_to_project;
mod new_project;
mod dials;
mod notify;
mod pairing;
mod pane_tree;
mod palette;
mod parts;
mod paste_link;
mod pasteboard;
mod project_board;
mod point;
mod prototype;
mod shared_picture;
mod shot_check;
mod queued;
mod refusal;
mod restart_fleet;
mod room;
mod revert;
mod reviews;
mod runtime_file;
mod scene;
mod screens;
mod settings;
mod since_looked;
mod sketch;
mod switches;
mod pace_hold;
mod slot_wait;
mod snooze;
mod sketch_png;
mod file_view;
mod syntax;
mod terminal;
mod titlebar;
mod to_review_form;
mod toasts;
mod transport;
mod ui_sounds;
mod usage_page;
mod vitals;
mod voice;
mod waiting_sends;
mod web;
mod walk;
mod ways;
mod whisper;
mod window_place;

/// Written by `cargo xtask verify-vocabulary --write` from `crates/core-model/domain/`. Not edited.
#[allow(dead_code)]
mod generated {
    pub mod actions;
    pub mod vocabulary;
}

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use gpui::{
    div, point, prelude::*, px, App, Context, Entity, TitlebarOptions, Window,
    WindowOptions,
};
use gpui_platform::application;

use fleet::FleetConnection;
use jobs::{JobsList, JobsScreen};
use keymap::KeymapController;
use labels::label_root;
use look::{ActiveLook, LookController};
use menu::MenuController;
use notify::Notifier;
use walk::fleet::WalkFleet;
use walk::window::WalkWindow;

/// What `--help` prints, and what an unread command line prints before it exits.
const USAGE: &str = "\
usage: bridge-native [--mock <scenario>]
       bridge-native --walk <name> [--check] [--shots <dir>] [--against <dir> --out <dir>] [--hold <ms>] [--pace <ms>] [--width <points>] [--height <points>] [--take <name>=<walk>]...
                     [--job <id> --url <url> --fleet-port <port>]
       bridge-native --prototype-shots <dir>
       bridge-native --prototype-pictures <part.json> <dir> [--width <points>]
       bridge-native --system-shots <dir>
       bridge-native --shot-check <scene.html> --out <dir> [--fixtures-dir <dir>] [--against <scene.html>] [--width <points>] [--height <points>]
       bridge-native --list-walks

With no flags it opens on the Fleet this Mac runs.
  --mock <scenario>   open on a mock scenario's data instead
  --walk <name>       open the walk of that name in its own window
  --check             play the walk with no window on screen; exit 0 when it plays to its end
  --shots <dir>       with --check, keep a picture of each step in <dir>
  --against <dir>     with --check and --shots, set each step's picture against the file of that name in <dir>, the look he approved; exit 1 when any drifted or is missing, 2 when the walk did not play
  --hold <ms>         with --shots, let each step's animations run this long before its picture
  --pace <ms>         with --check, press Next this long after each step, as a person would; a step still playing then fails
  --width <points>    the walk's window width
  --height <points>   the walk's window height, with --check
  --take <name>=<walk>  a take the walk's bar offers, once for each, in the bar's order
  --job, --url, --fleet-port  walk a live Job's page on a running Fleet; the three come together
  --prototype-pictures <part.json> <dir>  draw each state of the prototype part in <part.json> with no window on screen, 480 points wide unless --width says, as <dir>/NN-<state>.png with <dir>/states.json listing them, and exit; exit 1 with the reason in <dir>/trouble.txt when it was not drawn
  --prototype-shots <dir>  draw the mock prototype with no window on screen, keep a picture of each state in <dir>, print how long it took to draw, and exit
  --system-shots <dir>  draw the System block of the mock Fleet at 1400 and 900 wide in nine states with no window on screen, keep a picture of each in <dir>, and exit
  --shot-check <scene.html>  draw each state of the scene and the step of the walk it names for that state, compare the two, and exit 1 when any has drifted or has no step
  --out <dir>         with --shot-check or --against, where report.json and each state's or drifted step's side-by-side and difference pictures go
  --fixtures-dir <dir>  with --shot-check, where the scene's fixtures are, the scene's own folder where left out
  --against <scene.html>  with --shot-check, draw this scene's states in the walk's place
  --list-walks        print the name of every walk this build plays, one a line, and exit
  -h, --help          print this and exit
";

/// The flags the command line reads that take a value, and those that stand alone.
const VALUED: [&str; 17] = ["--system-shots", "--shot-check", "--fixtures-dir", "--out", "--against", "--prototype-shots", "--walk", "--job", "--url", "--fleet-port", "--shots", "--hold", "--pace", "--width", "--height", "--take", "--mock"];
const BARE: [&str; 2] = ["--check", "--list-walks"];

/// What the command line asked for.
enum Mode {
    Help,
    /// Fleet asks which walks the build behind his preview plays, before a Job may show one.
    Walks,
    Live,
    /// The mock prototype drawn headless into a directory, and timed.
    Prototype(PathBuf),
    SystemShots(PathBuf),
    /// One prototype part's states drawn headless into a directory, for the phone.
    PrototypePictures { part: PathBuf, dir: PathBuf, width: f32 },
    /// A scene's states set against the built screen's steps, headless.
    ShotCheck(shot_check::Args),
    Mock(String),
    Walk { name: String, check: bool, shots: Option<PathBuf>, look: Option<(PathBuf, PathBuf)>, hold: Option<u64>, pace: Option<u64>, width: Option<f32>, height: Option<f32>, fleet: Option<WalkFleet>, takes: Vec<(String, String)> },
}

fn mode_of(args: &[String]) -> Result<Mode, String> {
    if args.iter().any(|arg| arg == "--help" || arg == "-h") {
        return Ok(Mode::Help);
    }
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        if arg == "--prototype-pictures" {
            rest.next();
            rest.next();
        } else if VALUED.contains(&arg.as_str()) {
            rest.next();
        } else if !BARE.contains(&arg.as_str()) && !arg.starts_with("-psn_") {
            // `-psn_0_…` is what LaunchServices may hand an app it opens; it is not his to type.
            return Err(format!("{arg} is not a flag this app reads"));
        }
    }
    if args.iter().any(|arg| arg == "--list-walks") {
        return Ok(Mode::Walks);
    }
    let value = |flag: &str| args.iter().position(|arg| arg == flag).map(|at| args.get(at + 1).cloned().ok_or(format!("{flag} needs a value")));
    if let Some(dir) = value("--prototype-shots").transpose()? {
        return Ok(Mode::Prototype(PathBuf::from(dir)));
    }
    if let Some(at) = args.iter().position(|arg| arg == "--prototype-pictures") {
        let (Some(part), Some(dir)) = (args.get(at + 1), args.get(at + 2)) else {
            return Err("--prototype-pictures needs <part.json> <dir>".into());
        };
        let width = value("--width").transpose()?.map(|wide| wide.parse::<f32>().map_err(|_| format!("--width {wide} is not a number of points"))).transpose()?;
        return Ok(Mode::PrototypePictures { part: PathBuf::from(part), dir: PathBuf::from(dir), width: width.unwrap_or(prototype::pictures::WIDTH) });
    }
    if let Some(dir) = value("--system-shots").transpose()? {
        return Ok(Mode::SystemShots(PathBuf::from(dir)));
    }
    if let Some(scene) = value("--shot-check").transpose()? {
        let points = |flag: &str| value(flag).transpose().and_then(|wide| wide.map(|wide| wide.parse::<f32>().map_err(|_| format!("{flag} {wide} is not a number of points"))).transpose());
        return Ok(Mode::ShotCheck(shot_check::Args {
            scene: PathBuf::from(scene),
            fixtures_dir: value("--fixtures-dir").transpose()?.map(PathBuf::from),
            out: value("--out").transpose()?.map(PathBuf::from).ok_or("--shot-check needs --out <dir>")?,
            against: value("--against").transpose()?.map(PathBuf::from),
            width: points("--width")?,
            height: points("--height")?,
        }));
    }
    if let Some(name) = value("--walk").transpose()? {
        let fleet = match (value("--job").transpose()?, value("--url").transpose()?, value("--fleet-port").transpose()?) {
            (Some(job), Some(url), Some(port)) => {
                Some(WalkFleet { job, url, port: port.parse().map_err(|_| format!("--fleet-port {port} is not a port"))? })
            }
            (None, None, None) => None,
            _ => return Err("--job, --url and --fleet-port come together".into()),
        };
        let shots = value("--shots").transpose()?.map(PathBuf::from);
        let width = value("--width").transpose()?.map(|wide| wide.parse::<f32>().map_err(|_| format!("--width {wide} is not a number of points"))).transpose()?;
        let height = value("--height").transpose()?.map(|tall| tall.parse::<f32>().map_err(|_| format!("--height {tall} is not a number of points"))).transpose()?;
        let hold = value("--hold").transpose()?.map(|ms| ms.parse::<u64>().map_err(|_| format!("--hold {ms} is not a number of milliseconds"))).transpose()?;
        let pace = value("--pace").transpose()?.map(|ms| ms.parse::<u64>().map_err(|_| format!("--pace {ms} is not a number of milliseconds"))).transpose()?;
        // `--take <name>=<walk>`, once for each take, in the bar's order.
        let takes = args
            .windows(2)
            .filter(|pair| pair[0] == "--take")
            .map(|pair| pair[1].rsplit_once('=').map(|(name, walk)| (name.to_string(), walk.to_string())).ok_or(format!("--take {} is not <name>=<walk>", pair[1])))
            .collect::<Result<_, _>>()?;
        // `--against <dir> --out <dir>`: the walk's pictures set against the look he approved.
        let look = match (value("--against").transpose()?, value("--out").transpose()?) {
            (Some(against), Some(out)) => Some((PathBuf::from(against), PathBuf::from(out))),
            (None, None) => None,
            _ => return Err("--against and --out come together".into()),
        };
        if look.is_some() && !(args.iter().any(|arg| arg == "--check") && shots.is_some()) {
            return Err("--against needs --check and --shots <dir>".into());
        }
        return Ok(Mode::Walk { name, check: args.iter().any(|arg| arg == "--check"), shots, look, hold, pace, width, height, fleet, takes });
    }
    if let Some(scenario) = value("--mock").transpose()? {
        return Ok(Mode::Mock(scenario));
    }
    Ok(Mode::Live)
}

/// What every window of the app needs before it opens: gpui-component, the look, the keys.
pub fn init_app(cx: &mut App) {
    gpui_component::init(cx);
    look::init(cx);
    walk::window::bind(cx);
    jobs::bind(cx);
    job_view::bind(cx);
    titlebar::bind(cx);
    toasts::bind(cx);
    merge_strip::bind(cx);
    annotate::bind(cx);
    dispatch::screen::bind(cx);
    history::bind(cx);
    file_view::bind(cx);
    terminal::init(cx);
    keymap::install(&keymap::Rebinding::default(), cx);
    menu::install(cx);
}

/// The doors of the Job view and the sheet, for a test that builds a screen holding them without the rest of `init_app`.
#[cfg(test)]
pub(crate) fn hand_in_screens(cx: &mut App) {
    job_view::hand_in(cx);
    dispatch::screen::hand_in(cx);
}

/// The window's root on a live Fleet or on mock data.
struct Shell {
    screen: gpui::AnyView,
    _fleet: Option<(Entity<FleetConnection>, Entity<LookController>, Entity<KeymapController>, Entity<MenuController>, Entity<Notifier>, Entity<history::Keeper>)>,
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // What a library widget inherits; gpui's own text colour is black.
        let text = cx.look().color(look::token::FG_DEFAULT);
        // A press anywhere in the window is heard here first, so a control that stops it still clicks.
        label_root(
            div()
                .size_full()
                .text_color(text)
                .capture_any_mouse_down(ui_sounds::pressed)
                .child(self.screen.clone())
                .children(option_pictures::over(window, cx))
                .children(file_view::over(window, cx)),
        )
    }
}

pub fn run() -> ExitCode {
    // launchd's own file cannot rotate, so the app caps the one `ARMADA_LOG_FILE` names (`log-file`).
    log_file::keep_capped_from_env();
    data_source::install(Box::new(mock::source::Fixtures));
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = match mode_of(&args) {
        Ok(mode) => mode,
        Err(why) => {
            eprintln!("{why}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    if let Mode::Help = mode {
        print!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    if let Mode::Walks = mode {
        walk::WALKS.iter().for_each(|walk| println!("{}", walk.name));
        return ExitCode::SUCCESS;
    }
    if let Mode::Prototype(dir) = &mode {
        return match prototype::shots::run(dir, 9) {
            Ok(()) => ExitCode::SUCCESS,
            Err(why) => {
                log::Note::warn("the prototype was not drawn").field("why", why).emit();
                ExitCode::FAILURE
            }
        };
    }
    if let Mode::PrototypePictures { part, dir, width } = &mode {
        return match prototype::pictures::run(part, dir, *width) {
            Ok(()) => ExitCode::SUCCESS,
            Err(why) => {
                // Fleet reads why from the folder, one line.
                let _ = std::fs::create_dir_all(dir).and_then(|()| std::fs::write(dir.join(prototype::pictures::TROUBLE), why.replace('\n', " ")));
                log::Note::warn("the prototype pictures were not drawn").field("why", why).emit();
                ExitCode::FAILURE
            }
        };
    }
    if let Mode::SystemShots(dir) = &mode {
        return match project_board::system::shots::shoot(dir) {
            Ok(()) => ExitCode::SUCCESS,
            Err(why) => {
                log::Note::warn("the System block was not drawn").field("why", why).emit();
                ExitCode::FAILURE
            }
        };
    }
    if let Mode::ShotCheck(args) = &mode {
        return match shot_check::run(args) {
            Ok(report) => {
                for pair in &report.pairs {
                    log::Note::info("a state set against the built screen").field("state", pair.state.as_str()).field("status", format!("{:?}", pair.status)).field("mean", pair.mean.map(|mean| format!("{mean:.5}")).unwrap_or_default()).field("share", pair.share.map(|share| format!("{share:.4}")).unwrap_or_default()).emit();
                }
                if report.ok {
                    ExitCode::SUCCESS
                } else {
                    log::Note::warn("the build drifted from the scene").field("report", args.out.join("report.json").display().to_string()).emit();
                    ExitCode::FAILURE
                }
            }
            Err(why) => {
                log::Note::warn("the shot check did not run").field("why", why).emit();
                ExitCode::FAILURE
            }
        };
    }
    if let Mode::Walk { name, check: true, shots, look, hold, pace, width, height, takes, .. } = &mode {
        let Some(walk) = walk::named(name) else {
            log::Note::warn("no walk by that name").field("walk", name.as_str()).emit();
            return if look.is_some() { ExitCode::from(2) } else { ExitCode::FAILURE };
        };
        return match walk::check::run(walk, walk::window::takes_of(takes), shots.clone(), *hold, *pace, *width, *height) {
            Ok(()) => {
                log::Note::info("the walk played to its end").field("walk", walk.name).emit();
                let (Some((against, out)), Some(shots)) = (look, shots) else {
                    return ExitCode::SUCCESS;
                };
                // Against the look he approved: 1 when a step drifted or is missing, 2 when the report could not be made.
                match shot_check::look::report(walk.name, walk.steps.len(), shots, against, out).and_then(|report| shot_check::look::write(&report, out).map(|()| report)) {
                    Ok(report) => {
                        for step in &report.steps {
                            log::Note::info("a step set against the look he approved").field("step", step.step.to_string()).field("drifted", step.drifted.to_string()).field("missing", step.missing.to_string()).field("mean", format!("{:.5}", step.mean)).field("cells", format!("{:.4}", step.cells)).emit();
                        }
                        if report.drifted {
                            ExitCode::FAILURE
                        } else {
                            ExitCode::SUCCESS
                        }
                    }
                    Err(why) => {
                        log::Note::warn("the walk was not set against the look he approved").field("walk", walk.name).field("why", why).emit();
                        ExitCode::from(2)
                    }
                }
            }
            Err(why) => {
                // Fleet tells the Job this note's `why`, the last line a headless play writes.
                log::Note::warn("the walk did not play").field("walk", walk.name).field("why", why).emit();
                if look.is_some() { ExitCode::from(2) } else { ExitCode::FAILURE }
            }
        };
    }

    // One live app at a time, whichever way it was opened. Held to the end of `main`; the OS frees it with the process.
    let _instance = if matches!(mode, Mode::Live) {
        match instance::claim(std::env::var_os("ARMADA_BRIDGE_QUIT_MARK").map(PathBuf::from)) {
            instance::Claim::Leave => return ExitCode::SUCCESS,
            instance::Claim::Instance(file) => file,
        }
    } else {
        None
    };

    let app = application().with_assets(assets::Assets);
    // macOS hands links over before the app is ready and on its own thread of control, so they cross a
    // channel to a task that reads them where the app can be reached. The bundle's `Info.plist` claims
    // the scheme (`scripts/native-app`); `deep_link.rs` holds a link until Fleet has answered.
    let (links, arrived) = async_channel::unbounded::<String>();
    app.on_open_urls(move |addresses| {
        for address in addresses {
            let _ = links.try_send(address);
        }
    });
    app.run(move |cx: &mut App| {
        init_app(cx);
        // The finder and the viewer read the mock's files until Fleet answers them.
        if !matches!(mode, Mode::Live) {
            file_view::use_files(std::sync::Arc::new(mock::files::MockFiles::default()), cx);
        }
        // Only the live app keeps what he typed across a restart: a walk, a mock and a test never read or write his file.
        if matches!(mode, Mode::Live) {
            crash::install(cx);
            drafts::persist(drafts::file(), cx);
            build_notes::persist(build_notes::opened_file(), cx);
            launch_services::point_at_current_build();
            pairing::follow(cx);
            job_view::keep_arrangements(cx);
        }
        cx.spawn(async move |cx| {
            while let Ok(address) = arrived.recv().await {
                match deep_link::arrive(&address) {
                    Some(link) => cx.update(|cx| deep_link::deliver(&link, cx)),
                    None => log::Note::info("an address this app does not open was handed to it").field("address", address).emit(),
                }
            }
        })
        .detach();
        // Only the live app opens where it was left; a walk, a mock and a test open centred.
        let place = matches!(mode, Mode::Live).then(window_place::file).flatten();
        let bounds = window_place::opening(place.as_deref(), cx);
        let options = |title: String| WindowOptions {
            window_bounds: Some(bounds),
            // Frameless, as Electron's `titleBarStyle: "hiddenInset"`: the app draws its own title row, and the
            // traffic lights sit where Electron puts them, 16 down a 44px row (`classic-final:apps/desktop/src/main/index.ts`).
            titlebar: Some(TitlebarOptions {
                title: Some(title.into()),
                appears_transparent: true,
                traffic_light_position: Some(point(px(18.), px(16.))),
            }),
            ..Default::default()
        };
        let opened = match mode {
            // Printed and gone before the app starts.
            Mode::Help | Mode::Walks | Mode::Prototype(_) | Mode::PrototypePictures { .. } | Mode::SystemShots(_) | Mode::ShotCheck(_) => Ok(()),
            Mode::Live => cx
                .open_window(options("Armada".into()), |window, cx| {
                    ui_sounds::allow();
                    let fleet = cx.new(FleetConnection::new);
                    job_view::follow_shells(&fleet, cx);
                    terminal::shells::hold_live(&fleet, cx);
                    hiding::hold_live(&fleet, cx);
                    titlebar::offer_crash(&fleet, cx);
                    scene::mock_view::hold_live(&fleet, cx);
                    let look = cx.new(|cx| LookController::new(&fleet, window, cx));
                    let keys = cx.new(|cx| KeymapController::new(&fleet, cx));
                    let menu = cx.new(|cx| MenuController::new(&fleet, cx));
                    MenuController::handle_revert(&menu, cx);
                    let jobs = cx.new(|cx| JobsList::live(&fleet, cx));
                    let focus = jobs.read(cx).focus_handle().clone();
                    window.focus(&focus, cx);
                    let notifier = cx.new(|cx| Notifier::new(&fleet, &jobs, window.window_handle(), cx));
                    let jobs_screen = cx.new(|cx| JobsScreen::new(jobs, None, window, cx));
                    let cockpit = cx.new(|cx| cockpit::CockpitScreen::live(jobs_screen.clone(), &fleet, window, cx));
                    // The sheet over the Cockpit: ⌘N and `n` open it, and its Start goes to this Fleet.
                    let screen = cx.new(|cx| dispatch::DispatchScreen::new(jobs_screen, &[], window, cx).over(cockpit.clone().into()));
                    screen.update(cx, |screen, cx| screen.live_notes(window, cx));
                    // Settings over all of it: the title bar's Settings, the macOS menu's and ⌘, open it.
                    let screen = cx.new(|cx| settings::SettingsScreen::live(screen.into(), &fleet, window, cx));
                    // While he has not said how he works with Jobs, the first-run screen is over all of it.
                    let settings = screen.read(cx).overlay.clone();
                    // ⌘[ and ⌘] go back and forward through the places he has been, Settings among them.
                    let window_handle = window.window_handle();
                    let history = cx.new(|cx| history::Keeper::new(cockpit, settings.clone(), window_handle, cx));
                    let screen = cx.new(|cx| first_run::FirstRunScreen::new(screen.into(), settings, Some(&fleet), cx));
                    cx.new(|cx| {
                        if let Some(place) = place.clone() {
                            window_place::follow(place, window, cx);
                        }
                        Shell { screen: screen.into(), _fleet: Some((fleet, look, keys, menu, notifier, history)) }
                    })
                })
                .map(|_| ()),
            Mode::Mock(scenario) => match mock::jobs(&scenario).and_then(|records| Ok((records, mock::threads(&scenario)?))) {
                Ok((records, threads)) => cx
                    .open_window(options("Armada".into()), |window, cx| {
                        let jobs = cx.new(|cx| JobsList::mock(&records, cx));
                        let focus = jobs.read(cx).focus_handle().clone();
                    window.focus(&focus, cx);
                        // The Usage page's scenarios open on the page itself, inside the Cockpit's screen that holds it.
                        if usage_page::is_scenario(&scenario) {
                            titlebar::scenes::begin(cx);
                            let screen = cx.new(|cx| JobsScreen::new(jobs, None, window, cx));
                            let held = cx.new(|cx| cockpit::CockpitScreen::mock_usage(screen, window, cx));
                            return cx.new(|_| Shell { screen: held.into(), _fleet: None });
                        }
                        // So do the Vitals page's.
                        if vitals::is_scenario(&scenario) {
                            titlebar::scenes::begin(cx);
                            let screen = cx.new(|cx| JobsScreen::new(jobs, None, window, cx));
                            let held = cx.new(|cx| cockpit::CockpitScreen::mock_vitals(screen, window, cx));
                            return cx.new(|_| Shell { screen: held.into(), _fleet: None });
                        }
                        // And the Design place's.
                        if design::is_scenario(&scenario) {
                            titlebar::scenes::begin(cx);
                            let screen = cx.new(|cx| JobsScreen::new(jobs, None, window, cx));
                            let held = cx.new(|cx| cockpit::CockpitScreen::mock_design(screen, window, cx));
                            return cx.new(|_| Shell { screen: held.into(), _fleet: None });
                        }
                        let screen = cx.new(|cx| JobsScreen::new(jobs, Some(threads), window, cx)).into();
                        cx.new(|_| Shell { screen, _fleet: None })
                    })
                    .map(|_| ()),
                Err(why) => Err(anyhow::anyhow!(why)),
            },
            Mode::Walk { name, fleet, takes, .. } => match walk::named(&name) {
                Some(walk) => {
                    let closing = fleet.clone();
                    cx.on_window_closed(move |_, _| {
                        if let Some(fleet) = &closing {
                            if let Err(why) = fleet.closed() {
                                log::Note::warn("Fleet was not told the walk closed").field("why", why).emit();
                            }
                        }
                    })
                    .detach();
                    cx.open_window(options(format!("{} walk", walk.title)), |window, cx| cx.new(|cx| WalkWindow::new(walk, fleet, walk::window::takes_of(&takes), window, cx)))
                        .map(|_| ())
                }
                None => Err(anyhow::anyhow!("no walk named {name}")),
            },
        };
        if let Err(why) = opened {
            log::Note::warn("the window did not open").field("why", why.to_string()).emit();
            cx.quit();
            return;
        }
        // A quit the person meant leaves this mark, so `scripts/bridge-launch` can tell it from a crash
        // or a kill and have launchd reopen the app only then. Not written when the window did not open.
        if let Some(mark) = std::env::var_os("ARMADA_BRIDGE_QUIT_MARK") {
            cx.on_app_quit(move |_| {
                let _ = std::fs::write(&mark, "");
                std::future::ready(())
            })
            .detach();
        }
        cx.on_window_closed(|cx, _window| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        cx.activate(true);

        if let Some(seconds) = std::env::var("BRIDGE_NATIVE_EXIT_AFTER_SECS").ok().and_then(|seconds| seconds.parse::<u64>().ok()) {
            cx.spawn(async move |cx| {
                cx.background_executor().timer(Duration::from_secs(seconds)).await;
                cx.update(|cx| cx.quit());
            })
            .detach();
        }
    });
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_walk_reads_each_take_as_a_name_and_a_walk_in_the_bars_order() {
        let args: Vec<String> =
            ["--walk", "jobs-list", "--take", "List=jobs-list", "--take", "Hull tint=jobs-lamps"].map(String::from).to_vec();
        let Ok(Mode::Walk { takes, .. }) = mode_of(&args) else { panic!("a walk") };
        assert_eq!(takes, vec![("List".into(), "jobs-list".into()), ("Hull tint".into(), "jobs-lamps".into())]);
        let walks = walk::window::takes_of(&takes);
        assert_eq!(walks.iter().map(|take| take.walk.name).collect::<Vec<_>>(), ["jobs-list", "jobs-lamps"]);

        let bad: Vec<String> = ["--walk", "jobs-list", "--take", "Pennant"].map(String::from).to_vec();
        assert!(mode_of(&bad).is_err(), "a take with no walk");
    }

    #[test]
    fn help_is_read_anywhere_and_an_unknown_flag_is_refused() {
        let args = |line: &[&str]| line.iter().map(|arg| arg.to_string()).collect::<Vec<_>>();
        assert!(matches!(mode_of(&args(&["--help"])), Ok(Mode::Help)));
        assert!(matches!(mode_of(&args(&["--walk", "jobs-list", "-h"])), Ok(Mode::Help)));
        assert_eq!(mode_of(&args(&["--walks", "jobs-list"])).err().as_deref(), Some("--walks is not a flag this app reads"));
        assert!(mode_of(&args(&["--walk", "jobs-list", "--check", "--width", "800"])).is_ok(), "a value is not read as a flag");
        assert!(matches!(mode_of(&args(&["-psn_0_123456"])), Ok(Mode::Live)), "LaunchServices' own argument passes");
        assert!(matches!(mode_of(&args(&["--list-walks"])), Ok(Mode::Walks)));
    }

    #[test]
    fn prototype_pictures_read_a_part_and_a_folder_at_a_phones_width_unless_told() {
        let args = |line: &[&str]| line.iter().map(|arg| arg.to_string()).collect::<Vec<_>>();
        let Ok(Mode::PrototypePictures { part, dir, width }) = mode_of(&args(&["--prototype-pictures", "part.json", "out"])) else { panic!("prototype pictures") };
        assert_eq!((part, dir, width), (PathBuf::from("part.json"), PathBuf::from("out"), 480.));
        let Ok(Mode::PrototypePictures { width, .. }) = mode_of(&args(&["--prototype-pictures", "part.json", "out", "--width", "390"])) else { panic!("prototype pictures") };
        assert_eq!(width, 390.);
        assert_eq!(mode_of(&args(&["--prototype-pictures", "part.json"])).err().as_deref(), Some("--prototype-pictures needs <part.json> <dir>"));
    }
}
