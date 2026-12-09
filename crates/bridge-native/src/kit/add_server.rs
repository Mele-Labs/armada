use std::collections::BTreeMap;

use gpui::{div, prelude::*, AnyElement, Context, Entity, Focusable as _, Role, Window};
use gpui_component::input::{Input, InputState};
use ipc::{AddKitServer, KitServerScope, ServerAddress};

use super::{Kind, KitScreen, Pane, Source};
use crate::labels::labelled;
use crate::look::{token, Look};
use crate::titlebar::parts::{card, Btn, Weight};

pub(super) struct ServerForm {
    name: Entity<InputState>,
    url: Entity<InputState>,
    program: Entity<InputState>,
    args: Vec<Entity<InputState>>,
    headers: Vec<(Entity<InputState>, Entity<InputState>)>,
    local: bool,
    scope: Option<KitServerScope>,
    route_manifest: Option<String>,
    project_manifests: Vec<ipc::ManifestId>,
    project_name: String,
    saving: bool,
    error: Option<String>,
}

fn input(
    window: &mut Window,
    cx: &mut Context<KitScreen>,
    hint: &'static str,
    masked: bool,
) -> Entity<InputState> {
    cx.new(|cx| {
        let mut state = InputState::new(window, cx).placeholder(hint);
        if masked {
            state.set_masked(true, window, cx);
        }
        state
    })
}

fn field(
    id: impl Into<gpui::ElementId>,
    name: &'static str,
    input: &Entity<InputState>,
    look: &Look,
) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(look.length(token::SPACE_1))
        .child(name)
        .child(labelled(
            div()
                .id(id)
                .key_context(crate::keymap::TEXT_BOX)
                .child(Input::new(input)),
            Role::TextInput,
            name,
        ))
        .into_any_element()
}

impl KitScreen {
    pub(super) fn start_add_for_kind(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.kind != Kind::Servers {
            return self.start_add(window, cx);
        }
        if self.adding_server.is_some() {
            return;
        }
        let name = input(window, cx, "stitch", false);
        let focus = name.read(cx).focus_handle(cx);
        self.adding_server = Some(ServerForm {
            name,
            url: input(window, cx, "https://", false),
            program: input(window, cx, "/path/to/program", false),
            args: Vec::new(),
            headers: Vec::new(),
            local: false,
            scope: None,
            route_manifest: self.scope.repositories.first().cloned(),
            project_name: self.scope.name.clone(),
            project_manifests: if !self.scope.selected {
                Vec::new()
            } else {
                self.scope
                    .repositories
                    .iter()
                    .map(|id| ipc::ManifestId::carried(id.as_str()))
                    .collect()
            },
            saving: false,
            error: None,
        });
        window.focus(&focus, cx);
        cx.notify();
    }

    pub(super) fn close_add_server(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.adding_server.as_ref().is_some_and(|form| form.saving) {
            return;
        }
        self.adding_server = None;
        self.focus(Pane::List, window, cx);
        cx.notify();
    }

    pub(super) fn leave_add_server(&mut self) {
        if !self.adding_server.as_ref().is_some_and(|form| form.saving) {
            self.adding_server = None;
        }
    }

    fn submit_server(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let port = self.port(cx);
        let Some(form) = self.adding_server.as_mut() else {
            return;
        };
        let Some(scope) = form.scope.filter(|_| !form.saving) else {
            return;
        };
        let value = |input: &Entity<InputState>| input.read(cx).value().to_string();
        let mut headers = BTreeMap::new();
        let address = if form.local {
            ServerAddress::Stdio {
                command: value(&form.program).trim().to_string(),
                args: form.args.iter().map(value).collect(),
            }
        } else {
            for (header, secret) in &form.headers {
                let header = value(header).trim().to_string();
                let secret = value(secret);
                if header.is_empty()
                    || secret.is_empty()
                    || headers
                        .keys()
                        .any(|name: &String| name.eq_ignore_ascii_case(&header))
                {
                    form.error = Some(
                        "Enter a name and value for each header. Header names must be unique."
                            .into(),
                    );
                    cx.notify();
                    return;
                }
                headers.insert(header, secret);
            }
            ServerAddress::Http {
                url: value(&form.url).trim().to_string(),
            }
        };
        let name = value(&form.name).trim().to_string();
        let has_address = match &address {
            ServerAddress::Stdio { command, .. } => !command.is_empty(),
            ServerAddress::Http { url } => !url.is_empty(),
        };
        if name.is_empty() || !has_address {
            form.error = Some("Enter a server name and its URL or command.".into());
            cx.notify();
            return;
        }
        if let Source::Mock(kit) = &mut self.source {
            if kit.servers.iter().any(|row| row.name == name) {
                form.error = Some("Kit already has a server with that name.".into());
                cx.notify();
                return;
            }
            kit.servers.push(ipc::KitServerRow {
                name,
                address,
                drones: ipc::ReachesDrones::from_wire(match scope {
                    KitServerScope::ThisProject => "no",
                    KitServerScope::AllProjects => "yes",
                })
                .expect("server reach"),
                manifest: (scope == KitServerScope::ThisProject)
                    .then(|| ipc::ManifestReach::from_wire("extended").expect("project reach")),
                resolves: true,
                added_at: ipc::Instant::carried("2026-11-01T09:00:00Z"),
                by: ipc::Actor::from_wire("human").expect("human actor"),
            });
            self.close_add_server(window, cx);
            self.read_mock(cx);
            return;
        }
        let (Some(port), Some(manifest)) = (port, form.route_manifest.as_deref()) else {
            form.error = Some("Open Kit from a connected project to add a server.".into());
            cx.notify();
            return;
        };
        let project_manifests = match scope {
            KitServerScope::ThisProject => form.project_manifests.clone(),
            KitServerScope::AllProjects => Vec::new(),
        };
        let request = AddKitServer {
            name,
            address,
            scope: Some(scope),
            headers,
            project_manifests,
        };
        let manifest = manifest.to_string();
        let ask = super::wire::add_server(port, &manifest, &request, cx);
        form.saving = true;
        form.error = None;
        cx.notify();
        self.work.insert(
            "add-server",
            cx.spawn_in(window, async move |this, cx| {
                let result = ask.await;
                let _ = this.update_in(cx, |this, window, cx| {
                    match result {
                        Ok(list) => {
                            this.adding_server = None;
                            if this.shown {
                                this.focus(Pane::List, window, cx);
                            }
                            if this.scope.repositories.first() == Some(&manifest) {
                                this.servers = list.servers;
                                this.relist(cx);
                            } else {
                                this.read_all(cx);
                            }
                        }
                        Err(why) => {
                            if this.shown {
                                if let Some(form) = this.adding_server.as_mut() {
                                    form.saving = false;
                                    form.error = Some(why.said);
                                }
                            } else {
                                this.adding_server = None;
                            }
                        }
                    }
                    cx.notify();
                });
            }),
        );
    }

    pub(super) fn render_add_server(
        &self,
        look: &Look,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let form = self.adding_server.as_ref()?;
        let transport = |id: &'static str, label: &'static str, local| {
            let weight = if local == form.local {
                Weight::Primary
            } else {
                Weight::Secondary
            };
            labelled(
                Btn::new(id, label, weight)
                    .disabled(form.saving)
                    .draw(look, cx)
                    .aria_selected(local == form.local)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(form) = this.adding_server.as_mut().filter(|form| !form.saving)
                        {
                            form.local = local;
                            cx.notify();
                        }
                    })),
                Role::Button,
                label,
            )
        };
        let scope = |id: &'static str, label: &'static str, selected| {
            let weight = if form.scope == Some(selected) {
                Weight::Primary
            } else {
                Weight::Secondary
            };
            let disabled = form.saving
                || (selected == KitServerScope::ThisProject && form.project_manifests.is_empty());
            labelled(
                Btn::new(id, label, weight)
                    .disabled(disabled)
                    .draw(look, cx)
                    .aria_selected(form.scope == Some(selected))
                    .when(!disabled, |button| {
                        button.on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(form) = this.adding_server.as_mut() {
                                form.scope = Some(selected);
                                cx.notify();
                            }
                        }))
                    }),
                Role::Button,
                label,
            )
        };
        let body = div()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_2))
            .child(field("mcp-name", "Name", &form.name, look))
            .child(
                div()
                    .flex()
                    .gap(look.length(token::SPACE_2))
                    .child(transport("mcp-http", "HTTP", false))
                    .child(transport("mcp-local", "Local command", true)),
            )
            .when(form.local, |body| {
                body.child(field("mcp-program", "Command", &form.program, look))
                    .children(
                        form.args
                            .iter()
                            .enumerate()
                            .map(|(i, arg)| {
                                let label = format!("Remove argument {}", i + 1);
                                let remove = Btn::new(("mcp-remove-arg", i), label.clone(), Weight::Ghost)
                                    .icon("x").icon_only(true).disabled(form.saving).draw(look, cx)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(form) = this.adding_server.as_mut().filter(|form| !form.saving) {
                                            form.args.remove(i);
                                            cx.notify();
                                        }
                                    }));
                                div().flex().items_end().gap(look.length(token::SPACE_2))
                                    .child(div().flex_1().child(field(("mcp-arg", i), "Argument", arg, look)))
                                    .child(labelled(remove, Role::Button, label))
                            }),
                    )
                    .child(labelled(
                        Btn::new("mcp-add-arg", "Add argument", Weight::Secondary)
                            .disabled(form.saving)
                            .draw(look, cx)
                            .on_click(cx.listener(|this, _, window, cx| {
                                if let Some(form) =
                                    this.adding_server.as_mut().filter(|form| !form.saving)
                                {
                                    let argument = input(window, cx, "Argument", false);
                                    window.focus(&argument.read(cx).focus_handle(cx), cx);
                                    form.args.push(argument);
                                    cx.notify();
                                }
                            })),
                        Role::Button,
                        "Add argument",
                    ))
            })
            .when(!form.local, |body| {
                body.child(field("mcp-url", "URL", &form.url, look))
                    .children(form.headers.iter().enumerate().map(|(i, (name, secret))| {
                        let label = format!("Remove header {}", i + 1);
                        let remove = Btn::new(("mcp-remove-header", i), label.clone(), Weight::Ghost)
                            .icon("x").icon_only(true).disabled(form.saving).draw(look, cx)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(form) = this.adding_server.as_mut().filter(|form| !form.saving) {
                                    form.headers.remove(i);
                                    cx.notify();
                                }
                            }));
                        div()
                            .flex()
                            .items_end()
                            .gap(look.length(token::SPACE_2))
                            .child(div().flex_1().child(field(
                                ("mcp-header", i),
                                "Header name",
                                name,
                                look,
                            )))
                            .child(div().flex_1().child(field(
                                ("mcp-value", i),
                                "Secret value",
                                secret,
                                look,
                            )))
                            .child(labelled(remove, Role::Button, label))
                    }))
                    .child(labelled(
                        Btn::new("mcp-add-header", "Add header", Weight::Secondary)
                            .disabled(form.saving)
                            .draw(look, cx)
                            .on_click(cx.listener(|this, _, window, cx| {
                                if let Some(form) =
                                    this.adding_server.as_mut().filter(|form| !form.saving)
                                {
                                    let header = input(window, cx, "X-Goog-Api-Key", false);
                                    window.focus(&header.read(cx).focus_handle(cx), cx);
                                    form.headers.push((header, input(window, cx, "", true)));
                                    cx.notify();
                                }
                            })),
                        Role::Button,
                        "Add header",
                    ))
            })
            .child("Available in")
            .child(
                div()
                    .flex()
                    .gap(look.length(token::SPACE_2))
                    .child(scope(
                        "mcp-this-project",
                        "This project",
                        KitServerScope::ThisProject,
                    ))
                    .child(scope(
                        "mcp-all-projects",
                        "All projects",
                        KitServerScope::AllProjects,
                    )),
            )
            .children(
                match form.scope {
                    Some(KitServerScope::ThisProject) => Some(form.project_name.clone()),
                    None if form.project_manifests.is_empty() => {
                        Some("Open Kit in a project to choose a project scope.".into())
                    }
                    _ => None,
                }
                .map(|said| crate::titlebar::parts::small(look).child(said)),
            )
            .children(form.error.as_ref().map(|error| {
                labelled(
                    crate::settings::view::refusal(look, error.clone()).id("mcp-setup-error"),
                    Role::Alert,
                    error.clone(),
                )
            }));
        let cancel = labelled(
            Btn::new("mcp-cancel", "Cancel", Weight::Secondary)
                .disabled(form.saving)
                .draw(look, cx)
                .on_click(cx.listener(|this, _, window, cx| this.close_add_server(window, cx))),
            Role::Button,
            "Cancel",
        );
        let save = labelled(
            Btn::new("mcp-save", "Add server", Weight::Primary)
                .disabled(form.scope.is_none() || form.saving)
                .pending(form.saving)
                .draw(look, cx)
                .on_click(cx.listener(|this, _, window, cx| this.submit_server(window, cx))),
            Role::Button,
            "Add server",
        );
        Some(super::add::sheet(
            look,
            labelled(
                card(look)
                    .id("kit-add-server")
                    .tab_group()
                    .w(look.length(token::SPACE_12) * 9.)
                    .max_h_full()
                    .p(look.length(token::SPACE_4))
                    .gap(look.length(token::SPACE_3))
                    .child("Add MCP server")
                    .child(
                        div()
                            .id("mcp-form-body")
                            .overflow_y_scroll()
                            .min_h_0()
                            .child(body),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(look.length(token::SPACE_2))
                            .child(cancel)
                            .child(save),
                    ),
                Role::Dialog,
                "Add MCP server",
            ),
        ))
    }
}
