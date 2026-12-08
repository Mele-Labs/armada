//! A Job's builds to try, in the order the review sheet lists them.
//!
//! **A Job's builds to try are one thing, not one card each** (the owner's take B, 16 Nov 2026), and the thread holds no card of
//! their own for them (the owner, 1 Dec 2026): the Needs you card steps through them, and the band and its review sheet hold
//! them. In the thread an open build draws nothing, a build put off is a row that says when it comes back, and a build he
//! answered, or the Job withdrew or replaced, is one line at its own time.

use std::collections::HashMap;

use ipc::{Instant, ReadyState, ThreadItem, ThreadReadyToTry};

use super::acts::Answer;
use super::ready_card::Standing;

/// One build of a Job: where it stands in the thread, the card, and how it stands now.
pub(super) struct Build<'a> {
    pub at: usize,
    pub card: &'a ThreadReadyToTry,
    pub standing: Standing,
}

/// Every build in the thread, in the order the tab lists them: the open ones first, then the ones put off, each oldest first, then
/// the settled ones, newest first.
pub(super) fn builds<'a>(items: &'a [ThreadItem], answers: &HashMap<String, Answer>) -> Vec<Build<'a>> {
    let mut all: Vec<Build> = items
        .iter()
        .enumerate()
        .filter_map(|(at, item)| match item {
            ThreadItem::ReadyToTry(card) => Some(Build { at, card, standing: Standing::of(card, answers.get(&card.id)) }),
            _ => None,
        })
        .collect();
    let rank = |build: &Build| match build.standing {
        Standing::Open => 0,
        Standing::Later => 1,
        _ => 2,
    };
    all.sort_by(|a, b| rank(a).cmp(&rank(b)).then_with(|| if rank(a) == 2 { b.at.cmp(&a.at) } else { a.at.cmp(&b.at) }));
    all
}


/// The open build after `from` in the list's order, else the first open one that is not `from`.
pub(super) fn next_open(all: &[Build], from: &str) -> Option<String> {
    let open = |build: &&Build| build.standing == Standing::Open && build.card.id != from;
    let after = all.iter().position(|build| build.card.id == from).and_then(|at| all[at + 1..].iter().find(open));
    after.or_else(|| all.iter().find(open)).map(|build| build.card.id.clone())
}

/// When a build put off comes back, as he just chose it or as Fleet holds it.
pub(super) fn until(card: &ThreadReadyToTry, answers: &HashMap<String, Answer>) -> Option<Instant> {
    match answers.get(&card.id) {
        Some(Answer::Later(until)) => Some(Instant::carried(until.clone())),
        _ => card.later_until.clone(),
    }
}

/// What Fleet says of one build: the item it is, its id, where it stands, and where each of its steps stands.
pub(super) type Signed = (usize, String, ReadyState, Vec<ipc::TryStepState>);

/// What Fleet says of each build and where its item stands, so the thread measures again where one changed. **The steps are in
/// it**: a step that runs, fails or is done changes the rows the card draws, and so its height.
pub(super) fn signature(items: &[ThreadItem]) -> Vec<Signed> {
    items
        .iter()
        .enumerate()
        .filter_map(|(at, item)| if let ThreadItem::ReadyToTry(card) = item { Some((at, card.id.clone(), card.state, card.step_states.clone())) } else { None })
        .collect()
}

/// The first thread item whose build differs between two signatures.
pub(super) fn first_change(was: &[Signed], now: &[Signed]) -> Option<usize> {
    let apart = |one: &&Signed, other: &[Signed]| !other.contains(one);
    was.iter().filter(|one| apart(one, now)).chain(now.iter().filter(|one| apart(one, was))).map(|(at, ..)| *at).min()
}

#[cfg(test)]
mod tests {
    use super::super::dock::Thing;
    use super::super::parts_fold::{drawn, drawn_like, redraw};
    use super::*;
    use super::super::ready_card::Preview;
    use super::super::JobView;
    use chrono::Local;
    use gpui::{AppContext as _, Role};
    use ipc::ReadyAnswer;

    fn named(id: &str, about: &str, at: &str, rest: &str) -> ThreadItem {
        let wire = format!(r#"{{"kind":"ready_to_try","id":"try:{id}","at":"{at}","offered_at":"{at}","branch":"{id}","tip":"t","about":"{about}","in_build":true,{rest}}}"#);
        ipc::decode::<ThreadItem>("item", wire.as_bytes()).expect("an item decodes")
    }

    fn ids<'a>(all: &[Build<'a>]) -> Vec<&'a str> {
        all.iter().map(|build| build.card.about.as_str()).collect()
    }

    fn mixed() -> Vec<ThreadItem> {
        vec![
            named("a", "Old answer", "2026-11-15T09:00:00Z", r#""state":"answered","verdict":"good""#),
            named("b", "First open", "2026-11-15T10:00:00Z", r#""state":"open""#),
            named("c", "Put off", "2026-11-15T11:00:00Z", r#""state":"later","later_until":"2026-11-16T09:00:00Z""#),
            named("d", "Second open", "2026-11-15T12:00:00Z", r#""state":"open""#),
            named("e", "Withdrawn one", "2026-11-15T13:00:00Z", r#""state":"withdrawn""#),
        ]
    }

    #[test]
    fn the_list_has_the_open_builds_first_then_the_put_off_ones_then_the_settled_newest_first() {
        let held = mixed();
        let all = builds(&held, &HashMap::new());
        assert_eq!(ids(&all), ["First open", "Second open", "Put off", "Withdrawn one", "Old answer"]);
    }

    #[test]
    fn the_next_open_build_follows_in_the_lists_order_and_wraps() {
        let held = mixed();
        let all = builds(&held, &HashMap::new());
        assert_eq!(next_open(&all, "try:b").as_deref(), Some("try:d"));
        assert_eq!(next_open(&all, "try:d").as_deref(), Some("try:b"), "past the last open one it wraps");
        assert_eq!(next_open(&all, "try:c").as_deref(), Some("try:b"), "from a build put off it is the first open one");
        let one = vec![held[1].clone()];
        assert_eq!(next_open(&builds(&one, &HashMap::new()), "try:b"), None, "the only open build has no next");
    }

    #[test]
    fn what_he_pressed_moves_a_build_between_the_lists_parts_before_fleet_says_so() {
        let held = mixed();
        let pressed = HashMap::from([("try:b".to_string(), Answer::Approved)]);
        let all = builds(&held, &pressed);
        assert_eq!(ids(&all), ["Second open", "Put off", "Withdrawn one", "First open", "Old answer"]);
    }

    #[test]
    fn a_change_of_a_build_names_the_first_item_to_measure_again() {
        let held = mixed();
        let was = signature(&held);
        assert_eq!(first_change(&was, &was), None);
        let mut later = held.clone();
        if let ThreadItem::ReadyToTry(card) = &mut later[3] {
            card.state = ReadyState::Answered;
        }
        assert_eq!(first_change(&was, &signature(&later)), Some(3));
        assert_eq!(first_change(&was, &signature(&held[..3])), Some(3), "the builds the thread no longer holds");
    }

    #[test]
    fn a_step_that_moves_measures_its_builds_item_again() {
        let held = mixed();
        let was = signature(&held);
        let mut later = held.clone();
        if let ThreadItem::ReadyToTry(card) = &mut later[3] {
            card.step_states = vec![ipc::TryStepState { state: ipc::TryStep::Running, why: None }];
        }
        assert_eq!(first_change(&was, &signature(&later)), Some(3), "a step running changes the rows the card draws");
        if let ThreadItem::ReadyToTry(card) = &mut later[3] {
            card.step_states = vec![ipc::TryStepState { state: ipc::TryStep::Failed, why: Some("pnpm seed exited 1".into()) }];
        }
        assert_ne!(signature(&later), signature(&held), "and so does one that failed, with the why it says");
    }

    // ---- drawn, on the mock Fleet's `ready-to-try` scenario ---------------------------------------

    fn on_screen<'a>(cx: &'a mut gpui::TestAppContext, job: &str, wide: f32) -> (gpui::Entity<JobView>, &'a mut gpui::VisualTestContext) {
        on_screen_high(cx, job, wide, 6000.)
    }

    /// The Job open in a window `high` tall: short enough, the thread scrolls.
    fn on_screen_high<'a>(cx: &'a mut gpui::TestAppContext, job: &str, wide: f32, high: f32) -> (gpui::Entity<JobView>, &'a mut gpui::VisualTestContext) {
        on_screen_with(cx, job, wide, high, false)
    }

    /// The Job open with every build in the running preview, so each one takes an answer.
    fn on_screen_all_in_preview<'a>(cx: &'a mut gpui::TestAppContext, job: &str, wide: f32) -> (gpui::Entity<JobView>, &'a mut gpui::VisualTestContext) {
        on_screen_with(cx, job, wide, 6000., true)
    }

    fn on_screen_with<'a>(cx: &'a mut gpui::TestAppContext, job: &str, wide: f32, high: f32, all_in_preview: bool) -> (gpui::Entity<JobView>, &'a mut gpui::VisualTestContext) {
        on_screen_waiting(cx, job, wide, high, all_in_preview, Vec::new(), false)
    }

    /// The same, with these items also waiting on him beside the scenario's Ready to try row, and, where `settled`, every build answered so the thread pins no card.
    fn on_screen_waiting<'a>(cx: &'a mut gpui::TestAppContext, job: &str, wide: f32, high: f32, all_in_preview: bool, more: Vec<ipc::WaitingItem>, settled: bool) -> (gpui::Entity<JobView>, &'a mut gpui::VisualTestContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            crate::look::init(cx);
        });
        let mut jobs = crate::mock::jobs("ready-to-try").expect("the fixture decodes");
        for one in jobs.iter_mut().filter(|one| one.id.as_str() == job) {
            one.waiting_for.extend(more.clone());
        }
        let mut threads = crate::mock::threads("ready-to-try").expect("the threads decode");
        for item in threads.values_mut().flat_map(|thread| thread.items.iter_mut()) {
            if let ThreadItem::ReadyToTry(card) = item {
                card.in_build |= all_in_preview;
                if settled {
                    card.state = ipc::ReadyState::Answered;
                }
            }
        }
        let list = cx.new(|cx| crate::jobs::JobsList::mock(&jobs, cx));
        let (view, cx) = cx.add_window_view({
            let list = list.clone();
            move |window, cx| JobView::new(list, Some(threads), window, cx)
        });
        cx.simulate_resize(gpui::size(gpui::px(wide), gpui::px(high)));
        let job = job.to_string();
        list.update(cx, |list, cx| list.open(job.into(), cx));
        redraw(cx);
        (view, cx)
    }

    /// The Job open over an idle Fleet whose build report a test sets.
    fn on_screen_over_fleet<'a>(cx: &'a mut gpui::TestAppContext, job: &str) -> (gpui::Entity<crate::fleet::FleetConnection>, &'a mut gpui::VisualTestContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            crate::look::init(cx);
        });
        let jobs = crate::mock::jobs("ready-to-try").expect("the fixture decodes");
        let threads = crate::mock::threads("ready-to-try").expect("the threads decode");
        let fleet = cx.new(crate::fleet::FleetConnection::idle);
        // Over a connection the view draws what Fleet holds, not the mock's threads, so Fleet holds them.
        fleet.update(cx, |fleet, _| fleet.hold_threads(threads.values().cloned()));
        let list = cx.new(|cx| crate::jobs::JobsList::mock_over(&jobs, fleet.clone(), cx));
        // Under the label root, as the app draws it, so the book holds only the last frame and a test can ask that a button is gone.
        let (_root, cx) = cx.add_window_view({
            let list = list.clone();
            move |window, cx| super::super::parts_fold::Rooted::of(cx.new(|cx| JobView::new(list, Some(threads), window, cx)))
        });
        cx.simulate_resize(gpui::size(gpui::px(1400.), gpui::px(6000.)));
        let job = job.to_string();
        list.update(cx, |list, cx| list.open(job.into(), cx));
        redraw(cx);
        (fleet, cx)
    }

    fn build_report(json: &str) -> ipc::FleetBuildReport {
        ipc::decode::<ipc::FleetBuildReport>("build", json.as_bytes()).expect("a report")
    }

    #[gpui::test]
    fn refresh_preview_on_the_card_reads_refreshing_while_a_rebuild_pressed_anywhere_runs_and_comes_back_after(cx: &mut gpui::TestAppContext) {
        let (fleet, cx) = on_screen_over_fleet(cx, "tool-edit");
        fleet.update(cx, |fleet, cx| fleet.build_said(build_report(r#"{"on":"preview"}"#), cx));
        redraw(cx);
        to_front(cx, SHOT);
        assert!(refresh_in(cx, CARD), "with no rebuild under way the card offers Refresh preview");
        // Pressed in another Job's card, the title bar or Needs you: all Fleet's report says is that the preview rebuilds.
        fleet.update(cx, |fleet, cx| fleet.build_said(build_report(r#"{"on":"preview","restarting":"preview","stage":"building_fleet"}"#), cx));
        redraw(cx);
        assert!(!refresh_in(cx, CARD), "no second press while it rebuilds");
        assert!(drawn(cx, Role::Status, "Refreshing"), "the card's key reads Refreshing");
        fleet.update(cx, |fleet, cx| fleet.build_said(build_report(r#"{"on":"preview"}"#), cx));
        redraw(cx);
        assert!(refresh_in(cx, CARD) && !drawn(cx, Role::Status, "Refreshing"), "Fleet back on the new build, the key is Refresh preview again");
    }

    const CLAIMED: &str = r#"{"on":"preview","refresh":{"mac":"air","name":"Air","stage":"building_fleet","at":"2026-11-19T09:00:00Z"}}"#;

    #[gpui::test]
    fn a_refresh_another_mac_started_reads_refreshing_on_the_card_and_takes_no_press_until_it_is_cleared(cx: &mut gpui::TestAppContext) {
        let (fleet, cx) = on_screen_over_fleet(cx, "tool-edit");
        cx.update(|_, cx| crate::pairing::hold(crate::pairing::mock_macs(true), cx));
        fleet.update(cx, |fleet, cx| fleet.build_said(build_report(r#"{"on":"preview"}"#), cx));
        redraw(cx);
        to_front(cx, SHOT);
        assert!(key_in(cx, "Refresh both Macs", CARD), "with no claim the card offers Refresh both Macs");
        // The claim alone: this Mac has no restart under way, so only the claim says the other Mac pressed.
        fleet.update(cx, |fleet, cx| fleet.build_said(build_report(CLAIMED), cx));
        redraw(cx);
        assert!(!key_in(cx, "Refresh both Macs", CARD), "no second press while another Mac's Refresh stands");
        assert!(drawn(cx, Role::Status, "Refreshing"), "the card's key reads Refreshing");
        // The key's tooltip names the Mac that started it, as the card draws it from Fleet's report.
        let said = cx.update(|_, cx| fleet.read(cx).held().build.as_ref().and_then(crate::titlebar::refreshing).map(|now| now.tip(crate::pairing::macs(cx))));
        assert_eq!(said.as_deref(), Some("Building Fleet. Started on Air"), "and its tooltip names the Mac that started it");
        fleet.update(cx, |fleet, cx| fleet.build_said(build_report(r#"{"on":"preview"}"#), cx));
        redraw(cx);
        assert!(key_in(cx, "Refresh both Macs", CARD) && !drawn(cx, Role::Status, "Refreshing"), "claim cleared, the key is Refresh both Macs again");
    }

    #[gpui::test]
    fn a_rebuild_onto_main_leaves_refresh_preview_as_it_is(cx: &mut gpui::TestAppContext) {
        let (fleet, cx) = on_screen_over_fleet(cx, "tool-edit");
        fleet.update(cx, |fleet, cx| fleet.build_said(build_report(r#"{"on":"preview","restarting":"main"}"#), cx));
        redraw(cx);
        assert!(!drawn(cx, Role::Status, "Refreshing"), "only a preview rebuild reads Refreshing");
    }

    /// A click on the topmost element of this role and name, the last drawn: the review panel over the card, as a real click lands.
    fn press(cx: &mut gpui::VisualTestContext, role: Role, name: &str) {
        let at = cx
            .update(|window, cx| cx.global::<crate::labels::LabelBook>().drawn(window.window_handle().window_id()).iter().rev().find(|one| one.role == role && one.name == name).map(|one| one.bounds.center()))
            .unwrap_or_else(|| panic!("{name} is drawn"));
        cx.simulate_click(at, gpui::Modifiers::none());
        redraw(cx);
    }

    fn id_of(view: &gpui::Entity<JobView>, about: &str, cx: &mut gpui::VisualTestContext) -> String {
        view.read_with(cx, |view, cx| {
            let job = view.shown.clone().expect("a Job is shown");
            let held = view.thread(&job, cx).expect("it holds a thread");
            held.items
                .iter()
                .find_map(|item| match item {
                    ThreadItem::ReadyToTry(card) if card.about == about => Some(card.id.clone()),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("the thread holds a build titled {about}"))
        })
    }

    /// The build titled `about`, as the thread holds it.
    fn card_of(view: &gpui::Entity<JobView>, about: &str, cx: &mut gpui::VisualTestContext) -> ThreadReadyToTry {
        view.read_with(cx, |view, cx| {
            let job = view.shown.clone().expect("a Job is shown");
            view.thread(&job, cx).expect("it holds a thread").items.iter().find_map(|item| match item {
                ThreadItem::ReadyToTry(card) if card.about == about => Some(card.clone()),
                _ => None,
            })
        })
        .unwrap_or_else(|| panic!("the thread holds a build titled {about}"))
    }

    /// The word the Needs you card over the box names a build to try by.
    const CARD: &str = "Build to try";

    /// The build titled `about` brought to the front of the Needs you card, as a press on its dot does.
    fn bring(view: &gpui::Entity<JobView>, about: &str, cx: &mut gpui::VisualTestContext) {
        let id = id_of(view, about, cx);
        view.update_in(cx, |view, window, cx| view.ask_to_front(&id, window, cx));
        redraw(cx);
        assert!(drawn(cx, Role::Article, &format!("{CARD}: {about}")), "{about} stands in the card");
    }

    /// The same by a press on its dot, for a window whose book holds only the last frame.
    fn to_front(cx: &mut gpui::VisualTestContext, about: &str) {
        if !drawn(cx, Role::Button, &format!("Now: {CARD}: {about}")) {
            press(cx, Role::Button, &format!("{CARD}: {about}"));
        }
        assert!(drawn(cx, Role::Article, &format!("{CARD}: {about}")), "{about} stands in the card");
    }

    const FULL: &str = "Sketch boxes drawn as cards";
    const SHOT: &str = "Search finds a Job by its branch";
    const BARE: &str = "The reviewer's brief names its files";

    #[gpui::test]
    fn the_open_builds_stand_one_at_a_time_in_the_needs_you_card_and_the_older_items_draw_nothing(cx: &mut gpui::TestAppContext) {
        let (_view, cx) = on_screen(cx, "tool-edit", 1400.);
        assert!(drawn_like(cx, Role::Group, "Ready to try").is_empty(), "the thread draws no card for the builds");
        let mut cards = drawn_like(cx, Role::Article, &format!("{CARD}: "));
        cards.dedup();
        assert_eq!(cards.len(), 1, "the card over the box holds one build at a time: {cards:?}");
        for about in [FULL, SHOT, BARE] {
            assert!(drawn(cx, Role::Button, &format!("{CARD}: {about}")) || drawn(cx, Role::Button, &format!("Now: {CARD}: {about}")), "{about} has its dot");
        }
        assert!(drawn_like(cx, Role::Article, "Ready to try:").is_empty(), "no build has a card of its own in the thread");
        // The owner could not approve a build from the card (3 Dec): it answers it there, as the review panel does.
        for answer in ["Looks good", "Ask for changes"] {
            assert!(drawn(cx, Role::Button, answer), "the card answers the build with {answer}");
        }
        assert!(drawn(cx, Role::ListItem, "Ready to try: Chip takes the stale colour, Looks good"), "the answered build stays one line");
    }

    /// A list never stands over the card, in its place or beside it (his rule, 4 Dec): however the list is asked for, the card
    /// holds the panel and lists no row.
    #[gpui::test]
    fn an_opened_list_never_stands_over_or_beside_the_card(cx: &mut gpui::TestAppContext) {
        let cards = |cx: &mut gpui::VisualTestContext| {
            let mut cards = drawn_like(cx, Role::Article, &format!("{CARD}: "));
            cards.dedup();
            cards.len()
        };
        // A walk waits beside the build, so the list would have a row of its own to open on.
        let wire = br#"{"id":"walk:armada://walk/docsIndex","text":"Walk the new index","since":"2026-11-09T14:20:00Z","source":"walk","act":{"kind":"walk","target":"armada://walk/docsIndex"}}"#;
        let walk = ipc::decode::<ipc::WaitingItem>("walk", wire).expect("a walk row decodes");
        // Under the label root, so the book holds only the last frame and a card that is gone reads as gone.
        let (view, cx) = super::super::parts_fold::rooted_job(cx, "ready-to-try", "tool-edit", gpui::size(gpui::px(1400.), gpui::px(6000.)), |jobs| {
            jobs.iter_mut().filter(|one| one.id.as_str() == "tool-edit").for_each(|one| one.waiting_for.push(walk.clone()));
        });
        assert_eq!(cards(cx), 1, "the card holds the build in front");
        view.update_in(cx, |view, window, cx| view.set_needs(true, None, window, cx));
        redraw(cx);
        assert!(!view.read_with(cx, |view, cx| view.needs_up("tool-edit", cx)), "no list is up");
        assert_eq!(cards(cx), 1, "the card stands as it did");
        assert!(!drawn(cx, Role::Region, "To review") && !drawn(cx, Role::Region, "Walks"), "and no list is drawn beside it");
    }

    /// One item at a time (his rules, 4 Dec): everything that waits on him is a dot of the one card, a walk as much as a build; the
    /// card opens on the item he last had in front; and once he puts that one away the next takes its place.
    #[gpui::test]
    fn everything_that_waits_is_a_dot_of_the_card_which_keeps_his_place_and_moves_on(cx: &mut gpui::TestAppContext) {
        let walk = |url: &str, text: &str| {
            let wire = format!(r#"{{"id":"walk:{url}","text":"{text}","since":"2026-11-09T14:20:00Z","source":"walk","act":{{"kind":"walk","target":"{url}"}}}}"#);
            ipc::decode::<ipc::WaitingItem>("walk", wire.as_bytes()).expect("a walk row decodes")
        };
        let (first, second) = (walk("armada://walk/docsIndex", "Walk the new index"), walk("armada://walk/blocks", "Walk the blocks"));
        let (view, cx) = super::super::parts_fold::rooted_job(cx, "ready-to-try", "tool-edit", gpui::size(gpui::px(1400.), gpui::px(6000.)), |jobs| {
            jobs.iter_mut().filter(|one| one.id.as_str() == "tool-edit").for_each(|one| one.waiting_for.extend([first.clone(), second.clone()]));
        });
        let ids = |view: &gpui::Entity<JobView>, cx: &mut gpui::VisualTestContext| view.read_with(cx, |view, cx| view.ask_queue("tool-edit", cx).iter().map(|one| one.item.id.clone()).collect::<Vec<_>>());
        let front = |view: &gpui::Entity<JobView>, cx: &mut gpui::VisualTestContext| view.read_with(cx, |view, cx| view.front_ask(cx).map(|(_, item)| item));
        let queue = ids(&view, cx);
        for walk in ["walk:armada://walk/docsIndex", "walk:armada://walk/blocks"] {
            assert!(queue.iter().any(|id| id == walk), "{walk} is one of the card's asks: {queue:?}");
        }
        assert!(drawn(cx, Role::Button, "Needs you: Walk the blocks") || drawn(cx, Role::Button, "Now: Needs you: Walk the blocks"), "and has its dot");
        // No list is drawn, however it is asked for.
        view.update_in(cx, |view, window, cx| view.set_needs(true, None, window, cx));
        redraw(cx);
        assert!(!view.read_with(cx, |view, cx| view.needs_up("tool-edit", cx)) && !drawn(cx, Role::Region, "Walks"), "no list");
        // He brings the first walk to the front, folds the band and opens it again: it is still in front.
        view.update_in(cx, |view, window, cx| view.ask_to_front("walk:armada://walk/docsIndex", window, cx));
        view.update_in(cx, |view, window, cx| view.fold_ask(true, window, cx));
        view.update_in(cx, |view, window, cx| view.fold_ask(false, window, cx));
        redraw(cx);
        assert_eq!(front(&view, cx).as_deref(), Some("walk:armada://walk/docsIndex"), "the card opens on the item he last had in front");
        assert!(drawn(cx, Role::Button, "Remove Walk the new index"), "drawn as its row, with its ×");
        // He puts it away: the next one takes its place, not the first.
        let next = queue[queue.iter().position(|id| id == "walk:armada://walk/docsIndex").expect("it is in the queue") + 1].clone();
        view.update_in(cx, |view, window, cx| view.dismiss_row("walk:armada://walk/docsIndex", None, false, window, cx));
        redraw(cx);
        assert!(!ids(&view, cx).iter().any(|id| id == "walk:armada://walk/docsIndex"), "it is gone from the card");
        assert_eq!(front(&view, cx), Some(next), "the card moves to the next item");
    }

    /// A restart is one more dot of the card (his word, 4 Dec): its words and its key stand in the card, the band keeps no key, and
    /// the key works from inside the card, with its mark.
    #[gpui::test]
    fn a_restart_is_a_dot_of_the_card_with_its_key_inside_and_none_on_the_band(cx: &mut gpui::TestAppContext) {
        let item = |wire: &str| ipc::decode::<ipc::WaitingItem>("waiting", wire.as_bytes()).expect("a waiting row decodes");
        let question = item(r#"{"id":"agent-q","text":"Which branch first?","since":"2026-11-09T14:20:00Z","source":"agent","options":[{"label":"main"},{"label":"preview"}]}"#);
        let restart = item(r#"{"id":"restart-preview","text":"Refresh the preview","since":"2026-11-09T14:21:00Z","source":"agent","act":{"kind":"run","target":"scripts/preview --restart"}}"#);
        let (view, cx) = super::super::parts_fold::rooted_job(cx, "ready-to-try", "tool-edit", gpui::size(gpui::px(1400.), gpui::px(6000.)), |jobs| {
            jobs.iter_mut().filter(|one| one.id.as_str() == "tool-edit").for_each(|one| one.waiting_for.extend([question.clone(), restart.clone()]));
        });
        let queue = view.read_with(cx, |view, cx| view.ask_queue("tool-edit", cx).iter().map(|one| one.item.id.clone()).collect::<Vec<_>>());
        for id in ["agent-q", "restart-preview"] {
            assert!(queue.iter().any(|one| one == id), "{id} is an ask of the card: {queue:?}");
        }
        let dot = |cx: &mut gpui::VisualTestContext, word: &str, name: &str| drawn(cx, Role::Button, &format!("{word}: {name}")) || drawn(cx, Role::Button, &format!("Now: {word}: {name}"));
        assert!(dot(cx, "Question", "Which branch first?") && dot(cx, "Needs you", "Refresh the preview"), "the question and the restart each have a dot");
        assert!(!drawn(cx, Role::Button, "Refresh preview"), "the band holds no restart key while the card holds it, and the question is in front");
        // The restart comes to the front: its words and its key stand in the card.
        view.update_in(cx, |view, window, cx| view.ask_to_front("restart-preview", window, cx));
        redraw(cx);
        assert!(drawn(cx, Role::Button, "Refresh preview"), "the key is inside the card");
        // Folded, the band shows no key either: the item in front, the dots and Review all.
        view.update_in(cx, |view, window, cx| view.fold_ask(true, window, cx));
        redraw(cx);
        assert!(!drawn(cx, Role::Button, "Refresh preview"), "the folded band holds no restart key");
        view.update_in(cx, |view, window, cx| view.fold_ask(false, window, cx));
        redraw(cx);
        // The key works from inside the card: a Fleet that is not connected fails the press, and the key says so.
        press(cx, Role::Button, "Refresh preview");
        let mark = view.read_with(cx, |view, _| view.dock_of("tool-edit").and_then(|dock| dock.runs.get("scripts/preview --restart").cloned()));
        assert!(matches!(mark, Some(super::super::dock::RunMark::Failed(_))), "the press reached the restart and its mark stands");
        assert!(drawn(cx, Role::Button, "Refresh preview"), "the key stays in the card");
    }

    /// One card (his word, 4 Dec): with a build in front and a walk waiting beside it, the band's press and ⌥⌘Y fold the card to
    /// the band and open it again. The list never stands over the card or in its place, whatever else the Job holds.
    #[gpui::test]
    fn the_band_and_its_key_fold_the_card_and_never_open_the_list_over_it(cx: &mut gpui::TestAppContext) {
        let cards = |cx: &mut gpui::VisualTestContext| {
            let mut cards = drawn_like(cx, Role::Article, &format!("{CARD}: "));
            cards.dedup();
            cards.len()
        };
        let wire = br#"{"id":"walk:armada://walk/docsIndex","text":"Walk the new index","since":"2026-11-09T14:20:00Z","source":"walk","act":{"kind":"walk","target":"armada://walk/docsIndex"}}"#;
        let walk = ipc::decode::<ipc::WaitingItem>("walk", wire).expect("a walk row decodes");
        let (view, cx) = super::super::parts_fold::rooted_job(cx, "ready-to-try", "tool-edit", gpui::size(gpui::px(1400.), gpui::px(6000.)), |jobs| {
            jobs.iter_mut().filter(|one| one.id.as_str() == "tool-edit").for_each(|one| one.waiting_for.push(walk.clone()));
        });
        let state = |view: &gpui::Entity<JobView>, cx: &mut gpui::VisualTestContext| view.read_with(cx, |view, cx| (view.needs_up("tool-edit", cx), view.ask_folded("tool-edit")));
        let no_list = |cx: &mut gpui::VisualTestContext| !drawn(cx, Role::Region, "To review") && !drawn(cx, Role::Region, "Walks") && !drawn(cx, Role::Region, "Questions");
        assert_eq!(cards(cx), 1, "the card holds the build in front");
        assert!(view.read_with(cx, |view, cx| view.folds("tool-edit", cx)), "the Job holds a list as well: the walk");
        for how in ["the band", "the key"] {
            let fold = |view: &gpui::Entity<JobView>, cx: &mut gpui::VisualTestContext| {
                if how == "the band" {
                    press(cx, Role::Button, "Needs you");
                } else {
                    view.update_in(cx, |view, window, cx| view.toggle_needs(window, cx));
                }
                redraw(cx);
            };
            fold(&view, cx);
            assert_eq!(state(&view, cx), (false, true), "{how} folds the card to the band");
            assert_eq!(cards(cx), 0, "{how}: the card is folded");
            assert!(no_list(cx), "{how}: no list is drawn in its place");
            fold(&view, cx);
            assert_eq!(state(&view, cx), (false, false), "{how} opens the card again");
            assert_eq!(cards(cx), 1, "{how}: the card is back");
            assert!(no_list(cx), "{how}: and the list is not drawn with it");
        }
        // A list asked for another way draws nothing, and the press still folds the card.
        view.update_in(cx, |view, window, cx| view.set_needs(true, None, window, cx));
        redraw(cx);
        assert_eq!(state(&view, cx), (false, false), "the list stays down, the card open");
        press(cx, Role::Button, "Needs you");
        assert_eq!(state(&view, cx), (false, true), "and the press folds the card");
        assert!(no_list(cx));
    }

    /// A stand-in Fleet that serves `older` to a read of the thread's page before the first, and an empty answer to any other.
    fn serving_older(older: &ipc::JobThread) -> u16 {
        use std::io::{BufRead, BufReader, Read, Write};
        let page = ipc::encode(older).expect("the page encodes");
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
        let port = listener.local_addr().expect("its address").port();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let page = page.clone();
                std::thread::spawn(move || {
                    let mut reader = BufReader::new(stream.try_clone().expect("the stream"));
                    let mut first = String::new();
                    if reader.read_line(&mut first).is_err() {
                        return;
                    }
                    let mut length = 0usize;
                    let mut line = String::new();
                    while reader.read_line(&mut line).is_ok_and(|read| read > 2) {
                        if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                            length = value.trim().parse().unwrap_or(0);
                        }
                        line.clear();
                    }
                    let mut sent = vec![0u8; length];
                    let _ = reader.read_exact(&mut sent);
                    // A read the Job keeps asking again unless it is answered in shape is told so; any other is left empty.
                    let session = first.split("session_id=").nth(1).and_then(|rest| rest.split(['&', ' ']).next()).unwrap_or("tool-edit").to_string();
                    let answer = match first.split_whitespace().nth(1).unwrap_or_default().split('?').next().unwrap_or_default() {
                        "/sessions/thread" if first.contains("before=") => page,
                        "/watches" => format!(r#"{{"session_id":"{session}","watches":[]}}"#),
                        "/sessions/graphs" => format!(r#"{{"session_id":"{session}","graphs":[],"feeds":[]}}"#),
                        _ => "{}".to_string(),
                    };
                    let mut stream = stream;
                    let _ = write!(stream, "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{answer}", answer.len());
                });
            }
        });
        port
    }

    /// Fleet serves a thread newest first, so a Job whose one open build lies beyond the first page has a Ready to try row and no
    /// card to try among what Bridge holds. The press on the row opens nothing and shuts nothing meanwhile; the older page is read
    /// at once, and the next press opens the review sheet on that build.
    #[gpui::test]
    fn a_build_beyond_the_first_page_is_read_and_the_row_then_opens_the_sheet_on_it(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            crate::look::init(cx);
        });
        let jobs = crate::mock::jobs("ready-to-try").expect("the fixture decodes");
        let threads = crate::mock::threads("ready-to-try").expect("the threads decode");
        let mut first = threads.get("tool-edit").expect("the Job's thread").clone();
        let asking = |item: &ThreadItem| matches!(item, ThreadItem::ReadyToTry(card) if matches!(card.state, ipc::ReadyState::Open | ipc::ReadyState::Later));
        let (open, rest): (Vec<ThreadItem>, Vec<ThreadItem>) = first.items.drain(..).partition(|item| asking(item));
        assert!(!open.is_empty(), "the fixture has a build to try");
        first.items = rest;
        first.older = Some("page-1".into());
        let older = ipc::JobThread { session_id: first.session_id.clone(), head: first.head.clone(), items: open, older: None };
        let fleet = cx.new(crate::fleet::FleetConnection::idle);
        fleet.update(cx, |fleet, _| fleet.hold_threads([first]));
        let list = cx.new(|cx| crate::jobs::JobsList::mock_over(&jobs, fleet.clone(), cx));
        let (view, cx) = cx.add_window_view({
            let list = list.clone();
            move |window, cx| JobView::new(list, Some(threads), window, cx)
        });
        cx.simulate_resize(gpui::size(gpui::px(1400.), gpui::px(6000.)));
        list.update(cx, |list, cx| list.open("tool-edit".into(), cx));
        redraw(cx);
        let holds_build = |view: &gpui::Entity<JobView>, cx: &mut gpui::VisualTestContext| view.read_with(cx, |view, cx| view.thread("tool-edit", cx).is_some_and(|held| held.items.iter().any(asking)));
        assert!(!holds_build(&view, cx), "the first page holds no build to try");
        // Not read yet (Fleet is not connected), the press opens nothing and leaves the band as it is.
        view.update_in(cx, |view, window, cx| view.set_needs(true, None, window, cx));
        let pressed = view.update_in(cx, |view, window, cx| view.open_named("try:tool-edit", window, cx));
        assert!(!pressed && !view.read_with(cx, |view, _| view.review_open()), "nothing opens");
        // The older page lands; the Job's row still stands, so the sheet opens on the build.
        let port = serving_older(&older);
        fleet.update(cx, |fleet, cx| fleet.connect_at(port, cx));
        view.update(cx, |view, cx| view.sync(&"tool-edit".into(), cx));
        for _ in 0..50 {
            redraw(cx);
            std::thread::sleep(std::time::Duration::from_millis(20));
            if holds_build(&view, cx) {
                break;
            }
        }
        assert!(holds_build(&view, cx), "the older page is read, with no press");
        view.update_in(cx, |view, window, cx| view.open_named("try:tool-edit", window, cx));
        redraw(cx);
        assert!(view.read_with(cx, |view, _| view.review_open()), "the review sheet opens on the build");
    }

    /// Looks good on the card approves the build in front once the preview holds it, and Ask for changes opens its note there.
    #[gpui::test]
    fn looks_good_on_the_card_approves_the_build_in_front(cx: &mut gpui::TestAppContext) {
        let (view, cx) = on_screen_all_in_preview(cx, "tool-edit", 1400.);
        press(cx, Role::Button, "Ask for changes");
        redraw(cx);
        assert!(drawn(cx, Role::Button, "Send"), "Ask for changes opens the build's note in the card");
        press(cx, Role::Button, "Looks good");
        redraw(cx);
        let sent = view.read_with(cx, |view, _| view.mock_ready.last().map(|one| one.answer.clone()));
        assert!(matches!(sent, Some(ipc::ReadyAnswer::LooksGood)), "Looks good is sent with the build: {sent:?}");
    }

    fn is_ready_row(thing: &Thing) -> bool {
        matches!(thing, Thing::Row(row) if row.source == ipc::WaitingSource::ReadyToTry)
    }

    #[gpui::test]
    fn a_ready_row_alone_is_a_row_of_the_band(cx: &mut gpui::TestAppContext) {
        let (view, cx) = on_screen(cx, "tool-edit", 1400.);
        view.read_with(cx, |view, cx| {
            let groups = view.groups("tool-edit", cx);
            assert!(groups.iter().flat_map(|group| &group.things).any(is_ready_row), "the row stands in the band's sections");
        });
    }

    #[gpui::test]
    fn a_question_first_leaves_the_build_behind_it_on_the_card_and_the_thread_draws_no_card_for_it(cx: &mut gpui::TestAppContext) {
        let wire = r#"{"id":"pick","text":"Which colour","since":"2026-11-16T10:00:00Z","source":"agent","act":{"kind":"answer","target":"pick"},"options":[{"label":"Blue"},{"label":"Green"}]}"#;
        let question = ipc::decode::<ipc::WaitingItem>("item", wire.as_bytes()).expect("an item decodes");
        let (view, cx) = on_screen_waiting(cx, "tool-edit", 1400., 6000., false, vec![question], false);
        redraw(cx);
        // The Needs you card holds every ask, so the build waits on it behind the question, and the thread draws no card for it.
        view.read_with(cx, |view, cx| {
            let queue: Vec<_> = view.ask_queue("tool-edit", cx).into_iter().map(|one| (one.item.kind, one.item.id)).collect();
            assert!(queue.iter().any(|one| one.0 == super::super::review::Kind::Question), "the question waits on the card: {queue:?}");
            assert!(queue.iter().any(|one| one.0 == super::super::review::Kind::Build), "the build waits on the card behind it: {queue:?}");
        });
        assert!(drawn_like(cx, Role::Group, "Ready to try").is_empty() && drawn_like(cx, Role::Article, "Ready to try:").is_empty(), "the thread draws no card for the build");
    }

    /// The review panel's chosen build, and how many builds it lists.
    fn panel_of(view: &gpui::Entity<JobView>, cx: &mut gpui::VisualTestContext) -> Option<(String, usize)> {
        view.read_with(cx, |view, _| {
            let review = view.review().filter(|review| review.open)?;
            let chosen = view.review_chosen()?;
            assert_eq!(chosen.kind, super::super::review::Kind::Build, "the panel holds the Job's builds");
            Some((chosen.id, review.groups.iter().map(|group| group.items.len()).sum()))
        })
    }

    #[gpui::test]
    fn the_jobs_ready_to_try_item_opens_the_review_panel_with_every_open_build_and_the_newest_chosen(cx: &mut gpui::TestAppContext) {
        // While a build is open the card is pinned and Needs you draws no row for it, so the item comes in from For you or Now.
        let (view, cx) = on_screen_high(cx, "tool-edit", 1400., 700.);
        view.update_in(cx, |view, window, cx| view.open_artifact("tool-edit", "try:tool-edit", window, cx));
        redraw(cx);
        assert_eq!(panel_of(&view, cx), Some((id_of(&view, BARE, cx), 3)), "the three open builds are listed, the newest chosen");
        assert!(drawn(cx, Role::Region, BARE), "its detail stands in the panel");
        for answer in ["Looks good", "Ask for changes"] {
            assert!(drawn(cx, Role::Button, answer), "with its answer {answer}");
        }
        cx.simulate_keystrokes("escape");
        redraw(cx);
        assert_eq!(panel_of(&view, cx), None, "Esc closes the panel");
    }

    #[gpui::test]
    fn a_try_id_and_a_builds_own_id_open_the_review_panel_on_that_build(cx: &mut gpui::TestAppContext) {
        let (view, cx) = on_screen(cx, "tool-edit", 1400.);
        view.update_in(cx, |view, window, cx| view.open_artifact("tool-edit", "try:tool-edit", window, cx));
        redraw(cx);
        assert_eq!(panel_of(&view, cx), Some((id_of(&view, BARE, cx), 3)), "the Job's row chooses its newest open build");
        view.update_in(cx, |view, window, cx| view.close_review(window, cx));
        let shot = id_of(&view, SHOT, cx);
        assert!(view.update_in(cx, |view, window, cx| view.open_named(&shot, window, cx)));
        redraw(cx);
        assert_eq!(panel_of(&view, cx), Some((shot, 3)), "a build's own id chooses it");
        assert!(drawn(cx, Role::Region, SHOT), "its detail stands in the panel");
        view.update_in(cx, |view, window, cx| view.close_review(window, cx));
        assert!(!view.update_in(cx, |view, window, cx| view.open_named("try:native/gone@0000", window, cx)), "a build the thread no longer holds opens nothing");
        assert_eq!(panel_of(&view, cx), None);
    }

    #[gpui::test]
    fn an_answer_in_the_panel_is_sent_with_the_build_and_the_next_open_build_comes_up(cx: &mut gpui::TestAppContext) {
        let (view, cx) = on_screen(cx, "tool-edit", 1400.);
        view.update_in(cx, |view, window, cx| view.open_artifact("tool-edit", "try:tool-edit", window, cx));
        redraw(cx);
        press(cx, Role::Button, "Looks good");
        view.read_with(cx, |view, _| {
            let sent = view.mock_ready.last().expect("the answer is sent");
            assert_eq!((sent.answer.clone(), sent.branch.as_str()), (ReadyAnswer::LooksGood, "native/reviewer-brief"));
        });
        let bare = id_of(&view, BARE, cx);
        let chosen = panel_of(&view, cx).map(|(id, _)| id).expect("the panel stays up");
        assert_ne!(chosen, bare, "the next open build is chosen");
        assert!([id_of(&view, FULL, cx), id_of(&view, SHOT, cx)].contains(&chosen));
    }

    #[gpui::test]
    fn a_build_that_is_the_first_ask_stands_in_the_needs_you_card_and_nowhere_else(cx: &mut gpui::TestAppContext) {
        let (view, cx) = on_screen(cx, "tool-edit", 1400.);
        let first = view.read_with(cx, |view, cx| view.first_ask("tool-edit", cx)).expect("a build is open");
        assert_eq!(first.kind, super::super::review::Kind::Build, "the Job's first ask is a build");
        assert!(drawn_like(cx, Role::Group, "Ready to try").is_empty(), "the thread draws no card for the builds");
        assert!(drawn(cx, Role::Article, &format!("{CARD}: {}", first.name)), "the card over the box holds it");
        for answer in ["Looks good", "Ask for changes", "More"] {
            assert!(drawn(cx, Role::Button, answer), "with its answer {answer}");
        }
    }

    #[gpui::test]
    fn a_build_put_off_stays_a_row_in_a_job_with_no_ready_to_try_item(cx: &mut gpui::TestAppContext) {
        // Under the label root, so the book holds the last frame alone and the row is counted once.
        let (view, cx) = super::super::parts_fold::rooted_job(cx, "ready-to-try", "tool-done", gpui::size(gpui::px(1400.), gpui::px(6000.)), |_| {});
        let asks = view.read_with(cx, |view, cx| view.job_asks("tool-done", None, cx));
        assert!(asks.iter().all(|one| one.kind != super::super::review::Kind::Build), "nothing waits on him for its builds: {asks:?}");
        let row = drawn_like(cx, Role::Button, "Toast pile drawn as a stack, Later until ");
        assert_eq!(row.len(), 1, "the build put off is a row that says when it comes back: {row:?}");
        press(cx, Role::Button, &row[0]);
        assert_eq!(view.read_with(cx, |view, _| view.review_open()), true, "a press on it opens the review sheet on it");
    }

    #[gpui::test]
    fn once_every_build_is_answered_each_reads_as_a_line_where_it_happened(cx: &mut gpui::TestAppContext) {
        let (view, cx) = on_screen_all_in_preview(cx, "tool-edit", 1400.);
        for about in [FULL, SHOT, BARE] {
            let card = card_of(&view, about, cx);
            view.update_in(cx, |view, window, cx| view.answer_ready(super::super::acts::SHEET, &card, ReadyAnswer::LooksGood, window, cx));
            redraw(cx);
        }
        for about in ["Chip takes the stale colour", FULL, SHOT, BARE] {
            assert!(!drawn_like(cx, Role::ListItem, &format!("Ready to try: {about}")).is_empty(), "{about} is a line where it happened");
        }
    }

    #[gpui::test]
    fn a_press_on_a_builds_dot_brings_that_build_to_the_card(cx: &mut gpui::TestAppContext) {
        let (view, cx) = on_screen(cx, "tool-edit", 1400.);
        for about in [SHOT, FULL] {
            let id = id_of(&view, about, cx);
            // What a press on its dot runs.
            view.update_in(cx, |view, window, cx| view.ask_to_front(&id, window, cx));
            redraw(cx);
            assert_eq!(view.read_with(cx, |view, _| view.dock_of("tool-edit").and_then(|dock| dock.ask_front.clone())), Some(id));
            assert!(drawn(cx, Role::Article, &format!("{CARD}: {about}")), "{about} stands in the card");
            assert!(drawn(cx, Role::Button, &format!("Now: {CARD}: {about}")), "and its dot is the one in front");
        }
    }

    #[gpui::test]
    fn the_card_holds_the_build_with_its_three_answers(cx: &mut gpui::TestAppContext) {
        let (view, cx) = on_screen(cx, "tool-edit", 2400.);
        bring(&view, FULL, cx);
        assert!(drawn(cx, Role::Toolbar, "Answers"));
        for name in ["Looks good", "Ask for changes", "More"] {
            assert!(drawn(cx, Role::Button, name), "{name} is on the card");
        }
        press(cx, Role::Button, "More");
        for name in ["Show me how", "Skip", "Remind me"] {
            assert!(drawn(cx, Role::MenuItem, name), "{name} stands under More: {:?}", drawn_like(cx, Role::MenuItem, ""));
        }
    }

    #[gpui::test]
    fn skip_on_the_card_sends_it_and_the_build_reads_skipped(cx: &mut gpui::TestAppContext) {
        let (view, cx) = on_screen(cx, "tool-edit", 1400.);
        bring(&view, FULL, cx);
        press(cx, Role::Button, "More");
        press(cx, Role::MenuItem, "Skip");
        view.read_with(cx, |view, _| assert!(matches!(view.mock_ready.last().map(|sent| &sent.answer), Some(ReadyAnswer::Skip))));
        assert!(drawn(cx, Role::ListItem, &format!("Ready to try: {FULL}, Skipped")), "the skipped build is one line that says so");
    }

    #[gpui::test]
    fn a_build_answered_withdrawn_or_replaced_still_folds_to_one_line_and_a_put_off_one_is_a_row(cx: &mut gpui::TestAppContext) {
        let (_view, cx) = on_screen(cx, "tool-done", 1400.);
        for line in [
            "Ready to try: Clock sits under the chip, Needs rework",
            "Ready to try: Arrows with words, Withdrawn",
            "Ready to try: Rail layout for the Jobs list, Replaced by a newer build",
        ] {
            assert!(drawn(cx, Role::ListItem, line), "{line} stands as a line");
        }
        assert!(!drawn_like(cx, Role::Button, "Toast pile drawn as a stack, Later until ").is_empty(), "a build put off says when it comes back, as a row");
        assert!(drawn_like(cx, Role::ListItem, "Ready to try: Toast pile").is_empty(), "and is no line of its own");
        for gone in ["Looks good", "Needs rework", "Show me how", "Remind me"] {
            assert!(!drawn(cx, Role::Button, gone), "the thread has no {gone} button");
        }
    }

    #[gpui::test]
    fn a_refused_answer_on_the_card_takes_it_back_and_says_fleets_sentence_under_its_buttons(cx: &mut gpui::TestAppContext) {
        let (view, cx) = on_screen(cx, "tool-edit", 1400.);
        bring(&view, FULL, cx);
        let held = card_of(&view, FULL, cx);
        // What Remind me's menu sends for a time already past, as the card sends it.
        let past = Instant::carried((Local::now() - chrono::Duration::hours(1)).to_rfc3339());
        view.update_in(cx, |view, window, cx| view.answer_ready(super::super::acts::SHEET, &held, ReadyAnswer::Remind { until: past }, window, cx));
        redraw(cx);
        let said = view.read_with(cx, |view, _| view.pages.get(view.shown.as_ref().expect("shown")).and_then(|page| page.cards.said.get(&held.id).map(|why| why.to_string())));
        assert_eq!(said.as_deref(), Some("a time to remind him at that has not passed"));
        assert!(status_in(cx, "Refused", CARD), "the sentence stands on the card where he answered");
        assert!(drawn(cx, Role::Article, &format!("{CARD}: {FULL}")) && drawn(cx, Role::Button, "Looks good"), "the build stays on the card, still to answer");
    }

    #[gpui::test]
    fn with_every_build_answered_needs_you_holds_one_item_for_the_job_with_a_plain_dismiss_and_no_answer(cx: &mut gpui::TestAppContext) {
        let (view, cx) = on_screen_waiting(cx, "tool-edit", 1400., 6000., false, Vec::new(), true);
        view.update_in(cx, |view, window, cx| view.set_needs(true, None, window, cx));
        redraw(cx);
        assert!(drawn(cx, Role::Button, "Needs you"), "the row is the Job's only way to the builds");
        assert!(!drawn_like(cx, Role::Button, "Open Ready to try").is_empty(), "one item stands for the Job, however many builds");
        assert!(!drawn_like(cx, Role::Button, "Remove Ready to try").is_empty(), "a plain dismiss puts it away");
        assert!(drawn_like(cx, Role::Button, "Answer Ready to try").is_empty(), "no disabled Answer stands on it");
    }

    /// Whether a Refresh preview button is drawn inside the labelled element whose name starts with `inside`.
    fn refresh_in(cx: &mut gpui::VisualTestContext, inside: &str) -> bool {
        key_in(cx, "Refresh preview", inside)
    }

    /// Whether a status named `name` is drawn inside the labelled element whose name starts with `inside`.
    fn status_in(cx: &mut gpui::VisualTestContext, name: &str, inside: &str) -> bool {
        cx.update(|window, cx| {
            let id = window.window_handle().window_id();
            cx.global::<crate::labels::LabelBook>().drawn(id).iter().any(|one| one.role == Role::Status && one.name == name && one.path.iter().any(|name| name.starts_with(inside)))
        })
    }

    fn key_in(cx: &mut gpui::VisualTestContext, key: &str, inside: &str) -> bool {
        cx.update(|window, cx| {
            let id = window.window_handle().window_id();
            cx.global::<crate::labels::LabelBook>().drawn(id).iter().any(|one| one.role == Role::Button && one.name == key && one.path.iter().any(|name| name.starts_with(inside)))
        })
    }

    #[gpui::test]
    fn refresh_preview_stands_on_the_card_while_its_build_is_not_in_the_preview(cx: &mut gpui::TestAppContext) {
        let (view, cx) = on_screen(cx, "tool-edit", 1400.);
        bring(&view, SHOT, cx);
        assert!(drawn(cx, Role::Button, "Refresh preview"), "the card offers it");
        assert!(refresh_in(cx, CARD), "inside the card");
    }

    #[gpui::test]
    fn a_build_not_in_the_preview_says_so_and_offers_refresh(cx: &mut gpui::TestAppContext) {
        let (view, cx) = on_screen(cx, "tool-edit", 1400.);
        bring(&view, SHOT, cx);
        assert!(drawn(cx, Role::Status, "Not in your preview yet"), "the card says it");
        assert_eq!(super::super::ready_card::built_label(&Preview::NotIn).0, "Not in your preview yet", "and so does the built picture's frame");
        assert!(refresh_in(cx, CARD), "Refresh preview stands on the card");
    }

    #[gpui::test]
    fn the_same_build_in_the_preview_has_no_refresh_and_takes_the_answers(cx: &mut gpui::TestAppContext) {
        let (view, cx) = on_screen(cx, "tool-edit", 1400.);
        bring(&view, FULL, cx);
        assert!(!drawn(cx, Role::Status, "Not in your preview yet"), "nothing holds it off");
        assert!(!refresh_in(cx, &format!("{CARD}: {FULL}")), "nothing to refresh");
        assert_eq!(super::super::ready_card::built_label(&Preview::In).0, "Built \u{b7} in the preview");
        press(cx, Role::Button, "More");
        for name in ["Show me how", "Skip", "Remind me"] {
            assert!(drawn(cx, Role::MenuItem, name), "{name} is under More on a build the preview holds");
        }
    }

    /// Fleet's offers holding the build titled `about`, at its branch and tip, in `state`.
    fn offers_of(about: &str, state: &str, why: Option<&str>) -> ipc::PreviewOffers {
        let threads = crate::mock::threads("ready-to-try").expect("the threads decode");
        let card = threads
            .values()
            .flat_map(|thread| &thread.items)
            .find_map(|item| match item {
                ThreadItem::ReadyToTry(card) if card.about == about => Some(card.clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("the thread holds a build titled {about}"));
        let why = why.map_or(String::new(), |why| format!(r#","why":"{why}""#));
        let wire = format!(
            r#"{{"offers":[{{"branch":"{}","tip":"{}","session_id":"tool-edit","title":"Tool edit","about":"{about}","offered_at":"2026-11-15T14:10:00Z","state":"{state}","in_build":false{why}}}]}}"#,
            card.branch, card.tip
        );
        ipc::decode::<ipc::PreviewOffers>("offers", wire.as_bytes()).expect("offers")
    }

    fn offers_held(fleet: &gpui::Entity<crate::fleet::FleetConnection>, offers: ipc::PreviewOffers, cx: &mut gpui::VisualTestContext) {
        fleet.update(cx, |fleet, cx| {
            fleet.hold_offers(offers);
            cx.notify();
        });
        redraw(cx);
    }

    #[gpui::test]
    fn a_build_fleet_is_still_checking_says_so_and_its_refresh_is_off(cx: &mut gpui::TestAppContext) {
        let (fleet, cx) = on_screen_over_fleet(cx, "tool-edit");
        offers_held(&fleet, offers_of(SHOT, "checking", None), cx);
        to_front(cx, SHOT);
        assert!(drawn(cx, Role::Status, "Checking that the build will work"), "the card says Fleet is still checking it");
        assert!(!drawn(cx, Role::Status, "Not in your preview yet"), "not a word that sends him to Refresh");
        assert!(refresh_in(cx, CARD), "Refresh stands where he looks for it");
    }

    #[gpui::test]
    fn a_build_whose_check_failed_is_off_the_list_and_its_refresh_is_off(cx: &mut gpui::TestAppContext) {
        let (fleet, cx) = on_screen_over_fleet(cx, "tool-edit");
        offers_held(&fleet, offers_of(SHOT, "failed", Some("conflicts with main in src/queue.rs")), cx);
        to_front(cx, SHOT);
        assert!(drawn(cx, Role::Status, "Off the preview list"), "the card says the check failed it");
        assert!(refresh_in(cx, CARD), "Refresh stands, off");
    }

    #[gpui::test]
    fn a_build_fleet_checked_ready_offers_refresh(cx: &mut gpui::TestAppContext) {
        let (fleet, cx) = on_screen_over_fleet(cx, "tool-edit");
        offers_held(&fleet, offers_of(SHOT, "ready", None), cx);
        to_front(cx, SHOT);
        assert!(drawn(cx, Role::Status, "Not in your preview yet"), "ready and not built reads as before");
        assert!(refresh_in(cx, CARD), "Refresh brings it in");
        assert!(!drawn(cx, Role::Status, "Checking that the build will work"), "nothing holds it off");
    }

    #[test]
    fn only_a_build_fleet_checked_ready_takes_a_refresh() {
        assert!(Preview::NotIn.refreshes());
        for off in [Preview::In, Preview::Checking, Preview::Off(None)] {
            assert!(!off.refreshes(), "{off:?}");
        }
    }

}
