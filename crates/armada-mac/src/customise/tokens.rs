//! Token values the person set in Customise, laid over whichever theme is in force: everywhere, or in one
//! module over that. Density and the four type roles are values here too, so they set and reset the same way.

use std::collections::{BTreeMap, HashMap};

use gpui::{App, Global, Hsla, Rgba};
use serde::{Deserialize, Serialize};

use crate::look::{ActiveLook as _, Look, Token};
use crate::prefs;

/// The key density is kept under, beside the tokens: a number, `1` being the theme's own spacing.
pub const DENSITY: &str = "density";

/// The type roles' tokens, laid over every theme from the app's settings (`[type.<role>]`).
pub const TYPE_BODY_FONT: Token = Token("--type-body-font");
pub const TYPE_BODY_SIZE: Token = Token("--type-body-size");
pub const TYPE_HEADING_FONT: Token = Token("--type-heading-font");
pub const TYPE_HEADING_SIZE: Token = Token("--type-heading-size");
pub const TYPE_CODE_FONT: Token = Token("--type-code-font");
pub const TYPE_CODE_SIZE: Token = Token("--type-code-size");
pub const TYPE_LABEL_FONT: Token = Token("--type-label-font");
pub const TYPE_LABEL_SIZE: Token = Token("--type-label-size");

/// What the person set: by token name (`--accent`) or [`DENSITY`], to the text it is written as.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Tokens {
    #[serde(default)]
    pub everywhere: BTreeMap<String, String>,
    /// By module id, over `everywhere`.
    #[serde(default)]
    pub modules: BTreeMap<String, BTreeMap<String, String>>,
}

impl Tokens {
    /// The values a module draws with, from both layers, the module's own winning.
    fn for_module(&self, module: &str) -> BTreeMap<String, String> {
        let mut all = self.everywhere.clone();
        all.extend(self.modules.get(module).cloned().unwrap_or_default());
        all
    }

    /// The layer a change goes to: everywhere, or `module`'s own.
    pub fn layer_mut(&mut self, module: Option<&str>) -> &mut BTreeMap<String, String> {
        match module {
            None => &mut self.everywhere,
            Some(module) => self.modules.entry(module.to_string()).or_default(),
        }
    }

    pub fn layer(&self, module: Option<&str>) -> Option<&BTreeMap<String, String>> {
        match module {
            None => Some(&self.everywhere),
            Some(module) => self.modules.get(module),
        }
    }
}

/// The type roles' declarations, as the app's settings name them.
fn roles() -> BTreeMap<String, String> {
    prefs::get()
        .roles
        .iter()
        .flat_map(|(role, set)| [(format!("--type-{role}-font"), set.font.clone()), (format!("--type-{role}-size"), set.size.clone())])
        .collect()
}

/// `theme` with the roles and `set` laid over it, spaced by the density `set` holds.
fn laid(theme: &Look, mut set: BTreeMap<String, String>) -> Look {
    let density = set.remove(DENSITY).and_then(|text| text.trim().parse::<f32>().ok()).filter(|by| *by > 0.0);
    let mut keys = roles();
    keys.extend(set);
    let look = theme.laid_over(keys);
    match density {
        Some(by) => look.spaced(by, &prefs::get().density.scales),
        None => look,
    }
}

/// The looks Customise has worked out from the theme in force: the app's, and each module's that has values
/// of its own. A view reads its module's through [`look_for`].
#[derive(Clone)]
pub struct Looks {
    app: Look,
    modules: HashMap<String, Look>,
}

impl Global for Looks {}

impl Looks {
    pub fn work_out(theme: &Look, set: &Tokens) -> Looks {
        let app = laid(theme, set.everywhere.clone());
        let modules = set.modules.iter().filter(|(_, own)| !own.is_empty()).map(|(module, _)| (module.clone(), laid(theme, set.for_module(module)))).collect();
        Looks { app, modules }
    }
}

/// The look `module` draws with. Before Customise has worked one out, the theme's.
pub fn look_for(module: &str, cx: &App) -> Look {
    match cx.try_global::<Looks>() {
        Some(looks) => looks.modules.get(module).unwrap_or(&looks.app).clone(),
        None => cx.look().clone(),
    }
}

/// The look everything outside a module draws with: the theme with the values set everywhere.
pub fn app_look(cx: &App) -> Look {
    match cx.try_global::<Looks>() {
        Some(looks) => looks.app.clone(),
        None => cx.look().clone(),
    }
}

/// The contrast of two colours, WCAG's: 1 for the same colour, 21 for black on white.
pub fn contrast(one: Hsla, other: Hsla) -> f32 {
    let (one, other) = (luminance(one), luminance(other));
    let (light, dark) = if one > other { (one, other) } else { (other, one) };
    (light + 0.05) / (dark + 0.05)
}

fn luminance(color: Hsla) -> f32 {
    let Rgba { r, g, b, .. } = color.into();
    let linear = |channel: f32| if channel <= 0.03928 { channel / 12.92 } else { ((channel + 0.055) / 1.055).powf(2.4) };
    0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::token;

    #[test]
    fn a_module_value_wins_over_everywhere_and_density_spaces_that_module_only() {
        let theme = Look::dark();
        let mut set = Tokens::default();
        set.everywhere.insert("--accent".into(), "#FFFFFF".into());
        set.layer_mut(Some("rail")).insert(DENSITY.into(), "2".into());
        let looks = Looks::work_out(&theme, &set);
        assert_ne!(looks.app.color(token::ACCENT), theme.color(token::ACCENT));
        assert_eq!(looks.modules["rail"].color(token::ACCENT), looks.app.color(token::ACCENT));
        assert_eq!(looks.modules["rail"].length(token::SPACE_2), looks.app.length(token::SPACE_2) * 2.0);
    }

    #[test]
    fn the_type_roles_are_tokens_every_look_holds() {
        let looks = Looks::work_out(&Look::dark(), &Tokens::default());
        assert_eq!(looks.app.length(TYPE_BODY_SIZE), looks.app.length(token::TEXT_SM));
        assert_eq!(looks.app.font_stack(TYPE_CODE_FONT), looks.app.font_stack(token::FONT_MONO));
        for role in [TYPE_BODY_FONT, TYPE_HEADING_FONT, TYPE_LABEL_FONT, TYPE_HEADING_SIZE, TYPE_CODE_SIZE, TYPE_LABEL_SIZE] {
            assert!(looks.app.declared(role.0).is_some(), "{}", role.0);
        }
    }

    #[test]
    fn contrast_reads_the_same_colour_as_one_and_the_theme_text_as_readable() {
        let dark = Look::dark();
        assert!((contrast(dark.color(token::BG_BASE), dark.color(token::BG_BASE)) - 1.0).abs() < 1e-3);
        assert!(contrast(dark.color(token::FG_DEFAULT), dark.color(token::BG_BASE)) > prefs::get().customise.min_contrast);
    }
}
