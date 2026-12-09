//! Resolve the Home review fixture's local sheet into gpui styles.

use std::collections::BTreeMap;

use gpui::{px, rgb, FontWeight, Hsla, Pixels};

const CSS: &str = include_str!("../../design/fixtures/home/maritime-home.css");

pub(super) struct Tokens(BTreeMap<&'static str, &'static str>);

impl Tokens {
    pub(super) fn load() -> Self {
        Self(CSS.lines().filter_map(|line| {
            let (token, value) = line.trim().strip_prefix("--")?.split_once(':')?;
            Some((token, value.trim().strip_suffix(';')?))
        }).collect())
    }

    pub(super) fn color(&self, name: &str) -> Hsla {
        self.0.get(name).and_then(|value| value.strip_prefix('#'))
            .and_then(|value| u32::from_str_radix(value, 16).ok())
            .map_or(Hsla::default(), |color| rgb(color).into())
    }

    pub(super) fn length(&self, name: &str) -> Pixels {
        self.0.get(name).and_then(|value| value.strip_suffix("px"))
            .and_then(|value| value.parse().ok()).map_or(Pixels::ZERO, px)
    }

    pub(super) fn weight(&self, name: &str) -> FontWeight {
        self.0.get(name).and_then(|value| value.parse().ok())
            .map_or(FontWeight::NORMAL, FontWeight)
    }
}
