//! The mark a subagent carries wherever it shows: a small square tinted for its type, holding the type's registry
//! glyph, with the type's name in its tooltip. A type keeps one glyph and one tint everywhere; a type with no mark of
//! its own is the bot in a speech bubble, untinted. Every glyph here carries a usage entry in `packages/icons`.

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
        "explore" => ("telescope", Some(token::TOOL_LOOK)),
        "plan" => ("clipboard-list", Some(token::TOOL_LOOK)),
        "implementer" => ("code-xml", Some(token::TOOL_CHANGE)),
        "mechanic" => ("bolt", Some(token::TOOL_CHANGE)),
        "test-runner" => ("bug-play", Some(token::TOOL_RUN)),
        "test-writer" => ("test-tube-diagonal", Some(token::STATUS_HANDED_IN)),
        "docs-writer" => ("notebook-pen", Some(token::STATUS_READY)),
        "ci-fixer" => ("stethoscope", Some(token::STATUS_COMPLETED_SUCCESS)),
        "gpui-engineer" | "rust-engineer" | "bridge-engineer" | "protocol-engineer" => ("hard-hat", Some(token::ACCENT)),
        // The hue the thread's Agent row already takes.
        "general-purpose" => ("bot-message-square", Some(token::STATUS_AWAITING_REVIEW)),
        _ => ("bot-message-square", None),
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
            [
                "search", "code-xml", "bolt", "bug-play", "test-tube-diagonal", "notebook-pen", "stethoscope", "hard-hat", "hard-hat", "hard-hat", "hard-hat",
                "bot-message-square", "telescope", "clipboard-list"
            ]
        );
    }

    #[test]
    fn the_armada_prefix_is_let_go_before_matching() {
        assert_eq!(mark_of("armada:explorer"), mark_of("explorer"));
        assert_eq!(mark_of("armada:ci-fixer"), ("stethoscope", Some(token::STATUS_COMPLETED_SUCCESS)));
        assert_eq!(name_of("armada:mechanic"), "mechanic");
    }

    #[test]
    fn an_unknown_type_is_the_bot_untinted() {
        assert_eq!(mark_of("fixture-author"), ("bot-message-square", None));
        assert_eq!(mark_of(""), ("bot-message-square", None));
    }

    #[test]
    fn every_type_keeps_one_tint() {
        assert_eq!(mark_of("implementer").1, mark_of("armada:implementer").1);
        assert_ne!(mark_of("explorer").1, mark_of("implementer").1);
        assert!(mark_of("general-purpose").1.is_some(), "a known type is tinted");
    }

    #[test]
    fn every_glyph_is_registered_for_a_subagent_mark() {
        let registry = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/icons/icons");
        for kind in ["explorer", "Explore", "Plan", "implementer", "mechanic", "test-runner", "test-writer", "docs-writer", "ci-fixer", "gpui-engineer", "general-purpose"] {
            let glyph = mark_of(kind).0;
            let entry = std::fs::read_to_string(registry.join(format!("{glyph}.toml"))).unwrap_or_default();
            assert!(entry.contains("The mark of a subagent of type"), "{glyph} has a subagent usage in the registry");
        }
    }

    #[test]
    fn every_glyph_is_one_the_app_ships() {
        use gpui::AssetSource as _;
        for kind in ["explorer", "Explore", "Plan", "implementer", "mechanic", "test-runner", "test-writer", "docs-writer", "ci-fixer", "gpui-engineer", "general-purpose", "unknown"] {
            let path = crate::assets::icon_path(mark_of(kind).0);
            assert!(crate::assets::Assets.load(&path).ok().flatten().is_some(), "{path} ships");
        }
    }
}
