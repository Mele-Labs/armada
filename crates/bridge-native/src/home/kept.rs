//! The ideas kept for later, under the home's strip: a row each, newest first, with Start it and Remove. Fleet keeps them
//! (`list_parked_ideas`); Start sends the idea as a dispatch and lets it go once Fleet has it, and the Job it became opens.
//! While Fleet keeps none, nothing is drawn.

use std::collections::HashSet;

use gpui::{div, prelude::*, AnyElement, App, Context, Entity, Role, SharedString, Subscription, Task};
use ipc::{DispatchJob, JobDispatched, ParkedIdea, ParkedIdeas};

use crate::card::press::{chip, press, pressed, Weight};
use crate::fleet::FleetConnection;
use crate::labels::labelled;
use crate::log::Note;
use crate::look::{token, ActiveLook, Look};
use crate::settings::wire::{body, request, Ask, Refused};
use crate::titlebar::parts::{glyph, tip};

enum Source {
    Live(Entity<FleetConnection>),
    /// The walk's and the tests' Fleet: the dispatches the rows sent.
    Mock { sent: Vec<DispatchJob> },
}

pub struct KeptIdeas {
    source: Source,
    /// What Fleet keeps, oldest first as it says it. `None` until read.
    ideas: Option<Vec<ParkedIdea>>,
    /// The ideas whose press is in flight.
    busy: HashSet<String>,
    /// Why a press did not come back done.
    refused: Option<SharedString>,
    /// The port the ideas were last read on.
    read_on: Option<u16>,
    work: Vec<Task<()>>,
    _subs: Vec<Subscription>,
}

impl KeptIdeas {
    /// On Fleet, read once a connection.
    pub fn live(fleet: &Entity<FleetConnection>, cx: &mut Context<Self>) -> Self {
        let watch = cx.observe(fleet, |this, _, cx| this.read(cx));
        let mut this = KeptIdeas { source: Source::Live(fleet.clone()), ideas: None, busy: HashSet::new(), refused: None, read_on: None, work: Vec::new(), _subs: vec![watch] };
        this.read(cx);
        this
    }

    /// On the walk's Fleet, which keeps `ideas`.
    pub fn mock(ideas: Vec<ParkedIdea>) -> Self {
        KeptIdeas { source: Source::Mock { sent: Vec::new() }, ideas: Some(ideas), busy: HashSet::new(), refused: None, read_on: None, work: Vec::new(), _subs: Vec::new() }
    }

    fn port(&self, cx: &App) -> Option<u16> {
        match &self.source {
            Source::Live(fleet) => fleet.read(cx).held().port(),
            Source::Mock { .. } => None,
        }
    }

    /// The ideas Fleet keeps, read once on each port Fleet answers on.
    fn read(&mut self, cx: &mut Context<Self>) {
        let Some(port) = self.port(cx) else { return };
        if self.read_on == Some(port) {
            return;
        }
        self.read_on = Some(port);
        let task: Task<Result<ParkedIdeas, Refused>> = request(port, Ask::Get("/sessions/parked".into()), "ParkedIdeas", cx);
        self.work.push(cx.spawn(async move |this, cx| {
            let read = task.await;
            let _ = this.update(cx, |this, cx| match read {
                Ok(list) => this.set(list.ideas, cx),
                Err(why) => Note::warn("the kept ideas could not be read").field("why", why.said).emit(),
            });
        }));
    }

    /// Read again, as when the home comes to the front: an idea may have been kept since.
    pub fn reread(&mut self, cx: &mut Context<Self>) {
        self.read_on = None;
        self.read(cx);
    }

    fn set(&mut self, ideas: Vec<ParkedIdea>, cx: &mut Context<Self>) {
        self.busy.retain(|id| ideas.iter().any(|idea| &idea.id == id));
        self.ideas = Some(ideas);
        cx.notify();
    }

    /// Newest first, which is not the order Fleet keeps them in.
    pub fn ideas(&self) -> Vec<&ParkedIdea> {
        let mut ideas: Vec<&ParkedIdea> = self.ideas.iter().flatten().collect();
        ideas.sort_by(|a, b| at_of(b).cmp(&at_of(a)));
        ideas
    }

    /// The dispatches the mock's rows sent.
    #[cfg(test)]
    pub fn sent(&self) -> &[DispatchJob] {
        match &self.source {
            Source::Mock { sent } => sent,
            Source::Live(_) => &[],
        }
    }

    fn refuse(&mut self, id: &str, why: String, cx: &mut Context<Self>) {
        self.busy.remove(id);
        self.refused = Some(why.into());
        cx.notify();
    }

    /// Start it: the idea goes as a dispatch, unheld, then is let go, and the Job it became opens.
    pub fn start(&mut self, idea: &ParkedIdea, cx: &mut Context<Self>) {
        if !self.busy.insert(idea.id.clone()) {
            return;
        }
        self.refused = None;
        // An idea started is no longer one to keep: asked for as an idea it would be kept again.
        let mut dispatch = idea.dispatch.clone();
        dispatch.start.held = false;
        if dispatch.kind == Some(ipc::DispatchKind::Idea) {
            dispatch.kind = None;
        }
        let id = idea.id.clone();
        let Some(port) = self.port(cx) else {
            if let Source::Mock { sent } = &mut self.source {
                sent.push(dispatch);
            }
            return self.remove(&id, cx);
        };
        let task: Task<Result<JobDispatched, Refused>> = request(port, Ask::Post("/sessions/dispatch".into(), body(&dispatch)), "JobDispatched", cx);
        self.work.push(cx.spawn(async move |this, cx| {
            let sent = task.await;
            let _ = this.update(cx, |this, cx| match sent {
                Ok(done) => {
                    if let Some(record) = done.session {
                        let job = record.id.as_str().to_string();
                        if let Some(sink) = cx.try_global::<crate::titlebar::AskedSink>().cloned() {
                            (sink.0)(&crate::titlebar::Asked::OpenJob(job), cx);
                        }
                    }
                    this.remove(&id, cx);
                }
                Err(why) => this.refuse(&id, why.said, cx),
            });
        }));
        cx.notify();
    }

    /// Remove: Fleet lets the idea go, and answers with the ideas left.
    pub fn remove(&mut self, id: &str, cx: &mut Context<Self>) {
        self.busy.insert(id.to_string());
        let Some(port) = self.port(cx) else {
            let left = self.ideas.iter().flatten().filter(|idea| idea.id != id).cloned().collect();
            return self.set(left, cx);
        };
        let said = body(&ipc::RemoveParkedIdea { id: id.to_string() });
        let task: Task<Result<ParkedIdeas, Refused>> = request(port, Ask::Post("/sessions/parked/remove".into(), said), "ParkedIdeas", cx);
        let id = id.to_string();
        self.work.push(cx.spawn(async move |this, cx| {
            let removed = task.await;
            let _ = this.update(cx, |this, cx| match removed {
                Ok(list) => this.set(list.ideas, cx),
                Err(why) => this.refuse(&id, why.said, cx),
            });
        }));
        cx.notify();
    }

    fn row(&self, idea: &ParkedIdea, look: &Look, cx: &Context<Self>) -> AnyElement {
        let words = SharedString::from(words_of(idea));
        let repository = idea.dispatch.start.manifest_id.as_str().to_string();
        let kept = match crate::job_parts::words::age(&idea.at, chrono::Local::now()) {
            Some(age) => format!("{repository}, kept {age}"),
            None => repository,
        };
        let busy = self.busy.contains(&idea.id);
        let (to_start, to_remove) = (idea.clone(), idea.id.clone());
        let start = press(format!("kept-start-{}", idea.id), "Start it".into(), Some("play"), None, Weight::Plain, look).tooltip(tip("Start a Job from this idea"));
        let start = if busy { start.opacity(0.5) } else { pressed(start, cx, move |this, _, cx| this.start(&to_start, cx)) };
        let remove = press(format!("kept-remove-{}", idea.id), "Remove".into(), Some("x"), None, Weight::Bare, look).tooltip(tip("Drop this idea"));
        let remove = if busy { remove.opacity(0.5) } else { pressed(remove, cx, move |this, _, cx| this.remove(&to_remove, cx)) };
        labelled(
            div()
                .id(SharedString::from(format!("kept-{}", idea.id)))
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_3))
                .px(look.length(token::SPACE_3))
                .py(look.length(token::SPACE_2))
                .rounded(look.length(token::RADIUS_LG))
                .bg(look.color(token::BG_RAISED))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_SUBTLE))
                .child(glyph("lightbulb", look.length(token::SPACE_4), look.color(token::STATUS_AWAITING_REVIEW)))
                .child(div().flex_1().min_w_0().truncate().text_size(look.length(token::TEXT_SM)).child(words.clone()))
                .child(div().flex_none().text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_MUTED)).child(kept))
                .child(labelled(start, Role::Button, "Start it"))
                .child(labelled(remove, Role::Button, "Remove")),
            Role::ListItem,
            words,
        )
        .into_any_element()
    }
}

impl Render for KeptIdeas {
    fn render(&mut self, _window: &mut gpui::Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = cx.look();
        let ideas = self.ideas();
        if ideas.is_empty() {
            return div().id("kept-ideas").into_any_element();
        }
        let head = chip("Kept for later", look.color(token::STATUS_AWAITING_REVIEW), look.color(token::STATUS_AWAITING_REVIEW_BG), look);
        let rows: Vec<AnyElement> = ideas.iter().map(|idea| self.row(idea, look, cx)).collect();
        let refused = self.refused.clone().map(|why| {
            labelled(
                div()
                    .id("kept-refused")
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_2))
                    .text_size(look.length(token::TEXT_SM))
                    .text_color(look.color(token::STATUS_COMPLETED_FAILED))
                    .child(glyph("circle-alert", look.length(token::SPACE_4), look.color(token::STATUS_COMPLETED_FAILED)))
                    .child(div().flex_1().min_w_0().child(why.clone())),
                Role::Alert,
                why,
            )
        });
        div()
            .id("kept-ideas")
            .flex_none()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_2))
            .px(look.length(token::SPACE_3))
            .pt(look.length(token::SPACE_3))
            .child(head)
            .child(labelled(div().id("kept-list").flex().flex_col().gap(look.length(token::SPACE_2)).children(rows), Role::List, "Kept for later"))
            .children(refused)
            .into_any_element()
    }
}

/// What he sent: the request, else the words of the message that went with it.
fn words_of(idea: &ParkedIdea) -> String {
    idea.dispatch
        .start
        .request
        .clone()
        .or_else(|| {
            idea.dispatch.then.iter().find_map(|then| match then {
                ipc::DispatchThen::Message(message) => Some(message.text.clone()),
                ipc::DispatchThen::Notes(_) => None,
            })
        })
        .unwrap_or_default()
}

fn at_of(idea: &ParkedIdea) -> chrono::DateTime<chrono::Utc> {
    chrono::DateTime::parse_from_rfc3339(&idea.at).map_or(chrono::DateTime::<chrono::Utc>::MIN_UTC, |at| at.to_utc())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn idea(id: &str, at: &str, words: &str) -> ParkedIdea {
        let wire = format!(r#"{{"id":"{id}","at":"{at}","dispatch":{{"manifest_id":"armada","request":"{words}","kind":"idea"}}}}"#);
        ipc::decode("a parked idea", wire.as_bytes()).expect("a parked idea")
    }

    #[test]
    fn ideas_come_newest_first() {
        let list = KeptIdeas::mock(vec![idea("a", "2026-11-11T09:00:00-05:00", "first"), idea("c", "2026-11-11T12:00:00-05:00", "third"), idea("b", "2026-11-11T10:00:00-05:00", "second")]);
        let order: Vec<_> = list.ideas().iter().map(|idea| idea.id.as_str()).collect();
        assert_eq!(order, ["c", "b", "a"]);
    }

    #[test]
    fn an_idea_reads_as_its_request_else_the_message_that_went_with_it() {
        assert_eq!(words_of(&idea("a", "2026-11-11T09:00:00-05:00", "Keep the scrollback")), "Keep the scrollback");
        let wire = r#"{"id":"b","at":"2026-11-11T09:00:00-05:00","dispatch":{"manifest_id":"armada","then":[{"message":{"text":"From the message"}}]}}"#;
        assert_eq!(words_of(&ipc::decode("a parked idea", wire.as_bytes()).expect("a parked idea")), "From the message");
    }

    #[gpui::test]
    fn start_it_sends_the_idea_unheld_as_a_plain_start_and_lets_it_go_and_remove_lets_one_go(cx: &mut gpui::TestAppContext) {
        let kept = cx.new(|_| KeptIdeas::mock(vec![idea("a", "2026-11-11T09:00:00-05:00", "first"), idea("b", "2026-11-11T10:00:00-05:00", "second")]));
        kept.update(cx, |kept, cx| {
            let first = kept.ideas().into_iter().find(|one| one.id == "a").cloned().expect("an idea");
            kept.start(&first, cx);
        });
        kept.read_with(cx, |kept, _| {
            assert_eq!(kept.sent().len(), 1, "one dispatch went");
            assert_eq!(kept.sent()[0].start.request.as_deref(), Some("first"));
            assert!(!kept.sent()[0].start.held && kept.sent()[0].kind.is_none(), "unheld, and not asked for as an idea again");
            assert_eq!(kept.ideas().iter().map(|one| one.id.as_str()).collect::<Vec<_>>(), ["b"], "the started one is let go");
        });
        kept.update(cx, |kept, cx| kept.remove("b", cx));
        kept.read_with(cx, |kept, _| assert!(kept.ideas().is_empty()));
    }
}
