//! The thread's small parts that every screen draws alike: the mono face, a registry glyph at the thread's sizes, and a
//! tooltip's words.

use gpui::{div, prelude::*, svg, Hsla, SharedString, Window};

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

/// A tooltip that says more than a name: a glyph and a title, what a press does under them, and what follows it.
pub(crate) struct RichTip {
    pub icon: &'static str,
    pub title: SharedString,
    pub does: SharedString,
    pub then: Option<SharedString>,
    pub hue: Option<crate::look::Token>,
}

impl RichTip {
    pub(crate) fn new(icon: &'static str, title: impl Into<SharedString>, does: impl Into<SharedString>) -> Self {
        Self { icon, title: title.into(), does: does.into(), then: None, hue: None }
    }

    pub(crate) fn then(mut self, then: impl Into<SharedString>) -> Self {
        self.then = Some(then.into());
        self
    }

    /// The glyph's own hue, where the thing it names has one.
    pub(crate) fn hue(mut self, hue: crate::look::Token) -> Self {
        self.hue = Some(hue);
        self
    }

    pub(crate) fn build(self) -> impl Fn(&mut Window, &mut gpui::App) -> gpui::AnyView + 'static {
        use crate::look::ActiveLook;
        move |window, cx| {
            let (look, tip, hue) = (cx.look().clone(), self.clone_words(), self.hue);
            gpui_component::tooltip::Tooltip::element(move |_, _| {
                let (icon, title, does, then) = tip.clone();
                let muted = look.color(token::FG_MUTED);
                div()
                    .flex()
                    .flex_col()
                    .gap(look.length(token::SPACE_1))
                    .max_w(look.length(token::SPACE_4) * 16.)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(look.length(token::SPACE_2))
                            .child(glyph(&look, icon, Size::Small, look.color(hue.unwrap_or(token::FG_DEFAULT))))
                            .child(div().font_weight(gpui::FontWeight::SEMIBOLD).child(title)),
                    )
                    .child(div().text_color(muted).child(does))
                    .children(then.map(|then| div().flex().items_start().gap(look.length(token::SPACE_2)).text_color(muted).child(glyph(&look, "corner-down-right", Size::Small, muted)).child(div().child(then))))
            })
            .build(window, cx)
        }
    }

    fn clone_words(&self) -> (&'static str, SharedString, SharedString, Option<SharedString>) {
        (self.icon, self.title.clone(), self.does.clone(), self.then.clone())
    }
}
