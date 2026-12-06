//! One picture for the notes taken on one window: it carries every one's ring, numbered, and is sent
//! once, where a picture for each note is five near-identical ones that a Job reads again every turn.

use std::sync::Arc;

use gpui::{Bounds, Pixels};
use image::RgbaImage;

use crate::capture::ringed_all;

/// A note's spot: the window as it was when the note was held, its pixels per point, the ring and the
/// number burned beside it.
pub struct Spot {
    pub picture: Arc<RgbaImage>,
    pub scale: f32,
    pub ring: Bounds<Pixels>,
    pub number: usize,
}

/// Each spot's picture as base64 PNG, in the spots' order. Spots `same` calls one window (by place in `spots`), of
/// one size and scale, share one picture: the first of them with every one's ring on it.
pub fn together(spots: &[Spot], same: impl Fn(usize, usize) -> bool, ink: [u8; 4], on_ink: [u8; 4]) -> Vec<Option<String>> {
    let mut windows: Vec<Vec<usize>> = Vec::new();
    for (at, spot) in spots.iter().enumerate() {
        let fits = |first: usize| {
            let first_spot = &spots[first];
            first_spot.scale == spot.scale
                && (first_spot.picture.width(), first_spot.picture.height()) == (spot.picture.width(), spot.picture.height())
                && same(first, at)
        };
        match windows.iter_mut().find(|window| fits(window[0])) {
            Some(window) => window.push(at),
            None => windows.push(vec![at]),
        }
    }
    let mut pictures = vec![None; spots.len()];
    for window in windows {
        let first = &spots[window[0]];
        let rings: Vec<_> = window.iter().map(|at| (spots[*at].ring, spots[*at].number)).collect();
        let png = ringed_all(&first.picture, &rings, first.scale, ink, on_ink);
        for at in window {
            pictures[at] = png.clone();
        }
    }
    pictures
}

/// Whether two pictures are the one screen to the eye, as the look check judges it: a toast or a held-note
/// badge does not make another screen, a scrolled or changed page does.
pub fn alike(a: &Spot, b: &Spot) -> bool {
    Arc::ptr_eq(&a.picture, &b.picture) || !crate::shot_check::compare::score(&a.picture, &b.picture).drifted()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{point, px, size};
    use image::Rgba;

    const INK: [u8; 4] = [255, 0, 0, 255];

    fn spot(picture: &Arc<RgbaImage>, at: f32, number: usize) -> Spot {
        Spot { picture: picture.clone(), scale: 1., ring: Bounds { origin: point(px(at), px(40.)), size: size(px(20.), px(20.)) }, number }
    }

    fn read(png: &str) -> RgbaImage {
        use base64::Engine as _;
        let bytes = base64::engine::general_purpose::STANDARD.decode(png).expect("base64");
        image::load_from_memory(&bytes).expect("a PNG").to_rgba8()
    }

    #[test]
    fn notes_on_one_window_share_one_picture_with_every_ring_on_it() {
        let window = Arc::new(RgbaImage::new(200, 100));
        let other = Arc::new(RgbaImage::from_pixel(200, 100, Rgba([0, 0, 255, 255])));
        let spots = [spot(&window, 10., 1), spot(&window, 100., 2), spot(&other, 150., 3)];
        let pictures = together(&spots, |a, b| alike(&spots[a], &spots[b]), INK, [255; 4]);
        assert_eq!(pictures[0], pictures[1], "one picture for one window");
        assert_ne!(pictures[1], pictures[2], "another window keeps its own");
        let shared = read(pictures[0].as_ref().expect("a picture"));
        assert_eq!(shared.get_pixel(10, 50).0, INK, "ring 1's left edge");
        assert_eq!(shared.get_pixel(100, 50).0, INK, "ring 2's left edge");
        let alone = read(pictures[2].as_ref().expect("a picture"));
        assert_eq!(alone.get_pixel(10, 50).0, [0, 0, 255, 255], "the other window carries only its own ring");
        assert_eq!(alone.get_pixel(150, 50).0, INK);
    }

    #[test]
    fn pictures_of_another_size_or_scale_are_never_shared_whatever_same_says() {
        let small = Arc::new(RgbaImage::new(200, 100));
        let large = Arc::new(RgbaImage::new(300, 100));
        let pictures = together(&[spot(&small, 10., 1), spot(&large, 10., 2)], |_, _| true, INK, [255; 4]);
        assert_ne!(pictures[0], pictures[1]);
    }
}
