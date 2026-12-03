//! The ask on the Needs you card for one pull request whose Ask me checks wait for his OK (`WaitingSource::CheckAsk`,
//! `ipc::CheckAsk`, `docs/concepts/pull-review.md`, Ask me): the card heads it with its kind and the PR, and this draws a
//! line on what waits, each check as a row he ticks, ticked to start, and Run N and Skip. Run sends the ticked ids and
//! Fleet skips the rest; Skip skips every one. A press takes the ask off the card at once; a refusal brings it back with
//! Fleet's reason under the buttons.

use gpui::{div, prelude::*, AnyElement, Context, Role, SharedString, Toggled, Window};
use ipc::{AskedCheck, CheckAsk, RunAskedChecks, SkipAskedChecks, WaitingSource};

use super::acts::{button, refusal, Tone};
use super::rows::{glyph, mono, tip, Size};
use super::JobView;
use crate::labels::labelled;
use crate::look::{token, Look};

pub(super) const RUN_ASKED: &str = "/review_checks/run_asked";
pub(super) const SKIP_ASKED: &str = "/review_checks/skip_asked";

/// The card's question: the PR and its title.
pub(super) fn head_said(card: &CheckAsk) -> String {
    format!("PR #{} \u{b7} {}", card.number, card.title)
}

/// Where a check applies, as its row says it: its globs, or All files.
fn scope_said(check: &AskedCheck) -> String {
    if check.scope.paths.is_empty() {
        "All files".to_string()
    } else {
        check.scope.paths.join(", ")
    }
}

/// The key a check's tick is held under: its item, then the check's id.
fn key_of(item: &str, check: &str) -> String {
    format!("{item}|{check}")
}

impl JobView {
    /// The card an item holds, off the Job's record.
    fn check_ask_of<'a>(&self, id: &str, item: &str, cx: &'a gpui::App) -> Option<&'a CheckAsk> {
        self.record(id, cx)?.waiting_for.iter().find(|one| one.id == item && one.source == WaitingSource::CheckAsk)?.check_ask.as_ref()
    }

    /// The ids of the card's checks still ticked, in its order.
    fn ticked(&self, id: &SharedString, item: &str, card: &CheckAsk) -> Vec<String> {
        let unticked = self.dock_of(id).map(|dock| &dock.check_unticked);
        card.checks.iter().filter(|one| !unticked.is_some_and(|off| off.contains(&key_of(item, &one.id)))).map(|one| one.id.clone()).collect()
    }

    /// The ask's answers on the Needs you card, under its kind and the PR as its question: what waits, each check as a
    /// row he ticks, and Run N and Skip. None where the item carries no card.
    pub(super) fn check_ask_answers(&self, job: &str, item: &str, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let card = self.check_ask_of(job, item, cx)?;
        let id = SharedString::from(job.to_string());
        let said = if card.merge_held { "These checks wait for your OK. The merge waits for your answer." } else { "These checks wait for your OK." };
        let line = labelled(
            div().id(SharedString::from(format!("check-ask-line:{item}"))).text_size(look.length(token::TEXT_SM)).line_height(look.length(token::LEADING_SM)).text_color(look.color(token::FG_MUTED)).child(SharedString::from(said)),
            Role::Status,
            said,
        );
        let ticked = self.ticked(&id, item, card);
        let rows: Vec<AnyElement> = card.checks.iter().map(|one| self.asked_check(&id, item, one, ticked.contains(&one.id), look, cx)).collect();
        let said_key = format!("check-ask:{item}");
        let refused = self.dock_of(&id).and_then(|dock| dock.said.get(&said_key).cloned());
        Some(
            div()
                .id(SharedString::from(format!("check-ask:{item}")))
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_3))
                .child(line)
                .child(labelled(div().id(SharedString::from(format!("check-ask-list:{item}"))).flex().flex_col().children(rows), Role::List, "Checks to run"))
                .child(self.check_ask_acts(&id, item, card, ticked, look, cx))
                .children(refused.map(|why| refusal(look, &said_key, why)))
                .into_any_element(),
        )
    }

    /// One check as a row he ticks: its box, name, model, files, and Blocking where it blocks.
    fn asked_check(&self, id: &SharedString, item: &str, one: &AskedCheck, on: bool, look: &Look, cx: &Context<Self>) -> AnyElement {
        let key = key_of(item, &one.id);
        let ink = if on { look.color(token::ACCENT) } else { look.color(token::FG_MUTED) };
        let quiet = |word: String| crate::card::press::chip(word, look.color(token::FG_MUTED), look.color(token::BG_SUNKEN), look);
        let model = div().id(SharedString::from(format!("check-ask-model:{key}"))).flex_none().child(quiet(super::subagent_read::model_said(&one.model))).tooltip(tip("The model it runs on"));
        let scope = scope_said(one);
        let files = div()
            .id(SharedString::from(format!("check-ask-files:{key}")))
            .flex_none()
            .font_family(mono(look))
            .text_size(look.length(token::TEXT_XS))
            .line_height(look.length(token::LEADING_SM))
            .text_color(look.color(token::FG_MUTED))
            .child(SharedString::from(scope.clone()))
            .tooltip(tip("Runs only when the PR changes one of these files"));
        let blocking = one.blocking.then(|| {
            div()
                .id(SharedString::from(format!("check-ask-blocking:{key}")))
                .flex_none()
                .child(crate::card::press::chip("Blocking", look.color(token::STATUS_COMPLETED_FAILED), look.color(token::STATUS_COMPLETED_FAILED_BG), look))
                .tooltip(tip("Holds the merge until you run or skip it"))
        });
        let (job, toggled) = (id.clone(), key.clone());
        let row = div()
            .id(SharedString::from(format!("check-ask-row:{key}")))
            .flex()
            .items_start()
            .gap(look.length(token::SPACE_2))
            .px(look.length(token::SPACE_2))
            .py(look.length(token::SPACE_2))
            .rounded(look.length(token::RADIUS_MD))
            .border_t(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_SUBTLE))
            .cursor_pointer()
            .hover(|style| style.bg(look.color(token::BG_HOVER)))
            .tab_index(0)
            .focus_visible(|style| style.bg(look.color(token::BG_HOVER)))
            .aria_toggled(if on { Toggled::True } else { Toggled::False })
            .on_click(cx.listener(move |this, _, _, cx| this.tick_asked(&job, &toggled, cx)))
            .child(div().flex_none().flex().items_center().h(look.length(token::LEADING_SM)).child(glyph(look, if on { "square-check" } else { "square" }, Size::Small, ink)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(look.length(token::SPACE_1))
                    .child(div().text_size(look.length(token::TEXT_SM)).line_height(look.length(token::LEADING_SM)).text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(one.name.clone())))
                    // The chips and the files go under the name, so a narrow card keeps the name whole.
                    .child(div().flex().flex_wrap().items_center().gap(look.length(token::SPACE_2)).child(model).child(files).children(blocking)),
            );
        let name = format!("{}, {}, {scope}{}", one.name, super::subagent_read::model_said(&one.model), if one.blocking { ", Blocking" } else { "" });
        labelled(row, Role::CheckBox, name).into_any_element()
    }

    /// Run N, which runs the ticked checks and skips the rest, and Skip, which skips every one.
    fn check_ask_acts(&self, id: &SharedString, item: &str, card: &CheckAsk, ticked: Vec<String>, look: &Look, cx: &Context<Self>) -> AnyElement {
        let can = !ticked.is_empty();
        let run_said = format!("Run {}", ticked.len());
        let (job, at, repository, number) = (id.clone(), item.to_string(), card.repository.clone(), card.number);
        let run = labelled(
            button(look, SharedString::from(format!("check-ask-run:{item}")), &run_said, Tone::Primary, false, None, can)
                .when(can, |press| press.tab_index(0))
                .focus_visible(|style| style.border_color(look.color(token::FG_DEFAULT)))
                .tooltip(tip("Runs the ticked checks and skips the rest"))
                .when(can, |press| {
                    press.on_click(cx.listener(move |this, _, window, cx| {
                        let body = ipc::encode(&RunAskedChecks { repository: repository.clone(), number, tools: ticked.clone() }).map_err(|why| format!("{why:?}"));
                        this.answer_check_ask(&job, &at, RUN_ASKED, body, window, cx);
                    }))
                }),
            Role::Button,
            run_said.clone(),
        );
        let (job, at, repository) = (id.clone(), item.to_string(), card.repository.clone());
        let skip = labelled(
            button(look, SharedString::from(format!("check-ask-skip:{item}")), "Skip", Tone::Secondary, false, None, true)
                .tab_index(0)
                .focus_visible(|style| style.border_color(look.color(token::FG_DEFAULT)))
                .tooltip(tip("Skips every check here"))
                .on_click(cx.listener(move |this, _, window, cx| {
                    let body = ipc::encode(&SkipAskedChecks { repository: repository.clone(), number, tools: None }).map_err(|why| format!("{why:?}"));
                    this.answer_check_ask(&job, &at, SKIP_ASKED, body, window, cx);
                })),
            Role::Button,
            "Skip",
        );
        div().flex().flex_wrap().gap(look.length(token::SPACE_2)).child(run).child(skip).into_any_element()
    }

    /// A check's row pressed, or Space on it: ticked becomes unticked, and back.
    fn tick_asked(&mut self, job: &SharedString, key: &str, cx: &mut Context<Self>) {
        if let Some(page) = self.pages.get_mut(job) {
            if !page.dock.check_unticked.remove(key) {
                page.dock.check_unticked.insert(key.to_string());
            }
        }
        cx.notify();
    }

    /// Run or Skip pressed: the ask leaves the card now and the act goes; a refusal brings it back with Fleet's reason.
    fn answer_check_ask(&mut self, job: &SharedString, item: &str, route: &'static str, body: Result<String, String>, window: &mut Window, cx: &mut Context<Self>) {
        let said_key = format!("check-ask:{item}");
        if let Some(page) = self.pages.get_mut(job) {
            page.dock.hidden.insert(item.to_string());
            page.dock.said.remove(&said_key);
        }
        let (back, item) = (job.clone(), item.to_string());
        self.post_with(
            job.clone(),
            route,
            body,
            move |this, why, cx| {
                if let Some(page) = this.pages.get_mut(&back) {
                    page.dock.hidden.remove(&item);
                    page.dock.said.insert(said_key, why);
                }
                cx.notify();
            },
            window,
            cx,
        );
        cx.notify();
    }

    /// Mock data: Fleet takes the answer as it does, and the ask leaves the Job's waiting items.
    pub(super) fn mock_check_asked(&mut self, job: &SharedString, route: &str, body: Result<String, String>, cx: &mut Context<Self>) {
        let Ok(body) = body else { return };
        #[cfg(test)]
        self.mock_posted.push((route.to_string(), body.clone()));
        let pull = if route == RUN_ASKED {
            ipc::decode::<RunAskedChecks>("RunAskedChecks", body.as_bytes()).ok().map(|one| (one.repository, one.number))
        } else {
            ipc::decode::<SkipAskedChecks>("SkipAskedChecks", body.as_bytes()).ok().map(|one| (one.repository, one.number))
        };
        let Some((repository, number)) = pull else { return };
        self.list.update(cx, |list, cx| list.mock_unasked(job, &format!("check_ask:{repository}#{number}"), cx));
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const JOB: &str = "mock-02";
    const ITEM: &str = "check_ask:armada#212";

    /// The Ask me Job on screen with its card the only ask, so the Needs you card shows it.
    fn on_screen(cx: &mut gpui::TestAppContext) -> (gpui::Entity<JobView>, &mut gpui::VisualTestContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            crate::look::init(cx);
        });
        let mut jobs = crate::mock::jobs("check-ask").expect("the fixture decodes");
        jobs.iter_mut().find(|job| job.id.as_str() == JOB).expect("the scenario holds the Job").waiting_for.retain(|one| one.source == WaitingSource::CheckAsk);
        let threads = crate::mock::threads("check-ask").expect("the threads decode");
        let list = cx.new(|cx| crate::jobs::JobsList::mock(&jobs, cx));
        let (view, cx) = cx.add_window_view({
            let list = list.clone();
            move |window, cx| JobView::new(list, Some(threads), window, cx)
        });
        cx.simulate_resize(gpui::size(gpui::px(1400.), gpui::px(1200.)));
        list.update(cx, |list, cx| list.open(JOB.into(), cx));
        fresh(cx);
        (view, cx)
    }

    fn fresh(cx: &mut gpui::VisualTestContext) {
        super::super::parts_fold::redraw(cx);
        cx.update(|_, cx| cx.set_global(crate::labels::LabelBook::default()));
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    fn drawn(cx: &mut gpui::VisualTestContext, role: Role, name: &str) -> bool {
        super::super::parts_fold::drawn(cx, role, name)
    }

    fn press(cx: &mut gpui::VisualTestContext, role: Role, name: &str) {
        let at = cx
            .update(|window, cx| cx.try_global::<crate::labels::LabelBook>().and_then(|book| book.find(window.window_handle().window_id(), role, name).map(|one| one.bounds)))
            .unwrap_or_else(|| panic!("{name} is drawn"));
        cx.simulate_click(at.center(), gpui::Modifiers::none());
        fresh(cx);
    }

    fn posted(view: &gpui::Entity<JobView>, cx: &mut gpui::VisualTestContext, route: &str) -> Vec<String> {
        view.read_with(cx, |view, _| view.mock_posted.iter().filter(|(path, _)| path == route).map(|(_, body)| body.clone()).collect())
    }

    const RISKS: &str = "Risks, Opus, All files";

    #[gpui::test]
    fn unticking_a_check_makes_run_3_run_2_and_run_sends_only_the_ticked_ids(cx: &mut gpui::TestAppContext) {
        let (view, cx) = on_screen(cx);
        assert!(drawn(cx, Role::Heading, "PR #212 \u{b7} Add invoice export"), "the ask is named by its PR");
        assert!(drawn(cx, Role::Status, "These checks wait for your OK. The merge waits for your answer."));
        assert!(drawn(cx, Role::CheckBox, "SQL safety, Sonnet, src/db/**, Blocking"));
        assert!(drawn(cx, Role::Button, "Run 3"), "every check starts ticked");
        press(cx, Role::CheckBox, RISKS);
        assert!(drawn(cx, Role::Button, "Run 2") && !drawn(cx, Role::Button, "Run 3"));
        press(cx, Role::Button, "Run 2");
        let sent: Vec<RunAskedChecks> = posted(&view, cx, RUN_ASKED).iter().map(|body| ipc::decode("RunAskedChecks", body.as_bytes()).expect("a run_asked body")).collect();
        assert_eq!(sent, [RunAskedChecks { repository: "armada".into(), number: 212, tools: vec!["sql-safety".into(), "api-breaking-changes".into()] }]);
        assert!(!drawn(cx, Role::Button, "Run 2"), "the card goes once it is answered");
        assert!(view.read_with(cx, |view, cx| view.check_ask_of(JOB, ITEM, cx).is_none()), "and the Job no longer waits on it");
    }

    #[gpui::test]
    fn skip_sends_skip_asked_for_every_check(cx: &mut gpui::TestAppContext) {
        let (view, cx) = on_screen(cx);
        press(cx, Role::Button, "Skip");
        let sent: Vec<SkipAskedChecks> = posted(&view, cx, SKIP_ASKED).iter().map(|body| ipc::decode("SkipAskedChecks", body.as_bytes()).expect("a skip_asked body")).collect();
        assert_eq!(sent, [SkipAskedChecks { repository: "armada".into(), number: 212, tools: None }]);
        assert!(posted(&view, cx, RUN_ASKED).is_empty());
    }

    #[gpui::test]
    fn with_none_ticked_run_cannot_be_pressed(cx: &mut gpui::TestAppContext) {
        let (view, cx) = on_screen(cx);
        for name in ["SQL safety, Sonnet, src/db/**, Blocking", "API breaking changes, Opus, api/**", RISKS] {
            press(cx, Role::CheckBox, name);
        }
        press(cx, Role::Button, "Run 0");
        assert!(posted(&view, cx, RUN_ASKED).is_empty());
        assert!(drawn(cx, Role::Button, "Run 0"), "the card stays");
    }
}
