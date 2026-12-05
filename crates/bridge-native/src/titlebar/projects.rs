//! The project switcher, take B (picked 10 Nov): the trigger reads the project with its repositories
//! muted beside it, and its popover is two panes. On the left Find, the projects, what is in no project
//! and New project; on the right the row the keys are on, its members and what it holds, with Switch and
//! Edit (Settings for a lone repository). No project, after the lone repositories, holds every Job in no project. ↑↓ move, Enter switches, ⌘, opens Settings, Esc shuts. ⌃⌘P opens
//! it from anywhere and ⌃⌘1 to ⌃⌘9 switch to a project by its place in it.
//!
//! There is no All (the owner, 1 Dec 2026): the window is always on a project, or on a repository in none
//! where it has to be. A project with a Job that needs him carries the Needs you mark on its row, and the
//! trigger carries it while another project than the window's does.
//!
//! The projects are Fleet's (`GET /projects`, kept current by `projects.changed`), read through
//! [`super::face::projects_of`]; a walk's scene reads the same from the mock. Fleet has no route that
//! sets a window's project, so a pick is the window's own and sends nothing.

use gpui::{div, prelude::*, AnyElement, App, Context, Entity, FontWeight, Global, KeyDownEvent, Role, SharedString, Subscription, Window};
use gpui_component::input::{Input, InputEvent, InputState};

use super::face::{from_said, Face, RunsPlaceKind, Unread, NO_PROJECT};
use super::parts::{glyph, kbd, tip, Btn, Weight};
use super::{Asked, TitleBar};
use crate::labels::labelled;
use crate::look::{token, Look};

/// A row of the left pane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pick {
    Project(usize),
    /// A repository in no project, by place.
    Lone(usize),
    /// Every Job in no project, whatever its repository.
    NoProject,
    New,
}

/// What the switcher holds while it is open: what is typed in Find, and the row the keys are on.
#[derive(Default)]
pub(super) struct Switcher {
    pub query: String,
    pub at: usize,
    /// Find, a text box as the palette's is, so typing reaches it through the platform's text input.
    find: Option<(Entity<InputState>, Subscription)>,
}

/// The rows Find leaves, in the order they stand: his projects and then the copies of another Mac's, what is in
/// no project, No project where a Job is in none (`loose`) or the window is on it, New project.
pub(super) fn picks(face: &Face, query: &str, loose: bool) -> Vec<Pick> {
    let wanted = query.trim().to_lowercase();
    let has = |name: &str| wanted.is_empty() || name.to_lowercase().contains(&wanted);
    let mut picks = Vec::new();
    for (at, project, _) in face.listed() {
        let member = project.members.iter().any(|member| {
            face.repositories.get(member.repository).is_some_and(|one| has(&one.name)) || member.folder.as_deref().is_some_and(|folder| has(folder))
        });
        if has(&project.name) || member {
            picks.push(Pick::Project(at));
        }
    }
    picks.extend(face.lone().into_iter().filter(|&at| has(&face.repositories[at].name)).map(Pick::Lone));
    if (loose || face.no_project) && has(NO_PROJECT) {
        picks.push(Pick::NoProject);
    }
    picks.push(Pick::New);
    picks
}

/// The projects Fleet could not read that Find leaves, drawn dimmed after the projects. **Never a pick.**
pub(super) fn unread_shown<'a>(face: &'a Face, query: &str) -> Vec<&'a Unread> {
    let wanted = query.trim().to_lowercase();
    face.unread.iter().filter(|one| wanted.is_empty() || one.name.to_lowercase().contains(&wanted)).collect()
}

/// The row the window is on now, which the keys start at. None only while Fleet lists nothing.
fn current(face: &Face) -> Option<Pick> {
    if face.no_project {
        return Some(Pick::NoProject);
    }
    match (face.scoped, face.chosen) {
        (Some(at), _) => Some(Pick::Project(at)),
        (None, Some(at)) => Some(Pick::Lone(at)),
        (None, None) => None,
    }
}

/// The projects with a Job that needs him, by Fleet's id: each one Home's Needs you would list a card for. The Jobs
/// list holds it as its Jobs change, and the switcher reads it.
#[derive(Default)]
pub struct Needing(Vec<String>);

impl Global for Needing {}

/// Hold the projects that need him, telling the bar only when they moved.
pub fn hold_needing(ids: Vec<String>, cx: &mut App) {
    if cx.try_global::<Needing>().is_some_and(|held| held.0 == ids) {
        return;
    }
    cx.set_global(Needing(ids));
}

pub(super) fn needing(cx: &App) -> &[String] {
    cx.try_global::<Needing>().map_or(&[], |held| held.0.as_slice())
}

/// Whether a Job is in no project, which the Jobs list holds as its Jobs change: the switcher lists No project only then.
pub struct InNoProject(bool);

impl Global for InNoProject {}

/// Hold whether a Job is in no project, telling the bar only when it changed.
pub fn hold_in_no_project(any: bool, cx: &mut App) {
    if cx.try_global::<InNoProject>().is_some_and(|held| held.0 == any) {
        return;
    }
    cx.set_global(InNoProject(any));
}

/// Until a Jobs list has said, No project is listed.
pub fn in_no_project(cx: &App) -> bool {
    cx.try_global::<InNoProject>().is_none_or(|held| held.0)
}

/// Whether the project at `at` has a Job that needs him.
fn needs_him(face: &Face, at: usize, needing: &[String]) -> bool {
    face.project_at(at).is_some_and(|one| needing.iter().any(|id| id.as_str() == one.id.as_ref()))
}

/// What the trigger's mark says: the projects other than the window's that need him, by name. None where none does.
pub(super) fn others_said(face: &Face, needing: &[String]) -> Option<String> {
    let names: Vec<&str> = face.listed().filter(|(at, _, _)| face.scoped != Some(*at) && needs_him(face, *at, needing)).map(|(_, one, _)| one.name.as_ref()).collect();
    match names.as_slice() {
        [] => None,
        [one] => Some(format!("{one} needs you")),
        [rest @ .., last] => Some(format!("{} and {last} need you", rest.join(", "))),
    }
}

/// The key that switches to the project at `at`, as its keycap reads: the first nine carry one.
fn key_of(at: usize) -> Option<String> {
    u8::try_from(at + 1).ok().filter(|n| *n <= 9).and_then(|n| crate::keymap::shown_digit("switch_project", n))
}

impl TitleBar {
    /// Open the switcher on the row the window is on.
    pub(super) fn open_switcher(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let here = current(&self.face);
        let at = picks(&self.face, "", in_no_project(cx)).iter().position(|pick| Some(*pick) == here).unwrap_or(0);
        let find = cx.new(|cx| InputState::new(window, cx).placeholder("Find"));
        let typed = cx.subscribe_in(&find, window, |this, find, event: &InputEvent, _, cx| {
            if matches!(event, InputEvent::Change) {
                this.switcher.query = find.read(cx).value().to_string();
                this.switcher.at = 0;
                cx.notify();
            }
        });
        self.switcher = Switcher { query: String::new(), at, find: Some((find.clone(), typed)) };
        self.open_popup(super::Popup::Projects, window, cx);
        // After the popover takes the keys, Find has them.
        window.defer(cx, move |window, cx| find.update(cx, |find, cx| find.focus(window, cx)));
    }

    /// ⌃⌘P: the switcher with the keys in Find. Open already, the keys go back to Find.
    pub(super) fn find_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.switcher.find.as_ref().filter(|_| self.popup == Some(super::Popup::Projects)) {
            Some((find, _)) => find.update(cx, |find, cx| find.focus(window, cx)),
            None => self.open_switcher(window, cx),
        }
    }

    /// ⌃⌘1 to ⌃⌘9: the window goes to the project at that place in the switcher. A digit past the last does nothing.
    pub(super) fn go_to_project(&mut self, n: u8, window: &mut Window, cx: &mut Context<Self>) {
        let Some(at) = usize::from(n).checked_sub(1) else { return };
        if self.face.project_at(at).is_some() {
            self.switch_to(Pick::Project(at), window, cx);
        }
    }

    fn picked_row(&self, cx: &App) -> Option<Pick> {
        picks(&self.face, &self.switcher.query, in_no_project(cx)).get(self.switcher.at).copied()
    }

    /// Switch the window to a row: a project, a lone repository or No project. New project asks for one.
    fn switch_to(&mut self, pick: Pick, window: &mut Window, cx: &mut Context<Self>) {
        self.popup = None;
        self.give_keys_back(window, cx);
        match pick {
            Pick::Lone(at) => {
                self.answer(|face| {
                    face.chosen = Some(at);
                    face.scoped = None;
                    face.no_project = false;
                }, cx);
                cx.emit(Asked::Repository(at));
            }
            Pick::Project(at) => {
                self.answer(|face| {
                    face.scoped = Some(at);
                    face.chosen = None;
                    face.no_project = false;
                }, cx);
                cx.emit(Asked::Project(at));
            }
            Pick::NoProject => {
                self.answer(|face| {
                    face.scoped = None;
                    face.chosen = None;
                    face.no_project = true;
                }, cx);
                cx.emit(Asked::NoProject);
            }
            Pick::New => cx.emit(Asked::NewProject),
        }
        cx.notify();
    }

    /// A project made outside the switcher, by the New project sheet: Fleet's projects as it answered, and the
    /// window goes to the new one as a pick of it would.
    pub fn made_project(&mut self, served: &[ipc::RepositorySummary], read: &ipc::Projects, id: &str, cx: &mut Context<Self>) {
        self.set_repositories(served, cx);
        self.set_projects(served, read, cx);
        let Some(at) = self.face.projects.iter().position(|one| one.id.as_ref() == id) else { return };
        self.answer(|face| {
            face.scoped = Some(at);
            face.chosen = None;
            face.no_project = false;
        }, cx);
        cx.emit(Asked::Project(at));
        cx.notify();
    }

    /// What Settings opens for a row: the project's or the repository's, else the whole of Settings.
    pub(super) fn settings_of(pick: Option<Pick>) -> Asked {
        match pick {
            Some(Pick::Project(at)) => Asked::ProjectSettings(at),
            Some(Pick::Lone(at)) => Asked::RepositorySettings(at),
            _ => Asked::Settings,
        }
    }

    /// The Settings button's act: the one the window is on.
    pub(super) fn settings_here(&self) -> Asked {
        Self::settings_of(current(&self.face))
    }

    fn switcher_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keys = &event.keystroke;
        let rows = picks(&self.face, &self.switcher.query, in_no_project(cx)).len();
        let was = self.switcher.at;
        match keys.key.as_str() {
            "escape" => self.shut(window, cx),
            "up" => self.switcher.at = self.switcher.at.saturating_sub(1),
            "down" => self.switcher.at = (self.switcher.at + 1).min(rows.saturating_sub(1)),
            "enter" => {
                if let Some(pick) = self.picked_row(cx) {
                    self.switch_to(pick, window, cx);
                }
            }
            "," if keys.modifiers.platform => {
                let asked = Self::settings_of(self.picked_row(cx));
                self.leave_with(asked, window, cx);
            }
            // Letters, Backspace and the rest are Find's own.
            _ => return,
        }
        if self.switcher.at != was && matches!(keys.key.as_str(), "up" | "down") {
            crate::ui_sounds::moved();
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// The popover: the list on the left, the row the keys are on on the right.
    pub(super) fn switcher_panel(&self, look: &Look, cx: &Context<Self>) -> AnyElement {
        let face = &self.face;
        let rows = picks(face, &self.switcher.query, in_no_project(cx));
        let on = rows.get(self.switcher.at).copied();
        let mut left: Vec<AnyElement> = self.find_box(look).into_iter().collect();
        let mut said_projects = false;
        let mut said_lone = false;
        let mut dimmed = Some(unread_shown(face, &self.switcher.query)).filter(|unread| !unread.is_empty());
        for (at, pick) in rows.iter().enumerate() {
            // New project ends every list, so the dimmed rows always land after the projects.
            if matches!(pick, Pick::Lone(_) | Pick::NoProject | Pick::New) {
                if let Some(unread) = dimmed.take() {
                    if !said_projects {
                        said_projects = true;
                        left.push(caption("Projects", look));
                    }
                    left.extend(unread.into_iter().map(|one| unread_row(one, look)));
                }
            }
            match pick {
                Pick::Project(_) if !said_projects => {
                    said_projects = true;
                    left.push(caption("Projects", look));
                }
                Pick::Lone(_) | Pick::NoProject if !said_lone => {
                    said_lone = true;
                    left.push(caption("Not in a project", look));
                }
                _ => {}
            }
            left.push(self.pick_row(at, *pick, Some(*pick) == on, needing(cx), look, cx));
        }
        labelled(
            div()
                .id("project-switcher")
                .track_focus(&self.popup_focus)
                .on_key_down(cx.listener(Self::switcher_key))
                .on_mouse_down_out(cx.listener(|this, _, window, cx| {
                    if this.menu.is_none() && this.dialog.is_none() {
                        this.shut(window, cx);
                    }
                }))
                .occlude()
                .w(look.length(token::SPACE_12) * 14.5)
                .flex()
                .rounded(look.length(token::RADIUS_LG))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_STRONG))
                .bg(look.color(token::BG_OVERLAY))
                .shadow(look.shadows(token::SHADOW_OVERLAY))
                .overflow_hidden()
                .text_size(look.length(token::TEXT_SM))
                .line_height(look.length(token::LEADING_SM))
                .text_color(look.color(token::FG_DEFAULT))
                .font_family(super::parts::sans(look))
                .child(
                    labelled(
                        div()
                            .id("project-list")
                            .flex_none()
                            // One space wider than before the keys: the mark and the key stand in columns of their own.
                            .w(look.length(token::SPACE_12) * 6.)
                            .flex()
                            .flex_col()
                            .py(look.length(token::SPACE_2))
                            .border_r(look.length(token::BORDER_WIDTH))
                            .border_color(look.color(token::BORDER_SUBTLE))
                            .children(left),
                        Role::ListBox,
                        "Projects",
                    ),
                )
                .child(div().flex_1().min_w_0().p(look.length(token::SPACE_4)).children(on.map(|pick| self.pick_detail(pick, look, cx)))),
            Role::Dialog,
            "Switch project",
        )
        .into_any_element()
    }

    fn find_box(&self, look: &Look) -> Option<AnyElement> {
        let (find, _) = self.switcher.find.as_ref()?;
        Some(labelled(
            div()
                .id("project-find")
                .mx(look.length(token::SPACE_2))
                .mb(look.length(token::SPACE_2))
                .h(look.length(token::H_CONTROL))
                .px(look.length(token::SPACE_2))
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .rounded(look.length(token::RADIUS_LG))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_STRONG))
                .bg(look.color(token::BG_RAISED))
                .text_size(look.length(token::TEXT_XS))
                .text_color(look.color(token::FG_DEFAULT))
                .child(glyph("search", look.length(token::SPACE_3) + look.length(token::SPACE_1) / 2., look.color(token::FG_SUBTLE)))
                .child(div().flex_1().min_w_0().child(Input::new(find).appearance(false))),
            Role::SearchInput,
            "Find a project",
        )
        .into_any_element())
    }

    fn pick_row(&self, at: usize, pick: Pick, on: bool, needing: &[String], look: &Look, cx: &Context<Self>) -> AnyElement {
        let face = &self.face;
        let (icon, ink, name, detail): (&str, crate::look::Token, SharedString, Option<&str>) = match pick {
            Pick::Project(i) => ("layers", token::ACCENT, face.project_at(i).map(|one| one.name.clone()).unwrap_or_default(), None),
            Pick::Lone(i) => ("git-branch", token::FG_SUBTLE, face.repositories[i].name.clone(), face.repositories[i].not_set_up.then_some("Not set up")),
            // The glyph a repository in no project wears: what it holds is those repositories' Jobs.
            Pick::NoProject => ("git-branch", token::FG_SUBTLE, NO_PROJECT.into(), None),
            Pick::New => ("plus", token::FG_SUBTLE, "New project".into(), None),
        };
        let quiet = pick == Pick::New;
        // A copy names the Mac that holds it on a line under its own, as the move picker does.
        let from = match pick {
            Pick::Project(i) => face.held_by(i).map(|mac| from_said(crate::pairing::macs(cx), mac)),
            _ => None,
        };
        let label = match &from {
            Some(from) => SharedString::from(format!("{name}, {from}")),
            None => name.clone(),
        };
        // The Needs you mark, and the key that switches to it, each in a column of its own at the row's end.
        let project = if let Pick::Project(i) = pick { Some(i) } else { None };
        let needs = project.filter(|&i| needs_him(face, i, needing)).map(|_| {
            labelled(
                div()
                    .id(SharedString::from(format!("pick-needs:{at}")))
                    .flex()
                    .items_center()
                    .tooltip(tip("Needs you"))
                    .child(glyph("bell-ring", look.length(token::SPACE_4), look.color(token::YOU))),
                Role::Image,
                format!("{name} needs you"),
            )
        });
        let key = project.and_then(key_of);
        let column = |child: Option<AnyElement>, wide| div().flex_none().w(wide).flex().items_center().justify_end().children(child);
        labelled(
            div()
                .id(SharedString::from(format!("pick:{at}")))
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .min_h(look.length(token::H_CONTROL))
                .px(look.length(token::SPACE_3))
                .cursor_pointer()
                .when(on, |row| row.bg(look.color(token::ACCENT_MUTED)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))))
                .when(!on, |row| row.hover(|style| style.bg(look.color(token::BG_HOVER))))
                .when(quiet, |row| row.text_color(look.color(token::FG_SUBTLE)))
                .child(glyph(icon, look.length(token::SPACE_4), look.color(ink)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(div().truncate().child(name.clone()))
                        .children(from.map(|from| div().truncate().text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_SUBTLE)).child(SharedString::from(from)))),
                )
                .children(detail.map(|said| div().flex_none().text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_SUBTLE)).child(said)))
                .when(!quiet, |row| {
                    row.child(column(needs.map(IntoElement::into_any_element), look.length(token::SPACE_4)))
                        .child(column(key.map(|key| kbd(key, look).into_any_element()), look.length(token::SPACE_12)))
                })
                .on_click(cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                    // One press puts the keys on the row; a second, or a double press, switches.
                    if this.switcher.at == at || event.click_count() > 1 || pick == Pick::New {
                        this.switch_to(pick, window, cx);
                    } else {
                        this.switcher.at = at;
                        cx.notify();
                    }
                })),
            Role::ListBoxOption,
            label,
        )
        .into_any_element()
    }

    /// The right pane: the row's name, its members, what it holds, and its acts.
    fn pick_detail(&self, pick: Pick, look: &Look, cx: &Context<Self>) -> AnyElement {
        let face = &self.face;
        let member = |repository: SharedString, folder: Option<SharedString>| {
            div()
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .h(look.length(token::H_CONTROL))
                .px(look.length(token::SPACE_2))
                .rounded(look.length(token::RADIUS_LG))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_DEFAULT))
                .bg(look.color(token::BG_RAISED))
                .text_size(look.length(token::TEXT_XS))
                .child(glyph("folder", look.length(token::SPACE_4), look.color(token::FG_MUTED)))
                .child(div().flex_none().child(repository))
                .children(folder.map(|folder| div().min_w_0().truncate().text_color(look.color(token::FG_MUTED)).child(format!("/ {folder}"))))
        };
        let (name, members, lines): (SharedString, Vec<gpui::Div>, Vec<(&str, SharedString)>) = match pick {
            Pick::Project(at) => {
                let Some(project) = face.project_at(at) else { return div().into_any_element() };
                let held_by = face.held_by(at).map(|mac| crate::move_to_mac::name_of(crate::pairing::macs(cx), mac, false));
                let members = project
                    .members
                    .iter()
                    .filter_map(|one| face.repositories.get(one.repository).map(|repository| member(repository.name.clone(), one.folder.clone())))
                    .collect();
                let mut lines = Vec::new();
                if let Some(tracker) = &project.tracker {
                    lines.push(("Tracker", tracker.clone()));
                }
                // A copy's place is on the Mac that keeps it, which `on this Mac` would misname.
                if let Some(kept) = project.kept.as_ref().filter(|kept| held_by.is_none() || kept.kind != RunsPlaceKind::Mac) {
                    lines.push(("Kept", capitalised(&kept.phrase()).into()));
                }
                if let Some(mac) = held_by {
                    lines.push(("Kept by", mac.into()));
                }
                if let Some(worn) = &project.look {
                    lines.push(("Look", worn.clone()));
                }
                (project.name.clone(), members, lines)
            }
            Pick::Lone(at) => {
                let one = &face.repositories[at];
                let mut lines = Vec::new();
                if let Some(kept) = &one.kept {
                    lines.push(("Kept", capitalised(&kept.phrase()).into()));
                }
                if one.not_set_up {
                    lines.push(("Manifest", "Not set up".into()));
                }
                (one.name.clone(), vec![member(one.name.clone(), None)], lines)
            }
            Pick::NoProject => (NO_PROJECT.into(), Vec::new(), vec![("Holds", "Every Job in no project".into())]),
            Pick::New => return div().into_any_element(),
        };
        let settings = Self::settings_of(Some(pick));
        let acts = div()
            .flex()
            .gap(look.length(token::SPACE_2))
            .child(labelled(
                Btn::new("switch", "Switch", Weight::Primary).icon("chevron-right").draw(look, cx).on_click(cx.listener(move |this, _, window, cx| this.switch_to(pick, window, cx))),
                Role::Button,
                "Switch",
            ))
            .when(matches!(pick, Pick::Lone(_)), |acts| {
                acts.child(labelled(
                    Btn::new("pick-settings", "Settings", Weight::Secondary)
                        .icon("sliders-horizontal")
                        .draw(look, cx)
                        .on_click(cx.listener(move |this, _, window, cx| this.leave_with(settings.clone(), window, cx))),
                    Role::Button,
                    "Settings",
                ))
            })
            .when_some(if let Pick::Project(at) = pick { Some(at) } else { None }, |acts, at| {
                acts.child(labelled(
                    Btn::new("edit", "Edit", Weight::Secondary)
                        .icon("pencil")
                        .draw(look, cx)
                        .on_click(cx.listener(move |this, _, window, cx| this.leave_with(Asked::ProjectMembers(at), window, cx))),
                    Role::Button,
                    "Edit",
                ))
            });
        labelled(
            div()
                .id("project-detail")
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_2))
                .child(div().text_size(look.length(token::TEXT_BASE)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).child(name.clone()))
                .children(members)
                .when(!lines.is_empty(), |pane| {
                    pane.child(
                        div().flex().flex_col().gap(look.length(token::SPACE_1)).my(look.length(token::SPACE_2)).text_size(look.length(token::TEXT_XS)).children(lines.into_iter().map(|(term, value)| {
                            div()
                                .flex()
                                .gap(look.length(token::SPACE_2))
                                .child(div().flex_none().w(look.length(token::SPACE_12) * 2.).text_color(look.color(token::FG_SUBTLE)).child(term))
                                .child(div().min_w_0().child(value))
                        })),
                    )
                })
                .child(acts),
            Role::Region,
            name,
        )
        .into_any_element()
    }
}

/// A project whose file did not read: its name and Fleet's reason under it, dimmed, with nothing to press.
fn unread_row(one: &Unread, look: &Look) -> AnyElement {
    labelled(
        div()
            .id(SharedString::from(format!("unread:{}", one.id)))
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .py(look.length(token::SPACE_1))
            .px(look.length(token::SPACE_3))
            .text_color(look.color(token::FG_MUTED))
            .child(glyph("layers", look.length(token::SPACE_4), look.color(token::FG_SUBTLE)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(div().truncate().child(one.name.clone()))
                    .child(div().text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_SUBTLE)).child(one.said.clone())),
            ),
        Role::ListBoxOption,
        format!("{}: {}", one.name, one.said),
    )
    .into_any_element()
}

/// A heading of the left pane, as `PROJECTS`.
fn caption(said: &'static str, look: &Look) -> AnyElement {
    div()
        .px(look.length(token::SPACE_3))
        .pt(look.length(token::SPACE_2))
        .pb(look.length(token::SPACE_1))
        .text_size(look.length(token::TEXT_2XS))
        .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
        .text_color(look.color(token::FG_SUBTLE))
        .child(said.to_uppercase())
        .into_any_element()
}

fn capitalised(said: &str) -> String {
    let mut chars = said.chars();
    chars.next().map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::titlebar::scenes;

    #[test]
    fn find_keeps_a_project_whose_member_matches_and_new_project_stays() {
        let face = scenes::rest();
        assert_eq!(picks(&face, "", false), vec![Pick::Project(0), Pick::Project(1), Pick::Lone(3), Pick::New], "no All");
        assert_eq!(picks(&face, "pricing", false), vec![Pick::Project(1), Pick::New]);
        assert_eq!(picks(&face, "docs", false), vec![Pick::Lone(3), Pick::New]);
        assert_eq!(picks(&face, "all", true), vec![Pick::New], "All is not a row to find");
    }

    #[test]
    fn the_trigger_reads_the_project_and_its_repositories_muted() {
        let mut face = scenes::rest();
        face.scoped = Some(1);
        assert_eq!(face.chosen_said(), ("Storefront".into(), Some("sample-web, sample-api".into())));
        assert_eq!(face.settings_said(), SharedString::from("Settings for Storefront"));
        face.scoped = None;
        face.chosen = Some(3);
        assert_eq!(face.chosen_said(), ("sample-docs".into(), None), "a repository in no project reads alone");
        assert_eq!(current(&face), Some(Pick::Lone(3)));
        face.chosen = None;
        assert_eq!(face.chosen_said(), (SharedString::default(), None), "with nothing listed the trigger says nothing");
        assert_eq!(current(&face), None);
    }

    #[test]
    fn a_project_that_needs_him_carries_the_mark_and_the_trigger_names_the_others() {
        let mut face = scenes::rest();
        let needing = vec!["storefront".to_string()];
        assert!(needs_him(&face, 1, &needing) && !needs_him(&face, 0, &needing));
        assert_eq!(others_said(&face, &needing), Some("Storefront needs you".to_string()), "on Armada the trigger names Storefront");
        face.scoped = Some(1);
        assert_eq!(others_said(&face, &needing), None, "the window's own project is not another");
        let both = vec!["armada".to_string(), "storefront".to_string()];
        face.scoped = None;
        face.chosen = Some(3);
        assert_eq!(others_said(&face, &both), Some("Armada and Storefront need you".to_string()));
        assert_eq!(others_said(&face, &[]), None);
        assert_eq!(others_said(&face, &["ledger".to_string()]), None, "a project the switcher does not list is not named");
    }

    #[gpui::test]
    fn customize_moves_takes_out_and_adds_places_and_done_sends_the_order_once(cx: &mut gpui::TestAppContext) {
        cx.update(crate::init_app);
        let (bar, cx) = cx.add_window_view(|window, cx| TitleBar::new(window, cx));
        let place = |id: &'static str| crate::titlebar::Place { id, label: id, glyph: "box", shown: true, hideable: true };
        let heard = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let ear = heard.clone();
        let _sub = cx.update(|_, cx| cx.subscribe(&bar, move |_, asked: &crate::titlebar::Asked, _| ear.borrow_mut().push(asked.clone())));
        cx.update(|window, cx| {
            bar.update(cx, |bar, cx| {
                bar.face.places = vec![place("jobs"), place("dashboard"), place("features")];
                bar.face.addable = vec![place("reviews")];
                bar.customize(cx);
                bar.move_place("features", 0, cx);
                bar.take_out("dashboard", cx);
                bar.add_place("reviews", cx);
                bar.customize_done(window, cx);
            })
        });
        let ids: Vec<_> = bar.read_with(cx, |bar, _| bar.face.addable.iter().map(|place| place.id).collect());
        assert_eq!(ids, ["dashboard"], "a place taken out is on + Place's list");
        assert_eq!(*heard.borrow(), [crate::titlebar::Asked::Customize, crate::titlebar::Asked::PlacesDone(vec!["features", "jobs", "reviews"])]);
        assert!(!bar.read_with(cx, |bar, _| bar.face.customizing));
    }

    #[gpui::test]
    fn the_switcher_lists_no_project_and_switching_to_it_puts_the_window_on_no_project(cx: &mut gpui::TestAppContext) {
        cx.update(crate::init_app);
        let (bar, cx) = cx.add_window_view(|window, cx| TitleBar::new(window, cx));
        let served = served();
        bar.update(cx, |bar, cx| {
            bar.set_repositories(&served, cx);
            bar.set_projects(&served, &crate::mock::projects(), cx);
        });
        let face = bar.read_with(cx, |bar, _| bar.face.clone());
        let all = picks(&face, "", true);
        assert_eq!(all[all.len() - 2..], [Pick::NoProject, Pick::New], "last before New project");
        assert!(matches!(all[all.len() - 3], Pick::Lone(_)), "after the repositories in no project: {all:?}");
        assert!(!picks(&face, "", false).contains(&Pick::NoProject), "not while no Job is in no project");
        assert_eq!(picks(&face, "no project", true), vec![Pick::NoProject, Pick::New], "Find finds it by its name");
        bar.update_in(cx, |bar, window, cx| bar.switch_to(Pick::NoProject, window, cx));
        let face = bar.read_with(cx, |bar, _| bar.face.clone());
        assert_eq!(face.chosen_said(), ("No project".into(), None));
        assert_eq!((face.scoped_project(), face.lone_repository(), face.no_project()), (None, None, true));
        assert_eq!(current(&face), Some(Pick::NoProject), "the keys start on its row");
        assert!(picks(&face, "", false).contains(&Pick::NoProject), "the window's own row stays listed");
        // Fleet answers its projects again: the window stays on No project.
        bar.update(cx, |bar, cx| bar.set_projects(&served, &crate::mock::projects(), cx));
        assert!(bar.read_with(cx, |bar, _| bar.face.no_project()));
        // A project picked leaves it.
        bar.update_in(cx, |bar, window, cx| bar.switch_to(Pick::Project(1), window, cx));
        let face = bar.read_with(cx, |bar, _| bar.face.clone());
        assert_eq!((face.scoped_project(), face.no_project()), (Some("storefront"), false));
    }

    #[test]
    fn the_first_nine_projects_carry_their_key() {
        assert_eq!(key_of(0).as_deref(), Some("⌃⌘1"));
        assert_eq!(key_of(8).as_deref(), Some("⌃⌘9"));
        assert_eq!(key_of(9), None);
    }

    fn served() -> Vec<ipc::RepositorySummary> {
        crate::mock::repositories()
    }

    #[test]
    fn the_projects_are_what_fleet_serves_and_one_whose_file_did_not_read_is_left_out() {
        let face = scenes::rest();
        let names: Vec<&str> = face.projects.iter().map(|one| one.name.as_ref()).collect();
        assert_eq!(names, vec!["Armada", "Storefront"]);
        let storefront = &face.projects[1];
        assert_eq!(storefront.id.as_ref(), "storefront");
        assert_eq!(
            storefront.members,
            vec![
                super::super::face::Member { repository: 1, folder: Some("web/checkout".into()) },
                super::super::face::Member { repository: 2, folder: Some("services/pricing".into()) },
            ]
        );
        assert_eq!(storefront.kept.as_ref().map(|place| place.phrase()), Some("on this Mac".to_string()));
    }

    #[test]
    fn a_project_fleet_could_not_read_is_listed_dimmed_with_its_reason_and_is_not_a_pick() {
        let face = scenes::rest();
        let unread: Vec<(&str, &str)> = face.unread.iter().map(|one| (one.name.as_ref(), one.said.as_ref())).collect();
        assert_eq!(unread, vec![("Ledger", "members: a repository is listed twice")], "Fleet's own reason, as it said it");
        assert_eq!(picks(&face, "ledger", true), vec![Pick::New], "it cannot be picked");
        let shown: Vec<&str> = unread_shown(&face, "ledger").iter().map(|one| one.name.as_ref()).collect();
        assert_eq!(shown, vec!["Ledger"], "but Find still lists it");
        assert!(unread_shown(&face, "store").is_empty());
    }

    #[test]
    fn a_member_fleet_serves_no_repository_for_is_left_out_of_its_project() {
        let served = served();
        let read = crate::mock::projects();
        let fewer = &served[..2];
        let listed = super::super::face::projects_of(fewer, &read);
        assert_eq!(listed[1].members.len(), 1, "sample-api is not served here");
        assert_eq!(listed[1].members[0].repository, 1);
    }

    #[test]
    fn a_copy_of_another_macs_project_is_not_one_of_his_own_but_is_listed_after_them() {
        let served = served();
        let json = r#"{"projects":[
            {"id":"own","name":"Armada","rows":[],"members":[],"place":{"place":"this_mac"}},
            {"id":"theirs","name":"Armada","rows":[],"members":[],"place":{"place":"this_mac"},"mac":"866126a3"}],"loose":[],"left_out":[]}"#;
        let read: ipc::Projects = ipc::decode("Projects", json.as_bytes()).expect("projects");
        let ids: Vec<String> = super::super::face::projects_of(&served, &read).iter().map(|one| one.id.to_string()).collect();
        assert_eq!(ids, vec!["own"]);
        let copies: Vec<(String, String)> = super::super::face::copies_of(&served, &read).iter().map(|one| (one.project.id.to_string(), one.mac.to_string())).collect();
        assert_eq!(copies, vec![("theirs".to_string(), "866126a3".to_string())]);
    }

    /// His projects as the mock has them, with a copy of another Mac's after them.
    fn read_with_a_copy() -> ipc::Projects {
        let mut read = crate::mock::projects();
        let mut copy = read.projects[0].clone();
        (copy.id, copy.name, copy.mac) = ("pricing-pro".to_string(), "Pricing".to_string(), Some("mac-pro".to_string()));
        read.projects.push(copy);
        read
    }

    #[test]
    fn the_switcher_lists_a_copy_after_his_own_projects_names_its_mac_and_scopes_the_window_to_it() {
        let mut face = scenes::rest();
        face.copies = super::super::face::copies_of(&served(), &read_with_a_copy());
        let own = face.projects.len();
        let listed: Vec<(usize, &str, Option<&str>)> = face.listed().map(|(at, one, mac)| (at, one.name.as_ref(), mac.map(|mac| mac.as_ref()))).collect();
        assert_eq!(listed, vec![(0, "Armada", None), (1, "Storefront", None), (2, "Pricing", Some("mac-pro"))]);
        let all = picks(&face, "", true);
        assert_eq!(all[..3], [Pick::Project(0), Pick::Project(1), Pick::Project(own)], "the copy follows his own");
        assert!(picks(&face, "pricing", true).contains(&Pick::Project(own)), "Find lists it by its name");
        assert_eq!(super::super::face::from_said(&[ipc::Mac { id: "mac-pro".into(), name: "Studio".into(), ..Default::default() }], "mac-pro"), "from Studio");
        assert_eq!(super::super::face::from_said(&[], "mac-gone"), "from another Mac");
        face.scoped = Some(own);
        assert_eq!(face.scoped_project(), Some("pricing-pro"), "the Jobs list and every project-scoped read take the copy's id");
        assert_eq!(face.chosen_said().0, SharedString::from("Pricing"));
        assert_eq!(face.settings_said(), SharedString::from("Settings for Pricing"));
        assert_eq!(current(&face), Some(Pick::Project(own)));
        assert_eq!(TitleBar::settings_of(Some(Pick::Project(own))), Asked::ProjectSettings(own));
    }

    #[gpui::test]
    fn a_copy_stays_scoped_across_refreshes_and_the_first_project_takes_the_window_once_it_is_not_listed(cx: &mut gpui::TestAppContext) {
        cx.update(crate::init_app);
        let (bar, cx) = cx.add_window_view(|window, cx| TitleBar::new(window, cx));
        let served = served();
        let read = read_with_a_copy();
        bar.update(cx, |bar, cx| {
            bar.set_repositories(&served, cx);
            bar.set_projects(&served, &read, cx);
        });
        let scoped = |bar: &gpui::Entity<TitleBar>, cx: &mut gpui::VisualTestContext| bar.read_with(cx, |bar, _| (bar.face.scoped, bar.face.scoped_project().map(str::to_string)));
        assert_eq!(scoped(&bar, cx), (Some(0), Some("armada".to_string())), "with nothing kept the window opens on the first project");
        bar.update_in(cx, |bar, window, cx| bar.switch_to(Pick::Project(2), window, cx));
        assert_eq!(scoped(&bar, cx), (Some(2), Some("pricing-pro".to_string())));
        // Fleet answers again with one more of his own ahead of the copy: the window stays on the copy.
        let mut more = read.clone();
        let mut extra = more.projects[0].clone();
        (extra.id, extra.name) = ("extra".to_string(), "Extra".to_string());
        more.projects.insert(0, extra);
        bar.update(cx, |bar, cx| bar.set_projects(&served, &more, cx));
        assert_eq!(scoped(&bar, cx), (Some(3), Some("pricing-pro".to_string())), "found by its id among the copies");
        // The same answer again changes nothing.
        bar.update(cx, |bar, cx| bar.set_projects(&served, &more, cx));
        assert_eq!(scoped(&bar, cx), (Some(3), Some("pricing-pro".to_string())));
        // Fleet no longer lists it: the first project.
        let mut without = read.clone();
        without.projects.retain(|one| one.mac.is_none());
        bar.update(cx, |bar, cx| bar.set_projects(&served, &without, cx));
        assert_eq!(scoped(&bar, cx), (Some(0), Some("armada".to_string())));
    }

    #[gpui::test]
    fn with_no_project_the_window_is_on_the_first_repository_in_none_and_with_nothing_on_nothing(cx: &mut gpui::TestAppContext) {
        cx.update(crate::init_app);
        let (bar, cx) = cx.add_window_view(|window, cx| TitleBar::new(window, cx));
        let served = served();
        let none: ipc::Projects = ipc::decode("Projects", br#"{"projects":[],"loose":[],"left_out":[]}"#).expect("projects");
        bar.update(cx, |bar, cx| {
            bar.set_repositories(&served, cx);
            bar.set_projects(&served, &none, cx);
        });
        assert_eq!(bar.read_with(cx, |bar, _| (bar.face.scoped, bar.face.chosen)), (None, Some(0)));
        // Fleet then lists nothing at all.
        bar.update(cx, |bar, cx| {
            bar.set_repositories(&[], cx);
            bar.set_projects(&[], &none, cx);
        });
        assert_eq!(bar.read_with(cx, |bar, _| (bar.face.scoped, bar.face.chosen, bar.face.chosen_said().0)), (None, None, SharedString::default()));
    }

    #[gpui::test]
    fn control_command_and_a_digit_switches_to_that_project_and_one_past_the_last_does_nothing(cx: &mut gpui::TestAppContext) {
        cx.update(crate::init_app);
        let (bar, cx) = cx.add_window_view(|window, cx| TitleBar::new(window, cx));
        let served = served();
        bar.update(cx, |bar, cx| {
            bar.set_repositories(&served, cx);
            bar.set_projects(&served, &crate::mock::projects(), cx);
        });
        bar.update_in(cx, |bar, window, cx| bar.go_to_project(2, window, cx));
        assert_eq!(bar.read_with(cx, |bar, _| bar.face.scoped), Some(1));
        bar.update_in(cx, |bar, window, cx| bar.go_to_project(9, window, cx));
        assert_eq!(bar.read_with(cx, |bar, _| bar.face.scoped), Some(1), "no ninth project");
        bar.update_in(cx, |bar, window, cx| bar.go_to_project(1, window, cx));
        assert_eq!(bar.read_with(cx, |bar, _| bar.face.scoped), Some(0));
    }

    #[gpui::test]
    fn the_keys_themselves_switch_project_and_open_the_switcher_through_the_window(cx: &mut gpui::TestAppContext) {
        cx.update(crate::init_app);
        let (bar, cx) = cx.add_window_view(|window, cx| TitleBar::new(window, cx));
        let served = served();
        bar.update(cx, |bar, cx| {
            bar.set_repositories(&served, cx);
            bar.set_projects(&served, &crate::mock::projects(), cx);
        });
        cx.simulate_keystrokes("ctrl-cmd-2");
        assert_eq!(bar.read_with(cx, |bar, _| bar.face.scoped), Some(1), "⌃⌘2 is the second project");
        cx.simulate_keystrokes("ctrl-cmd-p");
        assert!(bar.read_with(cx, |bar, _| bar.popup == Some(super::super::Popup::Projects)), "⌃⌘P opens the switcher");
    }

    #[test]
    fn a_project_kept_in_a_synced_folder_or_a_bucket_says_where() {
        let served = served();
        let json = r#"{"projects":[
            {"id":"a","name":"A","rows":[],"members":[],"place":{"place":"synced","synced_folder":"iCloud Drive"}},
            {"id":"b","name":"B","rows":[],"members":[],"place":{"place":"cloud","cloud":{"bucket":"s3://b/p"}}},
            {"id":"c","name":"C","rows":[],"members":[],"place":{"place":"cloud","cloud":{"store":{}}}}],"loose":[],"left_out":[]}"#;
        let read: ipc::Projects = ipc::decode("Projects", json.as_bytes()).expect("projects");
        let said: Vec<String> = super::super::face::projects_of(&served, &read).iter().filter_map(|one| one.kept.as_ref().map(|place| place.phrase())).collect();
        assert_eq!(said, vec!["in iCloud Drive", "in s3://b/p", "in cloud storage"]);
    }

    #[gpui::test]
    fn the_palette_lists_the_pickers_projects_and_a_row_scopes_the_window_as_the_picker_does(cx: &mut gpui::TestAppContext) {
        cx.update(crate::init_app);
        let (bar, cx) = cx.add_window_view(|window, cx| TitleBar::new(window, cx));
        let served = served();
        bar.update(cx, |bar, cx| {
            bar.set_repositories(&served, cx);
            bar.set_projects(&served, &read_with_a_copy(), cx);
        });
        let rows = cx.update(|_, cx| crate::palette::project_entries(cx));
        let ids: Vec<&str> = rows.iter().map(|row| row.id.as_str()).collect();
        assert_eq!(&ids[..3], ["nav:project:0", "nav:project:1", "nav:project:2"], "his own, then the copy");
        assert!(rows.iter().all(|row| row.typed_only), "found only while typing");
        assert_eq!(rows[2].label, "Pricing");
        assert_eq!(rows[2].value.as_deref(), Some("from another Mac"), "the copy says its Mac as the picker does");
        bar.update(cx, |bar, cx| bar.scope_to(Some(2), None, cx));
        assert_eq!(bar.read_with(cx, |bar, _| bar.face.scoped_project().map(str::to_string)), Some("pricing-pro".to_string()));
    }

    #[gpui::test]
    fn the_palette_lists_no_project_while_a_job_is_in_none_and_its_row_moves_the_window_onto_it(cx: &mut gpui::TestAppContext) {
        cx.update(crate::init_app);
        let (bar, cx) = cx.add_window_view(|window, cx| TitleBar::new(window, cx));
        let served = served();
        bar.update(cx, |bar, cx| {
            bar.set_repositories(&served, cx);
            bar.set_projects(&served, &read_with_a_copy(), cx);
        });
        let no_project = |cx: &mut gpui::VisualTestContext| cx.update(|_, cx| crate::palette::project_entries(cx)).into_iter().find(|row| row.id == "nav:no-project");
        cx.update(|_, cx| hold_in_no_project(true, cx));
        let row = no_project(cx).expect("listed while a Job is in no project");
        assert_eq!((&*row.label, row.icon, row.typed_only), ("No project", Some("git-branch"), true));
        cx.update(|_, cx| hold_in_no_project(false, cx));
        assert!(no_project(cx).is_none(), "not listed while every Job is in a project");
        bar.update(cx, |bar, cx| bar.show_no_project(cx));
        assert!(bar.read_with(cx, |bar, _| bar.face.no_project()), "the row's act puts the window on No project");
        assert!(no_project(cx).is_some(), "listed while the window is on it");
    }
}
