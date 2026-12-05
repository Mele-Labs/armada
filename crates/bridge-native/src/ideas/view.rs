//! Drawing the Ideas tab: the column of pages, the toolbar, the table and the board. Everything here reads what `IdeasScreen`
//! holds and makes no decision of its own; a press calls a method on the screen.

use gpui::{div, list, prelude::*, AnyElement, Context, Div, FontWeight, Hsla, KeyDownEvent, Pixels, Role, SharedString, Stateful, Window};
use gpui_component::input::Input;
use ipc::{IdeaStage, IdeaTest, ProjectPageKind};

use super::model::{self, Card, Chip, Column, Idea, Lane, Line, Mode};
use super::{IdeasScreen, Menu, Page, StripKind};
use crate::labels::labelled;
use crate::look::{token, ActiveLook, Look};
use crate::reviews::panel;
use crate::settings::rows::{segment, segment_track, Pick as Seg};
use crate::settings::view::{bone, ghost_with, ring_colour};
use crate::titlebar::parts::{glyph, icon_button, sans, tip, Btn, Weight};

/// A card lifted off the board: which idea, and the title the pointer carries.
#[derive(Clone)]
struct CardDrag {
    id: String,
    title: SharedString,
}

/// What follows the pointer while a card is dragged.
struct CardGhost(SharedString);

impl Render for CardGhost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = cx.look();
        div()
            .px(look.length(token::SPACE_3))
            .py(look.length(token::SPACE_2))
            .rounded(look.length(token::RADIUS_LG))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::ACCENT))
            .bg(look.color(token::BG_RAISED))
            .shadow(look.shadows(token::SHADOW_OVERLAY))
            .text_size(look.length(token::TEXT_SM))
            .text_color(look.color(token::FG_DEFAULT))
            .opacity(0.9)
            .child(self.0.clone())
    }
}

// ---- small parts ---------------------------------------------------------------------------------

/// The hue of a stage, and its tint.
fn hue(look: &Look, stage: IdeaStage) -> Hsla {
    look.color(match stage {
        IdeaStage::Idea => token::STAGE_IDEA,
        IdeaStage::Shaping => token::STAGE_SHAPING,
        IdeaStage::Planned => token::STAGE_PLANNED,
        IdeaStage::Building => token::STAGE_BUILDING,
        IdeaStage::Landed => token::STAGE_LANDED,
        IdeaStage::InYourBuild => token::STAGE_IN_YOUR_BUILD,
        IdeaStage::Done => token::STAGE_DONE,
    })
}

fn wash(look: &Look, stage: IdeaStage) -> Hsla {
    look.color(match stage {
        IdeaStage::Idea => token::STAGE_IDEA_BG,
        IdeaStage::Shaping => token::STAGE_SHAPING_BG,
        IdeaStage::Planned => token::STAGE_PLANNED_BG,
        IdeaStage::Building => token::STAGE_BUILDING_BG,
        IdeaStage::Landed => token::STAGE_LANDED_BG,
        IdeaStage::InYourBuild => token::STAGE_IN_YOUR_BUILD_BG,
        IdeaStage::Done => token::STAGE_DONE_BG,
    })
}

/// The stage as a dot in its hue, named for VoiceOver and by its tooltip.
fn dot(look: &Look, id: String, stage: IdeaStage) -> AnyElement {
    let size = look.length(token::SPACE_2);
    let mark = div().id(SharedString::from(id)).flex_none().w(size).h(size).rounded_full().bg(hue(look, stage)).tooltip(tip(model::title(stage)));
    labelled(mark, Role::Image, format!("Stage {}", model::title(stage))).into_any_element()
}

/// A ring round a selected row or card, drawn outside its box so nothing moves.
fn ring_shadow(look: &Look, colour: Hsla) -> Vec<gpui::BoxShadow> {
    vec![gpui::BoxShadow { color: colour, offset: gpui::point(Pixels::ZERO, Pixels::ZERO), blur_radius: Pixels::ZERO, spread_radius: look.length(token::BORDER_WIDTH), inset: false }]
}

/// A filled chip for a pull request or a Job.
fn chip(look: &Look, id: String, one: &Chip) -> AnyElement {
    let (icon, name) = match one {
        Chip::Pull(number) => ("git-pull-request", format!("Pull request #{number}")),
        Chip::Job(title) => ("git-branch", format!("Job {title}")),
    };
    let body = div()
        .id(SharedString::from(id))
        .flex_none()
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_1))
        .h(look.length(token::H_BADGE))
        .px(look.length(token::SPACE_2))
        .rounded(look.length(token::RADIUS_SM))
        .bg(look.color(token::BG_HOVER))
        .text_size(look.length(token::TEXT_XS))
        .line_height(look.length(token::LEADING_XS))
        .text_color(look.color(token::FG_MUTED))
        .max_w_full()
        .child(glyph(icon, look.length(token::SPACE_3), look.color(token::FG_SUBTLE)))
        .child(div().min_w_0().truncate().child(SharedString::from(one.text())));
    labelled(body, Role::Label, name).into_any_element()
}

/// The test chip of an In your build card: a word and a glyph on the status tint.
fn test_chip(look: &Look, id: String, test: IdeaTest) -> AnyElement {
    let (word, icon, ink, ground) = match test {
        IdeaTest::Passing => ("Passing", "check", token::STATUS_COMPLETED_SUCCESS, token::STATUS_COMPLETED_SUCCESS_BG),
        IdeaTest::Failing => ("Failing", "x", token::STATUS_COMPLETED_FAILED, token::STATUS_COMPLETED_FAILED_BG),
        IdeaTest::NotTested => ("Not tested", "circle-dashed", token::STATUS_NOT_STARTED, token::STATUS_NOT_STARTED_BG),
    };
    let body = div()
        .id(SharedString::from(id))
        .flex_none()
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_1))
        .h(look.length(token::H_BADGE))
        .px(look.length(token::SPACE_2))
        .rounded(look.length(token::RADIUS_SM))
        .bg(look.color(ground))
        .text_size(look.length(token::TEXT_XS))
        .line_height(look.length(token::LEADING_XS))
        .text_color(look.color(ink))
        .child(glyph(icon, look.length(token::SPACE_3), look.color(ink)))
        .child(word);
    labelled(body, Role::Status, format!("Test {word}")).into_any_element()
}

/// A table cell's box: fixed for every column but the title, which takes what is left.
fn cell(look: &Look, column: Column) -> Div {
    let unit = look.length(token::SPACE_8);
    let cell = div().min_w_0().overflow_hidden();
    match column {
        Column::Title => cell.flex_1(),
        Column::Stage => cell.flex_none().w(unit * 7.),
        Column::SubProject | Column::AddedBy => cell.flex_none().w(unit * 4.),
        Column::Links | Column::LastMove => cell.flex_none().w(unit * 5.),
    }
}

/// A row of the column of pages.
fn side_row(look: &Look, id: SharedString, icon: &'static str, text: &str, on: bool) -> Stateful<Div> {
    let ring = ring_colour(look);
    let ink = if on { look.color(token::FG_DEFAULT) } else { look.color(token::FG_MUTED) };
    let hover = look.color(token::BG_HOVER);
    div()
        .id(id)
        .w_full()
        .flex_none()
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_2))
        .h(look.length(token::H_CONTROL))
        .px(look.length(token::SPACE_2))
        .rounded(look.length(token::RADIUS_MD))
        .border(look.length(token::BORDER_WIDTH))
        .border_color(gpui::transparent_black())
        .text_size(look.length(token::TEXT_SM))
        .line_height(look.length(token::LEADING_SM))
        .text_color(ink)
        .map(|row| {
            if on {
                row.bg(look.color(token::ACCENT_MUTED)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
            } else {
                row.hover(move |style| style.bg(hover))
            }
        })
        .cursor_pointer()
        .focusable()
        .tab_stop(true)
        .focus_visible(move |style| style.border_color(ring))
        .aria_selected(on)
        .child(glyph(icon, look.length(token::SPACE_4), ink))
        .child(div().flex_1().min_w_0().truncate().child(SharedString::from(text.to_string())))
}

fn heading(look: &Look, id: &'static str, text: &'static str) -> AnyElement {
    let body = div()
        .id(id)
        .w_full()
        .flex_none()
        .px(look.length(token::SPACE_2))
        .pt(look.length(token::SPACE_3))
        .pb(look.length(token::SPACE_1))
        .text_size(look.length(token::TEXT_XS))
        .line_height(look.length(token::LEADING_XS))
        .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
        .text_color(look.color(token::FG_SUBTLE))
        .child(text);
    labelled(body, Role::Heading, text).into_any_element()
}

/// Bones in the shape of the table's rows, drawn while the project is read.
fn skeleton(look: &Look) -> AnyElement {
    let unit = look.length(token::SPACE_8);
    let mut rows = div().id("ideas-loading").flex_1().flex().flex_col().gap(look.length(token::SPACE_3)).p(look.length(token::SPACE_4));
    for n in 0..6 {
        rows = rows.child(
            div()
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_4))
                .child(bone(look, unit * (6 + n % 3) as f32, look.length(token::SPACE_4)))
                .child(bone(look, unit * 2., look.length(token::SPACE_4)))
                .child(bone(look, unit * 3., look.length(token::SPACE_4))),
        );
    }
    labelled(rows, Role::Image, "Loading ideas").into_any_element()
}

impl IdeasScreen {
    pub(super) fn draw(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = cx.look().clone();
        let main = match &self.page {
            Page::All => self.ideas_body(&look, window, cx),
            Page::Page(id) => self.page_body(id, &look),
        };
        div()
            .id("ideas")
            .track_focus(&self.keys)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.on_key(event, window, cx)))
            .relative()
            .size_full()
            .flex()
            .gap(look.length(token::GAP_PANEL))
            .p(look.length(token::SPACE_3))
            .bg(look.color(token::BG_BASE))
            .font_family(sans(&look))
            .text_color(look.color(token::FG_DEFAULT))
            .child(self.sidebar(&look, cx))
            .child(main)
            .children(self.menu.as_ref().map(|open| open.dropdown.clone()))
    }

    fn sub_name(&self, id: &str) -> String {
        self.names.iter().find(|(one, _)| one == id).map(|(_, name)| name.clone()).unwrap_or_default()
    }

    // ---- the column of pages -------------------------------------------------------------------

    fn sidebar(&self, look: &Look, cx: &mut Context<Self>) -> AnyElement {
        let mut column = div()
            .id("ideas-pages")
            .flex_none()
            .w(look.length(token::SPACE_8) * 6.)
            .h_full()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_1))
            .p(look.length(token::SPACE_2))
            .overflow_y_scroll()
            .rounded(look.length(token::RADIUS_LG))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_SUBTLE))
            .bg(look.color(token::BG_SUNKEN))
            .child(heading(look, "ideas-heading-ideas", "Ideas"));

        let all = side_row(look, "ideas-page-all".into(), "lightbulb", "All ideas", self.page == Page::All && !self.views.iter().any(|view| self.is_in_force(view)))
            .on_click(cx.listener(|this, _, window, cx| this.go(Page::All, window, cx)));
        column = column.child(labelled(all, Role::Button, "All ideas"));

        for (at, view) in self.views.iter().enumerate() {
            let on = self.page == Page::All && self.is_in_force(view);
            let open = side_row(look, SharedString::from(format!("ideas-view-{at}")), "bookmark", &view.name, on).on_click(cx.listener(move |this, _, window, cx| this.use_view(at, window, cx)));
            let remove = icon_button(SharedString::from(format!("ideas-view-remove-{at}")), "x", look.color(token::FG_MUTED), look)
                .tooltip(tip("Remove view"))
                .on_click(cx.listener(move |this, _, _, cx| this.remove_view(at, cx)));
            column = column.child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_1))
                    .pl(look.length(token::SPACE_4))
                    .child(div().flex_1().min_w_0().child(labelled(open, Role::Button, format!("View {}", view.name))))
                    .child(labelled(remove, Role::Button, format!("Remove view {}", view.name))),
            );
        }

        let notes = self.pages_of(ProjectPageKind::Note);
        if !notes.is_empty() {
            column = column.child(heading(look, "ideas-heading-notes", "Notes"));
            for page in notes {
                column = column.child(self.page_row(page.id.clone(), "notebook-text", &page.title, look, cx));
            }
        }
        let subs = self.pages_of(ProjectPageKind::SubProject);
        if !subs.is_empty() {
            column = column.child(heading(look, "ideas-heading-sub-projects", "Sub projects"));
            for page in subs {
                column = column.child(self.page_row(page.id.clone(), "layers", &page.title, look, cx));
            }
        }
        labelled(column, Role::Region, "Pages").into_any_element()
    }

    fn page_row(&self, id: String, icon: &'static str, title: &str, look: &Look, cx: &mut Context<Self>) -> AnyElement {
        let on = self.page == Page::Page(id.clone());
        let row = side_row(look, SharedString::from(format!("ideas-page-{id}")), icon, title, on).on_click(cx.listener(move |this, _, window, cx| this.go(Page::Page(id.clone()), window, cx)));
        labelled(row, Role::Button, title.to_string()).into_any_element()
    }

    /// Whether a saved view is the one on screen.
    fn is_in_force(&self, view: &model::SavedView) -> bool {
        view.mode == self.mode && view.query == self.query
    }

    // ---- a note or a sub project's page --------------------------------------------------------

    fn page_body(&self, id: &str, look: &Look) -> AnyElement {
        let Some(page) = self.pages.iter().find(|page| page.id == id) else { return div().id("ideas-page").flex_1().into_any_element() };
        let small = |id: &'static str, said: String| div().id(id).text_size(look.length(token::TEXT_SM)).line_height(look.length(token::LEADING_SM)).text_color(look.color(token::FG_MUTED)).child(SharedString::from(said));
        let edited = crate::features::librarian::ago(page.edited_at.as_str(), self.now());
        let goal = page.sub_project.as_ref().and_then(|sub| self.subs.iter().find(|one| &one.id == sub)).map(|sub| sub.goal.clone()).filter(|goal| goal != &page.title && !goal.trim().is_empty());
        let body = div()
            .id("ideas-page")
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_2))
            .p(look.length(token::SPACE_6))
            .child(labelled(
                div().id("ideas-page-title").text_size(look.length(token::TEXT_XL)).line_height(look.length(token::LEADING_XL)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).child(SharedString::from(page.title.clone())),
                Role::Heading,
                page.title.clone(),
            ))
            .children((!edited.is_empty()).then(|| small("ideas-page-edited", format!("Edited {edited}"))))
            .children(page.release.as_ref().map(|date| small("ideas-page-release", format!("Release {date}"))))
            .children(goal.map(|goal| small("ideas-page-goal", goal)));
        panel(look).flex_1().min_w_0().h_full().child(labelled(body, Role::Region, page.title.clone())).into_any_element()
    }

    // ---- the ideas -----------------------------------------------------------------------------

    fn ideas_body(&self, look: &Look, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let content = if !self.loaded {
            skeleton(look)
        } else {
            match self.mode {
                Mode::Table => self.table(look, cx),
                Mode::Board => self.board(look, window, cx),
            }
        };
        panel(look)
            .id("ideas-main")
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(self.toolbar(look, cx))
            .children(self.strip_row(look, cx))
            .child(div().flex_1().min_h_0().flex().flex_col().child(content))
            .into_any_element()
    }

    fn toolbar(&self, look: &Look, cx: &mut Context<Self>) -> AnyElement {
        let mut track = segment_track(look, "ideas-mode");
        for (mode, name) in [(Mode::Table, "Table"), (Mode::Board, "Board")] {
            let on = self.mode == mode;
            let part = segment(look, SharedString::from(format!("ideas-mode-{}", name.to_lowercase())), name.into(), if on { Seg::Set } else { Seg::No }, false)
                .aria_toggled(if on { gpui::Toggled::True } else { gpui::Toggled::False })
                .focusable()
                .tab_stop(true)
                .on_click(cx.listener(move |this, _, _, cx| this.set_mode(mode, cx)));
            track = track.child(labelled(part, Role::RadioButton, name));
        }
        let save = ghost_with(look, "ideas-save-view", Some("bookmark"), "Save view", false).tooltip(tip("Keep this table or board and what it filters")).on_click(cx.listener(|this, _, window, cx| this.open_strip(StripKind::SaveView, window, cx)));
        let new = Btn::new("ideas-new", "New idea", Weight::Primary).icon("plus").draw(look, cx).tooltip(tip("N")).on_click(cx.listener(|this, _, window, cx| this.open_strip(StripKind::NewIdea, window, cx)));
        div()
            .id("ideas-toolbar")
            .flex_none()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .p(look.length(token::SPACE_3))
            .border_b(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_SUBTLE))
            .child(labelled(
                div().id("ideas-title").mr(look.length(token::SPACE_3)).text_size(look.length(token::TEXT_LG)).line_height(look.length(token::LEADING_LG)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).child("All ideas"),
                Role::Heading,
                "All ideas",
            ))
            .child(labelled(track, Role::RadioGroup, "View"))
            .child(labelled(save, Role::Button, "Save view"))
            .child(div().flex_1())
            .child(self.menu_button(Menu::Stage, "filter", look, cx))
            .child(self.menu_button(Menu::SubProject, "layers", look, cx))
            .child(self.menu_button(Menu::Sort, "arrow-up-down", look, cx))
            .child(self.menu_button(Menu::Group, "group", look, cx))
            .child(labelled(new, Role::Button, "New idea"))
            .into_any_element()
    }

    fn menu_button(&self, which: Menu, icon: &'static str, look: &Look, cx: &mut Context<Self>) -> AnyElement {
        let name = self.button_name(which);
        let key = match which {
            Menu::Stage => "stage",
            Menu::SubProject => "sub-project",
            Menu::Sort => "sort",
            Menu::Group => "group",
        };
        let open = self.menu.as_ref().is_some_and(|open| open.which == which);
        let button = Btn::new(SharedString::from(format!("ideas-menu-{key}")), name.clone(), Weight::Secondary)
            .icon(icon)
            .draw(look, cx)
            .aria_expanded(open)
            .on_click(cx.listener(move |this, _, window, cx| this.open_menu(which, window, cx)));
        labelled(button, Role::Button, name).into_any_element()
    }

    /// The field under the toolbar, where an idea is written or a view named.
    fn strip_row(&self, look: &Look, cx: &mut Context<Self>) -> Option<AnyElement> {
        let strip = self.strip.as_ref()?;
        let (name, act) = match strip.kind {
            StripKind::NewIdea => ("Idea title", "Add"),
            StripKind::SaveView => ("View name", "Save"),
        };
        let field = labelled(div().id("ideas-strip-field").flex_1().min_w_0().key_context(crate::keymap::TEXT_BOX).child(Input::new(&strip.input)), Role::TextInput, name);
        let submit = Btn::new("ideas-strip-submit", act, Weight::Primary).draw(look, cx).on_click(cx.listener(|this, _, window, cx| this.submit_strip(window, cx)));
        let cancel = ghost_with(look, "ideas-strip-cancel", Some("x"), "Cancel", false).on_click(cx.listener(|this, _, window, cx| this.close_strip(window, cx)));
        Some(
            div()
                .id("ideas-strip")
                .flex_none()
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .p(look.length(token::SPACE_3))
                .border_b(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_SUBTLE))
                .child(field)
                .child(labelled(submit, Role::Button, act))
                .child(labelled(cancel, Role::Button, "Cancel"))
                .into_any_element(),
        )
    }

    // ---- the table -----------------------------------------------------------------------------

    fn table(&self, look: &Look, cx: &mut Context<Self>) -> AnyElement {
        let mut head = div()
            .id("ideas-head")
            .flex_none()
            .w_full()
            .h(look.length(token::H_ROW_HEADER))
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_3))
            .px(look.length(token::SPACE_4))
            .border_b(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_DEFAULT))
            .text_size(look.length(token::TEXT_XS))
            .line_height(look.length(token::LEADING_XS))
            .text_color(look.color(token::FG_MUTED));
        let ring = ring_colour(look);
        let hover = look.color(token::FG_DEFAULT);
        for column in Column::ALL {
            let active = self.query.sort == column;
            let arrow = if self.query.descending { "arrow-down" } else { "arrow-up" };
            let button = cell(look, column)
                .id(SharedString::from(format!("ideas-sort-{}", column.slug())))
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_1))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(gpui::transparent_black())
                .rounded(look.length(token::RADIUS_SM))
                .cursor_pointer()
                .hover(move |style| style.text_color(hover))
                .focusable()
                .tab_stop(true)
                .focus_visible(move |style| style.border_color(ring))
                .when(active, |button| button.text_color(look.color(token::FG_DEFAULT)))
                .child(column.title())
                .when(active, |button| button.child(glyph(arrow, look.length(token::SPACE_3), look.color(token::FG_DEFAULT))))
                .on_click(cx.listener(move |this, _, _, cx| this.sort_by(column, cx)));
            head = head.child(labelled(button, Role::Button, format!("Sort by {}", column.title().to_lowercase())));
        }
        let rows = list(self.list.clone(), cx.processor(|this, ix: usize, window, cx| this.render_line(ix, window, cx))).size_full();
        let body = div().id("ideas-table").flex_1().min_h_0().flex().flex_col().child(labelled(head, Role::Row, "Columns")).child(div().flex_1().min_h_0().child(rows));
        labelled(body, Role::List, "Ideas").into_any_element()
    }

    fn render_line(&mut self, ix: usize, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let look = cx.look().clone();
        match self.lines.get(ix).cloned() {
            Some(Line::Head { key, title, stage }) => self.group_head(&look, &key, &title, stage),
            Some(Line::Row { at, depth }) if at < self.ideas.len() => self.table_row(at, depth, &look, cx),
            _ => div().into_any_element(),
        }
    }

    fn group_head(&self, look: &Look, key: &str, title: &str, stage: Option<IdeaStage>) -> AnyElement {
        let body = div()
            .id(SharedString::from(format!("ideas-group-{key}")))
            .w_full()
            .h(look.length(token::H_ROW_TABLE))
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .px(look.length(token::SPACE_4))
            .bg(stage.map_or_else(|| look.color(token::BG_SUNKEN), |stage| wash(look, stage)))
            .text_size(look.length(token::TEXT_SM))
            .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
            .children(stage.map(|stage| dot(look, format!("ideas-group-dot-{key}"), stage)))
            .child(SharedString::from(title.to_string()));
        labelled(body, Role::Heading, title.to_string()).into_any_element()
    }

    fn table_row(&self, at: usize, depth: u8, look: &Look, cx: &mut Context<Self>) -> AnyElement {
        let idea = &self.ideas[at];
        let id = idea.id.clone();
        let selected = self.selected.as_deref() == Some(idea.id.as_str());

        // Title, indented under its parent.
        let title = cell(look, Column::Title).pl(look.length(token::SPACE_6) * depth as f32).truncate().child(SharedString::from(idea.title.clone()));

        // Stage, and the stage a Job proposed as a dashed pill that confirms it.
        let mut stage = cell(look, Column::Stage).flex().items_center().gap(look.length(token::SPACE_2)).child(dot(look, format!("ideas-dot-{id}"), idea.stage)).child(div().min_w_0().truncate().child(model::title(idea.stage)));
        if let Some((proposed, job)) = &idea.proposed {
            let (proposed, tint, edge) = (*proposed, wash(look, *proposed), hue(look, *proposed));
            let confirm_id = id.clone();
            let pill = div()
                .id(SharedString::from(format!("ideas-confirm-{id}")))
                .flex_none()
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_1))
                .h(look.length(token::H_BADGE))
                .px(look.length(token::SPACE_2))
                .rounded(look.length(token::RADIUS_SM))
                .border(look.length(token::BORDER_WIDTH))
                .border_dashed()
                .border_color(edge)
                .bg(tint)
                .text_size(look.length(token::TEXT_XS))
                .line_height(look.length(token::LEADING_XS))
                .cursor_pointer()
                .focusable()
                .tab_stop(true)
                .focus_visible({
                    let ring = ring_colour(look);
                    move |style| style.border_color(ring)
                })
                .tooltip(tip(format!("{job} proposes {}. Confirm it", model::title(proposed))))
                .child(glyph("circle-dashed", look.length(token::SPACE_3), edge))
                .child(model::title(proposed))
                .on_click(cx.listener(move |this, _, _, cx| this.confirm(&confirm_id, cx)));
            stage = stage.child(labelled(pill, Role::Button, format!("Confirm {}, {}", model::title(proposed), idea.title)));
        }

        let sub = cell(look, Column::SubProject).text_color(look.color(token::FG_MUTED)).truncate().child(SharedString::from(idea.sub_project.as_deref().map(|sub| self.sub_name(sub)).unwrap_or_default()));
        let links = cell(look, Column::Links).flex().items_center().gap(look.length(token::SPACE_1)).children(idea.chips().iter().enumerate().map(|(n, one)| chip(look, format!("ideas-chip-{id}-{n}"), one)));
        let fact = idea.moved.as_ref().map(|moved| moved.by.fact()).unwrap_or_default();
        let moved = cell(look, Column::LastMove)
            .id(SharedString::from(format!("ideas-moved-{id}")))
            .text_color(look.color(token::FG_MUTED))
            .truncate()
            .child(SharedString::from(model::moved_text(idea, self.now())))
            .when(!fact.is_empty(), |cell| cell.tooltip(tip(fact.clone())));
        let added = cell(look, Column::AddedBy).text_color(look.color(token::FG_MUTED)).truncate().child(SharedString::from(idea.added_text()));

        let select = id.clone();
        let row = div()
            .id(SharedString::from(format!("ideas-row-{id}")))
            .w_full()
            .h(look.length(token::H_ROW_TABLE))
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_3))
            .px(look.length(token::SPACE_4))
            .border_b(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_SUBTLE))
            .text_size(look.length(token::TEXT_SM))
            .line_height(look.length(token::LEADING_SM))
            .map(|row| {
                if selected {
                    row.bg(look.color(token::BG_RAISED)).shadow(ring_shadow(look, ring_colour(look)))
                } else {
                    let hover = look.color(token::BG_HOVER);
                    row.hover(move |style| style.bg(hover))
                }
            })
            .aria_selected(selected)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.selected = Some(select.clone());
                window.focus(&this.keys, cx);
                cx.notify();
            }))
            .child(title)
            .child(stage)
            .child(sub)
            .child(links)
            .child(moved)
            .child(added);
        labelled(row, Role::Row, idea.title.clone()).into_any_element()
    }

    // ---- the board -----------------------------------------------------------------------------

    fn board(&self, look: &Look, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let lanes: Vec<AnyElement> = self.lanes.iter().map(|lane| self.lane(lane, look, cx)).collect();
        let board = div().id("ideas-board").flex_1().min_h_0().min_w_0().flex().gap(look.length(token::SPACE_3)).p(look.length(token::SPACE_3)).overflow_x_scroll().children(lanes);
        labelled(board, Role::Group, "Board").into_any_element()
    }

    fn lane(&self, lane: &Lane, look: &Look, cx: &mut Context<Self>) -> AnyElement {
        let stage = lane.stage;
        let slug = model::slug(stage);
        let head = div()
            .flex_none()
            .h(look.length(token::H_ROW_HEADER))
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .px(look.length(token::SPACE_3))
            .bg(wash(look, stage))
            .text_size(look.length(token::TEXT_SM))
            .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
            .child(dot(look, format!("ideas-lane-dot-{slug}"), stage))
            .child(model::title(stage));
        let cards: Vec<AnyElement> = lane.cards.iter().map(|card| self.card(card, look, cx)).collect();
        let body = div().id(SharedString::from(format!("ideas-lane-body-{slug}"))).flex_1().min_h_0().flex().flex_col().gap(look.length(token::SPACE_2)).p(look.length(token::SPACE_2)).overflow_y_scroll().children(cards);
        let hover = look.color(token::BG_HOVER);
        let column = div()
            .id(SharedString::from(format!("ideas-lane-{slug}")))
            // A fixed width, so the board scrolls sideways before a card is squeezed.
            .flex_none()
            .w(look.length(token::SPACE_8) * 9.)
            .h_full()
            .flex()
            .flex_col()
            .rounded(look.length(token::RADIUS_LG))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_SUBTLE))
            .bg(look.color(token::BG_SUNKEN))
            .overflow_hidden()
            .drag_over::<CardDrag>(move |style, _, _, _| style.bg(hover))
            .on_drop(cx.listener(move |this, drag: &CardDrag, _, cx| this.move_to(&drag.id, stage, cx)))
            .child(head)
            .child(body);
        labelled(column, Role::List, format!("{} column", model::title(stage))).into_any_element()
    }

    fn card(&self, card: &Card, look: &Look, cx: &mut Context<Self>) -> AnyElement {
        let idea: &Idea = &self.ideas[card.at];
        let id = idea.id.clone();
        let title = SharedString::from(idea.title.clone());
        let selected = !card.ghost && self.selected.as_deref() == Some(idea.id.as_str());
        let proposal = idea.proposed.as_ref().filter(|_| card.ghost);
        let stage = proposal.map_or(idea.stage, |(proposed, _)| *proposed);

        let top = div()
            .flex()
            .items_start()
            .gap(look.length(token::SPACE_2))
            .child(div().flex_none().mt(look.length(token::SPACE_1)).child(dot(look, format!("ideas-card-dot-{}-{id}", card.ghost), stage)))
            .child(div().flex_1().min_w_0().font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM))).child(title.clone()));
        let sub = idea.sub_project.as_deref().map(|sub| self.sub_name(sub)).filter(|name| !name.is_empty());
        let chips = idea.chips();

        let mut body = div()
            .id(SharedString::from(format!("ideas-{}-{id}", if card.ghost { "ghost" } else { "card" })))
            .w_full()
            .flex_none()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_2))
            .p(look.length(token::SPACE_3))
            .rounded(look.length(token::RADIUS_MD))
            .border(look.length(token::BORDER_WIDTH))
            .text_size(look.length(token::TEXT_SM))
            .line_height(look.length(token::LEADING_SM))
            .map(|body| {
                if card.ghost {
                    body.border_dashed().border_color(hue(look, stage)).bg(wash(look, stage))
                } else {
                    body.border_color(if selected { ring_colour(look) } else { look.color(token::BORDER_DEFAULT) }).bg(look.color(token::BG_RAISED))
                }
            })
            .child(top)
            .children(sub.map(|name| div().text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_XS)).text_color(look.color(token::FG_MUTED)).child(SharedString::from(name))))
            .children((!chips.is_empty()).then(|| div().flex().flex_wrap().gap(look.length(token::SPACE_1)).children(chips.iter().enumerate().map(|(n, one)| chip(look, format!("ideas-card-chip-{}-{id}-{n}", card.ghost), one)))));

        let small = |said: String| div().text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_XS)).text_color(look.color(token::FG_SUBTLE)).child(SharedString::from(said));

        if let Some((proposed, job)) = proposal {
            let confirm_id = id.clone();
            let confirm = Btn::new(SharedString::from(format!("ideas-card-confirm-{id}")), "Confirm", Weight::Secondary)
                .draw(look, cx)
                .on_click(cx.listener(move |this, _, _, cx| this.confirm(&confirm_id, cx)));
            body = body.child(small(format!("{job} proposes {}", model::title(*proposed)))).child(labelled(confirm, Role::Button, format!("Confirm, {}", idea.title)));
            return labelled(body, Role::ListItem, format!("{}, proposed", idea.title)).into_any_element();
        }

        body = body.child(small(model::moved_text(idea, self.now())));
        if idea.stage == IdeaStage::InYourBuild {
            let sign_id = id.clone();
            let sign = ghost_with(look, SharedString::from(format!("ideas-sign-off-{id}")), Some("check"), "Sign off", false).on_click(cx.listener(move |this, _, _, cx| this.move_to(&sign_id, IdeaStage::Done, cx)));
            // The chip's place is kept whether or not Fleet has said anything about the test.
            let foot = div()
                .flex_none()
                .flex()
                .items_center()
                .flex_wrap()
                .justify_between()
                .gap(look.length(token::SPACE_2))
                .child(div().flex().items_center().h(look.length(token::H_BADGE)).children(idea.test.map(|test| test_chip(look, format!("ideas-test-{id}"), test))))
                .child(labelled(sign, Role::Button, format!("Sign off, {}", idea.title)));
            body = body.child(foot);
        }

        let (select, drag) = (id.clone(), CardDrag { id: id.clone(), title: title.clone() });
        let body = body
            .aria_selected(selected)
            .cursor_grab()
            .on_click(cx.listener(move |this, _, window, cx| {
                this.selected = Some(select.clone());
                window.focus(&this.keys, cx);
                cx.notify();
            }))
            .on_drag(drag, |drag, _, _, cx| cx.new(|_| CardGhost(drag.title.clone())));
        labelled(body, Role::ListItem, idea.title.clone()).into_any_element()
    }
}
