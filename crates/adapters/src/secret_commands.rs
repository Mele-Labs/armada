//! A command secret's value: what a command prints, read in the person's login shell at the moment
//! of use, **never kept and never in an error**. A 1Password `op://` reference is read with
//! `op read`, the reference passed as an argument and never spliced into the line the shell reads.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use adapter_traits::{Secret, SecretError, SecretRun};

/// How long a command may take: long enough for the person to answer 1Password's own prompt.
pub const SECRET_COMMAND_TIMEOUT: Duration = Duration::from_secs(120);
/// The most of standard error an error repeats, from its last line.
const SAID_MOST: usize = 200;

/// The person's login shell, `$SHELL`, else zsh.
pub fn login_shell() -> PathBuf {
    std::env::var_os("SHELL").filter(|shell| !shell.is_empty()).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/bin/zsh"))
}

/// The value `run` prints through `shell -lc`, its one trailing newline taken off.
pub fn run_secret(shell: &Path, run: SecretRun<'_>, timeout: Duration) -> Result<Secret<String>, SecretError> {
    let mut child = command_for(shell, run)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|why| SecretError::Unkept(format!("{} would not start: {why}", shell.display())))?;
    let reader = |pipe: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            if let Some(mut pipe) = pipe {
                let _ = pipe.read_to_end(&mut bytes);
            }
            bytes
        })
    };
    let out = reader(child.stdout.take().map(|pipe| Box::new(pipe) as Box<dyn Read + Send>));
    let err = reader(child.stderr.take().map(|pipe| Box::new(pipe) as Box<dyn Read + Send>));
    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(20)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(SecretError::Unkept(format!("the command did not finish in {}s", timeout.as_secs())));
            }
            Err(why) => return Err(SecretError::Unkept(format!("the command could not be waited on: {why}"))),
        }
    };
    let printed = out.join().unwrap_or_default();
    let said = String::from_utf8_lossy(&err.join().unwrap_or_default()).into_owned();
    if !status.success() {
        let code = status.code().map_or_else(|| String::from("a signal"), |code| code.to_string());
        return Err(SecretError::Unkept(match last_line(&said) {
            Some(line) => format!("the command exited {code}: {line}"),
            None => format!("the command exited {code}"),
        }));
    }
    value_of(printed)
}

/// The process `run` is read with.
fn command_for(shell: &Path, run: SecretRun<'_>) -> Command {
    let mut command = Command::new(shell);
    match run {
        SecretRun::Command(line) => command.args(["-lc", line]),
        // `$1` is the reference: the shell never parses it as part of its line.
        SecretRun::Reference(reference) => command.args(["-lc", "op read --no-newline \"$1\"", "armada", reference]),
    };
    command
}

/// What a command printed, as a value: one line of printable ASCII once its trailing newline is off.
fn value_of(mut printed: Vec<u8>) -> Result<Secret<String>, SecretError> {
    if printed.last() == Some(&b'\n') {
        printed.pop();
        if printed.last() == Some(&b'\r') {
            printed.pop();
        }
    }
    if printed.is_empty() {
        return Err(SecretError::Unkept(String::from("the command printed nothing")));
    }
    if !printed.iter().all(|byte| (0x20..0x7f).contains(byte)) {
        // The words never repeat what it printed.
        return Err(SecretError::Refused(String::from("the command printed more than one line of printable ASCII")));
    }
    String::from_utf8(printed).map(Secret::new).map_err(|_| SecretError::Refused(String::from("the command printed no text")))
}

/// The last line standard error holds, cut to [`SAID_MOST`] characters.
fn last_line(said: &str) -> Option<String> {
    let line = said.lines().map(str::trim).filter(|line| !line.is_empty()).next_back()?;
    Some(line.chars().take(SAID_MOST).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SH: &str = "/bin/sh";

    #[test]
    fn a_command_secret_is_the_one_line_it_prints() {
        let value = run_secret(Path::new(SH), SecretRun::Command("printf 'v4lue-of-it\\n'"), SECRET_COMMAND_TIMEOUT).expect("read");
        assert_eq!(value.expose(), "v4lue-of-it");
    }

    #[test]
    fn a_failing_command_names_its_exit_and_error_and_never_what_it_printed() {
        let why = run_secret(Path::new(SH), SecretRun::Command("echo v4lue-of-it; echo no such item >&2; exit 3"), SECRET_COMMAND_TIMEOUT)
            .err()
            .expect("failed");
        assert_eq!(why, SecretError::Unkept(String::from("the command exited 3: no such item")));
    }

    #[test]
    fn a_command_printing_two_lines_is_refused_without_repeating_them() {
        let why = run_secret(Path::new(SH), SecretRun::Command("printf 'one\\ntwo\\n'"), SECRET_COMMAND_TIMEOUT).err().expect("refused");
        assert_eq!(why, SecretError::Refused(String::from("the command printed more than one line of printable ASCII")));
    }

    #[test]
    fn a_command_past_its_time_is_stopped() {
        let why = run_secret(Path::new(SH), SecretRun::Command("sleep 5"), Duration::from_millis(200)).err().expect("stopped");
        assert_eq!(why, SecretError::Unkept(String::from("the command did not finish in 0s")));
    }

    #[test]
    fn a_reference_is_an_argument_the_shell_never_parses() {
        let reference = "op://Vault/it$(touch pwned)/password";
        let command = command_for(Path::new(SH), SecretRun::Reference(reference));
        let args: Vec<_> = command.get_args().map(|one| one.to_string_lossy().into_owned()).collect();
        assert_eq!(args, ["-lc", "op read --no-newline \"$1\"", "armada", reference]);
    }
}
