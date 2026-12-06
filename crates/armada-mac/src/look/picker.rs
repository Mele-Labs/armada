//! A part's own colour: a theme token by name, or a `#RRGGBB` he mixed in the custom picker. The picker moves in
//! hue, saturation and value, and its square and hue strip are the only gradients the app draws.

use gpui::{black, linear_color_stop, linear_gradient, transparent_black, transparent_white, white, Background, Hsla, Rgba};

use super::value::parse_color;
use super::{hsla_of, Look};

/// The hue strip's stops: red round to red again, a strip of two stop gradients laid side by side.
const HUES: [f32; 7] = [0., 1. / 6., 2. / 6., 3. / 6., 4. / 6., 5. / 6., 1.];

impl Look {
    /// What a part's colour field names: a token, with or without its `--`, or a `#RRGGBB` of his own. None where
    /// the field is empty or names neither.
    pub fn colour_of(&self, text: &str) -> Option<Hsla> {
        let text = text.trim();
        if text.is_empty() {
            return None;
        }
        if text.starts_with('#') {
            return parse_color(text).map(hsla_of);
        }
        self.color_named(text).ok()
    }
}

/// A colour as the picker holds it: hue, saturation and value, each from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hsv {
    pub h: f32,
    pub s: f32,
    pub v: f32,
}

impl Hsv {
    pub fn of(colour: Hsla) -> Hsv {
        let Rgba { r, g, b, .. } = Rgba::from(colour);
        let (max, min) = (r.max(g).max(b), r.min(g).min(b));
        let range = max - min;
        let h = if range <= f32::EPSILON {
            0.
        } else if max == r {
            ((g - b) / range).rem_euclid(6.) / 6.
        } else if max == g {
            ((b - r) / range + 2.) / 6.
        } else {
            ((r - g) / range + 4.) / 6.
        };
        let s = if max <= f32::EPSILON { 0. } else { range / max };
        Hsv { h, s, v: max }
    }

    pub fn rgba(self) -> Rgba {
        let h = self.h.clamp(0., 1.) * 6.;
        let (s, v) = (self.s.clamp(0., 1.), self.v.clamp(0., 1.));
        let chroma = v * s;
        let x = chroma * (1. - (h.rem_euclid(2.) - 1.).abs());
        let (r, g, b) = match h as u32 {
            0 => (chroma, x, 0.),
            1 => (x, chroma, 0.),
            2 => (0., chroma, x),
            3 => (0., x, chroma),
            4 => (x, 0., chroma),
            _ => (chroma, 0., x),
        };
        let m = v - chroma;
        Rgba { r: r + m, g: g + m, b: b + m, a: 1. }
    }

    pub fn to_hsla(self) -> Hsla {
        self.rgba().into()
    }

    /// The colour as a field keeps it: `#RRGGBB`.
    pub fn hex(self) -> String {
        let Rgba { r, g, b, .. } = self.rgba();
        let byte = |channel: f32| (channel.clamp(0., 1.) * 255.).round() as u8;
        format!("#{:02X}{:02X}{:02X}", byte(r), byte(g), byte(b))
    }

    /// The pure hue under the square, at full saturation and value.
    pub fn pure(self) -> Hsla {
        Hsv { h: self.h, s: 1., v: 1. }.to_hsla()
    }
}

/// `text` read as a colour he typed: `#RRGGBB`, `RRGGBB`, or a short `#RGB`.
pub fn hex_colour(text: &str) -> Option<Hsla> {
    let text = text.trim();
    let text = if text.starts_with('#') { text.to_string() } else { format!("#{text}") };
    parse_color(&text).map(hsla_of)
}

/// The square's two washes over its hue: white fading out to the right, black fading in to the bottom.
pub fn square_washes() -> [Background; 2] {
    [linear_gradient(90., linear_color_stop(white(), 0.), linear_color_stop(transparent_white(), 1.)), linear_gradient(180., linear_color_stop(transparent_black(), 0.), linear_color_stop(black(), 1.))]
}

/// The hue strip as six pieces, left to right.
pub fn hue_pieces() -> Vec<Background> {
    HUES.windows(2).map(|pair| linear_gradient(90., linear_color_stop(Hsv { h: pair[0], s: 1., v: 1. }.to_hsla(), 0.), linear_color_stop(Hsv { h: pair[1].min(0.9999), s: 1., v: 1. }.to_hsla(), 1.))).collect()
}
