//! The map of the Jobs a Job started, against the family the owner's card was designed on: two running, one of them
//! asking, two queued on them, two plan groups no Job has, one merged, and a grandchild. No store, no process.

use std::collections::BTreeMap;

use ipc::{
    Attachment, AttachmentState, HostedFacts, Instant, JobMapBand, JobMapPullState, JobMapState, ManifestId, PlanLandsIn, PlanTaskState,
    SessionAccount, SessionActivity, SessionId, SessionMode, SessionOrigin, SessionPlan, SessionPlanGroup, SessionPlanTask, SessionRecord,
    SessionState, SessionTurn, SessionUsage, SessionWait, StartBase, StartCondition, WaitBy, WaitingItem, WaitingSource,
};

use fleet::job_map::{map_of, Below};

/// The machine's number of places, which a test hands the map as Fleet does where the parent set none.
const PLACES: u8 = 2;

fn at(minute: u32) -> Instant {
    Instant::carried(format!("2026-11-04T10:{minute:02}:00.000Z"))
}

fn attachment(kind: &str, target: &str, state: AttachmentState, minute: u32, detail: &[(&str, &str)]) -> Attachment {
    Attachment {
        kind: kind.to_string(),
        manifest_id: Some(ManifestId::carried("armada")),
        target: target.to_string(),
        state,
        detail: detail.iter().map(|(key, value)| (key.to_string(), value.to_string())).collect::<BTreeMap<_, _>>(),
        since: at(minute),
        changed_at: at(minute),
    }
}

/// A live hosted Job with nothing on it yet.
pub fn job(id: &str, title: &str, attachments: Vec<Attachment>) -> SessionRecord {
    SessionRecord {
        id: SessionId::carried(id),
        mac: None,
        harness: "a-harness".to_string(),
        origin: SessionOrigin::Bridge,
        manifest_id: Some(ManifestId::carried("armada")),
        cwd: "/work/armada".to_string(),
        title: Some(title.to_string()),
        state: SessionState::Live,
        started_at: at(0),
        last_seen_at: at(30),
        last_turn_at: None,
        ended_at: None,
        end_reason: None,
        usage: SessionUsage::default(),
        attachments,
        hosted: Some(HostedFacts {
            turn: SessionTurn::Idle,
            asked: None,
            model: None,
            resolved_model: None,
            effort: None,
            mode: SessionMode::Auto,
            running: true,
            commands: Vec::new(),
            paused: None,
            moving_to_mac: None,
            start: None,
            start_failed: None,
            project: None,
            values: None,
            talk: None,
        }),
        terminal: None,
        mod_out_of_date: false,
        mod_version: None,
        tools_missing: None,
        running: Vec::new(),
        waiting_for: Vec::new(),
        with_parent: Vec::new(),
        with_first_mate: Vec::new(),
        done_since: None,
        done_summary: None,
        done_sign_off: None,
        so_far: None,
        standing: None,
        held_until: None,
        snoozed_until: None,
        prioritised: false,
        context_breakdown: None,
        loadout_summary: None,
        on_your_words: false,
        r#mod: false,
        from_job: None,
        from_tab: None,
        mod_of_bay: false,
        operator: false,
        side_job: false,
        auto_land: false,
        activity: None,
        build: None,
        workflow: None,
        proposal: None,
        plan: None,
        touches: Vec::new(),
        workflow_step: None,
        judge_readings: Vec::new(),
        closed: Vec::new(),
        answers: Vec::new(),
        waits: None,
        also_waits: Vec::new(),
        queued_for_place: false,
        live_wait: None,
        later: Vec::new(),
        held_open_by: Vec::new(),
        slot_wait: None,
        stopped: None,
        repairing: None,
        stop_told_by: None,
        turn_since: None,
        last_heard_at: None,
        started: None,
        workflow_visits: Vec::new(),
        skipped_steps: Vec::new(),
        workflow_waiting_on: Vec::new(),
        workflow_strip: None,
        workflow_copy: None,
        in_flight: Vec::new(),
        mark: None,
        viewed_at: None,
        compact: None,
        lanes: None,
        pull_request_drafts: Vec::new(),
        claim_waits: Vec::new(),
        clashes: Vec::new(),
        claims_unsent: false,
        answer_unread: false,
        features: Vec::new(),
    }
}


fn item(id: &str, text: &str, source: WaitingSource) -> WaitingItem {
    WaitingItem {
        order: 0,
        why: String::new(),
        approves: false,
        id: id.to_string(),
        text: text.to_string(),
        since: at(10),
        source,
        act: None,
        options: Vec::new(),
        steps: Vec::new(),
        place: None,
        confirmed: false,
        holders: Vec::new(),
        creating_since: None,
        create_refused: None,
        artifact: None,
        goal_met: None,
        done: None,
        quiz: None,
        read: None,
        about_jobs: Vec::new(),
        area: None,
        check_leftovers: None,
        check_ask: None,
        first_mate: None,
    }
}

fn group(id: &str, title: &str, own_job: bool, tasks: &[PlanTaskState]) -> SessionPlanGroup {
    SessionPlanGroup {
        id: id.to_string(),
        agent: "a-drone".to_string(),
        title: title.to_string(),
        gives: None,
        paths: Vec::new(),
        tasks: tasks
            .iter()
            .enumerate()
            .map(|(at, state)| SessionPlanTask {
                id: format!("{id}-t{at}"),
                text: "A task".to_string(),
                state: *state,
                seen: false,
                marked: None,
                stale: None,
                changed_at: None,
            })
            .collect(),
        issue: None,
        worked_at: None,
        lands_in: PlanLandsIn::default(),
        own_job,
        gate: Default::default(),
        gate_closed: None,
        gate_checks: None,
        sketches: Vec::new(),
        look: None,
        preview: false,
        rounds: 0,
        questions: Vec::new(),
        decisions: Vec::new(),
    }
}

fn plan(groups: Vec<SessionPlanGroup>) -> SessionPlan {
    SessionPlan {
        version: 1,
        summary: String::new(),
        recorded_at: at(1),
        approved: true,
        approved_at: Some(at(2)),
        set_aside_at: None,
        scope: Vec::new(),
        groups,
        changes: None,
        sketch: None,
        sketches: Vec::new(),
        held_by: Vec::new(),
        held: None,
        other_macs: Vec::new(),
        headline: None,
        you_see: None,
    }
}

fn waits(on: &str, condition: StartCondition) -> SessionWait {
    SessionWait {
        on: ipc::SessionLink { id: SessionId::carried(on), title: on.to_string() },
        condition,
        base: StartBase::Main,
        needs: String::new(),
        brief: "Go".to_string(),
        pull: None,
        part_title: None,
        by: WaitBy::Agent,
        held: false,
        workflow: None,
        model: None,
        effort: None,
    }
}

fn below(record: SessionRecord, started_by: &str, steps: &[&str]) -> Below {
    Below { record, started_by: started_by.to_string(), steps: steps.iter().map(|one| one.to_string()).collect() }
}

/// Parent `P`: it started `A` and `B` (running), `C` on A's pull request landing, `D` on B ending, `E` (merged), and
/// `A` started `G`. Its plan has two groups for Jobs of their own, one more handed to `A`, and one for itself.
fn family() -> (SessionRecord, Vec<Below>) {
    let mut parent = job("P", "Parent", vec![attachment("started_to", "A", AttachmentState::Spent, 3, &[("group", "handed")])]);
    parent.plan = Some(plan(vec![
        group("handed", "Moved to A", true, &[]),
        group("docs", "Write the docs", true, &[]),
        group("cleanup", "Clean up", true, &[]),
        group("own", "Its own", false, &[PlanTaskState::Open]),
    ]));
    let mut a = job("A", "Round tests", vec![attachment("pr", "12", AttachmentState::Standing, 20, &[("state", "open"), ("checks", "passed")])]);
    a.workflow = Some("build".to_string());
    a.workflow_step = Some(1);
    a.activity = Some(SessionActivity {
        account: Some(SessionAccount {
            for_message: "m1".to_string(),
            done: Vec::new(),
            now: Some("Writing the round tests".to_string()),
            next: None,
            group: None,
            at: at(26),
        }),
        ..Default::default()
    });
    let mut b = job("B", "Rail on beads", Vec::new());
    b.waiting_for = vec![item("ask:1", "Which time zone do the tests run in?", WaitingSource::AskCard)];
    let mut c = job("C", "Docs pass", Vec::new());
    c.waits = Some(waits("A", StartCondition::PrLands));
    let mut d = job("D", "Release notes", Vec::new());
    d.waits = Some(waits("B", StartCondition::Ends));
    let mut e = job("E", "Fix the fixture", vec![attachment("pr", "9", AttachmentState::Spent, 12, &[("state", "merged")])]);
    e.state = SessionState::Ended;
    let mut g = job("G", "Grandchild", Vec::new());
    g.activity = Some(SessionActivity { now: Some("Editing gate.rs".to_string()), ..Default::default() });
    let below = vec![
        below(a, "P", &["Plan", "Build", "Review"]),
        below(g, "A", &[]),
        below(b, "P", &[]),
        below(c, "P", &[]),
        below(d, "P", &[]),
        below(e, "P", &[]),
    ];
    (parent, below)
}

fn node<'a>(map: &'a ipc::JobMap, id: &str) -> &'a ipc::JobMapNode {
    map.nodes.iter().find(|one| one.id == id).unwrap_or_else(|| panic!("no node {id}"))
}

#[test]
fn the_map_sorts_the_family_into_its_four_bands() {
    let (parent, jobs) = family();
    let map = map_of(&parent, &jobs, PLACES);
    assert_eq!(map.session_id.as_str(), "P");
    assert_eq!(map.places, 2);
    let band = |id: &str| (node(&map, id).band, node(&map, id).state);
    assert_eq!(band("A"), (JobMapBand::Now, JobMapState::Working));
    assert_eq!(band("B"), (JobMapBand::Now, JobMapState::Asking));
    assert_eq!(band("G"), (JobMapBand::Now, JobMapState::Working));
    assert_eq!(band("C"), (JobMapBand::Next, JobMapState::Queued));
    assert_eq!(band("D"), (JobMapBand::Next, JobMapState::Queued));
    assert_eq!(band("E"), (JobMapBand::Done, JobMapState::Merged));
    let later: Vec<&str> = map.nodes.iter().filter(|one| one.band == JobMapBand::Later).map(|one| one.id.as_str()).collect();
    assert_eq!(later, ["plan:P:docs", "plan:P:cleanup"], "the group handed to A and the one for the parent itself are not planned");
    assert_eq!(node(&map, "plan:P:docs").group.as_deref(), Some("docs"));
    assert_eq!(node(&map, "plan:P:docs").state, JobMapState::Planned);
}

#[test]
fn a_node_says_who_started_it_how_far_it_is_and_what_it_asks() {
    let (parent, jobs) = family();
    let map = map_of(&parent, &jobs, PLACES);
    assert_eq!(node(&map, "G").parent.as_str(), "A", "a grandchild nests in its starter");
    assert_eq!(node(&map, "A").parent.as_str(), "P");
    assert_eq!(node(&map, "C").order, Some(1));
    assert_eq!(node(&map, "D").order, Some(2));
    assert_eq!(node(&map, "A").order, None);
    let track = node(&map, "A").track.as_ref().expect("a track");
    assert_eq!((track.steps.as_slice(), track.current), (["Plan".to_string(), "Build".to_string(), "Review".to_string()].as_slice(), Some(1)));
    assert!(node(&map, "B").track.is_none());
    let ask = node(&map, "B").ask.as_ref().expect("an ask");
    assert_eq!((ask.id.as_str(), ask.text.as_str()), ("ask:1", "Which time zone do the tests run in?"));
    assert!(node(&map, "A").ask.is_none());
}

#[test]
fn a_running_node_carries_the_line_the_now_panel_reads_and_its_pull_request() {
    let (parent, jobs) = family();
    let map = map_of(&parent, &jobs, PLACES);
    let said = node(&map, "A").activity.as_ref().expect("an account");
    assert_eq!(said.text, "Writing the round tests");
    assert_eq!(said.since, Some(at(26)));
    let call = node(&map, "G").activity.as_ref().expect("a tool call");
    assert_eq!((call.text.as_str(), call.since.clone()), ("Editing gate.rs", None));
    assert!(node(&map, "C").activity.is_none(), "a queued Job has nothing running");
    let pull = node(&map, "A").pull.as_ref().expect("a pull request");
    assert_eq!((pull.number, pull.state), (12, JobMapPullState::Passed));
    let landed = node(&map, "E").pull.as_ref().expect("a merged pull request");
    assert_eq!((landed.number, landed.state), (9, JobMapPullState::Merged));
}

#[test]
fn an_edge_runs_from_the_job_waited_on_and_says_whether_it_is_met_and_held_on_the_person() {
    let (parent, jobs) = family();
    let map = map_of(&parent, &jobs, PLACES);
    assert_eq!(map.edges.len(), 2);
    let lands = map.edges.iter().find(|one| one.to == "C").expect("an edge to C");
    assert_eq!((lands.from.as_str(), lands.condition.clone(), lands.met, lands.held_on_you), ("A", StartCondition::PrLands, false, false));
    let ends = map.edges.iter().find(|one| one.to == "D").expect("an edge to D");
    assert_eq!((ends.from.as_str(), ends.condition.clone(), ends.met, ends.held_on_you), ("B", StartCondition::Ends, false, true), "B asks the person");
}

#[test]
fn a_condition_is_met_when_what_it_names_has_happened() {
    let (parent, mut jobs) = family();
    jobs[0].record.attachments[0].detail.insert("state".to_string(), "merged".to_string());
    jobs[2].record.state = SessionState::Ended;
    let map = map_of(&parent, &jobs, PLACES);
    assert!(map.edges.iter().all(|one| one.met), "A's pull request merged and B ended");
    assert_eq!(node(&map, "A").pull.as_ref().map(|one| one.state), Some(JobMapPullState::Merged));
    assert_eq!(node(&map, "B").band, JobMapBand::Done);
    assert!(node(&map, "B").ask.is_none(), "an ended Job asks nothing");
}

#[test]
fn a_group_done_wait_is_met_by_every_task_of_the_group() {
    let (mut parent, mut jobs) = family();
    parent.plan = Some(plan(vec![group("build", "Build", false, &[PlanTaskState::Done, PlanTaskState::Working])]));
    jobs[3].record.waits = Some(waits("P", StartCondition::GroupDone { group: "build".to_string() }));
    let edge = |jobs: &[Below], parent: &SessionRecord| map_of(parent, jobs, PLACES).edges.into_iter().find(|one| one.to == "C").expect("an edge");
    assert!(!edge(&jobs, &parent).met);
    parent.plan.as_mut().expect("a plan").groups[0].tasks[1].state = PlanTaskState::Done;
    assert!(edge(&jobs, &parent).met);
}

#[test]
fn a_job_on_its_start_card_is_next_and_holds_the_edge_behind_it() {
    let (parent, mut jobs) = family();
    jobs[2].record.hosted.as_mut().expect("hosted").start = Some(ipc::StartHeld { asks_delivery: false, picked: None, message: None, queued: false });
    jobs[2].record.waiting_for = vec![item("start:B", "Start Rail on beads", WaitingSource::FirstMessage)];
    let map = map_of(&parent, &jobs, PLACES);
    assert_eq!((node(&map, "B").band, node(&map, "B").state), (JobMapBand::Next, JobMapState::Held));
    assert!(node(&map, "B").ask.is_none(), "the start card is a state, not a question");
    assert_eq!(node(&map, "B").order, Some(1));
    assert!(map.edges.iter().find(|one| one.to == "D").expect("an edge").held_on_you);
}

#[test]
fn a_parent_that_started_nothing_has_an_empty_map() {
    let parent = job("P", "Parent", Vec::new());
    let map = map_of(&parent, &[], PLACES);
    assert!(map.nodes.is_empty() && map.edges.is_empty());
}

#[test]
fn a_live_job_whose_pull_request_merged_is_done() {
    let (parent, mut jobs) = family();
    let a = jobs.iter_mut().find(|one| one.record.id.as_str() == "A").expect("A");
    a.record.attachments = vec![attachment("pr", "12", AttachmentState::Spent, 30, &[("state", "merged")])];
    let map = map_of(&parent, &jobs, PLACES);
    assert_eq!((node(&map, "A").band, node(&map, "A").state), (JobMapBand::Done, JobMapState::Merged));
}

#[test]
fn a_job_that_waits_on_several_draws_an_edge_for_each_wait() {
    let (parent, mut jobs) = family();
    let mut both = job("H", "Both", Vec::new());
    both.waits = Some(waits("A", StartCondition::PrPushed));
    both.also_waits = vec![waits("B", StartCondition::Ends)];
    jobs.push(below(both, "P", &[]));
    let map = map_of(&parent, &jobs, PLACES);
    let into_h: Vec<(&str, StartCondition, bool)> =
        map.edges.iter().filter(|edge| edge.to == "H").map(|edge| (edge.from.as_str(), edge.condition.clone(), edge.met)).collect();
    assert_eq!(into_h, [("A", StartCondition::PrPushed, true), ("B", StartCondition::Ends, false)]);
    assert_eq!(node(&map, "H").state, JobMapState::Queued);
}

#[test]
fn the_places_are_the_ones_the_map_is_given() {
    let (parent, jobs) = family();
    assert_eq!(map_of(&parent, &jobs, 3).places, 3);
    assert_eq!(map_of(&parent, &jobs, 1).places, 1);
}

#[test]
fn a_plan_group_a_started_job_covers_without_being_named_no_longer_shows_as_planned() {
    let (parent, mut jobs) = family();
    // Titled for the group, with other words round it: the group's title sits inside the Job's.
    jobs.push(below(job("H", "Write the docs for the map", Vec::new()), "P", &[]));
    // Done already: an ended Job covers its group as a running one does.
    let mut cleaned = job("K", "Tidy", Vec::new());
    cleaned.state = SessionState::Ended;
    cleaned.title = Some("Clean up".to_string());
    jobs.push(below(cleaned, "P", &[]));
    let map = map_of(&parent, &jobs, PLACES);
    let later: Vec<&str> = map.nodes.iter().filter(|one| one.band == JobMapBand::Later).map(|one| one.id.as_str()).collect();
    assert!(later.is_empty(), "both groups are covered: {later:?}");
}

#[test]
fn a_plan_group_is_covered_by_the_brief_a_job_waits_on_and_by_a_job_its_own_starter_started_only() {
    let (parent, mut jobs) = family();
    let mut worded = job("H", "Second pass", Vec::new());
    let mut wait = waits("A", StartCondition::Ends);
    wait.brief = "Please write the DOCS, then stop.".to_string();
    worded.waits = Some(wait);
    jobs.push(below(worded, "P", &[]));
    let map = map_of(&parent, &jobs, PLACES);
    let later: Vec<&str> = map.nodes.iter().filter(|one| one.band == JobMapBand::Later).map(|one| one.id.as_str()).collect();
    assert_eq!(later, ["plan:P:cleanup"], "the brief it waits on names the docs group");

    // A Job started by another Job below does not cover the parent's group.
    let (parent, mut jobs) = family();
    jobs.push(below(job("H", "Write the docs", Vec::new()), "A", &[]));
    let map = map_of(&parent, &jobs, PLACES);
    assert!(map.nodes.iter().any(|one| one.id == "plan:P:docs"), "it was started by A, not by P");
}
