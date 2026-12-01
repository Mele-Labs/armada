//! The pictures of what a feature looks like in the running app: a Job's `add_feature_picture`, his Not this feature, and
//! the bytes the gallery draws. `docs/concepts/feature-catalog.md`, *Pictures*. The librarian's takes are `picture_taking`.
//!
//! **The file is Fleet's**, copied under the support folder by project and feature, so a Job's scratch folder may go.

use std::path::Path;

use api::Refusal;
use ipc::{FeaturePicture, Instant, PictureBy};
use store::{picture_by, KeptPicture, Store, WriteError};

use crate::Library;

/// Under Fleet's support folder: `<project>/<feature id>/<picture id>.png`.
pub const DIR: &str = "feature-pictures";

/// The most a picture may weigh.
pub const MOST_BYTES: u64 = 20 * 1024 * 1024;

pub const UNKNOWN: &str = "fleet.picture_unknown";
pub const SOURCE: &str = "fleet.picture_source";
pub const UNREADABLE: &str = "fleet.picture_unreadable";

/// What every PNG begins with.
pub const PNG: &[u8; 8] = b"\x89PNG\r\n\x1a\n";

/// The width and height a PNG's header gives, or `None` for bytes that are no PNG.
pub fn png_size(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.len() < 24 || &bytes[..8] != PNG || &bytes[12..16] != b"IHDR" {
        return None;
    }
    let width = u32::from_be_bytes(bytes[16..20].try_into().ok()?);
    let height = u32::from_be_bytes(bytes[20..24].try_into().ok()?);
    (width > 0 && height > 0).then_some((width, height))
}

/// Where a picture's file is kept, under [`folder`].
pub fn file_of(project: &str, feature_id: &str, id: &str) -> String {
    format!("{}/{}/{id}.png", plain(project), plain(feature_id))
}

/// A name with anything that could leave its folder taken out.
pub fn plain(name: &str) -> String {
    name.chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') { c } else { '_' }).collect()
}

/// The standing pictures of `feature_id`, newest first.
pub fn standing(store: &Store, feature_id: &str) -> Result<Vec<KeptPicture>, WriteError> {
    Ok(store.feature_pictures(feature_id)?.into_iter().filter(|one| one.removed_at.is_none()).collect())
}

pub fn on_the_wire(kept: KeptPicture) -> FeaturePicture {
    let some = |text: String| Some(text).filter(|text| !text.is_empty());
    FeaturePicture {
        id: kept.id,
        url: some(kept.url),
        screen: some(kept.screen),
        commit: some(kept.at_commit),
        taken_at: Instant::carried(kept.taken_at),
        width: kept.width,
        height: kept.height,
        bytes: kept.bytes,
        by: if kept.taken_by == picture_by::LIBRARIAN { PictureBy::Librarian } else { PictureBy::Job },
        job: some(kept.job),
    }
}

/// Write `bytes` as the file `file` names under the pictures `folder`. **Blocking.**
pub fn write_file(folder: &Path, file: &str, bytes: &[u8]) -> std::io::Result<()> {
    let path = folder.join(file);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, bytes)
}

/// The bytes at `path`, where they are a PNG of at most [`MOST_BYTES`], with its size.
pub async fn read_png(path: &Path) -> Result<(Vec<u8>, (u32, u32)), String> {
    let meta = tokio::fs::metadata(path).await.map_err(|why| format!("{} cannot be read: {why}", path.display()))?;
    if meta.len() > MOST_BYTES {
        return Err(format!("{} is over 20 MB", path.display()));
    }
    let bytes = tokio::fs::read(path).await.map_err(|why| format!("{} cannot be read: {why}", path.display()))?;
    let size = png_size(&bytes).ok_or_else(|| format!("{} is not a PNG", path.display()))?;
    Ok((bytes, size))
}

impl Library {
    pub fn picture_unknown(&self, id: &str) -> Refusal {
        Refusal::NotFound(ipc::WireError::raised(UNKNOWN, format!("no picture `{id}`"), self.ctx.run_id()))
    }
}
