//! Resolve the Chartroom review fixtures' local sheet into gpui styles.

use std::collections::BTreeMap;

use gpui::{px, rgb, rgba, FontWeight, Hsla, Pixels};

const CSS: &str = include_str!("../../design/fixtures/home/maritime-home.css");

#[derive(Clone)]
pub struct Tokens {
    values: BTreeMap<&'static str, &'static str>,
    colors: BTreeMap<&'static str, Hsla>,
}

impl Tokens {
    pub fn load() -> Self {
        let values = CSS.lines().filter_map(|line| {
            let (token, value) = line.trim().strip_prefix("--")?.split_once(':')?;
            Some((token, value.trim().strip_suffix(';')?))
        }).collect();
        Self { values, colors: BTreeMap::new() }
    }

    pub fn with_colors(mut self, colors: impl IntoIterator<Item = (&'static str, Hsla)>) -> Self {
        self.colors.extend(colors);
        self
    }

    pub fn color(&self, name: &str) -> Hsla {
        if let Some(color) = self.colors.get(name) {
            return *color;
        }
        self.values.get(name).and_then(|value| value.strip_prefix('#'))
            .and_then(|hex| {
                let value = u32::from_str_radix(hex, 16).ok()?;
                match hex.len() {
                    6 => Some(rgb(value).into()),
                    8 => Some(rgba(value).into()),
                    _ => None,
                }
            }).unwrap_or_default()
    }

    pub fn length(&self, name: &str) -> Pixels {
        self.values.get(name).and_then(|value| value.strip_suffix("px"))
            .and_then(|value| value.parse().ok()).map_or(Pixels::ZERO, px)
    }

    pub fn overlay_shadow(&self) -> Vec<gpui::BoxShadow> {
        let color = self.color("overlay-shadow-color");
        [
            ("overlay-shadow-offset", "overlay-shadow-blur", "overlay-shadow-spread"),
            ("overlay-contact-offset", "overlay-contact-blur", "overlay-contact-spread"),
        ].map(|(offset, blur, spread)| {
            gpui::BoxShadow::new(Pixels::ZERO, self.length(offset), color)
                .blur_radius(self.length(blur)).spread_radius(self.length(spread))
        }).into()
    }

    pub fn duration(&self, name: &str) -> std::time::Duration {
        let millis = self.values.get(name).and_then(|value| value.strip_suffix("ms"))
            .and_then(|value| value.parse().ok()).unwrap_or_default();
        std::time::Duration::from_millis(millis)
    }

    pub fn weight(&self, name: &str) -> FontWeight {
        self.values.get(name).and_then(|value| value.parse().ok())
            .map_or(FontWeight::NORMAL, FontWeight)
    }
}
