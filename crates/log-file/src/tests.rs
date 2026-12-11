use std::cell::RefCell;
use std::io::Write;

use super::*;

fn write(path: &Path, bytes: usize) {
    OpenOptions::new().create(true).append(true).open(path).unwrap().write_all(&vec![b'x'; bytes]).unwrap();
}

fn names(dir: &Path) -> Vec<String> {
    let mut all: Vec<String> = fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    all.sort();
    all
}

#[test]
fn a_file_under_the_ceiling_is_left_alone() {
    let held = Scratch::new();
    let dir = held.0.clone();
    let path = dir.join("fleet.log");
    write(&path, 99);
    let rotated = Capped::new(&path, 100, 3).look(&|_| panic!("nothing to redirect")).unwrap();
    assert!(!rotated);
    assert_eq!(names(&dir), ["fleet.log"]);
}

#[test]
fn a_missing_file_is_not_an_error() {
    let held = Scratch::new();
    let dir = held.0.clone();
    assert!(!Capped::new(dir.join("fleet.log"), 100, 3).look(&|_| panic!("nothing to redirect")).unwrap());
}

#[test]
fn a_file_past_the_ceiling_is_renamed_and_a_fresh_one_put_under_the_process() {
    let held = Scratch::new();
    let dir = held.0.clone();
    let path = dir.join("fleet.log");
    write(&path, 100);
    let given = RefCell::new(Vec::new());
    let redirect = |file: &File| {
        given.borrow_mut().push(file.metadata()?.len());
        Ok(())
    };
    let rotated = Capped::new(&path, 100, 3).look(&redirect).unwrap();
    assert!(rotated);
    assert_eq!(names(&dir), ["fleet.log", "fleet.log.1"]);
    assert_eq!(fs::metadata(dir.join("fleet.log.1")).unwrap().len(), 100, "the old bytes are kept, not truncated");
    assert_eq!(*given.borrow(), [0], "the process is handed an empty file");
}

#[test]
fn only_the_kept_number_of_files_stay_however_often_it_rotates() {
    let held = Scratch::new();
    let dir = held.0.clone();
    let path = dir.join("fleet.log");
    let log = Capped::new(&path, 10, 3);
    for round in 0..6u8 {
        // What a process writes after each rotation: a file named by the round it was written in.
        fs::write(&path, vec![b'a' + round; 10]).unwrap();
        assert!(log.look(&|_| Ok(())).unwrap());
    }
    assert_eq!(names(&dir), ["fleet.log", "fleet.log.1", "fleet.log.2"]);
    assert_eq!(fs::read(dir.join("fleet.log.1")).unwrap(), vec![b'f'; 10], "the newest is .1");
    assert_eq!(fs::read(dir.join("fleet.log.2")).unwrap(), vec![b'e'; 10]);
}

#[test]
fn a_log_kept_alone_is_removed_when_it_is_full() {
    let held = Scratch::new();
    let dir = held.0.clone();
    let path = dir.join("fleet.log");
    write(&path, 10);
    assert!(Capped::new(&path, 10, 1).look(&|_| Ok(())).unwrap());
    assert_eq!(names(&dir), ["fleet.log"]);
}


/// The part that cannot be tried in this process without moving the test runner's own output: a
/// second run of this binary takes over its standard output and error, and the parent reads where
/// the lines went.
#[test]
fn taking_over_puts_what_the_process_prints_in_the_fresh_file() {
    let held = Scratch::new();
    let path = held.0.join("fleet.log");
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "tests::the_process_that_takes_over", "--nocapture"])
        .env("LOG_FILE_TEST_PATH", &path)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .unwrap();
    assert!(status.success());
    let fresh = fs::read_to_string(&path).unwrap();
    assert!(fresh.contains("printed after the takeover") && fresh.contains("errored after the takeover"), "{fresh:?}");
    assert_eq!(fs::read(held.0.join("fleet.log.1")).unwrap(), vec![b'x'; 20], "what was there before is kept");
}

/// Run by the test above and by itself does nothing.
#[test]
fn the_process_that_takes_over() {
    let Some(path) = std::env::var_os("LOG_FILE_TEST_PATH") else { return };
    fs::write(&path, vec![b'x'; 20]).unwrap();
    keep_capped(Capped::new(&path, 10, 3));
    use std::io::Write as _;
    writeln!(std::io::stdout(), "printed after the takeover").unwrap();
    writeln!(std::io::stderr(), "errored after the takeover").unwrap();
}

/// A folder for one test, made fresh because nextest reuses pids across processes.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Scratch {
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_nanos());
        let path = std::env::temp_dir().join(format!(
            "log-file-{}-{nanos}-{}",
            std::process::id(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Scratch(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
