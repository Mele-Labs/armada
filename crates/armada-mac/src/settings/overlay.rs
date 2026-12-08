//! Stand-in for Classic's `SettingsOverlay`: only what the Theme section reads of it, drawn as the Themes module.
//! Classic's overlay holds every section, a sidebar and Fleet's wire; this one holds the theme field, the theme
//! settings.json keeps (`crate::fleet`) and the look in force. Its keys reach the field as Classic's do, ahead of
//! the window.

use std::collections::BTreeMap;

use gpui::{div, prelude::*, App, Context, Entity, Keystroke, MouseButton, Subscription, Task, Window};

use super::agents::Agents;
use super::theme::ThemeField;
use crate::fleet::FleetConnection;
use crate::look::{token, LookController};
use crate::words;

/// Why a pick was not kept, in the words shown under the field.
#[derive(Clone, Debug)]
pub struct Refused {
    pub said: String,
}

impl Refused {
    /// Classic tells it on a toast when Settings is shut. This window is Settings, so it is only logged.
    pub fn tell(&self, what: &'static str, _cx: &mut App) {
        crate::log::Note::warn(what).field("why", self.said.clone()).emit();
    }
}

/// What Classic's overlay reads from Fleet, here from settings.json and the look controller.
pub struct Wire {
    fleet: Entity<FleetConnection>,
    look: Entity<LookController>,
}

impl Wire {
    /// The theme word kept, or the one a first start draws.
    pub fn theme(&self, cx: &App) -> String {
        self.fleet.read(cx).held().theme.clone().unwrap_or_else(|| ipc::DEFAULT_THEME.to_string())
    }

    pub fn theme_sheets(&self, cx: &App) -> BTreeMap<String, String> {
        self.fleet.read(cx).held().theme_sheets()
    }

    /// The mods Fleet lists. None: there is no Fleet here.
    pub fn mods(&self, _cx: &App) -> Vec<ipc::ModSummary> {
        Vec::new()
    }

    /// Draw `word`'s theme at once, before it is kept.
    pub fn show_theme(&self, word: &str, _window: &mut Window, cx: &mut App) {
        self.look.update(cx, |look, cx| look.choose(word, cx));
    }

    /// Keep `word`. The theme is the one preference this window saves, so `_name` is always Classic's `theme`.
    pub fn save_preference(&self, _name: &str, word: String, cx: &App) -> Task<Result<String, Refused>> {
        let file = self.fleet.read(cx).settings_file();
        cx.background_executor().spawn(async move {
            let kept = match file {
                Some(file) => crate::fleet::write_theme(&file, &word),
                None => Err(String::from("there is no home folder to keep settings.json in")),
            };
            kept.map(|()| word).map_err(|why| {
                crate::log::warn("the theme was not kept", [("why", why.into())]);
                Refused { said: words::get("theme.not_saved").to_string() }
            })
        })
    }

    /// The pick was kept: it is the theme in force from now on.
    pub fn preferences_saved(&self, word: String, _window: &mut Window, cx: &mut App) {
        self.fleet.update(cx, |fleet, cx| fleet.saved(word, cx));
    }
}

pub struct SettingsOverlay {
    pub(super) theme: ThemeField,
    pub(super) agents: Agents,
    pub(super) wire: Wire,
    /// Whether a pick can be kept. Always: the file needs no Fleet.
    pub(super) live: bool,
    /// Whether Settings is showing. Always: it is the window.
    pub(super) open: bool,
    _subscriptions: Vec<Subscription>,
}

impl SettingsOverlay {
    pub fn new(fleet: Entity<FleetConnection>, look: Entity<LookController>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let theme = ThemeField::new(cx);
        let focused = cx.on_focus(&theme.focus, window, |this, _, cx| this.theme_focused(cx));
        let blurred = cx.on_blur(&theme.focus, window, |this, _, cx| this.theme_shut(cx));
        let read = cx.observe(&fleet, |_, _, cx| cx.notify());
        let (me, here) = (cx.entity().downgrade(), window.window_handle().window_id());
        let keys = cx.intercept_keystrokes(move |event, window, cx| {
            if window.window_handle().window_id() != here {
                return;
            }
            let Some(me) = me.upgrade() else { return };
            if me.update(cx, |this, cx| this.on_keystroke(&event.keystroke, window, cx)) {
                cx.stop_propagation();
            }
        });
        let mut overlay = SettingsOverlay {
            theme,
            agents: Agents::default(),
            wire: Wire { fleet, look },
            live: true,
            open: true,
            _subscriptions: vec![focused, blurred, read, keys],
        };
        overlay.read_agents(cx);
        overlay
    }

    /// The field's keys first; Tab from nowhere reaches the field, as Classic's Tab moves through Settings.
    fn on_keystroke(&mut self, key: &Keystroke, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.theme_key(key, window, cx) {
            return true;
        }
        let bare = !(key.modifiers.platform || key.modifiers.control || key.modifiers.alt);
        let typing = window.context_stack().iter().any(|context| context.contains(crate::keymap::TEXT_BOX));
        if key.key == "tab" && bare && !typing && !self.theme.focus.is_focused(window) {
            window.focus(&self.theme.focus, cx);
            return true;
        }
        false
    }
}

impl Render for SettingsOverlay {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = crate::customise::tokens::look_for("themes", cx);
        let page = div()
            .id("armada-page")
            .size_full()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_6))
            .overflow_y_scroll()
            .p(look.length(token::SPACE_6))
            .bg(look.color(token::BG_BASE))
            .text_color(look.color(token::FG_DEFAULT))
            .font_family(look.font_stack(crate::customise::tokens::TYPE_BODY_FONT).into_iter().next().unwrap_or_default())
            .text_size(look.length(crate::customise::tokens::TYPE_BODY_SIZE))
            // A press away from the field shuts its list, as one outside Classic's does.
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    if this.theme.focus.is_focused(window) {
                        window.blur(cx);
                    }
                }),
            )
            .child(self.render_theme(&look, window, cx))
            .child(self.render_agents(&look, cx));
        page
    }
}
