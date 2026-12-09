//! Home's data, editing rules, and saved arrangement. The app supplies the renderer.

mod spec;
pub mod rail_footer;
mod renderer;

pub use renderer::{review_size, Destination, HomeFixture, Host};

pub use spec::*;

use std::{collections::{BTreeMap, BTreeSet}, fs, io, path::Path};

use serde::{Deserialize, Serialize};

pub const MIN_BLOCK_HEIGHT: f32 = 120.;
pub const MAX_BLOCK_HEIGHT: f32 = 720.;
const VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Layout {
    version: u32,
    order: Vec<String>,
    #[serde(skip)]
    accepted: BTreeSet<String>,
    #[serde(default)]
    edits: BTreeMap<String, BlockEdit>,
    #[serde(default)]
    rail: Option<f32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    places: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct BlockEdit {
    title: Option<String>,
    height: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    width: Option<f32>,
    #[serde(default)]
    muted_surface: bool,
    #[serde(default)]
    surface: Option<String>,
    #[serde(default)]
    hidden: bool,
}

impl Layout {
    pub fn new(order: Vec<String>) -> Self {
        let accepted = order.iter().cloned().collect();
        Self::with_options(order, accepted)
    }

    pub fn with_options(order: Vec<String>, accepted: BTreeSet<String>) -> Self {
        Self { version: VERSION, order, accepted, edits: BTreeMap::new(), rail: None, places: Vec::new() }
    }

    pub fn read(path: &Path, defaults: &Self) -> io::Result<Self> {
        let mut saved: Self = ipc::decode("Home layout", &fs::read(path)?)
            .map_err(|why| io::Error::new(io::ErrorKind::InvalidData, why.to_string()))?;
        if saved.version != VERSION {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "Unsupported Home layout version"));
        }
        saved.accepted = defaults.accepted.clone();
        let mut seen = BTreeSet::new();
        saved.order.retain(|id| saved.accepted.contains(id) && seen.insert(id.clone()));
        saved.order.extend(defaults.order.iter().filter(|id| seen.insert((*id).clone())).cloned());
        saved.edits.retain(|id, edit| {
            edit.height = edit.height.filter(|height| height.is_finite())
                .map(|height| height.clamp(MIN_BLOCK_HEIGHT, MAX_BLOCK_HEIGHT));
            edit.title = edit.title.as_deref().and_then(valid_title);
            saved.order.contains(id)
        });
        saved.rail = saved.rail.filter(|width| width.is_finite());
        Ok(saved)
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&temporary, serde_json::to_vec_pretty(self)?)?;
        fs::rename(temporary, path)
    }

    pub fn order(&self) -> &[String] {
        &self.order
    }

    pub fn can_insert(&self, id: &str) -> bool {
        self.accepted.contains(id) && !self.order.iter().any(|block| block == id)
    }

    pub fn insert(&mut self, id: &str, gap: usize) -> bool {
        if gap > self.order.len() || !self.can_insert(id) {
            return false;
        }
        self.order.insert(gap, id.to_owned());
        true
    }

    pub fn remove_optional(&mut self, id: &str, defaults: &Self) -> bool {
        if defaults.order.iter().any(|block| block == id) {
            return false;
        }
        let Some(index) = self.order.iter().position(|block| block == id) else { return false };
        self.order.remove(index);
        self.edits.remove(id);
        true
    }

    pub fn move_block(&mut self, id: &str, gap: usize) -> bool {
        let Some(source) = self.order.iter().position(|child| child == id) else { return false };
        if gap > self.order.len() || gap == source || gap == source + 1 {
            return false;
        }
        let block = self.order.remove(source);
        self.order.insert(gap - usize::from(source < gap), block);
        true
    }

    pub fn rename(&mut self, id: &str, title: &str) {
        if self.order.iter().any(|block| block == id) {
            self.edits.entry(id.to_owned()).or_default().title = valid_title(title);
        }
    }

    pub fn title(&self, id: &str) -> Option<&str> {
        self.edits.get(id)?.title.as_deref()
    }

    pub fn resize(&mut self, id: &str, height: f32) {
        if height.is_finite() && self.order.iter().any(|block| block == id) {
            self.edits.entry(id.to_owned()).or_default().height = Some(height.clamp(MIN_BLOCK_HEIGHT, MAX_BLOCK_HEIGHT));
        }
    }

    pub fn height(&self, id: &str) -> Option<f32> {
        self.edits.get(id)?.height
    }

    pub fn resize_width(&mut self, id: &str, width: f32) {
        if width.is_finite() && width > 0. && self.order.iter().any(|block| block == id) {
            self.edits.entry(id.to_owned()).or_default().width = Some(width);
        }
    }

    pub fn width(&self, id: &str) -> Option<f32> {
        self.edits.get(id)?.width.filter(|width| width.is_finite() && *width > 0.)
    }

    pub fn place_order(&self) -> &[String] {
        &self.places
    }

    pub fn set_place_order(&mut self, places: Vec<String>) {
        self.places = places;
    }

    pub fn rail_width(&self) -> Option<f32> {
        self.rail
    }

    pub fn set_rail_width(&mut self, width: f32) {
        self.rail = width.is_finite().then_some(width);
    }

    pub fn surface(&self, id: &str) -> Option<&str> {
        let edit = self.edits.get(id)?;
        edit.surface.as_deref().filter(|token| matches!(*token, "surface-container" | "primary" | "secondary" | "warning" | "error"))
            .or_else(|| edit.muted_surface.then_some("surface-container-low"))
    }

    pub fn set_surface(&mut self, id: &str, token: &str) {
        if self.order.iter().any(|block| block == id) {
            let edit = self.edits.entry(id.to_owned()).or_default();
            edit.muted_surface = false;
            edit.surface = Some(token.to_owned());
        }
    }

    pub fn muted_surface(&self, id: &str) -> bool {
        self.edits.get(id).is_some_and(|edit| edit.muted_surface)
    }

    pub fn toggle_surface(&mut self, id: &str) {
        if self.order.iter().any(|block| block == id) {
            let edit = self.edits.entry(id.to_owned()).or_default();
            edit.muted_surface = !edit.muted_surface;
        }
    }

    pub fn hidden(&self, id: &str) -> bool {
        self.edits.get(id).is_some_and(|edit| edit.hidden)
    }

    pub fn toggle_visibility(&mut self, id: &str) {
        if self.order.iter().any(|block| block == id) {
            let edit = self.edits.entry(id.to_owned()).or_default();
            edit.hidden = !edit.hidden;
        }
    }

    pub fn reset_block(&mut self, id: &str) {
        self.edits.remove(id);
    }
}

fn valid_title(title: &str) -> Option<String> {
    let title = title.trim();
    (!title.is_empty()).then(|| title.chars().take(120).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_layout_reopens_edits_and_adds_new_default_blocks() {
        let path = std::env::temp_dir().join(format!("armada-mac-home-model-{}.json", std::process::id()));
        let mut layout = Layout::new(vec!["posts".into(), "sitting".into(), "old".into()]);
        assert!(layout.move_block("sitting", 0));
        layout.rename("posts", " Crew posts ");
        layout.resize("posts", MAX_BLOCK_HEIGHT + 1.);
        layout.resize_width("posts", 420.);
        layout.set_place_order(vec!["Voyages".into(), "Home".into()]);
        layout.toggle_visibility("sitting");
        layout.toggle_surface("sitting");
        layout.save(&path).expect("save the Home arrangement");

        let defaults = Layout::new(vec!["posts".into(), "sitting".into(), "voyages".into()]);
        let loaded = Layout::read(&path, &defaults).expect("reopen the Home arrangement");
        fs::remove_file(path).expect("remove the saved fixture");

        assert_eq!(loaded.order(), ["sitting", "posts", "voyages"]);
        assert_eq!(loaded.title("posts"), Some("Crew posts"));
        assert_eq!(loaded.height("posts"), Some(MAX_BLOCK_HEIGHT));
        assert_eq!(loaded.width("posts"), Some(420.));
        assert_eq!(loaded.place_order(), ["Voyages", "Home"]);
        assert!(loaded.hidden("sitting"));
        assert!(loaded.muted_surface("sitting"));
    }
}
