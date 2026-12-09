//! The icons the registry names, served to gpui by name.
//!
//! `packages/icons/icons/` names a glyph by its lucide name, and gpui-kit-assets ships the lucide
//! SVGs under `icons/<name>.svg`. This is the `AssetSource` the app registers, so `svg().path(..)`
//! and gpui-component's own icons read the same set, and [`icon_path`] turns a registry name into
//! the path to draw.

use std::borrow::Cow;

use gpui::{AssetSource, Result, SharedString};
use gpui_kit_assets::AllAssets;

/// The path an icon is drawn from, by the name the registry gives it: `bot` is `icons/bot.svg`.
pub fn icon_path(name: &str) -> SharedString {
    format!("icons/{name}.svg").into()
}

/// Armada's mark, as the title bar draws it (`packages/brand`'s `ArmadaMark`).
pub const MARK: &str = "brand/armada-mark.svg";

/// The whole lucide set, 1,830 glyphs, and Armada's mark. A path it has no file for is `None`
/// rather than an error, so one missing glyph is a gap in a row and not a failure in the log.
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path == MARK {
            return Ok(Some(Cow::Borrowed(include_bytes!("../../../packages/brand/svg/armada-mark.svg"))));
        }
        let illustration: &[u8] = match path {
            "voyages/recovery.webp" => include_bytes!("../design/fixtures/voyages/recovery.webp"),
            "voyages/viewer.webp" => include_bytes!("../design/fixtures/voyages/viewer.webp"),
            "voyages/pacing.webp" => include_bytes!("../design/fixtures/voyages/pacing.webp"),
            "voyages/tree.webp" => include_bytes!("../design/fixtures/voyages/tree.webp"),
            "voyages/mac.webp" => include_bytes!("../design/fixtures/voyages/mac.webp"),
            _ => return Ok(AllAssets.load(path).unwrap_or(None)),
        };
        Ok(Some(Cow::Borrowed(illustration)))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        AllAssets.list(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn has(name: &str) -> bool {
        Assets.load(&icon_path(name)).ok().flatten().is_some()
    }

    #[test]
    fn a_registry_name_is_a_path_the_set_serves() {
        assert_eq!(icon_path("bot"), "icons/bot.svg");
        assert!(has("bot"));
        assert!(has("clock"));
        assert!(!has("no-such-glyph"));
    }
}
