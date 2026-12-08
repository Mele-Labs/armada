//! A file in any copy, read and saved for the native file viewer, and an edit in his checkout handed to a
//! new Job: `read_file`, `save_file` and `start_job_with_edit`.
//!
//! **Three copies, named by the request.** His checkout is the repository's working copy on disk, a Job's
//! copy is its slot, and with neither named a path is one on this Mac, absolute or led by `~`. Inside a
//! copy, a path must end up, links followed, a regular file strictly inside it.
//!
//! **A save is guarded by the version read**, the hash of the bytes, and goes down through
//! `crate::editing::save`, so the compare and the atomic replace are the ones the Manifest's own save makes.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use api::Refusal;
use ipc::{
    DispatchJob, DispatchMessage, DispatchThen, FileRead, FileSaved, JobWithEdit, ManifestId, RepositoryFile,
    SaveFile, SessionId, StartJobWithEdit, StartSession, WireError, WireValue,
};
use sha2::{Digest, Sha256};

use super::repository_file::{
    file_of_bytes, Unread, MOST_BYTES, REPOSITORY_FILE_BINARY, REPOSITORY_FILE_TOO_BIG, REPOSITORY_FILE_UNREADABLE,
};
use crate::daemon::Fleet;
use crate::editing::NotSaved;

/// Both copies named, no such repository or Job, or a path its copy does not hold. A 422.
pub const FILE_NOT_ADDRESSABLE: &str = "fleet.file_not_addressable";
/// What is on disk is not the version the save names, or is gone. A 409.
pub const FILE_CHANGED: &str = "fleet.file_changed";
/// An edit handed to a Job where the file has no change against HEAD. A 409.
pub const FILE_UNCHANGED: &str = "fleet.file_unchanged";
/// The bytes, or git, would not go down. A 500.
pub const FILE_UNWRITABLE: &str = "fleet.file_unwritable";

/// The most of a save's diff a Job is told, so one large save does not fill its context.
pub const MOST_DIFF_LINES: usize = 200;

/// Why a path is not placed in its copy.
#[derive(Debug, PartialEq, Eq)]
pub enum Unplaced {
    /// Outside the copy, not a file, or with no copy neither absolute nor led by `~`.
    Outside,
    /// Where the copy would hold it, nothing is. A save reads this as the file having moved.
    Gone,
}

/// Why a save did not go down.
#[derive(Debug)]
pub enum Unsaved {
    TooBig,
    Binary,
    Changed,
    Unreadable(String),
    Unwritable(String),
}

/// `path` with a leading `~` or `~/` under `home`, or `None` where it is then not absolute.
pub fn expanded(path: &str, home: Option<&Path>) -> Option<PathBuf> {
    let at = match path.strip_prefix('~') {
        Some("") => home?.to_path_buf(),
        Some(rest) if rest.starts_with('/') => home?.join(rest.trim_start_matches('/')),
        _ => PathBuf::from(path),
    };
    at.is_absolute().then_some(at)
}

/// Where `path` is on disk, links followed: inside `copy` where one is named, else on this Mac under `home`.
/// **Blocking**.
pub fn located(copy: Option<&Path>, path: &str, home: Option<&Path>) -> Result<PathBuf, Unplaced> {
    if path.is_empty() {
        return Err(Unplaced::Outside);
    }
    let Some(copy) = copy else {
        let at = expanded(path, home).ok_or(Unplaced::Outside)?;
        return match std::fs::canonicalize(&at) {
            Ok(there) if there.is_file() => Ok(there),
            Ok(_) => Err(Unplaced::Outside),
            Err(why) if why.kind() == std::io::ErrorKind::NotFound => Err(Unplaced::Gone),
            Err(_) => Err(Unplaced::Outside),
        };
    };
    let root = std::fs::canonicalize(copy).map_err(|_| Unplaced::Outside)?;
    // An absolute path replaces the copy in a join, and is then held to being inside it as any other is.
    let joined = copy.join(path);
    let inside = |there: &Path| there != root && there.starts_with(&root);
    match std::fs::canonicalize(&joined) {
        Ok(there) if inside(&there) && there.is_file() => Ok(there),
        Ok(_) => Err(Unplaced::Outside),
        // Gone only where its folder is inside the copy, so a path that escapes is never a 409.
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => {
            let folder = joined.parent().and_then(|folder| std::fs::canonicalize(folder).ok());
            match folder {
                Some(folder) if folder.starts_with(&root) => Err(Unplaced::Gone),
                _ => Err(Unplaced::Outside),
            }
        }
        Err(_) => Err(Unplaced::Outside),
    }
}

/// The version of `bytes`: their SHA-256 as lowercase hex.
pub fn version_of(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The file at `at`, with its version. **Blocking**.
pub fn read_at(at: &Path) -> Result<(String, RepositoryFile), Unread> {
    let unreadable = |why: std::io::Error| Unread::Unreadable(why.to_string());
    if std::fs::metadata(at).map_err(unreadable)?.len() > MOST_BYTES {
        return Err(Unread::TooBig);
    }
    let bytes = std::fs::read(at).map_err(unreadable)?;
    let version = version_of(&bytes);
    Ok((version, file_of_bytes(at, bytes)?))
}

/// `text` put at `at`, only where what is there is still `version`. Answers what was there. **Blocking**.
pub fn save_at(at: &Path, version: &str, text: &str) -> Result<String, Unsaved> {
    if text.len() as u64 > MOST_BYTES {
        return Err(Unsaved::TooBig);
    }
    let bytes = match std::fs::read(at) {
        Ok(bytes) => bytes,
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => return Err(Unsaved::Changed),
        Err(why) => return Err(Unsaved::Unreadable(why.to_string())),
    };
    if version_of(&bytes) != version {
        return Err(Unsaved::Changed);
    }
    let was = String::from_utf8(bytes).map_err(|_| Unsaved::Binary)?;
    // `save` reads the disk again and compares the text, so a write landing between the two reads is refused too.
    crate::editing::save(at, &was, text).map_err(|why| match why {
        NotSaved::Moved(_) => Unsaved::Changed,
        NotSaved::Unreadable(why) => Unsaved::Unreadable(why.to_string()),
        NotSaved::Unwritable(why) => Unsaved::Unwritable(why.to_string()),
    })?;
    Ok(was)
}

/// `was` to `now` as a unified diff of `label`, cut at [`MOST_DIFF_LINES`], with whether it was cut. `None`
/// where nothing changed or git would not say. **Blocking**.
pub fn diff_of(label: &str, was: &str, now: &str) -> Option<(String, bool)> {
    if was == now {
        return None;
    }
    let folder = std::env::temp_dir().join(format!("armada-save-{:016x}", rand::random::<u64>()));
    std::fs::create_dir(&folder).ok()?;
    let written = std::fs::write(folder.join("was"), was).and_then(|()| std::fs::write(folder.join("now"), now));
    let output = written.ok().and_then(|()| {
        crate::files::git_in(&folder)
            .args(["diff", "--no-index", "--no-color", "--no-ext-diff", "--", "was", "now"])
            .output()
            .ok()
    });
    let _ = std::fs::remove_dir_all(&folder);
    let said = String::from_utf8_lossy(&output?.stdout).to_string();
    // git's own header names the two scratch files; the hunks are kept under the file's own name.
    let hunks: Vec<&str> = said.lines().skip_while(|line| !line.starts_with("@@")).collect();
    if hunks.is_empty() {
        return None;
    }
    let cut = hunks.len() > MOST_DIFF_LINES;
    let mut diff = format!("--- a/{label}\n+++ b/{label}\n");
    for line in hunks.iter().take(MOST_DIFF_LINES) {
        diff.push_str(line);
        diff.push('\n');
    }
    Some((diff, cut))
}

/// What a Job is told of a save in its copy.
pub fn told_of_save(label: &str, diff: &str, cut: bool) -> String {
    let cut = if cut { format!("\n\nThe diff is cut at {MOST_DIFF_LINES} lines. Read the file for the rest.") } else { String::new() };
    format!(
        "The person saved {label} in your copy. Read it again before you change it. What changed:\n\n```diff\n{diff}```{cut}"
    )
}

/// The first message of a Job an edit was handed to.
pub fn brief_of_edit(relative: &str, diff: &str) -> String {
    format!(
        "The person edited {relative} in his checkout and handed the edit to this Job. Apply the diff below in your copy, then land it as a pull request. His checkout's copy of the file is back at HEAD.\n\n```diff\n{diff}```"
    )
}

/// `relative`'s diff against HEAD in the checkout at `root`, with git's own `a/` and `b/` prefixes whatever its
/// config says. **Blocking**.
pub fn diff_against_head(root: &Path, relative: &str) -> Result<String, String> {
    let output = crate::files::git_in(root)
        .args(["--literal-pathspecs", "diff", "--no-color", "--no-ext-diff", "--src-prefix=a/", "--dst-prefix=b/", "HEAD", "--", relative])
        .output()
        .map_err(|why| why.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

/// `relative` in the checkout at `root` put back to HEAD, index and working copy both. **Blocking**.
pub fn restored_to_head(root: &Path, relative: &str) -> Result<(), String> {
    let output = crate::files::git_in(root)
        .args(["--literal-pathspecs", "checkout", "HEAD", "--", relative])
        .output()
        .map_err(|why| why.to_string())?;
    if output.status.success() {
        return Ok(());
    }
    Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
}

/// `at` as a `/`-separated path inside `copy`, or as it is where it is not inside.
fn relative_to(copy: &Path, at: &Path) -> String {
    let root = std::fs::canonicalize(copy).unwrap_or_else(|_| copy.to_path_buf());
    match at.strip_prefix(&root) {
        Ok(inside) => inside.components().map(|part| part.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/"),
        Err(_) => at.display().to_string(),
    }
}

/// The copy a request names: a folder on disk, and the Job where it is one's.
struct Named {
    copy: Option<PathBuf>,
    job: Option<SessionId>,
}

impl Fleet {
    /// The copy `manifest_id` or `session_id` names, or this Mac where neither does. **A Job that has ended is no
    /// copy to write**: its slot went back to the pool, and may be another Job's by now.
    async fn copy_named(
        &self,
        manifest_id: Option<ManifestId>,
        session_id: Option<SessionId>,
        writing: bool,
    ) -> Result<Named, Refusal> {
        match (manifest_id, session_id) {
            (Some(_), Some(_)) => Err(self.hosted_refusal(FILE_NOT_ADDRESSABLE, "name a repository or a job, not both")),
            (Some(manifest), None) => {
                let served = self
                    .served_named(Some(&manifest))
                    .map_err(|_| self.hosted_refusal(FILE_NOT_ADDRESSABLE, "no repository is served under that manifest id"))?;
                Ok(Named { copy: Some(PathBuf::from(served.root())), job: None })
            }
            (None, Some(job)) => {
                let session = self.store().lock().await.session(job.as_str()).map_err(|why| self.ledger_fault(why))?;
                let Some(session) = session else {
                    return Err(self.hosted_refusal(FILE_NOT_ADDRESSABLE, "no job is named that"));
                };
                if writing && session.ended_at.is_some() {
                    return Err(self.hosted_refusal(FILE_NOT_ADDRESSABLE, "that job has ended, and its slot may be another job's now"));
                }
                Ok(Named { copy: Some(PathBuf::from(session.cwd)), job: Some(job) })
            }
            (None, None) => Ok(Named { copy: None, job: None }),
        }
    }

    fn not_in_its_copy(&self) -> Refusal {
        self.hosted_refusal(
            FILE_NOT_ADDRESSABLE,
            "that path is not a file inside the copy named, or with no copy named is neither absolute nor led by ~",
        )
    }

    /// `read_file`.
    pub async fn file_read(
        &self,
        manifest_id: Option<ManifestId>,
        session_id: Option<SessionId>,
        path: String,
    ) -> Result<FileRead, Refusal> {
        let Named { copy, .. } = self.copy_named(manifest_id, session_id, false).await?;
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let read = tokio::task::spawn_blocking(move || -> Result<_, Option<Unread>> {
            let at = located(copy.as_deref(), &path, home.as_deref()).map_err(|_| None)?;
            read_at(&at).map(|(version, file)| (at, version, file)).map_err(Some)
        })
        .await
        .map_err(|why| self.hosted_fault(REPOSITORY_FILE_UNREADABLE, &why.to_string()))?;
        match read {
            Ok((at, version, file)) => Ok(FileRead { path: at.display().to_string(), version, file }),
            Err(None | Some(Unread::NotAddressable)) => Err(self.not_in_its_copy()),
            Err(Some(Unread::TooBig)) => Err(self.hosted_refusal(REPOSITORY_FILE_TOO_BIG, "that file is over 8 MiB")),
            Err(Some(Unread::Binary)) => Err(self.hosted_refusal(REPOSITORY_FILE_BINARY, "that file is not text and not a picture")),
            Err(Some(Unread::Unreadable(why))) => Err(self.hosted_fault(REPOSITORY_FILE_UNREADABLE, &why)),
        }
    }

    /// `save_file`. A save in a Job's copy tells its agent what changed.
    pub async fn file_saved(self: &Arc<Self>, save: SaveFile) -> Result<FileSaved, Refusal> {
        let SaveFile { manifest_id, session_id, path, text, version } = save;
        let Named { copy, job } = self.copy_named(manifest_id, session_id, true).await?;
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let new_version = version_of(text.as_bytes());
        let saved = tokio::task::spawn_blocking(move || -> Result<_, Option<Unsaved>> {
            let at = match located(copy.as_deref(), &path, home.as_deref()) {
                Ok(at) => at,
                Err(Unplaced::Gone) => return Err(Some(Unsaved::Changed)),
                Err(Unplaced::Outside) => return Err(None),
            };
            let was = save_at(&at, &version, &text).map_err(Some)?;
            let label = copy.as_deref().map_or_else(|| at.display().to_string(), |copy| relative_to(copy, &at));
            let diff = diff_of(&label, &was, &text);
            Ok((at, label, diff))
        })
        .await
        .map_err(|why| self.hosted_fault(FILE_UNWRITABLE, &why.to_string()))?;
        let (at, label, diff) = match saved {
            Ok(saved) => saved,
            Err(None) => return Err(self.not_in_its_copy()),
            Err(Some(Unsaved::Changed)) => {
                let said = "that file changed on disk since it was read, so nothing was saved. Read it again.";
                return Err(Refusal::IllegalMove(WireError::raised(FILE_CHANGED, said, self.run_id())));
            }
            Err(Some(Unsaved::TooBig)) => return Err(self.hosted_refusal(REPOSITORY_FILE_TOO_BIG, "that text is over 8 MiB")),
            Err(Some(Unsaved::Binary)) => return Err(self.hosted_refusal(REPOSITORY_FILE_BINARY, "the file on disk is not text")),
            Err(Some(Unsaved::Unreadable(why))) => return Err(self.hosted_fault(REPOSITORY_FILE_UNREADABLE, &why)),
            Err(Some(Unsaved::Unwritable(why))) => {
                let said = format!("that file could not be written: {why}. What is on disk is what was there before.");
                return Err(self.hosted_fault(FILE_UNWRITABLE, &said));
            }
        };
        let told = match (job, diff) {
            (Some(job), Some((diff, cut))) => self.told_of_his_act(job.as_str(), &told_of_save(&label, &diff, cut)).await.unwrap_or(false),
            _ => false,
        };
        Ok(FileSaved { path: at.display().to_string(), version: new_version, told })
    }

    /// `start_job_with_edit`. His checkout is put back only once the Job has started.
    pub async fn job_started_with_edit(self: &Arc<Self>, start: StartJobWithEdit) -> Result<JobWithEdit, Refusal> {
        let StartJobWithEdit { manifest_id, path } = start;
        let Named { copy, .. } = self.copy_named(Some(manifest_id.clone()), None, true).await?;
        let root = copy.unwrap_or_default();
        let at = root.clone();
        let found = tokio::task::spawn_blocking(move || -> Result<_, Option<String>> {
            let file = located(Some(at.as_path()), &path, None).map_err(|_| None)?;
            let relative = relative_to(&at, &file);
            diff_against_head(&at, &relative).map(|diff| (relative, diff)).map_err(Some)
        })
        .await
        .map_err(|why| self.hosted_fault(FILE_UNWRITABLE, &why.to_string()))?;
        let (relative, diff) = match found {
            Ok(found) => found,
            Err(None) => return Err(self.not_in_its_copy()),
            Err(Some(why)) => return Err(self.hosted_fault(FILE_UNWRITABLE, &format!("git would not diff that file: {why}"))),
        };
        if diff.trim().is_empty() {
            let said = format!("{relative} has no change against HEAD, so no job was started");
            return Err(Refusal::IllegalMove(WireError::raised(FILE_UNCHANGED, said, self.run_id())));
        }
        let dispatch = DispatchJob {
            start: StartSession {
                harness: None,
                project: None,
                manifest_id,
                title: Some(format!("Land the edit to {relative}")),
                model: None,
                effort: None,
                mode: None,
                root: None,
                fork: None,
                request: None,
                after: None,
                held: false,
                project_rows: Vec::new(),
                on_your_words: None,
                workflow: None,
            },
            kind: None,
            then: vec![DispatchThen::Message(DispatchMessage {
                text: brief_of_edit(&relative, &diff),
                attachments: Vec::new(),
                mentions: Vec::new(),
                sketches: Vec::new(),
            })],
        };
        let started = Box::pin(self.dispatch_started(dispatch)).await?;
        let put_back = {
            let relative = relative.clone();
            tokio::task::spawn_blocking(move || restored_to_head(&root, &relative)).await
        };
        if let Some(why) = match put_back {
            Ok(Ok(())) => None,
            Ok(Err(why)) => Some(why),
            Err(why) => Some(why.to_string()),
        } {
            let said = format!("job {} started with the edit, but {relative} was not put back to HEAD: {why}", started.id.as_str());
            let fault = WireError::raised(FILE_UNWRITABLE, said, self.run_id())
                .with_field("session_id", WireValue::Str(started.id.as_str().to_string()));
            return Err(Refusal::Fault(fault));
        }
        Ok(JobWithEdit { session_id: started.id })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tilde_is_his_home() {
        let home = Path::new("/Users/someone");
        assert_eq!(expanded("~", Some(home)), Some(PathBuf::from("/Users/someone")));
        assert_eq!(expanded("~/notes/a.md", Some(home)), Some(PathBuf::from("/Users/someone/notes/a.md")));
        assert_eq!(expanded("/etc/hosts", Some(home)), Some(PathBuf::from("/etc/hosts")));
    }

    #[test]
    fn a_path_neither_absolute_nor_led_by_a_tilde_is_not_one_on_this_mac() {
        let home = Path::new("/Users/someone");
        assert_eq!(expanded("notes/a.md", Some(home)), None);
        assert_eq!(expanded("~other/a.md", Some(home)), None, "another person's home is not expanded");
        assert_eq!(expanded("~/a.md", None), None, "no home, no tilde");
    }

    #[test]
    fn a_version_is_the_hex_sha256_of_the_bytes() {
        assert_eq!(version_of(b""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
    }

    #[test]
    fn a_diff_names_the_file_and_is_cut_at_its_most_lines() {
        let (diff, cut) = diff_of("src/a.rs", "one\ntwo\n", "one\nthree\n").expect("a diff");
        assert!(diff.starts_with("--- a/src/a.rs\n+++ b/src/a.rs\n@@"), "{diff}");
        assert!(diff.contains("-two\n+three\n"), "{diff}");
        assert!(!cut);

        let many = (0..MOST_DIFF_LINES * 2).map(|n| format!("{n}\n")).collect::<String>();
        let (diff, cut) = diff_of("b.txt", "", &many).expect("a diff");
        assert!(cut);
        assert_eq!(diff.lines().count(), MOST_DIFF_LINES + 2);
        assert_eq!(diff_of("c.txt", "same\n", "same\n"), None);
    }
}
