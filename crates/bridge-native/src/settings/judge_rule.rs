//! Pull requests › Judges: each judge type a project sees, drawn as Review checks draws a check: its name over where it
//! came from, one line of words that says which pull requests it reads, and at its right Edit and the switch that says
//! whether it runs.
//!
//! **Each judge that is switched on is a rule of its own**, `judge_<id>` with the id's hyphens as underscores: when a Job opens a pull request, run that judge. A
//! switch on makes the rule and a switch off takes it away, saved at once through `save_lifecycle_piece` as a piece within the
//! project, as `review_rule` keeps Review my PRs. The one setting a judge's rule holds is a condition on files, and Edit
//! opens the rule in Settings › Lifecycles, where its files picker is. A judge switched off has no rule, and no Edit.
//!
//! The types and the rules are read off the main thread when the project's page is shown.

use std::collections::BTreeMap;

use gpui::{div, prelude::*, AnyElement, Context, FocusHandle, FontWeight, Role, SharedString, Task, Toggled, Window};
use ipc::{JudgeType, LifecycleRule, PieceScope, RuleAct, RuleWhen};

use super::project::{Column, Key};
use super::review_rule::source_said;
use super::overlay::SettingsOverlay;
use super::view::{bone, ghost, mono, refusal, ringed, small, switch_track, tip};
use crate::labels::labelled;
use crate::lanes_editor::rule as rules;
use crate::look::{token, Look};

/// What the page holds of the judge types and the project's rules for them.
#[derive(Default)]
pub struct JudgeRule {
    /// The project they were read for.
    project: Option<String>,
    /// `None` while read; `Err` is Fleet's own sentence.
    judges: Option<Result<Vec<JudgeType>, String>>,
    /// The project's rules that run a judge, each by `rule_id`.
    rules: Option<Result<Vec<LifecycleRule>, String>>,
    /// A switch's key by judge id, and an Edit's. The first switch takes the grid cell's.
    stops: BTreeMap<String, FocusHandle>,
    edits: BTreeMap<String, FocusHandle>,
    /// What Fleet said of the last save, where it refused.
    refused: Option<String>,
    saving: bool,
    read: Option<Task<()>>,
    save: Option<Task<()>>,
}

/// One row: the judge, where it came from, the files its rule waits for, and whether a rule runs it.
struct Shown {
    id: String,
    name: String,
    source: ipc::ReviewToolSource,
    on: bool,
    /// The lines of the rule's condition on files, `!` before one it takes out. Empty reads every PR.
    files: Vec<String>,
}

/// The id of the rule that runs judge `id`. A rule id is lower case letters, digits and underscores, so a judge's
/// hyphens become underscores: Fleet refuses a rule whose id holds one.
pub fn rule_id(id: &str) -> String {
    format!("judge_{}", id.replace('-', "_"))
}

/// The name of the rule that runs `judge`.
pub fn rule_name(judge: &str) -> String {
    format!("{judge} on my PRs")
}

/// The rule that has the judge read every pull request a Job of `project` opens.
pub fn made_rule(id: &str, judge: &str, project: &str) -> LifecycleRule {
    let act = RuleAct::RunJudges { judges: vec![id.to_string()] };
    rules::blank(&rule_id(id), &rule_name(judge), PieceScope::Within { id: project.to_string() }, RuleWhen::Job { event: "pull_request_opened".into() }, vec![rules::doing(&rules::Vocab::default(), None, act)])
}

/// The lines of a rule's condition on files, none where it holds no such condition.
pub fn files_of(rule: &LifecycleRule) -> Vec<String> {
    rule.conditions.iter().find_map(rules::files_of).map(<[String]>::to_vec).unwrap_or_default()
}

/// The files of a judge's line, with a line that takes one out said `except`: `db/migrations/, except db/migrations/README.md`.
pub fn files_said(files: &[String]) -> String {
    files.iter().map(|line| line.strip_prefix('!').map_or_else(|| line.clone(), |path| format!("except {path}"))).collect::<Vec<_>>().join(", ")
}

/// A judge's line of words: `Reads every PR`, or `When the PR changes ` and its files.
pub fn line_said(files: &[String]) -> String {
    if files.is_empty() { "Reads every PR".to_string() } else { format!("When the PR changes {}", files_said(files)) }
}

impl JudgeRule {
    /// The rows, in the order drawn: each judge type the project sees.
    fn shown(&self) -> Vec<Shown> {
        let Some(Ok(judges)) = &self.judges else { return Vec::new() };
        let held = self.rules.as_ref().and_then(|read| read.as_ref().ok()).map(Vec::as_slice).unwrap_or_default();
        judges
            .iter()
            .map(|judge| {
                let rule = held.iter().find(|rule| rule.id == rule_id(&judge.id));
                Shown { id: judge.id.clone(), name: judge.name.clone(), source: judge.source, on: rule.is_some(), files: rule.map(files_of).unwrap_or_default() }
            })
            .collect()
    }
}

impl SettingsOverlay {
    /// Read the project picked's judge types and rules, unless they are read for it already.
    pub(super) fn read_judge_rule(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((id, _)) = self.scope.project.clone() else { return };
        if self.judge_rule.project.as_ref() == Some(&id) && !matches!(self.judge_rule.judges, Some(Err(_))) {
            return;
        }
        let Some(project) = self.scope.projects.as_ref().and_then(|all| all.projects.iter().find(|one| one.id == id)) else { return };
        let mut manifests: Vec<String> = Vec::new();
        for member in &project.members {
            let manifest = member.manifest_id.as_str().to_string();
            if !manifests.contains(&manifest) {
                manifests.push(manifest);
            }
        }
        self.judge_rule.project = Some(id.clone());
        self.judge_rule.judges = None;
        self.judge_rule.rules = None;
        let reads: Vec<_> = manifests.iter().map(|manifest| self.wire.judge_types(manifest, Some(&id), cx)).collect();
        let rule_read = manifests.first().map(|manifest| self.wire.lifecycle_rules(manifest, cx));
        self.judge_rule.read = Some(cx.spawn_in(window, async move |this, cx| {
            let mut judges: Vec<JudgeType> = Vec::new();
            let mut refused: Option<String> = None;
            let mut read_any = reads.is_empty();
            for read in reads {
                match read.await {
                    Ok(found) => {
                        read_any = true;
                        for judge in found {
                            if !judges.iter().any(|one| one.id == judge.id) {
                                judges.push(judge);
                            }
                        }
                    }
                    Err(why) => refused = refused.or(Some(why.said)),
                }
            }
            let rule = match rule_read {
                Some(read) => Some(read.await),
                None => None,
            };
            let _ = this.update_in(cx, |this, _, cx| {
                // An answer for a project no longer picked is let go.
                if this.judge_rule.project.as_ref() != Some(&id) {
                    return;
                }
                this.judge_rule.judges = Some(match refused {
                    Some(why) if !read_any => Err(why),
                    _ => Ok(judges),
                });
                this.judge_rule.rules = Some(match rule {
                    Some(Ok(read)) => Ok(read
                        .rules
                        .into_iter()
                        .filter(|one| one.kept.overridden_by.is_none() && one.rule.scope == (PieceScope::Within { id: id.clone() }) && one.rule.id.starts_with("judge_"))
                        .map(|one| one.rule)
                        .collect()),
                    Some(Err(why)) => Err(why.said),
                    None => Ok(Vec::new()),
                });
                this.make_judge_rule_stops(cx);
                cx.notify();
            });
        }));
    }

    /// A key for each switch past the first, and for each Edit, made when it is first listed.
    pub(super) fn make_judge_rule_stops(&mut self, cx: &mut Context<Self>) {
        for one in self.judge_rule.shown() {
            self.judge_rule.stops.entry(one.id.clone()).or_insert_with(|| cx.focus_handle().tab_stop(true));
            self.judge_rule.edits.entry(one.id).or_insert_with(|| cx.focus_handle().tab_stop(true));
        }
    }

    /// The key of the switch at `n` among those drawn: the first takes the grid cell's.
    fn judge_switch_stop(&self, n: usize, id: &str) -> Option<FocusHandle> {
        if n == 0 {
            self.scope.cells.get(&(Key::RunJudges, Column::Own)).cloned()
        } else {
            self.judge_rule.stops.get(id).cloned()
        }
    }

    /// Every stop in the order Tab reaches them: a switch, then its Edit where the judge has a rule.
    pub(super) fn judge_rule_stops(&self, _cx: &gpui::App) -> Vec<FocusHandle> {
        self.judge_rule_keys().into_iter().map(|(handle, _)| handle).collect()
    }

    /// The stops in the order drawn, each with the judge and whether it is the judge's Edit.
    fn judge_rule_keys(&self) -> Vec<(FocusHandle, (String, bool))> {
        let mut out = Vec::new();
        for (n, one) in self.judge_rule.shown().iter().enumerate() {
            out.extend(self.judge_switch_stop(n, &one.id).map(|handle| (handle, (one.id.clone(), false))));
            if one.on {
                out.extend(self.judge_rule.edits.get(&one.id).map(|handle| (handle.clone(), (one.id.clone(), true))));
            }
        }
        out
    }

    /// Switch one judge and keep its rule at once: switched on, a rule of its own is made; switched off, it goes.
    pub fn toggle_judge_rule(&mut self, judge: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some((project, _)) = self.scope.project.clone() else { return };
        if self.judge_rule.saving || !self.live {
            return;
        }
        let Some(Ok(held)) = self.judge_rule.rules.clone() else { return };
        let Some(Ok(judges)) = &self.judge_rule.judges else { return };
        let Some(name) = judges.iter().find(|one| one.id == judge).map(|one| one.name.clone()) else { return };
        let id = rule_id(judge);
        let current = held.iter().find(|rule| rule.id == id).cloned();
        self.judge_rule.refused = None;
        self.judge_rule.saving = true;
        let task = match &current {
            None => {
                let rule = made_rule(judge, &name, &project);
                let save = self.wire.save_lifecycle_piece(ipc::SaveLifecyclePiece { piece: ipc::LifecyclePiece::Rule { rule: rule.clone() }, overwrite: false }, cx);
                (cx.spawn_in(window, async move |_, _| save.await.map(|_| ())), Some(rule))
            }
            Some(rule) => {
                let gone = self.wire.delete_lifecycle_piece(ipc::DeleteLifecyclePiece { kind: ipc::LifecyclePieceKind::Rule, id: id.clone(), scope: rule.scope.clone() }, cx);
                (cx.spawn_in(window, async move |_, _| gone.await.map(|_| ())), None)
            }
        };
        let (task, made) = task;
        self.judge_rule.save = Some(cx.spawn_in(window, async move |this, cx| {
            let done = task.await;
            let _ = this.update_in(cx, |this, _, cx| {
                this.judge_rule.saving = false;
                match done {
                    Ok(()) => {
                        if let Some(Ok(rules)) = this.judge_rule.rules.as_mut() {
                            rules.retain(|rule| rule.id != id);
                            rules.extend(made);
                        }
                    }
                    Err(why) => this.judge_rule.refused = Some(why.said),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// Edit on a judge: its rule, open in Settings › Lifecycles, where its files picker is and the rules of every Job of
    /// the project are drawn.
    pub fn open_judge_rule(&mut self, judge: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.open_rule_in_lifecycles(&rule_id(judge), window, cx);
    }

    /// Space and Enter switch the judge that has the keys, or open its rule from its Edit; ↑ and ↓ move among the
    /// stops, and past either end to the row beside. False where none of them has the keys.
    pub(super) fn judge_rule_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let stops = self.judge_rule_keys();
        let Some(at) = stops.iter().position(|(handle, _)| handle.is_focused(window)) else { return false };
        match key {
            "enter" | "space" => match stops[at].1.clone() {
                (id, false) => self.toggle_judge_rule(&id, window, cx),
                (id, true) => self.open_judge_rule(&id, window, cx),
            },
            "up" | "down" => {
                let to = if key == "up" { at.checked_sub(1) } else { Some(at + 1).filter(|to| *to < stops.len()) };
                let handle = match to {
                    Some(to) => Some(stops[to].0.clone()),
                    // Up from the first stop is the last of the review tools above; down from the last is the row below.
                    None if key == "up" => self.review_rule_stops(cx).last().cloned().or_else(|| super::project::moved(&self.grid_of(cx), (Key::RunJudges, Column::Own), key).and_then(|cell| self.scope.cells.get(&cell).cloned())),
                    None => super::project::moved(&self.grid_of(cx), (Key::RunJudges, Column::Own), key).and_then(|cell| self.scope.cells.get(&cell).cloned()),
                };
                if let Some(handle) = handle {
                    window.focus(&handle, cx);
                    crate::ui_sounds::moved();
                    cx.notify();
                }
            }
            _ => return false,
        }
        true
    }

    /// The place the project is kept, as a phrase: `on this Mac`.
    fn judge_place_said(&self) -> Option<String> {
        let (id, _) = self.scope.project.as_ref()?;
        let project = self.scope.projects.as_ref()?.projects.iter().find(|one| one.id == *id)?;
        Some(crate::titlebar::place_of(&project.place).phrase())
    }
}

/// The card's block: the header as Review checks draws it, with where the rules are kept under the title, then a row
/// for each judge. Bones stand in while the judges are read, and Fleet's own sentence where they could not be.
pub fn block(this: &SettingsOverlay, look: &Look, window: &Window, cx: &Context<SettingsOverlay>) -> AnyElement {
    let title = Key::RunJudges.title();
    let column = look.length(token::SPACE_12) * 2.5;
    let heading = |said: &'static str, strong: bool| {
        div()
            .text_size(look.length(token::TEXT_SM))
            .line_height(look.length(token::LEADING_SM))
            .font_weight(FontWeight(look.number(if strong { token::WEIGHT_HEADING } else { token::WEIGHT_MEDIUM })))
            .text_color(look.color(if strong { token::FG_DEFAULT } else { token::FG_MUTED }))
            .child(said)
    };
    let header = div().flex().items_center().gap(look.length(token::SPACE_3)).child(div().flex_1().min_w_0().child(heading(title, true))).child(div().flex_none().w(column).flex().justify_end().child(heading("On", false)));
    let tall = look.length(token::H_CONTROL_LG);
    let body: Vec<AnyElement> = match (&this.judge_rule.judges, &this.judge_rule.rules) {
        (Some(Err(why)), _) => vec![refusal(look, format!("The judges could not be read. {why}")).into_any_element()],
        (_, Some(Err(why))) => vec![refusal(look, format!("The rules could not be read. {why}")).into_any_element()],
        (Some(Ok(judges)), Some(Ok(_))) if judges.is_empty() => vec![small(look, "This project sees no judge types", look.color(token::FG_SUBTLE)).into_any_element()],
        (Some(Ok(_)), Some(Ok(_))) => this.judge_rule.shown().into_iter().enumerate().map(|(n, one)| row(this, n, one, column, look, window, cx)).collect(),
        _ => (0..3).map(|n| div().id(SharedString::from(format!("judge-rule-reading-{n}"))).flex().items_center().justify_between().h(tall).child(bone(look, look.length(token::SPACE_12) * 3., look.length(token::TEXT_SM))).child(bone(look, look.length(token::SPACE_12), look.length(token::H_BADGE))).into_any_element()).collect(),
    };
    let reading = this.judge_rule.judges.is_none() || this.judge_rule.rules.is_none();
    let kept = this.judge_place_said().filter(|_| !reading).map(|place| small(look, format!("Kept with the project, {place}"), look.color(token::FG_SUBTLE)));
    let refused = this.judge_rule.refused.clone().map(|said| labelled(refusal(look, said.clone()).id("judge-rule-refused"), Role::Alert, said));
    let list = div().id("judge-rule-list").flex().flex_col().children(body);
    labelled(
        div()
            .id("judge-rule")
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_3))
            .px(look.length(token::SPACE_6))
            .py(look.length(token::SPACE_4))
            .child(div().flex().flex_col().gap(look.length(token::SPACE_2)).child(header).child(small(look, Key::RunJudges.description(), look.color(token::FG_SUBTLE))).children(kept))
            .children(refused)
            .child(labelled(list, Role::List, title)),
        Role::Group,
        title,
    )
    .into_any_element()
}

/// A judge's line of words: `Reads every PR`, or `When the PR changes ` and its files in mono. Quieter where it is off.
fn line(look: &Look, one: &Shown) -> AnyElement {
    let quiet = look.color(if one.on { token::FG_MUTED } else { token::FG_SUBTLE });
    let element = div()
        .id(SharedString::from(format!("judge-rule-line-{}", one.id)))
        .flex()
        .items_center()
        .gap_x(look.length(token::SPACE_1))
        .min_w_0()
        .text_size(look.length(token::TEXT_XS))
        .line_height(look.length(token::LEADING_XS))
        .text_color(quiet)
        .map(|element| match one.files.is_empty() {
            true => element.child("Reads every PR"),
            false => element.child(div().flex_none().child("When the PR changes")).child(div().min_w_0().truncate().font_family(mono(look)).child(SharedString::from(files_said(&one.files)))),
        });
    labelled(element, Role::Label, line_said(&one.files)).into_any_element()
}

/// One judge: its name over where it came from and its line of words, then Edit and its switch in the fixed columns.
fn row(this: &SettingsOverlay, n: usize, one: Shown, column: gpui::Pixels, look: &Look, window: &Window, cx: &Context<SettingsOverlay>) -> AnyElement {
    let off = !this.live || this.judge_rule.saving;
    let id = one.id.clone();
    let edit: AnyElement = match (one.on, this.judge_rule.edits.get(&one.id)) {
        (true, Some(handle)) => {
            let opens = one.id.clone();
            let pressed = handle.clone();
            let press = ghost(look, SharedString::from(format!("judge-rule-edit-{}", one.id)), "Edit", false)
                .track_focus(handle)
                .tooltip(tip("Its files, in Lifecycles"))
                .on_click(cx.listener(move |this, _, window, cx| {
                    window.focus(&pressed, cx);
                    this.open_judge_rule(&opens, window, cx);
                }));
            labelled(ringed(look, press, handle, window), Role::Button, format!("Edit {}", one.name)).into_any_element()
        }
        _ => div().into_any_element(),
    };
    let switch: AnyElement = match this.judge_switch_stop(n, &one.id) {
        Some(handle) => {
            let pressed = handle.clone();
            let control = div()
                .id(SharedString::from(format!("judge-rule-switch-{}", one.id)))
                .track_focus(&handle)
                .rounded(look.length(token::RADIUS_MD))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(gpui::transparent_black())
                .aria_toggled(if one.on { Toggled::True } else { Toggled::False })
                .child(switch_track(look, one.on, off))
                .when(!off, |control| {
                    control.cursor_pointer().on_click(cx.listener(move |this, _, window, cx| {
                        window.focus(&pressed, cx);
                        this.toggle_judge_rule(&id, window, cx);
                    }))
                });
            labelled(ringed(look, control, &handle, window), Role::Switch, format!("{}, on", one.name)).into_any_element()
        }
        None => div().into_any_element(),
    };
    div()
        .id(SharedString::from(format!("judge-rule-row-{}", one.id)))
        .flex()
        .items_start()
        .gap(look.length(token::SPACE_3))
        .min_h(look.length(token::H_CONTROL_LG))
        .py(look.length(token::SPACE_3))
        .when(n > 0, |row| row.border_t(look.length(token::BORDER_WIDTH)).border_color(look.color(token::BORDER_SUBTLE)))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_1) / 2.)
                .child(div().text_size(look.length(token::TEXT_SM)).line_height(look.length(token::LEADING_SM)).font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM))).text_color(look.color(if one.on { token::FG_DEFAULT } else { token::FG_MUTED })).child(SharedString::from(one.name.clone())))
                .child(div().flex().child(small(look, source_said(one.source), look.color(token::FG_SUBTLE))))
                .child(line(look, &one)),
        )
        .child(div().flex_none().w(look.length(token::SPACE_12)).flex().justify_end().child(edit))
        .child(div().flex_none().w(column).flex().justify_end().child(switch))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use ipc::RuleCondition;

    use super::*;

    fn with_files(files: &[&str]) -> LifecycleRule {
        let mut rule = made_rule("system-design", "System design", "work-api");
        rule.conditions.push(RuleCondition::ChangesFiles { files: files.iter().map(|one| one.to_string()).collect() });
        rule
    }

    #[test]
    fn a_switch_on_makes_a_rule_of_the_judge_s_own_that_runs_it_when_a_pull_request_is_opened() {
        let rule = made_rule("api-review", "API review", "work-api");
        assert_eq!((rule.id.as_str(), rule.name.as_str()), ("judge_api_review", "API review on my PRs"));
        assert_eq!(rule.scope, PieceScope::Within { id: "work-api".into() });
        assert_eq!(rule.when, RuleWhen::Job { event: "pull_request_opened".into() });
        assert!(rule.conditions.is_empty());
        assert_eq!(rule.does.len(), 1);
        assert_eq!(rule.does[0].what, RuleAct::RunJudges { judges: vec!["api-review".into()] });
        assert_eq!(rule.does[0].kind, "run_judges");
    }

    #[test]
    fn a_judge_s_line_reads_every_pr_or_says_the_files_its_rule_waits_for() {
        assert_eq!(line_said(&files_of(&made_rule("code", "Code", "work-api"))), "Reads every PR");
        assert_eq!(line_said(&files_of(&with_files(&["db/migrations/", "!db/migrations/README.md"]))), "When the PR changes db/migrations/, except db/migrations/README.md");
        assert_eq!(line_said(&files_of(&with_files(&[]))), "Reads every PR");
    }
}
