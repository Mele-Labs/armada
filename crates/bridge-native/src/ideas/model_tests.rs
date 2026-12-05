//! The Ideas tab's rules: what a filter keeps, how a sort and a grouping order the lines, which column a dragged card lands in.

use std::collections::BTreeMap;

use ipc::IdeaStage::{self, Building, Done, InYourBuild, Landed, Planned, Shaping};

use super::model::*;

/// The first stage, which a glob of the variants would clash with the idea itself over.
const FIRST: IdeaStage = IdeaStage::Idea;

fn idea(id: &str, title: &str, stage: IdeaStage) -> Idea {
    Idea { id: id.into(), parent: None, title: title.into(), stage, proposed: None, moved: None, sub_project: None, pulls: Vec::new(), jobs: Vec::new(), test: None, added_by: None }
}

fn moved(at: &str) -> Option<Moved> {
    Some(Moved { id: format!("m-{at}"), at: at.into(), by: Mover::You })
}

fn everything() -> Query {
    Query { stages: Vec::new(), sub_projects: Vec::new(), sort: Column::Title, descending: false, group: Group::None }
}

fn names() -> Vec<(String, String)> {
    vec![("s1".into(), "Quiet mode".into()), ("s2".into(), "Billing".into())]
}

fn row_ids(ideas: &[Idea], lines: &[Line]) -> Vec<String> {
    lines
        .iter()
        .map(|line| match line {
            Line::Head { title, .. } => format!("# {title}"),
            Line::Row { at, depth } => format!("{}{}", "-".repeat(*depth as usize), ideas[*at].id),
        })
        .collect()
}

#[test]
fn a_card_dropped_on_its_own_column_goes_nowhere() {
    assert_eq!(drop_target(Planned, Planned), None);
    assert_eq!(drop_target(Planned, Building), Some(Building));
    assert_eq!(drop_target(Done, FIRST), Some(FIRST));
}

#[test]
fn the_neighbour_stops_at_either_end() {
    assert_eq!(neighbour(FIRST, false), None);
    assert_eq!(neighbour(FIRST, true), Some(Shaping));
    assert_eq!(neighbour(Landed, true), Some(InYourBuild));
    assert_eq!(neighbour(InYourBuild, false), Some(Landed));
    assert_eq!(neighbour(Done, true), None);
}

#[test]
fn the_default_query_hides_done_and_nothing_else() {
    let query = Query::default();
    assert!(query.shows(&idea("a", "A", InYourBuild)));
    assert!(!query.shows(&idea("b", "B", Done)));
    assert_eq!(query.stage_word(), "Not done");
    assert_eq!(everything().stage_word(), "All stages");
}

#[test]
fn a_sub_project_filter_keeps_the_ideas_of_those_and_the_unsorted_ones_by_the_empty_id() {
    let mut a = idea("a", "A", FIRST);
    a.sub_project = Some("s1".into());
    let b = idea("b", "B", FIRST);
    let mut c = idea("c", "C", FIRST);
    c.sub_project = Some("s2".into());
    let ideas = [a, b, c];
    let mut query = everything();
    query.sub_projects = vec!["s1".into()];
    assert_eq!(ideas.iter().filter(|one| query.shows(one)).count(), 1);
    query.sub_projects = vec![NO_SUB_PROJECT.into()];
    assert_eq!(ideas.iter().filter(|one| query.shows(one)).map(|one| one.id.as_str()).collect::<Vec<_>>(), vec!["b"]);
    assert_eq!(query.sub_project_word(&names()), "No sub project");
}

#[test]
fn turning_a_stage_off_from_all_keeps_the_other_six_and_turning_it_back_on_clears_the_filter() {
    let mut query = everything();
    query.toggle_stage(Done);
    assert_eq!(query.stages, not_done());
    assert_eq!(query.stage_word(), "Not done");
    query.toggle_stage(Done);
    assert!(query.stages.is_empty());
}

#[test]
fn a_filter_never_empties_to_show_nothing() {
    let mut query = Query { stages: vec![Planned], ..everything() };
    query.toggle_stage(Planned);
    assert!(query.stages.is_empty());
}

#[test]
fn turning_a_sub_project_off_keeps_the_rest() {
    let every = vec!["s1".to_string(), "s2".to_string()];
    let mut query = everything();
    query.toggle_sub_project("s1", &every);
    assert_eq!(query.sub_projects, vec!["s2".to_string()]);
    query.toggle_sub_project("s1", &every);
    assert!(query.sub_projects.is_empty());
}

#[test]
fn pressing_a_column_sorts_by_it_and_pressing_it_again_turns_the_sort_over() {
    let mut query = everything();
    query.sorted_by(Column::Stage);
    assert_eq!((query.sort, query.descending), (Column::Stage, false));
    query.sorted_by(Column::Stage);
    assert!(query.descending);
    query.sorted_by(Column::LastMove);
    assert_eq!((query.sort, query.descending), (Column::LastMove, true));
    assert_eq!(query.sort_word(), "Sort: moved");
}

#[test]
fn the_table_sorts_by_each_column() {
    let mut a = idea("a", "banana", Planned);
    a.moved = moved("2026-12-01T10:00:00Z");
    a.sub_project = Some("s2".into());
    a.pulls = vec![1, 2];
    a.added_by = Some("Zed Job".into());
    let mut b = idea("b", "Apple", FIRST);
    b.moved = moved("2026-12-03T10:00:00Z");
    b.sub_project = Some("s1".into());
    b.jobs = vec!["One".into()];
    let c = idea("c", "cherry", Building);
    let ideas = [a, b, c];
    let sort = |column: Column, descending: bool| {
        let query = Query { sort: column, descending, ..everything() };
        row_ids(&ideas, &lines(&ideas, &query, &names()))
    };
    assert_eq!(sort(Column::Title, false), ["b", "a", "c"]);
    assert_eq!(sort(Column::Title, true), ["c", "a", "b"]);
    assert_eq!(sort(Column::Stage, false), ["b", "a", "c"]);
    assert_eq!(sort(Column::LastMove, true), ["b", "a", "c"]);
    assert_eq!(sort(Column::SubProject, false), ["a", "b", "c"]);
    assert_eq!(sort(Column::Links, true), ["a", "b", "c"]);
    assert_eq!(sort(Column::AddedBy, false), ["b", "c", "a"]);
}

#[test]
fn a_sub_idea_stands_under_its_parent_and_is_sorted_among_its_siblings() {
    let parent = idea("p", "Parent", Planned);
    let mut one = idea("c2", "Second", FIRST);
    one.parent = Some("p".into());
    let mut two = idea("c1", "First", Building);
    two.parent = Some("p".into());
    let other = idea("o", "Other", FIRST);
    let ideas = [parent, one, two, other];
    let query = everything();
    assert_eq!(row_ids(&ideas, &lines(&ideas, &query, &names())), ["o", "p", "-c1", "-c2"]);
}

#[test]
fn a_sub_idea_whose_parent_is_filtered_out_stands_as_a_top_idea() {
    let parent = idea("p", "Parent", Done);
    let mut child = idea("c", "Child", FIRST);
    child.parent = Some("p".into());
    let ideas = [parent, child];
    assert_eq!(row_ids(&ideas, &lines(&ideas, &Query::default(), &names())), ["c"]);
}

#[test]
fn grouping_by_stage_orders_the_groups_by_stage_and_keeps_a_sub_idea_with_its_parent() {
    let a = idea("a", "A", Building);
    let mut a_child = idea("a1", "A child", FIRST);
    a_child.parent = Some("a".into());
    let b = idea("b", "B", FIRST);
    let ideas = [a, a_child, b];
    let query = Query { group: Group::Stage, ..everything() };
    assert_eq!(row_ids(&ideas, &lines(&ideas, &query, &names())), ["# Idea", "b", "# Building", "a", "-a1"]);
}

#[test]
fn a_stage_head_carries_the_stage_whose_hue_it_wears() {
    let ideas = [idea("a", "A", Shaping)];
    let query = Query { group: Group::Stage, ..everything() };
    let heads: Vec<_> = lines(&ideas, &query, &names()).into_iter().filter_map(|line| if let Line::Head { stage, .. } = line { Some(stage) } else { None }).collect();
    assert_eq!(heads, vec![Some(Shaping)]);
}

#[test]
fn grouping_by_sub_project_puts_the_named_ones_in_alphabetical_order_and_the_rest_last() {
    let mut a = idea("a", "A", FIRST);
    a.sub_project = Some("s1".into());
    let b = idea("b", "B", FIRST);
    let mut c = idea("c", "C", FIRST);
    c.sub_project = Some("s2".into());
    let ideas = [a, b, c];
    let query = Query { group: Group::SubProject, ..everything() };
    assert_eq!(row_ids(&ideas, &lines(&ideas, &query, &names())), ["# Billing", "c", "# Quiet mode", "a", "# No sub project", "b"]);
}

#[test]
fn the_board_has_seven_columns_and_the_filter_empties_one_without_removing_it() {
    let ideas = [idea("a", "A", Planned), idea("b", "B", Done)];
    let board = lanes(&ideas, &Query::default(), &names());
    assert_eq!(board.iter().map(|lane| lane.stage).collect::<Vec<_>>(), STAGES.to_vec());
    assert!(board[6].cards.is_empty());
    assert_eq!(board[2].cards, vec![Card { at: 0, ghost: false }]);
}

#[test]
fn a_proposal_draws_a_ghost_in_the_proposed_column_after_its_cards() {
    let mut a = idea("a", "A", Planned);
    a.proposed = Some((Building, "Quiet mode Job".into()));
    let b = idea("b", "B", Building);
    let ideas = [a, b];
    let board = lanes(&ideas, &everything(), &names());
    assert_eq!(board[2].cards, vec![Card { at: 0, ghost: false }]);
    assert_eq!(board[3].cards, vec![Card { at: 1, ghost: false }, Card { at: 0, ghost: true }]);
}

#[test]
fn a_proposal_for_the_stage_it_is_at_draws_no_ghost() {
    let mut a = idea("a", "A", Planned);
    a.proposed = Some((Planned, "A Job".into()));
    let board = lanes(&[a], &everything(), &names());
    assert_eq!(board[2].cards.len(), 1);
}

#[test]
fn a_move_he_made_shows_at_once_and_settles_when_the_rows_catch_up() {
    let mut a = idea("a", "A", Planned);
    a.moved = moved("2026-12-01T10:00:00Z");
    a.proposed = Some((Building, "A Job".into()));
    let mut ideas = vec![a.clone()];
    let mut pending = BTreeMap::new();
    pending.insert("a".to_string(), Pending { stage: Building, was: Some("m-2026-12-01T10:00:00Z".into()) });

    apply(&mut ideas, &pending, "2026-12-05T12:00:00Z");
    assert_eq!(ideas[0].stage, Building);
    assert_eq!(ideas[0].proposed, None);
    assert_eq!(ideas[0].moved.as_ref().map(|one| one.by.clone()), Some(Mover::You));

    // The rows have not changed: still pending.
    settle(&mut pending, &[a.clone()]);
    assert_eq!(pending.len(), 1);

    // Fleet's answer: the stage is the one he asked for, and the newest move is another.
    let mut caught_up = a;
    caught_up.stage = Building;
    caught_up.moved = moved("2026-12-05T12:00:01Z");
    settle(&mut pending, &[caught_up]);
    assert!(pending.is_empty());
}

#[test]
fn a_pending_move_for_an_idea_that_is_gone_is_dropped() {
    let mut pending = BTreeMap::new();
    pending.insert("gone".to_string(), Pending { stage: Done, was: None });
    settle(&mut pending, &[idea("a", "A", FIRST)]);
    assert!(pending.is_empty());
}

#[test]
fn a_test_chip_says_nothing_while_fleet_says_nothing() {
    assert_eq!(test_word(None), None);
    assert_eq!(test_word(Some(ipc::IdeaTest::Passing)), Some("Passing"));
    assert_eq!(test_word(Some(ipc::IdeaTest::Failing)), Some("Failing"));
    assert_eq!(test_word(Some(ipc::IdeaTest::NotTested)), Some("Not tested"));
}

#[test]
fn chips_list_pull_requests_before_jobs() {
    let mut a = idea("a", "A", Landed);
    a.pulls = vec![4350];
    a.jobs = vec!["Quiet mode".into()];
    assert_eq!(a.chips().iter().map(Chip::text).collect::<Vec<_>>(), ["#4350", "Quiet mode"]);
}

#[test]
fn the_last_move_reads_who_and_how_long_ago() {
    let now = chrono::DateTime::parse_from_rfc3339("2026-12-05T12:00:00Z").unwrap().with_timezone(&chrono::Utc);
    let mut a = idea("a", "A", FIRST);
    assert_eq!(moved_text(&a, now), "");
    a.moved = Some(Moved { id: "m".into(), at: "2026-12-05T11:56:00Z".into(), by: Mover::You });
    assert_eq!(moved_text(&a, now), "You, 4 min ago");
}
