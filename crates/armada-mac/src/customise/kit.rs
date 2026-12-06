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
