//! The small pieces every Customise part draws with: an icon from the registry, and a tooltip.

use gpui::{prelude::*, svg, AnyView, App, Hsla, SharedString, Svg, Window};
use gpui_component::tooltip::Tooltip;

use crate::assets::icon_path;
use crate::look::{token, Look};

/// The registry's icon `name`, at the icon size, in `colour`.
pub fn icon(look: &Look, name: &str, colour: Hsla) -> Svg {
    svg().path(icon_path(name)).flex_none().size(look.length(token::SPACE_4)).text_color(colour)
}

/// A tooltip saying `text`.
pub fn tip(text: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text = text.into();
    move |window, cx| Tooltip::new(text.clone()).build(window, cx)
}

/// Give an interactive surface a keyboard stop and visible focus and press feedback.
pub fn interactive(face: gpui::Stateful<gpui::Div>, look: &Look) -> gpui::Stateful<gpui::Div> {
    let ring = look.color(token::ACCENT);
    let width = look.length(token::BORDER_WIDTH);
    let pressed = look.color(token::ACCENT_MUTED);
    face.focusable().tab_stop(true)
        .focus_visible(move |style| style.border(width).border_color(ring))
        .active(move |style| style.bg(pressed))
}
