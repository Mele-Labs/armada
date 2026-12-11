//! A pull request's files read whole, at its head or its base (`GET /pull_request_file_contents`): a file the
//! forge sent no patch for is drawn from its head, every line added where the file is new; a picture is drawn as
//! one, its base beside its head; a Markdown file's Preview draws its head as prose.

use std::rc::Rc;
use std::sync::Arc;

use gpui::{div, img, prelude::*, px, size, AnyElement, Context, FontWeight, Image, ImageFormat, ObjectFit, Role, SharedString, Size, Window};
use ipc::{PullRequestFile, PullRequestFileStatus, PullRequestSide, RepositoryFile};

use super::pr_panel::stand_ins;
use super::JobView;
use crate::diff;
use crate::labels::labelled;
use crate::look::{token, Look};
use crate::settings::rows::{segment, segment_track, Pick};

/// The sentence over a file drawn whole because the forge sent no diff for it.
pub(super) const WHOLE_SAID: &str = "The forge sent no diff for this file. These are its lines at the head.";
/// The sentence for a file read whole that holds nothing.
pub(super) const EMPTY_SAID: &str = "The file is empty.";

/// One file of a pull request read whole, at one side.
pub(super) enum Content {
    Reading,
    /// Its text, and where it stands in a diff's place, that text as one hunk.
    Text { text: Rc<str>, whole: Option<Rc<str>> },
    /// A picture, and its width and height where its header says them.
    Picture { image: Arc<Image>, natural: Option<Size<f32>> },
    /// Fleet's refusal, in its words.
    Refused(String),
}

/// Where a file read whole is kept: its pull request, side and path.
pub(super) fn content_key(key: &str, side: PullRequestSide, path: &str) -> String {
    let side = match side {
        PullRequestSide::Head => "head",
        PullRequestSide::Base => "base",
    };
    format!("{key}\0{side}\0{path}")
}

/// The picture formats Files draws a file as, by its path's ending.
pub(super) fn picture_format(path: &str) -> Option<ImageFormat> {
    Some(match path.rsplit_once('.')?.1.to_ascii_lowercase().as_str() {
        "png" => ImageFormat::Png,
        "jpg" | "jpeg" => ImageFormat::Jpeg,
        "gif" => ImageFormat::Gif,
        "webp" => ImageFormat::Webp,
        "svg" => ImageFormat::Svg,
        _ => return None,
    })
}

/// Whether Files offers a Preview of the file: Markdown, by its path's ending.
pub(super) fn is_markdown(path: &str) -> bool {
    path.rsplit_once('.').is_some_and(|(_, end)| end.eq_ignore_ascii_case("md") || end.eq_ignore_ascii_case("markdown"))
}

/// A picture's bytes as gpui draws them, read off the main thread: base64 decoded, its format from its type or else
/// its path, and its size from its header or its SVG.
fn picture_of(path: &str, bytes: &str, media_type: &str) -> Result<(Arc<Image>, Option<Size<f32>>), String> {
    use base64::Engine as _;
    let bytes = base64::engine::general_purpose::STANDARD.decode(bytes).map_err(|_| "The picture's bytes could not be read".to_string())?;
    let format = match media_type {
        "image/svg+xml" => Some(ImageFormat::Svg),
        other => super::pictures::format_of(other),
    }
    .or_else(|| picture_format(path))
    .ok_or_else(|| format!("Files draws no picture of type {media_type}"))?;
    let natural = match format {
        ImageFormat::Svg => resvg::usvg::Tree::from_data(&bytes, &resvg::usvg::Options::default()).ok().map(|tree| size(tree.size().width(), tree.size().height())),
        _ => super::pictures::natural_size(&bytes).map(|(w, h)| size(w as f32, h as f32)),
    };
    Ok((Arc::new(Image::from_bytes(format, bytes)), natural))
}

/// What one file read off the main thread lands as.
enum Landed {
    Text { text: String, patch: Option<String>, coloured: Option<super::pr_hues::Read> },
    Picture { image: Arc<Image>, natural: Option<Size<f32>> },
}

/// The widest and tallest a side of a picture is drawn in Files.
fn picture_most(look: &Look) -> Size<f32> {
    let unit = f32::from(look.length(token::SPACE_12));
    size(unit * 6., unit * 4.)
}

/// The query a side is asked by.
fn side_word(side: PullRequestSide) -> &'static str {
    match side {
        PullRequestSide::Head => "head",
        PullRequestSide::Base => "base",
    }
}

impl JobView {
    /// The open pull request's files read whole: a picture at each side it has, and a file the forge sent no patch for
    /// at the head. A file added has no base, and one removed no head.
    pub(super) fn want_pull_wholes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = self.pull_panel() else { return };
        let (Some(key), Some(page)) = (panel.patches_key(), panel.page()) else { return };
        let Some(Ok(patches)) = self.panes.patches.get(&key) else { return };
        let mut wanted: Vec<(String, PullRequestSide)> = Vec::new();
        for file in &page.files {
            let (head, base) = (file.status != PullRequestFileStatus::Removed, file.status != PullRequestFileStatus::Added);
            if picture_format(&file.path).is_some() {
                wanted.extend(base.then(|| (file.path.clone(), PullRequestSide::Base)));
                wanted.extend(head.then(|| (file.path.clone(), PullRequestSide::Head)));
            } else if head && patches.files.iter().any(|one| one.path == file.path && one.patch.is_none()) {
                wanted.push((file.path.clone(), PullRequestSide::Head));
            }
        }
        for (path, side) in wanted {
            self.want_pull_content(&key, &path, side, window, cx);
        }
    }

    /// `GET /pull_request_file_contents/:repository/:number?path=&side=`, once for each file and side; on mock data
    /// the mock's answer. A text file the forge sent no patch for is made one hunk too, its lines added where it is new.
    pub(super) fn want_pull_content(&mut self, key: &str, path: &str, side: PullRequestSide, window: &mut Window, cx: &mut Context<Self>) {
        let held = content_key(key, side, path);
        if self.panes.contents.contains_key(&held) {
            return;
        }
        let Some(panel) = self.pull_panel() else { return };
        let (Some(manifest), number) = (panel.pull.manifest.clone(), panel.pull.number) else { return };
        let unpatched = matches!(self.panes.patches.get(key), Some(Ok(patches)) if patches.files.iter().any(|one| one.path == path && one.patch.is_none()));
        let added = panel.page().and_then(|page| page.files.iter().find(|file| file.path == path)).is_some_and(|file| file.status == PullRequestFileStatus::Added);
        let whole = (side == PullRequestSide::Head && unpatched).then_some(added);
        self.panes.contents.insert(held.clone(), Content::Reading);
        if self.fleet.is_none() {
            let read = crate::data_source::get().pull_file_content(key, path, side).unwrap_or_else(|| Err("The forge did not answer for this file".to_string()));
            self.land_content(held, (key.to_string(), path.to_string()), read, whole, cx);
            return;
        }
        let at = (key.to_string(), path.to_string());
        let ask = format!("/pull_request_file_contents/{}/{number}?path={}&side={}", super::wire::encoded(&manifest), super::wire::encoded(path), side_word(side));
        self.get(
            ask,
            window,
            cx,
            Box::new(move |this, answer, _, cx| {
                let read = answer.and_then(|bytes| ipc::decode::<RepositoryFile>("RepositoryFile", &bytes).map_err(|why| why.to_string()));
                this.land_content(held, at, read, whole, cx);
            }),
        );
    }

    /// A file read whole comes in: its text, made into one hunk and coloured off the main thread where it stands in a
    /// diff's place. `at` is its pull request's key and its path.
    fn land_content(&mut self, held: String, at: (String, String), read: Result<RepositoryFile, String>, whole: Option<bool>, cx: &mut Context<Self>) {
        let (key, path) = at;
        let reading = cx.background_executor().spawn(async move {
            match read {
                Err(why) => Err(why),
                Ok(RepositoryFile::Text { text, .. }) => {
                    let patch = whole.map(|added| diff::whole_patch(&text, added));
                    let coloured = patch.clone().map(|patch| super::pr_hues::read(path, patch));
                    Ok(Landed::Text { text, patch, coloured })
                }
                Ok(RepositoryFile::Picture { bytes, media_type }) => picture_of(&path, &bytes, &media_type).map(|(image, natural)| Landed::Picture { image, natural }),
            }
        });
        let landed = held.clone();
        let task = cx.spawn(async move |this, cx| {
            let held = landed;
            let read = reading.await;
            let _ = this.update(cx, |this, cx| {
                let content = match read {
                    Ok(Landed::Text { text, patch, coloured }) => {
                        this.keep_coloured(&key, coloured.into_iter().collect());
                        Content::Text { text: text.into(), whole: patch.map(Into::into) }
                    }
                    Ok(Landed::Picture { image, natural }) => Content::Picture { image, natural },
                    Err(why) => Content::Refused(why),
                };
                this.panes.contents.insert(held.clone(), content);
                this.panes.reading.remove(&held);
                this.recount_files_search(cx);
                cx.notify();
            });
        });
        self.panes.reading.insert(held, task);
    }

    /// The file's text read whole at the head, as one hunk where the forge sent no patch: `None` until it is read.
    pub(super) fn whole_of(&self, key: &str, path: &str) -> Option<Rc<str>> {
        match self.panes.contents.get(&content_key(key, PullRequestSide::Head, path)) {
            Some(Content::Text { whole: Some(whole), .. }) => Some(whole.clone()),
            _ => None,
        }
    }

    /// The head's read of a file the forge sent no patch for, while it stands in the diff's place.
    pub(super) fn whole_read(&self, key: &str, path: &str) -> Option<&Content> {
        self.panes.contents.get(&content_key(key, PullRequestSide::Head, path))
    }

    /// A picture's body in Files: its base beside its head where it changed, the one side it has where it was added
    /// or removed. Each side is fitted inside the same box, never made larger, and stands as a box of its size while read.
    pub(super) fn pull_picture(&self, key: &str, file: &PullRequestFile, at: usize, look: &Look) -> AnyElement {
        let sides: Vec<PullRequestSide> = [
            (file.status != PullRequestFileStatus::Added).then_some(PullRequestSide::Base),
            (file.status != PullRequestFileStatus::Removed).then_some(PullRequestSide::Head),
        ]
        .into_iter()
        .flatten()
        .collect();
        let both = sides.len() > 1;
        let most = picture_most(look);
        let frame = |id: String| {
            div()
                .id(SharedString::from(id))
                .flex_none()
                .overflow_hidden()
                .rounded(look.length(token::RADIUS_MD))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_DEFAULT))
                .bg(look.color(token::BG_SUNKEN))
        };
        let columns = sides.into_iter().map(|side| {
            let word = side_word(side);
            let id = format!("pull-file-picture:{at}:{word}");
            let drawn = match self.panes.contents.get(&content_key(key, side, &file.path)) {
                Some(Content::Picture { image, natural }) => {
                    let shown = natural.map_or(most, |natural| super::pictures::fitted(natural, most));
                    labelled(frame(id).w(px(shown.width)).h(px(shown.height)).child(img(image.clone()).size_full().object_fit(ObjectFit::Contain)), Role::Image, format!("{} at the {word}", file.path)).into_any_element()
                }
                Some(Content::Refused(why)) => super::pr_files::quiet(look, why),
                Some(Content::Text { .. }) => super::pr_files::quiet(look, "The file is not a picture at this side"),
                None | Some(Content::Reading) => frame(id).w(px(most.width)).h(px(most.height)).into_any_element(),
            };
            // Base reads in the diff's removed hue and head in its added hue, as chips over each side.
            let (ground, ink, said) = match side {
                PullRequestSide::Base => (token::DIFF_DEL_BG, token::DIFF_DEL_FG, "Base"),
                PullRequestSide::Head => (token::DIFF_ADD_BG, token::DIFF_ADD_FG, "Head"),
            };
            let chip = both.then(|| {
                div()
                    .flex_none()
                    .px(look.length(token::SPACE_2))
                    .rounded_full()
                    .bg(look.color(ground))
                    .text_color(look.color(ink))
                    .text_size(look.length(token::TEXT_XS))
                    .line_height(look.length(token::LEADING_XS))
                    .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                    .child(said)
            });
            div().flex().flex_col().items_start().gap(look.length(token::SPACE_2)).children(chip).child(drawn)
        });
        div().flex().flex_wrap().items_start().gap(look.length(token::SPACE_4)).p(look.length(token::SPACE_3)).children(columns).into_any_element()
    }

    /// The two-way switch in a Markdown file's head: Diff draws its lines, Preview its head as prose.
    pub(super) fn preview_switch(&self, path: &str, at: usize, previewing: bool, look: &Look, cx: &Context<Self>) -> AnyElement {
        let mut track = segment_track(look, SharedString::from(format!("pull-file-shown:{at}")));
        for (said, preview) in [("Diff", false), ("Preview", true)] {
            let on = previewing == preview;
            let path = path.to_string();
            let one = segment(look, SharedString::from(format!("pull-file-shown:{at}:{said}")), said.into(), if on { Pick::Set } else { Pick::No }, false)
                .aria_toggled(if on { gpui::Toggled::True } else { gpui::Toggled::False })
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.preview_pull_file(&path, preview, window, cx);
                }));
            track = track.child(labelled(one, Role::RadioButton, said));
        }
        labelled(track, Role::RadioGroup, format!("Show {path} as")).into_any_element()
    }

    /// Draw a Markdown file of the open pull request as its Preview, or as its diff again; its head is read the first
    /// time. The panel keeps which while it is open.
    pub(super) fn preview_pull_file(&mut self, path: &str, preview: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = self.pull_panel_mut() else { return };
        if preview {
            panel.previews.insert(path.to_string());
        } else {
            panel.previews.remove(path);
        }
        if let Some(key) = panel.patches_key().filter(|_| preview) {
            self.want_pull_content(&key, path, PullRequestSide::Head, window, cx);
        }
        // A Preview draws no lines, so its matches in them go, and come back with the diff.
        self.recount_files_search(cx);
        cx.notify();
    }

    /// A Markdown file's Preview: its head drawn as the panel draws a description.
    pub(super) fn pull_preview(&self, key: &str, path: &str, at: usize, look: &Look, cx: &Context<Self>) -> AnyElement {
        let drawn = match self.panes.contents.get(&content_key(key, PullRequestSide::Head, path)) {
            Some(Content::Text { text, .. }) => self.pull_prose(format!("pull-file-preview:{at}"), text, look, cx),
            Some(Content::Refused(why)) => super::pr_files::quiet(look, why),
            Some(Content::Picture { .. }) => super::pr_files::quiet(look, "The file is a picture"),
            None | Some(Content::Reading) => stand_ins(look, &format!("pull-file-preview-reading:{at}"), &[0.6, 0.9, 0.8, 0.7]),
        };
        labelled(div().id(SharedString::from(format!("pull-file-preview:{at}"))).p(look.length(token::SPACE_4)).child(drawn), Role::Article, format!("Preview of {path}")).into_any_element()
    }
}
