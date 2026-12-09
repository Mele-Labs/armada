//! Kit's MCP servers on the wire, and what one Manifest says about each —
//! `#1275`.
//!
//! **`resolves` crosses rather than being computed on the far side.** It is
//! `core_model::a_drone_resolves` over the two tiers, and the same call decides
//! the document a Drone is spawned against — a surface that recomputed it could
//! draw a server as reaching a Drone that no Drone is handed.

use serde::{Deserialize, Serialize};

use crate::enums::{Actor, ManifestReach, ReachesDrones};
use crate::ids::Instant;

/// Where a server is, in the two shapes the agent CLI's schema accepts.
///
/// **Tagged by `transport`**, so a reader matches one field and never guesses
/// from which of two optional keys turned up.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "transport", rename_all = "snake_case")]
pub enum ServerAddress {
    Stdio { command: String, args: Vec<String> },
    Http { url: String },
}

impl From<&core_model::ServerAddress> for ServerAddress {
    fn from(address: &core_model::ServerAddress) -> ServerAddress {
        match address {
            core_model::ServerAddress::Stdio { command, args } => ServerAddress::Stdio {
                command: command.clone(),
                args: args.clone(),
            },
            core_model::ServerAddress::Http { url } => ServerAddress::Http { url: url.clone() },
        }
    }
}

impl ServerAddress {
    /// The domain's own, or `None` where a blank command or an address that is
    /// not `http` makes it no address at all.
    pub fn to_domain(&self) -> Option<core_model::ServerAddress> {
        match self {
            ServerAddress::Stdio { command, args } => {
                core_model::ServerAddress::program(command, args)
            }
            ServerAddress::Http { url } => core_model::ServerAddress::address(url),
        }
    }
}

/// One row of `get_kit_servers`: a server, both tiers, and what a Drone
/// dispatched against the Manifest asked about is handed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KitServerRow {
    pub name: String,
    pub address: ServerAddress,
    /// Kit's own default, across every Manifest.
    pub drones: ReachesDrones,
    /// This Manifest's word, left out where it has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub manifest: Option<ManifestReach>,
    /// Whether a Drone dispatched here gets it. The resolution, not a hint.
    pub resolves: bool,
    pub added_at: Instant,
    pub by: Actor,
}

/// `get_kit_servers`' answer: every server in Kit, by name.
///
/// **A named wrapper rather than a bare list**, as every other `list_*` answer
/// on this seam is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KitServers {
    pub servers: Vec<KitServerRow>,
}

/// The request half of `add_kit_server`. A name Kit already holds replaces
/// that server's address and leaves both tiers of its reach alone.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AddKitServer {
    pub name: String,
    pub address: ServerAddress,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<KitServerScope>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub project_manifests: Vec<crate::ManifestId>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub headers: std::collections::BTreeMap<String, String>,
}

impl std::fmt::Debug for AddKitServer {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("AddKitServer")
            .field("name", &self.name)
            .field("scope", &self.scope)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KitServerScope {
    ThisProject,
    AllProjects,
}

/// The request half of `forget_kit_server`. A name Kit does not hold is a 409.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForgetKitServer {
    pub name: String,
}

/// The request half of `set_kit_server_reach` — Kit's own tier, for every
/// Manifest that does not say otherwise.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetKitServerReach {
    pub name: String,
    pub drones: ReachesDrones,
}

/// The request half of `set_manifest_server_reach` — the Manifest's own tier.
///
/// **`null` is the take-back, and it is sent rather than implied**, for
/// [`SetModel`](crate::SetModel)'s reason: a Bridge that dropped the field
/// would throw away a person's word about who may reach a server and answer
/// 200.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetManifestServerReach {
    pub name: String,
    #[serde(deserialize_with = "stated")]
    pub reach: Option<ManifestReach>,
}

/// An `Option` whose key must be present. `deserialize_with` turns off serde's
/// rule that a missing `Option` is `None`, which is the whole point.
fn stated<'de, D, T>(input: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(input)
}

/// One thing a person already has, as `get_kit_inventory` lists it — `#1491`.
///
/// **No credential.** A connected server crosses as the program's own file name
/// or the host it is at, and never as what comes after either — no argument
/// list, no query string, no userinfo, no environment. What crosses could not
/// start the server it names, and allowing one stays its own act on a Kit row
/// a person added themselves.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetupItem {
    pub name: String,
    /// The item's own words for itself, where its file carries them — or, for
    /// a connected server, the program or host it is at.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub says: Option<String>,
    /// Where it came from, as a person would type it.
    pub source: String,
    /// What only an output style has, left out of every other kind's rows.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub style: Option<OutputStyleFacts>,
    /// The plugin that brought it, by name without its marketplace, except a connected server's,
    /// which is the full `name@marketplace` the plugin list holds. Left out of
    /// the person's own rows and of every kind a plugin does not bring.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plugin: Option<String>,
    /// The command Remove runs, as Fleet spells it for the harness. On an installed plugin alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uninstall: Option<String>,
    /// Where a connected server is configured, where that is neither the person's own user file
    /// nor a plugin's (`plugin` says that one). Left out of every other row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server: Option<ServerFacts>,
}

/// Where a connected server was configured. `from` is `repository` (the checkout's own `.mcp.json`,
/// `folder` its root) or `project` (the person's local scope for the project at `folder`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerFacts {
    pub from: String,
    pub folder: String,
}

/// An output style's own facts: where it came from and whether it is in force.
/// **Never its body.** Both are Armada's words, spelled as `kind` is, so a
/// second harness's styles draw on the same row.
///
/// `from` is `person`, `repository`, `plugin`, `built_in` or `armada`.
/// `applied` is `active` (chosen in the settings files), `available`, or
/// `always` (on top of the active one, whichever it is).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutputStyleFacts {
    pub from: String,
    pub applied: String,
    /// The plugin's name, on a `plugin` style only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plugin: Option<String>,
}

/// Something of the right shape in the right place that would not read.
/// **Carried rather than dropped**: a skill Armada cannot describe is still a
/// skill the person has.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetupUnreadable {
    pub source: String,
    pub why: String,
}

/// What became of one kind. **Tagged**, so a surface matches one field rather
/// than reading an empty list as *you have none of these*.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "what", rename_all = "snake_case")]
pub enum WhatWasRead {
    Read {
        items: Vec<SetupItem>,
        unreadable: Vec<SetupUnreadable>,
    },
    NotRead {
        why: String,
    },
}

/// One kind of thing, and what became of it. `kind` is Armada's word for it —
/// `skills`, `plugins`, `agent_file`, `output_styles`, `sub_agents`, `commands`, `mcp_servers`,
/// `allowlist`, `models` — and never a harness's.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetupKindRow {
    pub kind: String,
    pub read: WhatWasRead,
}

/// `get_kit_inventory`' answer: the setup a person already works with, read
/// from the harness's own home and shown beside what Armada itself holds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KitInventory {
    /// The harness, in its own name. **The one vendor word on this wire**, and
    /// it arrives as data an adapter produced rather than as a literal Bridge
    /// holds — so a second harness draws on the same screen.
    pub harness: String,
    pub home: String,
    /// Whether that home is there at all.
    pub present: bool,
    /// Every kind, in a fixed order, including the ones nothing reads yet.
    pub kinds: Vec<SetupKindRow>,
}

/// Where a command in Kit's allowlist came from. Since 23.35.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "source", rename_all = "snake_case")]
pub enum KitAllowedSource {
    /// A retro item the person accepted. `lesson_id` is `Lesson::id`.
    RetroItem { lesson_id: String },
    /// A person's Always allow, answered on a command a Drone was refused.
    AlwaysAllow,
    /// A line a person wrote in the file themselves.
    ByHand,
}

/// One command Kit's allowlist holds. **The command text and where it came
/// from, and nothing that could widen it**: reading one is not granting one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KitAllowedCommand {
    /// The command as Kit holds it. What `remove_kit_allowed_command` names,
    /// so it crosses whole. Allows the command itself and the command with
    /// more plain arguments after it, and nothing that chains another.
    pub run: String,
    #[serde(flatten)]
    pub from: KitAllowedSource,
}

/// `remove_kit_allowed_command`'s answer: what Kit's allowlist holds now, in
/// the order the file holds it. Since 23.35.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KitAllowedCommands {
    pub commands: Vec<KitAllowedCommand>,
}

/// The request half of `remove_kit_allowed_command`: `run`, exactly as
/// [`KitAllowedCommand::run`] has it. Since 23.35.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoveKitAllowedCommand {
    pub run: String,
}

/// What Add installs from a source: a plugin through its marketplace, or a skill on its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KitPieceKind {
    Plugin,
    Skill,
}

/// The request half of `look_at_kit_source`: what the person pasted, `owner/repository`, a forge's
/// address or a website's.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LookAtKitSource {
    pub source: String,
}

/// `look_at_kit_source`'s answer: what the source is, before anything runs. `repository` is where
/// it resolved to, `owner/repository`, and `commands` are what Install runs, in order, as a person
/// reads them. **Fleet runs only what it found itself**: Install looks again rather than taking
/// commands from the body.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "found", rename_all = "snake_case")]
pub enum KitSourceFound {
    Plugin {
        name: String,
        marketplace: String,
        repository: String,
        skills: Vec<String>,
        commands: Vec<String>,
    },
    Skill {
        name: String,
        repository: String,
        commands: Vec<String>,
    },
    /// A marketplace listing several plugins, or several skills and no marketplace: one is
    /// installed at a time, by the name Install's `choice` gives.
    Several {
        repository: String,
        kind: KitPieceKind,
        choices: Vec<KitSourceChoice>,
    },
    Unknown {
        why: String,
    },
}

/// One of [`KitSourceFound::Several`]: its name, its own words for itself where it gives any, and
/// what Install runs for it alone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KitSourceChoice {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub says: Option<String>,
    pub commands: Vec<String>,
}

/// The request half of `install_kit_piece`: a look's `repository` and kind, and for a source of
/// several, `choice`, the name of the one picked. A name, never a command.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstallKitPiece {
    pub source: String,
    pub kind: KitPieceKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choice: Option<String>,
}

/// `install_kit_piece`'s answer. **A command that exits non-zero is an answer, not a refusal**:
/// `command` is the one that failed, as Add showed it, and `taken_back` names what Fleet undid of
/// the commands before it, as a person reads it. `exit_code` is `-1` where the command did not run
/// to an exit of its own.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum KitPieceInstalled {
    Installed {
        setup: KitInventory,
    },
    Failed {
        command: String,
        exit_code: i32,
        error: String,
        taken_back: Vec<String>,
    },
}

/// The request half of `remove_kit_piece`. `name` is the item's name as the inventory spells it,
/// `impeccable@impeccable` for a plugin.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoveKitPiece {
    pub kind: KitPieceKind,
    pub name: String,
}

/// `remove_kit_piece`'s answer. `trashed` is where a skill's folder went in the Trash, which
/// `restore_kit_piece` names; `null` for a plugin, which is uninstalled.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KitPieceRemoved {
    pub setup: KitInventory,
    #[serde(deserialize_with = "stated")]
    pub trashed: Option<String>,
}

/// The request half of `restore_kit_piece`: a skill's folder back out of the Trash, by where
/// `remove_kit_piece` put it. Answered with the inventory read again.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RestoreKitPiece {
    pub trashed: String,
}
