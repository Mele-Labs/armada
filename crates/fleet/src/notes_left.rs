//! The notes the person left on Bridge, watched once their file is new to the repository's annotations: a note that waits
//! open and sent to no Job for [`NOTE_SENT_WAIT`] is left, and Fleet files it as an ask (`story::outside`). Each tick also
//! raises a Job's `raise_conflict` or `ask_held` that an earlier Fleet held back for the Operator, on the sending Job's own
//! Needs you. **Nothing is written to the forge.**

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use ipc::annotations::{note_read, NoteRead};

use crate::daemon::Fleet;

/// How long an open note sent to no Job is read again each tick, for the person to send it, before
/// it is filed as it stands.
pub const NOTE_SENT_WAIT: Duration = Duration::from_secs(10 * 60);

fn held<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The notes being watched. In memory.
#[derive(Default)]
pub struct NotesWatch {
    /// The note files each repository's last listing held. A repository with no entry has not been
    /// listed since Fleet started, so its first listing only marks what is there.
    notes: Mutex<BTreeMap<String, BTreeSet<String>>>,
    /// The open notes sent to no Job yet, by repository and id, read again each tick.
    watching: Mutex<BTreeMap<(String, String), Watched>>,
    /// How long a note waits, where a test has set it.
    wait: Mutex<Option<Duration>>,
}

/// An open note the person may still send to a Job.
struct Watched {
    since: tokio::time::Instant,
    /// Whether it is filed if it waits out. A note already there when Fleet started is not.
    hand: bool,
}

impl NotesWatch {
    /// What `manifest`'s annotation directories hold now, as note ids: those not seen in an earlier
    /// listing, and whether this is the first listing since Fleet started, which marks what is there.
    fn notes_new(&self, manifest: &str, listed: BTreeSet<String>) -> (Vec<String>, bool) {
        let mut notes = held(&self.notes);
        match notes.get_mut(manifest) {
            Some(seen) => (listed.into_iter().filter(|id| seen.insert(id.clone())).collect(), false),
            None => {
                notes.insert(manifest.to_string(), listed.clone());
                (listed.into_iter().collect(), true)
            }
        }
    }

    /// How long a note waits to be sent to a Job.
    fn note_wait(&self) -> Duration {
        held(&self.wait).unwrap_or(NOTE_SENT_WAIT)
    }

    /// A test's own wait, so a note matures without ten minutes passing.
    #[cfg(any(test, feature = "test-support"))]
    pub fn note_wait_is(&self, wait: Duration) {
        *held(&self.wait) = Some(wait);
    }
}

impl Fleet {
    /// Each tick: a Job's ask an earlier Fleet held back stands on its own Needs you, and each note left is filed as an ask.
    pub async fn sources_handed(self: &Arc<Self>) {
        let asks = self.store().lock().await.unraised_job_asks().unwrap_or_default();
        for ask in asks {
            self.job_ask_raised(&ask.id).await;
        }
        self.notes_filed().await;
    }

    /// The notes that waited out [`NOTE_SENT_WAIT`] open and sent to no Job, each with the repository it was left in. What is done with them is
    /// the caller's.
    pub async fn notes_left(&self) -> Vec<(String, NoteRead)> {
        let mut found = Vec::new();
        let watch = self.notes_watch();
        let wait = watch.note_wait();
        for served in self.repositories().hosted() {
            let manifest = served.manifest().id().as_str().to_string();
            let places = adapters::annotation_places(std::path::Path::new(served.root()));
            let listed = tokio::task::spawn_blocking(move || note_files(&places)).await.unwrap_or_default();
            let ids: BTreeSet<String> = listed.iter().map(|(id, _)| id.clone()).collect();
            let (new, first) = watch.notes_new(&manifest, ids);
            {
                let mut watching = held(&watch.watching);
                for id in new {
                    watching.entry((manifest.clone(), id)).or_insert(Watched { since: tokio::time::Instant::now(), hand: !first });
                }
            }
            let ours: Vec<(String, std::path::PathBuf)> = {
                let watching = held(&watch.watching);
                listed.iter().filter(|(id, _)| watching.contains_key(&(manifest.clone(), id.clone()))).cloned().collect()
            };
            let gone: Vec<(String, String)> = {
                let watching = held(&watch.watching);
                watching.keys().filter(|(of, id)| *of == manifest && !ours.iter().any(|(there, _)| there == id)).cloned().collect()
            };
            for key in gone {
                held(&watch.watching).remove(&key);
            }
            let paths: Vec<std::path::PathBuf> = ours.iter().map(|(_, path)| path.clone()).collect();
            let reads: Vec<Option<NoteRead>> = tokio::task::spawn_blocking(move || paths.iter().map(|path| note_read(&std::fs::read(path).ok()?).ok()).collect()).await.unwrap_or_default();
            let mut left = Vec::new();
            for ((id, _), read) in ours.into_iter().zip(reads) {
                let key = (manifest.clone(), id);
                let Some((since, hand)) = held(&watch.watching).get(&key).map(|one| (one.since, one.hand)) else { continue };
                let done = |key: &(String, String)| {
                    held(&watch.watching).remove(key);
                };
                let Some(read) = read else {
                    done(&key);
                    continue;
                };
                if read.status != "open" {
                    done(&key);
                    continue;
                }
                if read.sent.is_some() {
                    done(&key);
                    continue;
                }
                if since.elapsed() >= wait {
                    done(&key);
                    if hand {
                        left.push(read);
                    }
                }
            }
            found.extend(left.into_iter().map(|read| (manifest.clone(), read)));
        }
        found
    }
}

/// The note files in `places`, as each one's id and path: the first of any id found twice.
fn note_files(places: &[std::path::PathBuf]) -> Vec<(String, std::path::PathBuf)> {
    let mut found: BTreeMap<String, std::path::PathBuf> = BTreeMap::new();
    for dir in places {
        for path in std::fs::read_dir(dir).into_iter().flatten().flatten().map(|entry| entry.path()) {
            let id = path.file_name().and_then(|name| name.to_str()).and_then(|name| name.strip_suffix(".json"));
            if let Some(id) = id.filter(|id| ipc::annotations::is_note_id(id)) {
                found.entry(id.to_string()).or_insert_with(|| path.clone());
            }
        }
    }
    found.into_iter().collect()
}
