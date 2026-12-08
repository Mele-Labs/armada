//! What a Job needs first: the Job's first open ask in Fleet's order, and the answers the Needs you card gives an ask the sheet
//! answers by verdict (`one_ask`). The thread's own first card, with its bar of steps, is gone: the card over the box holds the asks.

use gpui::{div, prelude::*, AnyElement, Context, FontWeight, Hsla, Role, SharedString, Stateful, Window};
use ipc::ItemHow;

use super::review::{answer_batch, page_of_item, Item, Kind, Verdict};
use super::review::Ask;
use super::rows::{glyph, Size};
use crate::job_parts::glyphs::RichTip;
use super::JobView;
use crate::labels::labelled;
use crate::look::{token, ActiveLook, Look};
use crate::card::press::pressed;

/// A button of the card: its glyph, then its words where `words`, else the glyph alone with its words for a tooltip.
pub(super) fn glyph_button(look: &Look, id: String, said: &'static str, icon: &'static str, kind: super::sketch_card::Kind, words: bool) -> Stateful<gpui::Div> {
    use super::sketch_card::Kind as K;
    let base = div()
        .id(SharedString::from(id))
        .flex_none()
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_2))
        .h(look.length(token::H_CONTROL))
        .px(look.length(token::SPACE_3))
        .rounded(look.length(token::RADIUS_MD))
        .border(look.length(token::BORDER_WIDTH))
        .border_color(gpui::transparent_black())
        .cursor_pointer()
        .text_size(look.length(token::TEXT_SM))
        .line_height(look.length(token::LEADING_SM))
        .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
        .tab_index(0)
        .focus_visible(|style| style.border_color(look.color(token::ACCENT)));
    let (styled, ink): (Stateful<gpui::Div>, Hsla) = match kind {
        K::Primary | K::Approve => {
            let ink = look.color(token::TEXT_ON_ACCENT);
            (base.bg(look.color(token::ACCENT)).border_color(look.color(token::ACCENT)).text_color(ink).hover(|style| style.bg(look.color(token::ACCENT_HOVER))), ink)
        }
        K::Secondary => {
            let ink = look.color(token::FG_DEFAULT);
            (base.bg(look.color(token::BG_OVERLAY)).border_color(look.color(token::BORDER_STRONG)).text_color(ink).hover(|style| style.bg(look.color(token::BG_HOVER))), ink)
        }
        K::Ghost => {
            let ink = look.color(token::FG_MUTED);
            (base.text_color(ink).hover(|style| style.bg(look.color(token::BG_HOVER)).text_color(look.color(token::FG_DEFAULT))), ink)
        }
    };
    styled.child(glyph(look, icon, Size::Large, ink)).when(words, |button| button.child(said))
}

impl JobView {
    /// The Job's first open ask, in Fleet's order. None where nothing asks.
    pub(super) fn first_ask(&self, job: &str, cx: &gpui::App) -> Option<Item> {
        self.job_asks(job, None, cx).into_iter().next()
    }

    /// The open ask a plan's or sketch's own card stands for, `item` as its card names it: while there is one, the first card
    /// is the only place it is answered, and its own card is a line.
    pub(super) fn open_ask_of(&self, job: &str, item: &str, cx: &gpui::App) -> Option<Item> {
        let plan = item.starts_with("plan:");
        self.job_asks(job, None, cx).into_iter().find(|one| super::ask_line::same_item(&one.id, item) || (plan && one.kind == Kind::Plan))
    }

    /// The answers of an ask the sheet answers by verdict, a plan, a drawing, a page or a draft, and of a build: Approve, Ask for
    /// changes and Read it, as the ask offers them. A plan's Approve goes as its own card's does, `plan`: its place, key and version.
    /// `in_card` is the Needs you card, where Ask for changes opens its note box in the card rather than in the sheet.
    pub(super) fn first_answers(&self, item: &Item, plan: Option<(usize, String, u32)>, in_card: bool, cx: &Context<Self>) -> AnyElement {
        let look = cx.look();
        let asks = !item.read && self.item_asks(item, cx) && item.kind != Kind::Build;
        let ask = self.ask_of(item);
        let id = item.id.clone();
        let approve = asks.then(|| {
            let held = item.clone();
            labelled(
                pressed(glyph_button(look, format!("first-approve:{id}"), "Approve", "check", super::sketch_card::Kind::Primary, true).tooltip(approve_tip(ask).build()), cx, move |this, window, cx| match plan.clone() {
                    Some((ix, key, version)) => this.first_approve_plan(ix, key, version, window, cx),
                    None => this.first_approve(held.clone(), window, cx),
                }),
                Role::Button,
                "Approve",
            )
        });
        let changes = (asks && item.send_back).then(|| {
            let (on, held) = (id.clone(), item.clone());
            labelled(
                pressed(glyph_button(look, format!("first-changes:{id}"), "Ask for changes", "pencil", super::sketch_card::Kind::Secondary, true).tooltip(changes_tip(ask, in_card).build()), cx, move |this, window, cx| {
                    if in_card {
                        this.open_ask_note(&held, window, cx);
                    } else {
                        this.open_review_on(&on, window, cx);
                        this.review_open_changes(window, cx);
                    }
                }),
                Role::Button,
                "Ask for changes",
            )
        });
        // A page is read where it opens; anything else is read whole in the sheet, where a build's own answers are.
        let page = page_of_item(&item.id).map(str::to_string);
        let (said, icon, hint): (&'static str, &'static str, RichTip) = match (&page, item.kind) {
            (Some(_), _) => ("Read it", "book-open", RichTip::new("book-open", "Read it", "Opens the page in its own tab, whole.").then("Nothing is sent until you answer.")),
            (None, Kind::Build) => ("Try it", "panel-right-open", RichTip::new("panel-right-open", "Try it", "Opens the review sheet on this build.").then("Answer there once you have tried it.")),
            _ => ("Read it", "book-open", RichTip::new("book-open", "Read it", "Opens the review sheet on it, whole.").then("Nothing is sent until you answer.")),
        };
        let read = {
            let on = id.clone();
            let kind = if approve.is_none() { super::sketch_card::Kind::Primary } else { super::sketch_card::Kind::Ghost };
            labelled(
                pressed(glyph_button(look, format!("first-read:{id}"), said, icon, kind, true).tooltip(hint.build()), cx, move |this, window, cx| match &page {
                    Some(page) => this.open_document(page, window, cx),
                    None => this.open_review_on(&on, window, cx),
                }),
                Role::Button,
                said,
            )
        };
        labelled(div().id(SharedString::from(format!("first-answers:{id}"))).flex().flex_wrap().items_center().gap(look.length(token::SPACE_2)).children(approve).children(changes).child(read), Role::Toolbar, "Answers").into_any_element()
    }

    /// Approve on the first card: answered as the sheet's Approve answers it, and the next ask takes the card.
    pub(super) fn first_approve(&mut self, item: Item, window: &mut Window, cx: &mut Context<Self>) {
        // A draft he edited in place is approved with his words, as the sheet's Approve sends them.
        if let Some(words) = (item.kind == Kind::Draft).then(|| self.draft_fixed_words(&item.job, &item.id, cx)).flatten() {
            self.review_fix(&item, words, window, cx);
            return;
        }
        let body = answer_batch(&[&item], ItemHow::Approve, |_| String::new());
        self.review_send(vec![item], Verdict::Approved, "/sessions/items/answer", ipc::encode(&body), window, cx);
    }

    /// A plan's Approve on the first card: the plan card's own approve, so a refusal is said on the card (his note of 27 Nov:
    /// Approve on the plan did nothing, its answer sent as an item and its refusal shown only in a closed sheet).
    fn first_approve_plan(&mut self, ix: usize, key: String, version: u32, window: &mut Window, cx: &mut Context<Self>) {
        let session_id = ipc::SessionId::carried(self.shown.clone().unwrap_or_default().to_string());
        let body = ipc::encode(&ipc::ApprovePlan { session_id, version }).map_err(|why| why.to_string());
        self.settle(ix, key, super::acts::Answer::Approved, "/sessions/plan/approve", body, window, cx);
    }
}

#[cfg(test)]
mod tests {
    use crate::job_view::parts_fold::{drawn, drawn_like, redraw, rooted_job};
    use crate::job_view::review::{in_fleet_order, Ask, Item, Kind};
    use crate::job_view::JobView;
    use gpui::{px, size, Role};

    const FIRST: &str = "Which colour does the stale chip take?";
    const SECOND: &str = "Where does the chip show how far behind it is?";

    fn press(cx: &mut gpui::VisualTestContext, role: Role, name: &str) {
        let at = cx
            .update(|window, cx| cx.global::<crate::labels::LabelBook>().find(window.window_handle().window_id(), role, name).map(|one| one.bounds.center()))
            .unwrap_or_else(|| panic!("{name} was not drawn"));
        cx.simulate_click(at, gpui::Modifiers::none());
        redraw(cx);
    }

    fn thread_shown(cx: &mut gpui::TestAppContext) -> (gpui::Entity<JobView>, &mut gpui::VisualTestContext) {
        let (view, cx) = rooted_job(cx, "job-view", "mock-01", size(px(1440.), px(900.)), |_| {});
        cx.update(|window, cx| view.update(cx, |view, cx| view.set_needs(false, None, window, cx)));
        redraw(cx);
        (view, cx)
    }

    fn ask_ids(view: &gpui::Entity<JobView>, cx: &mut gpui::VisualTestContext) -> Vec<String> {
        view.read_with(cx, |view, cx| view.job_asks("mock-01", None, cx).into_iter().map(|one| one.id).collect())
    }

    #[test]
    fn a_prototype_asks_to_be_approved() {
        assert_eq!(Ask::Prototype.wants(), "Approve");
    }

    #[gpui::test]
    fn only_the_first_ask_has_a_card_and_answering_it_brings_the_next(cx: &mut gpui::TestAppContext) {
        let (_, cx) = thread_shown(cx);
        assert!(drawn(cx, Role::Article, &format!("Question: {FIRST}")), "the Job's first ask is a card");
        assert!(!drawn(cx, Role::Article, &format!("Question: {SECOND}")), "the second has none while the first is open");
        assert!(drawn(cx, Role::Label, "The chip's colour waits on your pick"), "why it is first stands under the question");
        press(cx, Role::Button, "Amber");
        assert!(!drawn(cx, Role::Article, &format!("Question: {FIRST}")), "answered, it leaves the thread");
        assert!(drawn(cx, Role::Article, &format!("Question: {SECOND}")), "and the next takes its card");
        assert!(drawn(cx, Role::Label, "The tooltip's words wait on where the count shows"), "with its own why");
    }

    /// After an answer Fleet's record, the thread head and the Needs you view come one at a time. Between them the answered
    /// card is never drawn again, in the card or the panel, and the next ask is drawn once, in one place (his note of 3 Dec:
    /// the question came back in another card, went, and the next one flickered in).
    #[gpui::test]
    fn an_answer_whose_list_head_and_needs_come_apart_is_never_drawn_again(cx: &mut gpui::TestAppContext) {
        let (view, cx) = thread_shown(cx);
        // He answers both questions of the card: the first with its option, the second put away.
        press(cx, Role::Button, "Amber");
        view.update_in(cx, |view, window, cx| view.settle_row("ask:call-1#1", "/sessions/waiting/dismiss", Ok("{}".into()), window, cx));
        redraw(cx);
        let queue = |view: &gpui::Entity<JobView>, cx: &mut gpui::VisualTestContext| view.read_with(cx, |view, cx| view.ask_queue("mock-01", cx).into_iter().map(|one| one.item).collect::<Vec<_>>());
        let asked = queue(&view, cx);
        let next = asked.first().expect("an ask waits after the card").clone();
        assert!(!asked.iter().any(|item| item.id.starts_with("ask:call-1")), "the answered card left the queue");
        // Where the next ask's card stands, by its name.
        let placed = |cx: &mut gpui::VisualTestContext| {
            cx.update(|window, cx| {
                cx.global::<crate::labels::LabelBook>()
                    .drawn(window.window_handle().window_id())
                    .iter()
                    .filter(|one| one.role == Role::Article && one.name.ends_with(next.name.as_str()))
                    .map(|one| one.bounds)
                    .collect::<Vec<_>>()
            })
        };
        let first_place = placed(cx);
        assert_eq!(first_place.len(), 1, "the next ask is drawn once");
        let check = |view: &gpui::Entity<JobView>, cx: &mut gpui::VisualTestContext, after: &str| {
            redraw(cx);
            let ids: Vec<String> = queue(view, cx).into_iter().map(|item| item.id).collect();
            assert!(!ids.iter().any(|id| id.starts_with("ask:call-1")), "after the {after}, the answered card is not asked again: {ids:?}");
            assert_eq!(ids.first(), Some(&next.id), "after the {after}, the next ask is still in front");
            let things: Vec<String> = view.read_with(cx, |view, cx| view.things("mock-01", cx).0.iter().map(JobView::thing_key).collect());
            assert!(!things.iter().any(|key| key.contains("call-1")), "after the {after}, the panel draws no deck of the answered card: {things:?}");
            for name in [FIRST, SECOND] {
                assert!(drawn_like(cx, Role::Article, "").iter().all(|drawn| !drawn.contains(name)), "after the {after}, {name} is drawn nowhere");
            }
            assert_eq!(placed(cx), first_place, "after the {after}, the next ask is drawn once, where it stood");
        };

        // The record comes first, without the card's rows; the head still asks the card.
        let list = view.read_with(cx, |view, _| view.list.clone());
        let mut records = crate::mock::jobs("job-view").expect("the fixture decodes");
        records.iter_mut().find(|job| job.id.as_str() == "mock-01").expect("the fixture has mock-01").waiting_for.retain(|one| !one.id.starts_with("ask:call-1"));
        list.update(cx, |list, cx| list.replace_records(records, cx));
        check(&view, cx, "record");

        // Then the thread head, which no longer asks it.
        view.update(cx, |view, cx| {
            if let Some(held) = view.mock.get_mut("mock-01") {
                held.head.asked = None;
                held.version += 1;
            }
            cx.notify();
        });
        check(&view, cx, "thread head");

        // Then the Needs you view, read for the new list.
        view.update(cx, |view, cx| {
            view.want_needs(&"mock-01".into(), cx);
            cx.notify();
        });
        check(&view, cx, "Needs you view");
    }

    #[gpui::test]
    fn a_first_ask_that_is_a_plan_stands_once_in_the_needs_you_card(cx: &mut gpui::TestAppContext) {
        let (view, cx) = crate::job_view::parts_fold::rooted_job_with(
            cx,
            "job-view",
            "mock-01",
            size(px(1440.), px(900.)),
            |jobs| {
                let job = jobs.iter_mut().find(|job| job.id.as_str() == "mock-01").expect("the fixture has mock-01");
                job.waiting_for.retain(|item| !item.id.starts_with("ask:call-1"));
            },
            |threads| {
                if let Some(thread) = threads.get_mut("mock-01") {
                    thread.head.asked = None;
                }
            },
        );
        cx.update(|window, cx| view.update(cx, |view, cx| view.set_needs(false, None, window, cx)));
        redraw(cx);
        let first = view.read_with(cx, |view, cx| view.first_ask("mock-01", cx)).expect("an ask is open");
        assert_eq!(first.kind, Kind::Plan, "with the questions answered the plan is first");
        assert!(!drawn(cx, Role::Article, "Plan to approve"), "the plan's own card is a line while it asks");
        assert_eq!(drawn_like(cx, Role::Article, "Plan: "), [format!("Plan: {}", first.name)], "the plan stands once, in the Needs you card");
        assert!(drawn(cx, Role::Button, "Approve") && drawn(cx, Role::Button, "Read it"), "its answers are Approve and Read it");
        // His note of 3 Dec: "Approve this plan?" told him nothing about which plan it was while he iterated on it.
        let headline = super::super::plan_track::first_sentence("The merge line chip turns amber once the branch is behind main.");
        assert!(drawn(cx, Role::Heading, &headline), "the card names the plan by what it gives him");
        assert!(!drawn(cx, Role::Heading, "Approve this plan?"), "not by the question every plan asks");
        assert!(drawn(cx, Role::Label, "A press on it opens the pull request."), "with a line of the plan under it");
        assert!(!drawn(cx, Role::Label, "The work waits on your answer"), "where Fleet's stock why would stand");
        // His note of 27 Nov: Approve on the plan did nothing.
        press(cx, Role::Button, "Approve");
        let after = view.read_with(cx, |view, cx| view.first_ask("mock-01", cx));
        assert!(after.as_ref().is_none_or(|one| one.kind != Kind::Plan), "approved, the plan leaves the card: {after:?}");
    }

    #[gpui::test]
    fn a_plan_sent_back_that_fleet_still_puts_takes_the_card_again(cx: &mut gpui::TestAppContext) {
        let unasked = |jobs: &mut Vec<ipc::SessionRecord>| {
            let job = jobs.iter_mut().find(|job| job.id.as_str() == "mock-01").expect("the fixture has mock-01");
            job.waiting_for.retain(|item| !item.id.starts_with("ask:call-1"));
        };
        let quiet = |threads: &mut std::collections::HashMap<String, ipc::JobThread>| {
            if let Some(thread) = threads.get_mut("mock-01") {
                thread.head.asked = None;
            }
        };
        let (view, cx) = crate::job_view::parts_fold::rooted_job_with(cx, "job-view", "mock-01", size(px(1440.), px(900.)), unasked, quiet);
        cx.update(|window, cx| view.update(cx, |view, cx| view.set_needs(false, None, window, cx)));
        redraw(cx);
        let plan = view.read_with(cx, |view, cx| view.first_ask("mock-01", cx)).expect("an ask is open");
        assert_eq!(plan.kind, Kind::Plan);
        // He asks for changes: the answer is held here until Fleet's list says so.
        view.update(cx, |view, _| {
            let page = view.pages.get_mut("mock-01").expect("the Job is shown");
            page.dock.hidden.insert(plan.id.clone());
            page.cards.answers.insert(format!("plan:v{}", plan.id.trim_start_matches("plan:")), super::super::acts::Answer::SentBack("Add drag".into()));
        });
        redraw(cx);
        assert!(view.read_with(cx, |view, cx| view.first_ask("mock-01", cx)).is_none_or(|one| one.kind != Kind::Plan), "sent, it leaves at once");
        // Fleet took it and the Job kept the plan: Fleet still puts it, so it asks again.
        let since = view.read_with(cx, |view, cx| view.record("mock-01", cx).and_then(|record| record.waiting_for.iter().find(|one| one.id == plan.id).map(|one| one.since.clone()))).expect("Fleet still lists the plan");
        let later = chrono::DateTime::parse_from_rfc3339(since.as_str()).expect("an instant") + chrono::Duration::minutes(1);
        view.update(cx, |view, cx| {
            view.list.update(cx, |list, _| {
                let record = list.record_mut("mock-01").expect("mock-01 is listed");
                record.answers.push(ipc::AnsweredAsk {
                    item: plan.id.clone(),
                    question: "Approve this plan?".into(),
                    how: ipc::AnswerHow::AskedForChanges,
                    words: Some("Add drag".into()),
                    pick: None,
                    artifact: None,
                    part: None,
                    notes: Default::default(),
                    extras: Default::default(),
                    by_job: None,
                    at: ipc::Instant::carried(&later.to_rfc3339()),
                });
            })
        });
        redraw(cx);
        let first = view.read_with(cx, |view, cx| view.first_ask("mock-01", cx)).expect("the plan asks again");
        assert_eq!(first.kind, Kind::Plan, "Fleet's list wins over the answer held here");
        assert_eq!(drawn_like(cx, Role::Article, "Plan: ").len(), 1, "the Needs you card stands for it");
        assert!(drawn(cx, Role::Button, "Approve"), "with its Approve");
    }

    #[gpui::test]
    fn the_dots_name_the_ask_in_front_and_each_after_it(cx: &mut gpui::TestAppContext) {
        let (view, cx) = thread_shown(cx);
        let open = ask_ids(&view, cx);
        assert!(open.len() > 3, "the fixture has more than three asks open: {open:?}");
        assert!(drawn(cx, Role::List, "Asks"), "the dots stand in the band");
        assert!(drawn(cx, Role::Button, &format!("Now: Question: {FIRST}")), "the ask in front is named now");
        assert!(drawn(cx, Role::Button, &format!("Question: {SECOND}")), "the next is a dot of its own");
        press(cx, Role::Button, "Next ask");
        assert!(drawn(cx, Role::Button, &format!("Now: Question: {SECOND}")), "Next ask brings it to the front");
        assert!(drawn(cx, Role::Article, &format!("Question: {SECOND}")), "and the card holds it");
    }

    #[gpui::test]
    fn review_all_opens_the_sheet_on_the_ask_in_front(cx: &mut gpui::TestAppContext) {
        let (view, cx) = thread_shown(cx);
        press(cx, Role::Button, "Review all");
        let chosen = view.read_with(cx, |view, _| view.review_open().then(|| view.review_chosen()).flatten().map(|item| item.id));
        assert_eq!(chosen.as_deref(), Some("ask:call-1"), "the sheet opens on the ask the card holds");
    }

    #[gpui::test]
    fn the_sheet_lists_the_asks_in_fleets_order_each_with_its_why(cx: &mut gpui::TestAppContext) {
        let (view, cx) = thread_shown(cx);
        let open = ask_ids(&view, cx);
        assert_eq!(open.get(..3), Some(&["ask:call-1".to_string(), "ask:call-1#1".into(), "plan:2".into()][..]), "the Job's own order first, then Fleet's");
        press(cx, Role::Button, "Review all");
        assert!(drawn(cx, Role::Label, "The tooltip's words wait on where the count shows"), "a row's second line is its why");
        assert!(!drawn(cx, Role::Label, "The work waits on your answer"), "no line where the Job named no why and Fleet's is its stock one");
    }

    fn item(id: &str, since: &str) -> Item {
        Item {
            job: "mock-01".into(),
            id: id.into(),
            kind: Kind::Question,
            name: id.into(),
            since: since.into(),
            for_line: None,
            revision: None,
            send_back: false,
            read: false,
            artifact: None,
        }
    }

    #[test]
    fn the_sheet_keeps_fleets_places_and_puts_an_unplaced_ask_last_by_age() {
        let mut items = vec![item("young", "2026-11-09T14:00:00Z"), item("second", "2026-11-09T13:00:00Z"), item("loose", "2026-11-09T12:00:00Z"), item("first", "2026-11-09T15:00:00Z")];
        in_fleet_order(&mut items, &[(0, String::new()), (2, String::new()), (0, String::new()), (1, String::new())]);
        let ids: Vec<&str> = items.iter().map(|one| one.id.as_str()).collect();
        assert_eq!(ids, ["first", "second", "loose", "young"]);
    }
}

/// What a press of Approve does, by what is being approved, and what the Job does next.
pub(super) fn approve_tip(ask: Ask) -> RichTip {
    let (does, then) = match ask {
        Ask::Plan => ("Accepts this plan as it stands.", "The Job starts building it."),
        Ask::Drawing | Ask::Prototype => ("Accepts what it shows.", "The Job goes on from this picture."),
        Ask::Page | Ask::Draft => ("Accepts the text as written.", "The Job uses it as it reads."),
        Ask::Takes | Ask::Question | Ask::Build | Ask::Leftovers | Ask::CheckAsk | Ask::Row => ("Accepts it.", "The Job goes on."),
    };
    RichTip::new("check", "Approve", does).then(then)
}

/// What a press of Ask for changes does: it sends the ask back, with his words, and the Job answers with a new one.
pub(super) fn changes_tip(ask: Ask, in_card: bool) -> RichTip {
    let does = if in_card { "Opens a note box under the buttons." } else { "Opens the note box in the review sheet." };
    let what = match ask {
        Ask::Plan => "the plan",
        Ask::Drawing | Ask::Prototype => "the picture",
        Ask::Page | Ask::Draft => "the text",
        Ask::Takes | Ask::Question | Ask::Build | Ask::Leftovers | Ask::CheckAsk | Ask::Row => "it",
    };
    RichTip::new("pencil", "Ask for changes", does).then(format!("Send it and the Job reworks {what}, then asks again."))
}
