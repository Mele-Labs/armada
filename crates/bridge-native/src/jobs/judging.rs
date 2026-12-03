//! The Judge on the Jobs list: one act on a row that asks for a reading of the Job, and the row's mark of it, which is the
//! moving mark while it reads, a dot where notes wait and a check where it found nothing. A press on the dot or the check
//! opens the Job with its Judge tab in front.

use gpui::{div, prelude::*, svg, Animation, AnimationExt, AnyElement, Context, Role, SharedString, Window};
use ipc::{JudgeKind, JudgeState};

use super::JobsList;
use crate::assets::icon_path;
use crate::labels::labelled;
use crate::look::{token, Look};

/// What a row says of the last reading of its Job.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mark {
    Reading,
    /// Done, notes not yet opened, some still waiting.
    Notes,
    Clean,
}

impl Mark {
    /// What the row's mark says, naming the judge type that read where one did.
    pub(crate) fn said(self, judged_as: Option<&str>) -> String {
        match (self, judged_as) {
            (Mark::Reading, _) => "Judge reading".to_string(),
            (Mark::Notes, Some(name)) => format!("Judged as {name}: notes waiting"),
            (Mark::Notes, None) => "Notes waiting".to_string(),
            (Mark::Clean, Some(name)) => format!("Judged as {name}: nothing missed"),
            (Mark::Clean, None) => "Nothing missed".to_string(),
        }
    }
}

/// Each judge's reading of the whole Job, one a judge type, in the order of the judges' names.
fn job_readings(job: &ipc::SessionRecord) -> Vec<&ipc::JudgeReading> {
    crate::judge_types::one_each(job.judge_readings.iter().filter(|one| one.artifact.kind == JudgeKind::Job && one.artifact.id == job.id.as_str()).collect())
}

/// The mark the judges' readings of a Job leave on its row in one column, and its words, which name each judge: notes
/// waiting where any judge left some, else reading, else clean where every judge found nothing.
pub(super) fn mark_of(job: &ipc::SessionRecord) -> Option<(Mark, String)> {
    let readings = job_readings(job);
    let marks: Vec<Option<Mark>> = readings.iter().map(|one| mark_of_reading(one)).collect();
    let mark = mark_of_all(&marks)?;
    let said = match readings.as_slice() {
        [one] => mark.said(Some(crate::judge_types::name_of(one).as_str())),
        all => all.iter().zip(&marks).map(|(one, mark)| reading_said(one, *mark)).collect::<Vec<_>>().join(". "),
    };
    Some((mark, said))
}

/// One mark for several judges' marks: notes waiting where any has them, else reading, else clean where all are clean.
pub(crate) fn mark_of_all(marks: &[Option<Mark>]) -> Option<Mark> {
    [Mark::Notes, Mark::Reading]
        .into_iter()
        .find(|mark| marks.contains(&Some(*mark)))
        .or_else(|| (!marks.is_empty() && marks.iter().all(|one| *one == Some(Mark::Clean))).then_some(Mark::Clean))
}

/// Where one judge's reading stands, naming the judge.
fn reading_said(reading: &ipc::JudgeReading, mark: Option<Mark>) -> String {
    let name = crate::judge_types::name_of(reading);
    match mark {
        Some(Mark::Reading) => format!("Judge reading as {name}"),
        Some(mark) => mark.said(Some(name.as_str())),
        None if reading.state == JudgeState::Failed => format!("{name}: {}", reading.failed.as_deref().unwrap_or("The Judge could not read it")),
        None => format!("Judged as {name}"),
    }
}

/// The mark a reading leaves, whatever it read: going, with notes waiting, or clean.
pub(crate) fn mark_of_reading(reading: &ipc::JudgeReading) -> Option<Mark> {
    match reading.state {
        JudgeState::Reading => Some(Mark::Reading),
        JudgeState::Failed => None,
        JudgeState::Done if reading.notes.is_empty() => Some(Mark::Clean),
        JudgeState::Done if !reading.read && reading.notes.iter().any(|note| note.settled.is_none()) => Some(Mark::Notes),
        JudgeState::Done => None,
    }
}

/// The mark drawn: a moving ring while it reads, a dot where notes wait, a check where it found nothing.
pub(crate) fn mark_face(mark: Mark, id: &str, look: &Look) -> AnyElement {
    let size = look.length(token::SPACE_3);
    let glyph = |name: &'static str, ink: crate::look::Token| svg().path(icon_path(name)).flex_none().size(size).text_color(look.color(ink));
    match mark {
        Mark::Reading => glyph("circle-dot", token::STEP_RUNNING)
            .with_animation(
                SharedString::from(format!("judging-{id}")),
                Animation::new(look.duration(token::DURATION_PULSE)).repeat().with_easing(gpui::pulsating_between(0.4, 1.)),
                |mark, delta| mark.opacity(delta),
            )
            .into_any_element(),
        Mark::Notes => div().flex_none().size(look.length(token::SPACE_2)).rounded_full().bg(look.color(token::STATUS_AWAITING_REVIEW)).into_any_element(),
        Mark::Clean => glyph("circle-check", token::STEP_ADVANCED).into_any_element(),
    }
}

impl JobsList {
    /// The mark at the row's end where its Job has a reading to show. A reading going is only a mark; a dot or a check is
    /// a press that opens the Job at its Judge tab.
    pub(super) fn judge_mark(&self, id: &SharedString, title: &str, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let (mark, words) = mark_of(self.record(id)?)?;
        let said = format!("{words}, {title}");
        let shell = div().id(SharedString::from(format!("judge-mark-{id}"))).flex_none().flex().items_center().justify_center().size(look.length(token::H_CONTROL_SM)).rounded(look.length(token::RADIUS_SM));
        let tooltip = {
            let said = SharedString::from(words);
            move |window: &mut gpui::Window, cx: &mut gpui::App| gpui_component::tooltip::Tooltip::new(said.clone()).build(window, cx)
        };
        let shell = match mark {
            Mark::Reading => shell.child(mark_face(mark, id, look)),
            Mark::Notes | Mark::Clean => {
                let job = id.clone();
                shell
                    .cursor_pointer()
                    .hover(|style| style.bg(look.color(token::BG_HOVER)))
                    .child(mark_face(mark, id, look))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        crate::job_view::ask_judge_tab(&job, window, cx);
                        this.open_job(&job, cx);
                    }))
            }
        };
        Some(labelled(shell.tooltip(tooltip), if mark == Mark::Reading { Role::Status } else { Role::Button }, said).into_any_element())
    }

    /// Judge on a row: the Job opens with the list of what it holds, and the one chosen gets the box of judge types. The
    /// row's mark follows Fleet's reading.
    pub(super) fn judge_job(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.record(id).is_none() {
            return;
        }
        crate::job_view::ask_judge_choice(id, window, cx);
        self.open_job(id, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reading(state: &str, read: bool, notes: &str) -> ipc::JudgeReading {
        let wire = format!(
            r#"{{"id":"r1","artifact":{{"kind":"pull_request","id":"2231","title":"Pull 2231"}},"prompt":"","state":"{state}","asked_at":"2026-11-09T10:00:00Z","read":{read},"notes":[{notes}]}}"#
        );
        ipc::decode::<ipc::JudgeReading>("a reading", wire.as_bytes()).expect("a reading")
    }

    const WAITING: &str = r#"{"id":"n1","claim":"No rollback"}"#;
    const SETTLED: &str = r#"{"id":"n2","claim":"Slow","settled":{"how":"dismissed","at":"2026-11-09T11:00:00Z"}}"#;

    #[test]
    fn a_reading_leaves_the_mark_of_where_it_stands() {
        assert_eq!(mark_of_reading(&reading("reading", false, "")), Some(Mark::Reading), "going");
        assert_eq!(mark_of_reading(&reading("done", false, WAITING)), Some(Mark::Notes), "done, unread, a note waiting");
        assert_eq!(mark_of_reading(&reading("done", false, &format!("{SETTLED},{WAITING}"))), Some(Mark::Notes), "one note waiting is enough");
        assert_eq!(mark_of_reading(&reading("done", false, "")), Some(Mark::Clean), "done, nothing found");
        assert_eq!(mark_of_reading(&reading("failed", false, "")), None, "a failed reading is never a result");
    }

    #[test]
    fn notes_already_read_or_all_settled_leave_no_mark() {
        assert_eq!(mark_of_reading(&reading("done", true, WAITING)), None, "opened");
        assert_eq!(mark_of_reading(&reading("done", false, SETTLED)), None, "nothing waiting");
    }

    #[test]
    fn several_judges_leave_one_mark_that_waits_on_notes_before_it_says_clean() {
        assert_eq!(mark_of_all(&[Some(Mark::Clean), Some(Mark::Notes)]), Some(Mark::Notes), "one judge's notes waiting is the mark");
        assert_eq!(mark_of_all(&[Some(Mark::Reading), Some(Mark::Notes)]), Some(Mark::Notes), "notes waiting before a judge still reading");
        assert_eq!(mark_of_all(&[Some(Mark::Clean), Some(Mark::Reading)]), Some(Mark::Reading));
        assert_eq!(mark_of_all(&[Some(Mark::Clean), Some(Mark::Clean)]), Some(Mark::Clean), "a check only where every judge found nothing");
        assert_eq!(mark_of_all(&[Some(Mark::Clean), None]), None, "a judge whose notes were read leaves no check");
        assert_eq!(mark_of_all(&[]), None);
    }

    #[test]
    fn a_job_two_judges_read_names_each_judge_on_its_one_mark() {
        let jobs = crate::mock::jobs_of("jobs-two-judges").expect("the fixture decodes");
        let of = |id: &str| mark_of(jobs.iter().find(|one| one.id.as_str() == id).expect("the Job"));
        assert_eq!(of("mock-03"), Some((Mark::Notes, "Judged as Adversarial: notes waiting. Judged as Code: nothing missed".to_string())));
        assert_eq!(of("mock-04"), Some((Mark::Clean, "Judged as Adversarial: nothing missed. Judged as Code: nothing missed".to_string())));
        assert_eq!(of("mock-02"), Some((Mark::Reading, "Judge reading".to_string())), "one judge keeps the words it had");
    }

    /// A window that draws the list as the app does: its root clears the labels before each frame.
    struct Hosted(gpui::Entity<JobsList>);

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

    #[gpui::test]
    fn a_row_two_judges_read_draws_one_mark_whose_name_says_each_judge(cx: &mut gpui::TestAppContext) {
        cx.update(crate::init_app);
        let jobs = crate::mock::jobs_of("jobs-two-judges").expect("the fixture decodes");
        let list = cx.new(|cx| JobsList::mock(&jobs, cx));
        let (_, cx) = cx.add_window_view(|_, _| Hosted(list.clone()));
        let title = "Move Bridge's thread rows into Fleet";
        assert!(named(cx, Role::Button, &format!("Judged as Adversarial: notes waiting. Judged as Code: nothing missed, {title}")), "one mark, notes waiting, naming both judges");
        assert!(!named(cx, Role::Button, &format!("Judged as Adversarial: notes waiting, {title}")), "and no mark of one judge alone");
        assert!(!named(cx, Role::Button, &format!("Judged as Code: nothing missed, {title}")));
    }
}
