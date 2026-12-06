//! The first mate's Talk is the Job view on its session (his ruling of 3 Dec 2026: a message he sent showed nothing, as the
//! old view never had Fleet read its thread). Opening it reads the thread from Fleet, a reply Fleet streams after is drawn, and
//! the item it brings stands as the first mate's card over the message box. Its Record shows acts alone, each in its own words
//! and kept to its row, and the switch beside its name writes the contract Settings reads.

use super::*;
use gpui::{Role, TestAppContext, VisualTestContext};
use ipc::{Event, JobThread, JobThreadTail, ThreadItem};

use crate::labels::LabelBook;
use crate::mock::FIRST_MATE;

const CLASH: &str = "Two Jobs change the merge line. Which lands first?";

/// The first mate's thread as Fleet serves it: his question and its reply.
pub(super) fn thread() -> JobThread {
    let wire = format!(
        r#"{{"session_id":"{FIRST_MATE}","head":{{"trail":{{"started":"2026-12-03T13:49:31Z"}}}},"items":[
          {{"kind":"row","row":{{"kind":"message","id":"fm-1","at":"2026-12-03T13:51:20Z","from":{{"kind":"you"}},"text":"What Jobs are running?"}}}},
          {{"kind":"row","row":{{"kind":"message","id":"fm-2","at":"2026-12-03T13:51:44Z","from":{{"kind":"agent"}},"text":"Six are running.","talk":""}}}}
        ]}}"#
    );
    ipc::decode::<JobThread>("thread", wire.as_bytes()).expect("the thread decodes")
}

/// The refusal Fleet gave a call it could not read: one line with no space in it, as wide as the pane many times over.
fn unbroken() -> String {
    format!(r#"{{"code":"api.undecodable_request","message":"{}"}}"#, "x".repeat(600))
}

/// The first mate's record as Fleet keeps it: an act refused with a long unbroken reason, a read, and an act with no label of
/// its own whose words are the call's body.
fn acts() -> String {
    let act = |id: &str, operation: &str, words: &str, refused: Option<String>| ipc::FirstMateAct {
        id: id.into(),
        project: "armada".into(),
        at: "2026-12-03T13:50:00Z".into(),
        operation: operation.into(),
        job: None,
        words: words.into(),
        detail: None,
        outcome: if refused.is_some() { ipc::FirstMateActOutcome::Refused } else { ipc::FirstMateActOutcome::Done },
        why: refused,
        undone_at: None,
    };
    ipc::encode(&ipc::FirstMateActs {
        acts: vec![
            act("a1", "tell_session", "Rebase the chip on main", Some(unbroken())),
            act("a2", "list_jobs", "{}", None),
            act("a3", "dispute_fleet", r#"{"why":"It names a paused Job"}"#, None),
        ],
    })
    .expect("the acts encode")
}

/// A stand-in Fleet that answers a read of the first mate's thread with [`thread`], its record with [`acts`], and its contract
/// with what `kept` holds, which a POST of the contract replaces, as Fleet keeps it; anything else with `{}`. Each request's
/// method and path, and a POST's body, go down `seen`.
pub(super) fn stand_in_fleet(seen: std::sync::mpsc::Sender<String>, kept: std::sync::Arc<std::sync::Mutex<String>>) -> u16 {
    use std::io::{BufRead, BufReader, Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    let port = listener.local_addr().expect("its address").port();
    let read = ipc::encode(&thread()).expect("the thread encodes");
    std::thread::spawn(move || {
        // Each connection on its own thread, and a read that waits no more than a second, so one that sends nothing holds
        // up no other.
        for stream in listener.incoming().flatten() {
            let (seen, read, kept) = (seen.clone(), read.clone(), kept.clone());
            std::thread::spawn(move || {
                let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(1)));
                let mut reader = BufReader::new(stream.try_clone().expect("the stream"));
                let mut first = String::new();
                if reader.read_line(&mut first).is_err() || first.is_empty() {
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
                let method = first.split_whitespace().next().unwrap_or_default().to_string();
                let path = first.split_whitespace().nth(1).unwrap_or_default().to_string();
                let sent = String::from_utf8_lossy(&sent).to_string();
                let contract = path.starts_with("/projects/project/") && path.ends_with("/first_mate");
                if contract && method == "POST" {
                    *kept.lock().expect("the contract") = sent.clone();
                }
                let body = if contract { kept.lock().expect("the contract").clone() } else { answer(&path, read) };
                let _ = seen.send(if method == "POST" { format!("POST {path} {sent}") } else { path });
                let mut stream = stream;
                let _ = write!(stream, "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len());
            });
        }
    });
    port
}

/// What the stand-in answers `path`. A read that does not decode is asked again on the next frame, so each read the view
/// makes gets an empty answer of its own type; the rest get `{}`.
pub(super) fn answer(path: &str, thread: String) -> String {
    let route = path.split('?').next().unwrap_or_default();
    match route {
        "/sessions/thread" if path.ends_with(FIRST_MATE) => thread,
        "/watches" => format!(r#"{{"session_id":"{FIRST_MATE}","watches":[]}}"#),
        "/sessions/graphs" => format!(r#"{{"session_id":"{FIRST_MATE}","graphs":[],"feeds":[]}}"#),
        "/sessions/quick" => r#"{"asked":[],"learnt":[]}"#.to_string(),
        "/settings" => include_str!("../settings/mock-settings.json").to_string(),
        acts if acts.ends_with("/first_mate/acts") => self::acts(),
        _ => "{}".to_string(),
    }
}

/// A window that draws the Job view as the app does: its root clears the labels before each frame, so a count is one frame's.
pub(super) struct Hosted(pub(super) gpui::Entity<crate::job_view::JobView>);

impl gpui::Render for Hosted {
    fn render(&mut self, _: &mut gpui::Window, _: &mut gpui::Context<Self>) -> impl gpui::IntoElement {
        use gpui::{ParentElement, Styled};
        crate::labels::label_root(gpui::div().size_full().child(self.0.clone()))
    }
}

pub(super) fn redraw(cx: &mut VisualTestContext) {
    for _ in 0..3 {
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
}

/// How many of `role` named `name` the window drew.
pub(super) fn drawn(cx: &mut VisualTestContext, role: Role, name: &str) -> usize {
    cx.update(|window, cx| cx.try_global::<LabelBook>().map_or(0, |book| book.drawn(window.window_handle().window_id()).iter().filter(|one| one.role == role && one.name.as_ref() == name).count()))
}

/// What a test of the opened first mate holds: its window, the list, Fleet's connection, what the stand-in was asked, and the
/// contract it keeps.
struct Opened<'a> {
    cx: &'a mut VisualTestContext,
    list: gpui::Entity<JobsList>,
    fleet: gpui::Entity<crate::fleet::FleetConnection>,
    asked: std::sync::mpsc::Receiver<String>,
    kept: std::sync::Arc<std::sync::Mutex<String>>,
}

/// The first mate of Armada opened as ⌘0 opens it, in a window that draws the Job view, against a stand-in Fleet whose contract
/// has it on.
fn opened(cx: &mut TestAppContext) -> Opened<'_> {
    opened_with(cx, |_| {})
}

/// [`opened`], with the records Fleet holds changed by `edit` first.
fn opened_with(cx: &mut TestAppContext, edit: impl FnOnce(&mut Vec<ipc::SessionRecord>)) -> Opened<'_> {
    cx.update(|cx| {
        gpui_component::init(cx);
        crate::look::init(cx);
    });
    let (seen, asked) = std::sync::mpsc::channel();
    let on = ipc::FirstMateContract { project: "armada".into(), on: true, ..Default::default() };
    let kept = std::sync::Arc::new(std::sync::Mutex::new(ipc::encode(&on).expect("the contract encodes")));
    let port = stand_in_fleet(seen, kept.clone());
    let fleet = cx.new(crate::fleet::FleetConnection::idle);
    fleet.update(cx, |fleet, cx| fleet.connect_at(port, cx));
    let mut records = crate::mock::jobs("first-mate").expect("the fixture decodes");
    edit(&mut records);
    let list = cx.new(|cx| JobsList::mock_over(&records, fleet.clone(), cx));
    // The Job view stands where the screen draws it, over the same list.
    let (_, cx) = cx.add_window_view({
        let list = list.clone();
        move |window, cx| Hosted(cx.new(|cx| crate::job_view::JobView::new(list, None, window, cx)))
    });
    cx.simulate_resize(gpui::size(gpui::px(1400.), gpui::px(900.)));
    list.update(cx, |list, cx| list.keep_to_project(Some("armada".into()), cx));
    cx.update(|window, cx| list.update(cx, |list, cx| list.open_mate(window, cx)));
    redraw(cx);
    Opened { cx, list, fleet, asked, kept }
}

/// Where the window drew the first element of `role` named `name`.
pub(super) fn bounds(cx: &mut VisualTestContext, role: Role, name: &str) -> Option<gpui::Bounds<gpui::Pixels>> {
    cx.update(|window, cx| cx.try_global::<LabelBook>()?.find(window.window_handle().window_id(), role, name).map(|one| one.bounds))
}

#[gpui::test]
fn opening_the_first_mate_reads_its_thread_draws_a_streamed_reply_and_its_item_on_the_card(cx: &mut TestAppContext) {
    let Opened { cx, list: _, fleet, asked, kept: _ } = opened(cx);

    // Fleet was asked for its thread, as for any Job opened, and holds it.
    let paths: Vec<String> = asked.try_iter().collect();
    assert!(paths.iter().any(|path| path == &format!("/sessions/thread?session_id={FIRST_MATE}")), "the first mate's thread is read: {paths:?}");
    assert!(fleet.read_with(cx, |fleet, _| fleet.held().threads.contains_key(FIRST_MATE)), "and held");
    assert_eq!(drawn(cx, Role::Group, "Agent message"), 1, "its reply is drawn");

    // A reply Fleet streams after is appended to what is held and drawn.
    let head = thread().head;
    let reply: ThreadItem = ipc::decode("row", br#"{"kind":"row","row":{"kind":"message","id":"fm-3","at":"2026-12-03T13:52:10Z","from":{"kind":"agent"},"text":"One has finished since.","talk":""}}"#).expect("the row decodes");
    let tail = JobThreadTail { session_id: ipc::SessionId::carried(FIRST_MATE), from: None, items: vec![reply], head };
    fleet.update(cx, |fleet, cx| fleet.fold_events(vec![Event::JobThreadTail(tail)], cx));
    redraw(cx);
    assert_eq!(fleet.read_with(cx, |fleet, _| fleet.held().threads.get(FIRST_MATE).map(|held| held.items.len())), Some(3), "the streamed reply is held");
    assert_eq!(drawn(cx, Role::Group, "Agent message"), 2, "and drawn");

    // The item it brings stands as its card over the box, its pick marked.
    assert_eq!(drawn(cx, Role::Article, CLASH), 1, "the first mate's card");
    assert_eq!(drawn(cx, Role::RadioButton, "Freshness chip first, thread rows rebase, my pick"), 1, "its pick, the first mate pointing at it");
    assert_eq!(drawn(cx, Role::RadioButton, "Your own answer"), 1, "his own answer last");

    // It is laid out as a Job with its own tabs to the right, Record in front, and none of a Job's.
    assert_eq!(drawn(cx, Role::Tab, "First mate: Record"), 1, "Record");
    assert_eq!(drawn(cx, Role::Tab, "First mate: Does on its own"), 1, "Does on its own");
    assert_eq!(drawn(cx, Role::Group, "Areas"), 1, "the area chips at Record's head");
    assert_eq!(drawn(cx, Role::Tab, "Job column: Artifacts"), 0, "no tab of a Job's");
}

/// His notes of 3 Dec on #4291. A refusal of one long unbroken line drew its act's words one letter a line down the row: the
/// words keep their column and the refusal is cut under them. A read is no act and never shows, and an act with no label of
/// its own reads as its own words.
#[gpui::test]
fn record_keeps_a_long_refusal_to_its_row_shows_no_read_and_gives_each_act_its_words(cx: &mut TestAppContext) {
    let Opened { cx, .. } = opened(cx);
    // None of these can be undone, so all three stand under Earlier, folded until he opens it.
    let earlier = bounds(cx, Role::Button, "Earlier").expect("Earlier is drawn");
    cx.simulate_click(earlier.center(), gpui::Modifiers::none());
    redraw(cx);
    let row = bounds(cx, Role::ListItem, "Told a Job: Rebase the chip on main").expect("the refused act is drawn");
    assert!(row.size.height < gpui::px(120.), "its words keep their column, not a letter a line: {row:?}");
    assert!(row.size.width > gpui::px(200.), "and the row its width: {row:?}");
    let why = bounds(cx, Role::Paragraph, "Why it was refused").expect("the refusal is drawn under it");
    assert!(why.origin.x + why.size.width <= row.origin.x + row.size.width + gpui::px(1.), "nothing runs past the row: {why:?} in {row:?}");
    assert!(why.size.height < gpui::px(40.), "the refusal is cut to two lines until it is opened: {why:?}");
    assert_eq!(drawn(cx, Role::ListItem, "List jobs"), 0, "a read is no act");
    assert_eq!(drawn(cx, Role::ListItem, "Disputed a Fleet notice: It names a paused Job"), 1, "an act in its own words");
    assert_eq!(drawn(cx, Role::Region, "Catch-up"), 0, "no card of every call over them");
}

/// His third note of 3 Dec on #4291: the first mate is switched on and off from itself. The switch beside its name posts the
/// contract Settings writes, and Settings, reading the contract from Fleet, shows the change.
#[gpui::test]
fn the_switch_beside_its_name_turns_it_off_and_settings_reads_it_off(cx: &mut TestAppContext) {
    let Opened { cx, fleet, asked, kept, .. } = opened(cx);
    let switch = bounds(cx, Role::Switch, "First mate: on").expect("the switch reads On beside its name");
    let _ = asked.try_iter().count();
    cx.simulate_click(switch.center(), gpui::Modifiers::none());
    redraw(cx);
    let posted: Vec<String> = asked.try_iter().filter(|said| said.starts_with("POST /projects/project/armada/first_mate ")).collect();
    assert_eq!(posted.len(), 1, "the press posts the contract as Settings does");
    assert!(!posted[0].contains(r#""on":true"#), "with the first mate off: {posted:?}");
    assert!(!kept.lock().expect("the contract").contains(r#""on":true"#), "and Fleet keeps it off");
    assert_eq!(drawn(cx, Role::Switch, "First mate: off"), 1, "the switch reads Off");

    // Settings reads the contract from Fleet as its First mate page does, and shows it off.
    let (settings, cx) = cx.add_window_view(|window, cx| crate::settings::overlay::SettingsOverlay::new(crate::settings::wire::Wire::Live(fleet.clone()), window, cx));
    settings.update_in(cx, |settings, window, cx| settings.open_mate_page_on("armada", window, cx));
    cx.run_until_parked();
    assert_eq!(settings.read_with(cx, |settings, _| settings.mate_page_runs()), Some(false), "Settings shows it off");
}

/// His note of 3 Dec on Does on its own: "Why is this not just a mirror of the setting panel?" The pane draws the Settings first
/// mate page itself, inside the pane's width where the read-only list cut its values at the right edge. A press there posts the
/// contract as Settings does, and Settings, open on the same project, draws the change without reading again.
#[gpui::test]
fn does_on_its_own_is_the_settings_page_inside_its_pane_and_a_press_there_is_what_settings_draws(cx: &mut TestAppContext) {
    let Opened { cx, fleet, asked, kept, .. } = opened(cx);
    // Settings, made in the same window and open on Armada's first mate page, reading it from Fleet as it does.
    let settings = cx.update(|window, cx| cx.new(|cx| crate::settings::overlay::SettingsOverlay::new(crate::settings::wire::Wire::Live(fleet.clone()), window, cx)));
    settings.update_in(cx, |settings, window, cx| settings.open_mate_page_on("armada", window, cx));
    cx.run_until_parked();

    // Tall enough that the whole page stands in the window, where a press can reach it.
    cx.simulate_resize(gpui::size(gpui::px(1400.), gpui::px(2600.)));
    redraw(cx);
    let tab = bounds(cx, Role::Tab, "First mate: Does on its own").expect("the tab is drawn");
    cx.simulate_click(tab.center(), gpui::Modifiers::none());
    redraw(cx);
    let pane = bounds(cx, Role::Region, "Errands and what it does on its own").expect("the pane's body is drawn");
    // The page's controls, every one of them, and each inside the pane.
    for (name, mode) in [("Answer simple asks", "Off"), ("Nudge stuck Jobs", "Try"), ("Fold duplicate work", "On")] {
        let one = bounds(cx, Role::RadioButton, &format!("{name}: {mode}")).unwrap_or_else(|| panic!("{name}: {mode} is drawn"));
        assert!(one.origin.x + one.size.width <= pane.origin.x + pane.size.width + gpui::px(1.), "{name}: {mode} stands inside the pane: {one:?} in {pane:?}");
    }
    for (role, name) in [(Role::RadioGroup, "Answer simple asks"), (Role::TextInput, "Name"), (Role::Row, "Jobs building at once"), (Role::Row, "Daily tokens"), (Role::Row, "At night"), (Role::Row, "Brings you before approving"), (Role::Row, "Rules you taught it")] {
        assert_eq!(drawn(cx, role, name), 1, "{name} is drawn in the pane");
    }

    // A press in the pane posts the contract whole, as Settings does, and Fleet keeps it.
    let _ = asked.try_iter().count();
    let nudge = bounds(cx, Role::RadioButton, "Nudge stuck Jobs: On").expect("Nudge stuck Jobs: On");
    cx.simulate_click(nudge.center(), gpui::Modifiers::none());
    redraw(cx);
    let posted: Vec<String> = asked.try_iter().filter(|said| said.starts_with("POST /projects/project/armada/first_mate ")).collect();
    assert_eq!(posted.len(), 1, "the press at {nudge:?} in {pane:?} posts the contract: {posted:?}");
    assert!(kept.lock().expect("the contract").contains(r#"{"name":"nudge_stuck_jobs","mode":"acting"}"#), "and Fleet keeps the nudge on: {}", kept.lock().expect("the contract"));

    // Settings draws what the pane saved without being opened again.
    let nudged = |contract: Option<ipc::FirstMateContract>| contract.and_then(|contract| contract.switches.into_iter().find(|one| one.name == ipc::FirstMateSwitchName::NudgeStuckJobs)).map(|one| one.mode);
    assert_eq!(nudged(settings.read_with(cx, |settings, _| settings.mate_page_contract())), Some(ipc::FirstMateSwitchMode::Acting), "Settings draws it on");
}

/// His words of 3 Dec: "I have no way to discuss these cards with the first mate." What he says about the item on the card and
/// the first mate's reply to it, which joined that item's talk, are drawn under the card and nowhere else in the thread.
#[gpui::test]
fn talk_about_the_item_on_its_card_is_drawn_under_the_card_and_not_down_the_thread(cx: &mut TestAppContext) {
    let Opened { cx, list: _, fleet, asked: _, kept: _ } = opened(cx);
    assert_eq!(drawn(cx, Role::Group, "Talk about this"), 0, "no talk yet, so nothing under the card");

    let row = |wire: &str| ipc::decode::<ThreadItem>("row", wire.as_bytes()).expect("the row decodes");
    let items = vec![
        row(r#"{"kind":"row","row":{"kind":"message","id":"fm-3","at":"2026-12-03T13:52:00Z","from":{"kind":"you"},"text":"Why does the chip go first?"}}"#),
        row(r#"{"kind":"row","row":{"kind":"message","id":"fm-4","at":"2026-12-03T13:52:20Z","from":{"kind":"agent"},"text":"It is ready and the rows are not.","talk":"mate-clash"}}"#),
    ];
    let tail = JobThreadTail { session_id: ipc::SessionId::carried(FIRST_MATE), from: None, items, head: thread().head };
    fleet.update(cx, |fleet, cx| fleet.fold_events(vec![Event::JobThreadTail(tail)], cx));
    redraw(cx);

    assert_eq!(drawn(cx, Role::Group, "Talk about this"), 1, "the talk stands under the item");
    let (card, talk) = (bounds(cx, Role::Article, CLASH).expect("the card"), bounds(cx, Role::Group, "Talk about this").expect("the talk"));
    assert!(card.contains(&talk.origin) && talk.top() > bounds(cx, Role::Button, "Send").expect("Send").bottom(), "inside the card, under its answers: {card:?} {talk:?}");
    assert_eq!(drawn(cx, Role::Group, "Agent message"), 1, "its reply is not drawn down the thread as well");
}

/// The first mate went on to the plain conversation: the item waits as one quiet line, and pressing it brings the card back.
#[gpui::test]
fn plain_talk_sets_the_item_aside_as_one_line_he_presses_to_bring_it_back(cx: &mut TestAppContext) {
    let Opened { cx, list: _, fleet: _, asked: _, kept: _ } = opened_with(cx, |records| {
        if let Some(hosted) = records.iter_mut().find(|record| record.id.as_str() == FIRST_MATE).and_then(|record| record.hosted.as_mut()) {
            hosted.talk = Some(String::new());
        }
    });
    let waiting = format!("Waiting: {CLASH}");
    assert_eq!((drawn(cx, Role::Article, CLASH), drawn(cx, Role::Button, &waiting)), (0, 1), "the card steps aside as one line");

    let line = bounds(cx, Role::Button, &waiting).expect("the line");
    cx.simulate_click(line.center(), gpui::Modifiers::none());
    redraw(cx);
    assert_eq!((drawn(cx, Role::Article, CLASH), drawn(cx, Role::Button, &waiting)), (1, 0), "pressed, the card is back");
}
