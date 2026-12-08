//! Chartroom surfaces shared by the native fixtures.

use gpui::{div, prelude::*, Div, Hsla};

use crate::tokens::Tokens;

pub fn card(look: &Tokens, fill: Hsla) -> Div {
    div().flex().flex_col().gap(look.length("panel-gap")).p(look.length("card-padding"))
        .bg(fill).border(look.length("hairline")).border_color(look.color("outline-variant"))
        .rounded(look.length("panel-radius"))
}

pub fn list_row(look: &Tokens) -> Div {
    div().flex().items_center().gap(look.length("item-gap")).p(look.length("item-gap"))
        .bg(look.color("surface-container-low")).rounded(look.length("item-radius"))
}

/// A rounded frame for edge-to-edge media over a solid, opaque background.
/// GPUI's overflow clip is rectangular, so paint the corner cutouts and
/// outline above the content. The canvas does not handle input.
pub fn rounded_media_frame(look: &Tokens, backdrop: Hsla, content: Div) -> Div {
    use gpui::{canvas, point, quad, transparent_black, BorderStyle, PathBuilder};

    let radius = look.length("panel-radius");
    let outline = look.color("outline-variant");
    let edge = look.length("hairline");
    div().relative().overflow_hidden().child(content).child(
        canvas(|_, _, _| (), move |bounds, _, window, _| {
            let radius = radius.min(bounds.size.width / 2.).min(bounds.size.height / 2.);
            let control = radius * (1. - 0.552_284_8);
            for (corner, x, y) in [
                (bounds.origin, 1., 1.),
                (bounds.top_right(), -1., 1.),
                (bounds.bottom_left(), 1., -1.),
                (bounds.bottom_right(), -1., -1.),
            ] {
                let inward = |dx, dy| corner + point(dx * x, dy * y);
                let mut cutout = PathBuilder::fill();
                cutout.move_to(corner);
                cutout.line_to(inward(radius, gpui::Pixels::ZERO));
                cutout.cubic_bezier_to(
                    inward(gpui::Pixels::ZERO, radius),
                    inward(control, gpui::Pixels::ZERO),
                    inward(gpui::Pixels::ZERO, control),
                );
                cutout.close();
                if let Ok(path) = cutout.build() {
                    window.paint_path(path, backdrop);
                }
            }
            window.paint_quad(quad(bounds, radius, transparent_black(), edge, outline, BorderStyle::Solid));
        }).absolute().inset_0(),
    )
}
