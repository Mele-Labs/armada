//! The commands a UAT environment names, run in the person's login shell: a site's version command, a log command, and
//! an allowed command once he said yes to that run. Whether one may run is Fleet's to decide before it calls.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use adapter_traits::{EnvironmentShell, Printed};

/// The person's login shell, `$SHELL` else zsh, as a command secret's is.
pub struct LoginShell {
    shell: PathBuf,
}

impl LoginShell {
    pub fn new() -> LoginShell {
        LoginShell { shell: crate::secret_commands::login_shell() }
    }

    /// The shell at `shell`, for a test that names one.
    pub fn at(shell: &Path) -> LoginShell {
        LoginShell { shell: shell.to_path_buf() }
    }
}

impl Default for LoginShell {
    fn default() -> LoginShell {
        LoginShell::new()
    }
}

fn piped(pipe: Option<Box<dyn Read + Send>>) -> std::thread::JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(mut pipe) = pipe {
            let _ = pipe.read_to_end(&mut bytes);
        }
        bytes
    })
}

/// `command` run to its end or to `within`, what it printed read as it runs so a full pipe never stalls it.
fn finished(mut command: Command, within: Duration) -> Result<Printed, String> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|why| format!("the shell would not start: {why}"))?;
    let out = piped(child.stdout.take().map(|pipe| Box::new(pipe) as Box<dyn Read + Send>));
    let err = piped(child.stderr.take().map(|pipe| Box::new(pipe) as Box<dyn Read + Send>));
    let deadline = Instant::now() + within;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(20)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("the command did not finish in {}s", within.as_secs()));
            }
            Err(why) => return Err(format!("the command could not be waited on: {why}")),
        }
    };
    let text = |bytes: Vec<u8>| String::from_utf8_lossy(&bytes).into_owned();
    Ok(Printed { code: status.code(), out: text(out.join().unwrap_or_default()), err: text(err.join().unwrap_or_default()) })
}

impl EnvironmentShell for LoginShell {
    fn run(&self, line: &str, dir: &str, within: Duration) -> Result<Printed, String> {
        let mut command = Command::new(&self.shell);
        command.args(["-lc", line]).current_dir(dir);
        finished(command, within)
    }

    fn resolves(&self, line: &str, dir: &str) -> Result<bool, String> {
        let Some(word) = line.split_whitespace().next() else { return Ok(false) };
        if word.contains('/') {
            let path = match word.strip_prefix("~/") {
                Some(rest) => std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default().join(rest),
                None => Path::new(dir).join(word),
            };
            return Ok(path.is_file());
        }
        // `$1` is the word: the shell looks it up and never parses it as part of its line.
        let mut command = Command::new(&self.shell);
        command.args(["-lc", "command -v -- \"$1\" >/dev/null", "armada", word]).current_dir(dir);
        Ok(finished(command, Duration::from_secs(30))?.code == Some(0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sh() -> LoginShell {
        LoginShell::at(Path::new("/bin/sh"))
    }

    #[test]
    fn a_command_prints_its_lines_and_its_exit() {
        let printed = sh().run("printf 'one\\ntwo\\n'; echo said >&2; exit 4", "/", Duration::from_secs(5)).expect("ran");
        assert_eq!(printed, Printed { code: Some(4), out: "one\ntwo\n".to_string(), err: "said\n".to_string() });
    }

    #[test]
    fn a_command_resolves_by_its_first_word_and_a_path_as_a_file_without_running_either() {
        let dir = std::env::temp_dir().join(format!("environment-shell-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let at = dir.to_string_lossy().into_owned();
        assert_eq!(sh().resolves("sh -c 'touch marker'", &at), Ok(true));
        assert_eq!(sh().resolves("no-such-command-anywhere --reset", &at), Ok(false));
        assert_eq!(sh().resolves("./no-such-script.sh", &at), Ok(false));
        assert_eq!(sh().resolves("/bin/sh -c 'touch marker'", &at), Ok(true));
        assert!(!dir.join("marker").exists(), "nothing ran");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
