//! `get_prototype_pictures` and `get_prototype_picture`: a prototype part drawn as a picture a state, for the phone,
//! which cannot draw the scene. **The Mac draws, Fleet keeps, the phone shows.** The first ask of a revision starts the
//! native Bridge's `--prototype-pictures` through [`Capture::prototype`] and answers `drawing`; the pictures and
//! `states.json` are kept under the support folder, so a drawn revision is never drawn again.
//! `crates/ipc/operations/get_prototype_pictures.toml`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use adapter_traits::{AgentHarness, Delivery, Vcs, WorkProduct};
use api::Refusal;
use ipc::{PartContent, PrototypeDrawing, PrototypePart, PrototypePictures, PrototypeStateFile, PrototypeStatePicture, WireError};
use sha2::{Digest, Sha256};

use super::archiving::ARTIFACT_NOT_HELD;
use crate::daemon::Fleet;
use crate::picture_capture::Capture;

/// The folder under Armada's support folder the pictures are kept in.
const FOLDER: &str = "prototype-pictures";
/// What the native Bridge writes beside the pictures.
const STATES: &str = "states.json";
const PART_UNKNOWN: &str = "fleet.prototype_part_unknown";
const PICTURE_UNKNOWN: &str = "fleet.prototype_picture_unknown";

/// The revisions being drawn now, and those that would not draw with why, by their folder. In memory only: a Fleet
/// started again tries a troubled one again. **One entry is one drawing**, so a revision is drawn at most once at a time.
#[derive(Clone, Default)]
pub(crate) struct Drawing(Arc<Mutex<HashMap<PathBuf, Option<String>>>>);

impl Drawing {
    /// What stands for `dir` now, or `None` once this caller holds the drawing of it.
    fn start(&self, dir: &Path) -> Option<PrototypePictures> {
        let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        // Read again under the lock: a drawing that ended between the caller's read and this one is on disk.
        if let Some(states) = drawn(dir) {
            return Some(states);
        }
        match held.get(dir) {
            Some(why) => Some(standing(why.clone())),
            None => {
                held.insert(dir.to_path_buf(), None);
                None
            }
        }
    }

    fn standing(&self, dir: &Path) -> Option<PrototypePictures> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).get(dir).map(|why| standing(why.clone()))
    }

    fn ended(&self, dir: &Path, trouble: Option<String>) {
        let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        match trouble {
            Some(why) => held.insert(dir.to_path_buf(), Some(why)),
            None => held.remove(dir),
        };
    }
}

fn standing(trouble: Option<String>) -> PrototypePictures {
    match trouble {
        Some(why) => PrototypePictures { drawn: PrototypeDrawing::Trouble, states: Vec::new(), trouble: Some(why) },
        None => PrototypePictures { drawn: PrototypeDrawing::Drawing, states: Vec::new(), trouble: None },
    }
}

/// Where one revision of one part is kept: a folder per Job, artifact and part, hashed since each is any text, then
/// one per revision.
fn folder_of(home: &str, id: &str, artifact: &str, part: &str, revision: u32) -> PathBuf {
    let mut hash = Sha256::new();
    for said in [id, artifact, part] {
        hash.update(said.as_bytes());
        hash.update([0]);
    }
    let named: String = hash.finalize().iter().take(16).map(|byte| format!("{byte:02x}")).collect();
    crate::runtime::support_dir(home).join(FOLDER).join(named).join(revision.to_string())
}

fn states_of(dir: &Path) -> Option<Vec<PrototypeStateFile>> {
    let text = std::fs::read(dir.join(STATES)).ok()?;
    ipc::decode("a prototype's drawn states", &text).ok()
}

fn drawn(dir: &Path) -> Option<PrototypePictures> {
    let states = states_of(dir)?;
    Some(PrototypePictures { drawn: PrototypeDrawing::Drawn, states: states.iter().map(PrototypeStatePicture::from).collect(), trouble: None })
}

/// Draw `part` into `dir` with the app at `app`: into a folder beside it, moved into place once whole, so a folder at
/// `dir` is always a drawing that finished.
fn draw(capture: &dyn Capture, app: &Path, part: &PrototypePart, dir: &Path) -> Result<(), String> {
    if !app.is_file() {
        return Err(String::from("there is no native build on this Mac to draw it with"));
    }
    let working = dir.with_extension("drawing");
    let _ = std::fs::remove_dir_all(&working);
    std::fs::create_dir_all(&working).map_err(|why| format!("Fleet could not make {}: {why}", working.display()))?;
    let asked = dir.with_extension("part.json");
    // Strings alone, which always encode.
    std::fs::write(&asked, ipc::encode(part).unwrap_or_default()).map_err(|why| format!("Fleet could not write {}: {why}", asked.display()))?;
    let drew = capture.prototype(app, &asked, &working);
    let _ = std::fs::remove_file(&asked);
    let moved = drew.and_then(|()| match states_of(&working) {
        Some(_) => std::fs::rename(&working, dir).map_err(|why| format!("Fleet could not keep the pictures: {why}")),
        None => Err(String::from("the native Bridge wrote no list of the states it drew")),
    });
    if moved.is_err() {
        let _ = std::fs::remove_dir_all(&working);
    }
    moved
}

impl<H, V, W> Fleet<H, V, W>
where
    H: AgentHarness + Send + Sync + 'static,
    H::Error: std::error::Error + Send + Sync + 'static,
    V: Vcs + Delivery + Send + Sync + 'static,
    V::Error: std::error::Error + Send + Sync + 'static,
    V::CommitError: std::error::Error + Send + Sync + 'static,
    W: WorkProduct + Send + Sync + 'static,
    W::Error: std::error::Error + Send + Sync + 'static,
{
    /// `get_prototype_pictures`.
    pub(crate) async fn prototype_pictures(&self, id: &str, artifact: &str, part: &str, revision: u32) -> Result<PrototypePictures, Refusal> {
        let id = id.trim();
        let dir = folder_of(&self.host().home, id, artifact, part, revision);
        if let Some(pictures) = drawn(&dir).or_else(|| self.prototype_drawing().standing(&dir)) {
            return Ok(pictures);
        }
        let held = self.job_artifacts(id).await?;
        let Some(holding) = held.iter().find(|one| one.id == artifact) else {
            return Err(self.hosted_refusal(ARTIFACT_NOT_HELD, &format!("this job holds no artifact `{artifact}`")));
        };
        let prototype = match holding.parts.iter().find(|one| one.id == part) {
            Some(found) if found.revision != revision => {
                return Err(self.hosted_refusal(PART_UNKNOWN, &format!("revision {revision} of `{part}` is not its newest, {}, and was never drawn", found.revision)));
            }
            Some(found) => match &found.content {
                PartContent::Prototype(prototype) => prototype.clone(),
                other => return Err(self.hosted_refusal(PART_UNKNOWN, &format!("`{part}` is a {} part, and only a prototype is drawn", other.kind().word()))),
            },
            None => return Err(self.hosted_refusal(PART_UNKNOWN, &format!("`{}` holds no part `{part}`", holding.title))),
        };
        let drawing = self.prototype_drawing().clone();
        if let Some(pictures) = drawing.start(&dir) {
            return Ok(pictures);
        }
        let capture = self.capture();
        let app = crate::native_walks::running_build(&self.host().home).join("Armada.app/Contents/MacOS/Armada");
        tokio::task::spawn_blocking(move || {
            let drew = draw(&*capture, &app, &prototype, &dir);
            drawing.ended(&dir, drew.err().map(|why| format!("The prototype was not drawn: {why}")));
        });
        Ok(standing(None))
    }

    /// `get_prototype_picture`.
    pub(crate) async fn prototype_picture(&self, id: &str, artifact: &str, part: &str, revision: u32, state: &str) -> Result<Vec<u8>, Refusal> {
        let dir = folder_of(&self.host().home, id.trim(), artifact, part, revision);
        let unknown = || Refusal::NotFound(WireError::raised(PICTURE_UNKNOWN, format!("no picture of the state `{state}` of revision {revision} of `{part}` is drawn"), self.run_id()));
        let states = states_of(&dir).ok_or_else(unknown)?;
        let file = states.iter().find(|one| one.id == state).map(|one| one.file.clone()).ok_or_else(unknown)?;
        // A name the native Bridge wrote, read only in its own folder.
        if file.contains(['/', '\\']) || file.starts_with('.') {
            return Err(unknown());
        }
        std::fs::read(dir.join(file)).map_err(|_| unknown())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_revision_of_each_part_is_kept_in_a_folder_of_its_own() {
        let one = folder_of("/Users/user", "s1", "sketch:Ready", "ready.html", 1);
        assert_eq!(one.parent(), folder_of("/Users/user", "s1", "sketch:Ready", "ready.html", 2).parent());
        assert_ne!(one, folder_of("/Users/user", "s1", "sketch:Ready", "ready.html", 2));
        assert_ne!(one, folder_of("/Users/user", "s1", "sketch:Ready", "other.html", 1));
        // The fields are kept apart, so moving text from one to the next is another part.
        assert_ne!(folder_of("/Users/user", "s1", "ab", "c", 1), folder_of("/Users/user", "s1", "a", "bc", 1));
        assert!(one.starts_with("/Users/user/Library/Application Support/Armada/prototype-pictures"));
    }
}
