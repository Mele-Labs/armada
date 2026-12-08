//! Export: the layout in force, the person's values and his words, written as one TOML file in a mod's shape.
//! `[mod]` holds what a mod's `mod.toml` holds; `[layout]`, `[look]` and `[words]` hold what the support
//! folder's three files of those names hold.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::layout::Layout;
use super::tokens::Tokens;
use super::Setup;

/// The folder exports go in, beside the setup.
pub const EXPORTS: &str = "exports";

/// A mod's own fields, as `mod.toml` writes them.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
    pub name: String,
    pub kind: String,
    pub version: String,
    pub description: String,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct LayoutMod {
    #[serde(rename = "mod")]
    pub manifest: Manifest,
    pub layout: Layout,
    pub look: Tokens,
    pub words: BTreeMap<String, String>,
}

/// The mod `setup` makes of its layout in force.
pub fn of(setup: &Setup) -> LayoutMod {
    let layout = setup.layouts.current().clone();
    LayoutMod {
        manifest: Manifest {
            name: slug(&layout.name),
            kind: "layout".to_string(),
            version: "0.1.0".to_string(),
            description: format!("{} layout, exported from Customise", layout.name),
        },
        layout,
        look: setup.tokens.clone(),
        words: setup.words.clone(),
    }
}

/// Write the mod into `dir`'s exports folder, and say where.
pub fn write(dir: &Path, setup: &Setup) -> Result<PathBuf, String> {
    let made = of(setup);
    let folder = dir.join(EXPORTS);
    std::fs::create_dir_all(&folder).map_err(|why| why.to_string())?;
    let path = folder.join(format!("{}.toml", made.manifest.name));
    std::fs::write(&path, toml::to_string(&made).map_err(|why| why.to_string())?).map_err(|why| why.to_string())?;
    Ok(path)
}

/// A mod's name: lower case, words joined by dashes.
fn slug(name: &str) -> String {
    let words: Vec<String> = name.split(|ch: char| !ch.is_alphanumeric()).filter(|word| !word.is_empty()).map(str::to_lowercase).collect();
    if words.is_empty() {
        "layout".to_string()
    } else {
        words.join("-")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_export_holds_the_layout_in_force_the_values_and_the_words_and_reads_back() {
        let dir = std::env::temp_dir().join(format!("armada-mac-export-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut setup = Setup::shipped();
        setup.layouts.next();
        setup.tokens.everywhere.insert("--accent".into(), "#FFFFFF".into());
        setup.words.insert("bar.post".into(), "Send".into());
        let path = write(&dir, &setup).expect("the export is written");
        assert_eq!(path.file_name().and_then(|name| name.to_str()), Some("wide.toml"));
        let read: LayoutMod = toml::from_str(&std::fs::read_to_string(&path).expect("the export reads")).expect("a layout mod");
        assert_eq!(read, of(&setup));
        assert_eq!(read.manifest.kind, "layout");
        assert_eq!(read.layout.name, "Wide");
    }
}
