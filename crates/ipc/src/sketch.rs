//! `show_sketch`: a session draws the person a diagram.
//!
//! **The scene is checked here, in the crate where bytes enter.** Bridge draws a
//! scene that does not validate as an empty frame and says nothing, so the only place an agent can
//! be told what is wrong with its drawing is before it is kept.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::SessionId;

pub(crate) mod screen;
mod mocks;

pub use mocks::{page_mocks, MockNode};

/// What a node may be.
pub const SCENE_KINDS: [&str; 8] = ["box", "group", "lane", "label", "code", "wire", "screen", "mock"];

/// What a `wire` node stands for.
pub const WIRE_PARTS: [&str; 6] = ["button", "input", "list", "card", "nav", "text"];

/// The outline a `box` node's `shape` may name.
pub const SCENE_SHAPES: [&str; 6] = ["box", "pill", "circle", "diamond", "cylinder", "hexagon"];

/// What a node's `state` may say: where the thing it draws stands.
pub const SCENE_STATES: [&str; 5] = ["done", "running", "checking", "waiting", "failed"];

/// The colours a node's or an edge's `color` may name.
pub const SCENE_COLORS: [&str; 7] = ["blue", "teal", "green", "amber", "orange", "red", "grey"];

/// How an edge's `line` may be drawn.
pub const SCENE_LINES: [&str; 3] = ["solid", "dashed", "dotted"];

/// Where an edge's `head` may sit.
pub const SCENE_HEADS: [&str; 4] = ["end", "start", "both", "none"];

/// How an edge's `path` may run between its nodes.
pub const SCENE_PATHS: [&str; 3] = ["elbow", "straight", "curve"];

/// The registry glyphs a node's `icon` may name. The one list: the scene reader and the validator both use it, and a test holds the tool description to it.
pub const SCENE_ICONS: [&str; 25] = [
    "activity", "bot", "box", "clock", "cpu", "eye", "file", "git-branch", "git-merge", "globe",
    "hammer", "hard-drive", "layers", "lock", "package", "rocket", "scale", "scroll-text",
    "server", "settings", "shield-check", "terminal", "webhook", "wrench", "zap",
];

/// The glyphs a `mock` may name as `<i data-icon>`. A test holds the tool description to this list.
pub const MOCK_GLYPHS: [&str; 53] = [
    "activity", "bell", "bot", "box", "check", "chevron-down", "chevron-right", "circle", "circle-alert",
    "circle-check", "circle-dot", "circle-help", "circle-pause", "circle-x", "clock", "cpu", "ellipsis", "eye",
    "file", "file-text", "filter", "folder", "git-branch", "git-merge", "git-pull-request", "globe", "hammer",
    "hard-drive", "layers", "link", "loader-circle", "lock", "package", "pencil", "play", "plus", "refresh-cw",
    "rocket", "scale", "scroll-text", "search", "server", "settings", "shield-check", "sliders-horizontal",
    "terminal", "ticket", "triangle-alert", "user", "webhook", "wrench", "x", "zap",
];

/// Most nodes, edges and strokes one scene holds.
pub const MOST_NODES: usize = 80;
pub const MOST_EDGES: usize = 120;
pub const MOST_STROKES: usize = 20;
/// Most `mock` nodes one scene holds. Each is a sealed frame Bridge loads, so the count is what the
/// window pays for as well as the bytes.
pub const MOST_MOCKS: usize = 12;
/// Most the scene weighs once written. **It rides on the session's record**, which is published
/// whole on every change, so a sketch is paid for by every event that follows it.
pub const MOST_SCENE_BYTES: usize = 32 * 1024;
/// Most characters in a sketch's title, which is also what a second call replaces it by.
pub const MOST_TITLE_CHARS: usize = 120;

const TOP_FIELDS: [&str; 3] = ["nodes", "edges", "strokes"];
pub(crate) const NODE_FIELDS: [&str; 19] = [
    "id", "kind", "x", "y", "w", "h", "title", "body", "icon", "lang", "wire", "screen", "html", "css", "styles", "step",
    "shape", "color", "state",
];
pub(crate) const EDGE_FIELDS: [&str; 10] = ["id", "from", "to", "label", "flow", "step", "color", "line", "head", "path"];
/// The one node field Fleet writes and an agent may not: the hash of the kept style set a `mock`
/// was drawn with. It is in `scene.ts` and not in [`NODE_FIELDS`].
const KEPT_FIELD: &str = "kept";
const STROKE_FIELDS: [&str; 2] = ["id", "points"];
const POINT_FIELDS: [&str; 2] = ["x", "y"];

/// Problems listed in one refusal, so an agent fixes a drawing in a round or two and the answer
/// stays short.
const MOST_PROBLEMS_SAID: usize = 12;

/// A scene as the agent sent it. **Opaque to every crate but this one**: it is read only through
/// [`ShowSketch::checked`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RawScene(pub(crate) Value);

/// `show_sketch`: a session draws the person a diagram, which lands on its ledger.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShowSketch {
    /// What the ledger calls it. **A second sketch with the same title replaces the first.**
    pub title: String,
    pub scene: RawScene,
    /// Which session draws it. **Read only where the connection places no hosted session**, as
    /// `ShowWindow`'s is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
    /// The title of an earlier sketch of this session, which the owner reads this one as a change
    /// to. Fleet keeps that scene whole at the call, so a later replacement does not move the diff.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub against: Option<String>,
    /// What the sketch is for and what his answer changes, in one sentence of at most 200 characters.
    #[serde(rename = "for", default, skip_serializing_if = "Option::is_none")]
    pub for_line: Option<String>,
    /// At most 5, each `http(s)`. Fleet adds the task, plan step and pull requests it knows.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<crate::ForLink>,
    /// The feature, or features, it is made for: a slug or a list of slugs. Fleet files it under them as a link. **A slug the
    /// project does not hold is kept for the Operator to confirm, and never refused.**
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feature: Option<crate::FeatureNames>,
    /// Whether it is put to the person to approve or send back. **`false` for a sketch that only explains**: it never
    /// waits on him and has no Approve, and his note on it reaches the Job as a message. Left out while `true`.
    #[serde(default = "asks", skip_serializing_if = "is_asking")]
    pub asks: bool,
    /// The question the sketch puts to him, in plain words ending with `?`, which titles his item. **Required on a
    /// sketch that asks**, but for one the pending plan names, which asks with the plan.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub question: Option<String>,
}

fn asks() -> bool {
    true
}

fn is_asking(asks: &bool) -> bool {
    *asks
}

/// The keys of a sketch's `detail` that put it to the person and say how he answered. `detail`
/// holds strings only, so each is a string: `asked` is `"true"`, `settled` a [`SketchHow::word`].
pub const SKETCH_ASKED: &str = "asked";
/// Which drawing of the title this is, new on every `show_sketch`. `answer_sketch` names it back.
pub const SKETCH_DRAWN: &str = "drawn";
pub const SKETCH_SETTLED: &str = "settled";
pub const SKETCH_SETTLED_AT: &str = "settled_at";
/// `"true"` where the sketch was taken back, by the job's `withdraw_sketch` or the person's Withdraw: its
/// card shows no answer and Needs you does not raise it. A new drawing of the title does not carry it.
pub const SKETCH_WITHDRAWN: &str = "withdrawn";
/// His note on `sent_back`, or his words with an approval. Absent where he gave none.
pub const SKETCH_WORDS: &str = "words";
/// The plan version whose Approve settled it, as text, where `approve_plan` settled it with the plan that
/// named it. A new drawing of the title does not carry it.
pub const SKETCH_IN_PLAN: &str = "in_plan";

/// How the person answered a sketch put to him.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SketchHow {
    Approved,
    /// Sent back with a note, to be drawn again under the same title.
    SentBack,
}

impl SketchHow {
    /// What `detail.settled` holds.
    pub fn word(self) -> &'static str {
        match self {
            SketchHow::Approved => "approved",
            SketchHow::SentBack => "sent_back",
        }
    }
}

/// `answer_sketch`: the person approves a sketch the session showed, or sends it back with a note.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnswerSketch {
    pub session_id: SessionId,
    /// The sketch's ledger id, `sketch:<title>`.
    pub sketch: String,
    /// `detail.drawn` of the drawing he answered. **One drawn again since is refused**, so an
    /// answer never lands on a drawing he did not see.
    pub drawn: String,
    pub how: SketchHow,
    /// The note, which `sent_back` needs. Words with an approval are passed on too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub words: Option<String>,
    /// Pictures and tags that go with the words.
    #[serde(default, skip_serializing_if = "crate::AnswerExtras::is_empty")]
    pub extras: crate::AnswerExtras,
}

/// A sketch that passed every rule, in the form the ledger keeps it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sketch {
    pub title: String,
    /// The scene as JSON text, because an attachment's detail holds strings only.
    pub scene: String,
    pub nodes: usize,
    pub edges: usize,
    /// The earlier scene it is read against, as `{"title", "scene"}` written out, with `scene` the
    /// earlier scene's JSON text. Absent where the call named none.
    pub against: Option<String>,
}

impl Sketch {
    /// This sketch read against `earlier`, the scene text of the sketch titled `title`. **The two
    /// are counted together in [`MOST_SCENE_BYTES`]**, because both ride on the record.
    pub fn read_against(mut self, title: &str, earlier: &str) -> Result<Sketch, String> {
        let kept = crate::encode(&serde_json::json!({ "title": title, "scene": earlier }))
            .map_err(|why| refusal(&[why.to_string()]))?;
        let weight = self.scene.len() + kept.len();
        if weight > MOST_SCENE_BYTES {
            return Err(refusal(&[format!(
                "the scene and the sketch `{title}` it is drawn against weigh {weight} bytes together \
                 and a sketch holds at most {MOST_SCENE_BYTES}. Draw less per sketch, or leave \
                 `against` out"
            )]));
        }
        self.against = Some(kept);
        Ok(self)
    }
}

impl ShowSketch {
    /// The title of the sketch this one is read against, trimmed. A blank one is refused rather than
    /// taken for none, because the agent meant something.
    pub fn against_title(&self) -> Result<Option<String>, String> {
        match self.against.as_deref().map(str::trim) {
            None => Ok(None),
            Some("") => Err(refusal(&[String::from("`against` is blank. Name the sketch to read this one against, or leave it out")])),
            Some(title) => Ok(Some(title.to_string())),
        }
    }

    /// The sketch, or every reason it is refused in one message an agent can act on.
    pub fn checked(&self) -> Result<Sketch, String> {
        self.checked_for("show_sketch")
    }

    /// [`Self::checked`] for a scene that arrived through another tool, whose name the refusal asks
    /// the agent to call again.
    pub fn checked_for(&self, tool: &str) -> Result<Sketch, String> {
        let mut problems = Vec::new();
        let title = self.title.trim().to_string();
        if title.is_empty() {
            problems.push(String::from("`title` is blank, and a sketch is replaced by its title"));
        } else if title.chars().count() > MOST_TITLE_CHARS {
            problems.push(format!("`title` is longer than {MOST_TITLE_CHARS} characters"));
        }
        let counts = scene_problems(&self.scene.0, &mut problems);
        if !problems.is_empty() {
            return Err(refusal_for(&problems, tool));
        }
        let (nodes, edges) = counts.unwrap_or_default();
        let scene = crate::encode(&self.scene.0).map_err(|why| refusal_for(&[why.to_string()], tool))?;
        // Room for the `kept` Fleet writes on each mock after this check, so the agent hears the whole weight at once.
        let mocks = mocks::mocks_of(&self.scene.0).len();
        let weight = scene.len() + mocks * mocks::KEPT_WEIGHT;
        if weight > MOST_SCENE_BYTES {
            let said = match mocks {
                0 => too_heavy(weight),
                _ => format!("{} That counts the 32 character `kept` Fleet adds to each `mock`", too_heavy(weight)),
            };
            return Err(refusal_for(&[said], tool));
        }
        Ok(Sketch { title, scene, nodes, edges, against: None })
    }
}

fn too_heavy(bytes: usize) -> String {
    format!(
        "the scene is {bytes} bytes and a sketch holds at most {MOST_SCENE_BYTES}. Draw less \
         per sketch, or split it into two with their own titles"
    )
}

/// Every reason the scene text of a sketch a Job's document embeds will not draw, in the words
/// `show_sketch` refuses with and by the same rules; empty where it draws. **The page keeps a bad
/// scene and Bridge draws it as an empty frame**, so this is how the Job hears of it.
pub fn page_scene_problems(text: &str) -> Vec<String> {
    let raw = match crate::decode::<RawScene>("sketch scene", text.trim().as_bytes()) {
        Ok(raw) => raw,
        Err(why) => return vec![format!("the scene is not JSON: {}", why.why)],
    };
    let mut problems = Vec::new();
    scene_problems(&raw.0, &mut problems);
    if problems.is_empty() {
        if let Ok(written) = crate::encode(&raw.0) {
            if written.len() > MOST_SCENE_BYTES {
                problems.push(too_heavy(written.len()));
            }
        }
    }
    problems.truncate(MOST_PROBLEMS_SAID);
    problems
}

/// Whether a scene read back off the ledger draws: the rules `show_sketch` checks by, with the `kept`
/// hash Fleet wrote into a `mock` node allowed.
pub(crate) fn draws(scene: &Value) -> bool {
    let mut loose = scene.clone();
    if let Some(Value::Array(nodes)) = loose.get_mut("nodes") {
        for node in nodes.iter_mut().filter_map(Value::as_object_mut) {
            node.remove(KEPT_FIELD);
        }
    }
    let mut problems = Vec::new();
    scene_problems(&loose, &mut problems);
    problems.is_empty()
}

fn refusal(problems: &[String]) -> String {
    refusal_for(problems, "show_sketch")
}

fn refusal_for(problems: &[String], tool: &str) -> String {
    let said: Vec<&str> = problems.iter().take(MOST_PROBLEMS_SAID).map(String::as_str).collect();
    let more = match problems.len().saturating_sub(MOST_PROBLEMS_SAID) {
        0 => String::new(),
        left => format!("; and {left} more"),
    };
    format!("the sketch was not drawn: {}{more}. Fix these and call {tool} again", said.join("; "))
}

/// `(nodes, edges)` of a scene whose shape could be read, with what is wrong with it pushed.
fn scene_problems(scene: &Value, problems: &mut Vec<String>) -> Option<(usize, usize)> {
    let fields = match scene {
        Value::Object(fields) => fields,
        Value::String(_) => {
            problems.push(String::from(
                "`scene` is a string. Send the object itself with `nodes` and `edges`, not JSON text",
            ));
            return None;
        }
        other => {
            problems.push(format!("`scene` is {}. It must be an object with `nodes` and `edges`", kind_of(other)));
            return None;
        }
    };
    unknown(fields.keys(), &TOP_FIELDS, "`scene`", problems);
    let (Some(nodes), Some(edges)) = (
        listed(fields.get("nodes"), "nodes", problems),
        listed(fields.get("edges"), "edges", problems),
    ) else {
        return None;
    };
    if nodes.is_empty() {
        problems.push(String::from("`nodes` is empty, and a scene with nothing in it draws an empty frame"));
    }
    for (what, held, most) in [("nodes", nodes.len(), MOST_NODES), ("edges", edges.len(), MOST_EDGES)] {
        if held > most {
            problems.push(format!("`{what}` holds {held} and a sketch holds at most {most}. Split it into two sketches"));
            return None;
        }
    }
    let mocks = nodes.iter().filter(|node| node.get("kind").and_then(Value::as_str) == Some("mock")).count();
    if mocks > MOST_MOCKS {
        problems.push(format!(
            "`nodes` holds {mocks} `mock` nodes and a sketch holds at most {MOST_MOCKS}. Split it into two sketches"
        ));
        return None;
    }
    let ids = node_problems(nodes, problems);
    edge_problems(edges, &ids, problems);
    if let Some(strokes) = fields.get("strokes") {
        stroke_problems(strokes, problems);
    }
    Some((nodes.len(), edges.len()))
}

fn listed<'a>(value: Option<&'a Value>, name: &str, problems: &mut Vec<String>) -> Option<&'a Vec<Value>> {
    match value {
        Some(Value::Array(list)) => Some(list),
        Some(other) => {
            problems.push(format!("`{name}` is {}. It must be a list", kind_of(other)));
            None
        }
        None => {
            problems.push(format!("`{name}` is missing. Send it as a list, empty where there is none"));
            None
        }
    }
}

/// Every node's id that is usable, for the edges to join.
fn node_problems(nodes: &[Value], problems: &mut Vec<String>) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    for (at, node) in nodes.iter().enumerate() {
        let here = place("nodes", at, node);
        let Value::Object(fields) = node else {
            problems.push(format!("{here}: must be an object, is {}", kind_of(node)));
            continue;
        };
        if fields.contains_key(KEPT_FIELD) {
            problems.push(format!(
                "{here}: has `{KEPT_FIELD}`, which Fleet writes when it keeps the sketch. Leave it out"
            ));
        }
        unknown(fields.keys().filter(|key| key.as_str() != KEPT_FIELD), &NODE_FIELDS, &here, problems);
        match fields.get("id") {
            Some(Value::String(id)) if !id.is_empty() => match ids.iter().position(|one| one == id) {
                Some(first) => problems.push(format!("{here}: repeats the id of nodes[{first}]. Ids are unique")),
                None => ids.push(id.clone()),
            },
            _ => problems.push(format!("{here}: needs `id`, a non-empty string")),
        }
        let kind = match fields.get("kind") {
            Some(Value::String(kind)) if SCENE_KINDS.contains(&kind.as_str()) => Some(kind.as_str()),
            other => {
                problems.push(format!("{here}: `kind` is {}. Allowed: {}", seen(other), SCENE_KINDS.join(", ")));
                None
            }
        };
        for name in ["x", "y"] {
            number(fields.get(name), name, true, &here, problems);
        }
        let sized = matches!(kind, Some("group" | "lane"));
        for name in ["w", "h"] {
            if sized && fields.get(name).is_none() {
                problems.push(format!("{here}: a `{}` needs `{name}`, its size", kind.unwrap_or_default()));
            } else {
                number(fields.get(name), name, false, &here, problems);
            }
        }
        number(fields.get("step"), "step", false, &here, problems);
        for name in ["title", "body", "lang"] {
            text(fields.get(name), name, &here, problems);
        }
        match fields.get("icon") {
            Some(Value::String(said)) if !SCENE_ICONS.contains(&said.as_str()) && MOCK_GLYPHS.contains(&said.as_str()) => problems.push(format!(
                "{here}: `icon` `{said}` is a glyph for a mock's `<i data-icon>`, not for a node's `icon`. A node's icon is one of: {}",
                SCENE_ICONS.join(", ")
            )),
            other => one_of(other, "icon", &SCENE_ICONS, &here, problems),
        }
        one_of(fields.get("wire"), "wire", &WIRE_PARTS, &here, problems);
        one_of(fields.get("shape"), "shape", &SCENE_SHAPES, &here, problems);
        one_of(fields.get("color"), "color", &SCENE_COLORS, &here, problems);
        one_of(fields.get("state"), "state", &SCENE_STATES, &here, problems);
        match (kind, fields.get("screen")) {
            (Some("screen"), Some(tree)) => screen::problems(tree, &format!("{here} screen"), problems),
            (Some("screen"), None) => problems.push(format!("{here}: a `screen` needs `screen`, its layout tree")),
            (Some(other), Some(_)) if other != "screen" => {
                problems.push(format!("{here}: `screen` is for a `screen` node, and this is a `{other}`"));
            }
            _ => {}
        }
        mock_problems(kind, fields, &here, problems);
    }
    ids
}

/// `html`, `css` and `styles` are for a `mock` node, which needs `w` and some `html`.
fn mock_problems(kind: Option<&str>, fields: &serde_json::Map<String, Value>, here: &str, problems: &mut Vec<String>) {
    if kind != Some("mock") {
        if let Some(other) = kind {
            for name in ["html", "css", "styles"] {
                if fields.contains_key(name) {
                    problems.push(format!("{here}: `{name}` is for a `mock` node, and this is a `{other}`"));
                }
            }
        }
        return;
    }
    if fields.get("w").is_none() {
        problems.push(format!("{here}: a `mock` needs `w`, the width of its frame"));
    }
    match fields.get("html") {
        Some(Value::String(html)) if !html.trim().is_empty() => {}
        Some(Value::String(_)) => problems.push(format!("{here}: `html` is blank. A `mock` needs the HTML it draws")),
        None => problems.push(format!("{here}: a `mock` needs `html`, the HTML it draws")),
        other => problems.push(format!("{here}: `html` is {}. It must be a string", seen(other))),
    }
    text(fields.get("css"), "css", here, problems);
    match fields.get("styles") {
        None => {}
        Some(Value::Array(paths)) => {
            if let Some(at) = paths.iter().position(|path| !path.is_string()) {
                problems.push(format!(
                    "{here}: `styles[{at}]` is {}. `styles` must be a list of repository paths, as strings",
                    seen(paths.get(at))
                ));
            }
        }
        other => problems.push(format!("{here}: `styles` is {}. It must be a list of strings", seen(other))),
    }
}

fn edge_problems(edges: &[Value], nodes: &[String], problems: &mut Vec<String>) {
    let mut ids: Vec<&str> = Vec::new();
    for (at, edge) in edges.iter().enumerate() {
        let here = place("edges", at, edge);
        let Value::Object(fields) = edge else {
            problems.push(format!("{here}: must be an object, is {}", kind_of(edge)));
            continue;
        };
        unknown(fields.keys(), &EDGE_FIELDS, &here, problems);
        match fields.get("id") {
            Some(Value::String(id)) if !id.is_empty() => match ids.iter().position(|one| one == id) {
                Some(first) => problems.push(format!("{here}: repeats the id of edges[{first}]. Ids are unique")),
                None => ids.push(id),
            },
            _ => problems.push(format!("{here}: needs `id`, a non-empty string")),
        }
        for end in ["from", "to"] {
            match fields.get(end) {
                Some(Value::String(named)) if nodes.contains(named) => {}
                Some(Value::String(named)) => problems.push(format!(
                    "{here}: `{end}` is `{named}`, which no node has. Node ids: {}",
                    nodes.iter().take(20).cloned().collect::<Vec<_>>().join(", ")
                )),
                other => problems.push(format!("{here}: `{end}` is {}. It must be the id of a node", seen(other))),
            }
        }
        text(fields.get("label"), "label", &here, problems);
        number(fields.get("step"), "step", false, &here, problems);
        one_of(fields.get("color"), "color", &SCENE_COLORS, &here, problems);
        one_of(fields.get("line"), "line", &SCENE_LINES, &here, problems);
        one_of(fields.get("head"), "head", &SCENE_HEADS, &here, problems);
        one_of(fields.get("path"), "path", &SCENE_PATHS, &here, problems);
        if let Some(flow) = fields.get("flow") {
            if !flow.is_boolean() {
                problems.push(format!("{here}: `flow` is {}. It must be true or false", seen(Some(flow))));
            }
        }
    }
}

fn stroke_problems(strokes: &Value, problems: &mut Vec<String>) {
    let Value::Array(list) = strokes else {
        problems.push(format!("`strokes` is {}. It must be a list", kind_of(strokes)));
        return;
    };
    if list.len() > MOST_STROKES {
        problems.push(format!("`strokes` holds {} and a sketch holds at most {MOST_STROKES}", list.len()));
        return;
    }
    for (at, stroke) in list.iter().enumerate() {
        let here = format!("strokes[{at}]");
        let Value::Object(fields) = stroke else {
            problems.push(format!("{here}: must be an object, is {}", kind_of(stroke)));
            continue;
        };
        unknown(fields.keys(), &STROKE_FIELDS, &here, problems);
        if !matches!(fields.get("id"), Some(Value::String(_))) {
            problems.push(format!("{here}: needs `id`, a string"));
        }
        let Some(Value::Array(points)) = fields.get("points") else {
            problems.push(format!("{here}: needs `points`, a list of objects with `x` and `y`"));
            continue;
        };
        for (index, point) in points.iter().enumerate() {
            let spot = format!("{here}.points[{index}]");
            let Value::Object(coordinates) = point else {
                problems.push(format!("{spot}: must be an object with `x` and `y`, is {}", kind_of(point)));
                break;
            };
            unknown(coordinates.keys(), &POINT_FIELDS, &spot, problems);
            for name in POINT_FIELDS {
                number(coordinates.get(name), name, true, &spot, problems);
            }
        }
    }
}

/// `nodes[2] `api``: where a part is, and what it calls itself where it has an id.
fn place(list: &str, at: usize, part: &Value) -> String {
    match part.get("id") {
        Some(Value::String(id)) if !id.is_empty() => format!("{list}[{at}] `{id}`"),
        _ => format!("{list}[{at}]"),
    }
}

fn unknown<'a>(
    keys: impl Iterator<Item = &'a String>,
    allowed: &[&str],
    here: &str,
    problems: &mut Vec<String>,
) {
    let strange: Vec<String> =
        keys.filter(|key| !allowed.contains(&key.as_str())).map(|key| format!("`{key}`")).collect();
    if !strange.is_empty() {
        problems.push(format!(
            "{here}: has {}, which it does not take. Fields: {}",
            strange.join(", "),
            allowed.join(", ")
        ));
    }
}

fn number(value: Option<&Value>, name: &str, required: bool, here: &str, problems: &mut Vec<String>) {
    match value {
        Some(Value::Number(_)) => {}
        None if !required => {}
        None => problems.push(format!("{here}: needs `{name}`, a number")),
        other => problems.push(format!("{here}: `{name}` is {}. It must be a number", seen(other))),
    }
}

fn text(value: Option<&Value>, name: &str, here: &str, problems: &mut Vec<String>) {
    match value {
        None | Some(Value::String(_)) => {}
        other => problems.push(format!("{here}: `{name}` is {}. It must be a string", seen(other))),
    }
}

fn one_of(value: Option<&Value>, name: &str, allowed: &[&str], here: &str, problems: &mut Vec<String>) {
    match value {
        None => {}
        Some(Value::String(said)) if allowed.contains(&said.as_str()) => {}
        other => problems.push(format!("{here}: `{name}` is {}. Allowed: {}", seen(other), allowed.join(", "))),
    }
}

/// A value as a refusal quotes it: a string by its text, anything else by its kind.
fn seen(value: Option<&Value>) -> String {
    match value {
        None => String::from("missing"),
        Some(Value::String(said)) => format!("`{}`", said.chars().take(40).collect::<String>()),
        Some(other) => kind_of(other),
    }
}

fn kind_of(value: &Value) -> String {
    String::from(match value {
        Value::Null => "null",
        Value::Bool(_) => "a boolean",
        Value::Number(_) => "a number",
        Value::String(_) => "a string",
        Value::Array(_) => "a list",
        Value::Object(_) => "an object",
    })
}
