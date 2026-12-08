//! While he types in a box of the Job's page, nothing Fleet sends moves him out of it (his note of 3 Dec: "if I am typing
//! somewhere, the app shouldn't yeet me out of that interface"). A box with the keys and words in it is one signal, read as the
//! view draws: the Needs you card keeps its front, the thread keeps its place, the panel stays down and the artifact he types on
//! keeps the revision he is reading. What arrived meanwhile applies once he sends, empties the box or leaves it.

use gpui::{Context, FocusHandle, Focusable, SharedString, Window};
use ipc::JobArtifact;

use super::JobView;

/// What the box is keyed by when it is the message box answering an ask.
const COMPOSER: &str = "composer";

/// The box he is typing in.
#[derive(Debug, Default)]
pub(super) struct Typing {
    pub job: SharedString,
    /// The box, by its key among the page's card boxes (`"{card}:{mode}"`) or takes notes (`part_key`), or `COMPOSER`.
    pub key: String,
    /// The box stands on the Needs you card, not in the thread.
    pub on_card: bool,
    /// The thread was following its end when a change arrived, and was held where he is.
    pub paused: bool,
    /// The newest list of the Job's artifacts, held back while he types on one of them.
    pub rows: Option<Vec<JobArtifact>>,
}

impl JobView {
    /// The box on the shown Job's page that has the keys and words in it.
    fn typing_box(&self, window: &Window, cx: &gpui::App) -> Option<String> {
        let job = self.shown.as_ref()?;
        let page = self.pages.get(job)?;
        let busy = |focus: FocusHandle, words: &str| focus.contains_focused(window, cx) && !words.trim().is_empty();
        if let Some((key, _)) = page.cards.boxes.iter().find(|(_, area)| {
            let area = area.read(cx);
            busy(area.focus_handle(cx), area.value().as_ref())
        }) {
            return Some(key.clone());
        }
        if let Some(key) = page.cards.parts.typed_note(window, cx) {
            return Some(key);
        }
        // The message box counts only while it answers an ask: a message of his own moves nothing.
        let answering = self.dock_of(job).is_some_and(|dock| dock.answering.is_some());
        let input = self.composer.input.read(cx);
        (answering && busy(input.focus_handle(cx), input.value().as_ref())).then(|| COMPOSER.to_string())
    }

    /// Read where he is typing, once a frame before anything draws. The first word holds the Needs you card's front; the box
    /// left, emptied or sent lets everything held apply.
    pub(super) fn tend_typing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let now = self.typing_box(window, cx);
        match (now, self.typing.is_some()) {
            (Some(key), false) => {
                let Some(job) = self.shown.clone() else { return };
                let on_card = key == COMPOSER || self.dock_focus.contains_focused(window, cx);
                if on_card {
                    self.hold_front(cx);
                }
                self.typing = Some(Typing { job, key, on_card, ..Typing::default() });
            }
            (Some(key), true) => {
                if let Some(typing) = self.typing.as_mut() {
                    typing.key = key;
                }
            }
            (None, true) => {
                let Some(was) = self.typing.take() else { return };
                let me = cx.entity().downgrade();
                cx.defer(move |cx| {
                    let _ = me.update(cx, |this, cx| this.typing_over(was, cx));
                });
            }
            (None, false) => {}
        }
    }

    /// He is typing in a box of Job `job`'s page.
    pub(super) fn typing_in(&self, job: &str) -> bool {
        self.typing.as_ref().is_some_and(|typing| typing.job.as_ref() == job)
    }

    /// He is typing in a box of the thread's, not the Needs you card's: the thread stays where he is.
    pub(super) fn typing_in_thread(&self, job: &str) -> bool {
        self.typing.as_ref().is_some_and(|typing| typing.job.as_ref() == job && !typing.on_card)
    }

    /// The artifact of parts whose box he is typing in, in Job `job`.
    pub(super) fn typing_artifact(&self, job: &str) -> Option<&str> {
        let typing = self.typing.as_ref().filter(|typing| typing.job.as_ref() == job)?;
        super::parts_card::split_key(&typing.key).map(|(artifact, _)| artifact)
    }

    /// He stopped typing: what arrived meanwhile applies now.
    fn typing_over(&mut self, was: Typing, cx: &mut Context<Self>) {
        let job = was.job;
        if let Some(rows) = was.rows {
            self.land_artifacts(&job, rows);
            self.parts_arrived(&job, cx);
        }
        if was.paused {
            if let Some(page) = self.pages.get(&job) {
                page.list.set_follow_mode(gpui::FollowMode::Tail);
            }
        }
        self.arrive(&job, false, cx);
        cx.notify();
    }

    /// The Job's artifacts as Fleet listed them, but the one he is typing on stays as he is reading it, the newest list held
    /// until he stops.
    pub(super) fn land_artifacts(&mut self, job: &str, mut rows: Vec<JobArtifact>) {
        if let Some(artifact) = self.typing_artifact(job).map(str::to_string) {
            let old = self.artifacts_read(job).and_then(|rows| rows.iter().find(|one| one.id == artifact)).cloned();
            if let Some(old) = old {
                let fresh = rows.clone();
                match rows.iter_mut().find(|one| one.id == artifact) {
                    Some(one) => *one = old,
                    None => rows.push(old),
                }
                if let Some(typing) = self.typing.as_mut() {
                    typing.rows = Some(fresh);
                }
            }
        }
        self.put_artifact_rows(job, rows);
    }

    /// The Job's artifacts as Fleet last listed them, including a list held while he types.
    pub(super) fn artifacts_listed(&self, job: &str) -> Option<Vec<JobArtifact>> {
        if let Some(rows) = self.typing.as_ref().filter(|typing| typing.job.as_ref() == job).and_then(|typing| typing.rows.clone()) {
            return Some(rows);
        }
        self.artifacts_read(job).cloned()
    }

    /// The thread follows its end, and a change arrives while he types in it: it stays where he is until he stops.
    pub(super) fn hold_thread(&mut self, job: &str) {
        if !self.typing_in_thread(job) {
            return;
        }
        let following = self.pages.get(job).is_some_and(|page| page.list.is_following_tail());
        if following {
            if let Some(page) = self.pages.get(job) {
                page.list.pause_following_tail();
            }
            if let Some(typing) = self.typing.as_mut() {
                typing.paused = true;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use gpui::{px, Modifiers, Role};

    use super::super::parts_fold::{drawn, folds_job, redraw};
    use super::super::JobView;
    use crate::mock_parts::JOB;

    const ARTIFACT: &str = "sketch:Rollout order";
    /// The vote, put second by the Job, with no other ask placed: it is in front of the Needs you card.
    const VOTE: &str = r#"{"id":"agent-rollout","text":"Pick the rollout order","since":"2026-11-14T10:05:00Z","source":"agent","artifact":"sketch:Rollout order","order":2,"why":"The rollout waits on your pick"}"#;
    const CARD: &str = "Takes: Pick the rollout order";
    const WORDS: &str = "Ship the API first";
    const PORT: &str = "Which port does the dev server take?";

    fn item(wire: &str) -> ipc::WaitingItem {
        ipc::decode::<ipc::WaitingItem>("item", wire.as_bytes()).expect("the item decodes")
    }

    /// A question the Job asks, at Fleet's place `order` (0 is none, so last).
    fn question(order: u32) -> ipc::WaitingItem {
        item(&format!(
            r#"{{"id":"agent-port","text":"{PORT}","since":"2026-11-14T10:09:00Z","source":"agent","act":{{"kind":"answer","target":"agent-port"}},"options":[{{"label":"3000"}},{{"label":"8080"}}],"order":{order}}}"#
        ))
    }

    /// The bounds of the first `role` whose name starts `name`, inside `inside` where given.
    fn bounds_of(cx: &mut gpui::VisualTestContext, role: Role, name: &str, inside: Option<gpui::Bounds<gpui::Pixels>>) -> gpui::Bounds<gpui::Pixels> {
        cx.update(|window, cx| {
            cx.global::<crate::labels::LabelBook>()
                .drawn(window.window_handle().window_id())
                .iter()
                .filter(|one| one.role == role && one.name.starts_with(name))
                .map(|one| one.bounds)
                .find(|one| inside.is_none_or(|card| card.contains(&one.center())))
        })
        .unwrap_or_else(|| panic!("{name} was not drawn"))
    }

    /// The note he is typing in, and its words, where it has the keys.
    fn typed(view: &gpui::Entity<JobView>, cx: &mut gpui::VisualTestContext) -> Option<String> {
        cx.update(|window, cx| {
            let view = view.read(cx);
            let page = view.pages.get(JOB)?;
            let key = page.cards.parts.typed_note(window, cx)?;
            page.cards.parts.notes(&key).map(|input| input.read(cx).value().to_string())
        })
    }

    /// The vote in front of the Needs you card, B picked, and his words typed in its note.
    fn typing_on_the_vote(cx: &mut gpui::TestAppContext) -> (gpui::Entity<JobView>, &mut gpui::VisualTestContext) {
        let (view, cx) = folds_job(cx, |jobs| {
            let job = jobs.iter_mut().find(|job| job.id.as_str() == JOB).expect("the Job");
            job.waiting_for.insert(0, item(VOTE));
        });
        let card = bounds_of(cx, Role::Article, CARD, None);
        let take = bounds_of(cx, Role::RadioButton, "Pick B", Some(card));
        cx.simulate_click(take.origin + gpui::point(px(16.), px(16.)), Modifiers::none());
        redraw(cx);
        let card = bounds_of(cx, Role::Article, CARD, None);
        let note = bounds_of(cx, Role::TextInput, "Note on your pick", Some(card));
        cx.simulate_click(note.center(), Modifiers::none());
        redraw(cx);
        cx.simulate_input(WORDS);
        redraw(cx);
        assert_eq!(typed(&view, cx).as_deref(), Some(WORDS), "the note has the keys and his words");
        (view, cx)
    }

    /// Fleet changes the Job's record, as an event would.
    fn fleet_sends(view: &gpui::Entity<JobView>, cx: &mut gpui::VisualTestContext, change: impl FnOnce(&mut ipc::SessionRecord)) {
        view.update(cx, |view, cx| {
            view.list.update(cx, |list, cx| {
                change(list.record_mut(JOB).expect("the Job is listed"));
                cx.notify();
            });
            cx.notify();
        });
        redraw(cx);
    }

    fn send_pick(cx: &mut gpui::VisualTestContext) {
        let card = bounds_of(cx, Role::Article, CARD, None);
        let send = bounds_of(cx, Role::Button, "Send pick", Some(card));
        cx.simulate_click(send.center(), Modifiers::none());
        redraw(cx);
    }

    #[gpui::test]
    fn an_ask_that_sorts_first_waits_behind_the_card_he_is_typing_on(cx: &mut gpui::TestAppContext) {
        let (view, cx) = typing_on_the_vote(cx);
        fleet_sends(&view, cx, |job| job.waiting_for.insert(0, question(1)));
        assert!(drawn(cx, Role::Article, CARD), "the card he is typing on stays in front");
        assert!(!drawn(cx, Role::Article, &format!("Question: {PORT}")), "the new ask waits behind it");
        assert_eq!(typed(&view, cx).as_deref(), Some(WORDS), "the note keeps the keys and his words");
        send_pick(cx);
        // His rule of 4 Dec: once the ask in front is answered the card moves to the next one, wherever Fleet put the new ask.
        assert!(!drawn(cx, Role::Article, CARD), "sent, the card moves on");
        assert!(view.read_with(cx, |view, cx| view.ask_queue(JOB, cx).iter().any(|one| one.item.name == PORT)), "and the new ask waits in the queue");
    }

    #[gpui::test]
    fn a_new_revision_of_the_sketch_he_is_typing_on_waits_until_he_leaves_the_note(cx: &mut gpui::TestAppContext) {
        let (view, cx) = typing_on_the_vote(cx);
        let revisions = |view: &gpui::Entity<JobView>, cx: &mut gpui::VisualTestContext| view.read_with(cx, |view, _| view.artifact_of(JOB, ARTIFACT).map(|one| one.revisions.len()));
        let before = revisions(&view, cx).expect("the vote is listed");
        view.update(cx, |view, cx| {
            view.mock_parts_tuned(
                ARTIFACT,
                |artifact| {
                    let number = artifact.revisions.last().map_or(1, |last| last.number) + 1;
                    let at = ipc::Instant::carried("2026-11-14T10:12:00Z");
                    artifact.revisions.push(ipc::ArtifactRevision { number, at, by: ipc::ArtifactBy::Agent, form: artifact.form });
                },
                cx,
            )
        });
        redraw(cx);
        assert_eq!(revisions(&view, cx), Some(before), "the card keeps the revision he is reading");
        assert!(drawn(cx, Role::Article, CARD), "and stands where it was");
        assert_eq!(typed(&view, cx).as_deref(), Some(WORDS), "the note keeps the keys and his words");
        // He leaves the note for the message box: the revision lands.
        cx.update(|window, cx| view.update(cx, |view, cx| view.composer.input.update(cx, |input, cx| input.focus(window, cx))));
        redraw(cx);
        assert_eq!(revisions(&view, cx), Some(before + 1), "left, the new revision lands");
    }

    #[gpui::test]
    fn an_ask_that_would_open_needs_you_opens_nothing_over_the_note_he_is_typing_in(cx: &mut gpui::TestAppContext) {
        let (view, cx) = typing_on_the_vote(cx);
        fleet_sends(&view, cx, |job| job.waiting_for.push(question(0)));
        assert!(!view.read_with(cx, |view, cx| view.needs_up(JOB, cx)), "Needs you does not open over him");
        assert!(drawn(cx, Role::Article, CARD), "the card he is typing on stays");
        assert_eq!(typed(&view, cx).as_deref(), Some(WORDS), "the note keeps the keys and his words");
        send_pick(cx);
        assert!(drawn(cx, Role::Article, &format!("Question: {PORT}")), "sent, the new ask stands on the card");
    }
}
