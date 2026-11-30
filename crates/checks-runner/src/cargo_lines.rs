//! What cargo's `-v` adds to a Check's output, and what is read back from it.
//!
//! Every Check runs with `CARGO_TERM_VERBOSE=true` so cargo says *why* it rebuilds a crate: a
//! `Dirty <crate> v<ver> (<path>): <reason>` line beside each `Compiling` one. The same switch prints
//! a `Running \`rustc ...\`` line per compile, hundreds of characters each, and a `Fresh <crate>` line
//! for each of the hundreds of crates it did not rebuild, which would crowd the kept tail of the output
//! out; those are dropped as they arrive and nothing else is.

/// What opens the lines `-v` adds that are dropped: one per compiler cargo starts, and one per crate
/// it found up to date. A test harness's own `Running unittests ...` has no backtick, so it is kept.
const DROPPED: [&[u8]; 2] = [b"Running `", b"Fresh "];

/// What cargo says of a crate that has no `Dirty` line: it was never built in this target directory.
const NOT_BUILT: &str = "not built before in this target";

enum Line {
    /// Nothing of this line has been seen, or only what could still become `Running \``.
    Undecided,
    Keeping,
    Dropping,
}

/// Drops cargo's `Running \`...\`` lines from a stream read in chunks that fall anywhere.
pub(crate) struct WithoutRunning {
    line: Line,
    held: Vec<u8>,
}

impl Default for WithoutRunning {
    fn default() -> Self {
        WithoutRunning {
            line: Line::Undecided,
            held: Vec::new(),
        }
    }
}

impl WithoutRunning {
    /// What of `chunk` is kept. **A line is held back only while it could still turn out to be a
    /// `Running \`` line**, so a prompt that prints no newline still reaches a person watching.
    pub(crate) fn feed(&mut self, chunk: &[u8]) -> Vec<u8> {
        let mut kept = Vec::with_capacity(chunk.len());
        for piece in chunk.split_inclusive(|byte| *byte == b'\n') {
            match self.line {
                Line::Keeping => kept.extend_from_slice(piece),
                Line::Dropping => {}
                Line::Undecided => {
                    self.held.extend_from_slice(piece);
                    match opening(&self.held) {
                        Opening::Running => {
                            self.held.clear();
                            self.line = Line::Dropping;
                        }
                        Opening::Other => {
                            kept.append(&mut self.held);
                            self.line = Line::Keeping;
                        }
                        Opening::Unknown => {}
                    }
                }
            }
            if piece.last() == Some(&b'\n') {
                self.line = Line::Undecided;
            }
        }
        kept
    }

    /// What is still held when the stream ends: a last line with no newline, kept as it came.
    pub(crate) fn finish(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.held)
    }
}

enum Opening {
    Running,
    Other,
    Unknown,
}

fn opening(line: &[u8]) -> Opening {
    let from = line.iter().take_while(|byte| matches!(**byte, b' ' | b'\t')).count();
    let words = &line[from..];
    if DROPPED.iter().any(|opening| words.starts_with(opening)) {
        Opening::Running
    } else if DROPPED.iter().any(|opening| opening.starts_with(words)) {
        Opening::Unknown
    } else {
        Opening::Other
    }
}

/// One line for each crate cargo compiled: `<crate>: <cargo's own reason>`. A crate cargo compiled
/// with no `Dirty` line was not built before in this target. Empty where the text has no
/// `Compiling` line, as a Check that runs no cargo has none.
pub fn compiled_in(text: &str) -> String {
    let mut crates: Vec<(String, Option<String>)> = Vec::new();
    for line in text.lines() {
        let line = line.trim_start();
        let (name, reason) = if let Some(rest) = line.strip_prefix("Dirty ") {
            match dirty(rest) {
                Some((name, reason)) => (name, Some(reason)),
                None => continue,
            }
        } else if let Some(rest) = line.strip_prefix("Compiling ") {
            match rest.split_whitespace().next() {
                Some(name) => (name.to_string(), None),
                None => continue,
            }
        } else {
            continue;
        };
        match crates.iter_mut().find(|(known, _)| *known == name) {
            // The first reason cargo gave stands: a crate has several units, each with its own.
            Some((_, held)) => {
                if held.is_none() {
                    *held = reason;
                }
            }
            None => crates.push((name, reason)),
        }
    }
    crates
        .into_iter()
        .map(|(name, reason)| format!("{name}: {}", reason.as_deref().unwrap_or(NOT_BUILT)))
        .collect::<Vec<_>>()
        .join("\n")
}

/// `foo v0.1.0 (/path/to/foo): the file \`src/lib.rs\` has changed (...)`, or the same of a registry
/// crate with no path: its name and the reason.
fn dirty(rest: &str) -> Option<(String, String)> {
    let (name, after) = rest.split_once(' ')?;
    let version_end = after.find([' ', ':'])?;
    let after = &after[version_end..];
    let reason = match after.strip_prefix(" (") {
        Some(path_on) => path_on.split_once("): ")?.1,
        None => after.strip_prefix(": ")?,
    };
    Some((name.to_string(), reason.trim_end().to_string()))
}

/// Whether cargo printed its `Finished` line, so its build had run to the end.
pub fn build_finished_in(text: &str) -> bool {
    text.lines()
        .map(str::trim_start)
        .any(|line| line.starts_with("Finished ") && line.contains(" target(s) in "))
}
