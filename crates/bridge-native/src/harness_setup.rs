//! Installing a harness and signing it in, from Install on the agent menu (`docs/practices/protocol/
//! a-harness-installed-and-signed-in.md`). One sheet over the window: the install's progress first, then the two
//! ways to sign in, the account in the browser or a proxy's address and key.
//!
//! **Fleet holds where it stands.** The sheet draws the harness's `HarnessSetup` as the connection last folded it,
//! and only asks: `POST /harness/install` when it opens on a harness not installed, `POST /harness/sign_in` on a
//! way picked. The account's and the proxy's names are the adapter's, read off the setup, never spelled here.
//! **The key is never kept**: its field is masked, has no `keep` key, and is emptied once sent.
//!
//! On mock data the same states follow each other on timers, and `SetUp` tells the host the harness is installed.

use std::time::Duration;

use gpui::{
    anchored, deferred, div, point, prelude::*, px, Animation, AnimationExt, App, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable, FontWeight, KeyDownEvent, MouseButton, Role, SharedString,
    Subscription, Task, Window,
};
use gpui_component::input::{Input, InputEvent, InputState};
use ipc::{HarnessProxy, HarnessSetup, HarnessSignedIn, InstallHarness, SignInHarness};

use crate::fleet::FleetConnection;
use crate::job_parts::glyphs::{glyph, tip, Size};
use crate::labels::labelled;
use crate::look::{token, ActiveLook, Look};

/// The harness is installed and signed in: the host's menu offers it from now on.
pub(crate) struct SetUp {
    pub harness: String,
}

/// Which way he is signing in, once picked.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Way {
    Account,
    Proxy,
}

pub(crate) struct HarnessSetupSheet {
    harness: String,
    /// Where it stands: Fleet's, or the mock's.
    setup: HarnessSetup,
    way: Option<Way>,
    fleet: Option<Entity<FleetConnection>>,
    focus: FocusHandle,
    url: Entity<InputState>,
    key: Entity<InputState>,
    /// Fleet's refusal of the last ask, in its words.
    refused: Option<String>,
    _ask: Option<Task<()>>,
    _subs: Vec<Subscription>,
}

impl EventEmitter<DismissEvent> for HarnessSetupSheet {}
impl EventEmitter<SetUp> for HarnessSetupSheet {}

impl Focusable for HarnessSetupSheet {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

/// What the address field keeps, so closing the sheet finds it again. The key's field keeps nothing.
fn keep_url(harness: &str) -> String {
    format!("harness-setup:{harness}:proxy-url")
}

/// The mock's harness before Install: what installs it, and the adapter's names for its account and its proxy.
fn mock_setup(harness: &str) -> HarnessSetup {
    HarnessSetup { harness: harness.into(), installing: true, installer: Some("Homebrew".into()), account: "ChatGPT".into(), proxy: "LiteLLM".into(), ..Default::default() }
}

impl HarnessSetupSheet {
    pub fn new(harness: String, fleet: Option<Entity<FleetConnection>>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let url = cx.new(|cx| InputState::new(window, cx).placeholder("http://127.0.0.1:4000"));
        if let Some(kept) = crate::drafts::kept(&keep_url(&harness), cx) {
            url.update(cx, |state, cx| state.set_value(kept, window, cx));
        }
        let key = cx.new(|cx| InputState::new(window, cx));
        key.update(cx, |state, cx| state.set_masked(true, window, cx));
        let keep = keep_url(&harness);
        let mut subs = vec![
            cx.subscribe_in(&url, window, move |this, state, event: &InputEvent, window, cx| match event {
                InputEvent::Change => {
                    let text = state.read(cx).value().to_string();
                    crate::drafts::keep(&keep, &text, cx);
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => this.sign_in_proxy(window, cx),
                _ => {}
            }),
            cx.subscribe_in(&key, window, |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::Change => cx.notify(),
                InputEvent::PressEnter { .. } => this.sign_in_proxy(window, cx),
                _ => {}
            }),
        ];
        let held = fleet.as_ref().and_then(|fleet| fleet.read(cx).held().harness_setup.as_ref().and_then(|all| all.iter().find(|one| one.harness == harness).cloned()));
        if let Some(fleet) = &fleet {
            subs.push(cx.observe(fleet, |this: &mut Self, fleet, cx| {
                let now = fleet.read(cx).held().harness_setup.as_ref().and_then(|all| all.iter().find(|one| one.harness == this.harness).cloned());
                if let Some(now) = now.filter(|now| *now != this.setup) {
                    this.setup = now;
                    cx.notify();
                }
            }));
        }
        let mut sheet = HarnessSetupSheet {
            setup: held.unwrap_or_else(|| HarnessSetup { harness: harness.clone(), ..Default::default() }),
            harness,
            way: None,
            fleet,
            focus: cx.focus_handle(),
            url,
            key,
            refused: None,
            _ask: None,
            _subs: subs,
        };
        // Install was pressed to open it: the install starts at once.
        if !sheet.setup.installed && !sheet.setup.installing {
            sheet.install(cx);
        }
        sheet
    }

    fn port(&self, cx: &App) -> Option<u16> {
        self.fleet.as_ref().and_then(|fleet| fleet.read(cx).held().port())
    }

    /// Ask Fleet, off the main thread, and take the setup it answers.
    fn ask(&mut self, route: &'static str, body: Result<String, ipc::Unencodable>, cx: &mut Context<Self>) {
        self.refused = None;
        let Some(port) = self.port(cx) else {
            self.refused = Some("Fleet is not connected".into());
            cx.notify();
            return;
        };
        let body = match body {
            Ok(body) => body,
            Err(why) => {
                self.refused = Some(format!("{why:?}"));
                cx.notify();
                return;
            }
        };
        self._ask = Some(cx.spawn(async move |this, cx| {
            let answer = cx.background_executor().spawn(async move { crate::refusal::post(port, route, body) }).await;
            let _ = this.update(cx, |this, cx| {
                match answer {
                    Ok(bytes) => {
                        if let Ok(setup) = ipc::decode::<HarnessSetup>("HarnessSetup", &bytes) {
                            this.setup = setup;
                        }
                    }
                    Err(crate::refusal::Failed::Refused(refusal)) => this.refused = Some(refusal.said.unwrap_or_else(|| format!("Fleet answered {}", refusal.status))),
                    Err(crate::refusal::Failed::Unanswered(why)) => this.refused = Some(why),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// The mock's next state, a moment from now.
    fn later(&mut self, wait: Duration, then: impl FnOnce(&mut HarnessSetup) + 'static, cx: &mut Context<Self>) {
        self._ask = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            let _ = this.update(cx, |this, cx| {
                then(&mut this.setup);
                cx.notify();
            });
        }));
    }

    fn install(&mut self, cx: &mut Context<Self>) {
        if self.fleet.is_none() {
            self.setup = mock_setup(&self.harness);
            self.later(Duration::from_millis(2400), |setup| (setup.installing, setup.installed) = (false, true), cx);
            cx.notify();
            return;
        }
        let body = ipc::encode(&InstallHarness { harness: self.harness.clone() });
        self.ask("/harness/install", body, cx);
    }

    fn sign_in_account(&mut self, cx: &mut Context<Self>) {
        self.way = Some(Way::Account);
        if self.fleet.is_none() {
            (self.setup.signing_in, self.setup.why) = (true, None);
            // Long enough to read the waiting state; the browser's page is where a real sign-in ends.
            self.later(Duration::from_secs(20), |setup| (setup.signing_in, setup.signed_in) = (false, Some(HarnessSignedIn::Account)), cx);
            cx.notify();
            return;
        }
        let body = ipc::encode(&SignInHarness { harness: self.harness.clone(), proxy: None });
        self.ask("/harness/sign_in", body, cx);
    }

    fn pick_proxy(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.way = Some(Way::Proxy);
        self._ask = None;
        self.setup.signing_in = false;
        let keys = self.url.read(cx).focus_handle(cx);
        window.focus(&keys, cx);
        cx.notify();
    }

    fn back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.way = None;
        self._ask = None;
        self.setup.signing_in = false;
        self.refused = None;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    fn proxy_filled(&self, cx: &App) -> Option<(String, String)> {
        let url = self.url.read(cx).value().trim().to_string();
        let key = self.key.read(cx).value().to_string();
        (!url.is_empty() && !key.is_empty()).then_some((url, key))
    }

    fn sign_in_proxy(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.way != Some(Way::Proxy) || self.setup.signing_in {
            return;
        }
        let Some((url, key)) = self.proxy_filled(cx) else { return };
        // The key goes once, toward Fleet; the field holds it no longer.
        self.key.update(cx, |state, cx| state.set_value("", window, cx));
        window.focus(&self.focus, cx);
        if self.fleet.is_none() {
            (self.setup.signing_in, self.setup.why) = (true, None);
            self.later(
                Duration::from_millis(1600),
                move |setup| {
                    (setup.signing_in, setup.signed_in, setup.proxy_url) = (false, Some(HarnessSignedIn::Proxy), Some(url));
                },
                cx,
            );
            cx.notify();
            return;
        }
        let body = ipc::encode(&SignInHarness { harness: self.harness.clone(), proxy: Some(HarnessProxy { url, key }) });
        self.ask("/harness/sign_in", body, cx);
    }

    fn done(&mut self, cx: &mut Context<Self>) {
        if self.setup.installed && self.setup.signed_in.is_some() {
            cx.emit(SetUp { harness: self.harness.clone() });
        }
        cx.emit(DismissEvent);
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        if key == "escape" {
            if self.way.is_some() && self.setup.signed_in.is_none() {
                self.back(window, cx);
            } else {
                self.done(cx);
            }
            cx.stop_propagation();
            return;
        }
        // In the proxy's form, Tab moves between its two fields; the fields take every other key.
        if self.way == Some(Way::Proxy) && self.setup.signed_in.is_none() {
            if key == "tab" {
                let on_url = self.url.read(cx).focus_handle(cx).is_focused(window);
                let next = if on_url { self.key.read(cx).focus_handle(cx) } else { self.url.read(cx).focus_handle(cx) };
                window.focus(&next, cx);
                cx.stop_propagation();
            }
            return;
        }
        let ready = self.setup.installed && !self.setup.installing && self.setup.signed_in.is_none() && self.way.is_none();
        match key {
            "1" if ready => self.sign_in_account(cx),
            "2" if ready => self.pick_proxy(window, cx),
            "enter" if self.setup.signed_in.is_some() => self.done(cx),
            "enter" if self.setup.why.is_some() && !self.setup.installed => self.install(cx),
            _ => return,
        }
        cx.stop_propagation();
    }
}

/// A press on the sheet: the accent for the one that moves him on, quiet for the rest.
fn press(look: &Look, id: &'static str, said: SharedString, hint: SharedString, primary: bool, off: bool) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .h(look.length(token::H_CONTROL))
        .px(look.length(token::SPACE_3))
        .rounded(look.length(token::RADIUS_MD))
        .text_size(look.length(token::TEXT_SM))
        .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
        .when(primary && !off, |button| button.bg(look.color(token::ACCENT)).text_color(look.color(token::TEXT_ON_ACCENT)).hover(|style| style.bg(look.color(token::ACCENT_HOVER))))
        .when(!primary && !off, |button| button.text_color(look.color(token::FG_DEFAULT)).border(look.length(token::BORDER_WIDTH)).border_color(look.color(token::BORDER_DEFAULT)).hover(|style| style.bg(look.color(token::BG_HOVER))))
        .when(off, |button| button.text_color(look.color(token::FG_SUBTLE)).bg(look.color(token::BG_SUNKEN)))
        .when(!off, |button| button.cursor_pointer())
        .child(said)
        .tooltip(tip(hint))
}

/// One of the sheet's two steps, Install and Sign in, as a chip: its glyph says where it stands, its tooltip says it in words.
fn step_chip(look: &Look, id: &'static str, said: &'static str, glyph_name: &'static str, ink: gpui::Hsla, fill: gpui::Hsla, state: String) -> gpui::AnyElement {
    labelled(
        div()
            .id(id)
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_1))
            .h(look.length(token::H_CONTROL_SM))
            .px(look.length(token::SPACE_2))
            .rounded(look.length(token::RADIUS_MD))
            .bg(fill)
            .text_size(look.length(token::TEXT_XS))
            .text_color(ink)
            .child(glyph(look, glyph_name, Size::Small, ink))
            .child(said)
            .tooltip(tip(state.clone())),
        Role::Status,
        format!("{said}: {state}"),
    )
    .into_any_element()
}

impl Render for HarnessSetupSheet {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = cx.look();
        let setup = &self.setup;
        let harness = self.harness.clone();
        let account: SharedString = if setup.account.is_empty() { "Account".into() } else { setup.account.clone().into() };
        let proxy: SharedString = if setup.proxy.is_empty() { "Proxy".into() } else { setup.proxy.clone().into() };
        let installing = setup.installing || (!setup.installed && setup.why.is_none());

        let (install_glyph, install_ink, install_fill, install_state) = if setup.installed {
            ("circle-check", look.color(token::STATUS_COMPLETED_SUCCESS), look.color(token::STATUS_COMPLETED_SUCCESS_BG), "Installed".to_string())
        } else if setup.why.is_some() {
            ("triangle-alert", look.color(token::STATUS_COMPLETED_FAILED), look.color(token::STATUS_COMPLETED_FAILED_BG), "The install failed".to_string())
        } else {
            ("loader-circle", look.color(token::STATUS_RUNNING), look.color(token::STATUS_RUNNING_BG), "Installing".to_string())
        };
        let (sign_glyph, sign_ink, sign_fill, sign_state) = match (setup.signed_in, setup.signing_in, setup.installed) {
            (Some(_), _, _) => ("circle-check", look.color(token::STATUS_COMPLETED_SUCCESS), look.color(token::STATUS_COMPLETED_SUCCESS_BG), "Signed in".to_string()),
            (None, true, _) => ("loader-circle", look.color(token::STATUS_RUNNING), look.color(token::STATUS_RUNNING_BG), "Waiting to sign in".to_string()),
            (None, false, true) => ("circle-dot", look.color(token::ACCENT), look.color(token::ACCENT_FAINT), "Next".to_string()),
            (None, false, false) => ("circle-dashed", look.color(token::FG_SUBTLE), look.color(token::BG_SUNKEN), "After the install".to_string()),
        };
        let steps = div()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .child(step_chip(look, "setup-step-install", "Install", install_glyph, install_ink, install_fill, install_state))
            .child(div().w(look.length(token::SPACE_4)).h(look.length(token::BORDER_WIDTH)).bg(look.color(token::BORDER_SUBTLE)))
            .child(step_chip(look, "setup-step-sign-in", "Sign in", sign_glyph, sign_ink, sign_fill, sign_state));

        let line = |said: String| div().text_size(look.length(token::TEXT_SM)).text_color(look.color(token::FG_MUTED)).child(said);
        let mut body = div().flex().flex_col().gap(look.length(token::SPACE_3));
        let mut foot: Vec<gpui::AnyElement> = Vec::new();

        if !setup.installed {
            if installing {
                let said = match &setup.installer {
                    Some(installer) => format!("Installing {harness} with {installer}"),
                    None => format!("Installing {harness}"),
                };
                let bar = div()
                    .h(look.length(token::SPACE_1))
                    .w_full()
                    .rounded(look.length(token::RADIUS_SM))
                    .bg(look.color(token::BG_SUNKEN))
                    .child(
                        div()
                            .h_full()
                            .w(gpui::relative(0.4))
                            .rounded(look.length(token::RADIUS_SM))
                            .bg(look.color(token::ACCENT))
                            .with_animation("setup-install-bar", Animation::new(look.duration(token::DURATION_PULSE)).repeat().with_easing(gpui::pulsating_between(0.4, 1.)), |bar, at| bar.opacity(at)),
                    );
                body = body.child(line(said.clone())).child(labelled(div().id("setup-install-progress").child(bar), Role::ProgressIndicator, said));
            } else {
                let why = setup.why.clone().unwrap_or_default();
                body = body.child(labelled(div().id("setup-install-why").text_size(look.length(token::TEXT_SM)).text_color(look.color(token::STATUS_COMPLETED_FAILED)).child(why.clone()), Role::Alert, why));
                foot.push(
                    labelled(press(look, "setup-install-again", "Try again".into(), format!("Install {harness} again").into(), true, false).on_click(cx.listener(|this, _, _, cx| this.install(cx))), Role::Button, "Try again")
                        .into_any_element(),
                );
            }
        } else if let Some(how) = setup.signed_in {
            let said = match how {
                HarnessSignedIn::Account => format!("{harness} is signed in with {account}"),
                HarnessSignedIn::Proxy => match &setup.proxy_url {
                    Some(url) => format!("{harness} is signed in through {proxy} at {url}"),
                    None => format!("{harness} is signed in through {proxy}"),
                },
            };
            body = body.child(labelled(div().id("setup-signed-in").text_size(look.length(token::TEXT_SM)).text_color(look.color(token::FG_DEFAULT)).child(said.clone()), Role::Status, said));
            foot.push(labelled(press(look, "setup-done", "Done".into(), format!("Run Jobs on {harness}").into(), true, false).on_click(cx.listener(|this, _, _, cx| this.done(cx))), Role::Button, "Done").into_any_element());
        } else {
            match self.way {
                None => {
                    body = body.child(line(format!("Pick how {harness} signs in")));
                    let way = |id: &'static str, title: SharedString, says: String, key: &'static str, cx: &Context<Self>, then: fn(&mut Self, &mut Window, &mut Context<Self>)| {
                        labelled(
                            div()
                                .id(id)
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(look.length(token::SPACE_3))
                                .p(look.length(token::SPACE_3))
                                .rounded(look.length(token::RADIUS_MD))
                                .border(look.length(token::BORDER_WIDTH))
                                .border_color(look.color(token::BORDER_DEFAULT))
                                .cursor_pointer()
                                .hover(|style| style.bg(look.color(token::BG_HOVER)))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(look.length(token::SPACE_1))
                                        .child(div().text_size(look.length(token::TEXT_SM)).font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM))).text_color(look.color(token::FG_DEFAULT)).child(title.clone()))
                                        .child(div().text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_MUTED)).child(says.clone())),
                                )
                                .child(crate::titlebar::parts::kbd(key, look))
                                .tooltip(tip(says))
                                .on_click(cx.listener(move |this, _, window, cx| then(this, window, cx))),
                            Role::Button,
                            title,
                        )
                    };
                    body = body
                        .child(way("setup-way-account", account.clone(), format!("Sign in with your {account} account in the browser"), "1", cx, |this, _, cx| this.sign_in_account(cx)))
                        .child(way("setup-way-proxy", proxy.clone(), format!("Sign in through a {proxy} proxy with its address and key"), "2", cx, |this, window, cx| this.pick_proxy(window, cx)));
                }
                Some(Way::Account) => {
                    let said = if setup.signing_in { format!("Waiting for {account} in the browser") } else { format!("Opening {account} in the browser") };
                    body = body
                        .child(labelled(
                            div()
                                .id("setup-waiting")
                                .flex()
                                .items_center()
                                .gap(look.length(token::SPACE_2))
                                .text_size(look.length(token::TEXT_SM))
                                .text_color(look.color(token::FG_DEFAULT))
                                .child(glyph(look, "loader-circle", Size::Mark, look.color(token::STATUS_RUNNING)))
                                .child(said.clone()),
                            Role::Status,
                            said,
                        ))
                        .child(line("Finish signing in on the page that opened".into()));
                    foot.push(labelled(press(look, "setup-back", "Back".into(), "Pick another way to sign in".into(), false, false).on_click(cx.listener(|this, _, window, cx| this.back(window, cx))), Role::Button, "Back").into_any_element());
                }
                Some(Way::Proxy) => {
                    let field = |id: &'static str, label: &'static str, input: &Entity<InputState>| {
                        div()
                            .flex()
                            .flex_col()
                            .gap(look.length(token::SPACE_1))
                            .child(div().text_size(look.length(token::TEXT_XS)).font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM))).text_color(look.color(token::FG_MUTED)).child(label))
                            .child(labelled(div().id(id).w_full().key_context(crate::keymap::TEXT_BOX).text_size(look.length(token::TEXT_SM)).child(Input::new(input).disabled(setup.signing_in)), Role::TextInput, label))
                    };
                    body = body.child(line(format!("Sign in through a {proxy} proxy"))).child(field("setup-proxy-url", "Proxy address", &self.url)).child(field("setup-proxy-key", "Key", &self.key));
                    if setup.signing_in {
                        body = body.child(line(format!("Asking {proxy} for its models")));
                    }
                    let off = self.proxy_filled(cx).is_none() || setup.signing_in;
                    foot.push(labelled(press(look, "setup-back", "Back".into(), "Pick another way to sign in".into(), false, false).on_click(cx.listener(|this, _, window, cx| this.back(window, cx))), Role::Button, "Back").into_any_element());
                    foot.push(
                        labelled(
                            press(look, "setup-proxy-sign-in", "Sign in".into(), if off { "Fill in the address and the key first".into() } else { format!("Sign {harness} in through {proxy}").into() }, true, off)
                                .when(!off, |button| button.on_click(cx.listener(|this, _, window, cx| this.sign_in_proxy(window, cx)))),
                            Role::Button,
                            "Sign in",
                        )
                        .into_any_element(),
                    );
                }
            }
        }
        if let Some(why) = self.refused.clone().or_else(|| setup.why.clone().filter(|_| setup.installed)) {
            body = body.child(labelled(div().id("setup-refused").text_size(look.length(token::TEXT_SM)).text_color(look.color(token::STATUS_COMPLETED_FAILED)).child(why.clone()), Role::Alert, why));
        }
        let close = labelled(
            div()
                .id("setup-close")
                .flex_none()
                .p(look.length(token::SPACE_1))
                .rounded(look.length(token::RADIUS_MD))
                .cursor_pointer()
                .hover(|style| style.bg(look.color(token::BG_HOVER)))
                .child(glyph(look, "x", Size::Mark, look.color(token::FG_MUTED)))
                .tooltip(tip("Close. Fleet carries on with what was asked"))
                .on_click(cx.listener(|this, _, _, cx| this.done(cx))),
            Role::Button,
            "Close",
        );
        let title = format!("Set up {harness}");
        let sheet = div()
            .id("harness-setup")
            .track_focus(&self.focus)
            .capture_key_down(cx.listener(Self::on_key))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .occlude()
            .w(look.length(token::SPACE_12) * 9.)
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_4))
            .p(look.length(token::SPACE_6))
            .rounded(look.length(token::RADIUS_LG))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_DEFAULT))
            .bg(look.color(token::BG_OVERLAY))
            .shadow(look.shadows(token::SHADOW_OVERLAY))
            .font_weight(FontWeight(look.number(token::WEIGHT_BODY)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(labelled(div().id("setup-title").text_size(look.length(token::TEXT_BASE)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).text_color(look.color(token::FG_DEFAULT)).child(title.clone()), Role::Heading, title.clone()))
                    .child(close),
            )
            .child(steps)
            .child(body)
            .when(!foot.is_empty(), |sheet| sheet.child(div().flex().justify_end().gap(look.length(token::SPACE_2)).children(foot)));
        let size = window.viewport_size();
        deferred(
            anchored().position(point(px(0.), px(0.))).child(
                div()
                    .id("harness-setup-dim")
                    .w(size.width)
                    .h(size.height)
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(look.color(token::SCRIM))
                    .occlude()
                    .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| this.done(cx)))
                    .child(labelled(sheet, Role::Dialog, title)),
            ),
        )
        .with_priority(5)
    }
}
