use gpui::{div, prelude::*, Context, Div, Entity, Window};
use gpui_component::input::InputState;

use super::{words, Onboarding};

pub(super) struct Repository {
    pub(super) name: String,
    pub(super) location: String,
    pub(super) folders: Vec<String>,
}

impl Repository {
    pub(super) fn fixtures() -> Vec<Self> {
        [("shop-web", &[][..]), ("shop-api", &["crates/api", "crates/ipc"][..]), ("shop-docs", &[][..])]
            .into_iter().map(|(name, folders)| Self {
                name: name.to_owned(),
                location: format!("~/Code/{name}"),
                folders: folders.iter().map(|folder| (*folder).to_owned()).collect(),
            }).collect()
    }
}

#[derive(Clone, Copy)]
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
        let repo = match kind {
            Edit::Update(index) => self.repositories.get(index),
            _ => None,
        };
        let name = repo.map_or("", |repo| repo.name.as_str()).to_owned();
        let location = repo.map_or("", |repo| repo.location.as_str()).to_owned();
        let scope = repo.map_or_else(Vec::new, |repo| repo.folders.clone());
        self.repository_editor = Some(RepositoryEditor {
            kind,
            name: cx.new(|cx| InputState::new(window, cx).default_value(name)),
            location: cx.new(|cx| InputState::new(window, cx).default_value(location)),
            folders: cx.new(|cx| InputState::new(window, cx)),
            scope,
            error: None,
        });
        cx.notify();
    }

    fn save_repository(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = &mut self.repository_editor else { return };
        let name = editor.name.read(cx).value().trim().to_owned();
        let location = editor.location.read(cx).value().trim().to_owned();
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
        let mut folders = editor.scope.clone();
        extend_scope(&mut folders, &editor.folders.read(cx).value());
        let repo = Repository { name, location, folders };
        if let Some(row) = index.and_then(|index| self.repositories.get_mut(index)) {
            *row = repo;
        } else {
            self.repositories.push(repo);
        }
        self.repository_editor = None;
        cx.notify();
    }

    pub(super) fn repository_cards(&self, cx: &mut Context<Self>) -> Div {
        let look = &self.look;
        let row = || div().flex().flex_wrap().gap(look.length("item-gap"));
        div().flex().flex_col().gap(look.length("panel-gap"))
            .child(div().flex().flex_wrap().justify_between().items_center().gap(look.length("item-gap"))
                .child(div().font_weight(look.weight("title-weight")).child(words::get("onboarding.repositories")))
                .child(row().children([Edit::Existing, Edit::Clone, Edit::New].into_iter().map(|mode| {
                    self.action(mode.title(), true, false, cx, move |this, window, cx| this.edit_repository(mode, window, cx))
                }))))
            .when_some(self.repository_editor.as_ref(), |card, editor| card.child(self.card()
                .child(words::get(editor.kind.title()))
                .child(words::get("repos.fixture"))
                .child(self.search_field("repos.name", "repos.name", &editor.name))
                .child(self.search_field("repos.location", "repos.location", &editor.location))
                .child(self.search_field("repos.folders", "repos.folders", &editor.folders))
                .children(editor.error.map(|error| div().text_color(look.color("warning")).child(words::get(error))))
                .child(row()
                    .child(self.action("repos.add_folder", true, false, cx, |this, window, cx| {
                        if let Some(editor) = &mut this.repository_editor {
                            extend_scope(&mut editor.scope, &editor.folders.read(cx).value());
                            editor.folders.update(cx, |input, cx| input.set_value("", window, cx));
                            cx.notify();
                        }
                    })))
                .children(editor.scope.iter().enumerate().map(|(index, folder)| {
                    crate::chartroom::list_row(look).id(format!("setup.folder:{folder}")).child(div().flex_1().child(folder.clone()))
                        .child(self.action("repos.remove_folder", true, false, cx, move |this, _, cx| {
                            if let Some(editor) = &mut this.repository_editor {
                                if index < editor.scope.len() {
                                    editor.scope.remove(index);
                                    cx.notify();
                                }
                            }
                        }))
                }))
                .child(row()
                    .child(self.action("repos.cancel", true, false, cx, |this, _, cx| {
                        this.repository_editor = None;
                        cx.notify();
                    }))
                    .child(self.action("repos.save", true, true, cx, Self::save_repository)))))
            .child(row().children(self.repositories.iter().enumerate().map(|(index, repo)| {
                crate::chartroom::card(look, look.color("surface-container-low"))
                    .id(format!("setup.repo:{}", repo.name))
                    .flex_1().min_w(look.length("repo-card-min")).p(look.length("rail-padding"))
                    .gap(look.length("caption-gap"))
                    .child(div().font_weight(look.weight("title-weight")).child(repo.name.clone()))
                    .child(div().text_size(look.length("label-text")).text_color(look.color("on-surface-variant"))
                        .child(repo.location.clone()).child(div().child(if repo.folders.is_empty() {
                            words::get("repos.all").to_owned()
                        } else { repo.folders.join(", ") })))
                    .child(row().child(self.action("repos.edit", true, false, cx, move |this, window, cx| {
                        this.edit_repository(Edit::Update(index), window, cx);
                    })).child(self.action("repos.remove", true, false, cx, move |this, _, cx| {
                        if index < this.repositories.len() {
                            this.repositories.remove(index);
                            this.repo = this.repo.min(this.repositories.len().saturating_sub(1));
                            this.repository_editor = None;
                            cx.notify();
                        }
                    })))
            })))
    }
}

fn extend_scope(scope: &mut Vec<String>, input: &str) {
    for folder in input.split(',').map(str::trim).filter(|folder| !folder.is_empty()) {
        if !scope.iter().any(|existing| existing == folder) {
            scope.push(folder.to_owned());
        }
    }
}
