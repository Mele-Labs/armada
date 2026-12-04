//! The hot window: the train run in a second window beside the app, a debug Bridge that dioxus-cli serves from
//! the train's tree and patches as each car boards. `docs/concepts/fleet.md`, *The hot window*.
//!
//! **Only while `features.hotWindow` and the train are on.** Fleet keeps `.armada/train` at the ready cars merged on
//! main, and runs `dx serve --hot-patch` there once; dx watches the tree, so a car that boards reaches the window
//! within seconds and nothing here restarts it. The person's own app is never touched: he swaps onto the train's
//! release build when he chooses.
//!
//! **The `dx` Fleet runs is the one `features.hotWindowDx` names**, else `dioxus-cli/bin/dx` in the support folder,
//! never the one on `PATH`, and only once it answers as dioxus-cli 0.7. What stands in the way is said on the
//! console once, and kept for what reads [`Fleet::hot_window_state`].

use std::net::TcpListener;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use core_model::{FieldValue, Level};
use tokio::process::Child;

use crate::daemon::Fleet;
use crate::Detached;

/// The dioxus-cli the native app's `dioxus-devtools` is pinned to speak with.
pub const DX_SERIES: &str = "dioxus 0.7.";

/// Where the native app is, below the tree.
const APP: &str = "crates/bridge-native";

/// What dx passes the app so it knows it is the train's window: it skips the one-Bridge lock and says so in its title.
pub const TRAIN_WINDOW_ARG: &str = "--train-window";

/// Where the hot window stands, as the person would be told it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HotWindowState {
    Off,
    /// `dx serve` runs from the train's tree, which holds this tree id.
    Running { tree: String },
    /// No dx answers at the path, or it is not dioxus-cli 0.7: the path and what it said.
    NoDx { path: PathBuf, said: String },
    /// The tree could not be moved, or dx would not start or stopped: one line of why.
    Stopped(String),
}

#[derive(Default)]
struct Held {
    child: Option<Child>,
    state: Option<HotWindowState>,
}

/// The `dx serve` Fleet holds, and what was last said of it. In memory: a Fleet that starts serves it again.
#[derive(Default)]
pub struct HotWindow {
    held: Mutex<Held>,
}

/// What `dx --version` said, where it reads as the pinned series.
pub fn dx_fits(said: &str) -> bool {
    said.trim().starts_with(DX_SERIES)
}

/// The `dx` named, `~` read as home, or the support folder's.
pub fn dx_path(named: &str, home: &Path, support: &Path) -> PathBuf {
    let named = named.trim();
    match named {
        "" => support.join("dioxus-cli/bin/dx"),
        _ => match named.strip_prefix("~/") {
            Some(rest) => home.join(rest),
            None => PathBuf::from(named),
        },
    }
}

impl Fleet {
    /// Whether the hot window should run: its setting and the train are on.
    fn hot_window_wanted(&self) -> bool {
        self.machine_settings().now().get(config::settings::HOT_WINDOW) && self.train_on()
    }

    /// Where the hot window stands now.
    pub fn hot_window_state(&self) -> HotWindowState {
        let held = self.previewing().hot.held.lock().unwrap_or_else(PoisonError::into_inner);
        held.state.clone().unwrap_or(HotWindowState::Off)
    }

    /// The sweep's part: the tree moved to the ready cars, and `dx serve` started where it is wanted and not
    /// running, or stopped where it is no longer wanted. Each new state is said once.
    pub async fn hot_window_watched(&self) {
        if !self.hot_window_wanted() {
            self.hot_window_stopped();
            return self.hot_window_said(HotWindowState::Off);
        }
        let Some((checkout, _)) = self.preview_place() else { return };
        let tips: Vec<String> = {
            let store = self.store().lock().await;
            self.preview_listed(&store).into_iter().filter(|offer| offer.state == crate::previewing::READY).map(|offer| offer.tip).collect()
        };
        let root = checkout.clone();
        let moved = tokio::task::spawn_blocking(move || adapters::preview_check::train_tree_at(&root, crate::previewing::MAIN, &tips)).await;
        let (tree, id) = match moved {
            Ok(Ok(moved)) => moved,
            Ok(Err(why)) => return self.hot_window_said(HotWindowState::Stopped(why)),
            Err(why) => return self.hot_window_said(HotWindowState::Stopped(why.to_string())),
        };
        if self.hot_window_running() {
            return self.hot_window_said(HotWindowState::Running { tree: id });
        }
        let home = self.host().home.clone();
        let named = self.machine_settings().now().get(config::settings::HOT_WINDOW_DX);
        let dx = dx_path(&named, Path::new(&home), &crate::runtime::support_dir(&home));
        let said = dx_version(&dx).await;
        if !dx_fits(&said) {
            return self.hot_window_said(HotWindowState::NoDx { path: dx, said });
        }
        match self.hot_window_served(&dx, &tree) {
            Ok(child) => {
                self.previewing().hot.held.lock().unwrap_or_else(PoisonError::into_inner).child = Some(child);
                self.hot_window_said(HotWindowState::Running { tree: id });
            }
            Err(why) => self.hot_window_said(HotWindowState::Stopped(format!("dx serve would not start: {why}"))),
        }
    }

    /// `dx serve --hot-patch` of the native app in `tree`, at utility priority, in a group of its own that the orphan
    /// sweep ends if this Fleet is gone.
    fn hot_window_served(&self, dx: &Path, tree: &Path) -> std::io::Result<Child> {
        let app = tree.join(APP);
        let port = TcpListener::bind("127.0.0.1:0")?.local_addr()?.port().to_string();
        let args: Vec<String> = [
            "serve", "--hot-patch", "--platform", "macos", "--features", "hot", "--profile", "hot", "--open", "false", "--interactive",
            "false", "--port", &port, &format!("--args={TRAIN_WINDOW_ARG}"),
        ]
        .iter()
        .map(|word| word.to_string())
        .collect();
        let (program, args) = checks_runner::Priority::Low.command(dx.to_string_lossy().into_owned(), args, &app);
        let log = std::fs::File::create(crate::runtime::support_dir(&self.host().home).join("hot-window.log"))?;
        Detached::program(program).args(args).in_directory(&app).writing_output_to(&log)?.spawn()
    }

    /// Whether the `dx serve` Fleet started still runs. One that stopped is let go, so the next sweep starts it again.
    fn hot_window_running(&self) -> bool {
        let mut held = self.previewing().hot.held.lock().unwrap_or_else(PoisonError::into_inner);
        let running = held.child.as_mut().is_some_and(|child| matches!(child.try_wait(), Ok(None)));
        if !running {
            held.child = None;
        }
        running
    }

    /// End the `dx serve` group, the window it opened with it.
    fn hot_window_stopped(&self) {
        let child = self.previewing().hot.held.lock().unwrap_or_else(PoisonError::into_inner).child.take();
        if let Some(group) = child.as_ref().and_then(Child::id).and_then(NonZeroU32::new) {
            crate::group::end_the_group(group);
        }
    }

    /// Keep `state`, and say it on the console where it is new.
    fn hot_window_said(&self, state: HotWindowState) {
        let was = std::mem::replace(&mut self.previewing().hot.held.lock().unwrap_or_else(PoisonError::into_inner).state, Some(state.clone()));
        if was.as_ref() == Some(&state) || (was.is_none() && state == HotWindowState::Off) {
            return;
        }
        let Some((_, served)) = self.preview_place() else { return };
        let (level, message, why) = match &state {
            HotWindowState::Off => (Level::Info, "the hot window stopped", String::new()),
            HotWindowState::Running { tree } => (Level::Info, "the hot window serves the train", tree.clone()),
            HotWindowState::NoDx { path, said } => (Level::Warn, "the hot window has no dioxus-cli 0.7", format!("{}: {said}", path.display())),
            HotWindowState::Stopped(why) => (Level::Warn, "the hot window stopped", why.clone()),
        };
        self.said(level, message, served.manifest().id(), [("why", FieldValue::Str(why))]);
    }
}

/// What `dx --version` printed, or why it could not run.
async fn dx_version(dx: &Path) -> String {
    match tokio::process::Command::new(dx).arg("--version").output().await {
        Ok(out) => String::from_utf8_lossy(&out.stdout).trim().to_string(),
        Err(why) => why.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{dx_fits, dx_path};

    #[test]
    fn only_dioxus_cli_0_7_is_run_and_denos_dx_is_not() {
        assert!(dx_fits("dioxus 0.7.10 (was built without git repository)\n"));
        assert!(!dx_fits("dioxus 0.6.3"));
        assert!(!dx_fits("dx 1.2.0"), "deno's dx on PATH answers this way");
        assert!(!dx_fits("No such file or directory (os error 2)"));
    }

    #[test]
    fn the_named_dx_is_run_and_a_blank_setting_reads_the_support_folders() {
        let (home, support) = (Path::new("/Users/me"), Path::new("/Users/me/Library/Application Support/Armada"));
        assert_eq!(dx_path("", home, support), support.join("dioxus-cli/bin/dx"));
        assert_eq!(dx_path("~/bin/dx", home, support), home.join("bin/dx"));
        assert_eq!(dx_path(" /opt/dx ", home, support), Path::new("/opt/dx"));
    }
}
