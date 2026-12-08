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

/// The same lower-left update entry is used before and after project setup.
pub fn update_rail_entry(look: &Tokens, available: bool, button: impl IntoElement) -> Div {
    div().w_full().child(button).when(available, |entry| entry
        .bg(look.color("primary-container").opacity(0.6)).text_color(look.color("on-primary-container"))
        .border(look.length("hairline")).border_color(look.color("primary").opacity(0.6))
        .rounded(look.length("item-radius")))
}

pub fn update_rail_content(look: &Tokens, title: &'static str, detail: &'static str, chevron: bool) -> Div {
    let glyph = |path| gpui::svg().path(path).size(look.length("page-glyph-size"))
        .text_color(look.color("primary")).flex_shrink_0();
    div().w_full().flex().items_start().gap(look.length("item-radius")).p(look.length("item-radius"))
        .child(glyph("icons/refresh-cw.svg"))
        .child(div().flex_1().min_w_0().flex().flex_col()
            .text_size(look.length("label-text")).line_height(look.length("setup-label-line"))
            .child(div().font_weight(look.weight("title-weight")).text_color(look.color("on-primary-container")).child(title))
            .child(div().text_color(look.color("on-surface-variant")).child(detail)))
        .when(chevron, |row| row.child(glyph("icons/chevron-right.svg")))
}

pub fn check_indicator(look: &Tokens, checked: bool) -> Div {
    div().size(look.length("setup-check-size")).flex_shrink_0().flex().items_center().justify_center()
        .rounded(look.length("pill-radius")).border(look.length("hairline"))
        .border_color(look.color(if checked { "primary" } else { "outline-variant" }))
        .when(checked, |mark| mark.bg(look.color("primary")).child(
            gpui::svg().path("icons/check.svg").size(look.length("setup-check-glyph"))
                .text_color(look.color("on-surface")),
        ))
}

pub fn ready_update_card(
    look: &Tokens, narrow: bool, title: &'static str, detail: &'static str,
    update: impl IntoElement, details: impl IntoElement,
) -> Div {
    update_rail_entry(look, true, div().flex().flex_col()
        .child(update_rail_content(look, title, detail, false))
        .child(div().flex().gap(look.length("nav-row-vertical")).px(look.length("item-radius"))
            .when(narrow, |row| row.flex_col())
            .pb(look.length("item-radius"))
            .child(div().flex_1().min_w_0().child(update))
            .child(div().flex_1().min_w_0().child(details))))
}


pub fn inspector_toolbar(look: &Tokens) -> Div {
    div().flex().flex_wrap().items_center().gap(look.length("caption-gap")).p(look.length("nav-row-vertical"))
        .bg(look.color("surface-container-high")).border(look.length("hairline"))
        .border_color(look.color("inspector-outline")).rounded(look.length("item-radius"))
}
