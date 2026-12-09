use gpui::{div, prelude::*, Context, Div, Entity, Role, Window};
use gpui_component::{Selectable, button::{Button, ButtonVariants}, input::InputState};

use super::{visual_probe::{self, Fault}, words, Onboarding, SkiffKind};

pub(super) struct Repository {
    pub(super) name: String,
    pub(super) location: String,
    pub(super) folders: Vec<String>,
    pub(super) sample: Option<&'static str>,
    source: &'static str,
}

pub(super) struct RemovedRepository {
    index: usize,
    repository: Repository,
}

impl Repository {
    pub(super) fn kickoff_examples() -> Vec<Self> {
        ["armada-mac", "fleetd", "armada-pocket"].into_iter().map(|name| Self {
            name: name.to_owned(), location: format!("~/Code/{name}"), folders: Vec::new(),
            sample: None, source: "repos.source_local",
        }).collect()
    }

    pub(super) fn fixtures() -> Vec<Self> {
        [("shop-web", &[][..]), ("shop-api", &["crates/api", "crates/ipc"][..]), ("shop-docs", &[][..])]
            .into_iter().map(|(name, folders)| Self {
                sample: Some(name), name: name.to_owned(),
                location: format!("~/Code/{name}"),
                source: "repos.source_local",
                folders: folders.iter().map(|folder| (*folder).to_owned()).collect(),
            }).collect()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Edit {
    Existing,
    Clone,
    New,
    Update(usize),
}

impl Edit {
    fn title(self) -> &'static str {
        match self {
            Self::Existing => "repos.add",
            Self::Clone => "repos.clone",
            Self::New => "repos.new",
            Self::Update(_) => "repos.edit",
        }
    }
}

pub(super) struct RepositoryEditor {
    kind: Edit,
    pub(super) name: Entity<InputState>,
    pub(super) location: Entity<InputState>,
    pub(super) folders: Entity<InputState>,
    scope: Vec<String>,
    error: Option<&'static str>,
}

impl Onboarding {
    fn edit_repository(&mut self, kind: Edit, window: &mut Window, cx: &mut Context<Self>) {
        if self.repository_editor.as_ref().is_some_and(|editor| editor.kind == kind) {
            return;
        }
        let repo = match kind {
            Edit::Update(index) => self.repositories.get(index),
            _ => None,
        };
        let name = repo.map_or("", |repo| repo.name.as_str()).to_owned();
        let location = repo.map_or("", |repo| repo.location.as_str()).to_owned();
        let scope = repo.map_or_else(Vec::new, |repo| repo.folders.clone());
        self.repository_add_open = false;
        self.repository_remove = None;
        let filter = cx.new(|cx| InputState::new(window, cx).placeholder(words::get("repos.filter_folders")));
        cx.observe(&filter, |_, _, cx| cx.notify()).detach();
        let location = cx.new(|cx| InputState::new(window, cx).default_value(location));
        cx.observe(&location, |_, _, cx| cx.notify()).detach();
        self.repository_editor = Some(RepositoryEditor {
            kind,
            name: cx.new(|cx| InputState::new(window, cx).default_value(name)),
            location,
            folders: filter,
            scope,
            error: None,
        });
        cx.notify();
    }

    fn browse_repository(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.repository_editor.as_ref() else { return };
        let name = editor.name.clone();
        let location = editor.location.clone();
        let selected = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: false, directories: true, multiple: false, prompt: None,
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = selected.await else { return };
            let Some(path) = paths.first() else { return };
            let _ = this.update_in(cx, |this, window, cx| {
                if !this.repository_editor.as_ref().is_some_and(|editor| editor.location == location) {
                    return;
                }
                location.update(cx, |input, cx| input.set_value(path.to_string_lossy().into_owned(), window, cx));
                if name.read(cx).value().trim().is_empty() {
                    if let Some(folder) = path.file_name() {
                        name.update(cx, |input, cx| input.set_value(folder.to_string_lossy().into_owned(), window, cx));
                    }
                }
                cx.notify();
            });
        }).detach();
    }

    fn save_repository(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = &mut self.repository_editor else { return };
        let location = editor.location.read(cx).value().trim().to_owned();
        let draft_name = editor.name.read(cx).value();
        let name = if !matches!(editor.kind, Edit::Existing | Edit::Clone) || !draft_name.trim().is_empty() {
            draft_name.trim().to_owned()
        } else {
            repository_name(&location).to_owned()
        };
        if name.is_empty() || location.is_empty() {
            editor.error = Some("repos.required");
            cx.notify();
            return;
        }
        let index = match editor.kind {
            Edit::Update(index) => Some(index),
            _ => None,
        };
        if self.repositories.iter().enumerate().any(|(at, repo)| Some(at) != index && repo.name == name) {
            editor.error = Some("repos.duplicate");
            cx.notify();
            return;
        }
        let folders = editor.scope.clone();
        let source = match editor.kind {
            Edit::Existing => "repos.source_local",
            Edit::Clone => "repos.source_clone",
            Edit::New => "repos.source_new",
            Edit::Update(index) => self.repositories.get(index).map_or("repos.source_local", |repo| repo.source),
        };
        let sample = index.and_then(|index| self.repositories.get(index))
            .filter(|old| old.name == name && old.location == location).and_then(|old| old.sample);
        let repo = Repository { name, location, folders, source, sample };
        if let Some(row) = index.and_then(|index| self.repositories.get_mut(index)) {
            if let Some(voyage) = self.voyage.as_mut().filter(|voyage| voyage.repo == row.name) {
                voyage.repo = repo.name.clone();
            }
            *row = repo;
        } else {
            self.repositories.push(repo);
        }
        self.repository_editor = None;
        self.repository_examples = false;
        self.crew_initialized = false;
        self.post_enabled.fill(false);
        cx.notify();
    }

    fn linked_repository_work(&self, index: usize) -> (Option<&str>, bool) {
        let Some(repo) = self.repositories.get(index) else { return (None, false) };
        let Some(voyage) = self.voyage.as_ref().filter(|voyage| voyage.repo == repo.name)
            else { return (None, false) };
        let running = !voyage.stopped && voyage.decision.is_none();
        let skiff = self.skiffs.get(&SkiffKind::CheckInvestigation).is_some_and(|skiff| !skiff.ended);
        (running.then_some(voyage.title.as_str()), skiff)
    }

    fn request_repository_removal(&mut self, index: usize, cx: &mut Context<Self>) {
        self.repository_add_open = false;
        self.repository_editor = None;
        self.repository_remove = Some(index);
        cx.notify();
    }

    fn confirm_repository_removal(&mut self, stop_work: bool, cx: &mut Context<Self>) {
        let Some(index) = self.repository_remove else { return };
        let (voyage, skiff) = self.linked_repository_work(index);
        let stop_voyage = voyage.is_some();
        if (stop_voyage || skiff) && !stop_work {
            cx.notify();
            return;
        }
        if stop_voyage {
            self.crew_run = None;
            if let Some(voyage) = &mut self.voyage {
                voyage.stopped = true;
            }
        }
        if skiff {
            if let Some(skiff) = self.skiffs.get_mut(&SkiffKind::CheckInvestigation) {
                skiff.ended = true;
            }
        }
        self.repository_remove = None;
        if index < self.repositories.len() {
            let repository = self.repositories.remove(index);
            self.repository_examples = false;
            self.repo = (self.repo - usize::from(index < self.repo)).min(self.repositories.len().saturating_sub(1));
            self.repository_undo = (!stop_voyage && !skiff).then_some(RemovedRepository { index, repository });
        }
        cx.notify();
    }

    fn undo_repository_removal(&mut self, cx: &mut Context<Self>) {
        if let Some(removed) = self.repository_undo.take() {
            let index = removed.index.min(self.repositories.len());
            if !self.repositories.is_empty() && index <= self.repo {
                self.repo += 1;
            }
            self.repositories.insert(index, removed.repository);
            self.repository_remove = None;
            self.repository_editor = None;
            cx.notify();
        }
    }

    fn repository_confirmation(&self, cx: &mut Context<Self>) -> Option<Div> {
        let index = self.repository_remove?;
        let repository = self.repositories.get(index)?;
        let (voyage, skiff) = self.linked_repository_work(index);
        let in_use = voyage.is_some() || skiff;
        let look = &self.look;
        Some(self.card()
            .child(div().font_weight(look.weight("title-weight"))
                .child(format!("{} {}", words::get("repos.remove_title"), repository.name)))
            .child(words::get(if in_use { "repos.stop_detail" } else { "repos.remove_detail" }))
            .children(voyage.map(|name| crate::chartroom::list_row(look)
                .child(words::get("onboarding.voyage")).child(name.to_owned())))
            .when(skiff, |panel| panel.child(crate::chartroom::list_row(look)
                .child(words::get("skiffs.investigation"))))
            .child(div().flex().justify_end().gap(look.length("item-gap"))
                .child(self.action("repos.cancel", true, false, cx, |this, _, cx| {
                    this.repository_remove = None;
                    cx.notify();
                }))
                .child(self.action(if in_use { "repos.stop_remove" } else { "repos.confirm_remove" }, true, true, cx,
                    move |this, _, cx| this.confirm_repository_removal(in_use, cx)))))
    }

    fn start_fresh_repositories(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.repository_examples || self.workspace_entered {
            return;
        }
        self.repositories.clear();
        self.repo = 0;
        self.repository_examples = false;
        if self.kickoff_request.read(cx).value().as_str() == words::get("onboarding.request_example") {
            self.kickoff_request.update(cx, |input, cx| input.set_value("", window, cx));
        }
        self.repository_undo = None;
        if self.project.read(cx).value().as_str() == "Shop" {
            self.project.update(cx, |input, cx| input.set_value("", window, cx));
        }
        self.edit_repository(Edit::New, window, cx);
    }

    fn repository_choices(&self, cx: &mut Context<Self>) -> Div {
        let look = &self.look;
        div().flex().flex_wrap().gap(look.length("item-gap"))
            .children([
                (Edit::Existing, "repos.existing_detail", "folder"),
                (Edit::Clone, "repos.clone_detail", "download"),
                (Edit::New, "repos.new_detail", "plus"),
            ].into_iter().map(|(mode, detail, icon)| {
                let key = mode.title();
                let name = words::get(key);
                let selected = self.repository_editor.as_ref().is_some_and(|editor| editor.kind.title() == key);
                let button = Button::new(key).ghost().selected(selected).w_full().h(look.length("repo-choice-height"))
                    .bg(look.color("surface-container-low")).border(look.length("hairline"))
                    .border_color(look.color(if selected { "primary" } else { "outline-variant" })).rounded(look.length("item-radius"))
                    .accessibility_label(name)
                    .child(div().w_full().flex().flex_col().items_start().gap(look.length("caption-gap"))
                        .child(gpui::svg().path(crate::assets::icon_path(icon))
                            .size(look.length("glyph-size")).text_color(look.color("secondary")))
                        .child(div().font_weight(look.weight("title-weight")).child(name))
                        .child(div().text_size(look.length("label-text"))
                            .text_color(look.color("on-surface-variant")).child(words::get(detail))))
                    .on_click(cx.listener(move |this, _, window, cx| this.edit_repository(mode, window, cx)));
                crate::labels::labelled(div().id(key).flex_1().min_w(look.length("repo-card-min"))
                    .child(armada_mac_ui::interaction::hover_feedback(look, key, true, button)), Role::Button, name)
            }))
    }

    fn repository_scope(&self, editor: &RepositoryEditor, cx: &mut Context<Self>) -> Div {
        let look = &self.look;
        let query = editor.folders.read(cx).value();
        let filter = query.trim().to_lowercase();
        let mut folders = editor.scope.clone();
        if let Edit::Update(index) = editor.kind {
            if let Some(repo) = self.repositories.get(index) {
                let examples = match repo.sample {
                    Some("shop-web") => &["src", "tests", "docs"][..],
                    Some("shop-api") => &["crates/api", "crates/ipc", "crates/shared", "docs", "scripts", ".config"][..],
                    Some("shop-docs") => &["docs", "assets"][..],
                    _ => &[],
                };
                for candidate in examples {
                    if !folders.iter().any(|folder| folder == candidate) {
                        folders.push((*candidate).to_owned());
                    }
                }
            }
        }
        let whole = editor.scope.is_empty();
        let all = words::get("repos.all");
        let mono = || div().font_family("Fragment Mono").text_size(look.length("label-text"))
            .text_color(look.color("on-surface-variant"));
        let propose_folder = !filter.is_empty() && !folders.iter().any(|folder| folder.to_lowercase().contains(&filter));
        let clear_scope = cx.listener(|this, _: &gpui_base::CheckboxState, _, cx| {
            if let Some(editor) = &mut this.repository_editor {
                editor.scope.clear();
                cx.notify();
            }
        });
        div().flex().flex_col().bg(look.color("surface-dim")).rounded(look.length("item-radius"))
            .border(look.length("hairline")).border_color(look.color("outline-variant"))
            .child(crate::labels::labelled(div().id("repo.scope.whole").border_b(look.length("hairline"))
                .border_color(look.color("outline-variant")).px(look.length("repo-column-gap")).py(look.length("item-gap"))
                .child(gpui_base::Checkbox::new("repo.scope.all").checked(whole).disabled(whole)
                    .w_full().flex().items_center().gap(look.length("item-gap")).accessibility_label(all)
                    .child(crate::chartroom::check_indicator(look, whole)).child(div().flex_1().child(all))
                    .child(mono().child(editor.location.read(cx).value()))
                    .on_change(move |state, _, window, cx| clear_scope(&state, window, cx))), Role::CheckBox, all))
            .child(div().flex().items_center().gap(look.length("item-gap")).px(look.length("repo-column-gap"))
                .border_b(look.length("hairline")).border_color(look.color("outline-variant"))
                .child(gpui::svg().path(crate::assets::icon_path("search")).size(look.length("repo-folder-icon"))
                    .text_color(look.color("on-surface-variant")))
                .child(crate::labels::labelled(div().id("repos.every_folder").flex_1()
                    .child(gpui_component::input::Input::new(&editor.folders).appearance(false)),
                    Role::TextInput, words::get("repos.filter_folders")))
                .child(mono().child(format!("{} {}", words::get("repos.folders_in"), editor.name.read(cx).value()))))
            .child(div().id("repo.scope-folders").max_h(look.length("repo-scope-list-height")).overflow_y_scroll()
                .children(folders.into_iter().filter(|folder| folder.to_lowercase().contains(&filter)).map(|folder| {
                let included = editor.scope.contains(&folder);
                let key = format!("repo.scope.{folder}");
                let control_name = folder.clone();
                let change = cx.listener(move |this, state: &gpui_base::CheckboxState, _, cx| {
                    if let Some(editor) = &mut this.repository_editor {
                        if *state == gpui_base::CheckboxState::Checked {
                            if !editor.scope.contains(&folder) {
                                editor.scope.push(folder.clone());
                            }
                        } else {
                            editor.scope.retain(|path| path != &folder);
                        }
                        cx.notify();
                    }
                });
                crate::labels::labelled(div().id(key.clone()).px(look.length("repo-column-gap")).py(look.length("repo-row-padding")).border_b(look.length("hairline"))
                    .border_color(look.color("outline-variant").opacity(0.4))
                    .child(gpui_base::Checkbox::new(key).w_full().flex().items_center()
                        .gap(look.length("item-gap")).checked(included).accessibility_label(control_name.clone())
                        .child(crate::chartroom::check_indicator(look, included))
                        .child(gpui::svg().path(crate::assets::icon_path("folder")).size(look.length("repo-folder-icon")).text_color(look.color("secondary")))
                        .child(mono().child(control_name.clone()))
                        .on_change(move |state, _, window, cx| change(&state, window, cx))),
                    Role::CheckBox, control_name)
            })))
            .when(propose_folder, |panel| panel.child(self.action("repos.add_folder", true, false, cx, |this, window, cx| {
                if let Some(editor) = &mut this.repository_editor {
                    extend_scope(&mut editor.scope, &editor.folders.read(cx).value());
                    editor.folders.update(cx, |input, cx| input.set_value("", window, cx));
                    cx.notify();
                }
            })))
    }

    pub(super) fn repository_cards(&self, columns: usize, cx: &mut Context<Self>) -> Div {
        let look = &self.look;
        let row = || div().flex().flex_wrap().gap(look.length("item-gap"));
        div().flex().flex_col().gap(look.length("panel-gap"))
            .child(div().flex().flex_wrap().justify_between().items_center().gap(look.length("item-gap"))
                .child(div().flex().items_center().gap(look.length("item-gap"))
                    .child(div().font_weight(look.weight("title-weight")).child(
                        if self.project.read(cx).value().trim().is_empty() { words::get("onboarding.repositories").to_owned() }
                        else { format!("{} {}", words::get("repos.in_project"), self.project.read(cx).value().trim()) }))
                    .child(div().px(look.length("item-gap")).rounded(look.length("pill-radius"))
                        .bg(look.color("surface-container-highest")).text_size(look.length("label-text"))
                        .text_color(look.color("on-surface-variant"))
                        .child(format!("{} {}", self.repositories.len(), words::get("repos.count")))))
                .child(row()
                    .when(self.repository_examples && !self.workspace_entered, |actions| actions.child(
                        self.action("repos.start_fresh", true, false, cx, Self::start_fresh_repositories)))
                    .when(self.repositories.is_empty() && !self.workspace_entered, |actions| actions.child(
                        self.action("repos.load_example", true, false, cx, |this, window, cx| {
                            this.repositories = Repository::fixtures();
                            this.project.update(cx, |input, cx| input.set_value("Shop", window, cx));
                            this.repository_examples = true;
                            this.crew_initialized = true;
                            this.post_enabled.fill(true);
                            this.repository_editor = None;
                            this.repository_add_open = false;
                            cx.notify();
                        })))
                    .child(self.action("repos.add_repository", true, false, cx, |this, _, cx| {
                        this.repository_add_open = !this.repository_add_open;
                        this.repository_editor = None;
                        this.repository_remove = None;
                        cx.notify();
                    }))))
            .when(self.repository_add_open || self.repository_editor.as_ref().is_some_and(|editor| !matches!(editor.kind, Edit::Update(_))), |card| {
                card.child(crate::chartroom::card(look, look.color("surface-container-low"))
                    .p(look.length("repo-editor-padding")).gap(look.length("repo-card-gap")).border_color(look.color("primary").opacity(0.4))
                    .child(div().flex().items_start().gap(look.length("item-gap")).pb(look.length("repo-section-gap"))
                        .border_b(look.length("hairline")).border_color(look.color("outline-variant").opacity(0.6))
                        .child(div().flex_1().min_w_0().child(self.repository_choices(cx)))
                        .child(self.action("repos.cancel", true, false, cx, |this, _, cx| {
                            this.repository_editor = None;
                            this.repository_add_open = false;
                            cx.notify();
                        })))
                    .when_some(self.repository_editor.as_ref(), |panel, editor| {
                        let location_label = words::get(match editor.kind {
                            Edit::Existing => "repos.local_path",
                            Edit::Clone => "repos.remote_url",
                            Edit::New => "repos.new_path",
                            Edit::Update(_) => unreachable!("scope has a dedicated editor"),
                        });
                        let location = editor.location.read(cx).value();
                        let detected = repository_name(location.trim());
                        panel.when(matches!(editor.kind, Edit::New), |panel| {
                            panel.child(self.search_field("repos.name", "repos.name", &editor.name))
                        })
                            .child(div().flex().flex_col().gap(look.length("repo-row-padding"))
                                .child(div().flex().items_center().justify_between()
                                    .child(div().child(location_label))
                                    .when(!detected.is_empty() && !matches!(editor.kind, Edit::New), |header| {
                                        header.child(div().font_family("Fragment Mono").text_size(look.length("label-text"))
                                            .text_color(look.color("secondary"))
                                            .child(format!("{} {detected}", words::get("repos.detected"))))
                                    }))
                                .child(div().flex().items_center().gap(look.length("item-gap"))
                                    .child(crate::labels::labelled(div().id("repos.location").min_w_0().flex_1()
                                        .child(gpui_component::input::Input::new(&editor.location)), Role::TextInput, location_label))
                                    .when(matches!(editor.kind, Edit::Existing), |fields| fields
                                        .child(self.action("repos.browse", true, false, cx, Self::browse_repository)))))
                            .children(editor.error.map(|error| div().text_color(look.color("warning")).child(words::get(error))))
                            .child(div().flex().justify_end().child(self.action("repos.save", true, true, cx, Self::save_repository)))
                    }))
            })
            .when(self.repositories.is_empty() && self.repository_editor.is_none(), |card| card.child(
                crate::chartroom::list_row(look).child(words::get("repos.empty"))))
            .children(self.repository_confirmation(cx))
            .when_some(self.repository_undo.as_ref(), |card, removed| {
                let can_restore = !self.repositories.iter().any(|repo| repo.name == removed.repository.name);
                card.child(crate::chartroom::list_row(look)
                    .child(div().flex_1().child(format!("{} {}", words::get("repos.removed"), removed.repository.name)))
                    .child(self.action("repos.undo", can_restore, false, cx, |this, _, cx| this.undo_repository_removal(cx))))
            })
            .when_some(self.repository_editor.as_ref().filter(|editor| matches!(editor.kind, Edit::Update(_))), |card, editor| {
                card.child(crate::chartroom::card(look, look.color("surface-container-low"))
                    .p(look.length("repo-editor-padding")).gap(look.length("repo-card-gap")).border_color(look.color("primary").opacity(0.4))
                    .child(div().flex().items_center().justify_between()
                        .child(div().flex().items_center().gap(look.length("item-gap"))
                            .child(gpui::svg().path(crate::assets::icon_path("folder-cog")).size(look.length("repo-editor-icon")).text_color(look.color("primary")))
                            .child(div().font_weight(look.weight("title-weight")).child(format!("{} · {}",
                                words::get("repos.folder_scope"), editor.name.read(cx).value()))))
                        .child(div().font_family("Fragment Mono").text_size(look.length("label-text"))
                            .text_color(look.color("on-surface-variant")).child(editor.location.read(cx).value())))
                    .child(self.repository_scope(editor, cx))
                    .children(editor.error.map(|error| div().text_color(look.color("warning")).child(words::get(error))))
                    .child(row().justify_end()
                        .child(self.action("repos.cancel", true, false, cx, |this, _, cx| {
                            this.repository_editor = None;
                            cx.notify();
                        }))
                        .child(self.action("repos.apply_scope", true, true, cx, Self::save_repository))))
            })
            .children(self.repositories.chunks(columns).enumerate().map(|(row_index, repos)| {
                div().flex().gap(look.length("repo-column-gap")).children((0..columns).map(|column| {
                    let Some(repo) = repos.get(column) else { return div().flex_1().min_w_0().into_any_element(); };
                    let index = row_index * columns + column;
                    let explicit_scope = !repo.folders.is_empty();
                    let mono = || div().font_family("Fragment Mono").text_size(look.length("label-text")).line_height(look.length("setup-label-line"));
                    let id = format!("repo.{}", repo.name);
                    let card = crate::chartroom::card(look, look.color("surface-container-low"))
                        .id(format!("setup.repo:{}", repo.name)).relative().rounded(look.length("item-radius"))
                        .flex_1().min_w_0().p(look.length("repo-card-padding")).gap(look.length("repo-section-gap"))
                        .when(matches!(repo.sample, Some("shop-web" | "shop-api")), |card| {
                            card.border_color(look.color("primary").opacity(0.4))
                        })
                        .when(visual_probe::fault(cx, Fault::Corners), |mut card| {
                            card.style().corner_radii.bottom_left = Some(gpui::Pixels::ZERO.into());
                            card.style().corner_radii.bottom_right = Some(gpui::Pixels::ZERO.into());
                            card
                        });
                    let title = div().relative().truncate().font_family("Voyage Label").font_weight(look.weight("title-weight"))
                        .when(visual_probe::fault(cx, Fault::Weight), |title| title.font_weight(look.weight("regular-weight")))
                        .child(repo.name.clone());
                    let title = visual_probe::part(title, cx, format!("{id}.title"), Some(id.clone()));
                    let card = card.child(div().flex().flex_col().gap(look.length("caption-gap"))
                        .child(div().flex().items_center().justify_between().gap(look.length("item-gap"))
                            .child(title)
                            .child(mono().flex_shrink_0().text_color(look.color(if repo.source == "repos.source_local" { "secondary" } else { "primary" })).child(words::get(repo.source))))
                        .child(mono().truncate().text_color(look.color("on-surface-variant")).child(repo.location.clone()))
                        .child(mono().truncate().text_color(look.color(if explicit_scope { "primary" } else { "on-surface-variant" }))
                            .child(if explicit_scope { repo.folders.join(", ") } else { words::get("repos.all").to_owned() })));
                    let card = if visual_probe::fault(cx, Fault::Footer) {
                        card
                    } else {
                        let footer = row().relative().border_t(look.length("hairline"))
                            .border_color(look.color("outline-variant").opacity(0.5))
                            .pt(look.length("item-gap")).child(self.action("repos.edit", true, false, cx, move |this, window, cx| {
                                this.edit_repository(Edit::Update(index), window, cx);
                            })).child(self.action("repos.remove", true, false, cx, move |this, _, cx| {
                                this.request_repository_removal(index, cx);
                            }));
                        card.child(visual_probe::part(footer, cx, format!("{id}.footer"), Some(id.clone())))
                    };
                    visual_probe::part(card, cx, id, None).into_any_element()
                }))
            }))
    }
}

fn extend_scope(scope: &mut Vec<String>, input: &str) {
    for folder in input.split(',').map(str::trim).filter(|folder| !folder.is_empty()) {
        if !scope.iter().any(|existing| existing == folder) {
            scope.push(folder.to_owned());
        }
    }
}

fn repository_name(location: &str) -> &str {
    let name = location.trim_end_matches('/').rsplit(['/', ':']).next().unwrap_or_default();
    name.strip_suffix(".git").unwrap_or(name)
}
