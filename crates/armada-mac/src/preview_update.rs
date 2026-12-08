//! Local, agent-staged Armada Preview bundle updates.

mod pair;

use pair::{FleetLock, FleetPair};

use std::{
    fs,
    io,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use gpui::{div, prelude::*, Context, Div};
use gpui_component::button::{Button, ButtonVariants};

use crate::{look::home_fixture_tokens::Tokens, onboarding::Onboarding, words};

const APP: &str = "Armada Preview.app";
const EXECUTABLE: &str = "Contents/MacOS/Armada Preview";
const ID_REQUIREMENT: &str = "=identifier \"dev.armada.mac.preview\"";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Update,
    Revert,
}

impl Action {
    fn from_arg(arg: &str) -> Option<Self> {
        match arg {
            "--apply-preview-update" => Some(Self::Update),
            "--revert-preview-update" => Some(Self::Revert),
            _ => None,
        }
    }

    fn arg(self) -> &'static str {
        match self {
            Self::Update => "--apply-preview-update",
            Self::Revert => "--revert-preview-update",
        }
    }
}

#[derive(Clone)]
pub(crate) struct Install {
    bundle: PathBuf,
    updates: PathBuf,
}

#[derive(Clone, Default, PartialEq, Eq)]
pub(crate) struct Status {
    note: Option<String>,
    can_revert: bool,
    update_fleet: bool,
    revert_fleet: bool,
    error: Option<String>,
}

impl Status {
    pub(crate) fn entry_word(&self) -> &'static str {
        if self.note.is_some() { "preview_update.available" } else { "preview_update.title" }
    }
}

impl Install {
    pub(crate) fn current() -> Option<Self> {
        let binary = std::env::current_exe().ok()?;
        let bundle = binary.parent()?.parent()?.parent()?;
        if bundle.file_name()? != APP || binary != bundle.join(EXECUTABLE) {
            return None;
        }
        Some(Self { bundle: bundle.to_owned(), updates: bundle.parent()?.join(".armada-preview-updates") })
    }

    pub(crate) fn record_pair_support(&self) {
        let Ok(info) = Command::new("/usr/bin/codesign").args(["-dvv"]).arg(&self.bundle).output() else { return };
        let detail = String::from_utf8_lossy(&info.stderr);
        let Some(hash) = detail.lines().find_map(|line| line.strip_prefix("CDHash=")) else { return };
        if fs::create_dir_all(&self.updates).is_ok() {
            let _ = fs::write(self.updates.join("pair-supported.txt"), hash);
        }
    }

    fn source(&self, action: Action) -> PathBuf {
        self.updates.join(match action {
            Action::Update => "ready/Armada Preview.app",
            Action::Revert => "previous.app",
        })
    }

    fn pair_path(&self, action: Action) -> PathBuf {
        self.updates.join(match action {
            Action::Update => "ready/fleet-pair.json",
            Action::Revert => "previous-fleet.json",
        })
    }

    pub(crate) fn status(&self) -> Status {
        Status {
            note: self.source(Action::Update).is_dir().then(|| fs::read_to_string(self.updates.join("ready/note.txt")).ok()).flatten(),
            can_revert: self.source(Action::Revert).is_dir(),
            update_fleet: self.pair_path(Action::Update).is_file(),
            revert_fleet: self.pair_path(Action::Revert).is_file(),
            error: fs::read_to_string(self.updates.join("last-error.txt")).ok(),
        }
    }

    fn request(&self, action: Action) -> io::Result<()> {
        if !self.source(action).is_dir() {
            return Err(io::Error::new(io::ErrorKind::NotFound, words::get("preview_update.no_candidate")));
        }
        Command::new(self.bundle.join(EXECUTABLE)).arg(action.arg()).arg(std::process::id().to_string())
            .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
        Ok(())
    }

    fn swap(&self, action: Action, parent: u32) -> Result<(), Box<dyn std::error::Error>> {
        fs::create_dir_all(&self.updates)?;
        let lock = self.updates.join("busy");
        fs::create_dir(&lock)?;
        let result = self.swap_locked(action, parent, &lock);
        if let Err(why) = &result {
            let _ = fs::write(self.updates.join("last-error.txt"), why.to_string());
            if action == Action::Update && !lock.join("prior.app").exists() {
                let _ = fs::rename(self.updates.join("ready"), lock.join("failed"));
            }
        }
        // An interrupted or failed recovery retains the saved bundle for manual recovery.
        let needs_recovery = lock.join("prior.app").exists()
            || lock.join("recovery-required").exists() || (result.is_err() && lock.join("healthy").exists());
        if !needs_recovery {
            let _ = fs::remove_dir_all(&lock);
        }
        result
    }

    fn swap_locked(&self, action: Action, parent: u32, work: &Path) -> Result<(), Box<dyn std::error::Error>> {
        let source = self.source(action);
        let ready = self.updates.join("ready");
        let _ = fs::remove_file(self.updates.join("last-error.txt"));
        let incoming = work.join("incoming.app");
        let prior = work.join("prior.app");
        let previous = self.source(Action::Revert);
        let displaced_previous = work.join("older.app");
        run("/usr/bin/ditto".as_ref(), &[source.as_os_str(), incoming.as_os_str()])?;
        run("/usr/bin/codesign".as_ref(), &[
            "--verify".as_ref(), "--deep".as_ref(), "--strict".as_ref(),
            "-R".as_ref(), ID_REQUIREMENT.as_ref(), incoming.as_os_str(),
        ])?;
        if !incoming.join(EXECUTABLE).is_file() {
            return Err("The candidate does not contain the Armada Preview executable.".into());
        }
        let pair = FleetPair::read(&self.pair_path(action))?;
        let driver = pair.as_ref().map(|pair| pair.driver(action == Action::Revert)).transpose()?;
        let _fleet_lock = pair.as_ref().map(|_| FleetLock::acquire()).transpose()?;
        wait_for_exit(parent)?;
        if let Some((pair, driver)) = pair.as_ref().zip(driver.as_deref()) {
            if let Err(why) = pair.transition(driver, action == Action::Revert) {
                if !pair.still_on_source() {
                    let _ = fs::write(work.join("recovery-required"), []);
                }
                return Err(why.into());
            }
        }
        if let Err(why) = self.replace_bundle(&incoming, &prior, work) {
            if let Some((pair, driver)) = pair.as_ref().zip(driver.as_deref()) {
                if let Err(rollback) = pair.reverse().transition(driver, true) {
                    let _ = fs::write(work.join("recovery-required"), []);
                    return Err(format!("{why}. Fleet could not be reverted: {rollback}").into());
                }
            }
            return Err(why);
        }
        if previous.exists() {
            fs::rename(&previous, displaced_previous)?;
        }
        fs::rename(&prior, previous)?;
        let back = self.pair_path(Action::Revert);
        if let Some(pair) = pair {
            pair.reverse().save(&back)?;
        } else if back.exists() {
            fs::remove_file(back)?;
        }
        if action == Action::Update {
            fs::rename(ready, work.join("used"))?;
        }
        Ok(())
    }

    fn replace_bundle(&self, incoming: &Path, prior: &Path, work: &Path) -> Result<(), Box<dyn std::error::Error>> {
        fs::rename(&self.bundle, prior)?;
        if let Err(why) = fs::rename(incoming, &self.bundle) {
            fs::rename(prior, &self.bundle)?;
            return Err(why.into());
        }

        let check_in = work.join("healthy");
        let healthy = self.launch(true).and_then(|mut launched| {
            wait_for_start(&mut launched, &check_in)
        });
        if let Err(why) = healthy {
            fs::rename(&self.bundle, incoming)?;
            fs::rename(prior, &self.bundle)?;
            fs::write(self.updates.join("last-error.txt"), why.to_string())?;
            return Err(why.into());
        }
        Ok(())
    }

    fn launch(&self, check_in: bool) -> io::Result<Child> {
        let mut child = Command::new(self.bundle.join(EXECUTABLE));
        if check_in {
            child.arg("--preview-update-check-in");
        }
        child.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()
    }
}

fn run(program: &std::ffi::OsStr, args: &[&std::ffi::OsStr]) -> io::Result<()> {
    let result = Command::new(program).args(args).output()?;
    if result.status.success() {
        Ok(())
    } else {
        Err(io::Error::other(String::from_utf8_lossy(&result.stderr).trim().to_owned()))
    }
}

fn wait_for_exit(pid: u32) -> io::Result<()> {
    let start = Instant::now();
    while Command::new("/bin/ps").args(["-p", &pid.to_string(), "-o", "pid="])
        .output()?.status.success()
    {
        if start.elapsed() >= Duration::from_secs(15) {
            return Err(io::Error::other("Armada Preview did not exit before the update."));
        }
        thread::sleep(Duration::from_millis(100));
    }
    Ok(())
}

fn wait_for_start(child: &mut Child, check_in: &Path) -> io::Result<()> {
    let start = Instant::now();
    loop {
        if child.try_wait()?.is_some() {
            return Err(io::Error::other("The candidate quit during startup. Restored the previous build."));
        }
        if check_in.is_file() {
            return Ok(());
        }
        if start.elapsed() >= Duration::from_secs(15) {
            child.kill()?;
            child.wait()?;
            return Err(io::Error::other("The candidate did not finish startup. Restored the previous build."));
        }
        thread::sleep(Duration::from_millis(100));
    }
}

pub fn run_if_requested() -> Option<i32> {
    let mut args = std::env::args().skip(1);
    let action = Action::from_arg(&args.next()?)?;
    let parent = args.next().and_then(|arg| arg.parse::<u32>().ok()).filter(|pid| *pid > 1);
    match (Install::current(), parent) {
        (Some(install), Some(parent)) => match install.swap(action, parent) {
            Ok(()) => Some(0),
            Err(why) => {
                eprintln!("{why}");
                if !install.updates.join("busy").exists() && wait_for_exit(parent).is_ok()
                    && install.bundle.join(EXECUTABLE).is_file()
                {
                    let _ = install.launch(false);
                }
                Some(1)
            }
        },
        _ => Some(2),
    }
}

pub(crate) fn check_in() {
    let requested = std::env::args_os().nth(1).is_some_and(|arg| arg == "--preview-update-check-in");
    if let Some(install) = Install::current().filter(|_| requested) {
        let _ = fs::write(install.updates.join("busy/healthy"), []);
    }
}

pub(crate) fn render(install: &Install, status: &Status, look: &Tokens, cx: &mut Context<Onboarding>) -> Div {
    let update = install.clone();
    let revert = install.clone();
    crate::chartroom::card(look, look.color("surface-container"))
        .child(words::get("preview_update.intro"))
        .child(div().child(status.note.clone().unwrap_or_else(|| words::get("preview_update.current").to_owned())))
        .when(status.note.is_some() && status.update_fleet, |card| card.child(words::get("preview_update.with_fleet")))
        .when(status.can_revert && status.revert_fleet, |card| card.child(words::get("preview_update.revert_fleet")))
        .children(status.error.clone().map(|error| div().text_color(look.color("warning")).child(error)))
        .child(div().flex().gap(look.length("item-gap"))
            .when(status.note.is_some(), |row| row.child(
                Button::new("preview_update.apply").primary().label(words::get("preview_update.apply"))
                    .on_click(cx.listener(move |this, _, _, cx| this.apply_preview_update(update.request(Action::Update), cx)))))
            .when(status.can_revert, |row| row.child(
                Button::new("preview_update.revert").label(words::get("preview_update.revert"))
                    .on_click(cx.listener(move |this, _, _, cx| this.apply_preview_update(revert.request(Action::Revert), cx))))))
}
