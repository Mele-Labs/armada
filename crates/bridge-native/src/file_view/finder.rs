//! The finder: one field over every window, fuzzy over the files of every repository of the project in front. A path
//! led by `/` or `~` is a file anywhere on this Mac. Return opens the row, Esc gives the keys back. Drawn as the
//! command palette is (`crate::palette`), so the two read as one family.

use gpui::{
    anchored, deferred, div, list, prelude::*, px, svg, Anchor, AnyElement, App, Context, Entity, FocusHandle, FontWeight, Hsla, Keystroke, ListAlignment, ListState, MouseButton, Render, Role,
    SharedString, Subscription, Task, Window,
};
use gpui_component::input::{Input, InputEvent, InputState};

use super::files::{self, Repository, Root};
use crate::assets::icon_path;
use crate::labels::labelled;
use crate::look::{token, ActiveLook, Look};

const SEARCH: &str = "Find a file";
/// Rows drawn as placeholders while the files are read.
const LOADING_ROWS: usize = 6;

/// A file of a repository, as the finder lists it.
struct Found {
    /// Which of the finder's repositories it is in.
    repository: usize,
    path: String,
    /// The path in lower case, which typed letters are matched against.
    folded: String,
}

/// A row: a file found, with where its letters matched; or the typed path, on this Mac.
enum Row {
    File { at: usize, lit: Vec<usize> },
    Mac(String),
}

pub struct Finder {
    query: Entity<InputState>,
    _typed: Subscription,
    keys: Option<Subscription>,
    focus: FocusHandle,
    back: Option<FocusHandle>,
    /// None until the repositories are read.
    repositories: Option<Vec<Repository>>,
    /// The files answered for the field's text; None until the first answer.
    files: Option<Vec<Found>>,
    rows: Vec<Row>,
    lines: Option<(u32, u32)>,
    state: ListState,
    cursor: usize,
    _load: Task<()>,
    _search: Task<()>,
}

impl Finder {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let back = window.focused(cx);
        let query = cx.new(|cx| InputState::new(window, cx).placeholder("File name, or a path on this Mac"));
        let typed = cx.subscribe_in(&query, window, |this, query, event: &InputEvent, _, cx| {
            if matches!(event, InputEvent::Change) {
                let text = query.read(cx).value().to_string();
                this.relist(&text, cx);
            }
        });
        query.update(cx, |query, cx| query.focus(window, cx));
        // The project in front names the repositories; with none, the window's lone repository, else every one.
        let bar = crate::titlebar::live(cx);
        let project = bar.as_ref().and_then(|bar| bar.read(cx).face.scoped_project().map(str::to_string));
        let lone = bar.as_ref().and_then(|bar| bar.read(cx).face.lone_repository().map(str::to_string));
        let source = files::source(cx);
        let load = cx.spawn_in(window, async move |this, cx| {
            let repositories = cx.background_executor().spawn(async move { source.repositories(project.as_deref(), lone.as_deref()) }).await;
            let _ = this.update(cx, |this, cx| {
                this.repositories = Some(repositories);
                let text = this.query.read(cx).value().to_string();
                this.relist(&text, cx);
            });
        });
        let (me, here) = (cx.entity().downgrade(), window.window_handle().window_id());
        let keys = cx.intercept_keystrokes(move |event, window, cx| {
            if window.window_handle().window_id() != here {
                return;
            }
            let Some(me) = me.upgrade() else { return };
            if me.update(cx, |finder, cx| finder.on_keystroke(&event.keystroke, window, cx)) {
                cx.stop_propagation();
            }
        });
        Finder {
            query,
            _typed: typed,
            keys: Some(keys),
            focus: cx.focus_handle(),
            back,
            repositories: None,
            files: None,
            rows: Vec::new(),
            lines: None,
            state: ListState::new(0, ListAlignment::Top, px(200.)),
            cursor: 0,
            _load: load,
            _search: Task::ready(()),
        }
    }

    fn listed(&self) -> &[Repository] {
        self.repositories.as_deref().unwrap_or_default()
    }

    pub fn holds_keys(&self, _window: &Window, _cx: &App) -> bool {
        self.keys.is_some()
    }

    /// Ask each repository for the field's text, off the main thread; the typed path on this Mac is its own row.
    fn relist(&mut self, text: &str, cx: &mut Context<Self>) {
        let (typed, lines) = super::parse_lines(text.trim());
        self.lines = lines;
        if typed.starts_with('/') || typed.starts_with('~') {
            self._search = Task::ready(());
            self.show(vec![Row::Mac(typed.to_string())], cx);
            return;
        }
        // The repositories' read asks for the field's text once it is done.
        let Some(repositories) = &self.repositories else { return };
        let ids: Vec<String> = repositories.iter().map(|one| one.id.clone()).collect();
        let (source, asked, typed) = (files::source(cx), text.to_string(), typed.to_string());
        self._search = cx.spawn(async move |this, cx| {
            let wanted = typed.clone();
            let found = cx.background_executor().spawn(async move { merged(ids.iter().map(|id| source.find(id, &wanted)).collect()) }).await;
            let _ = this.update(cx, |this, cx| {
                // An answer to text he has since changed is dropped; the answer to what the field holds follows it.
                if this.query.read(cx).value().to_string() != asked {
                    return;
                }
                let rows = ranked(&typed, &found);
                this.files = Some(found);
                this.show(rows, cx);
            });
        });
    }

    fn show(&mut self, rows: Vec<Row>, cx: &mut Context<Self>) {
        self.rows = rows;
        self.cursor = 0;
        self.state.reset(self.rows.len());
        self.state.scroll_to_reveal_item(0);
        cx.notify();
    }

    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        if self.rows.is_empty() {
            return;
        }
        self.cursor = (self.cursor as isize + by).clamp(0, self.rows.len() as isize - 1) as usize;
        self.state.scroll_to_reveal_item(self.cursor);
        cx.notify();
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.keys = None;
        if let Some(back) = self.back.take() {
            window.focus(&back, cx);
        }
        super::finder_closed(window, cx);
    }

    /// Open the row under the cursor where the finder says: a tab of the Job in front, else over the place.
    fn enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (root, path) = match self.rows.get(self.cursor) {
            Some(Row::File { at, .. }) => {
                let Some(found) = self.files.as_ref().and_then(|files| files.get(*at)) else { return };
                (Root::Repository(self.listed()[found.repository].id.clone()), found.path.clone())
            }
            Some(Row::Mac(path)) => (Root::Mac, path.clone()),
            None => return,
        };
        let lines = self.lines;
        self.close(window, cx);
        let placement = super::placement_now(cx);
        super::open(root, &path, lines, placement, window, cx);
    }

    fn on_keystroke(&mut self, keystroke: &Keystroke, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.keys.is_none() {
            return false;
        }
        let mods = keystroke.modifiers;
        match keystroke.key.as_str() {
            "escape" => self.close(window, cx),
            "down" => self.step(1, cx),
            "up" => self.step(-1, cx),
            "enter" => self.enter(window, cx),
            // ⌘P and ⌘O open the finder, which is already open.
            "p" | "o" if mods.platform && !mods.shift && !mods.alt && !mods.control => {}
            _ => return false,
        }
        true
    }

    fn render_row(&self, ix: usize, cx: &Context<Self>) -> AnyElement {
        let look = cx.look();
        let Some(row) = self.rows.get(ix) else { return div().into_any_element() };
        let on = ix == self.cursor;
        let several = self.listed().len() > 1;
        let (path, lit, repository, name) = match row {
            Row::File { at, lit } => {
                let Some(found) = self.files.as_ref().and_then(|files| files.get(*at)) else { return div().into_any_element() };
                let repository = &self.listed()[found.repository];
                let name = if several { format!("{}, {}", found.path, repository.name) } else { found.path.clone() };
                (found.path.clone(), lit.clone(), several.then_some(repository), name)
            }
            Row::Mac(path) => (path.clone(), Vec::new(), None, format!("{path}, on this Mac")),
        };
        let (icon, ink) = match row {
            Row::Mac(_) => ("laptop", look.color(token::FG_MUTED)),
            Row::File { .. } => {
                let (icon, hue) = super::kind_of(&path);
                (icon, look.color(hue))
            }
        };
        let chip = match (row, repository) {
            (Row::Mac(_), _) => Some(filled(look, "This Mac", look.color(token::FG_MUTED))),
            (_, Some(repository)) => Some(filled(look, &repository.name, look.color(crate::job_parts::boat::tint_of(&repository.id)))),
            _ => None,
        };
        let row = div()
            .id(SharedString::from(format!("finder-row:{ix}")))
            .w_full()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_3))
            .h(look.length(token::SPACE_8))
            .px(look.length(token::SPACE_3))
            .rounded(look.length(token::RADIUS_MD))
            .cursor_pointer()
            .text_size(look.length(token::TEXT_SM))
            .line_height(look.length(token::LEADING_SM))
            .text_color(look.color(token::FG_DEFAULT))
            .child(svg().path(icon_path(icon)).flex_none().size(look.length(token::SPACE_4)).text_color(ink))
            .child(div().flex_1().min_w_0().truncate().child(marked(&path, &lit, look)))
            // The repository sits in one column down the list, so the chips line up.
            .when(several || matches!(row, Row::Mac(_)), |row| row.child(div().flex_none().w(look.length(token::SPACE_12) * 2.5).flex().justify_end().children(chip)))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.cursor = ix;
                this.enter(window, cx);
            }));
        let row = if on { row.bg(look.color(token::SURFACE_ROW_SELECTED)) } else { row.hover(|style| style.bg(look.color(token::SURFACE_ROW_HOVER))) };
        labelled(row, Role::ListBoxOption, name).into_any_element()
    }
}

/// Each repository's answer as the finder's files, in the order of its repositories.
fn merged(answers: Vec<Vec<String>>) -> Vec<Found> {
    answers.into_iter().enumerate().flat_map(|(repository, paths)| paths.into_iter().map(move |path| Found { repository, folded: path.to_lowercase(), path })).collect()
}

/// The files that hold `typed`'s letters, best first across every repository, with where the letters matched.
fn ranked(typed: &str, files: &[Found]) -> Vec<Row> {
    let wanted = typed.to_lowercase();
    let mut scored: Vec<(u32, usize, Row)> = files
        .iter()
        .enumerate()
        .filter_map(|(at, found)| {
            // A file whose name holds the letters comes before one where only its folders do.
            let named = found.path.len() - super::name_of(&found.path).len();
            let (score, lit) = match crate::new_project::fuzzy(&wanted, &found.folded[named..]) {
                Some((score, lit)) => (score, lit.into_iter().map(|at| at + named).collect()),
                None => crate::new_project::fuzzy(&wanted, &found.folded).map(|(score, lit)| (score + 8, lit))?,
            };
            Some((score, at, Row::File { at, lit }))
        })
        .collect();
    if !wanted.is_empty() {
        scored.sort_by_key(|(score, at, _)| (*score, *at));
    }
    scored.into_iter().map(|(_, _, row)| row).collect()
}

/// A repository's name on a row: filled in its own hue.
fn filled(look: &Look, said: &str, hue: Hsla) -> gpui::Div {
    div()
        .flex_none()
        .max_w_full()
        .truncate()
        .px(look.length(token::SPACE_2))
        .rounded(look.length(token::RADIUS_SM))
        .bg(hue.opacity(0.16))
        .text_color(hue)
        .text_size(look.length(token::TEXT_2XS))
        .line_height(look.length(token::LEADING_XS))
        .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
        .child(SharedString::from(said.to_string()))
}

/// The path with its folders stepped down and the letters typed marked by weight.
fn marked(path: &str, lit: &[usize], look: &Look) -> gpui::StyledText {
    let name_at = path.len() - super::name_of(path).len();
    let folder = gpui::HighlightStyle { color: Some(look.color(token::FG_MUTED)), ..Default::default() };
    let typed = gpui::HighlightStyle { color: Some(look.color(token::FG_DEFAULT)), font_weight: Some(FontWeight(look.number(token::WEIGHT_HEADING))), ..Default::default() };
    let mut spans: Vec<(std::ops::Range<usize>, gpui::HighlightStyle)> = Vec::new();
    for (at, one) in path.char_indices() {
        let style = if lit.contains(&at) {
            Some(typed)
        } else if at < name_at {
            Some(folder)
        } else {
            None
        };
        let Some(style) = style else { continue };
        match spans.last_mut() {
            Some((range, held)) if range.end == at && *held == style => range.end = at + one.len_utf8(),
            _ => spans.push((at..at + one.len_utf8(), style)),
        }
    }
    gpui::StyledText::new(SharedString::from(path.to_string())).with_highlights(spans)
}

fn kbd(look: &Look, text: &'static str) -> gpui::Div {
    div()
        .flex_none()
        .flex()
        .items_center()
        .h(look.length(token::H_KBD))
        .px(look.length(token::SPACE_1))
        .rounded(look.length(token::RADIUS_SM))
        .border(look.length(token::BORDER_WIDTH))
        .border_b(look.length(token::BORDER_WIDTH) * 2.)
        .border_color(look.color(token::BORDER_DEFAULT))
        .bg(look.color(token::BG_RAISED))
        .text_color(look.color(token::FG_MUTED))
        .font_family(look.font_stack(token::FONT_MONO).into_iter().next().unwrap_or_default())
        .text_size(look.length(token::TEXT_2XS))
        .line_height(look.length(token::LEADING_2XS))
        .child(text)
}

impl Render for Finder {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = cx.look();
        let room = crate::room::of(window, cx);
        let viewport = room.size;
        let row = look.length(token::SPACE_8);
        let body = match &self.files {
            // Placeholder rows hold the list's shape while the files are read.
            None => labelled(
                div().id("finder-loading").flex().flex_col().children((0..LOADING_ROWS).map(|at| {
                    div().h(row).flex().items_center().gap(look.length(token::SPACE_3)).px(look.length(token::SPACE_3)).child(div().flex_none().size(look.length(token::SPACE_4)).rounded(look.length(token::RADIUS_SM)).bg(look.color(token::BG_HOVER))).child(
                        div().h(look.length(token::SPACE_3)).w(look.length(token::SPACE_12) * (3. + (at % 3) as f32)).rounded(look.length(token::RADIUS_SM)).bg(look.color(token::BG_HOVER)),
                    )
                })),
                Role::ProgressIndicator,
                "Reading the files",
            )
            .into_any_element(),
            Some(_) if self.rows.is_empty() => labelled(
                div().id("finder-empty").p(look.length(token::SPACE_4)).text_size(look.length(token::TEXT_SM)).line_height(look.length(token::LEADING_SM)).text_color(look.color(token::FG_MUTED)).child("No match"),
                Role::Alert,
                "No match",
            )
            .into_any_element(),
            Some(_) => list(self.state.clone(), cx.processor(|this, ix: usize, _window, cx| this.render_row(ix, cx))).size_full().into_any_element(),
        };
        let shown = match &self.files {
            None => LOADING_ROWS,
            Some(_) => self.rows.len().max(1),
        };
        let tall = (row * shown as f32 + look.length(token::SPACE_2) * 2.).min(look.length(token::PALETTE_MAX_HEIGHT));
        let wide = (look.length(token::PALETTE_WIDTH) * 1.2).min(viewport.width - look.length(token::SPACE_6));
        let boxed = labelled(
            div()
                .id("finder-box")
                .relative()
                .occlude()
                .w(wide)
                .flex()
                .flex_col()
                .overflow_hidden()
                .rounded(look.length(token::RADIUS_LG))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_HIGHLIGHT))
                .bg(look.color(token::BG_OVERLAY))
                .shadow(look.shadows(token::SHADOW_OVERLAY))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(look.length(token::SPACE_3))
                        .h(look.length(token::SPACE_12))
                        .px(look.length(token::SPACE_4))
                        .border_b(look.length(token::BORDER_WIDTH))
                        .border_color(look.color(token::BORDER_SUBTLE))
                        .child(svg().path(icon_path("search")).flex_none().size(look.length(token::SPACE_4)).text_color(look.color(token::FG_MUTED)))
                        .child(labelled(
                            div()
                                .id("finder-input")
                                .key_context(crate::keymap::TEXT_BOX)
                                .flex_1()
                                .text_size(look.length(token::TEXT_LG))
                                .line_height(look.length(token::LEADING_LG))
                                .child(Input::new(&self.query).appearance(false)),
                            Role::SearchInput,
                            SEARCH,
                        )),
                )
                .child(labelled(div().id("finder-list").flex_none().h(tall).p(look.length(token::SPACE_2)).child(body), Role::ListBox, "Files"))
                .child(
                    div()
                        .flex_none()
                        .flex()
                        .justify_end()
                        .gap_x(look.length(token::SPACE_4))
                        .px(look.length(token::SPACE_3))
                        .py(look.length(token::SPACE_2))
                        .border_t(look.length(token::BORDER_WIDTH))
                        .border_color(look.color(token::BORDER_SUBTLE))
                        .text_size(look.length(token::TEXT_XS))
                        .line_height(look.length(token::LEADING_XS))
                        .text_color(look.color(token::FG_SUBTLE))
                        .children([("Open", "\u{21b5}"), ("At a line", ":12"), ("Close", "Esc")].into_iter().map(|(said, key)| div().flex().items_center().gap(look.length(token::SPACE_1)).child(said).child(kbd(look, key)))),
                ),
            Role::Dialog,
            SEARCH,
        );
        deferred(
            anchored().position(room.origin).anchor(Anchor::TopLeft).child(
                div()
                    .id("finder-layer")
                    .track_focus(&self.focus)
                    .w(viewport.width)
                    .h(viewport.height)
                    .flex()
                    .justify_center()
                    .items_start()
                    .pt(viewport.height * 0.2)
                    .bg(look.color(token::SCRIM))
                    .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| this.close(window, cx)))
                    .child(boxed),
            ),
        )
        .with_priority(3)
        .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{merged, ranked, Row};

    #[test]
    fn file_view_finder_ranks_every_repository_answer_together() {
        let files = merged(vec![vec!["docs/cart/notes.md".into(), "src/checkout/Cart.rs".into()], vec!["web/cart.ts".into(), "web/basket.ts".into()]]);
        let listed = ranked("cart", &files);
        let rows: Vec<(usize, &str)> = listed
            .iter()
            .map(|row| match row {
                Row::File { at, .. } => (files[*at].repository, files[*at].path.as_str()),
                Row::Mac(path) => (usize::MAX, path.as_str()),
            })
            .collect();
        // Both repositories' names that hold the letters come first, then the file only its folders match; a path
        // without the letters is gone.
        assert_eq!(rows, vec![(0, "src/checkout/Cart.rs"), (1, "web/cart.ts"), (0, "docs/cart/notes.md")]);
        // What an empty field asks for stands in the order it was answered.
        assert_eq!(ranked("", &files).len(), 4);
    }
}
