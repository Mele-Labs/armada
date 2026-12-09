//! Kit's MCP servers, resolved for one Manifest — `#1275`.
//!
//! `crate::allowed::repository` is the model: a rule a person set, kept in
//! Fleet's own store, read back by the surface that lists it and by the next
//! spawn. This one is read by [`crate::spawning`], which writes what it returns
//! into the document a Drone is started against.
//!
//! **Kit widens no Drone by itself.** `core_model::a_drone_resolves` is the
//! whole rule and nothing here restates it, so what is drawn and what is
//! written are one answer.

use api::Refusal;
use core_model::{a_drone_resolves, Actor, KitServer, ManifestReach, ReachesDrones, ServerName};
use ipc::WireError;

use crate::daemon::Fleet;

/// Not job-scoped, so it earns its own code beside the refusals it raises —
/// `crate::allowed::repository`'s reason.
const KIT_REFUSED: &str = "fleet.kit_refused";

/// The name Armada's own server is registered under, which no Kit server may
/// take.
const ARMADA_SERVER: &str = "armada";

/// What a change to Kit can refuse on.
#[derive(Debug)]
pub enum NotInKit {
    /// The name is blank, too long, or holds a character a JSON key and a tool
    /// name do not spell the same way.
    NotAName {
        given: String,
    },
    /// A blank command, or an address that is not `http` or `https`.
    NotAnAddress,
    /// The Evidence server's own name. **Refused rather than shadowed**: a
    /// Drone's one way to report is `mcp__armada__*`, and a second `armada`
    /// would make every brief's tool name ambiguous.
    ArmadasOwnName,
    /// Kit holds no server under this name.
    NoSuchServer {
        name: String,
    },
    NotRecorded {
        cause: String,
    },
}

impl std::fmt::Display for NotInKit {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NotInKit::NotAName { given } => write!(
                out,
                "`{given}` is not a name a server may carry: letters, digits, `-` and `_`, up to 64"
            ),
            NotInKit::NotAnAddress => write!(
                out,
                "a server is a program with a name, or an `http`/`https` address"
            ),
            NotInKit::ArmadasOwnName => write!(
                out,
                "`{}` is Armada's own server, and a second one would leave a brief naming two",
                ARMADA_SERVER
            ),
            NotInKit::NoSuchServer { name } => write!(out, "Kit holds no server called `{name}`"),
            NotInKit::NotRecorded { cause } => write!(out, "{cause}"),
        }
    }
}

impl Fleet {
    /// Every server in Kit, with what this Manifest said about each.
    ///
    /// **Empty where the store will not read**, which is what
    /// `Fleet::repository_allowed` answers too: a Kit that cannot be read is a
    /// Drone with the Evidence server alone, never a Drone with everything.
    pub async fn kit_here(
        &self,
        served: &crate::repositories::Served,
    ) -> Vec<(KitServer, Option<ManifestReach>)> {
        let store = self.store().lock().await;
        let servers = store.kit_servers().unwrap_or_default();
        let said = store
            .manifest_server_reaches(served.manifest().id())
            .unwrap_or_default();
        servers
            .into_iter()
            .map(|server| {
                let reach = said
                    .iter()
                    .find(|(name, _)| name == &server.name)
                    .map(|(_, reach)| *reach);
                (server, reach)
            })
            .collect()
    }

    /// `get_kit_servers` — every server in Kit, both tiers, and what a Drone
    /// dispatched here resolves.
    pub async fn kit_servers_listed(
        &self,
        served: &crate::repositories::Served,
    ) -> ipc::KitServers {
        ipc::KitServers {
            servers: self
                .kit_here(served)
                .await
                .into_iter()
                .map(|(server, reach)| ipc::KitServerRow {
                    name: server.name.as_str().to_string(),
                    address: (&server.address).into(),
                    drones: server.drones.into(),
                    manifest: reach.map(Into::into),
                    resolves: a_drone_resolves(&server, reach),
                    added_at: ipc::Instant::carried(server.added_at.as_str()),
                    by: server.by.into(),
                })
                .collect(),
        }
    }

    /// `get_kit_inventory` — the setup a person already works with, read from
    /// the harness's own home. `#1491`.
    ///
    /// **Off the main thread**: a home directory is somebody else's disk, and
    /// how many skills are on it is not Fleet's to assume.
    ///
    /// **Nothing read here reaches a Drone.** `crate::spawning` writes what
    /// `servers_for_a_drone` returns and nothing else, and what this answers
    /// carries no address to write even if it did.
    pub async fn kit_inventory(&self) -> ipc::KitInventory {
        let setup = self.setup();
        // Each repository's own styles and settings, read beside the home's.
        let roots: Vec<String> = self
            .repositories()
            .served()
            .iter()
            .map(|one| one.root().to_string())
            .collect();
        let read = tokio::task::spawn_blocking(move || setup.read_across(&roots)).await;
        match read {
            Ok(read) => {
                let seen = self.with_kits_allowlist(inventory(read)).await;
                with_armadas_session_rules(seen)
            }
            // A panicked read is a bug in an adapter, and the answer a person
            // gets for it says the home was not read rather than that it holds
            // nothing.
            Err(_) => ipc::KitInventory {
                harness: String::new(),
                home: String::new(),
                present: false,
                kinds: Vec::new(),
            },
        }
    }

    /// Kit's own allowlist, read from `~/.armada`, in place of the row the
    /// harness's home answers *not read* for: that row was the harness's rules
    /// and this is Armada's. **Each command crosses as its text and where it
    /// came from**, nothing that could widen it. A file that will not read is
    /// `not_read` with why, and never an empty list.
    async fn with_kits_allowlist(&self, mut seen: ipc::KitInventory) -> ipc::KitInventory {
        let read = match self.kit_allowlist_read().await {
            Ok(allowed) => ipc::WhatWasRead::Read {
                items: allowed
                    .iter()
                    .map(|command| ipc::SetupItem {
                        name: command.run.clone(),
                        says: None,
                        source: crate::kit_allowlist::said_source(&command.from),
                        style: None,
                        plugin: None,
                        uninstall: None,
                        server: None,
                    })
                    .collect(),
                unreadable: Vec::new(),
            },
            Err(why) => ipc::WhatWasRead::NotRead { why },
        };
        match seen.kinds.iter_mut().find(|row| row.kind == "allowlist") {
            Some(row) => row.read = read,
            None => seen.kinds.push(ipc::SetupKindRow {
                kind: String::from("allowlist"),
                read,
            }),
        }
        seen
    }

    /// `add_kit_server` — put a server in Kit, reaching no Drone.
    ///
    /// A name Kit already holds replaces that server's address and leaves both
    /// tiers of its reach alone: correcting a command is not re-granting it.
    pub async fn add_kit_server(&self, adding: ipc::AddKitServer) -> Result<(), NotInKit> {
        self.save_kit_server(adding, None).await
    }

    pub(crate) async fn save_kit_server(
        &self,
        adding: ipc::AddKitServer,
        served: Option<&crate::repositories::Served>,
    ) -> Result<(), NotInKit> {
        let failed = |cause: String| NotInKit::NotRecorded { cause };
        let name = self.server_named(&adding.name)?;
        let address = adding.address.to_domain().ok_or(NotInKit::NotAnAddress)?;
        let server = KitServer::added(name, address, self.now(), Actor::Human);
        let mut store = self.store().lock().await;
        let projects = match adding.scope {
            None if adding.headers.is_empty() && adding.project_manifests.is_empty() => {
                return store.put_kit_server(&server).map_err(|why| failed(why.to_string()));
            }
            Some(ipc::KitServerScope::AllProjects) if adding.project_manifests.is_empty() => Vec::new(),
            Some(ipc::KitServerScope::ThisProject) if !adding.project_manifests.is_empty() => {
                let selected = served.ok_or_else(|| failed("Choose a project for this server.".into()))?;
                let mut manifests = Vec::new();
                for id in &adding.project_manifests {
                    let repository = self.repositories().serving(id.as_str())
                        .ok_or_else(|| failed("One of the project's repositories is no longer available.".into()))?;
                    manifests.push(repository.manifest().id().clone());
                }
                if !manifests.contains(selected.manifest().id()) {
                    return Err(failed("The active repository is outside the selected project.".into()));
                }
                manifests
            }
            _ => return Err(failed("Choose where the server will be available.".into())),
        };
        if store.kit_servers().map_err(|why| failed(why.to_string()))?
            .iter().any(|held| held.name == server.name)
        {
            return Err(failed("Kit already holds a server with that name.".into()));
        }
        let has_headers = !adding.headers.is_empty();
        if has_headers {
            let core_model::ServerAddress::Http { url } = &server.address else {
                return Err(failed("HTTP headers need an HTTPS server.".into()));
            };
            if !adapters::McpHeaderKeys::valid_endpoint(url) {
                return Err(failed("HTTP headers need an HTTPS server.".into()));
            }
            if !adding.headers.iter().all(|(name, value)| {
                !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
                    && !value.is_empty() && value.bytes().all(|b| (32..127).contains(&b))
            }) {
                return Err(failed("Enter valid HTTP header names and values.".into()));
            }
            let credentials = ipc::encode(&(url, adding.headers))
                .map_err(|_| failed("The MCP headers could not be prepared.".into()))?;
            adapters::McpHeaderKeys::keep(server.name.as_str(), adapter_traits::Secret::new(credentials))
                .map_err(failed)?;
        } else {
            adapters::McpHeaderKeys::forget(server.name.as_str()).map_err(failed)?;
        }
        if let Err(why) = store.grant_new_kit_server(&server, &projects) {
            if has_headers {
                let _ = adapters::McpHeaderKeys::forget(server.name.as_str());
            }
            return Err(failed(why.to_string()));
        }
        Ok(())
    }

    /// `forget_kit_server` — take a server out of Kit, and every Manifest's
    /// word about it with it.
    ///
    /// **Read by the next spawn**, so a Drone already running keeps what it
    /// was started with for the step it is on.
    pub async fn forget_kit_server(
        &self,
        forgetting: ipc::ForgetKitServer,
    ) -> Result<(), NotInKit> {
        let name = self.server_named(&forgetting.name)?;
        let mut store = self.store().lock().await;
        let gone = store.forget_kit_server(&name)
            .map_err(|cause| NotInKit::NotRecorded {
                cause: cause.to_string(),
            })?;
        match gone {
            true => {
                // Forgetting the server is already durable. An orphaned credential
                // can never be used by a new grant without resetting it first.
                let _ = adapters::McpHeaderKeys::forget(name.as_str());
                Ok(())
            }
            false => Err(NotInKit::NoSuchServer {
                name: forgetting.name,
            }),
        }
    }

    /// `set_kit_server_reach` — Kit's own tier, for every Manifest that has not
    /// said otherwise.
    pub async fn set_kit_server_reach(
        &self,
        setting: ipc::SetKitServerReach,
    ) -> Result<(), NotInKit> {
        let name = self.server_named(&setting.name)?;
        let drones: ReachesDrones = setting.drones.domain();
        let moved = self
            .store()
            .lock()
            .await
            .set_kit_server_reach(&name, drones)
            .map_err(|cause| NotInKit::NotRecorded {
                cause: cause.to_string(),
            })?;
        match moved {
            true => Ok(()),
            false => Err(NotInKit::NoSuchServer { name: setting.name }),
        }
    }

    /// `set_manifest_server_reach` — this Manifest's own word, or `null` to
    /// take it back and leave Kit's default answering.
    pub async fn set_manifest_server_reach(
        &self,
        served: &crate::repositories::Served,
        setting: ipc::SetManifestServerReach,
    ) -> Result<(), NotInKit> {
        let name = self.server_named(&setting.name)?;
        let at = self.now();
        let mut store = self.store().lock().await;
        let held = store
            .kit_servers()
            .unwrap_or_default()
            .into_iter()
            .any(|server| server.name == name);
        if !held {
            return Err(NotInKit::NoSuchServer { name: setting.name });
        }
        store
            .set_manifest_server_reach(
                served.manifest().id(),
                &name,
                setting.reach.map(|reach| reach.domain()),
                &at,
                Actor::Human,
            )
            .map_err(|cause| NotInKit::NotRecorded {
                cause: cause.to_string(),
            })
    }

    /// A name, through the same constructor a stored one is read back by, and
    /// never Armada's own.
    fn server_named(&self, given: &str) -> Result<ServerName, NotInKit> {
        let name = ServerName::named(given).ok_or_else(|| NotInKit::NotAName {
            given: given.to_string(),
        })?;
        match matches!(name.as_str(), ARMADA_SERVER | "armada-fleet") {
            true => Err(NotInKit::ArmadasOwnName),
            false => Ok(name),
        }
    }

    /// [`NotInKit`] as a 409 with no Job to name.
    pub fn kit_refusal(&self, why: NotInKit) -> Refusal {
        Refusal::Unacceptable(WireError::raised(
            KIT_REFUSED,
            why.to_string(),
            self.run_id(),
        ))
    }
}

/// Armada's own session rules, as a row of the output styles beside the
/// harness's. **A row and nothing else**: the rules are written where sessions
/// are hosted, and this carries no word of them. Applied on top of whichever
/// style is active, in the sessions Bridge hosts.
fn with_armadas_session_rules(mut seen: ipc::KitInventory) -> ipc::KitInventory {
    let rules = ipc::SetupItem {
        name: String::from("Armada job rules"),
        says: Some(String::from(
            "Armada's rules for the jobs Bridge hosts, applied on top of the active style.",
        )),
        source: String::from("Armada"),
        style: Some(ipc::OutputStyleFacts {
            from: adapter_traits::StyleFrom::Armada.as_wire().to_string(),
            applied: adapter_traits::StyleApplied::Always.as_wire().to_string(),
            plugin: None,
        }),
        plugin: None,
        uninstall: None,
        server: None,
    };
    if let Some(ipc::WhatWasRead::Read { items, .. }) = seen
        .kinds
        .iter_mut()
        .find(|row| row.kind == "output_styles")
        .map(|row| &mut row.read)
    {
        items.push(rules);
    }
    seen
}

/// The reading, on the wire. **Here and not in `ipc`**, which knows nothing of
/// the adapter seam and is not going to start.
fn inventory(read: adapter_traits::Inventory) -> ipc::KitInventory {
    ipc::KitInventory {
        harness: read.harness,
        home: read.home,
        present: read.present,
        kinds: read
            .kinds
            .into_iter()
            .map(|row| ipc::SetupKindRow {
                kind: row.kind.as_wire().to_string(),
                read: what_was_read(row.what),
            })
            .collect(),
    }
}

fn what_was_read(what: adapter_traits::WhatWasRead) -> ipc::WhatWasRead {
    match what {
        adapter_traits::WhatWasRead::Read { items, unreadable } => ipc::WhatWasRead::Read {
            items: items
                .into_iter()
                .map(|item| ipc::SetupItem {
                    name: item.name,
                    says: item.says,
                    source: item.source,
                    style: item.style.map(|style| ipc::OutputStyleFacts {
                        from: style.from.as_wire().to_string(),
                        applied: style.applied.as_wire().to_string(),
                        plugin: style.plugin,
                    }),
                    plugin: item.plugin,
                    uninstall: item.uninstall,
                    server: item.server.map(|server| ipc::ServerFacts {
                        from: server.from.as_wire().to_string(),
                        folder: server.folder,
                    }),
                })
                .collect(),
            unreadable: unreadable
                .into_iter()
                .map(|one| ipc::SetupUnreadable {
                    source: one.source,
                    why: one.why,
                })
                .collect(),
        },
        adapter_traits::WhatWasRead::NotRead { why } => ipc::WhatWasRead::NotRead { why },
    }
}
