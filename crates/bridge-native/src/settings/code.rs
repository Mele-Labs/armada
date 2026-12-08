//! Settings › Code's preview: a few lines of a diff drawn as every diff in Bridge will draw them, at the text size,
//! line height and tab width on the page, a typed figure taken before it is saved.

use gpui::{div, prelude::*, AnyElement, Context, Role, SharedString};

use super::overlay::SettingsOverlay;
use super::rows::rows_card;
use crate::diff::{self, Code, LINE_HEIGHT, TAB_WIDTH, TEXT_SIZE};
use crate::labels::labelled;
use crate::look::{token, Look};

/// The lines the preview draws: an indent made of tabs, a removed line and two added ones.
const PREVIEW: &str = "@@ -1,4 +1,5 @@\n fn read(path: &Path) -> String {\n-\tfs::read_to_string(path).unwrap()\n+\tfs::read_to_string(path)\n+\t\t.unwrap_or_default()\n }";

impl SettingsOverlay {
    /// The code the page's figures draw: what is typed where it is a figure in range, else what Fleet holds.
    fn code_shown(&self, cx: &Context<Self>) -> Code {
        let held = self.list.as_ref().map_or(diff::CODE_SHIPS, diff::code_in);
        let typed = |(key, range, _): (&str, std::ops::RangeInclusive<u32>, u32)| self.typed.get(key).and_then(|typed| typed.text(cx).trim().parse::<u32>().ok()).filter(|n| range.contains(n));
        Code {
            text_size: typed(TEXT_SIZE).unwrap_or(held.text_size),
            line_height: typed(LINE_HEIGHT).unwrap_or(held.line_height),
            tab_width: typed(TAB_WIDTH).unwrap_or(held.tab_width),
        }
    }

    /// The preview card under the page's figures.
    pub(super) fn code_preview(&self, look: &Look, cx: &Context<Self>) -> AnyElement {
        let code = self.code_shown(cx);
        let drawn = diff::file_diff_of("preview.rs", Some(PREVIEW), None);
        let lines = drawn.files.first().map(|file| file.lines.clone()).unwrap_or_default();
        let name = format!("Preview of code at {} px, lines {} px high, a tab {} columns", code.text_size, code.line_height, code.tab_width);
        let shown = labelled(
            div()
                .id("settings-code-preview")
                .overflow_hidden()
                .rounded(look.length(token::RADIUS_MD))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_SUBTLE))
                .child(diff::lines_with("settings-code-preview-lines", &lines, look, diff::Slots { code: Some(code), ..Default::default() })),
            Role::Image,
            name,
        );
        rows_card(look, SharedString::from("settings-card-code-preview"), vec![div().p(look.length(token::SPACE_4)).child(shown).into_any_element()]).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Entity, Role, TestAppContext, VisualTestContext};
    use ipc::SettingValue;

    use super::super::mock::MockFleet;
    use super::super::overlay::SettingsOverlay;
    use super::super::wire::Wire;

    fn opened(cx: &mut TestAppContext) -> (Entity<SettingsOverlay>, &mut VisualTestContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            crate::look::init(cx);
            crate::keymap::install(&crate::keymap::Rebinding::default(), cx);
        });
        let (overlay, cx) = cx.add_window_view(|window, cx| SettingsOverlay::new(Wire::Mock(Box::new(MockFleet::new())), window, cx));
        cx.update(|window, cx| {
            overlay.update(cx, |this, cx| {
                this.show(None, false, window, cx);
                this.pick("bridge:code", cx);
            })
        });
        draw(cx);
        (overlay, cx)
    }

    fn draw(cx: &mut VisualTestContext) {
        for _ in 0..3 {
            cx.run_until_parked();
            cx.update(|window, _| window.refresh());
            cx.update(|window, cx| window.draw(cx).clear(cx));
        }
    }

    fn drawn(cx: &mut VisualTestContext, role: Role, name: &str) -> bool {
        cx.update(|window, cx| super::super::view::bounds_of(window, cx, role, name).is_some())
    }

    #[gpui::test]
    fn the_page_draws_its_figures_with_the_code_beside_them_and_a_save_moves_every_diff(cx: &mut TestAppContext) {
        let (overlay, cx) = opened(cx);
        assert!(drawn(cx, Role::Image, "Preview of code at 12 px, lines 20 px high, a tab 4 columns"), "the preview draws what ships");
        cx.update(|window, cx| overlay.update(cx, |this, cx| this.save("code.lineHeight".into(), Some(SettingValue::Integer(24)), window, cx)));
        draw(cx);
        assert!(drawn(cx, Role::Image, "Preview of code at 12 px, lines 24 px high, a tab 4 columns"), "the preview follows the save");
        assert_eq!(crate::diff::code().line_height, 24, "and so does every diff on the thread");
    }
}
