//! Who a pull request's review waits on, in the merge box under its chips: To talk to, everyone who has not
//! approved and the teams asked, then Approved. Each row holds its reviewers in a card per team, in that
//! team's own colour, and the people on no team after the cards.

use gpui::{div, prelude::*, AnyElement, Context, FontWeight, Hsla, Pixels, Role, SharedString};
use ipc::{PullRequestReviewer, PullRequestReviewerKind, PullRequestVerdict};

use super::rows::{glyph, tip, Size};
use super::JobView;
use crate::labels::labelled;
use crate::look::{token, Look, Token};

/// The label column of the two rows, so their cards start in one line.
const LABEL_W: f32 = 118.;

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

/// A reviewer's state as a glyph, its word and its hue, and whether its pill takes a fill of that hue.
fn stand_of(verdict: Option<PullRequestVerdict>) -> (&'static str, &'static str, Token, bool) {
    match verdict {
        None => ("clock", "Not reviewed", token::STATUS_AWAITING_REVIEW, true),
        Some(PullRequestVerdict::ChangesRequested) => ("ban", "Changes asked", token::STATUS_COMPLETED_FAILED, true),
        Some(PullRequestVerdict::Commented) => ("scroll-text", "Commented", token::FG_MUTED, false),
        Some(PullRequestVerdict::Approved) => ("check", "Approved", token::FG_MUTED, false),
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

impl JobView {
    /// Reviewers (`PullRequestReviewers`) in the merge box: To talk to and Approved, each a labelled row of
    /// team cards that wrap. A row with nobody in it is not drawn; nothing where the page names nobody.
    pub(super) fn reviewer_rows(&self, reviewers: &[PullRequestReviewer], look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        if reviewers.is_empty() {
            return None;
        }
        let rows = rows_of(reviewers);
        let hues = team_hues(reviewers);
        let row =|id: &'static str, said: &'static str, icon: &'static str, hue: Token, cards: &[Card]| -> Option<AnyElement> {
            if cards.is_empty() {
                return None;
            }
            let hue = look.color(hue);
            let label = div()
                .flex_none()
                .w(gpui::px(LABEL_W))
                .h(look.length(token::H_CONTROL_SM))
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_1))
                .text_size(look.length(token::TEXT_XS))
                .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                .text_color(hue)
                .child(glyph(look, icon, Size::Small, hue))
                .child(said);
            let cards: Vec<AnyElement> = cards.iter().map(|card| self.team_card(id, card, &hues, look, cx)).collect();
            Some(
                labelled(
                    div().id(id).flex().items_start().gap(look.length(token::SPACE_3)).min_w_0().child(label).child(div().flex_1().min_w_0().flex().flex_wrap().items_start().gap(look.length(token::SPACE_2)).children(cards)),
                    Role::Group,
                    said,
                )
                .into_any_element(),
            )
        };
        let talk = row("pull-reviewers-talk", "To talk to", "clock", token::STATUS_AWAITING_REVIEW, &rows.talk);
        let approved = row("pull-reviewers-approved", "Approved", "check", token::STATUS_COMPLETED_SUCCESS, &rows.approved);
        Some(labelled(div().id("pull-reviewers").flex().flex_col().gap(look.length(token::SPACE_2)).min_w_0().children(talk).children(approved), Role::Region, "Reviewers").into_any_element())
    }

    /// One team's card: a band in the team's colour with its mark and name, then its people as pills. The
    /// people on no team stand as pills with no card round them.
    fn team_card(&self, row: &str, card: &Card, hues: &[(&str, Token)], look: &Look, cx: &Context<Self>) -> AnyElement {
        let awaiting = look.color(token::STATUS_AWAITING_REVIEW);
        let pills: Vec<AnyElement> = card.members.iter().map(|one| self.reviewer_pill(row, one, look, cx)).collect();
        let nobody = card.nobody;
        let asked_tag = card.asked.then(|| {
            let said = if nobody { "Nobody picked it up" } else { "team asked" };
            let tip_said = if nobody { "The team was asked, and none of its people has reviewed" } else { "The team was asked as a whole" };
            labelled(
                div()
                    .id(SharedString::from(format!("{row}:asked:{}", card.team.unwrap_or_default())))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_1))
                    .h(look.length(token::H_CONTROL_SM))
                    .px(look.length(token::SPACE_2))
                    .rounded_full()
                    .bg(look.color(token::STATUS_AWAITING_REVIEW_BG))
                    .text_color(awaiting)
                    .text_size(look.length(token::TEXT_XS))
                    .whitespace_nowrap()
                    .tooltip(tip(tip_said))
                    .child(glyph(look, "clock", Size::Small, awaiting))
                    .child(said),
                Role::Status,
                said,
            )
        });
        let inside = div().flex().flex_wrap().items_center().gap(look.length(token::SPACE_1)).children(pills).children(asked_tag);
        let Some(team) = card.team else {
            return inside.into_any_element();
        };
        let hue: Hsla = look.color(hues.iter().find(|(one, _)| *one == team).map_or(token::CHART_1, |(_, hue)| *hue));
        let raised = look.color(token::BG_RAISED);
        let mark = div()
            .flex_none()
            .size(look.length(token::LEADING_XS))
            .rounded(look.length(token::RADIUS_SM))
            .bg(hue)
            .flex()
            .items_center()
            .justify_center()
            .child(glyph(look, "users", Size::Small, look.color(token::TEXT_ON_ACCENT)));
        let band = div()
            .id(SharedString::from(format!("{row}:team:{team}")))
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .px(look.length(token::SPACE_2))
            .py(look.length(token::SPACE_1))
            .bg(raised.blend(hue.opacity(0.24)))
            .text_size(look.length(token::TEXT_XS))
            .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
            .whitespace_nowrap()
            .min_w_0()
            .tooltip(tip("Team"))
            .child(mark)
            .child(div().min_w_0().truncate().child(SharedString::from(team.to_string())));
        labelled(
            div()
                .id(SharedString::from(format!("{row}:card:{team}")))
                .min_w_0()
                .max_w_full()
                .flex()
                .flex_col()
                .overflow_hidden()
                .rounded(look.length(token::RADIUS_MD))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(hue)
                .bg(raised.blend(hue.opacity(0.07)))
                .child(band)
                .child(inside.p(look.length(token::SPACE_2))),
            Role::Group,
            team.to_string(),
        )
        .into_any_element()
    }

    /// A person as a pill: their initials in a round mark, their login, and their state's glyph, filled in that
    /// state's hue where it waits on them. A press opens their profile where the forge gave one.
    fn reviewer_pill(&self, row: &str, one: &PullRequestReviewer, look: &Look, cx: &Context<Self>) -> AnyElement {
        let (icon, said, hue, filled) = stand_of(one.verdict);
        let hue = look.color(hue);
        let login = SharedString::from(one.login.clone());
        let initials = avatar(look, look.length(token::LEADING_XS), &one.login);
        let state = labelled(div().id(SharedString::from(format!("{row}:verdict:{}", one.login))).flex_none().tooltip(tip(said)).child(glyph(look, icon, Size::Small, hue)), Role::Image, said);
        let lit = look.color(token::BG_HOVER);
        let pill = div()
            .id(SharedString::from(format!("{row}:reviewer:{}", one.login)))
            .flex_none()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_1))
            .h(look.length(token::H_CONTROL_SM))
            .pl(look.length(token::SPACE_1))
            .pr(look.length(token::SPACE_2))
            .rounded_full()
            .when(filled, |pill| pill.bg(hue.opacity(0.14)).border(look.length(token::BORDER_WIDTH)).border_color(hue.opacity(0.4)))
            .text_size(look.length(token::TEXT_XS))
            .text_color(look.color(token::FG_DEFAULT))
            .whitespace_nowrap()
            .child(initials)
            .child(login.clone())
            .child(state)
            .when_some(one.name.clone(), |pill, name| pill.tooltip(tip(name)))
            .when_some(one.url.clone(), |pill, url| pill.cursor_pointer().hover(move |style| style.bg(lit)).on_click(cx.listener(move |_, _, _, cx| cx.open_url(&url))));
        labelled(pill, Role::ListItem, login).into_any_element()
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
