//! A log file with a ceiling, for a process whose standard output and error launchd points at it.
//!
//! launchd opens `StandardOutPath` itself and cannot rotate it: Fleet's native Bridge log reached
//! 4.3 GB and its Classic Bridge log 2 GB. So the process takes the file over. A thread looks at
//! its size every [`LOOK_EVERY`]; past [`MAX_BYTES`] the file is renamed to `<name>.1`, older ones
//! shift up, only [`KEPT_FILES`] files stay, and a fresh file is put under standard output and
//! error. **No pipe stands between the process and the file**, so a child that inherited
//! descriptor 1 or 2 is never left writing to a reader that has gone, and a crash loses no tail.
//!
//! The numbers live here and nowhere else.

use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// A log is rotated once it is this big. Overshoot is what the process writes in [`LOOK_EVERY`].
pub const MAX_BYTES: u64 = 50 * 1024 * 1024;

/// Files kept for one log: the live one and `<name>.1`, `<name>.2`. At most 150 MB in all.
pub const KEPT_FILES: usize = 3;

/// How often the size is looked at.
pub const LOOK_EVERY: Duration = Duration::from_secs(5);

/// The launchd plist names the file in this variable. A process that finds none writes where it
/// was pointed, as a terminal run does.
pub const ENV: &str = "ARMADA_LOG_FILE";

/// One log and its ceiling.
pub struct Capped {
    path: PathBuf,
    max: u64,
    kept: usize,
}

impl Capped {
    pub fn new(path: impl Into<PathBuf>, max: u64, kept: usize) -> Capped {
        Capped { path: path.into(), max, kept: kept.max(1) }
    }

    /// Past the ceiling: shift the files up, open a fresh one and hand it to `redirect`. Returns
    /// whether it rotated. Nothing is deleted except the file that would be the `kept`th.
    pub fn look(&self, redirect: &dyn Fn(&File) -> io::Result<()>) -> io::Result<bool> {
        let size = match fs::metadata(&self.path) {
            Ok(meta) => meta.len(),
            Err(why) if why.kind() == io::ErrorKind::NotFound => return Ok(false),
            Err(why) => return Err(why),
        };
        if size < self.max {
            return Ok(false);
        }
        self.shift()?;
        redirect(&self.open()?)?;
        Ok(true)
    }

    fn open(&self) -> io::Result<File> {
        OpenOptions::new().create(true).append(true).open(&self.path)
    }

    fn numbered(&self, n: usize) -> PathBuf {
        let mut name = self.path.clone().into_os_string();
        name.push(format!(".{n}"));
        PathBuf::from(name)
    }

    /// `<name>.1` becomes `.2`, and so on; the live file becomes `.1`. A rename over an existing
    /// file replaces it, which is how the oldest one goes.
    fn shift(&self) -> io::Result<()> {
        if self.kept < 2 {
            return fs::remove_file(&self.path);
        }
        for n in (1..self.kept - 1).rev() {
            match fs::rename(self.numbered(n), self.numbered(n + 1)) {
                Err(why) if why.kind() != io::ErrorKind::NotFound => return Err(why),
                _ => {}
            }
        }
        fs::rename(&self.path, self.numbered(1))
    }
}

/// Cap the file `ENV` names, if it names one, and take over standard output and error for it.
///
/// **Reads the variable and removes it**, so a scratch Fleet or any tool a Drone starts does not
/// find the owner's log named in its environment and rotate it. Look once at once, since a file
/// left over from before this existed may already be past the ceiling, then on a thread.
pub fn keep_capped_from_env() {
    let Some(path) = std::env::var_os(ENV).map(PathBuf::from) else { return };
    std::env::remove_var(ENV);
    keep_capped(Capped::new(path, MAX_BYTES, KEPT_FILES));
}

/// Put `file` under standard output and error.
fn take_over(file: &File) -> io::Result<()> {
    rustix::stdio::dup2_stdout(file)?;
    rustix::stdio::dup2_stderr(file)?;
    Ok(())
}

fn keep_capped(log: Capped) {
    let _ = log.look(&take_over);
    let _ = std::thread::Builder::new().name("log-file".into()).spawn(move || loop {
        std::thread::sleep(LOOK_EVERY);
        // A failed rotation is tried again at the next look; the process keeps writing meanwhile.
        let _ = log.look(&take_over);
    });
}

#[cfg(test)]
mod tests;
