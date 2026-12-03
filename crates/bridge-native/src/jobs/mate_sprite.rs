//! The first mate as a small pixel figure, in its cap and striped shirt, pointing to its right: it stands in the margin beside
//! the answer it picked. Drawn as quads, one per pixel, so it stays crisp at any scale. Approved 3 Dec 2026.

use gpui::{canvas, div, hsla, point, prelude::*, size, Bounds, Hsla, Pixels};

/// Each row of the figure, left to right: `H` cap and shirt, `W` white, `A` the cap's badge, `S` skin, `E` eyes, `M` mouth.
const GRID: [&str; 11] = [
    "..HHHH......",
    ".HHHHHH.....",
    "WWWWAWWW....",
    ".SSSSSS.....",
    ".SSSESE.....",
    ".SSSSSS.....",
    ".SSSMMS.....",
    "..SSSS......",
    ".HHHHHHHHSSS",
    "HWWWWWWH....",
    "HHHHHHHH....",
];

const WIDE: f32 = 12.;
const TALL: f32 = 11.;

fn rgb(hex: u32) -> Hsla {
    gpui::rgb(hex).into()
}

/// The ink of one pixel, the cap and shirt in the first mate's own colour.
fn ink(cell: char, own: Hsla) -> Option<Hsla> {
    match cell {
        'H' => Some(own),
        'W' => Some(rgb(0xE4E9EF)),
        'A' => Some(rgb(0xE5A93D)),
        'S' => Some(rgb(0xF2C9A0)),
        'E' => Some(rgb(0x0F1419)),
        'M' => Some(rgb(0xC77D5A)),
        _ => None,
    }
}

/// The figure, `each` points to a pixel, in `own`'s colour.
pub(crate) fn figure(each: Pixels, own: Hsla) -> impl IntoElement {
    let clear = hsla(0., 0., 0., 0.);
    div().flex_none().w(each * WIDE).h(each * TALL).child(
        canvas(
            |_, _, _| {},
            move |bounds: Bounds<Pixels>, _, window, _| {
                for (y, row) in GRID.iter().enumerate() {
                    for (x, cell) in row.chars().enumerate() {
                        let Some(colour) = ink(cell, own) else { continue };
                        let at = point(bounds.origin.x + each * x as f32, bounds.origin.y + each * y as f32);
                        window.paint_quad(gpui::fill(Bounds { origin: at, size: size(each, each) }, colour).border_color(clear));
                    }
                }
            },
        )
        .size_full(),
    )
}

/// The figure's width at `each` points to a pixel, for the margin it stands in.
pub(crate) fn width(each: Pixels) -> Pixels {
    each * WIDE
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::px;

    #[test]
    fn every_row_is_as_wide_as_the_figure_and_names_only_known_inks() {
        for row in GRID {
            assert_eq!(row.chars().count() as f32, WIDE, "{row}");
            assert!(row.chars().all(|cell| cell == '.' || ink(cell, rgb(0x8E95FF)).is_some()), "{row}");
        }
        assert_eq!(GRID.len() as f32, TALL);
        assert_eq!(width(px(1.5)), px(18.));
    }
}
