//! The mark a subagent carries wherever it shows: a small square tinted for its type, holding the type's registry
//! glyph, with the type's name in its tooltip. A type keeps one glyph and one tint everywhere; a type with no mark of
//! its own is the bot, untinted.

use gpui::{div, prelude::*, AnyElement, Role, SharedString};

use super::rows::{glyph, tip, Size};
use crate::labels::labelled;
use crate::look::{token, Look, Token};

/// A type's glyph and tint, by its name with any `armada:` prefix let go. `None` for the tint is the neutral one.
pub(super) fn mark_of(agent_type: &str) -> (&'static str, Option<Token>) {
    let name = agent_type.trim();
    let name = name.strip_prefix("armada:").unwrap_or(name);
    match name.to_ascii_lowercase().as_str() {
        "explorer" => ("search", Some(token::TOOL_LOOK)),
        "explore" | "plan" => ("map", Some(token::TOOL_LOOK)),
        "implementer" => ("hammer", Some(token::TOOL_CHANGE)),
        "mechanic" => ("wrench", Some(token::TOOL_CHANGE)),
        "test-runner" => ("terminal", Some(token::TOOL_RUN)),
        "test-writer" => ("flask-conical", Some(token::STATUS_HANDED_IN)),
        "docs-writer" => ("file-text", Some(token::STATUS_READY)),
        "ci-fixer" => ("shield-check", Some(token::STATUS_COMPLETED_SUCCESS)),
        "gpui-engineer" | "rust-engineer" | "bridge-engineer" | "protocol-engineer" => ("cpu", Some(token::ACCENT)),
        // The hue the thread's Agent row already takes.
        "general-purpose" => ("bot", Some(token::STATUS_AWAITING_REVIEW)),
        _ => ("bot", None),
    }
}

/// The type's name as its tooltip and label say it: without the `armada:` prefix.
fn name_of(agent_type: &str) -> &str {
    let name = agent_type.trim();
    name.strip_prefix("armada:").unwrap_or(name)
}

/// The mark of `agent_type`, 16 square: its tint at 15% under its glyph in the tint lightened, as a call's tile is.
pub(super) fn agent_mark(look: &Look, key: &str, agent_type: &str) -> AnyElement {
    let (icon, hue) = mark_of(agent_type);
    let (fill, ink) = match hue {
        Some(hue) => {
            let hue = look.color(hue);
            (hue.opacity(0.15), super::runs::lightened(hue))
        }
        None => (look.color(token::FG_MUTED).opacity(0.06), look.color(token::FG_MUTED)),
    };
    let name = name_of(agent_type).to_string();
    let mark = div()
        .id(SharedString::from(format!("{key}:agent-type")))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .size(look.length(token::SPACE_4))
        .rounded(look.length(token::RADIUS_SM))
        .bg(fill)
        .child(glyph(look, icon, Size::Small, ink))
        .tooltip(tip(name.clone()));
    labelled(mark, Role::Image, name).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_common_type_takes_its_glyph() {
        let glyphs: Vec<&str> = [
            "explorer", "implementer", "mechanic", "test-runner", "test-writer", "docs-writer", "ci-fixer", "gpui-engineer", "rust-engineer", "bridge-engineer",
            "protocol-engineer", "general-purpose", "Explore", "Plan",
        ]
        .iter()
        .map(|kind| mark_of(kind).0)
        .collect();
        assert_eq!(
            glyphs,
            ["search", "hammer", "wrench", "terminal", "flask-conical", "file-text", "shield-check", "cpu", "cpu", "cpu", "cpu", "bot", "map", "map"]
        );
    }

    #[test]
    fn the_armada_prefix_is_let_go_before_matching() {
        assert_eq!(mark_of("armada:explorer"), mark_of("explorer"));
        assert_eq!(mark_of("armada:ci-fixer"), ("shield-check", Some(token::STATUS_COMPLETED_SUCCESS)));
        assert_eq!(name_of("armada:mechanic"), "mechanic");
    }

    #[test]
    fn an_unknown_type_is_the_bot_untinted() {
        assert_eq!(mark_of("fixture-author"), ("bot", None));
        assert_eq!(mark_of(""), ("bot", None));
    }

    #[test]
    fn every_type_keeps_one_tint() {
        assert_eq!(mark_of("implementer").1, mark_of("armada:implementer").1);
        assert_ne!(mark_of("explorer").1, mark_of("implementer").1);
        assert!(mark_of("general-purpose").1.is_some(), "a known type is tinted");
    }

    #[test]
    fn every_glyph_is_one_the_app_ships() {
        use gpui::AssetSource as _;
        for kind in ["explorer", "Explore", "implementer", "mechanic", "test-runner", "test-writer", "docs-writer", "ci-fixer", "gpui-engineer", "general-purpose", "unknown"] {
            let path = crate::assets::icon_path(mark_of(kind).0);
            assert!(crate::assets::Assets.load(&path).ok().flatten().is_some(), "{path} ships");
        }
    }
}
