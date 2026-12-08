//! Plugin mods: an MCP server and the kinds of block its own tools fill, read from `plugin.toml`. Its tools go to a
//! Job's agent and its blocks to a document, so no plugin code runs inside Bridge. `docs/concepts/mods.md`, *Plugin mods*.
//!
//! **Two places, both on this Mac and neither committed.** A project's plugins are in Kit's folder beside the project's
//! file, `projects/<id>/plugins/<name>/`, and the owner's own are mods in the machine's mods folder, for every project.
//! A project's plugin of a name is used in place of the owner's of that name, as a project's copy of a piece is.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use ipc::{ModKind, ModOrigin};
use serde::Deserialize;

use super::{examine, Examined, Payload};

/// The most `plugin.toml` may weigh.
pub const MOST_BYTES: u64 = 16 * 1024;
/// The most kinds of block one plugin fills.
const MOST_BLOCKS: usize = 32;
/// The most words the command that starts the server takes, and the most characters in one.
const MOST_ARGS: usize = 32;
const MOST_ARG_CHARS: usize = 1024;
/// The most characters in a resolver tool's name.
const MOST_TOOL_CHARS: usize = 64;

/// The file a plugin mod's kind names.
pub const FILE: &str = "plugin.toml";
/// What a project's plugin is listed as: `project:<project>:<name>`, which no folder's name can be.
pub const PROJECT_PREFIX: &str = "project:";
/// Under Kit's folder, where each project keeps what is its alone, and under that its plugins.
const PROJECTS: &str = "projects";
const PLUGINS: &str = "plugins";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    plugin: Head,
    #[serde(default)]
    block: Vec<BlockLine>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Head {
    name: String,
    run: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BlockLine {
    kind: String,
    resolver: String,
}

/// A plugin as Fleet acts on it: its name, the command that starts its server, and the tool that fills each kind of block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plugin {
    pub name: String,
    pub run: Vec<String>,
    /// The resolver tool's name, by the kind of block it fills.
    pub resolvers: BTreeMap<String, String>,
}

/// `text`, the `plugin.toml` of the mod called `name`, read, or every problem with it.
pub fn read(text: &str, name: &str) -> Result<Plugin, Vec<String>> {
    let file: File = toml::from_str(text).map_err(|why| vec![super::toml_problem(FILE, text, &why)])?;
    let mut problems = Vec::new();
    let mut say = |said: String| problems.push(format!("{FILE}: {said}"));
    if file.plugin.name != name {
        say(format!("`[plugin] name` is `{}`, and must be the mod's name, `{name}`", file.plugin.name));
    }
    if name == ipc::door::SERVER {
        say(format!("`{name}` is the name of Armada's own server, which a Job holds already"));
    }
    match file.plugin.run.first() {
        None => say(String::from("`[plugin] run` is the command that starts the server and its words, and is empty")),
        Some(program) if program.trim().is_empty() => say(String::from("`[plugin] run` starts with an empty program")),
        Some(_) => {}
    }
    if file.plugin.run.len() > MOST_ARGS {
        say(format!("`[plugin] run` holds {} words and holds at most {MOST_ARGS}", file.plugin.run.len()));
    }
    if file.plugin.run.iter().any(|word| word.chars().count() > MOST_ARG_CHARS || word.contains('\0')) {
        say(format!("a word of `[plugin] run` is longer than {MOST_ARG_CHARS} characters or holds a NUL"));
    }
    if file.block.len() > MOST_BLOCKS {
        say(format!("the file names {} kinds of block and names at most {MOST_BLOCKS}", file.block.len()));
    }
    let mut resolvers = BTreeMap::new();
    for (at, line) in file.block.iter().enumerate() {
        if !ipc::blocks::id_shaped(&line.kind) {
            say(format!("`[[block]]` {} `kind` is `{}`. A kind is 1 to 40 lower case letters, digits and dashes", at + 1, line.kind));
        }
        if !tool_shaped(&line.resolver) {
            say(format!(
                "`[[block]]` {} `resolver` is `{}`. It names one of the server's tools: 1 to {MOST_TOOL_CHARS} letters, digits, `_`, `-` or `.`",
                at + 1,
                line.resolver
            ));
        }
        if resolvers.insert(line.kind.clone(), line.resolver.clone()).is_some() {
            say(format!("`[[block]]` {} names the kind `{}` again, and a kind has one resolver", at + 1, line.kind));
        }
    }
    match problems.is_empty() {
        true => Ok(Plugin { name: file.plugin.name, run: file.plugin.run, resolvers }),
        false => Err(problems),
    }
}

fn tool_shaped(tool: &str) -> bool {
    !tool.is_empty() && tool.chars().count() <= MOST_TOOL_CHARS && tool.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
}

/// Every problem in `text`, empty where Fleet may run it.
pub fn problems(text: &str, name: &str) -> Vec<String> {
    read(text, name).err().unwrap_or_default()
}

/// What `scaffold_mod` writes for a plugin called `name`: a server to name and no block, so it validates and nothing
/// starts until someone names a server that is there.
pub fn starter(name: &str) -> String {
    format!(
        "# An MCP server: its tools go to Jobs, and the blocks its resolvers answer go into documents.\n\
         [plugin]\nname = \"{name}\"\nrun = [\"{name}-mcp\", \"--stdio\"]\n\n\
         # A card a document can name by `kind`; Fleet calls `resolver`, one of the server's tools, to fill it.\n\
         # [[block]]\n# kind = \"{name}-item\"\n# resolver = \"get_item\"\n"
    )
}

/// Where the project `project` keeps its plugins, or `None` for an id that is not one folder's name.
pub fn project_folder(kit_home: &Path, project: &str) -> Option<PathBuf> {
    crate::project_files::file_safe(project).then(|| kit_home.join(PROJECTS).join(project).join(PLUGINS))
}

/// `project:<project>:<name>`, a project's plugin as it is listed and switched.
pub fn project_id(project: &str, name: &str) -> String {
    format!("{PROJECT_PREFIX}{project}:{name}")
}

/// The project and the plugin's folder a listed id names, where it names a project's plugin.
pub fn project_named(id: &str) -> Option<(&str, &str)> {
    id.strip_prefix(PROJECT_PREFIX)?.split_once(':')
}

/// Every folder under `folder`, by name, leaving out what begins with `.`.
fn folders_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir() || kind.is_symlink()))
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| !name.starts_with('.'))
        .collect();
    names.sort();
    names
}

/// The project's plugin in `folder`, examined as a mod is and listed under its project's id.
pub fn examine_in_project(kit_home: &Path, project: &str, name: &str) -> Examined {
    let mut found = match project_folder(kit_home, project) {
        Some(folder) => examine(&folder, name),
        None => super::unread(String::new(), ModOrigin::Project),
    };
    if found.problems.is_empty() && found.manifest.kind != Some(ModKind::Plugin) {
        found.problems.push(String::from("a project's folder holds plugin mods only, and this mod.toml names another kind"));
        found.files = None;
    }
    found.name = project_id(project, name);
    found.origin = ModOrigin::Project;
    found
}

/// Every project's plugins in Kit's folder, each examined, a broken one a row with its reason.
pub fn in_projects(kit_home: &Path) -> Vec<Examined> {
    folders_in(&kit_home.join(PROJECTS))
        .into_iter()
        .filter_map(|project| project_folder(kit_home, &project).map(|folder| (project, folder)))
        .flat_map(|(project, folder)| folders_in(&folder).into_iter().map(move |name| (project.clone(), name)))
        .map(|(project, name)| examine_in_project(kit_home, &project, &name))
        .collect()
}

/// The plugins a Job in `project`, or in none, gets: its project's that are on and valid, then the owner's own of every
/// other name. A plugin switched off or broken is left out, and the owner's of that name is not used in its place.
pub fn applying(mods_dir: &Path, kit_home: &Path, project: Option<&str>, switches: &BTreeMap<String, bool>) -> Vec<Plugin> {
    let on = |id: &str| switches.get(id).copied().unwrap_or(true);
    let mut taken = BTreeSet::new();
    let mut found = Vec::new();
    if let Some((project, folder)) = project.and_then(|project| project_folder(kit_home, project).map(|folder| (project, folder))) {
        for name in folders_in(&folder) {
            taken.insert(name.clone());
            if !on(&project_id(project, &name)) {
                continue;
            }
            found.extend(usable(&examine_in_project(kit_home, project, &name), &name));
        }
    }
    for name in folders_in(mods_dir).into_iter().filter(|name| !taken.contains(name) && on(name)) {
        found.extend(usable(&examine(mods_dir, &name), &name));
    }
    found
}

fn usable(found: &Examined, name: &str) -> Option<Plugin> {
    match &found.files {
        Some(super::Files { payload: Payload::Plugin(text), .. }) => read(text, name).ok(),
        _ => None,
    }
}
