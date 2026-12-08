//! Resolve the Chartroom review fixtures' local sheet into gpui styles.

use std::collections::BTreeMap;

use gpui::{px, rgb, FontWeight, Hsla, Pixels};

const CSS: &str = include_str!("../../design/fixtures/home/maritime-home.css");

pub struct Tokens(BTreeMap<&'static str, &'static str>);

impl Tokens {
    pub fn load() -> Self {
        Self(CSS.lines().filter_map(|line| {
            let (token, value) = line.trim().strip_prefix("--")?.split_once(':')?;
            Some((token, value.trim().strip_suffix(';')?))
        }).collect())
    }

    pub fn color(&self, name: &str) -> Hsla {
        self.0.get(name).and_then(|value| value.strip_prefix('#'))
            .and_then(|value| u32::from_str_radix(value, 16).ok())
            .map_or(Hsla::default(), |color| rgb(color).into())
    }

    pub fn length(&self, name: &str) -> Pixels {
        self.0.get(name).and_then(|value| value.strip_suffix("px"))
            .and_then(|value| value.parse().ok()).map_or(Pixels::ZERO, px)
    }

    pub fn duration(&self, name: &str) -> std::time::Duration {
        let millis = self.0.get(name).and_then(|value| value.strip_suffix("ms"))
            .and_then(|value| value.parse().ok()).unwrap_or_default();
        std::time::Duration::from_millis(millis)
    }

    pub fn weight(&self, name: &str) -> FontWeight {
        self.0.get(name).and_then(|value| value.parse().ok())
            .map_or(FontWeight::NORMAL, FontWeight)
    }
}
