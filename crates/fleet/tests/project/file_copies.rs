//! `read_file`, `save_file` and `start_job_with_edit`: a file in his checkout, in a Job's copy or on this Mac,
//! read with a version, saved only over that version, and an edit in his checkout handed to a new Job. **No
//! terminal and no agent**: the session-host rig's served root is his checkout, a Job started on it has its
//! own `cwd`, and each route is asked through its own trait method.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use api::{HostedSessions, Refusal};
use ipc::{RepositoryFile, SaveFile, SessionId, StartJobWithEdit};

use fleet::session_host::file_copies::{version_of, FILE_CHANGED, FILE_NOT_ADDRESSABLE, FILE_UNCHANGED};
use fleet::test_support::tmp::TempDir;
use fleet_support::session_host::{rig, Rig};

fn git(root: &Path, args: &[&str]) {
    let run = std::process::Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"])
        .args(args)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .output()
        .expect("git on PATH");
    assert!(run.status.success(), "git {args:?}: {run:?}");
}

/// His checkout as a repository holding `notes/a.md` at `old\n`, committed.
fn a_checkout(rig: &Rig) -> PathBuf {
    let root = std::fs::canonicalize(&rig.root).expect("the served root");
    git(&root, &["-c", "init.defaultBranch=main", "init", "--quiet"]);
    std::fs::create_dir_all(root.join("notes")).unwrap();
    std::fs::write(root.join("notes/a.md"), "old\n").unwrap();
    git(&root, &["add", "notes/a.md"]);
    git(&root, &["commit", "--quiet", "-m", "the notes"]);
    root
}

/// The Job's copy, its `cwd`, made where the rig left none.
async fn copy_of(rig: &Rig, id: &SessionId) -> PathBuf {
    let cwd = rig.fleet.store().lock().await.session(id.as_str()).expect("reads").expect("kept").cwd;
    std::fs::create_dir_all(&cwd).unwrap();
    std::fs::canonicalize(cwd).unwrap()
}

fn code(refusal: &Refusal) -> (u16, &str) {
    (refusal.status(), refusal.error().code.as_str())
}

fn save(manifest: Option<&ipc::ManifestId>, job: Option<&SessionId>, path: &str, text: &str, version: &str) -> SaveFile {
    SaveFile {
        manifest_id: manifest.cloned(),
        session_id: job.cloned(),
        path: path.to_string(),
        text: text.to_string(),
        version: version.to_string(),
    }
}

#[tokio::test]
async fn his_checkout_is_read_with_the_version_of_its_bytes() {
    let rig = rig();
    let root = a_checkout(&rig);

    let read = rig.fleet.read_file(Some(rig.manifest.clone()), None, "notes/a.md".into()).await.expect("read");

    assert_eq!(read.path, root.join("notes/a.md").display().to_string());
    assert_eq!(read.version, version_of(b"old\n"));
    assert_eq!(read.file, RepositoryFile::Text { text: "old\n".into(), media_type: "text/markdown".into() });
}

#[tokio::test]
async fn a_jobs_copy_is_read_from_its_slot() {
    let rig = rig();
    let id = rig.start().await;
    let copy = copy_of(&rig, &id).await;
    std::fs::write(copy.join("job.txt"), "the job's\n").unwrap();

    let read = rig.fleet.read_file(None, Some(id), "job.txt".into()).await.expect("read");

    assert_eq!(read.path, copy.join("job.txt").display().to_string());
    assert_eq!(read.file, RepositoryFile::Text { text: "the job's\n".into(), media_type: "text/plain".into() });
}

#[tokio::test]
async fn a_path_on_this_mac_is_read_where_it_is_and_a_bare_one_is_refused() {
    let rig = rig();
    let elsewhere = TempDir::new();
    let file = std::fs::canonicalize(elsewhere.path()).unwrap().join("loose.txt");
    std::fs::write(&file, "loose\n").unwrap();

    let read = rig.fleet.read_file(None, None, file.display().to_string()).await.expect("read");
    assert_eq!(read.version, version_of(b"loose\n"));

    let bare = rig.fleet.read_file(None, None, "loose.txt".into()).await.expect_err("refused");
    assert_eq!(code(&bare), (422, FILE_NOT_ADDRESSABLE), "a path on this Mac is absolute or led by ~");
}

#[tokio::test]
async fn naming_both_copies_is_refused() {
    let rig = rig();
    a_checkout(&rig);
    let id = rig.start().await;
    let both = rig.fleet.read_file(Some(rig.manifest.clone()), Some(id), "notes/a.md".into()).await.expect_err("refused");
    assert_eq!(code(&both), (422, FILE_NOT_ADDRESSABLE));
}

#[tokio::test]
async fn a_path_that_escapes_its_copy_is_neither_read_nor_saved() {
    let rig = rig();
    let root = a_checkout(&rig);
    let outside = TempDir::new();
    let secret = std::fs::canonicalize(outside.path()).unwrap().join("secret.txt");
    std::fs::write(&secret, "secret\n").unwrap();
    std::os::unix::fs::symlink(&secret, root.join("notes/link.txt")).unwrap();
    let version = version_of(b"secret\n");

    for path in [secret.display().to_string(), "../../secret.txt".to_string(), "notes/link.txt".to_string()] {
        let read = rig.fleet.read_file(Some(rig.manifest.clone()), None, path.clone()).await.expect_err("refused");
        assert_eq!(code(&read), (422, FILE_NOT_ADDRESSABLE), "read {path}");
        let saved = Arc::clone(&rig.fleet)
            .save_file(save(Some(&rig.manifest), None, &path, "written\n", &version))
            .await
            .expect_err("refused");
        assert_eq!(code(&saved), (422, FILE_NOT_ADDRESSABLE), "save {path}");
    }
    assert_eq!(std::fs::read_to_string(&secret).unwrap(), "secret\n", "nothing outside the copy was written");
}

#[tokio::test]
async fn a_save_in_his_checkout_writes_the_file_keeps_its_mode_and_answers_the_new_version() {
    let rig = rig();
    let root = a_checkout(&rig);
    let file = root.join("notes/a.md");
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o750)).unwrap();

    let saved = Arc::clone(&rig.fleet)
        .save_file(save(Some(&rig.manifest), None, "notes/a.md", "new\n", &version_of(b"old\n")))
        .await
        .expect("saved");

    assert_eq!(std::fs::read_to_string(&file).unwrap(), "new\n");
    assert_eq!(saved.version, version_of(b"new\n"));
    assert!(!saved.told, "his checkout has no agent to tell");
    assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o750);
    assert!(!root.join("notes/.a.md.saving").exists(), "nothing staged is left behind");
}

#[tokio::test]
async fn a_save_over_a_version_that_moved_is_refused_and_writes_nothing() {
    let rig = rig();
    let root = a_checkout(&rig);
    std::fs::write(root.join("notes/a.md"), "moved\n").unwrap();

    let refused = Arc::clone(&rig.fleet)
        .save_file(save(Some(&rig.manifest), None, "notes/a.md", "new\n", &version_of(b"old\n")))
        .await
        .expect_err("refused");

    assert!(matches!(refused, Refusal::IllegalMove(_)), "{refused:?}");
    assert_eq!(code(&refused), (409, FILE_CHANGED));
    assert_eq!(std::fs::read_to_string(root.join("notes/a.md")).unwrap(), "moved\n");

    std::fs::remove_file(root.join("notes/a.md")).unwrap();
    let gone = Arc::clone(&rig.fleet)
        .save_file(save(Some(&rig.manifest), None, "notes/a.md", "new\n", &version_of(b"moved\n")))
        .await
        .expect_err("refused");
    assert_eq!(code(&gone), (409, FILE_CHANGED), "a file gone since the read moved too");
    assert!(!root.join("notes/a.md").exists(), "a save never makes a file");
}

#[tokio::test]
async fn a_save_in_a_jobs_copy_tells_its_agent_the_path_and_the_diff() {
    let rig = rig();
    let id = rig.start().await;
    let copy = copy_of(&rig, &id).await;
    std::fs::create_dir_all(copy.join("src")).unwrap();
    std::fs::write(copy.join("src/one.rs"), "fn one() {}\nfn two() {}\n").unwrap();

    let saved = Arc::clone(&rig.fleet)
        .save_file(save(None, Some(&id), "src/one.rs", "fn one() {}\nfn three() {}\n", &version_of(b"fn one() {}\nfn two() {}\n")))
        .await
        .expect("saved");

    assert_eq!(std::fs::read_to_string(copy.join("src/one.rs")).unwrap(), "fn one() {}\nfn three() {}\n");
    assert!(saved.told, "the Job's agent was told");
    let rows = format!("{:?}", rig.rows(&id).await);
    assert!(rows.contains("The person saved src/one.rs in your copy"), "{rows}");
    assert!(rows.contains("--- a/src/one.rs") && rows.contains("-fn two() {}") && rows.contains("+fn three() {}"), "{rows}");
}

#[tokio::test]
async fn an_edit_handed_to_a_job_starts_it_with_the_diff_and_puts_his_file_back_to_head() {
    let rig = rig();
    let root = a_checkout(&rig);
    std::fs::write(root.join("notes/a.md"), "new\n").unwrap();

    let started = Arc::clone(&rig.fleet)
        .start_job_with_edit(StartJobWithEdit { manifest_id: rig.manifest.clone(), path: "notes/a.md".into() })
        .await
        .expect("started");

    assert_eq!(std::fs::read_to_string(root.join("notes/a.md")).unwrap(), "old\n", "his checkout is back at HEAD");
    let rows = format!("{:?}", rig.rows(&started.session_id).await);
    assert!(rows.contains("land it as a pull request"), "{rows}");
    assert!(rows.contains("--- a/notes/a.md") && rows.contains("-old") && rows.contains("+new"), "{rows}");

    let unchanged = Arc::clone(&rig.fleet)
        .start_job_with_edit(StartJobWithEdit { manifest_id: rig.manifest.clone(), path: "notes/a.md".into() })
        .await
        .expect_err("refused");
    assert_eq!(code(&unchanged), (409, FILE_UNCHANGED), "a file at HEAD has no edit to hand on");
}
