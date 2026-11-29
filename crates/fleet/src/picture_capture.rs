//! What takes a picture of a screen with no window on his screen, for the librarian's `pictures` part
//! (`feature_library::picture_taking`) and a prototype drawn for the phone (`session_host::prototype_pictures`).
//! **A seam so a test plants one**, as `judge` is.

use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// How long one picture may take.
const BUDGET: Duration = Duration::from_secs(60);

/// The size a page is drawn at.
const WIDTH: u32 = 1280;
const HEIGHT: u32 = 800;

/// What takes a picture with no window on his screen. Each is blocking.
pub trait Capture: Send + Sync {
    /// The page at `url`, as a PNG at `out`.
    fn page(&self, url: &str, out: &Path) -> Result<(), String>;
    /// The first step of the native walk `walk`, played by the native Bridge at `app`, as a PNG at `out`.
    fn walk(&self, app: &Path, walk: &str, out: &Path) -> Result<(), String>;
    /// The prototype part in the file `part` (`ipc::PrototypePart` as JSON), drawn by the native Bridge at `app` as a
    /// PNG a state in the folder `out`, with `states.json` (`ipc::PrototypeStateFile`s) beside them. The error is
    /// why, in words that follow "The prototype was not drawn:".
    fn prototype(&self, app: &Path, part: &Path, out: &Path) -> Result<(), String>;
}

/// The shipped capture: Playwright's headless shell for a page, and the native Bridge's `--walk <name> --check --shots` for a walk
/// and `--prototype-pictures` for a prototype.
pub struct Headless;

impl Capture for Headless {
    fn page(&self, url: &str, out: &Path) -> Result<(), String> {
        let shell = adapters::browser_shell::found().ok_or_else(|| format!("no headless browser on this Mac: {}", adapters::browser_shell::INSTALL_COMMAND))?;
        let profile = out.with_extension("profile");
        let mut command = Command::new(shell);
        command.args([
            "--headless".to_string(),
            "--hide-scrollbars".to_string(),
            "--no-first-run".to_string(),
            "--disable-gpu".to_string(),
            format!("--user-data-dir={}", profile.display()),
            format!("--window-size={WIDTH},{HEIGHT}"),
            "--virtual-time-budget=5000".to_string(),
            format!("--screenshot={}", out.display()),
            url.to_string(),
        ]);
        let ran = run_for(command);
        let _ = std::fs::remove_dir_all(&profile);
        ran
    }

    fn walk(&self, app: &Path, walk: &str, out: &Path) -> Result<(), String> {
        let shots = out.with_extension("shots");
        let mut command = Command::new(app);
        command.args(["--walk", walk, "--check", "--width", &WIDTH.to_string()]).arg("--shots").arg(&shots);
        let ran = run_for(command).and_then(|()| std::fs::rename(shots.join(format!("{walk}-01.png")), out).map_err(|why| format!("the walk left no picture: {why}")));
        let _ = std::fs::remove_dir_all(&shots);
        ran
    }

    fn prototype(&self, app: &Path, part: &Path, out: &Path) -> Result<(), String> {
        // Its standard error goes to a file and not a pipe, which a long log would fill and stop it on.
        let said_at = out.with_extension("said");
        let said = std::fs::File::create(&said_at).map_err(|why| format!("Fleet could not make {}: {why}", said_at.display()))?;
        let mut command = Command::new(app);
        command.arg("--prototype-pictures").arg(part).arg(out);
        let ran = run_within(command, Stdio::from(said));
        // The native Bridge says why it stopped on the last line of its standard error.
        let last = std::fs::read_to_string(&said_at).ok().and_then(|text| text.lines().rev().map(str::trim).find(|line| !line.is_empty()).map(str::to_string));
        let _ = std::fs::remove_file(&said_at);
        ran.map_err(|ended| match (ended, last) {
            (Ended::Unstarted(why), _) => format!("the native Bridge could not start: {why}"),
            (Ended::TooLong, _) => format!("drawing it took longer than {} seconds", BUDGET.as_secs()),
            // 2 is a command line it does not read: a build from before the flag.
            (Ended::Status(status), _) if status.code() == Some(2) => String::from("the native build on this Mac is older than drawing a prototype for the phone"),
            (Ended::Status(_), Some(line)) => line,
            (Ended::Status(status), None) => format!("the native Bridge stopped: it ended with {status}"),
            (Ended::Failed(why), _) => format!("the native Bridge stopped: {why}"),
        })
    }
}

/// How a run that did not finish well ended.
enum Ended {
    Unstarted(String),
    Status(std::process::ExitStatus),
    Failed(String),
    TooLong,
}

impl Ended {
    fn words(self) -> String {
        match self {
            Ended::Unstarted(why) => format!("it could not start: {why}"),
            Ended::Status(status) => format!("it ended with {status}"),
            Ended::Failed(why) => why,
            Ended::TooLong => format!("it took longer than {} seconds", BUDGET.as_secs()),
        }
    }
}

/// Run `command` to its end within [`BUDGET`], with nothing on its streams.
fn run_for(command: Command) -> Result<(), String> {
    run_within(command, Stdio::null()).map_err(Ended::words)
}

/// [`run_for`], its standard error to `said`.
fn run_within(mut command: Command, said: Stdio) -> Result<(), Ended> {
    let mut child = command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(said).spawn().map_err(|why| Ended::Unstarted(why.to_string()))?;
    let began = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(Some(status)) => return Err(Ended::Status(status)),
            Ok(None) if began.elapsed() > BUDGET => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(Ended::TooLong);
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(100)),
            Err(why) => return Err(Ended::Failed(why.to_string())),
        }
    }
}
