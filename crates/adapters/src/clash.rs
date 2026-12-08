//! Whether two worktrees' changes, or one worktree's and a base's, would conflict if merged.
//! `docs/concepts/fleet.md`, *Write clashes*.
//!
//! **Whole trees are compared**, each worktree as it stands (`snapshot::tree_as_it_stands`: the
//! real index is never written), against the tree of their merge base. A write no hook saw is in
//! the tree all the same.

use std::fmt;
use std::path::Path;

use crate::delivery::{read_in, said};

/// What merging the two sides would do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    Clean,
    /// Repository-relative, sorted.
    Conflict(Vec<String>),
}

/// Git would not answer, so nothing is known either way. **Never a clash.**
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotChecked(pub String);

impl fmt::Display for NotChecked {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(&self.0)
    }
}

/// Whether the changes in `one` conflict with the changes in `other`, both standing in worktrees of
/// one repository.
pub fn between(one: &Path, other: &Path) -> Result<Verdict, NotChecked> {
    let theirs = head_of(other)?;
    let (ours_tree, theirs_tree) = (tree_of(one)?, tree_of(other)?);
    merged(one, &head_of(one)?, &theirs, &ours_tree, &theirs_tree)
}

/// Whether the changes in `worktree` conflict with `tip`, a commit of the base.
pub fn against(worktree: &Path, tip: &str) -> Result<Verdict, NotChecked> {
    let tip_tree = rev_parse(worktree, &format!("{tip}^{{tree}}"))?;
    merged(worktree, &head_of(worktree)?, tip, &tree_of(worktree)?, &tip_tree)
}

/// Whether the commits `one` and `other` conflict, read in the checkout at `repo`. Either may be a
/// ref, so a pull request's head against `origin/<base>` is the same call as against another's head.
/// Both must be reachable in `repo`, and no worktree is read or written.
pub fn between_commits(repo: &Path, one: &str, other: &str) -> Result<Verdict, NotChecked> {
    if one.starts_with('-') || other.starts_with('-') {
        return Err(NotChecked(format!("`{one}` and `{other}` must both be commits")));
    }
    let one_tree = rev_parse(repo, &format!("{one}^{{tree}}"))?;
    let other_tree = rev_parse(repo, &format!("{other}^{{tree}}"))?;
    merged(repo, one, other, &one_tree, &other_tree)
}

/// The paths `tip` changed since it and the worktree's `HEAD` last met.
pub fn changed_on(worktree: &Path, tip: &str) -> Result<Vec<String>, NotChecked> {
    let base = merge_base(worktree, &head_of(worktree)?, tip)?;
    let range = format!("{base}..{tip}");
    let listed = git(worktree, &["diff", "--name-only", "-z", &range])?;
    Ok(listed
        .split('\0')
        .filter(|name| !name.is_empty())
        .map(str::to_string)
        .collect())
}

/// The paths that differ between the commits `from` and `to`, as a repository at `repo` holds them.
/// Deleted paths and both sides of a rename are named: a test that reached a file is stale whether
/// the file changed or went.
pub fn changed_between(repo: &Path, from: &str, to: &str) -> Result<Vec<String>, NotChecked> {
    let listed = git(repo, &["diff", "--name-only", "--no-renames", "-z", from, to])?;
    Ok(listed
        .split('\0')
        .filter(|name| !name.is_empty())
        .map(str::to_string)
        .collect())
}

/// The paths the worktree as it stands changed since it and `base` last met: its commits and what
/// it has not committed yet.
pub fn changed_here(worktree: &Path, base: &str) -> Result<Vec<String>, NotChecked> {
    changed_above(worktree, base, &[])
}

/// [`changed_here`], from the newest `HEAD` of the worktrees `under` that this one's `HEAD` was
/// built on, where that is above where it met `base`. **A branch cut from another's carries its
/// commits**, and those are the other's writes, not this one's. Two on the same commit both keep it.
pub fn changed_above(worktree: &Path, base: &str, under: &[std::path::PathBuf]) -> Result<Vec<String>, NotChecked> {
    let head = head_of(worktree)?;
    let mut met = merge_base(worktree, &head, base)?;
    for other in under {
        let Ok(tip) = head_of(other) else {
            continue;
        };
        if tip != head && is_ancestor(worktree, &tip, &head) && is_ancestor(worktree, &met, &tip) {
            met = tip;
        }
    }
    let tree = tree_of(worktree)?;
    let mut changed = names(&git(worktree, &["diff", "--name-only", "-z", &met, &tree])?);
    // A merge of the base under way (staged, not committed) leaves the base's files in the tree while
    // `met` is still where the branch was cut. A file that is the base's own version is its write.
    let tip = rev_parse(worktree, &format!("{base}^{{commit}}"))?;
    if tip != met {
        let apart = names(&git(worktree, &["diff", "--name-only", "-z", &tip, &tree])?);
        changed.retain(|name| apart.contains(name));
    }
    Ok(changed)
}

fn names(listed: &str) -> Vec<String> {
    listed.split('\0').filter(|name| !name.is_empty()).map(str::to_string).collect()
}

/// The commit on `tip`'s first-parent line that brought `path` in since the worktree's `HEAD` and
/// `tip` last met, as `abc1234 subject`. A merge's subject names its pull request.
pub fn landed_in(worktree: &Path, tip: &str, path: &str) -> Option<String> {
    let base = merge_base(worktree, &head_of(worktree).ok()?, tip).ok()?;
    let range = format!("{base}..{tip}");
    let args = ["log", "--first-parent", "-1", "--format=%h %s", &range, "--", path];
    let said = git(worktree, &args).ok()?;
    let line = said.trim();
    (!line.is_empty()).then(|| line.to_string())
}

/// One file as each of two sides changed it, from where they split.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileDiffs {
    /// The first worktree's change, as `git diff` prints it. Empty where it left the file alone.
    pub ours: String,
    /// The other side's.
    pub theirs: String,
}

/// `path` as the worktree `one` and the worktree `other` each changed it since their `HEAD`s last
/// met, both as they stand. Read through scratch indexes, so neither worktree is written.
pub fn file_between(one: &Path, other: &Path, path: &str) -> Result<FileDiffs, NotChecked> {
    let base = merge_base(one, &head_of(one)?, &head_of(other)?)?;
    Ok(FileDiffs {
        ours: file_diff(one, &base, Some(&tree_of(one)?), path)?,
        theirs: file_diff(one, &base, Some(&tree_of(other)?), path)?,
    })
}

/// `path` as the worktree changed it, and as `tip`, a commit of the base, changed it since it and the
/// worktree's `HEAD` last met.
pub fn file_against(worktree: &Path, tip: &str, path: &str) -> Result<FileDiffs, NotChecked> {
    let base = merge_base(worktree, &head_of(worktree)?, tip)?;
    Ok(FileDiffs {
        ours: file_diff(worktree, &base, Some(&tree_of(worktree)?), path)?,
        theirs: file_diff(worktree, &base, Some(tip), path)?,
    })
}

/// One file as a worktree changed it, and the stamp of what the reading stood on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileHere {
    /// The worktree, where the branch met the base, and the file's size and modified time, hashed.
    /// Equal stamps mean an equal diff.
    pub stamp: String,
    /// `None` where the stamp is the one the caller already holds, and git was not asked for it.
    pub diff: Option<String>,
}

/// `path` as the worktree changed it since its `HEAD` and `base` last met, as it stands: commits,
/// uncommitted and untracked writes alike. **One path only**: the worktree is never read whole and
/// nothing in it is written.
pub fn file_here(worktree: &Path, base: &str, path: &str, seen: Option<&str>) -> Result<FileHere, NotChecked> {
    if path.starts_with('/') || path.split('/').any(|part| part == "..") {
        return Err(NotChecked(format!("`{path}` is not inside the worktree")));
    }
    let met = merge_base(worktree, &head_of(worktree)?, base)?;
    let stamp = stamp_of(worktree, &met, path);
    if seen == Some(stamp.as_str()) {
        return Ok(FileHere { stamp, diff: None });
    }
    let literal = format!(":(literal){path}");
    let tracked = file_diff(worktree, &met, None, path)?;
    if !tracked.is_empty() {
        return Ok(FileHere { stamp, diff: Some(tracked) });
    }
    // `git diff <commit>` leaves out a file git does not track yet, so a new one is read on its own.
    let others = git(worktree, &["ls-files", "--others", "--exclude-standard", "-z", "--", &literal])?;
    let diff = match others.split('\0').any(|one| one == path) {
        true => new_file(worktree, path)?,
        false => String::new(),
    };
    Ok(FileHere { stamp, diff: Some(diff) })
}

/// FNV-1a over what a file's diff depends on. A file that is gone stamps as gone.
fn stamp_of(worktree: &Path, met: &str, path: &str) -> String {
    let stat = std::fs::symlink_metadata(worktree.join(path)).ok().map(|meta| {
        let modified = meta.modified().ok().and_then(|at| at.duration_since(std::time::UNIX_EPOCH).ok());
        (meta.len(), modified.map_or(0, |at| at.as_nanos()))
    });
    let held = format!("{}\0{met}\0{path}\0{stat:?}", worktree.display());
    let hash = held.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{hash:016x}")
}

/// An untracked file as a diff from nothing. `--no-index` exits 1 where the two differ, which they do.
fn new_file(worktree: &Path, path: &str) -> Result<String, NotChecked> {
    let args = [
        "diff",
        "--no-index",
        "--no-color",
        "--no-ext-diff",
        "--no-textconv",
        "--src-prefix=a/",
        "--dst-prefix=b/",
        "--",
        "/dev/null",
        path,
    ];
    let ran = read_in(&worktree.to_string_lossy(), "git", &args)
        .map_err(|why| NotChecked(format!("git diff could not run: {why}")))?;
    match ran.status.code() {
        Some(0 | 1) => Ok(String::from_utf8_lossy(&ran.stdout).into_owned()),
        _ => Err(NotChecked(format!("git diff: {}", said(&ran)))),
    }
}

/// Where `name` is written as a whole word in code under `under` in the worktree as it stands,
/// tracked or not, as `path:line`, at most `limit`. **A word inside a string literal or a comment is
/// no read.** In a Rust file the word counts only where it is `from`'s type: a path through `from::`,
/// a `use from::{..}` or `use from::*` import (unless the file defines or imports another `name`),
/// or an import through a re-export (`pub use from::..`) the worktree holds. `std::cell::Cell` is
/// never `ipc::Cell`. No match is an empty answer.
pub fn named_in(worktree: &Path, name: &str, from: &str, under: &[&str], limit: usize) -> Result<Vec<String>, NotChecked> {
    if name.is_empty() || name.starts_with('-') {
        return Err(NotChecked(format!("`{name}` is not a name")));
    }
    let mut args = vec!["--no-optional-locks", "grep", "-n", "-w", "-F", "-I", "--untracked", "--no-color", "-e", name, "--"];
    args.extend(under);
    let ran = read_in(&worktree.to_string_lossy(), "git", &args)
        .map_err(|why| NotChecked(format!("git grep could not run: {why}")))?;
    match ran.status.code() {
        Some(0 | 1) => {
            let mut code: Vec<(String, Vec<String>, Option<Resolved>)> = Vec::new();
            let reexported = reexports(worktree, name, from);
            let mut found = Vec::new();
            for line in String::from_utf8_lossy(&ran.stdout).lines() {
                let mut parts = line.splitn(3, ':');
                let (Some(path), Some(at)) = (parts.next(), parts.next()) else { continue };
                let Ok(number) = at.parse::<usize>() else { continue };
                if !code.iter().any(|(held, _, _)| held == path) {
                    // A file that cannot be read keeps its grep lines: the text match stands.
                    let lines = std::fs::read_to_string(worktree.join(path))
                        .map(|text| code_lines(&text, path.ends_with(".rs")))
                        .unwrap_or_default();
                    let resolved = (path.ends_with(".rs") && !lines.is_empty()).then(|| Resolved::of(&lines.join("\n"), name, from, reexported));
                    code.push((path.to_string(), lines, resolved));
                }
                let (_, lines, resolved) = code.iter().find(|(held, _, _)| held == path).expect("pushed above");
                let reads = |line: &str| match resolved {
                    Some(resolved) => resolved.reads(line, name, from),
                    None => has_word(line, name),
                };
                if lines.is_empty() || lines.get(number - 1).is_some_and(|code| reads(code)) {
                    found.push(format!("{path}:{number}"));
                    if found.len() == limit {
                        break;
                    }
                }
            }
            Ok(found)
        }
        _ => Err(NotChecked(format!("git grep: {}", said(&ran)))),
    }
}

/// The files of the worktree that re-export `from`'s `name`, as `pub use from::..` names it.
fn reexports(worktree: &Path, name: &str, from: &str) -> bool {
    let pattern = format!("pub.*use {from}::");
    let args = ["--no-optional-locks", "grep", "-l", "-I", "--untracked", "--no-color", "-E", &pattern, "--", "*.rs"];
    let Ok(ran) = read_in(&worktree.to_string_lossy(), "git", &args) else { return false };
    String::from_utf8_lossy(&ran.stdout).lines().any(|path| {
        std::fs::read_to_string(worktree.join(path)).is_ok_and(|text| {
            use_statements(&code_lines(&text, true).join("\n"))
                .iter()
                .any(|(public, statement)| *public && statement.starts_with(&format!("{from}::")) && (statement.ends_with("::*") || has_word(statement, name)))
        })
    })
}

/// Every `use` statement of Rust code with strings and comments blanked: whether it is public, and
/// its text with the white space taken out.
fn use_statements(code: &str) -> Vec<(bool, String)> {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let mut out = Vec::new();
    for (at, _) in code.match_indices("use") {
        let before = &code[..at];
        let after = &code[at + 3..];
        if before.chars().next_back().is_some_and(word) || !after.starts_with(char::is_whitespace) {
            continue;
        }
        let Some(end) = after.find(';') else { continue };
        let head = before.trim_end();
        let public = head.ends_with("pub") || head.ends_with(')');
        out.push((public, after[..end].split_whitespace().collect::<String>()));
    }
    out
}

/// How one Rust file names the type: whether a bare `name` is `from`'s.
struct Resolved {
    bare: bool,
    reexported: bool,
}

impl Resolved {
    fn of(code: &str, name: &str, from: &str, reexported: bool) -> Self {
        let statements = use_statements(code);
        let rooted = |statement: &str, root: &str| statement.starts_with(&format!("{root}::"));
        let ours = statements.iter().any(|(_, s)| rooted(s, from) && (s.ends_with("::*") || s.contains("*,") || s.contains("{*") || has_word(s, name)));
        let through = reexported
            && statements.iter().any(|(_, s)| ["crate", "super", "self"].iter().any(|root| rooted(s, root)) && (s.ends_with("::*") || has_word(s, name)));
        let named_by = |predicate: &dyn Fn(&str) -> bool| statements.iter().any(|(_, s)| predicate(s) && has_word(s, name));
        // Another `name` the file imports, or defines, is the one a bare use means.
        let other = named_by(&|s| !rooted(s, from) && !(reexported && ["crate", "super", "self"].iter().any(|root| rooted(s, root))))
            || ["struct", "enum", "type", "trait", "union"].iter().any(|kind| code.match_indices(&format!("{kind} {name}")).any(|(at, hit)| {
                let word = |c: char| c.is_alphanumeric() || c == '_';
                !code[..at].chars().next_back().is_some_and(word) && !code[at + hit.len()..].chars().next().is_some_and(word)
            }));
        let explicit = statements.iter().any(|(_, s)| rooted(s, from) && has_word(s, name));
        Resolved { bare: explicit || ((ours || through) && !other), reexported }
    }

    /// Whether `line` names `name` as `from`'s type.
    fn reads(&self, line: &str, name: &str, from: &str) -> bool {
        let word = |c: char| c.is_alphanumeric() || c == '_';
        line.match_indices(name).any(|(at, hit)| {
            let (head, tail) = (&line[..at], &line[at + hit.len()..]);
            if head.chars().next_back().is_some_and(word) || tail.chars().next().is_some_and(word) {
                return false;
            }
            match head.trim_end().strip_suffix("::") {
                None => self.bare,
                Some(path) => {
                    let path = path.trim_end();
                    let root = path.rsplit(|c: char| !(word(c) || c == ':')).next().unwrap_or_default();
                    root == from || root.starts_with(&format!("{from}::")) || (self.reexported && ["crate", "super", "self"].iter().any(|r| root.starts_with(r)))
                }
            }
        })
    }
}

fn has_word(line: &str, name: &str) -> bool {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    line.match_indices(name).any(|(at, hit)| {
        !line[..at].chars().next_back().is_some_and(word) && !line[at + hit.len()..].chars().next().is_some_and(word)
    })
}

/// The text with every string literal and comment blanked to spaces, line for line. `rust` reads
/// raw strings and `'a` lifetimes; otherwise `'` and a backtick open a string, as in TypeScript.
fn code_lines(text: &str, rust: bool) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let blank = |c: char| if c == '\n' { '\n' } else { ' ' };
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        if c == '/' && next == Some('/') {
            while i < chars.len() && chars[i] != '\n' {
                out.push(' ');
                i += 1;
            }
        } else if c == '/' && next == Some('*') {
            let mut depth = 0;
            while i < chars.len() {
                if chars[i] == '/' && chars.get(i + 1) == Some(&'*') {
                    depth += 1;
                    out.push_str("  ");
                    i += 2;
                } else if chars[i] == '*' && chars.get(i + 1) == Some(&'/') {
                    depth -= 1;
                    out.push_str("  ");
                    i += 2;
                    if depth == 0 || !rust {
                        break;
                    }
                } else {
                    out.push(blank(chars[i]));
                    i += 1;
                }
            }
        } else if rust && (c == 'r' || (c == 'b' && next == Some('r'))) && !out.ends_with(|p: char| p.is_alphanumeric() || p == '_') && {
            let mut j = i + if c == 'b' { 2 } else { 1 };
            while chars.get(j) == Some(&'#') {
                j += 1;
            }
            chars.get(j) == Some(&'"')
        } {
            let mut j = i + if c == 'b' { 2 } else { 1 };
            let mut hashes = 0;
            while chars[j] == '#' {
                hashes += 1;
                j += 1;
            }
            j += 1;
            let closing: Vec<char> = std::iter::once('"').chain(std::iter::repeat('#').take(hashes)).collect();
            while j < chars.len() && chars[j..].len() >= closing.len() && chars[j..j + closing.len()] != closing[..] {
                j += 1;
            }
            let end = (j + closing.len()).min(chars.len());
            out.extend(chars[i..end].iter().map(|c| blank(*c)));
            i = end;
        } else if c == '"' || (c == '`' && !rust) || (c == '\'' && !rust) {
            out.push(' ');
            i += 1;
            while i < chars.len() && chars[i] != c {
                if chars[i] == '\\' && i + 1 < chars.len() {
                    out.push(' ');
                    i += 1;
                }
                out.push(blank(chars[i]));
                i += 1;
            }
            if i < chars.len() {
                out.push(' ');
                i += 1;
            }
        } else if c == '\'' && rust {
            // A char literal closes within a few chars; a lifetime does not.
            let close = match (next, chars.get(i + 2)) {
                (Some('\\'), _) => chars[i + 2..].iter().take(10).position(|c| *c == '\'').map(|n| i + 2 + n),
                (Some(_), Some('\'')) => Some(i + 2),
                _ => None,
            };
            match close {
                Some(end) => {
                    out.extend(chars[i..=end].iter().map(|_| ' '));
                    i = end + 1;
                }
                None => {
                    out.push(c);
                    i += 1;
                }
            }
        } else {
            out.push(c);
            i += 1;
        }
    }
    out.lines().map(str::to_string).collect()
}

/// Whether the repository `worktree` is in holds this commit.
pub fn holds(worktree: &Path, commit: &str) -> bool {
    rev_parse(worktree, &format!("{commit}^{{commit}}")).is_ok()
}

/// Whether the worktree's `HEAD` already has `commit` in its history. A commit the repository
/// does not hold reads as no.
pub fn has_in_history(worktree: &Path, commit: &str) -> bool {
    is_ancestor(worktree, commit, "HEAD")
}

/// Whether `branch` exists in the repository at `repo`. Git that could not run
/// says nothing about it, so that reads as yes.
pub fn branch_exists(repo: &Path, branch: &str) -> bool {
    std::process::Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(["show-ref", "--verify", "--quiet", &format!("refs/heads/{branch}")])
        .output()
        .map(|out| out.status.success())
        .unwrap_or(true)
}

fn tree_of(worktree: &Path) -> Result<String, NotChecked> {
    crate::snapshot::tree_as_it_stands(worktree)
        .map_err(|why| NotChecked(format!("{} could not be read as a tree: {why:?}", worktree.display())))
}

fn head_of(worktree: &Path) -> Result<String, NotChecked> {
    rev_parse(worktree, "HEAD")
}

fn rev_parse(worktree: &Path, name: &str) -> Result<String, NotChecked> {
    Ok(git(worktree, &["rev-parse", "--verify", "--quiet", name])?.trim().to_string())
}

/// Whether `older` is `newer` or one of its ancestors. Git that could not say reads as no.
fn is_ancestor(worktree: &Path, older: &str, newer: &str) -> bool {
    read_in(&worktree.to_string_lossy(), "git", &["merge-base", "--is-ancestor", older, newer])
        .is_ok_and(|ran| ran.status.success())
}

fn merge_base(worktree: &Path, one: &str, other: &str) -> Result<String, NotChecked> {
    Ok(git(worktree, &["merge-base", one, other])?.trim().to_string())
}

/// What `git diff` prints for the one file between two trees or commits. **The path is literal**: a
/// name with `[` or `*` in it is that file, and no pattern.
/// Without `to`, the other side is the working tree, read without refreshing the Job's index, which
/// would take its lock from under the agent's own git.
fn file_diff(worktree: &Path, from: &str, to: Option<&str>, path: &str) -> Result<String, NotChecked> {
    let literal = format!(":(literal){path}");
    let mut args = if to.is_none() { vec!["--no-optional-locks"] } else { Vec::new() };
    args.extend([
        "diff",
        "--no-color",
        "--no-ext-diff",
        "--no-textconv",
        "--no-renames",
        "--src-prefix=a/",
        "--dst-prefix=b/",
        from,
    ]);
    args.extend(to);
    args.extend(["--", literal.as_str()]);
    git(worktree, &args)
}

/// `git merge-tree` over two trees, on the tree of their commits' merge base. Exit 0 is clean and 1
/// is a conflict, with the conflicted paths after the tree id; anything else is not a verdict.
fn merged(
    worktree: &Path,
    one_commit: &str,
    other_commit: &str,
    one: &str,
    other: &str,
) -> Result<Verdict, NotChecked> {
    let base = merge_base(worktree, one_commit, other_commit)?;
    let base = format!("--merge-base={base}^{{tree}}");
    let args = ["merge-tree", "--write-tree", "--name-only", "-z", &base, one, other];
    let ran = read_in(&worktree.to_string_lossy(), "git", &args)
        .map_err(|why| NotChecked(format!("git merge-tree could not run: {why}")))?;
    match ran.status.code() {
        Some(0) => Ok(Verdict::Clean),
        Some(1) => {
            let out = String::from_utf8_lossy(&ran.stdout);
            // The tree id, then each conflicted path, then an empty entry before git's messages.
            let mut paths: Vec<String> = out
                .split('\0')
                .skip(1)
                .take_while(|entry| !entry.is_empty())
                .map(str::to_string)
                .collect();
            paths.sort();
            paths.dedup();
            Ok(Verdict::Conflict(paths))
        }
        _ => Err(NotChecked(format!("git merge-tree: {}", said(&ran)))),
    }
}

fn git(worktree: &Path, args: &[&str]) -> Result<String, NotChecked> {
    let command = args.iter().find(|arg| !arg.starts_with('-')).unwrap_or(&"");
    let ran = read_in(&worktree.to_string_lossy(), "git", args)
        .map_err(|why| NotChecked(format!("git {command} could not run: {why}")))?;
    if !ran.status.success() {
        return Err(NotChecked(format!("git {command}: {}", said(&ran))));
    }
    Ok(String::from_utf8_lossy(&ran.stdout).into_owned())
}
