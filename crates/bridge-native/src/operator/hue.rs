//! Whose Operator a thing is, drawn: the accent its project's Operator was given, else Bridge's own Operator hue, mixed into the
//! tints the Operator tokens mix, and the round mark and name that say it at a glance. Fleet names the accent as `#rrggbb` on
//! `OperatorTag` and `OperatorSettings`; a value that does not read is Bridge's own.

use gpui::{div, prelude::*, Div, Hsla, Pixels, Rgba, Role, SharedString};

use crate::labels::labelled;
use crate::look::{token, Look};
use crate::titlebar::parts::{glyph, tip};

/// One Operator's hue and the tints of it a card, a chip and a hairline take.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Hue {
    pub ink: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub edge: Hsla,
}

impl Hue {
    /// The hue of `accent`, else Bridge's own.
    pub(crate) fn of(look: &Look, accent: Option<&str>) -> Hue {
        match accent.and_then(colour_of) {
            Some(ink) => Hue {
                ink,
                muted: ink.opacity(look.color(token::OPERATOR_MUTED).a),
                faint: ink.opacity(look.color(token::OPERATOR_FAINT).a),
                edge: ink.opacity(look.color(token::OPERATOR_EDGE).a),
            },
            None => Hue::own(look),
        }
    }

    /// Bridge's own Operator hue.
    pub(crate) fn own(look: &Look) -> Hue {
        Hue { ink: look.color(token::OPERATOR), muted: look.color(token::OPERATOR_MUTED), faint: look.color(token::OPERATOR_FAINT), edge: look.color(token::OPERATOR_EDGE) }
    }
}

fn colour_of(hex: &str) -> Option<Hsla> {
    let reads = hex.len() == 7 && hex.starts_with('#') && hex[1..].chars().all(|c| c.is_ascii_hexdigit());
    reads.then(|| Rgba::try_from(hex).ok()).flatten().map(Hsla::from)
}

/// Whose Operator: its name, the project it is for as he reads it, and its hue.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Who {
    pub name: SharedString,
    pub project: SharedString,
    pub hue: Hue,
}

impl Who {
    /// A tag as Fleet carries it, with the project's name where the page knows it.
    pub(crate) fn of_tag(tag: &ipc::OperatorTag, project_name: Option<&str>, look: &Look) -> Who {
        Who { name: tag.name.clone().into(), project: project_name.unwrap_or(&tag.project).to_string().into(), hue: Hue::of(look, tag.accent.as_deref()) }
    }

    /// One project's Operator as its settings have it.
    pub(crate) fn of_settings(one: &ipc::ProjectOperatorSettings, look: &Look) -> Who {
        Who { name: one.settings.name.clone().into(), project: one.project_name.clone().into(), hue: Hue::of(look, one.settings.accent.as_deref()) }
    }

    /// What its mark's tooltip says.
    pub(crate) fn said(&self) -> String {
        format!("{}, the Operator of {}", self.name, self.project)
    }

    /// The round mark: the bot glyph on a tint of its hue, `size` across, its name and project in the tooltip.
    pub(crate) fn mark(&self, id: impl Into<SharedString>, size: Pixels) -> gpui::Stateful<Div> {
        div()
            .id(id.into())
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .size(size)
            .rounded_full()
            .bg(self.hue.muted)
            .tooltip(tip(self.said()))
            .child(glyph("bot", size * 0.62, self.hue.ink))
    }

    /// The mark and the name beside it in the hue, as a feed line, a toast and a reply in the talk say whose they are.
    pub(crate) fn signed(&self, id: &str, look: &Look) -> crate::labels::Labelled {
        let line = div()
            .id(SharedString::from(format!("signed:{id}")))
            .flex_none()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_1) * 1.5)
            .child(self.mark(format!("signed-mark:{id}"), look.length(token::SPACE_4) + look.length(token::SPACE_1)))
            .child(div().text_size(look.length(token::TEXT_XS)).font_weight(gpui::FontWeight(look.number(token::WEIGHT_HEADING))).text_color(self.hue.ink).child(self.name.clone()));
        labelled(line, Role::Group, format!("Operator {}", self.name))
    }
}
