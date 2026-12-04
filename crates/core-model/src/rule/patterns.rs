//! Lines in the form a `.gitignore` reads, and which file paths they pick.
//!
//! **Unlike git, a negation can re-include a file under a directory an earlier line excluded**:
//! the last line that matches a file decides, and nothing is skipped because a directory above
//! the file was.

use alloc::vec::Vec;

/// Lines that pick files by their path from the repository root. A line picks a file when it
/// matches the file's path or the path of a directory above it, and **the last line that matches
/// decides**: the file is picked unless that line begins with `!`. No line matching picks nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Patterns {
    lines: Vec<Line>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Line {
    negated: bool,
    only_directories: bool,
    tokens: Vec<Token>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Token {
    Literal(u8),
    /// `*`: any run inside one path segment.
    Run,
    /// `?`: one character that is not `/`.
    One,
    /// `**/` where a segment begins: zero or more directories.
    Directories,
    /// `/**` ending the line: a slash, then anything.
    Inside,
}

impl Patterns {
    pub fn new<I: IntoIterator<Item = S>, S: AsRef<str>>(lines: I) -> Patterns {
        Patterns { lines: lines.into_iter().filter_map(|line| Line::read(line.as_ref())).collect() }
    }

    /// Whether `path`, relative to the repository root, is picked.
    pub fn selects(&self, path: &str) -> bool {
        let found = self.lines.iter().rev().find(|line| line.matches(path));
        found.is_some_and(|line| !line.negated)
    }

    /// Whether any of `paths` is picked.
    pub fn selects_any(&self, paths: &[&str]) -> bool {
        paths.iter().any(|path| self.selects(path))
    }
}

impl Line {
    /// The line, or nothing for a blank line or a comment.
    fn read(written: &str) -> Option<Line> {
        let written = written.trim();
        if written.is_empty() || written.starts_with('#') {
            return None;
        }
        let (negated, rest) = match written.strip_prefix('!') {
            Some(rest) => (true, rest),
            None => (false, written),
        };
        let (only_directories, rest) = match rest.strip_suffix('/') {
            Some(rest) => (true, rest),
            None => (false, rest),
        };
        let anchored = rest.contains('/');
        let rest = rest.strip_prefix('/').unwrap_or(rest);
        if rest.is_empty() {
            return None;
        }
        let mut tokens = Vec::new();
        if !anchored {
            tokens.push(Token::Directories);
        }
        tokens.extend(tokens_of(rest.as_bytes()));
        Some(Line { negated, only_directories, tokens })
    }

    /// Whether the line matches the file at `path` or a directory above it.
    fn matches(&self, path: &str) -> bool {
        let bytes = path.as_bytes();
        let above = bytes.iter().enumerate().filter(|(_, byte)| **byte == b'/').map(|(at, _)| at);
        let mut candidates = above.map(|at| &bytes[..at]).filter(|one| !one.is_empty());
        candidates.any(|directory| fits(&self.tokens, directory)) || (!self.only_directories && fits(&self.tokens, bytes))
    }
}

fn tokens_of(glob: &[u8]) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut at = 0;
    while at < glob.len() {
        let rest = &glob[at..];
        let begins_a_segment = at == 0 || glob[at - 1] == b'/';
        if begins_a_segment && rest.starts_with(b"**/") {
            tokens.push(Token::Directories);
            at += 3;
        } else if rest == b"/**" {
            tokens.push(Token::Inside);
            at += 3;
        } else {
            tokens.push(match rest[0] {
                b'*' => Token::Run,
                b'?' => Token::One,
                other => Token::Literal(other),
            });
            at += 1;
        }
    }
    tokens
}

fn fits(tokens: &[Token], path: &[u8]) -> bool {
    match tokens {
        [] => path.is_empty(),
        [Token::Directories, rest @ ..] => {
            (0..=path.len()).any(|at| (at == 0 || path[at - 1] == b'/') && fits(rest, &path[at..]))
        }
        [Token::Inside] => path.first() == Some(&b'/') && path.len() > 1,
        [Token::Inside, ..] => false,
        [Token::Run, rest @ ..] => {
            let segment = path.iter().position(|byte| *byte == b'/').unwrap_or(path.len());
            (0..=segment).any(|at| fits(rest, &path[at..]))
        }
        [Token::One, rest @ ..] => path.first().is_some_and(|byte| *byte != b'/') && fits(rest, &path[1..]),
        [Token::Literal(one), rest @ ..] => path.first() == Some(one) && fits(rest, &path[1..]),
    }
}
