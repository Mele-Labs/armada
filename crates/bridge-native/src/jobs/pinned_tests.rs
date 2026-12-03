//! The two cards pinned in the list, and the folds of its group heads: which Jobs stand on a card and in no group, what the
//! Preview card's head says, and what he folded and what that keeps.

use super::built_tests::{offers, two};
use super::*;
use crate::look::token;

fn ledger(all: &[SessionRecord], builds: &built::Builds, group: Group, hide_done: bool) -> Vec<Line> {
    lines_led(all, &[], Scope::Active, "", &[], &Names::default(), None, None, &[], group, hide_done, &leads::Leads::default(), builds)
}

fn builds_of(rows: &[(&str, &str, bool, Option<&str>)]) -> built::Builds {
    built::Builds::of(Some(&offers(rows)))
}

/// The card heads, in the order drawn.
fn cards(lines: &[Line]) -> Vec<&Card> {
    lines.iter().filter_map(|line| if let Line::Card(card) = line { Some(card) } else { None }).collect()
}

/// Each Job id the list draws, with the card it stands on, if any.
fn pinned(lines: &[Line], kind: CardKind) -> Vec<String> {
    lines
        .iter()
        .filter_map(|line| match line {
            Line::Job(row) if row.pin.as_ref().is_some_and(|pin| pin.kind == kind) => Some(row.id.to_string()),
            _ => None,
        })
        .collect()
}

/// The Jobs drawn under a group heading, on no card.
fn under(lines: &[Line], name: &str) -> Vec<String> {
    let mut at = lines.iter().skip_while(|line| !matches!(line, Line::Group(head) if head.name == name)).skip(1);
    std::iter::from_fn(|| match at.next() {
        Some(Line::Job(row)) => Some(Some(row.id.to_string())),
        _ => None,
    })
    .flatten()
    .collect()
}

fn heads(lines: &[Line]) -> Vec<String> {
    lines.iter().filter_map(|line| if let Line::Group(head) = line { Some(head.name.to_string()) } else { None }).collect()
}

fn drawn_times(lines: &[Line], id: &str) -> usize {
    lines.iter().filter(|line| matches!(line, Line::Job(row) if row.id.as_ref() == id)).count()
}

fn done(all: &mut [SessionRecord], id: &str) {
    let job = all.iter_mut().find(|job| job.id.as_str() == id).expect("the job");
    job.mark = Some(JobMark { state: JobState::Done, lamp: JobLamp::Idle, group: JobGroup::Done });
}

// -- the Preview card -----------------------------------------------------------------------------------------

#[test]
fn a_ready_job_with_an_offer_stands_on_the_preview_card_and_in_no_group_in_every_grouping() {
    let builds = builds_of(&[("mock-02", "ready", true, None)]);
    for group in [Group::State, Group::Project, Group::List] {
        let lines = ledger(&two(), &builds, group, false);
        assert!(matches!(lines.first(), Some(Line::Card(card)) if card.kind == CardKind::Preview), "{group:?}: the card heads the list");
        assert_eq!(pinned(&lines, CardKind::Preview), ["mock-02"], "{group:?}");
        assert_eq!(drawn_times(&lines, "mock-02"), 1, "{group:?}: drawn on the card only");
        assert!(!heads(&lines).iter().any(|name| name == "In your preview" || name == "Ready to try"), "{group:?}: no group holds it");
    }
    let lines = ledger(&two(), &builds, Group::State, false);
    assert_eq!(under(&lines, "Idle"), ["mock-09"], "a Job with no offer stays in its group");
}

#[test]
fn a_ready_job_that_offered_no_build_stays_in_ready_to_try_and_no_card_is_drawn() {
    for (name, builds) in [("an offer of a Job not in the list", builds_of(&[("mock-77", "ready", true, None)])), ("no offers", built::Builds::default()), ("an empty list", builds_of(&[]))] {
        let lines = ledger(&two(), &builds, Group::State, false);
        assert_eq!(under(&lines, "Ready to try"), ["mock-02"], "{name}");
        assert!(cards(&lines).iter().all(|card| card.kind != CardKind::Preview), "{name}: no Preview card without a row");
    }
}

#[test]
fn the_preview_card_stands_before_needs_you() {
    let mut all = two();
    let ask = r#"{"id":"ask:1","text":"May I touch paging.rs?","since":"2026-11-09T14:20:00Z","source":"ask_card"}"#;
    let asking = all.iter_mut().find(|job| job.id.as_str() == "mock-09").expect("mock-09");
    asking.mark = Some(JobMark { state: JobState::Waiting, lamp: JobLamp::Needs, group: JobGroup::Needs });
    asking.waiting_for.push(ipc::decode::<ipc::WaitingItem>("WaitingItem", ask.as_bytes()).expect("an item"));
    let lines = ledger(&all, &builds_of(&[("mock-02", "ready", false, None)]), Group::State, false);
    let at = |find: &dyn Fn(&Line) -> bool| lines.iter().position(find).expect("drawn");
    let card = at(&|line| matches!(line, Line::Card(card) if card.kind == CardKind::Preview));
    let needs = at(&|line| matches!(line, Line::Group(head) if head.name == "Needs you"));
    assert!(card < needs, "the card at {card}, Needs you at {needs}");
    assert_eq!(under(&lines, "Needs you"), ["mock-09"]);
}

#[test]
fn a_card_row_carries_where_its_build_stands_and_whether_fleet_is_rebuilding_it() {
    let mut builds = builds_of(&[("mock-02", "ready", false, None)]);
    let built_of = |lines: &[Line]| lines.iter().find_map(|line| match line {
        Line::Job(row) => row.pin.as_ref().and_then(|pin| pin.built.clone()),
        _ => None,
    });
    assert_eq!(built_of(&ledger(&two(), &builds, Group::State, false)), Some((built::Built::NotIn, false)));
    builds.refresh.building = true;
    assert_eq!(built_of(&ledger(&two(), &builds, Group::State, false)), Some((built::Built::NotIn, true)));
}

// -- the Preview card's head ----------------------------------------------------------------------------------

fn said_and_hue(rows: &[built::Built], refresh: &built::Refresh) -> (String, crate::look::Token) {
    (built::state_said(rows, refresh), built::state_hue(rows, refresh))
}

#[test]
fn the_state_line_and_hue_read_a_rebuild_first_then_a_failed_one_then_what_the_rows_say() {
    use built::Built::{Checking, In, NotIn, Off};
    let calm = built::Refresh::default();
    let building = built::Refresh { building: true, failed: Some("E0308".into()), stage: None };
    let failed = built::Refresh { building: false, failed: Some("E0308 in jobs.rs".into()), stage: None };
    for (what, rows, refresh, said, hue) in [
        ("building, even with a failure kept", vec![NotIn], &building, "Building", token::STATUS_RUNNING),
        ("failed beats a Not in row", vec![In, NotIn], &failed, "Refresh failed: E0308 in jobs.rs", token::STATUS_COMPLETED_FAILED),
        ("a Not in row", vec![In, NotIn], &calm, "Not in your preview yet", token::STATUS_AWAITING_REVIEW),
        ("an Off row reads as Not in", vec![In, Off(None)], &calm, "Not in your preview yet", token::STATUS_AWAITING_REVIEW),
        ("Not in beats Checking", vec![Checking, NotIn], &calm, "Not in your preview yet", token::STATUS_AWAITING_REVIEW),
        ("Checking alone", vec![In, Checking], &calm, "Checking", token::STATUS_RUNNING),
        ("every row in", vec![In, In], &calm, "All in your preview", token::STATUS_COMPLETED_SUCCESS),
    ] {
        assert_eq!(said_and_hue(&rows, refresh), (said.to_string(), hue), "{what}");
    }
}

#[test]
fn the_card_head_wears_the_state_line_and_the_refresh_key_only_while_a_row_is_not_in() {
    let head = |rows: &[(&str, &str, bool, Option<&str>)], building: bool| {
        let mut builds = builds_of(rows);
        builds.refresh.building = building;
        cards(&ledger(&two(), &builds, Group::State, false)).into_iter().find(|card| card.kind == CardKind::Preview).cloned().expect("the Preview card")
    };
    let not_in = head(&[("mock-02", "ready", false, None)], false);
    assert_eq!((not_in.key.clone(), not_in.said.as_deref()), (CardKey::Refresh, Some("Not in your preview yet")));
    let all_in = head(&[("mock-02", "ready", true, None)], false);
    assert_eq!((all_in.key.clone(), all_in.said.as_deref(), all_in.hue), (CardKey::None, Some("All in your preview"), token::STATUS_COMPLETED_SUCCESS));
    let checking = head(&[("mock-02", "checking", false, None)], false);
    assert_eq!((checking.key.clone(), checking.said.as_deref()), (CardKey::None, Some("Checking")), "a build still being checked has nothing to refresh");
    let building = head(&[("mock-02", "ready", false, None)], true);
    assert!(matches!(building.key, CardKey::Refreshing(_)), "the key turns and takes no press while it builds: {:?}", building.key);
    assert_eq!(building.said.as_deref(), Some("Building"));
}

// -- the chips ------------------------------------------------------------------------------------------------

#[test]
fn each_build_chip_has_its_glyph_word_and_hue_and_a_not_in_build_reads_building_while_fleet_rebuilds() {
    use built::Built::{Checking, In, NotIn, Off};
    for (built, building, glyph, word, hue) in [
        (In, false, "circle-check", "In build", token::STATUS_COMPLETED_SUCCESS),
        (NotIn, false, "refresh-cw", "Refresh adds it", token::STATUS_AWAITING_REVIEW),
        (NotIn, true, "loader-circle", "Building", token::STATUS_RUNNING),
        (Checking, false, "loader-circle", "Checking", token::STATUS_RUNNING),
        (Off(None), false, "circle-x", "Failed", token::STATUS_COMPLETED_FAILED),
        (Off(Some("E0308".into())), false, "circle-x", "Failed", token::STATUS_COMPLETED_FAILED),
        (In, true, "circle-check", "In build", token::STATUS_COMPLETED_SUCCESS),
    ] {
        assert_eq!(built.chip(building), (glyph, word, hue), "{built:?} building={building}");
    }
    assert_eq!(NotIn.chip_said(true), "Your Mac is building the preview");
    assert_eq!(NotIn.chip_said(false), NotIn.said());
    assert_eq!(In.chip_said(true), In.said(), "only a build that is not in reads as building");
}

// -- the Done card --------------------------------------------------------------------------------------------

#[test]
fn done_jobs_stand_on_a_done_card_at_the_foot_and_the_done_group_is_gone() {
    let mut all = two();
    done(&mut all, "mock-09");
    for group in [Group::State, Group::Project, Group::List] {
        let lines = ledger(&all, &built::Builds::default(), group, false);
        assert!(matches!(lines.iter().rev().find(|line| matches!(line, Line::Card(_) | Line::Group(_))), Some(Line::Card(card)) if card.kind == CardKind::Done), "{group:?}: the Done card is the last head");
        assert_eq!(pinned(&lines, CardKind::Done), ["mock-09"], "{group:?}");
        assert!(matches!(lines.last(), Some(Line::Job(row)) if row.id.as_ref() == "mock-09" && row.pin.is_some()), "{group:?}: its rows end the list");
        assert_eq!(drawn_times(&lines, "mock-09"), 1, "{group:?}");
        assert!(!heads(&lines).iter().any(|name| name == "Done"), "{group:?}: no Done group");
        let head = cards(&lines).into_iter().find(|card| card.kind == CardKind::Done).expect("the card");
        assert_eq!((head.key.clone(), head.said.clone()), (CardKey::EndAll, None));
    }
}

#[test]
fn the_done_card_follows_the_preview_card_and_every_group() {
    let mut all = two();
    let mut idle = all.iter().find(|job| job.id.as_str() == "mock-09").cloned().expect("mock-09");
    idle.id = ipc::SessionId::carried("mock-done");
    all.push(idle);
    done(&mut all, "mock-done");
    let lines = ledger(&all, &builds_of(&[("mock-02", "ready", true, None)]), Group::State, false);
    let kinds: Vec<String> = lines
        .iter()
        .map(|line| match line {
            Line::Card(card) => format!("card {:?}", card.kind),
            Line::Group(head) => format!("group {}", head.name),
            Line::Job(row) => format!("job {}", row.id),
            Line::Asleep(_) => "asleep".into(),
        })
        .collect();
    assert_eq!(kinds, ["card Preview", "job mock-02", "group Idle", "job mock-09", "card Done", "job mock-done"]);
}

#[test]
fn the_done_jobs_switch_off_hides_the_done_card_and_its_jobs() {
    let mut all = two();
    done(&mut all, "mock-09");
    let shown = ledger(&all, &built::Builds::default(), Group::State, false);
    let hidden = ledger(&all, &built::Builds::default(), Group::State, true);
    assert_eq!(cards(&shown).len(), 1);
    assert!(cards(&hidden).is_empty(), "no card while the switch is off");
    assert_eq!(drawn_times(&hidden, "mock-09"), 0);
    assert_eq!(drawn_times(&hidden, "mock-02"), 1, "no other Job goes with it");
}

/// The list in a window, so what it draws is read by name.
struct Hosted(Entity<JobsList>);

impl gpui::Render for Hosted {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        crate::labels::label_root(div().size_full().child(self.0.clone()))
    }
}

fn named(cx: &mut gpui::VisualTestContext, role: Role, name: &str) -> bool {
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        cx.default_global::<crate::labels::LabelBook>().find(window.window_handle().window_id(), role, name).is_some()
    })
}

fn holding(label: &str, state: &str) -> ipc::InFlight {
    ipc::InFlight { lifecycle: "pull-request".into(), key: label.into(), label: label.into(), state: state.into() }
}

#[gpui::test]
fn end_all_on_the_done_card_asks_once_naming_the_jobs_and_keeping_them_ends_none(cx: &mut gpui::TestAppContext) {
    cx.update(crate::init_app);
    let mut all = two();
    done(&mut all, "mock-09");
    all.iter_mut().find(|job| job.id.as_str() == "mock-09").expect("mock-09").in_flight = vec![holding("PR #812", "In the merge queue"), holding("ARM-41", "")];
    let list = cx.new(|cx| JobsList::mock(&all, cx));
    let (_, cx) = cx.add_window_view(|_, _| Hosted(list.clone()));
    assert!(named(cx, Role::Button, "End all"), "the card's key");
    assert!(!named(cx, Role::Dialog, "End these Jobs?"), "nothing is asked before the press");
    list.update_in(cx, |list, window, cx| list.ask_end_all(window, cx));
    assert!(list.read_with(cx, |list, _| list.confirm.is_some()));
    assert!(named(cx, Role::Dialog, "End these Jobs?"), "one sheet");
    assert!(named(cx, Role::Button, "Keep them"));
    let sheet = list.read_with(cx, |list, _| list.confirm.as_ref().map(|(sheet, _)| sheet.clone())).expect("the sheet");
    sheet.update(cx, |_, cx| cx.emit(DismissEvent));
    cx.run_until_parked();
    list.read_with(cx, |list, _| {
        assert!(list.confirm.is_none(), "keeping them closes the sheet");
        assert!(list.rows().any(|row| row.id.as_ref() == "mock-09" && !row.ended), "and ends nothing");
    });
}

#[test]
fn what_a_job_holds_in_flight_reads_one_line_each_with_its_state_where_it_has_one() {
    let mut job = two().remove(0);
    job.in_flight = vec![holding("PR #812", "In the merge queue"), holding("ARM-41", "")];
    assert_eq!(crate::job_parts::confirm::in_flight_of(&job), ["PR #812: In the merge queue", "ARM-41"]);
    job.in_flight.clear();
    assert!(crate::job_parts::confirm::in_flight_of(&job).is_empty());
}

#[gpui::test]
fn the_preview_card_draws_its_refresh_key_only_while_a_row_is_not_in(cx: &mut gpui::TestAppContext) {
    cx.update(crate::init_app);
    let list = cx.new(|cx| JobsList::mock(&two(), cx));
    let (_, cx) = cx.add_window_view(|_, _| Hosted(list.clone()));
    for (state, in_build, refresh_key) in [("ready", false, true), ("ready", true, false), ("checking", false, false)] {
        list.update(cx, |list, cx| {
            list.builds = builds_of(&[("mock-02", state, in_build, None)]);
            list.relist(cx);
        });
        assert!(named(cx, Role::Status, "Preview"), "{state} in_build={in_build}: the card is drawn");
        assert_eq!(named(cx, Role::Button, "Refresh preview"), refresh_key, "{state} in_build={in_build}");
    }
    list.update(cx, |list, cx| {
        list.builds = builds_of(&[("mock-02", "ready", false, None)]);
        list.builds.refresh.building = true;
        list.relist(cx);
    });
    assert!(!named(cx, Role::Button, "Refresh preview"), "the key does not take a press while it builds");
    assert!(named(cx, Role::Status, "Refreshing"), "it turns instead");
}

// -- the folds --------------------------------------------------------------------------------------------------

#[test]
fn held_idle_and_ended_start_folded_and_the_rest_start_open() {
    let folds = Folds::default();
    for stand in [Stand::Held, Stand::Idle, Stand::Ended] {
        assert!(folds.group_folded(&stand.key()), "{}", stand.words());
    }
    for stand in [Stand::Needs, Stand::Ready, Stand::Working, Stand::Ci, Stand::Waiting, Stand::Done, Stand::Saved] {
        assert!(!folds.group_folded(&stand.key()), "{}", stand.words());
    }
}

#[test]
fn his_fold_or_unfold_of_a_group_is_kept_over_where_it_starts_and_the_last_say_wins() {
    let (idle, working) = (Stand::Idle.key(), Stand::Working.key());
    let mut folds = Folds::default();
    folds.fold_group(&idle, false);
    folds.fold_group(&working, true);
    assert!(!folds.group_folded(&idle) && folds.group_folded(&working));
    folds.fold_group(&idle, true);
    folds.fold_group(&working, false);
    assert!(folds.group_folded(&idle) && !folds.group_folded(&working));
    assert!(folds.groups_folded.contains(&idle) && !folds.groups_open.contains(&idle), "one say a group, not both");
}

#[test]
fn the_group_folds_round_trip_through_the_folds_file_and_a_file_from_before_them_reads_as_none() {
    let mut folds = Folds { root_only: true, hide_done: true, parents: ["t-land".to_string()].into_iter().collect(), ..Folds::default() };
    folds.fold_group(&Stand::Working.key(), true);
    folds.fold_group(&Stand::Idle.key(), false);
    let text = folds.text();
    assert!(text.lines().any(|line| line == "group-fold stand:Working"), "{text}");
    assert!(text.lines().any(|line| line == "group-open stand:Idle"), "{text}");
    assert_eq!(Folds::from_text(&text), folds);
    let before = Folds::from_text("root-only\nhide-done\nfold t-land");
    assert!(before.groups_folded.is_empty() && before.groups_open.is_empty(), "no group lines, no group said");
    assert!(before.root_only && before.hide_done && before.parents.contains("t-land"), "what the file did say still reads");
    assert!(before.group_folded(&Stand::Held.key()), "and the starting folds stand");
    let path = std::env::temp_dir().join(format!("armada-group-folds-test-{}", std::process::id()));
    folds.save(Some(&path));
    assert_eq!(Folds::load(Some(&path)), folds);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn a_folded_group_draws_its_heading_and_none_of_its_jobs() {
    let lines = ledger(&two(), &built::Builds::default(), Group::State, false);
    let mut folds = Folds::default();
    let shut = fold_groups(lines.clone(), &folds);
    assert_eq!(heads(&shut), ["Ready to try", "Idle"]);
    assert!(under(&shut, "Idle").is_empty(), "Idle starts folded");
    assert_eq!(under(&shut, "Ready to try"), ["mock-02"], "Ready to try starts open");
    folds.fold_group(&Stand::Idle.key(), false);
    let open = fold_groups(lines, &folds);
    assert_eq!(under(&open, "Idle"), ["mock-09"]);
}

#[test]
fn the_starting_folds_never_shut_every_group_the_list_draws_and_a_card_is_never_folded() {
    let mut all = two();
    done(&mut all, "mock-02");
    let lines = ledger(&all, &built::Builds::default(), Group::State, false);
    let mut folds = Folds::default();
    let drawn = fold_groups(lines.clone(), &folds);
    assert_eq!(heads(&drawn), ["Idle"]);
    assert_eq!(under(&drawn, "Idle"), ["mock-09"], "Idle is the only group, so it starts open");
    assert!(matches!(drawn.iter().find(|line| matches!(line, Line::Group(_))), Some(Line::Group(head)) if !head.folded));
    assert_eq!(pinned(&drawn, CardKind::Done), ["mock-02"], "the Done card stands outside every group");
    folds.fold_group(&Stand::Idle.key(), true);
    let shut = fold_groups(lines, &folds);
    assert!(under(&shut, "Idle").is_empty(), "his own fold still shuts it");
    assert_eq!(pinned(&shut, CardKind::Done), ["mock-02"]);
}

#[gpui::test]
fn pressing_a_group_fold_hides_and_shows_its_jobs_and_keeps_the_keys_on_the_heading(cx: &mut gpui::TestAppContext) {
    cx.update(crate::init_app);
    let list = cx.new(|cx| JobsList::mock(&two(), cx));
    let listed = |list: &Entity<JobsList>, cx: &mut gpui::TestAppContext| list.read_with(cx, |list, _| list.rows().map(|row| row.id.to_string()).collect::<Vec<_>>());
    assert!(!listed(&list, cx).contains(&"mock-09".to_string()), "an Idle Job starts folded away");
    let idle = Stand::Idle.key();
    list.update(cx, |list, cx| list.set_group_fold(&idle, false, cx));
    assert!(listed(&list, cx).contains(&"mock-09".to_string()));
    list.update(cx, |list, _| list.focused = Some("mock-09".into()));
    list.update(cx, |list, cx| list.set_group_fold(&idle, true, cx));
    assert!(!listed(&list, cx).contains(&"mock-09".to_string()));
    list.read_with(cx, |list, _| assert_eq!(list.focused, Some(format!("group:{idle}").into()), "the keys left a row that is gone for its heading"));
}

// -- one list of what is offered ------------------------------------------------------------------------------

#[test]
fn a_working_job_with_an_offer_stands_on_the_preview_card_and_a_done_one_does_not() {
    let mut all = two();
    let working = all.iter_mut().find(|job| job.id.as_str() == "mock-09").expect("mock-09");
    working.mark = Some(JobMark { state: JobState::Working, lamp: JobLamp::Running, group: JobGroup::Working });
    let builds = builds_of(&[("mock-02", "ready", true, None), ("mock-09", "ready", false, None)]);
    let lines = ledger(&all, &builds, Group::State, false);
    assert_eq!(pinned(&lines, CardKind::Preview), ["mock-02", "mock-09"], "every Job with an offer is on the card, whatever group it is in");
    assert_eq!(drawn_times(&lines, "mock-09"), 1);
    done(&mut all, "mock-09");
    let lines = ledger(&all, &builds, Group::State, false);
    assert_eq!(pinned(&lines, CardKind::Preview), ["mock-02"], "a Job whose work is done stands on the Done card");
}

#[test]
fn the_strip_and_the_panel_say_the_same_word_for_an_offer() {
    use crate::titlebar::offers::status_word;
    use built::Built::{Checking, In, NotIn, Off};
    use ipc::PreviewState::{Checking as Check, Failed, Ready};
    for (built, state, in_build) in [(In, Ready, true), (NotIn, Ready, false), (Checking, Check, false), (Off(None), Failed, false)] {
        for building in [false, true] {
            assert_eq!(built.chip(building).1, status_word(state, in_build, building), "{built:?} building={building}");
        }
    }
    assert_eq!(status_word(Ready, false, false), "Refresh adds it");
    assert_eq!(status_word(Ready, false, true), "Building");
}
