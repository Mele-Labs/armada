//! A review thread on a pull request's diff as one raised card: each comment with its mark, its author and its
//! age, the lines it is on, then one box at its foot that replies on the forge or hands the thread to the Job.
//! On Files the card stands in the diff under the last line it is on, and on Comments it names its file.

use chrono::Local;
use gpui::{div, prelude::*, AnyElement, Context, Entity, FontWeight, Role, SharedString, Subscription, Window};
use gpui_component::input::{Enter, InputEvent, Textarea, TextareaState};
use ipc::{PullRequestPage, PullRequestWriteKind, PullReviewComment, PullReviewThread};

use super::pr_panel::{mark, small_button, where_of, PullPanel, Tone};
use super::pulls::Pull;
use super::rows::{age, mono, tip};
use super::JobView;
use crate::labels::labelled;
use crate::look::{token, Look};

/// What the box at a thread's foot does with his words.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum ThreadSend {
    /// Posted on the forge as a reply on the thread, under his name.
    Reply,
    /// Handed to the Job that holds the pull request with the thread and its lines. Nothing is posted.
    Job,
}

impl ThreadSend {
    fn word(self) -> &'static str {
        match self {
            ThreadSend::Reply => "Reply",
            ThreadSend::Job => "Send to Job",
        }
    }
}

/// The box open at a thread's foot, its words kept under `PullPanel::thread_keep` while they are written.
pub(super) struct ThreadBox {
    pub thread: String,
    pub send: ThreadSend,
    pub input: Entity<TextareaState>,
    pub sending: bool,
    /// Why the forge or Fleet did not take it, under the box, his words kept.
    pub said: Option<SharedString>,
    _typing: Subscription,
}

/// `Line 16` or `Lines 18 to 20`. None for a thread on the file as a whole, or whose line has changed under it.
pub(super) fn lines_said(thread: &PullReviewThread) -> Option<String> {
    let line = thread.line?;
    Some(match thread.start_line.filter(|start| *start < line) {
        Some(start) => format!("Lines {start} to {line}"),
        None => format!("Line {line}"),
    })
}

/// The places in a file's lines a thread is on: the first and last line drawn from its start line, or its line,
/// to its line, on its side. None where the diff does not draw its line.
pub(super) fn rows_of(places: &[Option<(u64, bool)>], thread: &PullReviewThread) -> Option<(usize, usize)> {
    let line = thread.line?;
    let start = thread.start_line.filter(|start| *start < line).unwrap_or(line);
    let left = thread.side == ipc::DiffSide::Left;
    let last = places.iter().position(|place| *place == Some((line, left)))?;
    let first = places.iter().position(|place| place.is_some_and(|(at, on_left)| on_left == left && (start..=line).contains(&at))).unwrap_or(last);
    Some((first, last))
}

/// What Send to Job hands the Job: the thread, the lines it is on, what each said, and his note where he wrote one.
pub(super) fn thread_message(number: u64, thread: &PullReviewThread, note: &str) -> String {
    let quoted = |text: &str| text.trim().split('\n').map(|line| if line.trim().is_empty() { ">".to_string() } else { format!("> {line}") }).collect::<Vec<_>>().join("\n");
    let place = match (thread.start_line.zip(thread.line).filter(|(start, line)| start < line), thread.line) {
        (Some((start, line)), _) => format!("Lines: {}:{start}-{line}", thread.path),
        (None, Some(line)) => format!("Line: {}:{line}", thread.path),
        (None, None) => format!("File: {}", thread.path),
    };
    let mut lines = vec![format!("Evaluate a review thread on #{number}."), format!("Thread: {}", thread.id), place];
    for one in &thread.comments {
        lines.push(String::new());
        lines.push(format!("{} said:", one.author));
        lines.push(quoted(&one.body));
    }
    if !note.trim().is_empty() {
        lines.push(String::new());
        lines.push("Note from the owner:".into());
        lines.push(quoted(note));
    }
    lines.push(String::new());
    lines.push("Decide whether the thread is right, and put what you propose in waiting_for as one item for me.".into());
    lines.push("Never reply on the pull request, and never post a comment, review or reaction anywhere.".into());
    lines.join("\n")
}

impl PullPanel {
    fn thread_keep(&self, thread: &str) -> String {
        format!("pull-request:thread:{}#{}:{thread}", self.pull.manifest.as_deref().unwrap_or(""), self.pull.number)
    }
}

impl JobView {
    /// Reply or Send to Job at a thread's foot: its box opens, holding what was typed in it before, or a box
    /// already open switches to it. The box takes the keys.
    pub(super) fn open_thread_box(&mut self, thread: String, send: ThreadSend, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = self.pull_panel_mut() else { return };
        if let Some(open) = panel.thread_boxes.iter_mut().find(|open| open.thread == thread) {
            open.send = send;
            open.said = None;
            let input = open.input.clone();
            input.update(cx, |input, cx| input.focus(window, cx));
            cx.notify();
            return;
        }
        let keep = panel.thread_keep(&thread);
        let kept = self.draft_words(&keep);
        let input = cx.new(|cx| TextareaState::new(window, cx).auto_grow(2, 8));
        input.update(cx, |input, cx| {
            input.set_value(kept, window, cx);
            input.focus(window, cx);
        });
        let kept_key = keep;
        let typing = cx.subscribe_in(&input, window, move |this, input, event: &InputEvent, _, cx| {
            if let InputEvent::Change = event {
                let text = input.read(cx).value().to_string();
                this.keep_words(&kept_key, &text, cx);
                cx.notify();
            }
        });
        if let Some(panel) = self.pull_panel_mut() {
            panel.thread_boxes.push(ThreadBox { thread, send, input, sending: false, said: None, _typing: typing });
        }
        cx.notify();
    }

    /// Cancel puts the box away and keeps its words, so it opens with them the next time. The keys go back to the panel.
    fn cancel_thread_box(&mut self, thread: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(panel) = self.pull_panel_mut() {
            panel.thread_boxes.retain(|open| open.thread != thread);
        }
        self.focus_pull_panel(window, cx);
        cx.notify();
    }

    /// The box is done with: it goes, its words are forgotten, and the keys go back to the panel.
    fn close_thread_box(&mut self, thread: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = self.pull_panel_mut() else { return };
        let keep = panel.thread_keep(thread);
        panel.thread_boxes.retain(|open| open.thread != thread);
        self.keep_words(&keep, "", cx);
        self.focus_pull_panel(window, cx);
    }

    /// Whether a thread's box holds the keys, so the panel's own keys leave them to it.
    pub(super) fn thread_box_focused(&self, window: &Window, cx: &gpui::App) -> bool {
        self.pull_panel().is_some_and(|panel| panel.thread_boxes.iter().any(|open| gpui::Focusable::focus_handle(open.input.read(cx), cx).is_focused(window)))
    }

    /// The box's button, or ⌘↩ in it. Reply posts his words on the forge as a reply on the thread, on his press
    /// alone; Fleet's answer is the page read again, so his reply shows. Send to Job hands the Job the thread, its
    /// lines and his note, which may be empty, and posts nothing. A refusal stands under the box, his words kept.
    fn send_thread_box(&mut self, thread: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = self.pull_panel() else { return };
        let Some(open) = panel.thread_boxes.iter().find(|open| open.thread == thread) else { return };
        let Some(read) = panel.page().and_then(|page| page.threads.iter().find(|one| one.id == thread)).cloned() else { return };
        let text = open.input.read(cx).value().to_string();
        let send = open.send;
        if open.sending || (send == ThreadSend::Reply && text.trim().is_empty()) {
            return;
        }
        let pull = panel.pull.clone();
        let Some(manifest) = pull.manifest.clone() else { return };
        let (path, body) = match send {
            ThreadSend::Reply => (
                format!("/pull_request_writes/{}", super::wire::encoded(&manifest)),
                ipc::encode(&ipc::WritePullRequest {
                    pull_request: pull.number,
                    kind: PullRequestWriteKind::Comment,
                    body: None,
                    comments: vec![PullReviewComment::Reply { thread: thread.to_string(), body: text.clone() }],
                    commit: None,
                    session_id: pull.held().then(|| ipc::SessionId::carried(pull.job.clone())),
                }),
            ),
            ThreadSend::Job => (
                "/sessions/message".to_string(),
                ipc::encode(&ipc::SendSessionMessageBody {
                    message: ipc::SendSessionMessage { session_id: ipc::SessionId::carried(pull.job.clone()), text: thread_message(pull.number, &read, &text), attachments: Vec::new(), mentions: Vec::new(), sketches: Vec::new() },
                    aim: None,
                    on_screen: None,
                }),
            ),
        };
        if let Some(open) = self.pull_panel_mut().and_then(|panel| panel.thread_boxes.iter_mut().find(|open| open.thread == thread)) {
            open.sending = true;
            open.said = None;
        }
        cx.notify();
        let (number, thread) = (pull.number, thread.to_string());
        self.post(
            path,
            body,
            window,
            cx,
            Box::new(move |this, answer, window, cx| {
                if !this.pull_panel().is_some_and(|panel| panel.pull.number == number) {
                    return;
                }
                match answer {
                    Ok(bytes) => {
                        if let Some(panel) = this.pull_panel_mut() {
                            match send {
                                ThreadSend::Reply => {
                                    if let Ok(page) = ipc::decode::<PullRequestPage>("PullRequestPage", &bytes) {
                                        panel.page = Some(Ok(page));
                                    }
                                }
                                ThreadSend::Job => {
                                    panel.evaluated.insert(thread.clone());
                                }
                            }
                        }
                        this.close_thread_box(&thread, window, cx);
                    }
                    Err(why) => {
                        if let Some(open) = this.pull_panel_mut().and_then(|panel| panel.thread_boxes.iter_mut().find(|open| open.thread == thread)) {
                            open.sending = false;
                            open.said = Some(why.into());
                        }
                    }
                }
                cx.notify();
            }),
        );
    }
}

impl JobView {
    /// A thread as one raised card (`ThreadEntry`): on Comments, its file and the lines it is on first; then each
    /// comment, the first saying the lines; then the box at its foot. On Files the code above it is its excerpt.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn pull_thread(&self, panel: &PullPanel, pull: &Pull, thread: &PullReviewThread, in_file: bool, look: &Look, now: chrono::DateTime<Local>, cx: &Context<Self>) -> AnyElement {
        let place = where_of(thread);
        let lines = lines_said(thread);
        let resolved = thread.resolved.then(|| mark(look, format!("pull-thread-resolved:{}", thread.id), "check", "Resolved", Some(Tone::Success)));
        // Away from its file, on Comments, the card names it.
        let head = (!in_file).then(|| {
            div()
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .px(look.length(token::SPACE_3))
                .py(look.length(token::SPACE_2))
                .bg(look.color(token::BG_OVERLAY))
                .border_b(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_SUBTLE))
                .text_size(look.length(token::TEXT_XS))
                .line_height(look.length(token::LEADING_XS))
                .child(labelled(
                    div()
                        .id(SharedString::from(format!("pull-thread-place:{}", thread.id)))
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_family(mono(look))
                        .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                        .text_color(look.color(if thread.resolved { token::FG_MUTED } else { token::FG_DEFAULT }))
                        .child(SharedString::from(thread.path.clone())),
                    Role::Label,
                    thread.path.clone(),
                ))
        });
        let excerpt = (!in_file).then(|| self.thread_excerpt(panel, thread, look)).flatten();
        let accent = look.color(token::ACCENT);
        let mut resolved = resolved;
        let comments: Vec<AnyElement> = thread
            .comments
            .iter()
            .enumerate()
            .map(|(at, one)| {
                let avatar = div()
                    .flex_none()
                    .size(look.length(token::H_CONTROL_SM))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(look.color(token::FG_DEFAULT).opacity(0.12))
                    .text_size(look.length(token::TEXT_2XS))
                    .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                    .text_color(look.color(token::FG_MUTED))
                    .child(SharedString::from(super::pr_reviewers::initials(&one.author)));
                let chip = (at == 0).then(|| lines.clone()).flatten().map(|said| {
                    labelled(
                        div()
                            .id(SharedString::from(format!("pull-thread-lines:{}", thread.id)))
                            .flex_none()
                            .px(look.length(token::SPACE_2))
                            .rounded_full()
                            .border(look.length(token::BORDER_WIDTH))
                            .border_color(accent.opacity(0.4))
                            .bg(accent.opacity(0.12))
                            .text_color(accent)
                            .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                            .whitespace_nowrap()
                            .child(SharedString::from(said.clone())),
                        Role::Label,
                        said,
                    )
                });
                let head = div()
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_2))
                    .min_w_0()
                    .text_size(look.length(token::TEXT_XS))
                    .line_height(look.length(token::LEADING_XS))
                    .child(div().flex_none().font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).text_color(look.color(if one.bot { token::FG_MUTED } else { token::FG_DEFAULT })).child(SharedString::from(one.author.clone())))
                    .children(age(&one.at, now).map(|ago| div().flex_none().text_color(look.color(token::FG_SUBTLE)).child(SharedString::from(ago))))
                    .children(chip)
                    .child(div().flex_1())
                    .children(if at == 0 { resolved.take() } else { None });
                let words = (!one.body.trim().is_empty()).then(|| div().min_w_0().pt(look.length(token::SPACE_1)).child(self.pull_prose(format!("pull-thread:{}:{}", thread.id, one.id), &one.body, look, cx)));
                labelled(
                    div()
                        .id(SharedString::from(format!("pull-thread-comment:{}", one.id)))
                        .flex()
                        .items_start()
                        .gap(look.length(token::SPACE_3))
                        .px(look.length(token::SPACE_3))
                        .py(look.length(token::SPACE_3))
                        .when(at > 0, |comment| comment.border_t(look.length(token::BORDER_WIDTH)).border_color(look.color(token::BORDER_SUBTLE)))
                        .child(avatar)
                        .child(div().flex_1().min_w_0().flex().flex_col().child(head).children(words)),
                    Role::Article,
                    one.author.clone(),
                )
                .into_any_element()
            })
            .collect();
        let foot = self.thread_foot(panel, pull, thread, lines.as_deref(), look, cx);
        labelled(
            div()
                .id(SharedString::from(format!("pull-thread:{}", thread.id)))
                .flex()
                .flex_col()
                .min_w_0()
                .overflow_hidden()
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_DEFAULT))
                .rounded(look.length(token::RADIUS_LG))
                .bg(look.color(token::BG_RAISED))
                .shadow(look.shadows(token::SHADOW_CARD))
                .whitespace_normal()
                .font_family(look.font_stack(token::FONT_SANS).into_iter().next().unwrap_or_default())
                .text_color(look.color(token::FG_DEFAULT))
                .children(head)
                .children(excerpt)
                .child(labelled(div().id(SharedString::from(format!("pull-thread-comments:{}", thread.id))).flex().flex_col().children(comments), Role::List, format!("Comments on {place}")))
                .child(foot),
            Role::Article,
            format!("Thread on {place}"),
        )
        .into_any_element()
    }

    /// The thread's foot: Reply and Send to Job, or the box one of them opened, with the switch between the two,
    /// a line saying where the words go, Cancel and the button that sends them. One no Job holds has no Send to Job.
    fn thread_foot(&self, panel: &PullPanel, pull: &Pull, thread: &PullReviewThread, lines: Option<&str>, look: &Look, cx: &Context<Self>) -> AnyElement {
        let id = thread.id.clone();
        let place = where_of(thread);
        let held = pull.held();
        let sent = panel.evaluated.contains(&id);
        let foot = div().flex().flex_col().gap(look.length(token::SPACE_2)).px(look.length(token::SPACE_3)).py(look.length(token::SPACE_2)).border_t(look.length(token::BORDER_WIDTH)).border_color(look.color(token::BORDER_SUBTLE)).bg(look.color(token::BG_OVERLAY));
        let Some(open) = panel.thread_boxes.iter().find(|open| open.thread == id) else {
            let reply = {
                let id = id.clone();
                labelled(
                    small_button(look, SharedString::from(format!("pull-thread-reply:{id}")), "Reply", false, true)
                        .tooltip(tip("Write a reply on the thread"))
                        .on_click(cx.listener(move |this, _, window, cx| this.open_thread_box(id.clone(), ThreadSend::Reply, window, cx))),
                    Role::Button,
                    format!("Reply on {place}"),
                )
            };
            let job = held.then(|| {
                if sent {
                    return mark(look, format!("pull-thread-sent:{id}"), "check", "Sent to the Job", Some(Tone::Success));
                }
                let id = id.clone();
                labelled(
                    small_button(look, SharedString::from(format!("pull-thread-job:{id}")), "Send to Job", false, true)
                        .tooltip(tip("Hands the thread to the Job to weigh"))
                        .on_click(cx.listener(move |this, _, window, cx| this.open_thread_box(id.clone(), ThreadSend::Job, window, cx))),
                    Role::Button,
                    format!("Send to Job on {place}"),
                )
                .into_any_element()
            });
            return foot.child(div().flex().items_center().gap(look.length(token::SPACE_1)).child(reply).children(job)).into_any_element();
        };
        let send = open.send;
        let text = open.input.read(cx).value().to_string();
        let on = !open.sending && (send == ThreadSend::Job || !text.trim().is_empty());
        let pick = |which: ThreadSend| {
            let front = which == send;
            let id = id.clone();
            labelled(
                div()
                    .id(SharedString::from(format!("pull-thread-send:{}:{}", thread.id, which.word())))
                    .px(look.length(token::SPACE_2))
                    .h(look.length(token::H_CONTROL_SM) - look.length(token::SPACE_1))
                    .flex()
                    .items_center()
                    .rounded(look.length(token::RADIUS_SM))
                    .text_size(look.length(token::TEXT_XS))
                    .font_weight(FontWeight(look.number(if front { token::WEIGHT_HEADING } else { token::WEIGHT_MEDIUM })))
                    .text_color(look.color(if front { token::FG_DEFAULT } else { token::FG_MUTED }))
                    .when(front, |tab| tab.bg(look.color(token::BG_RAISED)))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, window, cx| this.open_thread_box(id.clone(), which, window, cx)))
                    .child(which.word()),
                Role::Tab,
                which.word(),
            )
        };
        let switch = held.then(|| {
            labelled(
                div().id(SharedString::from(format!("pull-thread-switch:{}", thread.id))).flex().items_center().gap(gpui::px(2.)).p(gpui::px(2.)).rounded(look.length(token::RADIUS_MD)).bg(look.color(token::BG_SUNKEN)).child(pick(ThreadSend::Reply)).child(pick(ThreadSend::Job)),
                Role::TabList,
                "Reply or send to Job",
            )
        });
        let (field_name, hint) = match send {
            ThreadSend::Reply => ("Reply".to_string(), "Posted on the pull request under your name".to_string()),
            ThreadSend::Job => (
                "Note for the Job".to_string(),
                match lines {
                    Some(lines) => format!("The Job gets the thread, {} and your note", lines.to_lowercase()),
                    None => "The Job gets the thread and your note".to_string(),
                },
            ),
        };
        let sending_id = id.clone();
        let field = div()
            .id(SharedString::from(format!("pull-thread-box:{id}")))
            .capture_action(cx.listener(move |this, action: &Enter, window, cx| {
                if action.secondary {
                    cx.stop_propagation();
                    this.send_thread_box(&sending_id, window, cx);
                }
            }))
            .w_full()
            .px(look.length(token::SPACE_3))
            .py(look.length(token::SPACE_2))
            .rounded(look.length(token::RADIUS_MD))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_DEFAULT))
            .bg(look.color(token::BG_SUNKEN))
            .text_size(look.length(token::TEXT_XS))
            .child(Textarea::new(&open.input).appearance(false));
        let word = match (send, open.sending) {
            (ThreadSend::Reply, true) => "Replying",
            (ThreadSend::Job, true) => "Sending",
            (which, false) => which.word(),
        };
        let (cancel_id, send_id) = (id.clone(), id.clone());
        let acts = div()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .child(div().flex_1().min_w_0().text_size(look.length(token::TEXT_2XS)).line_height(look.length(token::LEADING_XS)).text_color(look.color(token::FG_MUTED)).child(SharedString::from(hint)))
            .child(labelled(
                small_button(look, SharedString::from(format!("pull-thread-cancel:{id}")), "Cancel", false, true).on_click(cx.listener(move |this, _, window, cx| this.cancel_thread_box(&cancel_id, window, cx))),
                Role::Button,
                "Cancel",
            ))
            .child(labelled(
                small_button(look, SharedString::from(format!("pull-thread-go:{id}")), word, true, on)
                    .tooltip(tip(format!("{} \u{b7} \u{2318}\u{21a9}", send.word())))
                    .when(on, |button| button.on_click(cx.listener(move |this, _, window, cx| this.send_thread_box(&send_id, window, cx)))),
                Role::Button,
                word,
            ));
        let said = open.said.clone().map(|why| labelled(div().id(SharedString::from(format!("pull-thread-said:{id}"))).text_size(look.length(token::TEXT_XS)).text_color(look.color(token::STATUS_COMPLETED_FAILED)).child(why.clone()), Role::Alert, why));
        foot.children(switch).child(labelled(field, Role::TextInput, field_name)).child(acts).children(said).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn thread(start_line: Option<u64>, line: Option<u64>) -> PullReviewThread {
        ipc::decode(
            "PullReviewThread",
            serde_json::json!({
                "id": "T1", "path": "crates/config/settings.toml", "line": line, "start_line": start_line, "side": "right", "resolved": false,
                "comments": [
                    { "id": "C1", "author": "omar", "at": "2026-11-08T11:20:00Z", "body": "A table of its own?" },
                    { "id": "C2", "author": "marta", "at": "2026-11-08T11:24:00Z", "body": "It keeps them together.\n\nFor a third key." },
                ],
            })
            .to_string()
            .as_bytes(),
        )
        .expect("a thread")
    }

    const RANGE: &str = "Thread on crates/config/settings.toml:18-20";

    /// #2209 open on Files, in the window in front so its boxes take the keys.
    fn files_of_2209(cx: &mut gpui::TestAppContext) -> (Entity<JobView>, &mut gpui::VisualTestContext) {
        use super::super::parts_fold::{redraw, rooted_job};
        let (view, cx) = rooted_job(cx, "job-pulls", "mock-01", gpui::size(gpui::px(2400.), gpui::px(2400.)), |_| {});
        cx.update(|window, _| window.activate_window());
        view.update_in(cx, |view, window, cx| {
            let pull = view.pulls_of("mock-01", cx).into_iter().find(|pull| pull.number == 2209).expect("the Job holds #2209");
            view.open_pull(pull, window, cx);
            view.pull_tab(super::super::pr_panel::PullTab::Files, window, cx);
        });
        redraw(cx);
        (view, cx)
    }

    fn bounds(cx: &mut gpui::VisualTestContext, role: Role, name: &str) -> gpui::Bounds<gpui::Pixels> {
        cx.update(|window, cx| cx.global::<crate::labels::LabelBook>().find(window.window_handle().window_id(), role, name).map(|one| one.bounds)).unwrap_or_else(|| panic!("{name} was not drawn"))
    }

    fn words(view: &Entity<JobView>, cx: &mut gpui::VisualTestContext) -> String {
        view.read_with(cx, |view, cx| view.pull_panel().and_then(|panel| panel.thread_boxes.first()).map(|open| open.input.read(cx).value().to_string()).unwrap_or_default())
    }

    #[gpui::test]
    fn a_thread_on_files_stands_under_the_last_line_it_is_on_its_lines_outlined_as_one(cx: &mut gpui::TestAppContext) {
        let (_view, cx) = files_of_2209(cx);
        let ring = bounds(cx, Role::Group, "Lines 18 to 20 of crates/config/settings.toml");
        let card = bounds(cx, Role::Article, RANGE);
        assert!(card.origin.y >= ring.bottom(), "the card stands under the run, not on its first line");
        assert!(card.origin.x > ring.origin.x, "inset from the lines' edge");
        let one = bounds(cx, Role::Group, "Line 16 of crates/config/settings.toml");
        let on_one = bounds(cx, Role::Article, "Thread on crates/config/settings.toml:16");
        assert!(on_one.origin.y > one.origin.y && on_one.bottom() <= ring.origin.y, "one on line 16 stands under that line, above line 18");
    }

    #[gpui::test]
    fn a_threads_card_starts_where_the_two_number_columns_end(cx: &mut gpui::TestAppContext) {
        use crate::look::{token, ActiveLook};
        let (_view, cx) = files_of_2209(cx);
        let ring = bounds(cx, Role::Group, "Lines 18 to 20 of crates/config/settings.toml");
        let card = bounds(cx, Role::Article, RANGE);
        // settings.toml's largest number is 20, so each column holds two figures.
        let columns = cx.update(|_, cx| crate::diff::past_numbers(&[(None, Some(20))], cx.look()) + cx.look().length(token::SPACE_3));
        assert!((card.origin.x - ring.origin.x - columns).abs() < gpui::px(1.), "the card lines up past both columns: {card:?}, {ring:?}, {columns:?}");
    }

    #[gpui::test]
    fn the_box_at_a_threads_foot_switches_between_reply_and_send_to_job_and_cancel_keeps_its_words(cx: &mut gpui::TestAppContext) {
        use super::super::parts_fold::{drawn, redraw};
        let (view, cx) = files_of_2209(cx);
        assert!(drawn(cx, Role::Button, "Reply on crates/config/settings.toml:18-20"), "folded, the foot offers Reply");
        assert!(drawn(cx, Role::Button, "Send to Job on crates/config/settings.toml:18-20"), "and Send to Job, the Job holding it");
        view.update_in(cx, |view, window, cx| view.open_thread_box("PRRT_3".into(), ThreadSend::Reply, window, cx));
        redraw(cx);
        assert!(drawn(cx, Role::TextInput, "Reply") && drawn(cx, Role::Button, "Reply"), "Reply opens the box, its button saying Reply");
        assert!(drawn(cx, Role::Tab, "Send to Job"), "with the switch over it");
        cx.simulate_input("A table keeps them together.");
        view.update_in(cx, |view, window, cx| view.open_thread_box("PRRT_3".into(), ThreadSend::Job, window, cx));
        redraw(cx);
        assert!(drawn(cx, Role::TextInput, "Note for the Job") && drawn(cx, Role::Button, "Send to Job"), "the switch makes it a note for the Job");
        assert_eq!(words(&view, cx), "A table keeps them together.", "the same box, the words kept");
        view.update_in(cx, |view, window, cx| view.cancel_thread_box("PRRT_3", window, cx));
        redraw(cx);
        assert!(!drawn(cx, Role::TextInput, "Note for the Job"), "Cancel puts the box away");
        view.update_in(cx, |view, window, cx| view.open_thread_box("PRRT_3".into(), ThreadSend::Reply, window, cx));
        assert_eq!(words(&view, cx), "A table keeps them together.", "and it opens again with his words");
    }

    #[gpui::test]
    fn reply_posts_on_the_thread_on_his_press_and_a_refusal_stays_on_the_card_with_his_words(cx: &mut gpui::TestAppContext) {
        use super::super::parts_fold::{drawn, redraw};
        let (view, cx) = files_of_2209(cx);
        let refused = "The forge refused the reply: the thread is locked";
        view.update(cx, |view, _| view.mock_refusing.push(("PRRT_3".into(), refused.into())));
        view.update_in(cx, |view, window, cx| view.open_thread_box("PRRT_3".into(), ThreadSend::Reply, window, cx));
        cx.simulate_input("Keep the table.");
        view.update_in(cx, |view, window, cx| view.send_thread_box("PRRT_3", window, cx));
        redraw(cx);
        let posted: Vec<ipc::WritePullRequest> = view.read_with(cx, |view, _| view.mock_posted.iter().filter(|(path, _)| path.starts_with("/pull_request_writes/")).map(|(_, body)| ipc::decode("WritePullRequest", body.as_bytes()).expect("a write")).collect());
        assert_eq!(posted.len(), 1, "one reply asked for");
        assert_eq!(posted[0].pull_request, 2209);
        assert_eq!(posted[0].comments, vec![PullReviewComment::Reply { thread: "PRRT_3".into(), body: "Keep the table.".into() }], "a reply on the thread, his words alone");
        assert!(drawn(cx, Role::Alert, refused), "the refusal stands on the card in words");
        assert_eq!(words(&view, cx), "Keep the table.", "his words kept");
        view.update(cx, |view, _| view.mock_refusing.clear());
        view.update_in(cx, |view, window, cx| view.send_thread_box("PRRT_3", window, cx));
        redraw(cx);
        assert!(!drawn(cx, Role::TextInput, "Reply") && drawn(cx, Role::Button, "Reply on crates/config/settings.toml:18-20"), "taken, the box goes");
    }

    #[gpui::test]
    fn send_to_job_hands_the_job_the_thread_and_its_lines_with_no_note_and_posts_nothing(cx: &mut gpui::TestAppContext) {
        use super::super::parts_fold::{drawn, redraw};
        let (view, cx) = files_of_2209(cx);
        view.update_in(cx, |view, window, cx| view.open_thread_box("PRRT_3".into(), ThreadSend::Job, window, cx));
        view.update_in(cx, |view, window, cx| view.send_thread_box("PRRT_3", window, cx));
        redraw(cx);
        let posted = view.read_with(cx, |view, _| view.mock_posted.clone());
        assert!(!posted.iter().any(|(path, _)| path.starts_with("/pull_request_writes/")), "nothing goes to the forge");
        let sent: Vec<ipc::SendSessionMessageBody> = posted.iter().filter(|(path, _)| path == "/sessions/message").map(|(_, body)| ipc::decode("SendSessionMessageBody", body.as_bytes()).expect("a message")).collect();
        assert_eq!(sent.len(), 1);
        assert!(sent[0].message.text.contains("Lines: crates/config/settings.toml:18-20") && !sent[0].message.text.contains("Note from the owner"), "{}", sent[0].message.text);
        assert!(drawn(cx, Role::Image, "Sent to the Job"), "the foot says it was sent");
    }

    #[test]
    fn a_thread_says_its_one_line_or_its_range_and_none_on_a_whole_file() {
        assert_eq!(lines_said(&thread(Some(18), Some(20))).as_deref(), Some("Lines 18 to 20"));
        assert_eq!(lines_said(&thread(None, Some(16))).as_deref(), Some("Line 16"));
        assert_eq!(lines_said(&thread(Some(16), Some(16))).as_deref(), Some("Line 16"), "a range of one line is that line");
        assert_eq!(lines_said(&thread(None, None)), None);
    }

    #[test]
    fn a_thread_is_on_the_rows_from_its_first_line_to_its_last_on_its_side() {
        // A hunk's head, then lines 12 to 20 of the head, with line 13 of the base removed between 14 and 15.
        let places = [None, Some((12, false)), Some((13, false)), Some((14, false)), Some((13, true)), Some((15, false)), Some((16, false)), Some((17, false)), Some((18, false)), Some((19, false)), Some((20, false))];
        assert_eq!(rows_of(&places, &thread(Some(14), Some(16))), Some((3, 6)), "the removed line between stands inside the run");
        assert_eq!(rows_of(&places, &thread(None, Some(20))), Some((10, 10)));
        assert_eq!(rows_of(&places, &thread(None, Some(30))), None, "a line the diff does not draw");
        assert_eq!(rows_of(&places, &thread(None, None)), None);
    }

    #[test]
    fn send_to_job_hands_the_thread_its_lines_what_each_said_and_his_note() {
        let said = thread_message(2209, &thread(Some(18), Some(20)), "  Keep the table.\n");
        assert!(said.starts_with("Evaluate a review thread on #2209.\nThread: T1\nLines: crates/config/settings.toml:18-20\n\nomar said:\n> A table of its own?\n\nmarta said:\n> It keeps them together.\n>\n> For a third key.\n\nNote from the owner:\n> Keep the table.\n\n"), "{said}");
        assert!(said.ends_with("Never reply on the pull request, and never post a comment, review or reaction anywhere."));
        let bare = thread_message(2209, &thread(None, Some(16)), " ");
        assert!(bare.contains("\nLine: crates/config/settings.toml:16\n") && !bare.contains("Note from the owner"), "no note, no note line: {bare}");
    }
}
