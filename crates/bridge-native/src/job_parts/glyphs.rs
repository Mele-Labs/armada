//! The thread's small parts that every screen draws alike: the mono face, a registry glyph at the thread's sizes, and a
//! tooltip's words.

use gpui::{prelude::*, svg, Hsla, SharedString, Window};

use crate::assets::icon_path;
use crate::look::{token, Look};

pub(crate) fn mono(look: &Look) -> SharedString {
    look.font_stack(token::FONT_MONO).into_iter().next().unwrap_or_default()
}

/// The glyph sizes the thread draws at.
#[derive(Clone, Copy)]
pub(crate) enum Size {
    /// 12 px.
    Small,
    /// 14 px.
    Large,
    /// 16 px.
    Mark,
}

impl Size {
    pub(crate) fn of(self, look: &Look) -> gpui::Pixels {
        match self {
            Size::Small => look.length(token::SPACE_3),
            Size::Large => look.length(token::SPACE_4) - look.length(token::BORDER_WIDTH) * 2.,
            Size::Mark => look.length(token::SPACE_4),
        }
    }
}

pub(crate) fn glyph(look: &Look, name: &'static str, size: Size, ink: Hsla) -> gpui::Svg {
    svg().path(icon_path(name)).flex_none().size(size.of(look)).text_color(ink)
}

pub(crate) fn tip(said: impl Into<SharedString>) -> impl Fn(&mut Window, &mut gpui::App) -> gpui::AnyView {
    let said: SharedString = said.into();
    move |window, cx| gpui_component::tooltip::Tooltip::new(said.clone()).build(window, cx)
}
