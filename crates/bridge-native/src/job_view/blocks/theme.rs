//! The theme a block document wears: the app's own, or the app's with the document's keys laid over it.
//!
//! | Key | Drawn as |
//! |---|---|
//! | `mode` | Armada's dark or light theme; `app` and `system` keep the theme he reads in |
//! | `neutrals` | The catalogue theme of that name, where this build has one |
//! | `accent` | `--accent` and its hover, so links, the chart's first series and picks take it |
//! | `density` | The gaps between blocks and before a section |
//! | `radius` | The corners of cards, callouts and takes |
//! | `dividers` | Hairlines between top-level blocks, or none |
//! | `display`, `body` | Mono where asked; serif has no token, so it reads as the sans |

use std::collections::BTreeMap;

use gpui::{px, Pixels, SharedString};
use ipc::blocks::{Density, Dividers, DocumentTheme, Family, Radius, ThemeMode, Tone};

use crate::look::{token, Look, Token};

/// The look a document is drawn in, worked out once per theme it is read in.
pub(crate) struct Shape {
    pub look: Look,
    density: Density,
    radius: Option<Radius>,
    pub dividers: bool,
    display: Option<Family>,
    body: Option<Family>,
}

impl Shape {
    /// The document's keys over `app`, the theme he reads in.
    pub(crate) fn of(theme: &DocumentTheme, app: &Look) -> Shape {
        let Some(keys) = theme.keys() else {
            return Shape { look: app.clone(), density: Density::Regular, radius: None, dividers: false, display: None, body: None };
        };
        let base = match (&keys.neutrals, keys.mode) {
            (Some(name), _) => Look::catalogue(&format!("catalogue:{name}")).unwrap_or_else(|| app.clone()),
            (None, Some(ThemeMode::Dark)) => Look::dark(),
            (None, Some(ThemeMode::Light)) => Look::light(),
            (None, _) => app.clone(),
        };
        let look = match keys.accent.as_deref().filter(|hex| is_hex(hex)) {
            Some(hex) => {
                let layer: BTreeMap<String, String> = [("--accent", hex), ("--accent-hover", hex), ("--chart-1", hex)].into_iter().map(|(name, value)| (name.to_string(), value.to_string())).collect();
                base.laid_over(layer)
            }
            None => base,
        };
        Shape {
            look,
            density: keys.density.unwrap_or(Density::Regular),
            radius: keys.radius,
            dividers: keys.dividers == Some(Dividers::Hairline),
            display: keys.display,
            body: keys.body,
        }
    }

    /// The gap between one block and the next.
    pub(crate) fn gap(&self) -> Pixels {
        self.look.length(match self.density {
            Density::Airy => token::SPACE_6,
            Density::Regular => token::SPACE_4,
            Density::Compact => token::SPACE_3,
        })
    }

    /// The room above a section's heading.
    pub(crate) fn section(&self) -> Pixels {
        match self.density {
            Density::Airy => self.look.length(token::SPACE_12) + self.look.length(token::SPACE_6),
            Density::Regular => self.look.length(token::SPACE_12),
            Density::Compact => self.look.length(token::SPACE_8),
        }
    }

    /// A gap a layout block names, in the document's density.
    pub(crate) fn named_gap(&self, gap: Option<ipc::blocks::Gap>) -> Pixels {
        match gap {
            Some(ipc::blocks::Gap::Sm) => self.look.length(token::SPACE_2),
            Some(ipc::blocks::Gap::Lg) => self.look.length(token::SPACE_6),
            Some(ipc::blocks::Gap::Md) | None => self.look.length(token::SPACE_4),
        }
    }

    /// The corners of a card, a callout or a take: the theme's large corner unless the document names another.
    pub(crate) fn corner(&self) -> Pixels {
        match self.radius {
            Some(Radius::None) => px(0.),
            Some(Radius::Sm) => self.look.length(token::RADIUS_SM),
            Some(Radius::Md) => self.look.length(token::RADIUS_MD),
            Some(Radius::Lg) | None => self.look.length(token::RADIUS_LG),
        }
    }

    /// The family headings are set in, where the document names mono.
    pub(crate) fn display_font(&self) -> Option<SharedString> {
        self.font(self.display)
    }

    /// The family words are set in, where the document names mono.
    pub(crate) fn body_font(&self) -> Option<SharedString> {
        self.font(self.body)
    }

    fn font(&self, family: Option<Family>) -> Option<SharedString> {
        (family == Some(Family::Mono)).then(|| super::super::rows::mono(&self.look))
    }
}

fn is_hex(value: &str) -> bool {
    value.len() == 7 && value.starts_with('#') && value[1..].chars().all(|c| c.is_ascii_hexdigit())
}

/// The hue a tone is drawn in.
pub(crate) fn hue(tone: Tone) -> Token {
    match tone {
        Tone::Neutral => token::FG_MUTED,
        Tone::Accent => token::ACCENT,
        Tone::Info => token::STATUS_RUNNING,
        Tone::Success => token::STATUS_COMPLETED_SUCCESS,
        Tone::Caution => token::STATUS_AWAITING_REVIEW,
        Tone::Danger => token::STATUS_COMPLETED_FAILED,
    }
}
