//! A prototype part drawn as pictures, one a state, for a client that cannot draw the scene itself: the phone.
//! **The Mac draws, Fleet keeps, the phone shows.** `get_prototype_pictures` and `get_prototype_picture`.
//! `crates/ipc/operations/get_prototype_pictures.toml`.

use serde::{Deserialize, Serialize};

/// Where the drawing of one revision of a prototype part stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrototypeDrawing {
    /// Under way. Ask again in a couple of seconds.
    Drawing,
    Drawn,
    /// Not drawn, and `trouble` says why.
    Trouble,
}

/// One state of the scene, drawn. `width` and `height` are the picture's pixels.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrototypeStatePicture {
    /// The `<state>`'s id, which `get_prototype_picture` names.
    pub id: String,
    /// The `<state>`'s `title`, else its id.
    pub title: String,
    /// The `<state>`'s `says`: what it shows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub says: Option<String>,
    pub width: u32,
    pub height: u32,
}

/// `get_prototype_pictures`: whether one revision of a prototype part is drawn, and its states in the scene's order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrototypePictures {
    pub drawn: PrototypeDrawing,
    /// Empty until `drawn`.
    pub states: Vec<PrototypeStatePicture>,
    /// Why it was not drawn, in Fleet's words. Only on `trouble`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trouble: Option<String>,
}

/// One line of `states.json`, which the native Bridge's `--prototype-pictures` writes beside the pictures and Fleet
/// reads. **Not on the wire**: Fleet serves [`PrototypeStatePicture`], which names no file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrototypeStateFile {
    pub id: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub says: Option<String>,
    /// The picture's file name in the same folder, `NN-<state id>.png`.
    pub file: String,
    pub width: u32,
    pub height: u32,
}

impl From<&PrototypeStateFile> for PrototypeStatePicture {
    fn from(file: &PrototypeStateFile) -> PrototypeStatePicture {
        PrototypeStatePicture { id: file.id.clone(), title: file.title.clone(), says: file.says.clone(), width: file.width, height: file.height }
    }
}
