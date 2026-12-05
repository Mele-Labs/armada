//! The design library a repository keeps in `.armada/catalogue/components.toml`: one `[[component]]` table for each,
//! its `name`, `kind`, `files`, `tokens`, `used_in` and `states`, as `ipc::ComponentEntry` reads. Written by the Job
//! whose proposal he approved, and changed like any file of the repository. `docs/concepts/design-library.md`.

use std::path::Path;

use ipc::ComponentEntry;
use serde::Deserialize;

#[derive(Deserialize)]
struct LibraryFile {
    #[serde(default)]
    component: Vec<ComponentEntry>,
}

/// The entries of the file at `file`: none where there is no file, and why where it does not read.
pub fn read(file: &Path) -> Result<Vec<ComponentEntry>, String> {
    match std::fs::read_to_string(file) {
        Ok(text) => entries_in(&text),
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(why) => Err(why.to_string()),
    }
}

pub fn entries_in(text: &str) -> Result<Vec<ComponentEntry>, String> {
    let file: LibraryFile = toml::from_str(text).map_err(|why| why.to_string().trim().to_string())?;
    Ok(file.component)
}
