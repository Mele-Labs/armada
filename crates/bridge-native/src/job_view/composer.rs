//! The open Job's message box (`docs/spikes/native-jobs-inventory/job-view.md`, section 4): the
//! words and the chips in them, what is attached, the lists `/` `@` `#` open, the permission and
//! model pickers, the quick bar, and Send.
//!
//! **A press answers at once.** Send puts the words in the thread the same frame and clears the
//! box; Fleet's refusal puts the words, the chips and the files back with its reason. A mode or
//! model picked is drawn as picked while Fleet is asked.
//!
//! What Electron works out in TypeScript is not worked out here: a hand-off to a fresh Job, the
//! learnt and forgotten quick lines, and the words of a tool Fleet could not find are asked of
//! Fleet or left out, and named in the report.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use base64::Engine as _;
use gpui::{
    div, img, prelude::*, svg, Anchor, AnyElement, AnyView, App, ClickEvent, ClipboardEntry, ClipboardItem,
    Context, DismissEvent, Entity, ExternalPaths, FocusHandle, Focusable, FontWeight, Image, ImageFormat, KeyDownEvent, KeyUpEvent, ModifiersChangedEvent, PathPromptOptions,
    Role, SharedString, Subscription, Task, Window,
};
use gpui_component::input::{Backspace, Enter, Escape, IndentInline, InputEvent, MoveDown, MoveLeft, MoveRight, MoveUp, Textarea, TextareaState};
use ipc::{
    ModelChoices, SendSessionMessage, SendSessionMessageBody, SentFile, SessionMode, SessionRow, SessionTag, SessionUpload,
    SessionVoice, ThreadItem, TuneSession,
};

use super::head::{drawn, icon_button, tip, Confirm};
use super::keys;
use super::format::{format_of, Format};
use super::offer::{mention_of, Offer};
use super::quick::Quick;
use super::tune::{agent_trigger, effort_meter, effort_place, models_of, InstallAsked, TunePicker, Tuned};
use super::wire::Done;
use super::{echoed, JobView, Page, Pending};
use crate::assets::icon_path;
use crate::dropdown::{Dropdown, Entry, Picked};
use crate::labels::labelled;
use crate::log::Note;
use crate::look::{token, ActiveLook, Look};
use crate::job_parts::drafts::{drafts_file, read_drafts_file};
pub(crate) use crate::job_parts::drafts::{Kept, KeptTag};

/// A text paste this long, at four characters a token and 8000 tokens, becomes a file (`large-paste.ts`).
pub(crate) const LARGE_PASTE: usize = 8000 * 4;

/// Where a message is sent; Fleet carries it to the Mac a Job runs on (`crate::pairing::crosses`).
pub(super) const MESSAGE: &str = "/sessions/message";

/// Where the running turn is cut off for the messages of his queued behind it.
pub(super) const SEND_NOW: &str = "/sessions/send_now";

// ---- the draft ---------------------------------------------------------------------------------

/// The drafts left in Jobs' boxes, by Job id. Kept between runs as Electron keeps each box under
/// `keep` key `session:<id>`, except on mock data.
pub(super) struct Drafts {
    by_job: HashMap<String, Kept>,
    remember: bool,
}

impl Drafts {
    pub fn read(remember: bool) -> Self {
        let by_job = if remember { read_drafts_file() } else { HashMap::new() };
        Drafts { by_job, remember }
    }

    pub fn set(&mut self, job: &str, kept: Kept) -> bool {
        if kept.text.is_empty() {
            self.by_job.remove(job).is_some()
        } else if self.by_job.get(job) != Some(&kept) {
            self.by_job.insert(job.to_string(), kept);
            true
        } else {
            false
        }
    }

    pub fn get(&self, job: &str) -> Kept {
        self.by_job.get(job).cloned().unwrap_or_default()
    }

    /// The file's whole text, for a write off the main thread.
    fn encoded(&self) -> Option<(PathBuf, String)> {
        if !self.remember {
            return None;
        }
        Some((drafts_file()?, ipc::encode(&self.by_job).ok()?))
    }
}

// ---- what is attached --------------------------------------------------------------------------

#[derive(Clone)]
pub(crate) struct Attached {
    pub key: u64,
    pub name: String,
    pub media_type: String,
    pub bytes: Arc<Vec<u8>>,
    pub preview: Option<Arc<Image>>,
}

impl Attached {
    /// The kind word on a tile: the extension in capitals.
    pub(crate) fn kind(&self) -> String {
        self.name.rsplit_once('.').map_or_else(|| "File".to_string(), |(_, ext)| ext.to_uppercase())
    }
}

pub(crate) fn media_type_of(name: &str) -> &'static str {
    match name.rsplit_once('.').map(|(_, ext)| ext.to_lowercase()).as_deref() {
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("svg") => "image/svg+xml",
        Some("pdf") => "application/pdf",
        Some("json") => "application/json",
        Some("md" | "txt" | "rs" | "ts" | "tsx" | "toml" | "yml" | "yaml" | "css" | "html") => "text/plain",
        _ => "application/octet-stream",
    }
}

/// A file taken into a box, with its picture where it is one.
pub(crate) fn attached(key: u64, name: String, media_type: String, bytes: Vec<u8>) -> Attached {
    let preview = preview_of(&media_type, &bytes);
    Attached { key, name, media_type, bytes: Arc::new(bytes), preview }
}

/// The Mac's own file picker; what it answers with goes to `take`.
pub(crate) fn pick_files<T: 'static>(window: &mut Window, cx: &mut Context<T>, take: impl FnOnce(&mut T, Vec<PathBuf>, &mut Context<T>) + 'static) {
    let picked = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: true, prompt: None });
    cx.spawn_in(window, async move |this, cx| {
        if let Ok(Ok(Some(paths))) = picked.await {
            let _ = this.update(cx, |this, cx| take(this, paths, cx));
        }
    })
    .detach();
}

/// The paperclip in a box's bar, `dress`ed by that box; `off` says why it cannot be pressed.
pub(crate) fn attach_button<T: 'static>(
    look: &Look,
    off: Option<SharedString>,
    dress: impl FnOnce(gpui::Stateful<gpui::Div>) -> gpui::Stateful<gpui::Div>,
    cx: &Context<T>,
    press: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
) -> AnyElement {
    labelled(
        dress(icon_button(look, "attach", "paperclip", off.clone().unwrap_or_else(|| "Attach a file or a picture".into()), false, off.is_some()))
            .when(off.is_none(), |button| button.on_click(cx.listener(move |this, _: &ClickEvent, window, cx| press(this, window, cx)))),
        Role::Button,
        "Attach file",
    )
    .into_any_element()
}

pub(crate) fn preview_of(media_type: &str, bytes: &[u8]) -> Option<Arc<Image>> {
    let format = match media_type {
        "image/png" => ImageFormat::Png,
        "image/jpeg" => ImageFormat::Jpeg,
        "image/gif" => ImageFormat::Gif,
        "image/webp" => ImageFormat::Webp,
        _ => return None,
    };
    Some(Arc::new(Image::from_bytes(format, bytes.to_vec())))
}

/// What one Job's box holds that is not words: its files, and the picks Fleet has not confirmed.
#[derive(Default)]
pub(super) struct JobBox {
    pub files: Vec<Attached>,
    /// Sketches drawn for this message and waiting to go.
    pub drawn: Vec<crate::sketch::DrawnSketch>,
    pub mode: Option<SessionMode>,
    pub model: Option<Option<String>>,
    pub effort: Option<Option<String>>,
    /// The agent CLI picked for the next turn, where it differs from the Job's.
    pub harness: Option<String>,
}

/// What the box has read from Fleet that is not about one Job.
#[derive(Default)]
pub(super) struct Catalog {
    pub models: Option<ModelChoices>,
    pub models_asked: bool,
    /// Fleet's settings stamp when the models were last asked for: it goes up when they change.
    pub models_stamp: u64,
    pub issues: HashMap<String, Vec<ipc::TrackedIssue>>,
    pub issues_asked: HashSet<String>,
    /// Each project's features, by project id, as `@` offers them, and the projects asked for.
    pub features: HashMap<String, Vec<super::offer::Featured>>,
    pub features_asked: HashSet<String>,
    /// The design catalogue's components and patterns, by the repository's id, as `@` offers them, and the repositories asked for.
    pub design: HashMap<String, Vec<super::offer::Designed>>,
    pub design_asked: HashSet<String>,
    /// Each project's live sketches, drafts and pages across its Jobs, newest first, and the projects being read.
    pub artifacts: HashMap<String, Vec<ipc::ProjectArtifact>>,
    pub artifacts_asked: HashSet<String>,
    /// The last file search answered, and the query it answered.
    pub files: Option<(String, Vec<String>)>,
    /// The repository's files on mock data, narrowed as Fleet narrows them.
    pub mock_files: Vec<String>,
    /// What a mock helper says when Talk is pressed in each Job, by Job id.
    pub scripts: HashMap<String, crate::voice::Script>,
}

/// A menu or picker open over the box, and the subscriptions that keep it answering.
pub(super) struct Popup {
    pub view: AnyView,
    pub _subs: Vec<Subscription>,
}

pub(super) struct Composer {
    pub input: Entity<TextareaState>,
    /// The box's frame, so the keys can tell whether the box was drawn.
    pub frame: FocusHandle,
    drafts: Drafts,
    /// The box is being set to a draft, which is not the person typing.
    pub setting: bool,
    keeping: Option<Task<()>>,
    pub next_key: u64,
    pub offer: Option<Offer>,
    pub lookup: Option<Task<()>>,
    pub catalog: Catalog,
    pub boxes: HashMap<SharedString, JobBox>,
    pub popup: Option<Popup>,
    pub quick: Quick,
    /// The Aa button's focus, where keys return when its panel is put away.
    pub aa: FocusHandle,
    /// The thread look the rows were last measured for.
    pub thread_drawn: Option<super::quick::Thread>,
    pub talk: super::talk::Talk,
    /// The ⌘ key is down, so Send draws its key.
    cmd: bool,
    /// The send, by its key, that Send now's key made: once Fleet has the words behind the turn, the turn is cut off.
    cut_after: Option<u64>,
}

impl Composer {
    pub fn box_of(&mut self, id: &SharedString) -> &mut JobBox {
        self.boxes.entry(id.clone()).or_default()
    }

    pub fn files_of(&self, id: &str) -> &[Attached] {
        self.boxes.get(id).map_or(&[], |one| one.files.as_slice())
    }

    /// The box holds something besides words: a file, or a sketch waiting to go.
    pub fn holds(&self, id: &str) -> bool {
        self.boxes.get(id).is_some_and(|one| !one.files.is_empty() || !one.drawn.is_empty())
    }
}

/// The box, and the subscriptions that keep its parts answering.
pub(super) fn build(remember: bool, window: &mut Window, cx: &mut Context<JobView>) -> (Composer, Vec<Subscription>) {
    let input = cx.new(|cx| TextareaState::new(window, cx).auto_grow(1, 8).submit_on_enter(true));
    let mut subs = Vec::new();
    subs.push(cx.subscribe_in(&input, window, |this, _, event: &InputEvent, window, cx| this.box_event(event, window, cx)));
    subs.push(cx.observe_window_bounds(window, |this, window, cx| this.fit_box(window, cx)));
    let composer = Composer {
        input,
        frame: cx.focus_handle(),
        drafts: Drafts::read(remember),
        setting: false,
        keeping: None,
        next_key: 0,
        offer: None,
        lookup: None,
        catalog: Catalog::default(),
        boxes: HashMap::new(),
        popup: None,
        quick: Quick::default(),
        aa: cx.focus_handle().tab_stop(true),
        thread_drawn: None,
        talk: super::talk::Talk::default(),
        cmd: false,
        cut_after: None,
    };
    (composer, subs)
}

pub(crate) fn encoded_files(files: Vec<Attached>) -> Vec<SessionUpload> {
    let engine = base64::engine::general_purpose::STANDARD;
    files.into_iter().map(|one| SessionUpload { name: one.name, media_type: one.media_type, data: engine.encode(one.bytes.as_slice()) }).collect()
}

/// A picture tile's width at height `tall`: the picture's own shape, kept between `least` and `most`.
/// A picture whose size cannot be read takes the widest.
fn thumb_width(natural: Option<(u32, u32)>, tall: f32, least: f32, most: f32) -> f32 {
    natural.filter(|(w, h)| *w > 0 && *h > 0).map_or(most, |(w, h)| (tall * w as f32 / h as f32).clamp(least, most))
}

/// What is attached, as tiles in a row above the words: a picture shows itself, any other file its name and kind.
/// `remove` makes each tile's Remove press; `more` are tiles the caller draws itself.
pub(crate) fn tray(files: &[Attached], more: Vec<AnyElement>, look: &Look, remove: impl Fn(u64) -> Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>) -> AnyElement {
    let tiles = files.iter().map(|one| {
        let key = one.key;
        let name: SharedString = one.name.clone().into();
        let remove = labelled(
            icon_button(look, "remove-file", "trash", format!("Remove {}", one.name).into(), false, false)
                .absolute()
                .top(look.length(token::SPACE_1))
                .right(look.length(token::SPACE_1))
                .size(look.length(token::SPACE_6))
                .rounded_full()
                .bg(look.color(token::BG_OVERLAY))
                .on_click(remove(key)),
            Role::Button,
            format!("Remove {}", one.name),
        );
        let body = match &one.preview {
            Some(image) => {
                // A picture's tile takes its width from the picture's own shape: an img given only a
                // height lays out with no width, and the tile drew as an empty grey box.
                let tall = f32::from(look.length(token::SPACE_12) + look.length(token::SPACE_4));
                let least = f32::from(look.length(token::SPACE_12));
                let wide = thumb_width(super::pictures::natural_size(&one.bytes), tall, least, least * 2.7);
                div().h_full().w(gpui::px(wide)).child(img(image.clone()).size_full().object_fit(gpui::ObjectFit::Cover)).into_any_element()
            }
            None => div()
                .size_full()
                .flex()
                .flex_col()
                .justify_between()
                .px(look.length(token::SPACE_3))
                .py(look.length(token::SPACE_2))
                .child(div().text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_XS)).text_color(look.color(token::FG_DEFAULT)).overflow_hidden().child(name.clone()))
                .child(
                    div()
                        .text_size(look.length(token::TEXT_2XS))
                        .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                        .text_color(look.color(token::FG_SUBTLE))
                        .child(one.kind()),
                )
                .into_any_element(),
        };
        labelled(
            div()
                .id(SharedString::from(format!("file-{key}")))
                .relative()
                .flex_none()
                .h(look.length(token::SPACE_12) + look.length(token::SPACE_4))
                .when(one.preview.is_none(), |tile| tile.w(look.length(token::SPACE_12) * 3.))
                .overflow_hidden()
                .rounded(look.length(token::RADIUS_MD))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_SUBTLE))
                .bg(look.color(token::BG_RAISED))
                .child(body)
                .child(remove)
                .tooltip(tip(name.clone())),
            Role::ListItem,
            name,
        )
    });
    labelled(
        div().id("tray").flex().gap(look.length(token::SPACE_2)).px(look.length(token::SPACE_4)).pt(look.length(token::SPACE_3)).overflow_x_scroll().children(tiles).children(more),
        Role::Group,
        "Attached",
    )
    .into_any_element()
}

/// What a paste carries that is not words: pictures and files as they are, a long text as a file, and paths to read.
#[derive(Default)]
pub(crate) struct Clipped {
    pub files: Vec<(String, String, Vec<u8>)>,
    pub paths: Vec<PathBuf>,
}

impl Clipped {
    pub fn taken(&self) -> bool {
        !self.files.is_empty() || !self.paths.is_empty()
    }
}

/// A paste with a picture or files on the clipboard attaches them; a long text becomes a file named by `snippet`.
pub(crate) fn clipped(item: &ClipboardItem, mut snippet: impl FnMut() -> u64) -> Clipped {
    let mut taken = Clipped::default();
    for entry in item.entries() {
        match entry {
            ClipboardEntry::Image(image) => {
                let media_type = image.format.mime_type().to_string();
                let ext = media_type.rsplit('/').next().unwrap_or("png").to_string();
                taken.files.push((format!("Pasted file.{ext}"), media_type, image.bytes.clone()));
            }
            ClipboardEntry::ExternalPaths(paths) => taken.paths.extend(paths.paths().iter().cloned()),
            ClipboardEntry::String(text) if text.text().len() > LARGE_PASTE => {
                taken.files.push((format!("pasted-snippet-{}.txt", snippet()), "text/plain".into(), text.text().clone().into_bytes()));
            }
            ClipboardEntry::String(_) => {}
        }
    }
    taken
}

/// [`clipped`], with each snippet named by the next of a box's keys.
pub(crate) fn clipped_keyed(item: &ClipboardItem, next_key: &mut u64) -> Clipped {
    clipped(item, || {
        *next_key += 1;
        *next_key
    })
}

/// Files named by a drop or a paste are read off the main thread, and `add` takes each one as it arrives.
pub(crate) fn read_files<T: 'static>(paths: Vec<PathBuf>, cx: &mut Context<T>, add: impl Fn(&mut T, String, String, Vec<u8>, &mut Context<T>) + 'static) {
    cx.spawn(async move |this, cx| {
        for path in paths {
            let name = path.file_name().map(|name| name.to_string_lossy().to_string()).unwrap_or_else(|| "File".into());
            let read = cx.background_executor().spawn(async move { std::fs::read(&path) }).await;
            match read {
                Ok(bytes) => {
                    let _ = this.update(cx, |this, cx| {
                        let media_type = media_type_of(&name).to_string();
                        add(this, name, media_type, bytes, cx);
                    });
                }
                Err(why) => {
                    Note::warn("a file was not read for attaching").field("name", name).field("why", why.to_string()).emit();
                }
            }
        }
    })
    .detach();
}

/// Send as a bar draws it, with no press on it: a ghost while there is nothing to send, else the accent's ground.
/// `key_text` is the Command key held, which shows the key that sends.
pub(crate) fn send_face(look: &Look, nothing: bool, said: &'static str, key_text: bool) -> gpui::Stateful<gpui::Div> {
    div()
        .id("send")
        .flex_none()
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_2))
        .h(look.length(token::H_CONTROL_LG))
        .px(look.length(token::SPACE_4))
        .rounded(look.length(token::RADIUS_LG))
        .text_size(look.length(token::TEXT_SM))
        .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
        // With nothing to send it is a ghost: no ground, its words a step down.
        .when(nothing, |button| button.text_color(look.color(token::FG_SUBTLE)))
        .when(!nothing, |button| {
            button.bg(look.color(token::ACCENT)).text_color(look.color(token::TEXT_ON_ACCENT)).cursor_pointer().hover(|style| style.bg(look.color(token::ACCENT_HOVER)))
        })
        .child(svg().path(icon_path("send")).size(look.length(token::SPACE_3)).text_color(if nothing { look.color(token::FG_SUBTLE) } else { look.color(token::TEXT_ON_ACCENT) }))
        .child(said)
        .when(key_text, |button| button.child(div().text_color(look.color(token::TEXT_ON_ACCENT).opacity(0.7)).child("\u{2318}\u{21b5}")))
}

/// The words in a box: one text area whose chips are drawn as the Job's box draws them.
pub(crate) fn words_area(input: &Entity<TextareaState>, look: &Look, on_paste: impl Fn(&ClipboardItem, &mut Window, &mut App) -> bool + 'static) -> Textarea {
    let quote_bar = look.length(token::BORDER_WIDTH) * 2.;
    let (accent, gap, mono) = (look.color(token::ACCENT), look.length(token::SPACE_2), look.font_stack(token::FONT_MONO).into_iter().next());
    let tools = super::ask_tools::painted(look);
    Textarea::new(input)
        .appearance(false)
        .aria_label("Message")
        .on_paste(on_paste)
        .token(move |drawn, _, _| match format_of(drawn.token().id()) {
            // One of Armada's tools is tinted in its hue, its glyph in the hue and its whole edge a hairline of it.
            None => match super::offer::mention_of(drawn.token().id(), drawn.token().label()).and_then(|tag| {
                // A request's chip takes its tool's glyph and hue.
                let tool = match tag.kind {
                    ipc::TagKind::Tool => tag.id.as_str(),
                    ipc::TagKind::Request => super::ask_tools::API_CLIENT,
                    _ => return None,
                };
                tools.iter().find(|(id, ..)| *id == tool)
            }) {
                Some((_, glyph, hue)) => gpui_component::input::InputToken::new(drawn)
                    .icon(gpui_component::Icon::empty().path(crate::assets::icon_path(glyph)).text_color(*hue))
                    .bg(hue.opacity(0.16))
                    .border_color(hue.opacity(0.6))
                    .when(drawn.is_selected(), |chip| chip.bg(hue.opacity(0.32)).border_color(*hue))
                    .into_any_element(),
                None => gpui_component::input::InputToken::new(drawn).into_any_element(),
            },
            // A quote's marker is its accent edge; an item's is an accent bullet (`SessionComposer.css`).
            Some(Format::Quote) => div().h(drawn.line_height()).pr(gap).flex().child(div().w(quote_bar).h_full().bg(accent)).into_any_element(),
            Some(Format::Item) => div().h(drawn.line_height()).pr(gap).flex().items_center().text_color(accent).child("•").into_any_element(),
            Some(Format::Web(_)) => div().h(drawn.line_height()).flex().items_center().text_color(accent).child(drawn.token().label().clone()).into_any_element(),
            Some(Format::File(_)) => div()
                .h(drawn.line_height())
                .flex()
                .items_center()
                .text_color(accent)
                .when_some(mono.clone(), |path, mono| path.font_family(mono))
                .child(drawn.token().label().clone())
                .into_any_element(),
        })
        .on_token_click(|clicked, _, cx| {
            // A plain press places the caret; Cmd-press opens a web link (`onClick`).
            if let (Some(Format::Web(href)), true) = (format_of(clicked.token().id()), clicked.click().modifiers().platform) {
                cx.open_url(&href);
            }
        })
}

impl JobView {
    // ---- the words -----------------------------------------------------------------------

    /// What the box holds now: its words and chips.
    pub(super) fn kept(&self, cx: &App) -> Kept {
        let input = self.composer.input.read(cx);
        Kept {
            text: input.value().to_string(),
            tags: input
                .tokens()
                .iter()
                .map(|span| KeptTag {
                    start: span.range().start,
                    end: span.range().end,
                    id: span.token().id().to_string(),
                    label: span.token().label().to_string(),
                })
                .collect(),
        }
    }

    pub(super) fn set_box(&mut self, kept: &Kept, window: &mut Window, cx: &mut Context<Self>) {
        self.composer.setting = true;
        let content = kept.content();
        self.composer.input.update(cx, |input, cx| input.set_value(content, window, cx));
        self.composer.setting = false;
    }

    /// The words in the box are the shown Job's draft; they are written down after a pause, not on every key.
    pub(super) fn typed(&mut self, cx: &mut Context<Self>) {
        if self.composer.setting {
            return;
        }
        let Some(id) = self.box_key() else { return };
        let kept = self.kept(cx);
        if self.composer.drafts.set(&id, kept) {
            self.keep_soon(cx);
        }
        cx.notify();
    }

    /// Draw the box's markdown as it is typed: quotes, list items and links become format tokens over
    /// their own words (`format.rs`), and a quote or item marker no longer at a line's start is words again.
    fn draw_format(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.composer.setting {
            return;
        }
        super::format::draw(&self.composer.input.clone(), window, cx);
    }

    /// Enter in a quote or a list goes on with it or leaves it (`enterInBlock`). Returns whether it did;
    /// anywhere else the key is the box's own.
    fn enter_in_block(&mut self, shift: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !super::format::enter_in(&self.composer.input.clone(), shift, window, cx) {
            return false;
        }
        self.typed(cx);
        true
    }

    pub(super) fn typed_now(&mut self, cx: &mut Context<Self>) {
        self.composer.setting = false;
        self.typed(cx);
    }

    /// What the box said it did: typed words are kept and read for the lists over it, and a plain Enter sends.
    pub(super) fn box_event(&mut self, event: &InputEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            InputEvent::Change => {
                self.draw_format(window, cx);
                self.typed(cx);
                self.refresh_offer(window, cx);
            }
            // Shift+Enter puts a new line in the box, which the box has done; only a plain Enter sends. Enter
            // in a quote or a list was settled before the box saw it (`enter_in_block`).
            InputEvent::PressEnter { shift: false, .. } => self.send(window, cx),
            _ => {}
        }
    }

    /// Fold what is in the box into the shown Job's draft before it leaves the screen.
    pub(super) fn composer_leave(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.box_key() else { return };
        let kept = self.kept(cx);
        if self.composer.drafts.set(&id, kept) {
            self.keep_soon(cx);
        }
        // A report open on the Job leaving is put away; what was typed in it is kept.
        self.reporting = None;
        self.composer.offer = None;
        self.composer.popup = None;
        self.talk_leave();
    }

    /// The box takes the Job's own draft, and reads what the bar and the pickers need.
    pub(super) fn composer_enter(&mut self, to: Option<&SharedString>, window: &mut Window, cx: &mut Context<Self>) {
        let mut kept = to.map(|id| self.composer.drafts.get(id)).unwrap_or_default();
        if let Some(id) = to {
            // A held Job's first message is the box's first draft, once.
            kept = self.seed_start(id, kept, cx);
        }
        self.set_box(&kept, window, cx);
        self.box_asks(window, cx);
        if to.is_some() {
            self.want_models(cx);
            self.want_look(cx);
            self.fit_box(window, cx);
        }
        self.quick_follow(cx);
    }

    /// The words and chips kept under `key`.
    pub(super) fn draft_of(&self, key: &str) -> Kept {
        self.composer.drafts.get(key)
    }

    /// Keep words and chips under `key`, and write the drafts soon if that changed them.
    pub(super) fn keep_draft(&mut self, key: &str, kept: Kept, cx: &mut Context<Self>) {
        if self.composer.drafts.set(key, kept) {
            self.keep_soon(cx);
        }
    }

    /// The plain words kept under `key`: a Teach panel's, a review note's or a fork's, which carry no chips.
    pub(super) fn draft_words(&self, key: &str) -> String {
        self.composer.drafts.get(key).text
    }

    /// Keep plain words under `key`, or none to let them go, and write the drafts soon if that changed them.
    pub(super) fn keep_words(&mut self, key: &str, text: &str, cx: &mut Context<Self>) {
        if self.composer.drafts.set(key, Kept { text: text.to_string(), tags: Vec::new() }) {
            self.keep_soon(cx);
        }
    }

    /// Write the drafts 400 ms after the last change, off the main thread.
    fn keep_soon(&mut self, cx: &mut Context<Self>) {
        let Some((path, text)) = self.composer.drafts.encoded() else { return };
        // Held for a panic's hook and the quit to write, until the file holds it.
        crate::crash::hold(&path, text.clone());
        self.composer.keeping = Some(cx.spawn(async move |_, cx| {
            cx.background_executor().timer(Duration::from_millis(400)).await;
            cx.background_executor()
                .spawn(async move {
                    match crate::crash::write_atomic(&path, &text) {
                        Ok(()) => crate::crash::settle(&path, &text),
                        Err(why) => Note::warn("the drafts were not kept").field("why", why.to_string()).emit(),
                    }
                })
                .await;
        }));
    }

    /// The box grows to half the window and then scrolls (`SessionComposer.tsx:768`).
    pub(super) fn fit_box(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let look = cx.look();
        let line = look.length(token::SPACE_6);
        let half = window.viewport_size().height * 0.5;
        let rows = ((half / line) as usize).clamp(2, 40);
        self.composer.input.update(cx, |input, cx| input.set_auto_grow(1, rows, cx));
    }

    /// ⌥M: the caret goes in the box, from anywhere in the Job's view (`message_job`).
    pub fn to_composer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.shown.as_ref().is_some_and(|id| !self.closed(id, cx)) {
            self.composer.input.update(cx, |input, cx| input.focus(window, cx));
        }
    }

    /// Words go in the box as a quote, and the caret with them (Reply, `quoteIntoDraft`).
    pub(crate) fn quote(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let quoted: String = text
            .trim()
            .lines()
            .map(|line| if line.is_empty() { ">".to_string() } else { format!("> {line}") })
            .collect::<Vec<_>>()
            .join("\n");
        let held = self.kept(cx);
        let joined = if held.text.trim().is_empty() { format!("{quoted}\n\n") } else { format!("{}\n\n{quoted}\n\n", held.text) };
        let kept = Kept { text: joined, tags: held.tags };
        self.set_box(&kept, window, cx);
        self.composer.input.update(cx, |input, cx| {
            let end = input.value().len();
            input.set_selected_range(end..end, cx);
            input.focus(window, cx);
        });
        self.typed_now(cx);
    }

    /// A line half typed outside the box (the Aa panel's new quick reply) survives the panel closing, and the run.
    pub(super) fn keep_text(&mut self, key: &str, text: String, cx: &mut Context<Self>) {
        if self.composer.drafts.set(key, Kept { text, tags: Vec::new() }) {
            self.keep_soon(cx);
        }
    }

    pub(super) fn kept_text(&self, key: &str) -> String {
        self.composer.drafts.get(key).text
    }

    /// The box takes `kept` and the caret goes to its end, where Talk's words join.
    pub(super) fn set_words(&mut self, kept: Kept, window: &mut Window, cx: &mut Context<Self>) {
        self.set_box(&kept, window, cx);
        self.composer.input.update(cx, |input, cx| {
            let end = input.value().len();
            input.set_selected_range(end..end, cx);
        });
        self.typed_now(cx);
    }

    // ---- sending -------------------------------------------------------------------------

    /// Send what is in the box. A paused Job is asked about first.
    pub(super) fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.reporting.is_some() {
            return self.send_report(window, cx);
        }
        let Some(id) = self.shown.clone() else { return };
        if self.closed(&id, cx) || self.off_to(&id, MESSAGE, cx).is_some() {
            return;
        }
        // A held Job's first send begins it: the box is the first message.
        if self.held_card(&id, cx).is_some() {
            return self.begin_start(window, cx);
        }
        let kept = self.kept(cx);
        if self.opens_mcp(&id, &kept.text, cx) {
            return self.mcp_typed(&id, window, cx);
        }
        // The box answers a question from the sheet's Answer in words: the words go as the panel's box sends them.
        if let Some(item) = self.answering_row(&id, cx).map(|row| row.id.clone()) {
            if kept.text.trim().is_empty() {
                return;
            }
            // What the box holds beside words goes with them, as the panel's own box sends it.
            let extras = ipc::AnswerExtras {
                attachments: encoded_files(self.composer.files_of(&id).to_vec()),
                mentions: kept.tags.iter().filter_map(|tag| mention_of(&tag.id, &tag.label)).collect(),
            };
            self.composer.box_of(&id).files.clear();
            self.set_box(&Kept::default(), window, cx);
            if self.composer.drafts.set(&id, Kept::default()) {
                self.keep_soon(cx);
            }
            if let Some(dock) = self.dock_mut() {
                dock.answering = None;
            }
            self.answer_row_words(&item, super::format::sent_text(kept.text.trim()), extras, window, cx);
            self.to_composer(window, cx);
            return;
        }
        if kept.text.trim().is_empty() && !self.composer.holds(&id) {
            // Return in an empty box opens a question asked in pictures, as the band's Look and choose does.
            if self.pictured_front(&id, cx).is_some() {
                self.open_choose(window, cx);
            }
            return;
        }
        if self.paused(&id, cx) {
            let confirm = cx.new(|cx| {
                Confirm::new("Job is paused", &["Resuming takes a slot again. The note goes after."], ("", Vec::new()), "Resume and send", "Cancel", false, cx)
            });
            let job = id.clone();
            self.open_confirm(confirm, window, cx, move |this, window, cx| {
                this.head_act("resume", window, cx);
                this.deliver(job.clone(), None, window, cx);
            });
            return;
        }
        self.deliver(id, None, window, cx);
    }

    /// A quick line goes as it is, and the box keeps its draft.
    pub(super) fn send_line(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.shown.clone() else { return };
        if self.closed(&id, cx) || self.off_to(&id, MESSAGE, cx).is_some() || text.trim().is_empty() {
            return;
        }
        self.deliver(id, Some(text), window, cx);
    }

    /// The words are in the thread this frame; Fleet's row replaces them when it arrives, and a
    /// refusal leaves them there marked Not sent, with a Retry. `line` is a quick line sent beside the draft.
    fn deliver(&mut self, id: SharedString, line: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let (kept, files, drawn) = match &line {
            Some(text) => (Kept { text: text.clone(), tags: Vec::new() }, Vec::new(), Vec::new()),
            None => {
                let kept = self.kept(cx);
                let held = self.composer.box_of(&id);
                (kept, std::mem::take(&mut held.files), std::mem::take(&mut held.drawn))
            }
        };
        let text = super::format::sent_text(kept.text.trim());
        if text.is_empty() && files.is_empty() && drawn.is_empty() {
            return;
        }
        self.composer.next_key += 1;
        let key = self.composer.next_key;
        let seen = self.thread(&id, cx).map_or(0, |held| echoed(&held.items, &text));
        let mentions: Vec<SessionTag> = kept.tags.iter().filter_map(|tag| mention_of(&tag.id, &tag.label)).collect();
        // Each sketch goes as its picture and, by name, as the chip Fleet keeps on his row.
        let sketches: Vec<ipc::SentSketch> = drawn.iter().map(|one| ipc::SentSketch { id: one.id.clone(), title: one.title.clone() }).collect();
        if line.is_none() {
            self.set_box(&Kept::default(), window, cx);
            let key = self.box_key().unwrap_or_else(|| id.clone());
            if self.composer.drafts.set(&key, Kept::default()) {
                self.keep_soon(cx);
            }
            self.composer.offer = None;
        }
        self.claim_told(&id, window, cx);
        let refuse = self.fleet.is_none() && self.mock_refusals > 0;
        let page = self.pages.entry(id.clone()).or_insert_with(Page::new);
        page.refused = None;
        if refuse {
            // Mock data: this one Fleet does not take, so the walk shows Not sent and its Retry.
            self.mock_refusals -= 1;
            page.pending.push(Pending { key, text, seen, tags: mentions, body: None, failed: true });
            self.tell_not_sent(&id, "Fleet did not take it".into(), cx);
        } else {
            match self.fleet.clone() {
                Some(_) => {
                    page.pending.push(Pending { key, text: text.clone(), seen, tags: mentions.clone(), body: None, failed: false });
                    let job = id.clone();
                    let message = SendSessionMessage { session_id: Self::session_id(&id), text: text.clone(), attachments: Vec::new(), mentions, sketches };
                    cx.spawn_in(window, async move |this, cx| {
                        // A sketch goes as its picture, drawn off the main thread with the files' bytes (`uploadOfSketch`).
                        let uploads = cx
                            .background_executor()
                            .spawn(async move { encoded_files(files).into_iter().chain(drawn.iter().map(crate::sketch_png::upload)).collect::<Vec<_>>() })
                            .await;
                        let _ = this.update_in(cx, |this, window, cx| {
                            // To a first mate, the item in front of its card goes with the words, so Fleet stamps the talk.
                            let on_screen = this.mate_on_screen(&job, cx);
                            // What he writes next is for the first mate to sort again; an item he brought back stays only until then.
                            this.mate.back = None;
                            let body = SendSessionMessageBody { message: SendSessionMessage { attachments: uploads, ..message }, aim: None, on_screen };
                            let body = ipc::encode(&body);
                            if let (Ok(posted), Some(page)) = (&body, this.pages.get_mut(&job)) {
                                if let Some(one) = page.pending.iter_mut().find(|one| one.key == key) {
                                    one.body = Some(posted.clone());
                                }
                            }
                            this.send_pending(&job, key, body, window, cx);
                        });
                    })
                    .detach();
                }
                None => {
                    // A Job on a Mac asleep: the mock keeps the words, as Fleet does, and the Waits for card holds them.
                    let message = SendSessionMessage { session_id: Self::session_id(&id), text: text.clone(), attachments: Vec::new(), mentions: mentions.clone(), sketches: sketches.clone() };
                    if ipc::encode(&SendSessionMessageBody { message, aim: None, on_screen: None }).is_ok_and(|body| self.mock_keep(&id, MESSAGE, &body, cx)) {
                        self.pin(&id);
                        cx.notify();
                        return;
                    }
                    // His pictures are drawn from what he sent, as there is no Fleet to read them back from.
                    for one in files.iter().filter(|one| one.preview.is_some()) {
                        self.sent_picture(&id, &format!("file-{}", one.key), &one.media_type, &one.bytes, cx);
                    }
                    let sent = files
                        .iter()
                        .map(|one| SentFile { id: format!("file-{}", one.key), name: one.name.clone(), media_type: one.media_type.clone() })
                        .chain(drawn.iter().map(|one| SentFile { id: one.id.clone(), name: format!("{}.png", one.title), media_type: "image/png".into() }))
                        .collect();
                    self.mock_sent(&id, key, text, sent, mentions, sketches, None);
                }
            }
        }
        self.pin(&id);
        self.sync(&id, cx);
        cx.notify();
    }

    /// Mock data: Fleet's row for these words arrives at once.
    pub(super) fn mock_sent(&mut self, id: &SharedString, key: u64, text: String, files: Vec<SentFile>, tags: Vec<SessionTag>, sketches: Vec<ipc::SentSketch>, aside: Option<String>) {
        let at = ipc::Instant::carried(chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true));
        if let Some(held) = self.mock.get_mut(id.as_str()) {
            held.items.push(ThreadItem::Row {
                row: SessionRow::Message { id: format!("sent-{key}"), at, from: SessionVoice::You, text, files, tags, notice: None, queued: false, edited_at: None, aside, sketches, talk: None },
            });
            held.version += 1;
            let at = held.items.len() - 1;
            held.mark_dirty(at);
        }
    }

    /// Posts a held message; a refusal marks it Not sent, where Retry finds it.
    fn send_pending(&mut self, id: &SharedString, key: u64, body: Result<String, ipc::Unencodable>, window: &mut Window, cx: &mut Context<Self>) {
        let job = id.clone();
        let done: Done = Box::new(move |this, answer, window, cx| match answer {
            // Kept for a Mac asleep (202): the Waits for card holds it now, so the words leave the thread.
            Ok(bytes) if ipc::decode::<ipc::Queued>("Queued", &bytes).is_ok() => {
                if let Some(page) = this.pages.get_mut(&job) {
                    page.pending.retain(|one| one.key != key);
                }
                // A Mac asleep has no turn to cut off.
                if this.composer.cut_after == Some(key) {
                    this.composer.cut_after = None;
                }
                this.sync(&job, cx);
                cx.notify();
            }
            // Fleet has the words behind the turn, and Send now's key asked for the turn to go.
            Ok(_) => {
                if this.composer.cut_after.take() == Some(key) {
                    this.send_now(window, cx);
                }
            }
            Err(why) => {
                if this.composer.cut_after == Some(key) {
                    this.composer.cut_after = None;
                }
                this.not_sent(&job, key, why.into(), cx)
            }
        });
        self.post(MESSAGE.into(), body, window, cx, done);
    }

    /// A message of his waits behind the turn the Job is running, which Send now cuts off for it.
    pub(super) fn queued_behind(&self, id: &str, cx: &App) -> bool {
        // A queued message is at the tail until the agent reads it, so the last rows are all that is looked at.
        self.thread(id, cx).is_some_and(|held| {
            held.items.iter().rev().take(32).any(|item| matches!(item, ThreadItem::Row { row: SessionRow::Message { from: SessionVoice::You, queued: true, .. } }))
        })
    }

    /// Send now: the turn the Job is running is cut off, so the messages of his queued behind it go as the next turn. The
    /// Job's process and its background work go on (`POST /sessions/send_now`).
    pub(super) fn send_now(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.shown.clone() else { return };
        if self.closed(&id, cx) || self.off_to(&id, SEND_NOW, cx).is_some() {
            return;
        }
        if self.fleet.is_none() {
            // Mock data: the turn is cut off at once, and the agent has read his words.
            if let Some(held) = self.mock.get_mut(id.as_str()) {
                let mut taken = Vec::new();
                for (at, item) in held.items.iter_mut().enumerate() {
                    if let ThreadItem::Row { row: SessionRow::Message { from: SessionVoice::You, queued, .. } } = item {
                        if std::mem::take(queued) {
                            taken.push(at);
                        }
                    }
                }
                held.version += 1;
                for at in taken {
                    held.mark_dirty(at);
                }
            }
            self.sync(&id, cx);
            cx.notify();
            return;
        }
        let body = ipc::encode(&ipc::SendNow { session_id: Self::session_id(&id) });
        let job = id.clone();
        let done: Done = Box::new(move |this, answer, _, cx| {
            let Err(why) = answer else { return };
            let title = this.title_of(&job, cx).unwrap_or_else(|| "the Job".into());
            this.tell_failed(format!("Send now to {title} not sent"), format!("Send now to {title} not sent. {why}"), cx);
        });
        self.post(SEND_NOW.into(), body, window, cx, done);
    }

    /// Send now's key with the caret in the box: what is in it is sent, and the turn is cut off once Fleet has the words
    /// behind it. An empty box cuts the turn off for the message already waiting, and does nothing where none waits.
    fn send_and_cut(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.shown.clone() else { return };
        let before = self.composer.next_key;
        self.send(window, cx);
        if self.composer.next_key == before {
            if self.queued_behind(&id, cx) {
                self.send_now(window, cx);
            }
            return;
        }
        if self.fleet.is_none() {
            self.send_now(window, cx);
        } else {
            self.composer.cut_after = Some(self.composer.next_key);
        }
    }

    /// Fleet did not take the words: they stay in the thread marked Not sent, with a Retry, and its
    /// reason stands over the box. The box takes nothing back, so words he has moved on from stay out of it.
    fn not_sent(&mut self, id: &SharedString, key: u64, why: SharedString, cx: &mut Context<Self>) {
        if let Some(page) = self.pages.get_mut(id) {
            if let Some(one) = page.pending.iter_mut().find(|one| one.key == key) {
                one.failed = true;
            }
        }
        self.tell_not_sent(id, why, cx);
        self.sync(id, cx);
        cx.notify();
    }

    /// He is told in a toast, as Electron's `askToTell`; the box takes nothing back.
    fn tell_not_sent(&mut self, id: &SharedString, why: SharedString, cx: &mut Context<Self>) {
        let title = self.title_of(id, cx).unwrap_or_else(|| "the Job".into());
        match self.refused.take() {
            Some(refusal) => cx.defer(move |cx| crate::toasts::tell_refused(format!("Message to {title} not sent"), refusal, cx)),
            None => {
                let sentence = format!("Message to {title} not sent. {why}");
                cx.defer(move |cx| crate::toasts::tell(sentence, cx));
            }
        }
    }

    /// Retry: the same message again, as it first went (`outgoing.ts` `retry`).
    pub(super) fn retry(&mut self, id: &SharedString, key: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(page) = self.pages.get_mut(id) else { return };
        let Some(at) = page.pending.iter().position(|one| one.key == key && one.failed) else { return };
        page.refused = None;
        if self.fleet.is_none() {
            let one = page.pending.remove(at);
            self.mock_sent(id, key, one.text, Vec::new(), one.tags, Vec::new(), None);
        } else {
            let one = &mut page.pending[at];
            let Some(body) = one.body.clone() else { return };
            one.failed = false;
            self.send_pending(id, key, Ok(body), window, cx);
        }
        self.pin(id);
        self.sync(id, cx);
        cx.notify();
    }

    pub(super) fn delete_failed_message(&mut self, id: &SharedString, key: u64, cx: &mut Context<Self>) {
        let Some(page) = self.pages.get_mut(id) else { return };
        let Some(at) = page.pending.iter().position(|one| one.key == key && one.failed) else { return };
        page.pending.remove(at);
        self.sync(id, cx);
        cx.notify();
    }

    pub(super) fn on_act(&mut self, act: &crate::keymap::Act, window: &mut Window, cx: &mut Context<Self>) {
        if self.review_act(act, window, cx) {
            return;
        }
        if self.margin_act(act, window, cx) {
            return;
        }
        if act.is("needs_you") {
            self.needs_key(window, cx);
            return;
        }
        if self.judge_key_act(act, window, cx) {
            return;
        }
        if act.is("needs_you_fold") {
            self.toggle_needs(window, cx);
            return;
        }
        if act.is("thread_find") {
            self.open_find(window, cx);
            return;
        }
        if act.is("ask_for_tool") {
            self.open_tools(window, cx);
            return;
        }
        if (act.is("thread_find_next") || act.is("thread_find_previous")) && self.files_searching(window, cx) {
            self.files_search_step(if act.is("thread_find_next") { 1 } else { -1 }, cx);
            return;
        }
        if (act.is("thread_find_next") || act.is("thread_find_previous")) && self.finding() {
            self.find_step(if act.is("thread_find_next") { 1 } else { -1 }, cx);
            return;
        }
        // ⌥↑ is the act's first key, ⌥↓ its second.
        if act.is("thread_question") && self.step_question(if act.slot == 0 { -1 } else { 1 }, cx) {
            return;
        }
        let in_box = self.composer.input.read(cx).focus_handle(cx).contains_focused(window, cx);
        let thread_key = [keys::Which::Yes, keys::Which::Change, keys::Which::SendBack, keys::Which::No].into_iter().find(|which| act.is(which.act()));
        if let Some(which) = thread_key {
            self.thread_key(which, window, cx);
        } else if act.is("send_message") && in_box {
            // ⌘Enter sends from the box too.
            self.send(window, cx);
        } else if act.is("send_now") && in_box {
            self.send_and_cut(window, cx);
        } else if act.is("handoff_retry") && self.handoff_band_focused(window, cx) {
            self.retry_handoff(window, cx);
        } else if act.is("handoff_dispatch") && self.handoff_band_focused(window, cx) {
            self.dispatch_handoff_fix(window, cx);
        } else {
            cx.propagate();
        }
    }

    /// ⇧⌘1 to ⇧⌘9 put quick line n after the draft, unsent. ⌘1 to ⌘9 switch screens even from the box (his word, 10 Nov).
    pub(super) fn on_box_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.talk_key(event, window, cx) {
            cx.stop_propagation();
            return;
        }
        let keys = &event.keystroke;
        if self.tools_typed(keys, cx) {
            cx.stop_propagation();
            return;
        }
        if keys.modifiers.platform && keys.modifiers.shift && !keys.modifiers.alt && !keys.modifiers.control {
            if let Some(n) = keys.key.parse::<usize>().ok().filter(|n| (1..=9).contains(n)) {
                if self.press_quick(n - 1, true, window, cx) {
                    cx.stop_propagation();
                }
            }
        }
    }

    /// The keys the text box would take, which a list over it takes first.
    fn list_key(&mut self, key: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        if key == "escape" && self.talk_put_away(cx) {
            cx.stop_propagation();
        } else if self.offer_key(key, window, cx) {
            cx.stop_propagation();
        } else if key == "up" && self.reporting.is_none() && self.edit_last(window, cx) {
            // ↑ in an empty box edits the last message he sent.
            cx.stop_propagation();
        } else if key == "escape" && self.drop_answering(cx) {
            // Esc while the box answers a question makes it a plain message again.
            cx.stop_propagation();
        } else if key == "escape" && self.reporting.is_some() {
            // Esc puts the report away, as the dialog's Cancel does.
            self.close_report(window, cx);
            cx.stop_propagation();
        } else if key == "escape" {
            // Nothing over the box to put away: Esc gives the keys back to the list.
            let list = self.list.read(cx).focus_handle().clone();
            window.focus(&list, cx);
            cx.stop_propagation();
        }
    }

    // ---- attachments ---------------------------------------------------------------------

    /// Attach opens the Mac's own picker. On mock data there is none to answer, so it adds a sample.
    pub(super) fn attach(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.box_key() else { return };
        if self.fleet.is_none() {
            let bytes = b"fn main() {}\n".to_vec();
            self.add_file(&id, "sample.rs".into(), "text/plain".into(), bytes, cx);
            if let Some(picture) = super::pictures::mock_picture("Pasted file.png") {
                self.add_file(&id, "Pasted file.png".into(), "image/png".into(), picture, cx);
            }
            return;
        }
        pick_files(window, cx, |this, paths, cx| this.take_paths(paths, cx));
    }

    /// Files named by a drop or a paste are read off the main thread and attached to the Job in view.
    pub(super) fn take_paths(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        let Some(id) = self.box_key() else { return };
        read_files(paths, cx, move |this, name, media_type, bytes, cx| this.add_file(&id, name, media_type, bytes, cx));
    }

    fn add_file(&mut self, id: &SharedString, name: String, media_type: String, bytes: Vec<u8>, cx: &mut Context<Self>) {
        self.composer.next_key += 1;
        let key = self.composer.next_key;
        self.composer.box_of(id).files.push(attached(key, name, media_type, bytes));
        cx.notify();
    }

    fn remove_file(&mut self, key: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.box_key() else { return };
        self.composer.box_of(&id).files.retain(|one| one.key != key);
        // The caret goes back to the box where the chip was.
        self.composer.input.update(cx, |input, cx| input.focus(window, cx));
        cx.notify();
    }

    /// A paste with a picture or files on the clipboard attaches them; a long text becomes a file.
    fn paste(&mut self, item: &ClipboardItem, cx: &mut Context<Self>) -> bool {
        let Some(id) = self.box_key() else { return false };
        let taken = clipped_keyed(item, &mut self.composer.next_key);
        for (name, media_type, bytes) in taken.files.iter().cloned() {
            self.add_file(&id, name, media_type, bytes, cx);
        }
        let any = taken.taken();
        if !taken.paths.is_empty() {
            self.take_paths(taken.paths, cx);
        }
        any
    }

    // ---- pickers -------------------------------------------------------------------------

    pub(super) fn want_models(&mut self, cx: &mut Context<Self>) {
        if self.composer.catalog.models_asked || self.fleet.is_none() {
            return;
        }
        let Some(port) = self.port(cx) else { return };
        self.composer.catalog.models_asked = true;
        let stamp = self.composer.catalog.models_stamp;
        cx.spawn(async move |this, cx| {
            let answer = cx
                .background_executor()
                .spawn(async move {
                    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|why| why.to_string())?;
                    let (status, bytes) = runtime.block_on(crate::transport::get(port, "/models"))?;
                    if !(200..300).contains(&status) {
                        return Err(super::wire::reason(status, &bytes));
                    }
                    ipc::decode::<ModelChoices>("ModelChoices", &bytes).map_err(|why| why.to_string())
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                // Fleet's list moved while this was out, and it was asked again.
                if this.composer.catalog.models_stamp != stamp {
                    return;
                }
                match answer {
                    Ok(models) => this.composer.catalog.models = Some(models),
                    Err(_) => this.composer.catalog.models_asked = false,
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Fleet said its settings or its models changed: read the models again, the old ones drawn until they are in.
    pub(super) fn follow_models(&mut self, cx: &mut Context<Self>) {
        let Some(stamp) = self.fleet.as_ref().map(|fleet| fleet.read(cx).held().settings_stamp) else { return };
        if stamp == self.composer.catalog.models_stamp {
            return;
        }
        self.composer.catalog.models_stamp = stamp;
        self.composer.catalog.models_asked = false;
        // With no Job open the next one to open asks.
        if self.shown.is_some() {
            self.want_models(cx);
        }
    }

    /// The mode, model and effort the next turn runs on: what was just picked, else the record's.
    pub(super) fn tuning(&self, id: &str, cx: &App) -> (SessionMode, Option<String>, Option<String>) {
        let hosted = self.record(id, cx).and_then(|job| job.hosted.as_ref());
        let held = self.composer.boxes.get(id);
        let mode = held.and_then(|one| one.mode).or_else(|| hosted.map(|hosted| hosted.mode)).unwrap_or_default();
        let model = held.and_then(|one| one.model.clone()).unwrap_or_else(|| hosted.and_then(|hosted| hosted.model.clone()));
        let effort = held.and_then(|one| one.effort.clone()).unwrap_or_else(|| hosted.and_then(|hosted| hosted.effort.clone()));
        (mode, model, effort)
    }

    /// The agent CLI the next turn runs on: what was just picked, else the record's. `None` is the machine's own.
    pub(super) fn harness_of(&self, id: &str, cx: &App) -> Option<String> {
        let held = self.composer.boxes.get(id).and_then(|one| one.harness.clone());
        held.or_else(|| self.record(id, cx).and_then(|job| job.hosted.as_ref()).and_then(|hosted| hosted.harness.clone()))
    }

    pub(super) fn ask_tune(&mut self, id: SharedString, window: &mut Window, cx: &mut Context<Self>) {
        let (mode, model, effort) = self.tuning(&id, cx);
        // A tune names the harness it keeps: an absent one moves the Job back to the machine's own.
        let harness = self.harness_of(&id, cx);
        let body = ipc::encode(&TuneSession { harness, session_id: Self::session_id(&id), model, effort, mode });
        let job = id.clone();
        let done: Done = Box::new(move |this, answer, _, cx| {
            match answer {
                Ok(_) => {
                    // Fleet's record carries the pick now; the overlay is let go of a beat later.
                    if this.fleet.is_some() {
                        cx.spawn(async move |this, cx| {
                            cx.background_executor().timer(Duration::from_millis(2500)).await;
                            let _ = this.update(cx, |this, cx| {
                                if let Some(one) = this.composer.boxes.get_mut(&job) {
                                    (one.mode, one.model, one.effort, one.harness) = (None, None, None, None);
                                }
                                cx.notify();
                            });
                        })
                        .detach();
                    }
                }
                Err(why) => {
                    if let Some(one) = this.composer.boxes.get_mut(&job) {
                        (one.mode, one.model, one.effort, one.harness) = (None, None, None, None);
                    }
                    if let Some(page) = this.pages.get_mut(&job) {
                        page.refused = Some(why.into());
                    }
                }
            }
            cx.notify();
        });
        self.post("/sessions/tune".into(), body, window, cx, done);
    }

    fn mode_entries(&self, id: &str, cx: &App) -> Vec<Entry> {
        let (mode, ..) = self.tuning(id, cx);
        [(SessionMode::Ask, "ask", "Ask"), (SessionMode::Auto, "auto", "Auto"), (SessionMode::AcceptEdits, "accept_edits", "Accept edits"), (SessionMode::Plan, "plan", "Plan")]
            .into_iter()
            .map(|(one, key, label)| Entry::Choice { id: key, label: label.into(), on: one == mode })
            .collect()
    }

    pub(super) fn open_mode(&mut self, from_keys: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.shown.clone() else { return };
        let Some(at) = drawn(window, cx, Role::Button, "Permission mode").map(|bounds| bounds.origin) else { return };
        let entries = self.mode_entries(&id, cx);
        let back = window.focused(cx);
        let menu = cx.new(|cx| Dropdown::new("Permission mode", entries, at, Anchor::BottomLeft, from_keys, cx));
        let picked = cx.subscribe_in(&menu, window, move |this, _, picked: &Picked, window, cx| {
            let Picked::Entry { id: pick, .. } = picked;
            let mode = match *pick {
                "ask" => SessionMode::Ask,
                "accept_edits" => SessionMode::AcceptEdits,
                "plan" => SessionMode::Plan,
                _ => SessionMode::Auto,
            };
            if let Some(job) = this.shown.clone() {
                this.composer.box_of(&job).mode = Some(mode);
                this.ask_tune(job, window, cx);
            }
        });
        self.open_popup(menu, back, vec![picked], window, cx);
    }

    /// Open the Aa panel upward from its button.
    pub(super) fn open_aa(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(at) = drawn(window, cx, Role::Button, "Thread look").map(|bounds| bounds.origin) else { return };
        self.want_look(cx);
        let job = self.shown.clone();
        let view = cx.entity();
        let held = (self.composer.quick.panel().agent_name, self.kept_text("thread-look:new-line"), self.composer.quick.mock_whisper());
        let panel = cx.new(|cx| super::aa::Aa::new(view, job, at, held, true, window, cx));
        let back = Some(self.composer.aa.clone());
        self.open_popup(panel, back, Vec::new(), window, cx);
    }

    pub(super) fn open_tune(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.shown.clone() else { return };
        let Some(at) = drawn(window, cx, Role::Button, &self.tune_name(&id, cx)).map(|bounds| bounds.origin) else { return };
        let (_, model, effort) = self.tuning(&id, cx);
        let models = self.composer.catalog.models.as_ref();
        let (offered, default) = (models.map(|models| models.offered.clone()), models.map(|models| models.session.clone()).unwrap_or_default());
        let runs_on = models.map(|models| models.runs_on.clone()).unwrap_or_default();
        let harness = self.harness_of(&id, cx);
        let back = window.focused(cx);
        let picker = cx.new(|cx| TunePicker::new(offered, default, model, effort, at, cx).with_harnesses(runs_on, harness));
        let tuned = cx.subscribe_in(&picker, window, move |this, _, tuned: &Tuned, window, cx| {
            if let Some(job) = this.shown.clone() {
                let one = this.composer.box_of(&job);
                one.model = Some(tuned.model.clone());
                one.effort = Some(tuned.effort.clone());
                one.harness = tuned.harness.clone();
                this.ask_tune(job, window, cx);
            }
        });
        let install = cx.subscribe_in(&picker, window, |this, _, asked: &InstallAsked, window, cx| this.open_harness_setup(asked.harness.clone(), window, cx));
        self.open_popup(picker, back, vec![tuned, install], window, cx);
    }

    /// The install and sign-in sheet for a harness this Mac has not installed, in place of the menu it was asked from.
    pub(super) fn open_harness_setup(&mut self, harness: String, window: &mut Window, cx: &mut Context<Self>) {
        let back = Some(self.composer.input.read(cx).focus_handle(cx));
        let fleet = self.fleet.clone();
        let sheet = cx.new(|cx| crate::harness_setup::HarnessSetupSheet::new(harness, fleet, window, cx));
        // Set up on mock data: the menu finds the harness installed when it opens again.
        let done = cx.subscribe_in(&sheet, window, |this, _, done: &crate::harness_setup::SetUp, _, cx| {
            if let Some(one) = this.composer.catalog.models.as_mut().and_then(|models| models.runs_on.iter_mut().find(|one| one.name == done.harness)) {
                one.installed = true;
            }
            cx.notify();
        });
        self.open_popup(sheet, back, vec![done], window, cx);
    }

    /// Show a menu or picker over the box, give it the keys, and give them back where they were when it shuts.
    pub(super) fn open_popup<T: gpui::Render + gpui::EventEmitter<DismissEvent> + gpui::Focusable>(
        &mut self,
        view: Entity<T>,
        back: Option<FocusHandle>,
        mut subs: Vec<Subscription>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let dismissed = cx.subscribe_in(&view, window, move |this, _, _: &DismissEvent, window, cx| {
            this.composer.popup = None;
            let box_keys = this.composer.input.read(cx).focus_handle(cx);
            window.focus(back.as_ref().unwrap_or(&box_keys), cx);
            cx.notify();
        });
        subs.push(dismissed);
        let keys = gpui::Focusable::focus_handle(view.read(cx), cx);
        window.defer(cx, move |window, cx| window.focus(&keys, cx));
        self.composer.popup = Some(Popup { view: view.into(), _subs: subs });
        cx.notify();
    }

    fn tune_name(&self, id: &str, cx: &App) -> SharedString {
        let (_, model, effort) = self.tuning(id, cx);
        let models = self.composer.catalog.models.as_ref();
        let default = models.map(|models| models.session.as_str()).unwrap_or_default();
        let runs_on = models.map_or(&[][..], |models| models.runs_on.as_slice());
        let harness = self.harness_of(id, cx);
        agent_trigger(runs_on, harness.as_deref(), (models.map(|models| models.offered.as_slice()), default), model.as_deref(), effort.as_deref()).1.into()
    }

    // ---- drawing -------------------------------------------------------------------------

    /// A quiet text button on the bar: its words, a chevron, and a tooltip that says what it sets.
    fn bar_button(&self, look: &Look, id: &'static str, glyph: Option<&'static str>, said: SharedString, tooltip: SharedString, meter: Option<AnyElement>, narrow: bool, off: bool) -> gpui::Stateful<gpui::Div> {
        div()
            .id(id)
            // Send never shrinks; a menu gives up room first: its words truncate, then only its glyph and caret are left.
            .flex_shrink(1.)
            .min_w_0()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .h(look.length(token::H_CONTROL))
            .pl(look.length(token::SPACE_3))
            .pr(look.length(token::SPACE_2))
            // In a box under 400px its words are gone and its glyph stands in for them, as Electron's truncate to nothing there: its glyph and caret keep their room.
            .when(narrow, |button| {
                button.overflow_hidden().when(glyph.is_some(), |button| button.min_w(look.length(token::SPACE_1) * 3. + look.length(token::SPACE_4) * 2. + look.length(token::BORDER_WIDTH) * 2.)).gap(look.length(token::SPACE_1)).pl(look.length(token::SPACE_1)).pr(look.length(token::SPACE_1))
            })
            .rounded(look.length(token::RADIUS_MD))
            .text_size(look.length(token::TEXT_SM))
            // Off is --fg-subtle with no hover, never a lower opacity, as Classic's `[disabled]` draws it.
            .when(off, |button| button.cursor_default().text_color(look.color(token::FG_SUBTLE)))
            .when(!off, |button| {
                button.cursor_pointer().text_color(look.color(token::FG_MUTED)).hover(|style| style.bg(look.color(token::BG_HOVER)).text_color(look.color(token::FG_DEFAULT)))
            })
            .children(glyph.filter(|_| narrow).map(|name| svg().flex_none().path(icon_path(name)).size(look.length(token::SPACE_4)).text_color(look.color(token::FG_SUBTLE))))
            .children((!narrow).then(|| div().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().child(said)))
            .children(meter)
            .child(svg().flex_none().path(icon_path("chevron-down")).size(look.length(token::SPACE_4)).text_color(look.color(token::FG_SUBTLE)))
            .tooltip(tip(tooltip))
    }

    /// Send, as the box's bar draws it: off while there is nothing to send.
    pub(super) fn send_button(&self, nothing: bool, said: &'static str, window: &Window, cx: &Context<Self>) -> gpui::AnyElement {
        let look = cx.look();
        let off = self.off_shown_to(MESSAGE, cx);
        let nothing = nothing || off.is_some();
        labelled(
            send_face(look, nothing, said, window.modifiers().platform)
                .when(!nothing, |button| button.on_click(cx.listener(|this, _, window, cx| this.send(window, cx))))
                .when_some(off, |button, why| button.tooltip(tip(why))),
            Role::Button,
            said,
        )
        .into_any_element()
    }

    /// Send now, beside Send while a message of his waits behind the turn: a quiet button with the fast-forward glyph, its
    /// sentence and key in the tooltip. In a narrow box the glyph stands for the words.
    pub(super) fn send_now_button(&self, narrow: bool, cx: &Context<Self>) -> gpui::AnyElement {
        let look = cx.look();
        let off = self.off_shown_to(SEND_NOW, cx);
        let ring = look.edge(token::FOCUS_RING).map_or(look.color(token::ACCENT), |(_, colour)| colour);
        let tooltip: SharedString = match &off {
            Some(why) => why.clone(),
            None => format!("Cut the turn off so your message goes next ({})", crate::keymap::shown("send_now")).into(),
        };
        labelled(
            div()
                .id("send-now")
                .flex_none()
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .h(look.length(token::H_CONTROL_LG))
                .px(look.length(if narrow { token::SPACE_2 } else { token::SPACE_3 }))
                .rounded(look.length(token::RADIUS_LG))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_STRONG))
                .bg(look.color(token::BG_SUNKEN))
                .text_size(look.length(token::TEXT_SM))
                .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                .when(off.is_some(), |button| button.text_color(look.color(token::FG_SUBTLE)).cursor_default())
                .when(off.is_none(), |button| {
                    button
                        .text_color(look.color(token::FG_DEFAULT))
                        .cursor_pointer()
                        .hover(|style| style.bg(look.color(token::BG_HOVER)))
                        .focusable()
                        .tab_stop(true)
                        .focus_visible(move |style| style.border_color(ring))
                        .on_click(cx.listener(|this, _, window, cx| this.send_now(window, cx)))
                })
                .child(svg().flex_none().path(icon_path("fast-forward")).size(look.length(token::SPACE_3)).text_color(look.color(token::FG_MUTED)))
                .children((!narrow).then_some("Send now"))
                .tooltip(tip(tooltip)),
            Role::Button,
            "Send now",
        )
        .into_any_element()
    }

    pub(super) fn attach_button(&self, look: &Look, cx: &Context<Self>) -> gpui::AnyElement {
        let off = self.off_shown_to(MESSAGE, cx);
        attach_button(look, off, |button| button, cx, |this: &mut Self, window, cx| this.attach(window, cx))
    }

    /// The box's words: the one text box, with the keys a list over it takes first.
    pub(super) fn box_words(&self, look: &Look, cx: &Context<Self>) -> gpui::Stateful<gpui::Div> {
        div()
            .id("message")
            .key_context(crate::keymap::TEXT_BOX)
            .capture_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.on_box_key(event, window, cx)))
            .on_key_up(cx.listener(|this, event: &KeyUpEvent, _, cx| this.talk_key_up(event, cx)))
            .capture_action(cx.listener(|this, action: &Enter, window, cx| {
                if action.secondary {
                    return;
                }
                if !action.shift && this.offer_key("enter", window, cx) {
                    cx.stop_propagation();
                } else if this.enter_in_block(action.shift, window, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &MoveUp, window, cx| this.list_key("up", window, cx)))
            .capture_action(cx.listener(|this, _: &MoveDown, window, cx| this.list_key("down", window, cx)))
            .capture_action(cx.listener(|this, _: &MoveRight, window, cx| this.list_key("right", window, cx)))
            .capture_action(cx.listener(|this, _: &MoveLeft, window, cx| this.list_key("left", window, cx)))
            .capture_action(cx.listener(|this, _: &Backspace, window, cx| this.list_key("backspace", window, cx)))
            .capture_action(cx.listener(|this, _: &Escape, window, cx| this.list_key("escape", window, cx)))
            .capture_action(cx.listener(|this, _: &IndentInline, window, cx| this.list_key("tab", window, cx)))
            .px(look.length(token::SPACE_4))
            .py(look.length(token::SPACE_3))
            .text_size(look.length(token::TEXT_BASE))
            .text_color(look.color(token::FG_DEFAULT))
            .child({
                let view = cx.entity().downgrade();
                let off = self.off_shown_to(MESSAGE, cx);
                match off {
                    // A Job on another Mac takes no words: where the box is empty it says why, wrapped as the box is, since a
                    // placeholder runs on one line and is cut at the box's edge.
                    Some(why) if self.composer.input.read(cx).value().is_empty() => {
                        // It holds the box's focus, so the keys that were in the box stay in the window's tree.
                        let held = self.composer.input.read(cx).focus_handle(cx);
                        labelled(div().id("message-off").track_focus(&held).min_h(look.length(token::SPACE_6)).text_color(look.color(token::FG_SUBTLE)).child(why), Role::TextInput, "Message").into_any_element()
                    }
                    off => words_area(&self.composer.input, look, move |item, _, cx| view.update(cx, |this, cx| this.paste(item, cx)).unwrap_or(false))
                        .readonly(off.is_some())
                        .into_any_element(),
                }
            })
    }

    pub(super) fn render_tray(&self, id: &str, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let files = SharedString::from(id.to_string());
        if !self.composer.holds(&files) {
            return None;
        }
        let remove = |key: u64| -> Box<dyn Fn(&ClickEvent, &mut Window, &mut App)> {
            let this = cx.entity().downgrade();
            Box::new(move |_, window, cx| {
                let _ = this.update(cx, |this, cx| this.remove_file(key, window, cx));
            })
        };
        Some(tray(self.composer.files_of(&files), self.drawn_tiles(id, look, cx), look, remove))
    }

    /// The box and what hangs on it: refusal, hand-off band, quick bar, tray, words, bar and acts.
    pub(super) fn render_dock(&self, id: &SharedString, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let look = cx.look();
        let refused = self.pages.get(id).and_then(|page| page.refused.clone());
        let kept_empty = self.composer.input.read(cx).value().trim().is_empty();
        let holds = self.composer.holds(id);
        let nothing = kept_empty && !holds;
        let focused = self.composer.input.read(cx).focus_handle(cx).contains_focused(window, cx);
        let (mode, ..) = self.tuning(id, cx);
        let mode_said: SharedString = match mode {
            SessionMode::Ask => "Ask",
            SessionMode::Auto => "Auto",
            SessionMode::AcceptEdits => "Accept edits",
            SessionMode::Plan => "Plan",
        }
        .into();
        let mode_tip: SharedString = match mode {
            SessionMode::Ask => "Asks before it edits or runs anything",
            SessionMode::Auto => "Runs on its own, and asks before a push or anything destructive",
            SessionMode::AcceptEdits => "Edits files without asking, and asks before running a command",
            SessionMode::Plan => "Reads and plans, and changes nothing",
        }
        .into();
        let (_, model, effort) = self.tuning(id, cx);
        let models = self.composer.catalog.models.as_ref();
        let offered = models.map(|models| models.offered.as_slice());
        let default = models.map(|models| models.session.as_str()).unwrap_or_default();
        let runs_on = models.map_or(&[][..], |models| models.runs_on.as_slice());
        let harness = self.harness_of(id, cx);
        let (shown, tune_said) = agent_trigger(runs_on, harness.as_deref(), (offered, default), model.as_deref(), effort.as_deref());
        let (offered, default) = models_of(runs_on, harness.as_deref(), (offered, default));
        let (steps, lit) = effort_place(offered, &default, model.as_deref(), effort.as_deref());
        let meter = (steps > 0).then(|| effort_meter(look, steps, lit).into_any_element());
        let card = self.held_card(id, cx);
        // A held Job's Send reads Start, and works on an empty box where Fleet gave no first message.
        let (nothing, said) = match &card {
            Some(card) => ((kept_empty && !holds && card.has_message()) || card.starting(), "Start"),
            None => (nothing, "Send"),
        };
        let off = self.off_here(id, cx);
        let queued = self.queued_behind(id, cx);
        let send = self.send_button(nothing, said, window, cx);
        let attach = self.attach_button(look, cx);
        // The box, Needs you and the cards share one outer edge: the words' column and the bleed either side.
        let column = self.column(look) + super::bleed(look) * 2.;
        // The box narrower than 400px, as Electron's container query: the gaps close up and the menus give up their floor before Send does.
        let narrow = self.pane.is_some_and(|pane| (pane - look.length(token::SPACE_4) * 2.).min(column) < gpui::px(400.));
        let mode_button = labelled(
            // The permission picker is a select, as Electron's: a sunken well in a strong edge.
            self.bar_button(look, "mode", Some("zap"), mode_said, off.clone().unwrap_or(mode_tip), None, narrow, off.is_some())
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_STRONG))
                .bg(look.color(token::BG_SUNKEN))
                .when(off.is_none(), |button| {
                    button.text_color(look.color(token::FG_DEFAULT))
                })
                .when(off.is_none(), |button| {
                    button.on_click(cx.listener(|this, event: &ClickEvent, window, cx| {
                        this.open_mode(event.is_keyboard(), window, cx);
                    }))
                }),
            Role::Button,
            "Permission mode",
        );
        let tune_button = labelled(
            self.bar_button(look, "tune", None, shown.into(), off.clone().unwrap_or_else(|| "The agent, model and effort the next turn runs on".into()), meter, narrow, off.is_some())
                .when(off.is_none(), |button| button.on_click(cx.listener(|this, _, window, cx| this.open_tune(window, cx)))),
            Role::Button,
            tune_said,
        );
        // While a report is open the box is in its dialog; here the Job's draft stands as it was kept.
        let words = if self.reporting.is_some() {
            div()
                .id("message")
                .px(look.length(token::SPACE_4))
                .py(look.length(token::SPACE_3))
                .text_size(look.length(token::TEXT_BASE))
                .text_color(look.color(token::FG_DEFAULT))
                .min_h(look.length(token::SPACE_6))
                .child(SharedString::from(self.composer.drafts.get(id).text))
        } else {
            self.box_words(look, cx)
        };
        // Send never wraps, as Electron's: the menus give up room first and truncate.
        let bar = div()
            .flex()
            .items_center()
            .gap(look.length(if narrow { token::SPACE_1 } else { token::SPACE_2 }))
            .px(look.length(if narrow { token::SPACE_1 } else { token::SPACE_2 }))
            .py(look.length(token::SPACE_2))
            .border_t(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_SUBTLE));
        let bar = bar
            .child(mode_button)
            .child(tune_button)
            .child(self.tools_button(look, cx))
            .child(attach)
            .child(self.sketch_button(look, cx))
            .child(self.side_chat_button(look, cx))
            .children(self.render_live_pill(id, look.length(if narrow { token::SPACE_1 } else { token::SPACE_2 }), window, cx))
            .child(div().id("context-figure").flex_none().ml_auto())
            .child(self.render_talk(look, cx))
            .children(queued.then(|| self.send_now_button(narrow, cx)))
            .child(send);
        let popup = self.composer.popup.as_ref().map(|popup| popup.view.clone());
        let plan_line = self.plan_line(id, cx);
        let (plan_alone, plan_beside) = if self.todos(id, cx).is_empty() { (plan_line, None) } else { (None, plan_line) };
        let needs = self.render_needs(id, window.viewport_size().height, cx);
        let risen = needs.is_some() && self.needs_up(id, cx);
        div()
            .flex_none()
            .flex()
            .justify_center()
            .px(look.length(token::SPACE_4))
            .pb(look.length(token::SPACE_4))
            .on_modifiers_changed(cx.listener(|this, event: &ModifiersChangedEvent, _, cx| {
                this.composer.cmd = event.modifiers.platform;
                this.talk_modifiers(event, cx);
                cx.notify();
            }))
            .child(
                div()
                    .w_full()
                    .max_w(column)
                    .flex()
                    .flex_col()
                    .gap(look.length(token::SPACE_2))
                    .children(refused.map(|why| {
                        labelled(
                            div()
                                .id("refused")
                                .px(look.length(token::SPACE_3))
                                .text_size(look.length(token::TEXT_XS))
                                .line_height(look.length(token::LEADING_SM))
                                .text_color(look.color(token::STATUS_COMPLETED_FAILED))
                                .child(why),
                            Role::Status,
                            "Refused",
                        )
                    }))
                    .children(self.render_handoff_band(id, cx))
                    .children(lands_line(id, look, cx))
                    // The plan's line stands alone over the box, or at the end of the To do strip's head while a To do is open.
                    .children(plan_alone.map(|line| div().flex().text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_XS)).child(line)))
                    // Over the box, never over the thread: he can read and type while a To do is open.
                    .children(self.render_todo_strip(id, plan_beside, cx))
                    .child(labelled(
                        div()
                            .id("message-box")
                            .track_focus(&self.composer.frame)
                            .relative()
                            .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| this.take_paths(paths.paths().to_vec(), cx)))
                            .flex()
                            .flex_col()
                            .rounded(look.length(token::RADIUS_LG))
                            .border(look.length(token::BORDER_WIDTH))
                            .border_color(look.color(if needs.is_some() {
                                token::STEP_WAITING
                            } else if focused {
                                token::BORDER_DEFAULT
                            } else {
                                token::BORDER_SUBTLE
                            }))
                            // The band is the frame's top edge; a drawn one would cross the panel risen over it.
                            .when(needs.is_some(), |frame| frame.border_t(gpui::px(0.)))
                            .when(risen, |frame| frame.rounded_t(gpui::px(0.)))
                            .bg(look.color(token::BG_SUNKEN))
                            .children(card.as_ref().map(|card| self.start_strip(card, look, cx)))
                            .children(needs)
                            .children(self.render_look_row(id, look, cx))
                            .children(self.render_answering(id, look, cx))
                            .children(self.render_quick(id, look, window, cx))
                            .children(self.render_tray(id, look, cx))
                            // The @ list rises from just above the words, not from the frame's top, which the Needs you card can push far up.
                            .children(self.render_offer(look, cx).map(|list| div().relative().w_full().h(gpui::px(0.)).child(list)))
                            .child(labelled(words, Role::TextInput, if self.answering_row(id, cx).is_some() { "Answer in words" } else { "Message" }))
                            .child(bar),
                        Role::Group,
                        "Message box",
                    ))
                    .children(self.render_toolbelt(id, cx))
                    .children(popup),
            )
            .into_any_element()
    }
}

/// How a New project's first Job lands, from the project's settings, on a line over its box.
fn lands_line(id: &str, look: &Look, cx: &App) -> Option<AnyElement> {
    let line = crate::new_project::lands(id, cx)?;
    let ink = look.color(token::KIND_DELIVERY);
    Some(
        labelled(
            div()
                .id("lands")
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_1) * 1.5)
                .px(look.length(token::SPACE_1))
                .text_size(look.length(token::TEXT_2XS))
                .line_height(look.length(token::LEADING_2XS))
                .text_color(ink)
                .child(gpui::svg().path(crate::assets::icon_path("git-merge")).size(look.length(token::SPACE_3)).flex_none().text_color(ink))
                .child(line.clone()),
            Role::Status,
            line,
        )
        .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::job_parts::drafts::read_drafts;

    #[test]
    fn a_pasted_pictures_tile_takes_the_pictures_shape_within_its_bounds() {
        assert_eq!(thumb_width(Some((1600, 1000)), 64.0, 48.0, 130.0), 102.4);
        assert_eq!(thumb_width(Some((400, 1000)), 64.0, 48.0, 130.0), 48.0);
        assert_eq!(thumb_width(Some((4000, 1000)), 64.0, 48.0, 130.0), 130.0);
        assert_eq!(thumb_width(None, 64.0, 48.0, 130.0), 130.0);
        assert_eq!(thumb_width(Some((0, 0)), 64.0, 48.0, 130.0), 130.0);
    }

    /// Fleet's list moves under a Bridge left open: an open Job's picker reads it again, with no restart.
    #[gpui::test]
    fn a_jobs_models_are_read_again_when_fleet_says_they_changed(cx: &mut gpui::TestAppContext) {
        use super::super::test_stage::{models_fleet, settings_changed, shown_within, staged};
        let (view, _, cx) = staged(cx);
        let (port, version) = models_fleet("Model 1");
        let fleet = view.read_with(cx, |view, _| view.fleet.clone()).expect("a connection");
        fleet.update(cx, |fleet, cx| fleet.connect_at(port, cx));
        // The stage plants a list; this Bridge asks for its own.
        view.update(cx, |view, cx| {
            view.composer.catalog = Catalog::default();
            view.want_models(cx);
        });
        let shown = |cx: &mut gpui::VisualTestContext| view.read_with(cx, |view, _| view.composer.catalog.models.as_ref().map(|read| read.offered[0].display.clone()));
        assert_eq!(shown_within(cx, "Model 1", shown).as_deref(), Some("Model 1"));

        *version.lock().unwrap() = "Model 2".into();
        settings_changed(&fleet, cx);
        assert_eq!(shown_within(cx, "Model 2", shown).as_deref(), Some("Model 2"));
    }

    fn kept(text: &str) -> Kept {
        Kept { text: text.into(), tags: Vec::new() }
    }

    #[test]
    fn the_composer_teach_and_fork_drafts_are_found_again_from_the_file_they_were_written_to() {
        let path = std::env::temp_dir().join(format!("armada-job-drafts-test-{}", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let mut drafts = Drafts { by_job: HashMap::new(), remember: true };
        drafts.set("job-1", kept("a reply\nover two lines"));
        drafts.set("teach:job-1", kept("remember this"));
        drafts.set("card:job-1:plan:note", kept("a note on a card"));
        // The write the store makes: whole or not at all, with no temp file left beside it.
        crate::crash::write_atomic(&path, &ipc::encode(&drafts.by_job).unwrap()).unwrap();
        assert_eq!(std::fs::read_dir(path.parent().unwrap()).unwrap().filter_map(Result::ok).filter(|one| one.file_name().to_string_lossy().starts_with(path.file_name().unwrap().to_str().unwrap()) && one.path() != path).count(), 0);

        let fresh = Drafts { by_job: read_drafts(&path), remember: true };
        assert_eq!(fresh.get("job-1").text, "a reply\nover two lines");
        assert_eq!(fresh.get("teach:job-1").text, "remember this");
        assert_eq!(fresh.get("card:job-1:plan:note").text, "a note on a card");
        assert_eq!(read_drafts(&path.with_extension("missing")), HashMap::new(), "no file is no drafts");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn the_composer_drafts_a_panic_would_lose_are_written_from_what_is_held() {
        let path = std::env::temp_dir().join(format!("armada-job-drafts-held-test-{}", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let mut drafts = Drafts { by_job: HashMap::new(), remember: true };
        drafts.set("job-1", kept("typed a moment ago"));
        let text = ipc::encode(&drafts.by_job).unwrap();
        crate::crash::hold(&path, text.clone());
        crate::crash::flush(false);
        assert_eq!(read_drafts(&path).get("job-1").map(|one| one.text.as_str()), Some("typed a moment ago"));
        crate::crash::settle(&path, &text);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_draft_is_set_cleared_and_only_a_change_asks_for_a_write() {
        let mut drafts = Drafts { by_job: HashMap::new(), remember: false };
        assert!(drafts.set("a", kept("words")));
        assert!(!drafts.set("a", kept("words")));
        assert_eq!(drafts.get("a").text, "words");
        assert!(drafts.set("a", kept("")));
        assert!(!drafts.set("a", kept("")));
        assert_eq!(drafts.get("a").text, "");
        assert!(drafts.encoded().is_none(), "mock data keeps nothing");
    }

    #[test]
    fn a_draft_keeps_its_chips_and_a_chip_that_no_longer_fits_the_text_is_dropped() {
        let tag = KeptTag { start: 4, end: 9, id: "issue\u{1f}33\u{1f}".into(), label: "#33".into() };
        let past = Kept { text: "see @#33 now".into(), tags: vec![KeptTag { end: 99, ..tag.clone() }] };
        assert_eq!(past.content().tokens().len(), 0, "the range is not in the text");
        let right = Kept { text: "see @#33 now".into(), tags: vec![KeptTag { start: 4, end: 8, ..tag }] };
        assert_eq!(right.content().tokens().len(), 1);
    }

    #[test]
    fn a_file_is_named_by_its_extension_in_capitals_and_typed_by_it() {
        let file = Attached { key: 1, name: "shot.png".into(), media_type: media_type_of("shot.png").into(), bytes: Arc::new(Vec::new()), preview: None };
        assert_eq!((file.kind().as_str(), file.media_type.as_str()), ("PNG", "image/png"));
        assert_eq!(media_type_of("notes"), "application/octet-stream");
    }

    #[test]
    fn an_upload_carries_its_bytes_as_base64() {
        let file = Attached { key: 1, name: "a.txt".into(), media_type: "text/plain".into(), bytes: Arc::new(b"hi".to_vec()), preview: None };
        assert_eq!(encoded_files(vec![file])[0].data, "aGk=");
    }
}
