//! Agent setup in Settings, with Fleet's state and refusals on each row.

use std::time::Duration;

use gpui::{div, prelude::*, AnyElement, Context, Role, SharedString, Task};
use ipc::HarnessSetup;

use super::{overlay::SettingsOverlay, view};
use crate::customise::kit::{icon, tip};
use crate::fleet::agents::{self, Action};
use crate::labels::labelled;
use crate::look::{token, Look};
use crate::{prefs, words};

#[derive(Default)]
pub(super) struct Agents {
    rows: Vec<HarnessSetup>,
    read_failed: Option<String>,
    action_failed: Option<(String, String)>,
    task: Option<Task<()>>,
}

impl SettingsOverlay {
    pub(super) fn read_agents(&mut self, cx: &mut Context<Self>) {
        self.change_agents(None, cx);
    }

    fn change_agents(&mut self, action: Option<(String, Action)>, cx: &mut Context<Self>) {
        if self.agents.task.is_some() {
            return;
        }
        self.agents.read_failed = None;
        if action.is_some() {
            self.agents.action_failed = None;
        }
        self.agents.task = Some(cx.spawn(async move |this, cx| {
            if let Some((harness, act)) = action {
                let name = harness.clone();
                let result = cx.background_executor().spawn(async move { act.run(harness) }).await;
                if let Err(why) = result {
                    let _ = this.update(cx, |this, cx| {
                        this.agents.action_failed = Some((name, why));
                        this.agents.task = None;
                        cx.notify();
                    });
                    return;
                }
            }

            loop {
                let result = cx.background_executor().spawn(async { agents::setups() }).await;
                let busy = result.as_ref().is_ok_and(|rows| rows.iter().any(|row| row.installing || row.signing_in));
                if this.update(cx, |this, cx| {
                    match result {
                        Ok(rows) => this.agents.rows = rows,
                        Err(why) => this.agents.read_failed = Some(why),
                    }
                    if !busy {
                        this.agents.task = None;
                    }
                    cx.notify();
                }).is_err() || !busy {
                    break;
                }
                let delay = Duration::from_secs(prefs::get().agents.status_refresh_seconds.max(1));
                cx.background_executor().timer(delay).await;
            }
        }));
        cx.notify();
    }

    pub(super) fn render_agents(&self, look: &Look, cx: &mut Context<Self>) -> impl IntoElement {
        let busy = self.agents.task.is_some();
        let mut rows: Vec<_> = self.agents.rows.iter().map(|row| self.agent_row(row, look, cx)).collect();
        if let Some(why) = &self.agents.read_failed {
            rows.push(view::refusal(look, why.clone()).into_any_element());
        } else if rows.is_empty() && busy {
            rows.push(status(look, "agents-loading", "agents.loading", false, true).into_any_element());
        }
        let refresh = button(look, "agents.refresh", "agents.refresh", !busy)
            .when(!busy, |button| button.on_click(cx.listener(|this, _, _, cx| this.read_agents(cx))));
        let card = view::card(
            look,
            "agent-setup",
            words::get("agents.title"),
            Some(labelled(refresh, Role::Button, words::get("agents.refresh")).into_any_element()),
            rows,
        );
        labelled(card, Role::Region, words::get("agents.title"))
    }

    fn agent_row(&self, row: &HarnessSetup, look: &Look, cx: &mut Context<Self>) -> AnyElement {
        let account_agent = agents::uses_account_sign_in(&row.harness);
        let installed = if row.installing { "agents.installing" } else if row.installed { "agents.installed" } else { "agents.not_installed" };
        let account = if row.signing_in { "agents.signing_in" } else if row.signed_in.is_some() { "agents.signed_in" } else { "agents.signed_out" };
        let (action, label, available) = if row.installed {
            let act = if account_agent { Action::SignInAccount } else { Action::SignIn };
            (act, "agents.sign_in", !row.signing_in)
        } else {
            (Action::Install, "agents.install", row.installer.is_some() && !row.installing)
        };
        let enabled = available && self.agents.task.is_none() && self.agents.read_failed.is_none();
        let name = row.harness.clone();
        let face = button(look, "agent-action", label, enabled)
            .when(enabled, |face| face.on_click(cx.listener(move |this, _, _, cx| {
                this.change_agents(Some((name.clone(), action)), cx);
            })));
        let failure = self.agents.action_failed.as_ref()
            .filter(|(name, _)| *name == row.harness)
            .map(|(_, why)| why)
            .or(row.why.as_ref());

        div()
            .id(SharedString::from(row.harness.clone()))
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_2))
            .child(div().flex().items_center().gap(look.length(token::SPACE_3))
                .child(div().flex_1().child(row.harness.clone()))
                .child(status(look, "agent-install-state", installed, row.installed, row.installing))
                .child(status(look, "agent-account-state", account, row.signed_in.is_some(), row.signing_in))
                .child(labelled(face, Role::Button, words::get(label))))
            .when(account_agent && !row.installed, |row| row.child(div().text_color(look.color(token::FG_MUTED)).child(words::get("agents.install_unavailable"))))
            .when_some(failure, |row, why| row.child(view::refusal(look, why.clone())))
            .into_any_element()
    }
}

fn status(look: &Look, id: &'static str, label: &'static str, positive: bool, busy: bool) -> impl IntoElement {
    let (glyph, colour) = if busy {
        ("loader-circle", token::STATUS_RUNNING)
    } else if positive {
        ("circle-check", token::STATUS_COMPLETED_SUCCESS)
    } else {
        ("circle-dashed", token::FG_SUBTLE)
    };
    let text = words::get(label);
    let mark = div().id(id).child(icon(look, glyph, look.color(colour))).tooltip(tip(text));
    labelled(mark, Role::Status, text)
}

fn button(look: &Look, id: &'static str, label: &'static str, enabled: bool) -> gpui::Stateful<gpui::Div> {
    let hover = look.color(token::BG_HOVER);
    let colour = if enabled { token::FG_DEFAULT } else { token::FG_MUTED };
    div().id(id)
        .px(look.length(token::SPACE_2))
        .py(look.length(token::SPACE_1))
        .rounded(look.length(token::RADIUS_SM))
        .text_color(look.color(colour))
        .when(enabled, |face| face.cursor_pointer().hover(move |style| style.bg(hover)))
        .child(words::get(label))
}
