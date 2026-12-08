//! A pull request as the screens below the Job view read and draw it: its address read for the repository and number,
//! the Manifest that repository names, and a state as a chip.

use gpui::{div, prelude::*, FontWeight, SharedString};

use super::glyphs::{glyph, tip, Size};
use crate::look::{token, Look, Token};

/// The repository path and number of a forge pull request's address, as Classic's `PULL` reads one
/// (`shared-panel/store.ts`): `https://<host>/<owner>/<name>/pull/<number>`, nothing after the number
/// but one slash. Any other address, `/files` after the number or an issue's, is not one.
pub(crate) fn pull_address(address: &str) -> Option<(&str, u64)> {
    let rest = address.strip_prefix("https://").or_else(|| address.strip_prefix("http://"))?;
    let (host, path) = rest.split_once('/')?;
    let path = path.strip_suffix('/').unwrap_or(path);
    let (repository, number) = path.rsplit_once("/pull/")?;
    if host.is_empty() || repository.split('/').any(str::is_empty) || number.is_empty() || !number.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    Some((repository, number.parse().ok()?))
}

/// The Manifest a pull request's repository path names, by the name its `armada.yml`'s directory has,
/// as Classic's `repositoryOf` matches it. A repository no Manifest is read from has none. Classic's
/// fall back to the only Manifest there is is left out: it would open another repository's number.
pub(crate) fn manifest_named(repositories: &[ipc::RepositorySummary], repository: &str) -> Option<String> {
    let whole = repository.to_lowercase();
    let name = repository.rsplit('/').next().unwrap_or(repository).to_lowercase();
    repositories
        .iter()
        .filter_map(|one| one.manifest.as_ref())
        .find(|manifest| {
            let held = manifest.repository.to_lowercase();
            held == whole || held == name
        })
        .map(|manifest| manifest.id.as_str().to_string())
}

/// A state as a chip: its registry glyph and its word, filled in its hue with no outline. The
/// tooltip says what the word is short for.
pub(crate) fn state_chip(look: &Look, id: String, icon: &'static str, said: String, word: impl Into<SharedString>, hue: Token) -> gpui::Stateful<gpui::Div> {
    let ink = look.color(hue);
    div()
        .id(SharedString::from(id))
        .flex_none()
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_1))
        .pl(look.length(token::SPACE_1))
        .pr(look.length(token::SPACE_2))
        .rounded(look.length(token::RADIUS_SM))
        .bg(ink.opacity(0.14))
        .text_color(ink)
        .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
        .tooltip(tip(said))
        .child(glyph(look, icon, Size::Small, ink))
        .child(word.into())
}
