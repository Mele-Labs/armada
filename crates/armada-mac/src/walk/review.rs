use std::time::Duration;

use gpui::{div, prelude::*, Context, Entity, Role, SharedString, Window, WindowOptions};
use gpui_component::input::{Input, InputState};
use ipc::{
    NoteElement, NotePlace, NoteState, NoteWalk, SendSessionMessage, SendSessionMessageBody, SendSessionNotes,
    SessionId, SessionNote, WindowClosed,
};

use crate::{home_fixture::HomeFixture, labels::{label_root, labelled}, look::{token, ActiveLook}};

#[derive(Clone)]
pub(super) struct Session {
    pub job: String,
    pub url: String,
    pub port: u16,
}

impl Session {
    fn send<T: serde::Serialize>(&self, route: &'static str, body: &T) -> Result<(), String> {
        let text = ipc::encode(body).map_err(|why| why.to_string())?;
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|why| why.to_string())?;
        let (status, bytes) = runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(5),
                crate::fleet::agents::response(self.port, hyper::Method::POST, route, text))
                .await.map_err(|_| "Fleet did not answer the walk".to_string())?
        })?;
        if status.is_success() {
            Ok(())
        } else {
            Err(ipc::decode::<ipc::WireError>(route, &bytes)
                .map_or_else(|_| format!("Fleet returned {status}"), |error| error.message))
        }
    }

    fn verdict(&self, word: &str) -> Result<(), String> {
        let message = SendSessionMessage {
            session_id: SessionId::carried(self.job.clone()),
            text: format!("{word}: {}", self.url),
            attachments: Vec::new(),
            mentions: Vec::new(),
            sketches: Vec::new(),
        };
        self.send("/sessions/message", &SendSessionMessageBody { message, aim: None, on_screen: None })
    }

    fn note(&self, said: String, step: u32) -> Result<(), String> {
        let note = SessionNote {
            said,
            address: self.url.clone(),
            note_id: None,
            place: NotePlace {
                selector: "window".into(),
                element: NoteElement { tag: "window".into(), text: "Mac Home and Next sitting".into(), label: None },
                location: format!("{}#step-{step}", self.url),
                ..NotePlace::default()
            },
            state: NoteState {
                walk: Some(NoteWalk { name: super::HOME.into(), step, of: super::STEPS.len() as u32 }),
                ..NoteState::default()
            },
            crop: None,
            job: Vec::new(),
        };
        self.send("/sessions/notes", &SendSessionNotes {
            session_id: SessionId::carried(self.job.clone()), notes: vec![note],
        })
    }

    fn closed(&self) -> Result<(), String> {
        self.send("/sessions/window/closed", &WindowClosed {
            session_id: SessionId::carried(self.job.clone()), url: self.url.clone(),
        })
    }
}

enum Reply {
    Approve,
    Ship,
    Note { text: String, step: u32 },
}

struct WalkWindow {
    home: Entity<HomeFixture>,
    session: Option<Session>,
    note: Entity<InputState>,
    writing: bool,
    sent: bool,
    sending: bool,
    error: Option<String>,
}

impl WalkWindow {
    fn respond(&mut self, reply: Reply, cx: &mut Context<Self>) {
        let Some(session) = self.session.clone() else { return };
        if self.sending || self.sent {
            return;
        }
        let verdict = !matches!(reply, Reply::Note { .. });
        self.sending = true;
        self.error = None;
        let task = cx.background_executor().spawn(async move {
            match reply {
                Reply::Approve => session.verdict("Approved"),
                Reply::Ship => session.verdict("Shipped"),
                Reply::Note { text, step } => session.note(text, step),
            }
        });
        cx.spawn(async move |view, cx| {
            let result = task.await;
            let _ = view.update(cx, |view, cx| {
                view.sending = false;
                match result {
                    Ok(()) => {
                        view.writing = false;
                        view.sent = verdict;
                    }
                    Err(why) => view.error = Some(why),
                }
                cx.notify();
            });
        }).detach();
        cx.notify();
    }

    fn button(
        &self, name: &'static str, cx: &mut Context<Self>,
        click: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> impl IntoElement {
        let look = cx.look();
        let hover = look.color(token::BG_HOVER);
        let button = div().id(name).px(look.length(token::SPACE_3)).py(look.length(token::SPACE_2))
            .rounded(look.length(token::RADIUS_MD)).bg(look.color(token::BG_RAISED));
        let button = if self.sending || self.sent {
            button.opacity(0.5)
        } else {
            button.cursor_pointer().hover(move |style| style.bg(hover))
                .on_click(cx.listener(move |this, _, _, cx| click(this, cx)))
        };
        labelled(button.child(name), Role::Button, name)
    }
}

impl Render for WalkWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = cx.look();
        let mut toolbar = div().flex().items_center().gap(look.length(token::SPACE_2))
            .p(look.length(token::SPACE_3)).bg(look.color(token::BG_BASE))
            .text_color(look.color(token::FG_DEFAULT))
            .child("Mac Home and Next sitting").child(div().flex_1());
        if self.session.is_some() {
            toolbar = toolbar
                .child(self.button("Ask for changes", cx, |this, cx| { this.writing = true; cx.notify(); }))
                .child(self.button("Approve", cx, |this, cx| this.respond(Reply::Approve, cx)))
                .child(self.button("Ship it", cx, |this, cx| this.respond(Reply::Ship, cx)));
        }
        let mut window = div().size_full().flex().flex_col().child(toolbar);
        if self.writing {
            window = window.child(div().flex().child(div().flex_1().child(Input::new(&self.note)))
                .child(self.button("Send note", cx, |this, cx| {
                    let note = this.note.read(cx).value().trim().to_string();
                    if !note.is_empty() {
                        let step = if this.home.read(cx).shows_sitting() { 3 } else { 1 };
                        this.respond(Reply::Note { text: note, step }, cx);
                    }
                })));
        }
        if let Some(error) = &self.error {
            window = window.child(labelled(div().id("walk-error").child(error.clone()), Role::Alert, SharedString::from(error.clone())));
        }
        if self.sent {
            window = window.child(labelled(div().id("walk-sent").child("Review sent"), Role::Status, "Review sent"));
        }
        label_root(window.child(div().flex_1().min_h_0().child(self.home.clone())))
    }
}

pub(super) fn open(session: Option<Session>) {
    gpui_platform::application().with_assets(crate::assets::Assets).run(move |cx| {
        gpui_component::init(cx);
        crate::look::init(cx);
        let options = WindowOptions {
            window_bounds: Some(gpui::WindowBounds::Windowed(gpui::Bounds::centered(None, super::viewport(), cx))),
            ..Default::default()
        };
        let opened = crate::home_fixture::create(cx).and_then(|home| {
            cx.open_window(options, |window, cx| {
                home.read(cx).focus.clone().focus(window, cx);
                cx.new(|cx| WalkWindow {
                    home, session: session.clone(), note: cx.new(|cx| InputState::new(window, cx)),
                    writing: false, sent: false, sending: false, error: None,
                })
            }).map_err(|why| why.to_string())
        });
        if let Err(why) = opened {
            crate::log::warn("the Mac walk window did not open", [("why", why.into())]);
            cx.quit();
            return;
        }
        let session = session.clone();
        cx.on_window_closed(move |cx, _| {
            if !cx.windows().is_empty() {
                return;
            }
            let Some(session) = session.clone() else { cx.quit(); return; };
            let closed = cx.background_executor().spawn(async move { session.closed() });
            cx.spawn(async move |cx| {
                let _ = closed.await;
                let _ = cx.update(|cx| cx.quit());
            }).detach();
        }).detach();
        cx.activate(true);
    });
}
