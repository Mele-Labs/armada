//! One line typed into a Job's terminal and its exit code read back: what a Ready to try step's `run` is.
//!
//! **A Job's terminal is an interactive shell, so it has no exit status of its own.** The line is typed, and a
//! `printf` of a marker is typed after it **as a line of its own**, `[armada-try <nonce> exit <code>]`, and the
//! code is read from what the terminal printed. Joined to the line with a `;`, a line that ends in one or opens a
//! quote would swallow the marker; on its own line, a line that does not parse prints its error, the prompt comes
//! back, and the marker reports the nonzero `$?`. A line that never ends, as an open quote, a trailing `\` or an unclosed
//! here-document does not end, is refused when it is offered (`syntax_refused`). What the shell echoes of the typed line holds `%d` where the code goes, so it never
//! reads as the marker. The shell must read `$?`: bash and zsh do.

use std::sync::Arc;
use std::time::Duration;

use api::Refusal;
use tokio::time::Instant;

use super::job_shell::Until;
use super::job_terminals::{terminal_id, Opening};
use super::plain;
use crate::daemon::Fleet;

/// How long a line may run before the step is called failed.
const WITHIN: Duration = Duration::from_secs(600);
/// How long the typing waits for the shell to answer it: the line is read for as long as it runs, after.
const TYPING: Duration = Duration::from_millis(50);
/// The longest the last line a failed run printed is, in characters.
const LAST_AT_MOST: usize = 120;
/// Ctrl-U, which clears what already stands on the line, as `type_in_terminal` does.
const CLEAR_LINE: char = '\u{15}';

/// How a line typed into a terminal ended.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum LineEnd {
    /// It printed the marker: its exit code, and the last line it printed before it.
    Exited { code: i32, last: String },
    /// It never did: the one line on why.
    Unfinished(String),
}

/// What is typed for `line`, and after it, on a line of its own, what prints its exit code under `nonce`.
fn typed(line: &str, nonce: &str) -> String {
    format!("{CLEAR_LINE}{line}\rprintf '\\n[armada-try {nonce} exit %d]\\n' $?\r")
}

/// Why `line` cannot be a step's `run`, or `None` where the shell reads it through. **Checked without running it**: `zsh -n`,
/// or `bash -n` where there is no zsh. A line that ends in a `\` is refused too, since the line typed after it would
/// join it, which a syntax check of the line alone cannot see.
pub(crate) fn syntax_refused(line: &str) -> Option<String> {
    if line.trim_end().ends_with('\\') {
        return Some("it ends in a backslash, which would join the line typed after it".to_string());
    }
    // `-f` keeps zsh from reading start-up files, which would run: `-n` runs nothing of the line.
    for (shell, flags) in [("zsh", ["-f", "-n"]), ("bash", ["--norc", "-n"])] {
        let Some((read, said)) = shell_read(shell, flags, line) else {
            continue;
        };
        // bash 5 only warns of an unclosed here-document, and still exits 0.
        if !read || !said.is_empty() {
            let said = if said.is_empty() { "the shell did not read it".to_string() } else { said };
            return Some(said.chars().take(LAST_AT_MOST).collect());
        }
        // zsh and bash 3 read an unclosed here-document silently, so a `)` on the next line shows whether that line
        // stands on its own: read as a command it is a parse error, read into the here-document it is not.
        return match shell_read(shell, flags, &format!("{line}\n)")) {
            Some((false, _)) => None,
            _ => Some("the line typed after it would be read into it, as an unclosed here-document is".to_string()),
        };
    }
    None
}

/// Whether `shell` read `text` under `-n`, and the first line it printed to stderr; `None` where it is not installed.
fn shell_read(shell: &str, flags: [&str; 2], text: &str) -> Option<(bool, String)> {
    let run = std::process::Command::new(shell).args(flags).args(["-c", text]).output().ok()?;
    let said = String::from_utf8_lossy(&run.stderr);
    let said = said.lines().map(str::trim).find(|one| !one.is_empty()).unwrap_or_default().to_string();
    Some((run.status.success(), said))
}

/// The pattern the marker of `nonce` prints as.
fn marker(nonce: &str) -> regex::Regex {
    regex::Regex::new(&format!(r"\[armada-try {} exit (\d+)\]", regex::escape(nonce))).expect("a pattern that is escaped")
}

/// The exit code `screen` prints under `marker`, and the last line printed before it.
fn read_end(screen: &str, marker: &regex::Regex) -> Option<(i32, String)> {
    let lines: Vec<&str> = screen.lines().collect();
    let (at, code) = lines.iter().enumerate().rev().find_map(|(at, line)| {
        let code = marker.captures(line)?.get(1)?.as_str().parse().ok()?;
        Some((at, code))
    })?;
    let last = lines[..at].iter().rev().map(|line| line.trim()).find(|line| !line.is_empty()).unwrap_or_default();
    Some((code, last.chars().take(LAST_AT_MOST).collect()))
}

impl Fleet {
    /// A new terminal of the Job's, its shell started and at its prompt: its number. **Not the agent's or the
    /// person's own**, so a line typed into it is the only thing on it.
    pub(crate) async fn terminal_opened_for_try(self: Arc<Self>, session: &str) -> Result<u32, Refusal> {
        let (number, run_id, opened) = Arc::clone(&self).job_shell(session, Opening::New, None, None).await?;
        if opened {
            self.session_runs().settled(&run_id).await;
        }
        Ok(number)
    }

    /// Whether the Job's terminal `number` has a shell that lives.
    pub(crate) fn terminal_shell_lives(&self, session: &str, number: u32) -> bool {
        self.session_runs().shell_open(session, number).is_some()
    }

    /// `line` typed into the Job's terminal `number`, and what it printed until it ended. **The terminal is the
    /// person's to watch**: it is where he sees the line run.
    pub(crate) async fn terminal_line_run(&self, session: &str, number: u32, line: &str) -> LineEnd {
        let Some(run_id) = self.session_runs().shell_open(session, number) else {
            return LineEnd::Unfinished(format!("terminal {} is not open", terminal_id(number)));
        };
        let nonce = self.mint_nonce();
        let typed_in = self.session_runs().typed_and_heard(&run_id, typed(line, &nonce), TYPING).await;
        if typed_in.is_none() {
            return LineEnd::Unfinished(format!("the line did not reach terminal {}", terminal_id(number)));
        }
        let pattern = marker(&nonce);
        let until = Until::Pattern(pattern.clone());
        let deadline = Instant::now() + WITHIN;
        let waited = self.session_runs().shell_awaited(session, number, Some(&until), deadline).await;
        match waited {
            None => LineEnd::Unfinished(format!("terminal {} closed before the line finished", terminal_id(number))),
            // Not found: the shell ended before the deadline, or the deadline came.
            Some((_, _, Some(false))) if Instant::now() < deadline => LineEnd::Unfinished(format!("terminal {} closed before the line finished", terminal_id(number))),
            Some((_, _, Some(false))) => LineEnd::Unfinished(format!("still running after {} minutes", WITHIN.as_secs() / 60)),
            Some((_, held, _)) => match read_end(&plain::last_lines(&held, usize::MAX), &pattern) {
                Some((code, last)) => LineEnd::Exited { code, last },
                None => LineEnd::Unfinished("its exit code could not be read".to_string()),
            },
        }
    }

    /// A word nothing else prints, so the marker of one line is not read for another's.
    fn mint_nonce(&self) -> String {
        self.session_runs().mint()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_marker_is_typed_as_a_line_of_its_own_after_the_line_and_never_joined_to_it() {
        let typed = typed("pnpm seed;", "n1");
        let lines: Vec<&str> = typed.trim_end_matches('\r').split('\r').collect();
        assert_eq!(lines.len(), 2, "{typed:?}");
        assert!(lines[0].ends_with("pnpm seed;") && !lines[0].contains("printf"), "{typed:?}");
        assert!(lines[1].starts_with("printf ") && lines[1].contains("[armada-try n1 exit %d]"), "{typed:?}");
    }

    #[test]
    fn a_line_the_shell_reads_through_is_not_refused_and_one_that_would_swallow_the_marker_is() {
        for fine in ["pnpm seed", "pnpm seed;", "pnpm seed &", "test -f a && echo 'it is'"] {
            assert_eq!(syntax_refused(fine), None, "{fine}");
        }
        for broken in ["echo 'open", "echo \"open", "pnpm seed \\", "if true; then echo hi", "cat <<EOF"] {
            assert!(syntax_refused(broken).is_some(), "{broken}");
        }
    }
}
