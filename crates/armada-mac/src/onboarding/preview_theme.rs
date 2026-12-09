//! Translate the existing theme catalogue into Chartroom surface and text roles.

use super::*;
use crate::look::Look;
use gpui::{Hsla, Rgba};
use gpui_component::Theme;

fn blend(background: Hsla, foreground: Hsla, share: f32) -> Hsla {
    let background: Rgba = background.into();
    let foreground: Rgba = foreground.into();
    let channel = |base: f32, tint: f32| base + (tint - base) * share;
    Rgba {
        r: channel(background.r, foreground.r),
        g: channel(background.g, foreground.g),
        b: channel(background.b, foreground.b),
        a: 1.,
    }.into()
}

fn luminance(color: Hsla) -> f32 {
    let Rgba { r, g, b, .. } = color.into();
    let linear = |c: f32| if c < 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
    0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
}

fn contrast(a: Hsla, b: Hsla) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

pub(super) fn project(id: &str) -> Option<tokens::Tokens> {
    let classic = Look::catalogue(id)?;
    let tokens = tokens::Tokens::load();
    let dark = tokens.color("contrast-dark");
    let light = tokens.color("contrast-light");
    let readable = |text, surface| {
        if contrast(text, surface) >= 4.5 { text }
        else if contrast(dark, surface) >= contrast(light, surface) { dark }
        else { light }
    };
    let read = |name| classic.color_named(name).ok();
    let base = read("bg-base")?;
    let panel = read("bg-raised")?;
    let high = read("bg-overlay")?;
    let highest = read("bg-hover")?;
    let ink = read("fg-default")?;
    let muted = read("fg-muted")?;
    let outline = read("border-default")?;
    let accent = read("accent")?;
    let hover = read("accent-hover")?;
    let dim = blend(base, ink, 0.04);
    let low = blend(base, panel, 0.5);
    // Find text that works over all normal surfaces used by inherited text.
    let shared_text = |preferred| {
        [preferred, ink, dark, light].into_iter()
            .find(|color| [base, panel, high, highest, dim, low].into_iter().all(|fill| contrast(*color, fill) >= 4.5))
    };
    let fg = shared_text(ink)?;
    let quiet = shared_text(muted)?;
    let status = |name| read(name).map(|color| if contrast(color, panel) >= 4.5 { color } else { blend(color, fg, 0.7) })
        .and_then(shared_text);
    let secondary = status("status-running")?;
    let success = status("status-completed-success")?;
    let error = status("status-completed-failed")?;
    let warning = status("status-awaiting-review")?;
    let accent_container = blend(panel, accent, 0.18);
    let hover_ink = readable(ink, accent);
    Some(tokens.with_colors([
        ("background", base), ("surface", base), ("surface-dim", dim),
        ("surface-container-low", low), ("surface-container", panel), ("surface-container-high", high),
        ("surface-container-highest", highest), ("on-surface", fg), ("on-surface-variant", quiet),
        ("outline-variant", outline), ("post-outline", outline), ("post-empty-surface", low),
        ("primary", accent), ("primary-hover", blend(accent, hover, 0.4)), ("primary-pressed", blend(accent, base, 0.1)),
        ("on-primary", hover_ink), ("primary-container", accent_container),
        ("on-primary-container", readable(fg, accent_container)),
        ("secondary", secondary), ("secondary-container", blend(panel, secondary, 0.16)),
        ("tertiary", secondary), ("success", success), ("success-container", blend(panel, success, 0.16)),
        ("warning", warning), ("warning-container", blend(panel, warning, 0.16)),
        ("on-warning-container", readable(fg, blend(panel, warning, 0.16))),
        ("error", error), ("error-container", blend(panel, error, 0.16)),
        ("sitting-tint", accent_container), ("sitting-border", blend(outline, accent, 0.35)),
    ]))
}

fn apply_widgets(tokens: &tokens::Tokens, cx: &mut App) {
    Theme::update(cx, |theme| {
        let c = |name| tokens.color(name);
        let colors = &mut theme.colors;
        colors.background = c("surface");
        colors.foreground = c("on-surface");
        colors.border = c("outline-variant");
        colors.input = c("outline-variant");
        colors.caret = c("on-surface");
        colors.ring = c("primary");
        colors.selection = c("primary-container");
        colors.muted = c("surface-container-low");
        colors.muted_foreground = c("on-surface-variant");
        colors.button = c("surface-container");
        colors.button_hover = c("surface-container-high");
        colors.button_active = c("surface-container-highest");
        colors.button_foreground = c("on-surface");
        colors.button_primary = c("primary");
        colors.button_primary_hover = c("primary-hover");
        colors.button_primary_active = c("primary-pressed");
        colors.button_primary_foreground = c("on-primary");
        colors.accent = c("surface-container-high");
        colors.accent_foreground = c("on-surface");
        colors.popover = c("surface-container-high");
        colors.popover_foreground = c("on-surface");
    });
}

impl Onboarding {
    pub(super) fn select_preview_theme(&mut self, id: Option<&str>, cx: &mut Context<Self>) {
        let palette = match id {
            Some(id) => {
                let Some(palette) = project(id) else { return };
                palette
            }
            None => tokens::Tokens::load(),
        };
        apply_widgets(&palette, cx);
        self.preview_theme = id.map(str::to_owned);
        self.look = palette.clone();
        if let Some(home) = &self.home {
            home.update(cx, |home, cx| home.set_chartroom_tokens(palette, cx));
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classic_catalogue_projection_keeps_chartroom_geometry_and_readable_text() {
        let base = tokens::Tokens::load();
        for id in ["catalogue:nord", "catalogue:nord-light"] {
            let theme = project(id).expect("catalogue palette");
            assert_ne!(theme.color("surface"), base.color("surface"));
            assert_eq!(theme.length("panel-radius"), base.length("panel-radius"));
            for surface in ["surface", "surface-dim", "surface-container-low", "surface-container", "surface-container-high", "surface-container-highest"] {
                for ink in ["on-surface", "on-surface-variant"] {
                    assert!(contrast(theme.color(ink), theme.color(surface)) >= 4.5);
                }
            }
            assert!(contrast(theme.color("on-primary"), theme.color("primary")) >= 4.5);
        }
    }
}
