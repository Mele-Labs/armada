//! Who a pull request's review waits on, in the merge box under its chips: To talk to, a list with one row a
//! team and its people beside it, the people on no team last; then Approved, one line of names. A team's colour
//! is only its dot, so the state glyphs are the only other colour in it.

use gpui::{div, prelude::*, AnyElement, Context, FontWeight, Pixels, Role, SharedString};
use ipc::{PullRequestReviewer, PullRequestReviewerKind, PullRequestVerdict};

use super::rows::{glyph, tip, Size};
use super::JobView;
use crate::labels::labelled;
use crate::look::{token, Look, Token};

/// The team column of To talk to, so every row's people start in one line.
const TEAM_W: f32 = 190.;

/// One card of a row: a team's people in it, or the people on no team where `team` is None.
#[derive(Debug, PartialEq)]
pub(super) struct Card<'a> {
    pub team: Option<&'a str>,
    /// The team was asked as a whole and still is, which only the To talk to row says.
    pub asked: bool,
    /// Asked, and none of its people has reviewed: Nobody picked it up.
    pub nobody: bool,
    pub members: Vec<&'a PullRequestReviewer>,
}

/// The two rows: who is left to talk to, and who approved.
#[derive(Debug, PartialEq)]
pub(super) struct Rows<'a> {
    pub talk: Vec<Card<'a>>,
    pub approved: Vec<Card<'a>>,
}

/// The reviewers in their rows and cards. A team asked stands in To talk to with its people who have not
/// approved, or with none; a person approved stands in Approved, in their team's card there. Teams keep the
/// order the forge gave, those asked first; the people on no team come last in each row.
pub(super) fn rows_of(reviewers: &[PullRequestReviewer]) -> Rows<'_> {
    let asked: Vec<&str> = reviewers.iter().filter(|one| one.kind == PullRequestReviewerKind::Team).map(|one| one.login.as_str()).collect();
    let mut teams = asked.clone();
    for team in reviewers.iter().filter_map(|one| one.team.as_deref()) {
        if !teams.contains(&team) {
            teams.push(team);
        }
    }
    let people = |approved: bool| reviewers.iter().filter(move |one| one.kind == PullRequestReviewerKind::Person && (one.verdict == Some(PullRequestVerdict::Approved)) == approved);
    let row = |approved: bool| {
        let mut cards: Vec<Card> = teams
            .iter()
            .map(|team| {
                let asked = !approved && asked.contains(team);
                let nobody = asked && !reviewers.iter().any(|one| one.team.as_deref() == Some(*team) && one.verdict.is_some());
                Card { team: Some(*team), asked, nobody, members: people(approved).filter(|one| one.team.as_deref() == Some(*team)).collect() }
            })
            .filter(|card| card.asked || !card.members.is_empty())
            .collect();
        let alone: Vec<&PullRequestReviewer> = people(approved).filter(|one| one.team.is_none()).collect();
        if !alone.is_empty() {
            cards.push(Card { team: None, asked: false, nobody: false, members: alone });
        }
        cards
    };
    Rows { talk: row(false), approved: row(true) }
}

/// Each team among a pull request's reviewers with its colour: the chart hues in turn over the teams sorted by
/// slug, so up to six teams on one pull request never share a colour and every read gives the same.
pub(super) fn team_hues(reviewers: &[PullRequestReviewer]) -> Vec<(&str, Token)> {
    const HUES: [Token; 6] = [token::CHART_1, token::CHART_2, token::CHART_3, token::CHART_4, token::CHART_5, token::CHART_6];
    let mut teams: Vec<&str> = reviewers.iter().filter_map(|one| if one.kind == PullRequestReviewerKind::Team { Some(one.login.as_str()) } else { one.team.as_deref() }).collect();
    teams.sort_unstable();
    teams.dedup();
    teams.into_iter().enumerate().map(|(at, team)| (team, HUES[at % HUES.len()])).collect()
}

/// A reviewer's state as a glyph, its word and its hue.
fn stand_of(verdict: Option<PullRequestVerdict>) -> (&'static str, &'static str, Token) {
    match verdict {
        None => ("clock", "Not reviewed", token::STATUS_AWAITING_REVIEW),
        Some(PullRequestVerdict::ChangesRequested) => ("ban", "Changes asked", token::STATUS_COMPLETED_FAILED),
        Some(PullRequestVerdict::Commented) => ("scroll-text", "Commented", token::FG_MUTED),
        Some(PullRequestVerdict::Approved) => ("check", "Approved", token::STATUS_COMPLETED_SUCCESS),
    }
}

/// Up to two letters of a login, for its round mark.
pub(super) fn initials(login: &str) -> String {
    let mut parts = login.split(['-', '_', '.']).filter(|part| !part.is_empty());
    let first = parts.next().and_then(|part| part.chars().next());
    let second = parts.next().and_then(|part| part.chars().next()).or_else(|| login.chars().nth(1));
    first.into_iter().chain(second).flat_map(char::to_uppercase).collect()
}

/// A person's round mark: their initials, semibold and a little under half the circle's width, so they sit
/// inside it with room round them. The pill's and a comment card's differ only in the circle's size.
pub(super) fn avatar(look: &Look, size: Pixels, login: &str) -> gpui::Div {
    div()
        .flex_none()
        .size(size)
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(look.color(token::FG_DEFAULT).opacity(0.12))
        .text_size(size * 0.45)
        .line_height(size)
        .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
        .text_color(look.color(token::FG_MUTED))
        .child(SharedString::from(initials(login)))
}

/// A team's dot in its chart hue: the only place its colour is drawn.
fn dot(look: &Look, team: &str, hues: &[(&str, Token)]) -> gpui::Div {
    let hue = hues.iter().find(|(one, _)| *one == team).map_or(token::CHART_1, |(_, hue)| *hue);
    div().flex_none().size(gpui::px(8.)).rounded_full().bg(look.color(hue))
}

impl JobView {
    /// Reviewers (`PullRequestReviewers`) in the merge box: To talk to, then Approved, each under its heading.
    /// A section with nobody in it is not drawn; nothing where the page names nobody.
    pub(super) fn reviewer_rows(&self, reviewers: &[PullRequestReviewer], look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        if reviewers.is_empty() {
            return None;
        }
        let rows = rows_of(reviewers);
        let hues = team_hues(reviewers);
        let section = |id: &'static str, said: &'static str, icon: &'static str, hue: Token, body: AnyElement| {
            let hue = look.color(hue);
            let heading = div()
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_1))
                .text_size(look.length(token::TEXT_XS))
                .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                .text_color(hue)
                .child(glyph(look, icon, Size::Small, hue))
                .child(said);
            labelled(div().id(id).flex().flex_col().gap(look.length(token::SPACE_1)).min_w_0().child(heading).child(body), Role::Group, said).into_any_element()
        };
        let talk = (!rows.talk.is_empty()).then(|| {
            let list = div()
                .flex()
                .flex_col()
                .min_w_0()
                .overflow_hidden()
                .rounded(look.length(token::RADIUS_MD))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_SUBTLE))
                .children(rows.talk.iter().enumerate().map(|(at, card)| self.team_row(at, card, &hues, look, cx)));
            section("pull-reviewers-talk", "To talk to", "clock", token::STATUS_AWAITING_REVIEW, list.into_any_element())
        });
        let approved = (!rows.approved.is_empty()).then(|| {
            let names: Vec<AnyElement> = rows
                .approved
                .iter()
                .flat_map(|card| card.members.iter().map(move |one| (*one, card.team)))
                .map(|(one, team)| {
                    let tag = team.map(|team| {
                        div()
                            .id(SharedString::from(format!("pull-reviewers-approved:team:{}", one.login)))
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap(look.length(token::SPACE_1))
                            .text_size(look.length(token::TEXT_2XS))
                            .text_color(look.color(token::FG_MUTED))
                            .whitespace_nowrap()
                            .tooltip(tip("Team"))
                            .child(dot(look, team, &hues))
                            .child(SharedString::from(team.to_string()))
                    });
                    div().flex_none().flex().items_center().gap(look.length(token::SPACE_1)).child(self.reviewer("pull-reviewers-approved", one, false, look, cx)).children(tag).into_any_element()
                })
                .collect();
            let line = div().flex().flex_wrap().items_center().gap_x(look.length(token::SPACE_4)).gap_y(look.length(token::SPACE_1)).min_w_0().children(names);
            section("pull-reviewers-approved", "Approved", "check", token::STATUS_COMPLETED_SUCCESS, line.into_any_element())
        });
        Some(labelled(div().id("pull-reviewers").flex().flex_col().gap(look.length(token::SPACE_3)).min_w_0().children(talk).children(approved), Role::Region, "Reviewers").into_any_element())
    }

    /// One row of To talk to: the team's dot and its name with the org dimmed, in a fixed column; then its
    /// people, and whether the team was asked as a whole or nobody on it picked it up. The people on no team
    /// stand in a row of their own, named No team.
    fn team_row(&self, at: usize, card: &Card, hues: &[(&str, Token)], look: &Look, cx: &Context<Self>) -> AnyElement {
        let row = "pull-reviewers-talk";
        let muted = look.color(token::FG_MUTED);
        let name = card.team.unwrap_or("No team");
        let team = match card.team {
            Some(team) => {
                let (org, slug) = team.rsplit_once('/').map_or((None, team), |(org, slug)| (Some(org), slug));
                div()
                    .id(SharedString::from(format!("{row}:name:{team}")))
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_2))
                    .min_w_0()
                    .whitespace_nowrap()
                    .tooltip(tip("Team"))
                    .child(dot(look, team, hues))
                    .children(org.map(|org| div().flex_none().text_color(muted).child(SharedString::from(format!("{org}/")))))
                    .child(div().min_w_0().truncate().font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).child(SharedString::from(slug.to_string())))
                    .into_any_element()
            }
            None => div().text_color(muted).child("No team").into_any_element(),
        };
        let asked = card.asked.then(|| {
            let (said, tip_said, hue) = if card.nobody {
                ("Nobody picked it up", "The team was asked, and none of its people has reviewed", token::STATUS_AWAITING_REVIEW)
            } else {
                ("team asked", "The team was asked as a whole", token::FG_MUTED)
            };
            labelled(
                div().id(SharedString::from(format!("{row}:asked:{name}"))).flex_none().text_color(look.color(hue)).whitespace_nowrap().tooltip(tip(tip_said)).child(said),
                Role::Status,
                said,
            )
        });
        let people = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(look.length(token::SPACE_3))
            .gap_y(look.length(token::SPACE_1))
            .children(card.members.iter().map(|one| self.reviewer(row, one, true, look, cx)))
            .children(asked);
        labelled(
            div()
                .id(SharedString::from(format!("{row}:team:{name}")))
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_3))
                .min_h(look.length(token::H_CONTROL_SM) + look.length(token::SPACE_2))
                .px(look.length(token::SPACE_3))
                .py(look.length(token::SPACE_1))
                .text_size(look.length(token::TEXT_XS))
                .when(at > 0, |row| row.border_t(look.length(token::BORDER_WIDTH)).border_color(look.color(token::BORDER_SUBTLE)))
                .child(div().flex_none().w(gpui::px(TEAM_W)).min_w_0().overflow_hidden().child(team))
                .child(people),
            Role::Group,
            name.to_string(),
        )
        .into_any_element()
    }

    /// A person: their initials in a round mark and their login, then, where `state`, their state's glyph in its
    /// hue. A press opens their profile where the forge gave one.
    fn reviewer(&self, row: &str, one: &PullRequestReviewer, state: bool, look: &Look, cx: &Context<Self>) -> AnyElement {
        let (icon, said, hue) = stand_of(one.verdict);
        let login = SharedString::from(one.login.clone());
        let mark = state.then(|| labelled(div().id(SharedString::from(format!("{row}:verdict:{}", one.login))).flex_none().tooltip(tip(said)).child(glyph(look, icon, Size::Small, look.color(hue))), Role::Image, said));
        let lit = look.color(token::BG_HOVER);
        let person = div()
            .id(SharedString::from(format!("{row}:reviewer:{}", one.login)))
            .flex_none()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_1))
            .h(look.length(token::H_CONTROL_SM))
            .px(look.length(token::SPACE_1))
            .rounded(look.length(token::RADIUS_SM))
            .text_size(look.length(token::TEXT_XS))
            .text_color(look.color(token::FG_DEFAULT))
            .whitespace_nowrap()
            .child(avatar(look, gpui::px(20.), &one.login))
            .child(login.clone())
            .children(mark)
            .when_some(one.name.clone(), |person, name| person.tooltip(tip(name)))
            .when_some(one.url.clone(), |person, url| person.cursor_pointer().hover(move |style| style.bg(lit)).on_click(cx.listener(move |_, _, _, cx| cx.open_url(&url))));
        labelled(person, Role::ListItem, login).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person(login: &str, verdict: Option<PullRequestVerdict>, team: Option<&str>) -> PullRequestReviewer {
        PullRequestReviewer { login: login.into(), kind: PullRequestReviewerKind::Person, verdict, name: None, url: None, team: team.map(str::to_string) }
    }

    fn team(slug: &str) -> PullRequestReviewer {
        PullRequestReviewer { login: slug.into(), kind: PullRequestReviewerKind::Team, verdict: None, name: None, url: None, team: None }
    }

    #[test]
    fn who_has_not_approved_is_to_talk_to_in_their_teams_card_and_who_approved_stands_in_their_teams_card_under_approved() {
        use PullRequestVerdict::*;
        let reviewers = vec![
            person("ana", Some(ChangesRequested), Some("team-platform")),
            person("bo", None, Some("team-platform")),
            person("cy", Some(Approved), Some("team-platform")),
            team("team-platform"),
            team("appsec-reviewers"),
            person("dee", Some(Approved), Some("team-web")),
            person("eli", Some(Commented), None),
            person("fay", Some(Approved), None),
        ];
        let rows = rows_of(&reviewers);
        fn said<'a>(cards: &[Card<'a>]) -> Vec<(Option<&'a str>, bool, bool, Vec<&'a str>)> {
            cards.iter().map(|card| (card.team, card.asked, card.nobody, card.members.iter().map(|one| one.login.as_str()).collect())).collect()
        }
        assert_eq!(
            said(&rows.talk),
            [(Some("team-platform"), true, false, vec!["ana", "bo"]), (Some("appsec-reviewers"), true, true, vec![]), (None, false, false, vec!["eli"])],
            "teams asked first, in the forge's order; a team asked that none of its people reviewed still stands; the people on no team last"
        );
        assert_eq!(said(&rows.approved), [(Some("team-platform"), false, false, vec!["cy"]), (Some("team-web"), false, false, vec!["dee"]), (None, false, false, vec!["fay"])], "Approved never says a team was asked");
    }

    #[test]
    fn the_teams_of_a_pull_request_take_the_chart_hues_in_slug_order_and_initials_take_a_letter_from_each_part() {
        let reviewers = vec![person("ana", None, Some("team-platform")), team("team-platform"), team("appsec-reviewers"), person("dee", None, Some("team-web"))];
        let hues = team_hues(&reviewers);
        assert_eq!(hues, [("appsec-reviewers", token::CHART_1), ("team-platform", token::CHART_2), ("team-web", token::CHART_3)], "one hue a team, sorted by slug");
        let mut turned = reviewers.clone();
        turned.reverse();
        assert_eq!(team_hues(&turned), hues, "the forge's order does not move a colour");
        let six: Vec<PullRequestReviewer> = (1..=6).map(|n| team(&format!("t{n}"))).collect();
        let picked: Vec<Token> = team_hues(&six).into_iter().map(|(_, hue)| hue).collect();
        assert!(picked.iter().enumerate().all(|(at, hue)| !picked[..at].contains(hue)), "six teams, six colours: {picked:?}");
        assert_eq!(initials("marta"), "MA");
        assert_eq!(initials("omar-haddad"), "OH");
        assert_eq!(initials("x"), "X");
    }
}
