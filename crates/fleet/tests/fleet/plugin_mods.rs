//! The claim, written before the code: **a plugin is a mod holding `plugin.toml`, an MCP server and the kinds of block
//! its tools fill. Fleet lists and checks it as any mod, gives its server to a hosted Job, and serves a document's plugin
//! block as what the plugin's resolver answered, or as its snapshot, or as a line naming the plugin where it did not
//! answer.** `docs/concepts/mods.md`, *Plugin mods*. The server is a stand-in script; nothing reaches a network.

use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use api::{HostedSessions, Mods, Projects, Sessions};
use ipc::blocks::{read_kept, BlockBody};
use ipc::{ModKind, ModOrigin, NewProject, ProjectMember, SessionId, WriteDocument};

use fleet::mods::plugin;
use fleet_support::page_actions::a_job;
use fleet_support::session_host::{eventually, rig, Rig};

const INITIALIZED: &str = r#"{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":"2025-06-18","capabilities":{"tools":{}},"serverInfo":{"name":"stand-in","version":"1"}}}"#;
const ANSWERED: &str = r#"{"jsonrpc":"2.0","id":2,"result":{"content":[],"structuredContent":{"blocks":[{"type":"callout","title":"T-42","text":"Fix the login"}]}}}"#;
const NOT_BLOCKS: &str = r#"{"jsonrpc":"2.0","id":2,"result":{"content":[{"type":"text","text":"not json"}]}}"#;

/// A stand-in MCP server in `dir`: it answers the handshake, notes each call in `calls`, and answers `T-42` with one
/// callout, `slow` never, and anything else with text that is not blocks.
fn a_server(dir: &Path) -> String {
    let path = dir.join("tickets-mcp");
    let calls = dir.join("calls");
    std::fs::write(
        &path,
        format!(
            "#!/bin/sh\nread -r hello\nprintf '%s\\n' '{INITIALIZED}'\nread -r inited\nread -r call\n\
             echo called >> {calls}\ncase \"$call\" in\n  *'\"T-42\"'*) printf '%s\\n' '{ANSWERED}' ;;\n  \
             *'\"slow\"'*) sleep 30 ;;\n  *) printf '%s\\n' '{NOT_BLOCKS}' ;;\nesac\n",
            calls = calls.display()
        ),
    )
    .expect("the script");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("runnable");
    path.display().to_string()
}

fn calls(dir: &Path) -> usize {
    std::fs::read_to_string(dir.join("calls")).map(|text| text.lines().count()).unwrap_or(0)
}

/// A project of the rig's one repository, by its id.
async fn a_project(rig: &Rig) -> String {
    let members = Some(vec![ProjectMember { manifest_id: rig.manifest.clone(), folder: None }]);
    let new = NewProject { name: "Shop".to_string(), members, place: None, values: None };
    rig.fleet.add_project(new).await.expect("added").projects.last().expect("the project").id.clone()
}

/// The plugin `name` in `folder`, starting `program`, filling `ticket` blocks with `get_ticket`.
fn a_plugin(folder: &Path, name: &str, program: &str) {
    let at = folder.join(name);
    std::fs::create_dir_all(&at).expect("a folder");
    std::fs::write(at.join("mod.toml"), format!("name = \"{name}\"\nkind = \"plugin\"\nversion = \"0.1.0\"\n")).expect("mod.toml");
    std::fs::write(
        at.join("plugin.toml"),
        format!("[plugin]\nname = \"{name}\"\nrun = [\"{program}\", \"--stdio\"]\n\n[[block]]\nkind = \"ticket\"\nresolver = \"get_ticket\"\n"),
    )
    .expect("plugin.toml");
}

#[test]
fn a_plugin_toml_is_read_and_each_fault_is_refused_by_name() {
    let good = "[plugin]\nname = \"tickets\"\nrun = [\"tickets-mcp\"]\n\n[[block]]\nkind = \"ticket\"\nresolver = \"get_ticket\"\n";
    let read = plugin::read(good, "tickets").expect("it reads");
    assert_eq!((read.run.as_slice(), read.resolvers.get("ticket").map(String::as_str)), (["tickets-mcp".to_string()].as_slice(), Some("get_ticket")));

    let unknown = plugin::problems("[plugin]\nname = \"tickets\"\nrun = [\"x\"]\nshell = true\n", "tickets");
    assert!(unknown[0].starts_with("plugin.toml line 4:") && unknown[0].contains("shell"), "{unknown:?}");
    let wrong = plugin::problems(
        "[plugin]\nname = \"other\"\nrun = []\n\n[[block]]\nkind = \"Ticket\"\nresolver = \"get ticket\"\n\n[[block]]\nkind = \"Ticket\"\nresolver = \"x\"\n",
        "tickets",
    );
    for said in ["must be the mod's name, `tickets`", "`[plugin] run`", "`kind` is `Ticket`", "`resolver` is `get ticket`", "names the kind `Ticket` again"] {
        assert!(wrong.iter().any(|one| one.contains(said)), "{said} in {wrong:?}");
    }
    assert!(plugin::problems(&plugin::starter("tickets"), "tickets").is_empty(), "the starter validates");
}

#[tokio::test]
async fn a_plugin_is_listed_and_checked_as_a_mod_and_a_projects_plugin_beside_it() {
    let rig = rig();
    let scratch = fleet::test_support::tmp::TempDir::new();
    let program = a_server(scratch.path());
    a_plugin(&rig.fleet.mods_dir(), "tickets", &program);
    a_plugin(&rig.fleet.mods_dir(), "broken", &program);
    std::fs::write(rig.fleet.mods_dir().join("broken/plugin.toml"), "[plugin]\nname = \"broken\"\n").expect("broken");
    let project = a_project(&rig).await;
    a_plugin(&plugin::project_folder(&rig.fleet.kit_folder(), &project).expect("a folder"), "tickets", &program);

    let list = rig.fleet.list_mods().await.expect("listed").mods;
    let row = |name: &str| list.iter().find(|one| one.name == name).unwrap_or_else(|| panic!("{name} in {list:?}"));
    assert_eq!((row("tickets").kind, row("tickets").valid), (Some(ModKind::Plugin), true));
    assert!(!row("broken").valid && row("broken").reason.as_deref().is_some_and(|why| why.contains("plugin.toml")), "{:?}", row("broken"));
    let theirs = plugin::project_id(&project, "tickets");
    assert_eq!((row(&theirs).origin, row(&theirs).kind, row(&theirs).valid), (ModOrigin::Project, Some(ModKind::Plugin), true));

    let checked = rig.fleet.validate_mod(String::from("broken")).await.expect("checked");
    assert!(!checked.valid && checked.problems.iter().any(|one| one.contains("run")), "{:?}", checked.problems);
    assert!(rig.fleet.validate_mod(theirs).await.expect("a project's plugin is checked by its id").valid);
}

#[tokio::test]
async fn a_hosted_job_gets_its_projects_plugin_and_the_owners_own_of_every_other_name() {
    let rig = rig();
    let scratch = fleet::test_support::tmp::TempDir::new();
    let program = a_server(scratch.path());
    a_plugin(&rig.fleet.mods_dir(), "tickets", &program);
    a_plugin(&rig.fleet.mods_dir(), "notes", "/opt/notes-mcp");
    // Started before the project is, since a Job started naming no project is put in the one project of its repository.
    let (alone, _) = a_job(&rig).await;
    let project = a_project(&rig).await;
    a_plugin(&plugin::project_folder(&rig.fleet.kit_folder(), &project).expect("a folder"), "tickets", "/opt/project-tickets");

    let in_project = rig.start_for(Some(&project), false).await;
    rig.send(&in_project, "go").await;
    eventually(|| async { rig.stand_in.starts().iter().any(|one| one.session == in_project.as_str()) }).await;

    let plugins_of = |id: &SessionId| rig.stand_in.starts().into_iter().find(|one| one.session == id.as_str()).expect("started").plugins;
    let server = |run: &str| vec![run.to_string(), String::from("--stdio")];
    assert_eq!(plugins_of(&alone), vec![(String::from("notes"), server("/opt/notes-mcp")), (String::from("tickets"), server(&program))]);
    assert_eq!(
        plugins_of(&in_project),
        vec![(String::from("tickets"), server("/opt/project-tickets")), (String::from("notes"), server("/opt/notes-mcp"))],
        "the project's plugin of a name is used in place of the owner's"
    );
}

const TRIAGE: &str = r#"{"title":"Triage","kind":"findings","blocks":[
    {"id":"lead","type":"prose","text":"Two tickets."},
    {"id":"found","type":"plugin","plugin":"tickets","kind":"ticket","ref":{"id":"T-42"}},
    {"id":"slow","type":"plugin","plugin":"tickets","kind":"ticket","ref":{"id":"slow"},"snapshot":{"title":"Slow ticket","state":"open"}},
    {"id":"garbled","type":"plugin","plugin":"tickets","kind":"ticket","ref":{"id":"T-1"}},
    {"id":"unknown","type":"plugin","plugin":"nobody","kind":"ticket","ref":{"id":"T-2"}}
]}"#;

#[tokio::test]
async fn a_document_is_served_with_each_plugin_block_resolved_and_a_redraw_asks_nothing_again() {
    let rig = rig();
    let scratch = fleet::test_support::tmp::TempDir::new();
    let program = a_server(scratch.path());
    a_plugin(&rig.fleet.mods_dir(), "tickets", &program);
    let (id, _) = a_job(&rig).await;
    let path = written(&rig, &id).await;

    let served = rig.fleet.get_artifact_page_source(id.clone(), path.clone(), None).await.expect("served");
    let document = read_kept(served.as_bytes()).expect("what is served reads as a document");
    assert!(document.plugin_asks().is_empty(), "no plugin block reaches Bridge: {served}");
    let by_id = |want: &str| document.blocks.iter().find(|one| one.id.as_deref() == Some(want)).unwrap_or_else(|| panic!("{want} in {served}"));
    assert!(matches!(&by_id("found").body, BlockBody::Callout { title: Some(title), text } if title == "T-42" && text == "Fix the login"));
    assert!(matches!(&by_id("slow").body, BlockBody::Prose { text, .. } if text == "**Slow ticket** · open"), "a timeout serves the snapshot");
    assert!(
        matches!(&by_id("garbled").body, BlockBody::Prose { text, .. } if text.contains("`tickets` plugin did not answer") && text.contains("not JSON")),
        "a bad answer with no snapshot names the plugin: {:?}",
        by_id("garbled")
    );
    assert!(matches!(&by_id("unknown").body, BlockBody::Prose { text, .. } if text.contains("`nobody` plugin did not answer")), "{:?}", by_id("unknown"));

    let asked = calls(scratch.path());
    assert_eq!(asked, 3, "one call for each block of a plugin that is there");
    let again = rig.fleet.get_artifact_page_source(id.clone(), path, None).await.expect("served again");
    assert_eq!(calls(scratch.path()), asked, "a redraw is answered from what was kept");
    assert_eq!(again, served);
}

async fn written(rig: &Rig, id: &SessionId) -> String {
    let body = format!(r#"{{"name":"triage","session_id":"{}","document":{TRIAGE}}}"#, id.as_str());
    let write: WriteDocument = ipc::decode("a document to write", body.as_bytes()).expect("a body that reads");
    rig.fleet.write_document(None, write).await.expect("written").path
}
