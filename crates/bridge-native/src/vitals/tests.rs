use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

use gpui::{div, prelude::*, AnyView, Context, Entity, Role, TestAppContext, VisualTestContext, Window};
use ipc::{ChangeLimit, Event, SettingValue, VitalsChanged, VitalsDoing, VitalsGate, VitalsReading, VitalsShare, VitalsShort, VitalsWho};

use super::mock::MockVitals;
use super::model::{cleanup_said, Cleanup, Hues, Mark, Span, Swatch, Tile};
use super::VitalsScreen;
use crate::labels::LabelBook;

#[test]
fn a_reading_appended_drops_those_older_than_the_span_and_keeps_a_long_span_thin() {
    let at = |s: i64| VitalsReading { at_ms: s * 1000, ..VitalsReading::default() };
    let mut held = vec![at(0), at(600), at(3_000)];
    super::model::append(&mut held, at(3_605), Span::Hour);
    assert_eq!(held.iter().map(|one| one.at_ms / 1000).collect::<Vec<_>>(), [600, 3_000, 3_605], "an hour back from the newest");
    let mut held = vec![at(0), at(60), at(65)];
    super::model::append(&mut held, at(70), Span::Six);
    assert_eq!(held.iter().map(|one| one.at_ms / 1000).collect::<Vec<_>>(), [0, 60, 70], "inside a minute of the one before, the newest stands in for the last");
    super::model::append(&mut held, at(70), Span::Six);
    assert_eq!(held.len(), 3, "a reading already held is not added again");
}

#[test]
fn every_graph_ticks_its_time_axis_alike_for_the_span() {
    assert_eq!(Span::ALL.map(|span| span.tick_every() / 60_000.), [2., 10., 60., 180.]);
}

fn ready(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        crate::look::init(cx);
        crate::keymap::install(&crate::keymap::Rebinding::default(), cx);
        crate::titlebar::bind(cx);
    });
}

fn redraw(cx: &mut VisualTestContext) {
    for _ in 0..3 {
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
}

fn drawn(cx: &mut VisualTestContext, role: Role, name: &str) -> bool {
    cx.update(|window, cx| cx.try_global::<LabelBook>().and_then(|book| book.find(window.window_handle().window_id(), role, name)).is_some())
}

/// What the stand-in was asked: the method and path, and the body.
type Asked = (String, String);

/// A stand-in Fleet on a port of its own that answers `get_vitals`, `change_limit` and `clean_disk` from the fixtures, with the gate given where
/// one is, and sends each request down `seen`.
fn stand_in_fleet(gate: Option<VitalsGate>, seen: Sender<Asked>) -> u16 {
    use std::io::{BufRead, BufReader, Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    let port = listener.local_addr().expect("its address").port();
    let fleet = Arc::new(Mutex::new(MockVitals::new()));
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut reader = BufReader::new(stream.try_clone().expect("the stream"));
            let mut first = String::new();
            if reader.read_line(&mut first).is_err() {
                continue;
            }
            let mut length = 0usize;
            let mut line = String::new();
            while reader.read_line(&mut line).is_ok_and(|read| read > 2) {
                if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    length = value.trim().parse().unwrap_or(0);
                }
                line.clear();
            }
            let mut body = vec![0u8; length];
            let _ = reader.read_exact(&mut body);
            let mut words = first.split_whitespace();
            let (method, path) = (words.next().unwrap_or_default().to_string(), words.next().unwrap_or_default().to_string());
            let body = String::from_utf8_lossy(&body).to_string();
            let answer = {
                let mut fleet = fleet.lock().expect("the stand-in's fixtures");
                match (method.as_str(), path.as_str()) {
                    ("GET", path) if path.starts_with("/vitals?span=") => {
                        let span = ipc::VitalsSpan::named(path.trim_start_matches("/vitals?span=")).map(Span::of).unwrap_or(Span::Hour);
                        let mut vitals = fleet.vitals(span);
                        vitals.gate = gate.unwrap_or(vitals.gate);
                        ipc::encode(&vitals).ok()
                    }
                    ("POST", "/disk/cleanup") => fleet.clean().ok().and_then(|done| ipc::encode(&done).ok()),
                    ("POST", "/limits/change") => ipc::decode::<ChangeLimit>("ChangeLimit", body.as_bytes()).ok().and_then(|ask| fleet.change(&ask).ok()).and_then(|changed| ipc::encode(&changed).ok()),
                    _ => None,
                }
            };
            let _ = seen.send((format!("{method} {path}"), body));
            let (status, said) = answer.map_or(("404 Not Found", "{}".to_string()), |said| ("200 OK", said));
            let mut stream = stream;
            let _ = write!(stream, "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{said}", said.len());
        }
    });
    port
}

/// The page on a connection to a stand-in Fleet, entered, and what the stand-in is asked.
fn live(cx: &mut TestAppContext, gate: Option<VitalsGate>) -> (Entity<VitalsScreen>, Entity<crate::fleet::FleetConnection>, Receiver<Asked>, &mut VisualTestContext) {
    ready(cx);
    let (seen, asked) = channel();
    let port = stand_in_fleet(gate, seen);
    let fleet = cx.new(crate::fleet::FleetConnection::idle);
    fleet.update(cx, |fleet, cx| fleet.connect_at(port, cx));
    let held = fleet.clone();
    let mut made = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let page = cx.new(|cx| VitalsScreen::live(&held, window, cx));
        made = Some(page.clone());
        Rooted(page.into())
    });
    let page = made.expect("the page was made");
    page.update_in(cx, |page, window, cx| page.enter(window, cx));
    (page, fleet, asked, cx)
}

/// The window's outermost element, which clears the book of what was drawn each frame, as the app's own root does.
struct Rooted(AnyView);

impl Render for Rooted {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        crate::labels::label_root(div().size_full().child(self.0.clone()))
    }
}

/// Park until `done` holds, with the stand-in answering on its own thread.
fn until(page: &Entity<VitalsScreen>, cx: &mut VisualTestContext, done: impl Fn(&VitalsScreen, &gpui::App) -> bool) {
    for _ in 0..100 {
        cx.run_until_parked();
        if page.read_with(cx, |page, cx| done(page, cx)) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

fn answered(page: &Entity<VitalsScreen>, cx: &mut VisualTestContext) {
    until(page, cx, |page, _| page.vitals.is_some());
    redraw(cx);
}

/// What the stand-in has been asked so far, after parking until it has been asked for one that `wanted` picks.
fn asked_for(asked: &Receiver<Asked>, page: &Entity<VitalsScreen>, cx: &mut VisualTestContext, wanted: impl Fn(&Asked) -> bool) -> Option<Asked> {
    for _ in 0..100 {
        cx.run_until_parked();
        while let Ok(one) = asked.try_recv() {
            if wanted(&one) {
                return Some(one);
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
        let _ = page;
    }
    None
}

/// The dashed limits a tile's graph draws, by their keys' names.
fn rules(page: &Entity<VitalsScreen>, cx: &mut VisualTestContext, tile: Tile, graph: &str) -> Vec<String> {
    page.read_with(cx, |page, _| {
        let face = page.faces.iter().find(|face| face.tile == tile).expect("the tile's face");
        let graph = face.graphs.iter().find(|one| one.id == graph).expect("the graph");
        graph.legend.iter().filter_map(|mark| if let Mark::Rule { name, .. } = mark { Some(name.clone()) } else { None }).collect()
    })
}

#[gpui::test]
fn the_page_draws_a_tile_a_reading_kind_from_fleets_answer(cx: &mut TestAppContext) {
    let (page, _fleet, _, cx) = live(cx, None);
    answered(&page, cx);
    for tile in Tile::ALL {
        assert!(drawn(cx, Role::Group, tile.title()), "{}", tile.title());
    }
    for chart in ["Load", "Busy cores", "Memory in use and swap", "Memory pressure", "Checks running and waiting", "Compiler tokens in use", "Drones running", "Disk free", "Fleet CPU", "Compile CPU by who started it", "CPU by Job"] {
        assert!(drawn(cx, Role::Image, &format!("Chart: {chart}")), "{chart}");
    }
    assert!(drawn(cx, Role::Row, "Load gate, Load to hold Checks at, 0 → 24"), "the log Fleet sent, by who made each change");
    assert!(drawn(cx, Role::Row, "Cores kept from the compiler"), "the limits Fleet listed stand in the tiles' feet");
    assert!(drawn(cx, Role::Row, "Train board, build and Keep, 21% of the CPU, 6.1 GB, cargo check"), "a row a Job, with what it is doing");
    assert!(drawn(cx, Role::Row, "Other apps, 4% of the CPU, 7.4 GB"), "other apps close the list, with no chip");
}

fn share(id: &str, cores: f64) -> VitalsShare {
    VitalsShare { who: VitalsWho::Job { session_id: id.into(), title: id.to_uppercase() }, cores, memory_gb: 1., doing: None }
}

fn reading(at_s: i64, shares: Vec<VitalsShare>) -> VitalsReading {
    VitalsReading { at_ms: at_s * 1000, by_job: shares, ..VitalsReading::default() }
}

#[test]
fn a_job_keeps_its_hue_while_others_come_and_go_and_a_new_one_takes_the_first_free() {
    let mut hues = Hues::new();
    super::model::hued(&[reading(0, vec![share("a", 2.), share("b", 1.)])], &mut hues);
    assert_eq!((hues["a"], hues["b"]), (0, 1));
    // a ends; c starts with b still up, then b reads busier than everything.
    super::model::hued(&[reading(5, vec![share("b", 1.)]), reading(10, vec![share("b", 9.), share("c", 1.)])], &mut hues);
    assert_eq!((hues["b"], hues["c"]), (1, 0), "b keeps its own, and c takes the hue a no longer holds in the span");
    super::model::hued(&[reading(15, vec![share("c", 1.), share("b", 1.), share("d", 1.)])], &mut hues);
    assert_eq!(hues["d"], 2);
}

#[test]
fn by_job_draws_the_newest_reading_as_rows_and_a_job_gone_still_in_the_graph_after_those_up() {
    let fleet = VitalsShare { who: VitalsWho::Fleet, cores: 0.5, memory_gb: 1.1, doing: None };
    let busy = VitalsShare { doing: Some(VitalsDoing::Tests), ..share("b", 4.5) };
    let vitals = ipc::Vitals {
        readings: vec![reading(0, vec![share("a", 3.), share("b", 1.), fleet.clone()]), reading(5, vec![busy, fleet])],
        ..MockVitals::new().vitals(Span::Hour)
    };
    let mut hues = Hues::new();
    super::model::hued(&vitals.readings, &mut hues);
    let by = super::model::by_job(&vitals, &hues);
    let rows: Vec<(String, Swatch, i64, Option<&str>)> = by.rows.iter().map(|row| (row.name.clone(), row.swatch, row.percent.round() as i64, row.doing)).collect();
    assert_eq!(rows, vec![("B".into(), Swatch::Job(1), 25, Some("Tests")), ("Fleet".into(), Swatch::Fleet, 3, None)], "of the machine's 18 cores");
    let legend: Vec<&str> = by.legend.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(legend, ["B", "A", "Fleet"], "a Job gone keeps its band, after the Jobs up and before Fleet");
    assert_eq!(by.slots, [Swatch::Job(1), Swatch::Job(0), Swatch::Fleet], "each band in its Job's own colour, whatever its place");
    assert_eq!(by.graph.as_ref().map(|graph| graph.chart.series.len()), Some(3));
}

#[test]
fn a_skipped_newest_reading_keeps_the_rows_of_the_last_one_counted_and_the_header_says_how_long_it_took() {
    let counted = VitalsReading { by_job_ms: Some(12), ..reading(0, vec![share("a", 3.)]) };
    let skipped = MockVitals::skipped(&reading(5, Vec::new()));
    let by_with = |newest: VitalsReading| {
        let vitals = ipc::Vitals { readings: vec![counted.clone(), newest], ..MockVitals::new().vitals(Span::Hour) };
        let mut hues = Hues::new();
        super::model::hued(&vitals.readings, &mut hues);
        super::model::by_job(&vitals, &hues)
    };
    let by = by_with(skipped);
    assert_eq!(by.rows.iter().map(|row| row.name.as_str()).collect::<Vec<_>>(), ["A"], "the rows stand on the reading before");
    assert_eq!((by.counted_said(), by.skipped_said()), (None, Some("Skipped: took 74 ms".into())));
    let by = by_with(VitalsReading { by_job_ms: Some(9), ..reading(5, vec![share("a", 2.)]) });
    assert_eq!((by.counted_said(), by.skipped_said()), (Some("Counted in 9 ms".into()), None));
}

#[gpui::test]
fn the_by_job_tile_draws_a_muted_chip_when_the_newest_reading_was_skipped(cx: &mut TestAppContext) {
    let (page, fleet, _, cx) = live(cx, None);
    answered(&page, cx);
    assert!(!drawn(cx, Role::Label, "Skipped: took 74 ms"), "the fixtures' readings are all counted");
    let last = page.read_with(cx, |page, _| page.vitals.as_ref().and_then(|vitals| vitals.readings.last().cloned()).expect("a reading"));
    let told = |reading: VitalsReading, cx: &mut VisualTestContext| {
        let gate = VitalsGate { short: None, while_short: 1 };
        fleet.update(cx, |fleet, cx| fleet.fold_events(vec![Event::VitalsChanged(VitalsChanged { reading: Some(reading), gate, changes: Vec::new() })], cx));
        redraw(cx);
    };
    told(VitalsReading { at_ms: last.at_ms + 5_000, ..MockVitals::skipped(&last) }, cx);
    assert!(drawn(cx, Role::Label, "Skipped: took 74 ms"), "the newest reading ran over the budget");
    assert!(drawn(cx, Role::Row, "Other apps, 4% of the CPU, 7.4 GB"), "the rows are still the last reading counted");
    told(VitalsReading { at_ms: last.at_ms + 10_000, by_job_ms: Some(6), ..last }, cx);
    assert!(!drawn(cx, Role::Label, "Skipped: took 74 ms"), "the next reading that is counted takes the chip away");
}

#[test]
fn down_from_either_tile_of_the_last_pair_reaches_by_job_alone_under_them() {
    let by_job = Tile::ALL.len() - 1;
    assert_eq!(Tile::ALL[by_job], Tile::ByJob);
    assert_eq!((Tile::moved(by_job - 2, "down"), Tile::moved(by_job - 1, "down")), (Some(by_job), Some(by_job)));
    assert_eq!((Tile::moved(by_job, "up"), Tile::moved(by_job, "right"), Tile::moved(by_job, "down")), (Some(by_job - 2), None, None));
}

#[gpui::test]
fn a_vitals_changed_reading_extends_the_graph(cx: &mut TestAppContext) {
    let (page, fleet, _, cx) = live(cx, None);
    answered(&page, cx);
    let (count, last) = page.read_with(cx, |page, _| {
        let readings = &page.vitals.as_ref().expect("the answer").readings;
        (readings.len(), readings.last().cloned().expect("a reading"))
    });
    let newer = VitalsReading { at_ms: last.at_ms + 5_000, load1: Some(50.), ..last };
    let gate = VitalsGate { short: None, while_short: 1 };
    fleet.update(cx, |fleet, cx| fleet.fold_events(vec![Event::VitalsChanged(VitalsChanged { reading: Some(newer.clone()), gate, changes: Vec::new() })], cx));
    redraw(cx);
    let (now, newest) = page.read_with(cx, |page, _| {
        let readings = &page.vitals.as_ref().expect("the answer").readings;
        (readings.len(), readings.last().map(|one| one.at_ms))
    });
    assert_eq!((now, newest), (count + 1, Some(newer.at_ms)), "the reading is added to the hour held");
    let big = page.read_with(cx, |page, _| page.faces.iter().find(|face| face.tile == Tile::Load).map(|face| face.big.clone()));
    assert_eq!(big.as_deref(), Some("50.0"), "the tile reads the newest");
    assert!(drawn(cx, Role::Status, "Clear"), "and the chip the gate the event carried");
}

#[gpui::test]
fn stepping_a_setting_sends_change_limit_and_the_line_moves_before_fleet_answers(cx: &mut TestAppContext) {
    let (page, _fleet, asked, cx) = live(cx, None);
    answered(&page, cx);
    while asked.try_recv().is_ok() {}
    assert_eq!(rules(&page, cx, Tile::Compiler, "compiler"), ["Pool 14"], "18 cores less the 4 kept back");
    let at = Tile::ALL.iter().position(|tile| *tile == Tile::Compiler).expect("the tile");
    page.update_in(cx, |page, window, cx| page.focus_tile(at, window, cx));
    page.update_in(cx, |page, window, cx| page.step(-1, window, cx));
    assert_eq!(rules(&page, cx, Tile::Compiler, "compiler"), ["Pool 15"], "the line moves before Fleet answers");
    assert!(page.read_with(cx, |page, cx| page.limits.read(cx).saving.is_some()), "the change is still on its way");
    let (_, body) = asked_for(&asked, &page, cx, |(what, _)| what == "POST /limits/change").expect("change_limit was sent");
    let sent = ipc::decode::<ChangeLimit>("ChangeLimit", body.as_bytes()).expect("a ChangeLimit");
    assert_eq!(sent, ChangeLimit { key: Some("limits.compilerCoresKeptBack".into()), value: Some(SettingValue::Integer(3)), undo: None });
    until(&page, cx, |page, cx| page.limits.read(cx).saving.is_none());
    redraw(cx);
    assert_eq!(rules(&page, cx, Tile::Compiler, "compiler"), ["Pool 15"], "and stays where Fleet put it");
    assert!(drawn(cx, Role::Row, "You, Cores kept from the compiler, 4 cores → 3 cores"), "logged as him");
}

#[gpui::test]
fn undo_on_a_change_log_row_sends_change_limit_with_its_id(cx: &mut TestAppContext) {
    let (page, _fleet, asked, cx) = live(cx, None);
    answered(&page, cx);
    while asked.try_recv().is_ok() {}
    page.update_in(cx, |page, window, cx| page.undo(Some(3), window, cx));
    let (_, body) = asked_for(&asked, &page, cx, |(what, _)| what == "POST /limits/change").expect("change_limit was sent");
    let sent = ipc::decode::<ChangeLimit>("ChangeLimit", body.as_bytes()).expect("a ChangeLimit");
    assert_eq!(sent, ChangeLimit { key: None, value: None, undo: Some(3) });
    until(&page, cx, |page, _| page.undoing.is_none());
    let rows: Vec<u64> = page.read_with(cx, |page, _| page.changes.iter().map(|change| change.id).collect());
    assert!(!rows.contains(&3), "the row undone leaves the log, and the Undo has none of its own: {rows:?}");
}

#[gpui::test]
fn the_chip_names_the_gates_short(cx: &mut TestAppContext) {
    let gate = VitalsGate { short: Some(VitalsShort::Load { load: 26, limit: 24, window_minutes: 15 }), while_short: 1 };
    let (page, _fleet, _, cx) = live(cx, Some(gate));
    answered(&page, cx);
    assert!(drawn(cx, Role::Status, "Checks held: load 26 over 24 (15 min)"), "the gate Fleet read, not one the page works out");
}

#[gpui::test]
fn the_arrows_move_between_tiles_two_across(cx: &mut TestAppContext) {
    let (page, _fleet, _, cx) = live(cx, None);
    answered(&page, cx);
    let at = |page: &Entity<VitalsScreen>, cx: &mut VisualTestContext| page.read_with(cx, |page, _| page.at);
    cx.simulate_keystrokes("right");
    assert_eq!(at(&page, cx), 1, "Memory, beside Load");
    cx.simulate_keystrokes("down");
    assert_eq!(at(&page, cx), 3, "Compiler, under Memory");
    cx.simulate_keystrokes("left");
    assert_eq!(at(&page, cx), 2, "Checks, beside it");
    cx.simulate_keystrokes("left up");
    assert_eq!(at(&page, cx), 0, "no tile past the edge, and Load above");
}

#[gpui::test]
fn every_tile_draws_its_shape_before_the_first_answer(cx: &mut TestAppContext) {
    let (page, _fleet, _, cx) = live(cx, None);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(page.read_with(cx, |page, _| page.vitals.is_none()), "Fleet has not answered yet");
    assert!(drawn(cx, Role::Image, "Loading"));
    assert!(!drawn(cx, Role::Image, "Chart: Load"));
}

#[gpui::test]
fn the_span_switch_asks_get_vitals_for_that_span(cx: &mut TestAppContext) {
    let (page, _fleet, asked, cx) = live(cx, None);
    answered(&page, cx);
    assert!(asked.try_iter().any(|(what, _)| what == "GET /vitals?span=1h"), "the page opens on the hour");
    cx.simulate_keystrokes("4");
    assert!(asked_for(&asked, &page, cx, |(what, _)| what == "GET /vitals?span=24h").is_some(), "4 asks for the day");
    until(&page, cx, |page, _| page.vitals.as_ref().is_some_and(|vitals| vitals.span == ipc::VitalsSpan::Day));
    assert_eq!(page.read_with(cx, |page, _| page.span), Span::Day);
}

/// A cleanup that ended at 13:04 on this Mac's clock, freeing `gib` GiB.
fn cleaned(gib: u64) -> ipc::DiskCleanup {
    use chrono::TimeZone;
    let at = chrono::Local.with_ymd_and_hms(2026, 11, 30, 13, 4, 0).single().expect("a time on this Mac's clock");
    ipc::DiskCleanup { freed_bytes: gib << 30, free_after_bytes: None, dead_files: 0, folders_removed: 0, at: at.to_rfc3339() }
}

#[test]
fn the_cleanup_line_says_what_was_freed_and_when_on_this_macs_clock() {
    assert_eq!(cleanup_said(&cleaned(321)), "Freed 321 GiB at 13:04");
    assert_eq!(cleanup_said(&cleaned(0)), "Nothing to free at 13:04");
    let part = ipc::DiskCleanup { freed_bytes: (5 << 30) / 2, ..cleaned(0) };
    assert_eq!(cleanup_said(&part), "Freed 2.5 GiB at 13:04");
    let small = ipc::DiskCleanup { freed_bytes: 300 << 20, ..cleaned(0) };
    assert_eq!(cleanup_said(&small), "Freed 300 MiB at 13:04");
}

#[gpui::test]
fn cleanup_sends_clean_disk_once_works_while_out_and_then_says_what_it_freed(cx: &mut TestAppContext) {
    let (page, _fleet, asked, cx) = live(cx, None);
    answered(&page, cx);
    while asked.try_recv().is_ok() {}
    assert!(drawn(cx, Role::Button, "Cleanup"), "the Disk tile's button, idle");
    page.update_in(cx, |page, window, cx| page.clean(window, cx));
    assert_eq!(page.read_with(cx, |page, _| page.cleanup.clone()), Cleanup::Running, "the press is working before Fleet answers");
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(drawn(cx, Role::Button, "Cleaning"), "the button says so while it is out");
    page.update_in(cx, |page, window, cx| page.clean(window, cx));
    assert!(asked_for(&asked, &page, cx, |(what, _)| what == "POST /disk/cleanup").is_some(), "clean_disk was sent");
    until(&page, cx, |page, _| matches!(page.cleanup, Cleanup::Done(_)));
    redraw(cx);
    let done = page.read_with(cx, |page, _| page.cleanup.clone());
    let Cleanup::Done(done) = done else { panic!("Fleet answered, so it is done: {done:?}") };
    let said = cleanup_said(&done);
    assert!(said.starts_with("Freed 321 GiB at "), "{said}");
    assert!(drawn(cx, Role::Status, &said), "the line under the graph");
    assert!(drawn(cx, Role::Button, "Cleanup"), "and the button is pressable again");
    assert!(asked.try_iter().all(|(what, _)| what != "POST /disk/cleanup"), "a press while one was out sent no second ask");
}

#[gpui::test]
fn enter_on_the_focused_cleanup_button_presses_it(cx: &mut TestAppContext) {
    let (page, _fleet, asked, cx) = live(cx, None);
    answered(&page, cx);
    while asked.try_recv().is_ok() {}
    page.update_in(cx, |page, window, cx| window.focus(&page.cleanup_stop, cx));
    cx.simulate_keystrokes("enter");
    assert!(asked_for(&asked, &page, cx, |(what, _)| what == "POST /disk/cleanup").is_some(), "Enter on the button asks Fleet to clean the disk");
}

#[gpui::test]
fn an_undo_fleet_refused_raises_the_failure_toast_with_its_route_and_status(cx: &mut TestAppContext) {
    let (page, _fleet, asked, cx) = live(cx, None);
    answered(&page, cx);
    while asked.try_recv().is_ok() {}
    cx.update(|_, cx| crate::toasts::at_rest(cx));
    // A row Fleet's log does not hold, so Fleet refuses its undo.
    page.update_in(cx, |page, window, cx| {
        let mut stray = page.changes.first().cloned().expect("a logged change");
        stray.id = 99;
        page.changes.insert(0, stray);
        page.undo(Some(99), window, cx);
    });
    asked_for(&asked, &page, cx, |(what, _)| what == "POST /limits/change").expect("change_limit was sent");
    until(&page, cx, |page, _| page.undoing.is_none());
    redraw(cx);
    let told = cx.update(|_, cx| crate::toasts::told_so_far(cx));
    let (headline, refusal) = told.last().cloned().expect("a toast was raised");
    assert_eq!(headline, "The change was not undone: Fleet answered 404");
    let refusal = refusal.expect("it is the failure toast");
    assert_eq!((refusal.method, refusal.route.as_str(), refusal.status), ("POST", "/limits/change", 404));
}
