//! Fixture planning conversation. Only approval hands work to the crew.

use gpui::{div, img, svg, prelude::*, Context, Div, Focusable, KeyDownEvent, Window};
use gpui_component::{Selectable,button::{Button, ButtonVariants}, input::{Input, Textarea}};

use gpui_component::menu::{DropdownMenu, PopupMenuItem};

use super::{words, Onboarding, Post, Route};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Stage {
    Scope,
    Checks,
    Environment,
    Checking,
    Approval,
    Revision,
}

#[derive(Clone)]
pub(super) struct Plan {
    pub(super) stage: Stage,
    pub(super) brief: String,
    history: Vec<(bool, String)>,
    pub(super) primary_repo: String,
    pub(super) repositories: Vec<String>,
    pub(super) rounds: u8,
    pub(super) environment: Environment,
    pub(super) revision: u32,
    pub(super) context: Vec<std::path::PathBuf>,
    excluded: Vec<String>,
    pub(super) revision_note: Option<String>,
    draft_open: bool,
    checks_open: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Environment {
    Hold,
    Skip,
    Configure,
}

impl Plan {
    pub(super) fn title(&self) -> String {
        words::get("kickoff.fixture_title").replace("{repository}", &self.primary_repo)
    }

    pub(super) fn short_id(&self) -> String {
        let environment = match self.environment {
            Environment::Hold => 0,
            Environment::Skip => 1,
            Environment::Configure => 2,
        };
        let hash = self.brief.bytes().chain(self.revision.to_le_bytes())
            .chain([self.rounds, environment])
            .chain(self.repositories.iter().flat_map(|repo| repo.bytes().chain([0])))
            .chain(self.revision_note.iter().flat_map(|note| note.bytes()))
            .chain(self.context.iter().flat_map(|path| path.as_os_str().as_encoded_bytes().iter().copied().chain([0])))
            .fold(2_166_136_261u32, |hash, byte| (hash ^ u32::from(byte)).wrapping_mul(16_777_619));
        format!("{:07x}", hash & 0x0fff_ffff)
    }
}

impl Stage {
    fn copy(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Scope => ("kickoff.scope_phase", "kickoff.scope", "kickoff.scope_reply"),
            Self::Checks => ("kickoff.checks_phase", "kickoff.checks", "kickoff.checks_reply"),
            Self::Environment => ("kickoff.environment_phase", "kickoff.environment", "kickoff.environment_reply"),
            Self::Checking => ("kickoff.checking_phase", "kickoff.checking", "kickoff.checking_reply"),
            Self::Approval => ("kickoff.approval_phase", "kickoff.approval", "kickoff.approval_reply"),
            Self::Revision => ("kickoff.revision_phase", "kickoff.request_changes", "kickoff.revision_reply"),
        }
    }
}

impl Onboarding {
    pub(super) fn can_kickoff(&self) -> bool {
        self.voyage.as_ref().is_none_or(|voyage| voyage.stopped || voyage.decision.is_some())
    }

    pub(super) fn begin_kickoff(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let brief = self.kickoff_request.read(cx).value().trim().to_owned();
        let repositories = self.repositories.iter().filter(|repo| !self.kickoff_excluded.contains(&repo.name))
            .map(|repo| repo.name.clone()).collect::<Vec<_>>();
        let Some(primary_repo) = repositories.first().cloned() else { return };
        if brief.is_empty() { return; }
        self.kickoff_plan = Some(Plan {
            stage: Stage::Scope, history: vec![(true, brief.clone()), (false, words::get(Stage::Scope.copy().2).to_owned())],
            brief, primary_repo, repositories, rounds: 3, environment: Environment::Hold,
            revision: 1, context: self.kickoff_context.clone(), excluded: Vec::new(), revision_note: None, draft_open: false, checks_open: false,
        });
        cx.notify();
    }

    pub(super) fn answer_kickoff(&mut self, choice: &'static str, cx: &mut Context<Self>) {
        let Some(plan) = &mut self.kickoff_plan else { return };
        let next = match plan.stage {
            Stage::Scope => {
                if choice == "kickoff.selected_repo" || choice == "kickoff.first_two" {
                    let limit = if choice == "kickoff.first_two" { 2 } else { 1 };
                    if plan.repositories.len() > limit {
                        plan.excluded = plan.repositories.split_off(limit);
                    }
                }
                Stage::Checks
            }
            Stage::Checks => {
                if choice == "kickoff.two_rounds" {
                    plan.rounds = 2;
                }
                Stage::Environment
            }
            Stage::Environment => {
                plan.environment = match choice {
                    "kickoff.skip" => Environment::Skip,
                    "kickoff.set_host" => Environment::Configure,
                    _ => Environment::Hold,
                };
                Stage::Checking
            }
            Stage::Checking => Stage::Approval,
            Stage::Approval | Stage::Revision => return,
        };
        plan.history.push((true, words::get(choice).to_owned()));
        plan.history.push((false, words::get(next.copy().2).to_owned()));
        plan.stage = next;
        self.kickoff_thread_scroll.scroll_to_bottom();
        if next == Stage::Checking {
            self.run_kickoff_checks(cx);
        }
        cx.notify();
    }

    fn run_kickoff_checks(&mut self, cx: &mut Context<Self>) {
        if cx.reduce_motion() {
            self.finish_kickoff_checks(cx);
        } else {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(std::time::Duration::from_millis(600)).await;
                let _ = this.update(cx, |this, cx| this.finish_kickoff_checks(cx));
            }).detach();
        }
        cx.notify();
    }

    fn finish_kickoff_checks(&mut self, cx: &mut Context<Self>) {
        if let Some(plan) = self.kickoff_plan.as_mut().filter(|plan| plan.stage == Stage::Checking) {
            plan.stage = Stage::Approval;
            plan.history.push((false, words::get(Stage::Approval.copy().2).to_owned()));
            self.kickoff_thread_scroll.scroll_to_bottom();
            cx.notify();
        }
    }

    fn send_kickoff_message(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let message = self.kickoff_reply.read(cx).value().trim().to_owned();
        if let Some(plan) = self.kickoff_plan.as_mut().filter(|_| !message.is_empty()) {
            plan.history.push((true, message.clone()));
            let revising = plan.stage == Stage::Revision;
            if revising {
                plan.revision_note = Some(message);
                plan.revision += 1;
                plan.stage = Stage::Checking;
                plan.history.push((false, words::get("kickoff.checking_reply").to_owned()));
            } else {
                plan.history.push((false, words::get("kickoff.reply_ack").to_owned()));
            }
            self.kickoff_thread_scroll.scroll_to_bottom();
            self.kickoff_reply.update(cx, |input, cx| input.set_value("", window, cx));
            if revising {
                self.run_kickoff_checks(cx);
            }
            cx.notify();
        }
    }

    fn pick_kickoff_context(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let selected = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true, directories: false, multiple: true, prompt: None,
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = selected.await else { return };
            let _ = this.update(cx, |this, cx| {
                for path in paths {
                    if !this.kickoff_context.contains(&path) {
                        this.kickoff_context.push(path);
                    }
                }
                cx.notify();
            });
        }).detach();
    }

    pub(super) fn first_voyage_setup(&self, cx: &mut Context<Self>) -> Div {
        let look = &self.look;
        div().flex().flex_col().gap(look.length("panel-gap"))
            .child(self.card().child(div().flex().flex_wrap().items_center().justify_between().gap(look.length("item-gap"))
                .child(div().font_family("Voyage Label").font_weight(look.weight("title-weight")).child(words::get("setup.describe_first_voyage")))
                .child(div().flex().flex_wrap().gap(look.length("item-gap")).items_center()
                    .child(div().text_size(look.length("label-text")).font_family("Fragment Mono")
                        .text_color(look.color("on-surface-variant")).child(words::get("kickoff.target_repo")))
                    .when_some(self.repositories.get(self.repo), |row, selected| {
                        let names: Vec<_> = self.repositories.iter().map(|repo| repo.name.clone()).collect();
                        let current = self.repo;
                        let view = cx.entity().downgrade();
                        let label = format!("{} {}", words::get("kickoff.target_repo"), selected.name);
                        let menu = Button::new("setup.first-voyage-repo").accessibility_label(label.clone())
                            .child(div().flex().items_center().gap(look.length("item-gap"))
                                .font_family("Fragment Mono").text_size(look.length("label-text"))
                                .child(selected.name.clone())
                                .child(svg().path(crate::assets::icon_path("chevron-down")).size(look.length("page-glyph-size")).text_color(look.color("on-surface-variant"))))
                            .dropdown_menu(move |menu, _, _| {
                                names.iter().cloned().enumerate().fold(menu, |menu, (index, name)| {
                                    let view = view.clone();
                                    menu.item(PopupMenuItem::new(name).checked(index == current).on_click(move |_, _, cx| {
                                        let _ = view.update(cx, |this, cx| {
                                            this.repo = index;
                                            cx.notify();
                                        });
                                    }))
                                })
                            });
                        row.child(super::labelled(div().id("setup.target-selector").child(menu), gpui::Role::Button, label))
                    })))
                .child(div().rounded(look.length("item-radius")).border(look.length("hairline")).border_color(look.color("outline-variant"))
                    .bg(look.color("surface-dim")).child(Textarea::new(&self.kickoff_request).appearance(false).h(look.length("setup-voyage-prompt-height"))))
                .child(crate::chartroom::list_row(look).flex_wrap().justify_between().border(look.length("hairline")).border_color(look.color("outline-variant"))
                    .child(div().min_w_0().text_color(look.color("on-surface-variant")).font_family("Fragment Mono").text_size(look.length("label-text"))
                        .child(words::get(if self.has_setup_landing_policy() && self.policy_confirmed { "kickoff.applied_rules" } else { "kickoff.no_confirmed_policy" })))
                    .child(self.source_link("setup.project_settings", words::get("kickoff.edit_settings").to_owned(), cx, |this, window, cx| {
                        this.go(Route::ProjectSettings, window, cx)
                    })))
                .child(div().flex().justify_between()
                    .child(self.action("onboarding.back", true, false, cx, |this, window, cx| this.go(Route::SetupSitting, window, cx)))
                    .child(self.action("onboarding.start_voyage", !self.repositories.is_empty() && !self.kickoff_request.read(cx).value().trim().is_empty(), true, cx, |this, window, cx| {
                        if let Some(repo) = this.repositories.get(this.repo) {
                            this.kickoff_excluded = this.repositories.iter().filter(|candidate| candidate.name != repo.name)
                                .map(|repo| repo.name.clone()).collect();
                        }
                        this.go(Route::Compose, window, cx);
                    }))))

    }

    pub(super) fn kickoff(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let look = &self.look;
        let title = |text: &'static str| div().font_weight(look.weight("title-weight"))
            .text_size(look.length("title-text")).child(words::get(text));
        let quiet = |text: &'static str| div().text_color(look.color("on-surface-variant")).child(words::get(text));
        let card = || self.card().min_w_0();
        let master = div().flex().items_center().gap(look.length("rail-padding"))
            .pb(look.length("panel-gap")).border_b(look.length("hairline")).border_color(look.color("outline-variant"))
            .child(self.action("onboarding.voyages", true, false, cx, |this, window, cx| this.go(Route::Voyages, window, cx)))
            .child(words::get("onboarding.new_voyage"));
        let Some(plan) = &self.kickoff_plan else {
            let chips = self.repositories.iter().map(|repo| {
                let name = repo.name.clone();
                let selected = !self.kickoff_excluded.contains(&name);
                Button::new(format!("kickoff.repo.{name}")).ghost().selected(selected)
                    .h(look.length("rail-update-action")).rounded(look.length("pill-radius"))
                    .accessibility_label(name.clone()).border(look.length("hairline"))
                    .border_color(look.color(if selected { "sitting-border" } else { "outline-variant" }))
                    .bg(look.color(if selected { "primary-container" } else { "surface-container-low" }))
                    .child(div().flex().items_center().gap(look.length("caption-gap"))
                        .font_family("Fragment Mono").text_size(look.length("label-text"))
                        .text_color(look.color(if selected { "on-primary-container" } else { "on-surface-variant" }))
                        .when(selected, |chip| chip.child(svg().path(crate::assets::icon_path("check"))
                            .size(look.length("page-glyph-size")).text_color(look.color("primary"))))
                        .child(name.clone()))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !this.kickoff_excluded.remove(&name) {
                            this.kickoff_excluded.insert(name.clone());
                        }
                        cx.notify();
                    }))
            });
            return div().flex().flex_col().gap(look.length("panel-gap")).child(master)
                .child(div().max_w(look.length("kickoff-entry-width")).w_full().mx_auto().pt(((window.viewport_size().height - look.length("kickoff-entry-reserve")) / 2.)
                    .max(look.length("rail-padding")))
                    .flex().flex_col().gap(look.length("panel-gap"))
                    .child(div().flex().items_center().gap(look.length("rail-padding"))
                        .child(img(self.crew[0].clone()).size(look.length("kickoff-avatar")).rounded(look.length("pill-radius")))
                        .child(div().child(quiet("kickoff.planning").text_color(look.color("secondary"))
                            .font_family("Fragment Mono").text_size(look.length("label-text")))
                            .child(title("kickoff.prompt").text_size(look.length("header-padding")))))
                    .child(card().id("kickoff.compose").child(Textarea::new(&self.kickoff_request).h(look.length("kickoff-prompt-height")).appearance(false))
                        .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                            if event.keystroke.modifiers.platform && event.keystroke.key == "enter" {
                                this.begin_kickoff(window, cx);
                                cx.stop_propagation();
                            }
                        }))
                        .child(div().flex().flex_col().items_start().gap(look.length("item-gap"))
                            .border_t(look.length("hairline")).border_color(look.color("outline-variant")).pt(look.length("rail-padding"))
                            .child(div().flex().flex_wrap().items_center().gap(look.length("caption-gap"))
                                .child(format!("{} {} (main):", words::get("kickoff.in"), self.project.read(cx).value()))
                                .children(chips))
                            .child(div().flex().gap(look.length("item-gap"))
                                .child(self.action("kickoff.context", true, false, cx, Self::pick_kickoff_context))
                                .child(self.action("kickoff.talk", !self.kickoff_request.read(cx).value().trim().is_empty() && self.repositories.iter().any(|repo| !self.kickoff_excluded.contains(&repo.name)), true, cx, Self::begin_kickoff))))
                        .children(self.kickoff_context.iter().map(|path| crate::chartroom::list_row(look)
                            .child(path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned()))))
                    .child(quiet("kickoff.defaults").font_family("Fragment Mono").text_size(look.length("label-text"))));
        };
        let (eyebrow, heading, _) = plan.stage.copy();
        let chat = card().w(gpui::relative(0.405)).flex_none()
            .h((window.viewport_size().height - look.length("kickoff-workbench-offset"))
                .max(look.length("kickoff-thread-height")))
            .child(div().flex().gap(look.length("item-gap"))
                .child(img(self.crew[0].clone()).size(look.length("mark-size")).rounded(look.length("pill-radius")))
                .child(div().min_w_0().child(title("onboarding.first_mate")).child(quiet(match plan.stage {
                    Stage::Scope => "kickoff.three_items", Stage::Checks => "kickoff.two_items",
                    Stage::Environment => "kickoff.one_item", Stage::Checking => "kickoff.checking_thread",
                    Stage::Approval => "kickoff.ready_thread", Stage::Revision => "kickoff.revision_phase",
                }).text_size(look.length("label-text")).font_family("Fragment Mono")
                    .text_color(look.color("secondary")))))
            .child(div().id("kickoff.messages").flex_1().min_h_0().flex().flex_col().gap(look.length("item-gap"))
                .overflow_y_scroll().track_scroll(&self.kickoff_thread_scroll).pt(look.length("rail-padding")).border_t(look.length("hairline"))
                .border_color(look.color("outline-variant"))
                .children(plan.history.iter().map(|(owner, message)| {
                    crate::chartroom::list_row(look).flex_col().items_start().w(gpui::relative(0.92)).flex_none()
                        .border(look.length("hairline")).border_color(look.color("outline-variant"))
                        .when(*owner, |row| row.self_end().bg(look.color("sitting-tint")).border_color(look.color("sitting-border")))
                        .child(div().font_family("Fragment Mono").text_size(look.length("label-text"))
                            .text_color(look.color(if *owner { "primary" } else { "secondary" }))
                            .child(words::get(if *owner { "kickoff.you" } else { "onboarding.first_mate" })))
                        .child(message.clone())
                })))
            .child(div().id("kickoff.reply").flex().gap(look.length("item-gap"))
                .border_t(look.length("hairline")).border_color(look.color("outline-variant")).pt(look.length("item-gap"))
                .child(div().flex_1().child(Input::new(&self.kickoff_reply)))
                .child(self.action("kickoff.send", true, true, cx, Self::send_kickoff_message))
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "enter" {
                        this.send_kickoff_message(window, cx);
                        cx.stop_propagation();
                    }
                })));
        let choices: &[&str] = match plan.stage {
            Stage::Scope if plan.repositories.len() > 2 => &["kickoff.first_two", "kickoff.all_repos"],
            Stage::Scope if plan.repositories.len() > 1 => &["kickoff.selected_repo", "kickoff.all_repos"],
            Stage::Scope => &["kickoff.selected_repo"],
            Stage::Checks => &["kickoff.three_rounds", "kickoff.two_rounds"],
            Stage::Environment => &["kickoff.hold", "kickoff.skip", "kickoff.set_host"],
            _ => &[],
        };
        let decision = div().flex_1().min_w_0().flex().flex_col().gap(look.length("rail-padding"))
            .when(plan.stage == Stage::Approval, |pane| pane.child(self.kickoff_approval(plan, cx)))
            .when(plan.stage != Stage::Approval, |pane| pane
            .child(card().child(div().flex().justify_between().items_center().gap(look.length("item-gap"))
                .child(title(heading))
                .children(match plan.stage {
                    Stage::Scope => Some("kickoff.item_one"), Stage::Checks => Some("kickoff.item_two"),
                    Stage::Environment => Some("kickoff.item_three"), _ => None,
                }.map(|key| div().flex_none().px(look.length("item-gap")).rounded(look.length("pill-radius"))
                    .bg(look.color("secondary-container")).text_color(look.color("secondary"))
                    .text_size(look.length("label-text")).child(words::get(key)))))
                .when(plan.stage == Stage::Scope, |card| card.child(plan.repositories.join(", ")))
                .when(plan.stage == Stage::Checks, |card| card.child(
                    crate::chartroom::list_row(look).flex_col().items_start()
                        .children(["kickoff.check_recovery", "kickoff.check_idempotency", "kickoff.check_uat"]
                            .into_iter().map(|key| div().child(format!("• {}", words::get(key)))))))
                .when(plan.stage == Stage::Environment, |card| card
                    .border_color(look.color("warning").opacity(0.5))
                    .child(crate::chartroom::list_row(look).flex_col().items_start()
                        .child(div().text_color(look.color("warning")).child(words::get("kickoff.blocked_check")))
                        .child(quiet("kickoff.environment_detail"))))
                .when(plan.stage == Stage::Checking, |card| card.child(quiet("kickoff.zero_passed"))
                    .child(self.kickoff_checks(plan, false)))
                .when(plan.stage == Stage::Revision, |card| card.child(quiet("kickoff.revision_reply")))
                .when(!choices.is_empty(), |card| card.child(div().flex().flex_wrap().gap(look.length("item-gap"))
                    .children(choices.iter().enumerate().map(|(index, &key)| {
                        if plan.stage == Stage::Scope && plan.repositories.len() > 1 {
                            let repos = if key == "kickoff.first_two" { &plan.repositories[..2] }
                                else if key == "kickoff.selected_repo" { &plan.repositories[..1] } else { &plan.repositories[..] };
                            let button = Button::new(key).label(format!("{} {}", words::get("kickoff.use_repos"), repos.join(", ")))
                                .accessibility_label(words::get(key))
                                .when(index == 0, |button| button.primary())
                                .on_click(cx.listener(move |this, _, _, cx| this.answer_kickoff(key, cx)));
                            return super::labelled(div().id(key).child(button), gpui::Role::Button, words::get(key)).into_any_element();
                        }
                        self.action(key, true, index == 0, cx, move |this, _, cx| this.answer_kickoff(key, cx))
                    })))
                    .child(quiet("kickoff.discuss_hint"))))
            .when(plan.stage != Stage::Approval, |column| column.child(crate::chartroom::list_row(look)
                .child(div().flex_1().child(words::get("kickoff.plan_so_far")))
                .child(self.action("kickoff.view_plan", true, false, cx, |this, _, cx| {
                    if let Some(plan) = &mut this.kickoff_plan {
                        plan.draft_open = !plan.draft_open;
                        cx.notify();
                    }
                })))));
        div().relative().flex().flex_col().gap(look.length("panel-gap")).child(master)
            .child(div().child(quiet(eyebrow).font_family("Fragment Mono").text_size(look.length("label-text"))
                .text_color(look.color("secondary")))
                .child(div().text_size(look.length("body-line")).font_weight(look.weight("title-weight")).child(plan.title())))
            .child(div().flex().items_start().gap(look.length("panel-gap")).child(chat).child(decision))
            .when(plan.draft_open && plan.stage != Stage::Approval, |page| page.child(
                gpui::deferred(div().id("kickoff.plan-drawer").absolute().right_0().top_0()
                    .h((window.viewport_size().height - look.length("header-padding")).max(look.length("kickoff-thread-height")))
                    .w(look.length("kickoff-drawer-width")).max_w_full().occlude().p(look.length("panel-gap"))
                    .border_l(look.length("hairline")).border_color(look.color("outline-variant"))
                    .bg(look.color("surface")).shadow(look.overlay_shadow()).flex().flex_col().gap(look.length("panel-gap"))
                    .overflow_y_scroll()
                    .on_mouse_down_out(cx.listener(|this, event: &gpui::MouseDownEvent, _, cx| {
                        if event.button == gpui::MouseButton::Left {
                            if let Some(plan) = &mut this.kickoff_plan {
                                plan.draft_open = false;
                                cx.notify();
                            }
                        }
                    }))
                    .child(div().flex().justify_between()
                        .child(title("kickoff.plan_so_far"))
                        .child(self.action("kickoff.close_plan", true, false, cx, |this, _, cx| {
                            if let Some(plan) = &mut this.kickoff_plan {
                                plan.draft_open = false;
                                cx.notify();
                            }
                        })))
                    .child(div().font_weight(look.weight("title-weight")).child(plan.title()))
                    .child(card().child(words::get("kickoff.objective")).child(plan.brief.clone())
                        .child(plan.repositories.join(", ")))
                    .child(self.kickoff_steps(plan, None)))))
    }

    fn kickoff_approval(&self, plan: &Plan, cx: &mut Context<Self>) -> Div {
        let look = &self.look;
        let chip = |text: String| div().px(look.length("item-gap")).py(look.length("caption-gap"))
            .rounded(look.length("item-radius")).bg(look.color("surface-container-high"))
            .font_family("Fragment Mono").text_size(look.length("label-text")).child(text);
        div().flex().flex_col().gap(look.length("rail-padding"))
            .child(self.card().bg(look.color("sitting-tint")).border_color(look.color("sitting-border"))
                .child(div().flex().justify_between().items_start().gap(look.length("item-gap"))
                    .child(div().font_weight(look.weight("title-weight")).text_size(look.length("title-text"))
                        .child(words::get("kickoff.approval")))
                    .child(chip(format!("{} {}", words::get("kickoff.revision_id"), plan.short_id()))))
                .child(plan.brief.clone())
                .children(plan.revision_note.clone()))
            .child(div().flex().flex_wrap().gap(look.length("item-gap"))
                .child(chip(format!("{} {}", words::get("kickoff.repos"), plan.repositories.join(", "))))
                .when(!plan.excluded.is_empty(), |row| row.child(chip(format!("{} {}",
                    words::get("kickoff.excludes"), plan.excluded.join(", ")))))
                .child(chip(words::get("kickoff.base").to_owned()))
                .child(chip(format!("{} {}", words::get("kickoff.rounds"), plan.rounds))))
            .children(plan.context.iter().map(|path| crate::chartroom::list_row(look)
                .child(path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned())))
            .child(self.card().gap(look.length("item-gap")).border_color(look.color("success").opacity(0.40))
                .child(div().flex().justify_between().items_center()
                    .child(div().text_color(look.color("success")).child(words::get("kickoff.checks_passed")))
                    .child(self.action(if plan.checks_open { "kickoff.hide_checks" } else { "kickoff.show_checks" },
                        true, false, cx, |this, _, cx| {
                            if let Some(plan) = &mut this.kickoff_plan {
                                plan.checks_open = !plan.checks_open;
                                cx.notify();
                            }
                        })))
                .when(plan.checks_open, |card| card.child(self.kickoff_checks(plan, true))))
            .child(self.kickoff_steps(plan, None))
            .when(!self.can_kickoff(), |panel| panel.child(words::get("kickoff.active_fixture")))
            .child(div().flex().flex_wrap().justify_end().gap(look.length("item-gap"))
                .child(self.action("kickoff.request_changes", true, false, cx, |this, window, cx| {
                    if let Some(plan) = &mut this.kickoff_plan {
                        plan.stage = Stage::Revision;
                        plan.history.push((false, words::get(Stage::Revision.copy().2).to_owned()));
                        this.kickoff_thread_scroll.scroll_to_bottom();
                    }
                    this.kickoff_reply.read(cx).focus_handle(cx).focus(window, cx);
                    cx.notify();
                }))
                .child(self.action("kickoff.approve", self.can_kickoff(), true, cx, Self::start_voyage)))
    }

    pub(super) fn kickoff_transition_panel(&self) -> Option<impl IntoElement> {
        let voyage = self.voyage.as_ref().filter(|_| self.kickoff_transition.is_some() && *self.route.current() == Route::Voyage)?;
        let look = &self.look;
        Some(div().id("kickoff.transition").absolute().inset_0().occlude()
            .bg(look.color("surface-dim").opacity(0.86)).flex().items_center().justify_center()
            .child(self.card().w(look.length("kickoff-drawer-width")).max_w_full()
                .child(div().text_color(look.color("primary")).child(words::get("kickoff.locking")))
                .child(div().font_weight(look.weight("title-weight")).text_size(look.length("title-text"))
                    .child(voyage.title.clone()))
                .child(words::get("kickoff.launching"))))
    }

    pub(super) fn kickoff_receipt(&self, plan: &Plan, voyage: &super::Voyage, cx: &mut Context<Self>) -> Div {
        let look = &self.look;
        let disabled = voyage.disabled_assignment(&self.post_enabled);
        let (post, activity) = if let Some(post) = disabled {
            (post, "kickoff.enable_post")
        } else if voyage.completed_steps > super::Post::Carpenter.index() && !voyage.uat_held() {
            (super::Post::Surveyor, "kickoff.surveyor_activity")
        } else {
            (super::Post::Carpenter, "kickoff.carpenter_activity")
        };
        let (state, tone) = self.crew_state(post);
        div().flex().flex_col().gap(look.length("item-gap"))
            .child(self.card().flex_row().items_center().gap(look.length("item-gap"))
                .border_color(look.color(tone).opacity(0.38))
                .child(img(self.crew[post.index()].clone()).size(look.length("mark-size")).rounded(look.length("pill-radius")))
                .child(div().flex_1().min_w_0()
                    .child(self.action(post.words().0, true, false, cx, move |this, window, cx| {
                        this.go(Route::Post(post), window, cx);
                    }))
                    .child(div().text_size(look.length("label-text")).text_color(look.color("on-surface-variant"))
                        .child(format!("{} · {}", words::get(activity), voyage.repo))))
                .child(div().px(look.length("item-gap")).rounded(look.length("pill-radius"))
                    .bg(look.color("surface-container-high")).text_color(look.color(tone)).child(words::get(state))))
            .child(self.kickoff_steps(plan, Some(voyage)))
            .when(voyage.uat_held(), |card| card.child(
                self.action("kickoff.confirm_staging", true, false, cx, |this, _, cx| {
                    if let Some(voyage) = &mut this.voyage {
                        voyage.staging_confirmed = true;
                        if voyage.completed_steps == super::Post::Surveyor.index() {
                            this.run_crew(cx);
                        }
                        cx.notify();
                    }
                })))
    }

    pub(super) fn kickoff_steps(&self, plan: &Plan, voyage: Option<&super::Voyage>) -> Div {
        let look = &self.look;
        div().flex().flex_col().gap(look.length("item-gap"))
            .children([
                ("kickoff.step_one", "kickoff.step_one_detail"),
                ("kickoff.step_two", "kickoff.step_two_detail"),
                ("kickoff.step_three", "kickoff.step_three_detail"),
            ].into_iter().enumerate().map(|(index, (step, detail))| {
                let (status, tone) = match (index, plan.environment) {
                    _ if voyage.and_then(|v| v.disabled_assignment(&self.post_enabled)).is_some_and(|post| post.index() == index)
                        => ("kickoff.post_paused", "warning"),
                    (0, _) if voyage.is_some_and(|voyage| voyage.staging_confirmed) => ("onboarding.done", "success"),
                    (1, _) if voyage.is_some_and(|voyage| voyage.completed_steps == 1 && !voyage.stopped)
                        => ("kickoff.running", "success"),
                    (1, _) if voyage.is_some_and(|voyage| voyage.completed_steps > 1) => ("onboarding.done", "success"),
                    (0, Environment::Hold) => ("kickoff.gate", "secondary"),
                    (2, _) if voyage.is_some_and(super::Voyage::change_holds_uat) => ("plan_change.held", "warning"),
                    (2, Environment::Hold) if voyage.is_none_or(|voyage| voyage.uat_held()) => ("kickoff.held", "warning"),
                    (2, Environment::Skip) => ("kickoff.skipped", "on-surface-variant"),
                    _ => ("kickoff.starts", "success"),
                };
                self.card().gap(look.length("item-gap"))
                    .child(div().flex().flex_wrap().items_center().gap(look.length("item-gap"))
                        .child(div().text_color(look.color(tone)).text_size(look.length("label-text"))
                            .child(format!("{} {}", words::get("kickoff.step"), index + 1)))
                        .child(div().flex_1().font_weight(look.weight("title-weight")).child(words::get(step)))
                        .child(div().text_color(look.color(tone)).child(words::get(status))))
                    .child(div().text_color(look.color("on-surface-variant")).child(words::get(detail)))
                    .when(index == Post::Surveyor.index(), |step| step.children(plan.revision_note.clone()))
                    .when(index == 1, |card| card
                        .child(crate::chartroom::list_row(look).child(words::get("kickoff.recovery_evidence")))
                        .child(div().text_size(look.length("label-text")).text_color(look.color("secondary"))
                            .child(words::get("kickoff.assigned_carpenter"))))
            }))
    }

    fn kickoff_checks(&self, plan: &Plan, passed: bool) -> Div {
        let look = &self.look;
        div().flex().flex_col().gap(look.length("caption-gap"))
            .children(["kickoff.check_recovery", "kickoff.check_idempotency", "kickoff.check_replay", "kickoff.check_uat"]
                .into_iter().enumerate().map(|(index, key)| crate::chartroom::list_row(look)
                    .child(div().flex_1().child(words::get(key)))
                    .child(words::get(if index == 3 && matches!(plan.environment, Environment::Hold) {
                        "kickoff.held"
                    } else if index == 3 && matches!(plan.environment, Environment::Skip) {
                        "kickoff.skipped"
                    } else if passed { "kickoff.passed" } else if plan.stage == Stage::Checking {
                        if index == 0 { "kickoff.running" } else { "kickoff.queued" }
                    } else { "kickoff.required" }))))
    }
}
