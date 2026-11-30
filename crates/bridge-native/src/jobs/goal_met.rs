//! Goal met?, the ask a sub project's orchestrator raises (`WaitingSource::GoalMet`), drawn in its Needs you as an ordinary
//! item is: the row holds the mark, Goal met? and the sub project's name; under it each line of the goal with the pull
//! requests that met it, then the ones that landed and met no line, as `#number title`; then the answers its caller wires.

use gpui::{div, prelude::*, svg, AnyElement, FontWeight, Role, SharedString};

use crate::assets::icon_path;
use crate::labels::labelled;
use crate::look::{token, Look};

/// The ask's mark on its row, in the hue of a Job waiting on him.
const MARK: &str = "circle-check";

/// What the row's mark says.
const WAITS: &str = "Waits on you: Goal met?";

/// The goal's lines as the card draws them: Fleet's, else the goal split on its lines where Fleet sent none, each met by none.
/// Then the pull requests that landed and that no line names, oldest first.
pub(crate) fn lines_of(met: &ipc::GoalMet) -> (Vec<ipc::GoalLine>, Vec<&ipc::LandedPull>) {
    let lines = if met.lines.is_empty() {
        met.goal.lines().map(str::trim).filter(|line| !line.is_empty()).map(|text| ipc::GoalLine { text: text.to_string(), pulls: Vec::new() }).collect()
    } else {
        met.lines.clone()
    };
    let rest = met.landed.iter().filter(|pull| !lines.iter().any(|line| line.pulls.contains(&pull.number))).collect();
    (lines, rest)
}

/// The words of the ask's row: the mark in amber, Goal met? in bold, then the sub project's name, muted.
pub(crate) fn head(look: &Look, id: &str, met: &ipc::GoalMet) -> Vec<AnyElement> {
    let mark = labelled(
        div()
            .id(SharedString::from(format!("{id}-mark")))
            .flex_none()
            .child(svg().path(icon_path(MARK)).size(look.length(token::SPACE_4)).text_color(look.color(token::STATUS_AWAITING_REVIEW)))
            .tooltip(crate::titlebar::parts::tip(WAITS)),
        Role::Image,
        WAITS,
    );
    let name = super::leads::name_of(&met.goal);
    vec![
        mark.into_any_element(),
        div().flex_none().font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).child("Goal met?").into_any_element(),
        div().min_w_0().truncate().text_color(look.color(token::FG_MUTED)).child(name).into_any_element(),
    ]
}

/// Under the row: each line of the goal, a green check where a pull request met it and its numbers at the right, else a
/// muted dot; then each pull request that landed and met no line. None where the goal has no line and nothing landed.
pub(crate) fn lines(look: &Look, id: &str, met: &ipc::GoalMet) -> Option<AnyElement> {
    let (lines, rest) = lines_of(met);
    if lines.is_empty() && rest.is_empty() {
        return None;
    }
    let mono = look.font_stack(token::FONT_MONO).into_iter().next().unwrap_or_default();
    let mark = |key: String, glyph: &'static str, ink: crate::look::Token, said: &'static str| {
        labelled(div().id(SharedString::from(key)).flex_none().child(svg().path(icon_path(glyph)).size(look.length(token::SPACE_3)).text_color(look.color(ink))).tooltip(crate::titlebar::parts::tip(said)), Role::Image, said)
    };
    let line = |key: String| div().id(SharedString::from(key)).flex().items_center().gap(look.length(token::SPACE_2)).min_h(look.length(token::H_ROW));
    let goal = lines.into_iter().enumerate().map(|(at, one)| {
        let met_by = one.pulls.iter().map(|number| format!("#{number}")).collect::<Vec<_>>().join(" ");
        let (glyph, ink, said) = if one.pulls.is_empty() { ("dot", token::FG_SUBTLE, "No pull request named") } else { ("check", token::STATUS_COMPLETED_SUCCESS, "Landed") };
        let name = if met_by.is_empty() { one.text.clone() } else { format!("{}, {met_by}", one.text) };
        labelled(
            line(format!("{id}-line-{at}"))
                .child(mark(format!("{id}-line-mark-{at}"), glyph, ink, said))
                .child(div().flex_1().min_w_0().truncate().text_color(look.color(token::FG_DEFAULT)).child(one.text))
                .when(!met_by.is_empty(), |line| line.child(div().flex_none().font_family(mono.clone()).text_color(look.color(token::FG_MUTED)).child(met_by))),
            Role::ListItem,
            name,
        )
        .into_any_element()
    });
    let landed = rest.into_iter().enumerate().map(|(at, pull)| {
        let name = format!("#{} {}", pull.number, pull.title);
        labelled(
            line(format!("{id}-landed-{at}"))
                .child(mark(format!("{id}-landed-mark-{at}"), "git-merge", token::STATUS_COMPLETED_SUCCESS, "Landed"))
                .child(div().flex_none().font_family(mono.clone()).text_color(look.color(token::FG_MUTED)).child(format!("#{}", pull.number)))
                .child(div().min_w_0().truncate().text_color(look.color(token::FG_DEFAULT)).child(pull.title.clone())),
            Role::ListItem,
            name,
        )
        .into_any_element()
    });
    let list = div()
        .id(SharedString::from(format!("{id}-lines")))
        .flex()
        .flex_col()
        .px(look.length(token::SPACE_3))
        .text_size(look.length(token::TEXT_XS))
        .line_height(look.length(token::LEADING_SM))
        .children(goal)
        .children(landed);
    Some(labelled(list, Role::List, "Goal met? lines").into_any_element())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn met(goal: &str, lines: &[(&str, &[u64])], landed: &[u64]) -> ipc::GoalMet {
        ipc::GoalMet {
            sub_project: "s1".into(),
            goal: goal.into(),
            landed: landed.iter().map(|number| ipc::LandedPull { number: *number, title: format!("Pull {number}") }).collect(),
            lines: lines.iter().map(|(text, pulls)| ipc::GoalLine { text: text.to_string(), pulls: pulls.to_vec() }).collect(),
        }
    }

    #[test]
    fn each_line_keeps_the_pulls_that_met_it_and_a_pull_that_met_none_follows() {
        let held = met("Rows\nPhone", &[("Rows", &[4102]), ("Phone", &[])], &[4102, 4111]);
        let (lines, rest) = lines_of(&held);
        assert_eq!(lines.iter().map(|one| (one.text.as_str(), one.pulls.clone())).collect::<Vec<_>>(), [("Rows", vec![4102]), ("Phone", vec![])]);
        assert_eq!(rest.iter().map(|pull| pull.number).collect::<Vec<_>>(), [4111], "only the pull no line names");
    }

    #[test]
    fn a_fleet_that_sent_no_lines_has_the_goal_split_on_its_lines_each_met_by_none() {
        let held = met("Rows\n\n  Phone ", &[], &[4102]);
        let (lines, rest) = lines_of(&held);
        assert_eq!(lines.iter().map(|one| one.text.as_str()).collect::<Vec<_>>(), ["Rows", "Phone"]);
        assert!(lines.iter().all(|one| one.pulls.is_empty()));
        assert_eq!(rest.len(), 1, "what landed still shows");
    }
}
