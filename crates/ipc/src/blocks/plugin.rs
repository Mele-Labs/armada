//! A plugin's card in a document, and the blocks a plugin answered for one. Fleet asks, and Bridge only ever reads the
//! document with each plugin block already put in its place. `docs/concepts/mods.md`, *Plugin mods*.

use std::collections::BTreeMap;

use serde_json::Value;

use super::{read_document, Block, BlockBody, BlockDocument, CardSnapshot, ProseSize, Surface};

/// Most blocks one plugin's answer holds, nested ones counted.
pub const MOST_ANSWER_BLOCKS: usize = 50;

/// Most characters of a plugin's reason a document says.
const MOST_WHY_CHARS: usize = 200;

/// One plugin block a document holds, as Fleet asks the plugin about it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginAsk {
    /// The block's id.
    pub id: String,
    pub plugin: String,
    pub kind: String,
    /// The resolver's arguments, as JSON.
    pub arguments: String,
}

/// What a plugin's resolver answered, read as blocks: `{"blocks": [...]}`, each checked as a document's are, with no
/// plugin block among them, and each id dropped so the document it lands in gives them ones of its own.
pub fn read_answer(bytes: &[u8]) -> Result<Vec<Block>, String> {
    let value: Value = crate::decode("a plugin's answer", bytes).map_err(|why| format!("its answer is not JSON: {}", why.why))?;
    let Value::Object(mut fields) = value else {
        return Err(String::from("its answer is not an object with `blocks`"));
    };
    let Some(blocks) = fields.remove("blocks").filter(Value::is_array) else {
        return Err(String::from("its answer has no `blocks` list"));
    };
    let mut document = serde_json::Map::new();
    document.insert(String::from("title"), Value::String(String::from("answer")));
    document.insert(String::from("kind"), Value::String(String::from("answer")));
    document.insert(String::from("blocks"), blocks);
    let read = read_document(Value::Object(document)).map_err(|problems| format!("its answer breaks a rule: {}", problems.refusal()))?;
    let every = read.every_block();
    if every.len() > MOST_ANSWER_BLOCKS {
        return Err(format!("its answer holds {} blocks and holds at most {MOST_ANSWER_BLOCKS}", every.len()));
    }
    if every.iter().any(|block| matches!(block.body, BlockBody::Plugin { .. })) {
        return Err(String::from("its answer holds a plugin block, and a plugin answers with blocks Bridge draws"));
    }
    if read.blocks.is_empty() {
        return Err(String::from("it answered no blocks"));
    }
    let mut blocks = read.blocks;
    unnamed(&mut blocks);
    Ok(blocks)
}

fn unnamed(blocks: &mut [Block]) {
    for block in blocks {
        block.id = None;
        if let BlockBody::Grid { blocks, .. } | BlockBody::Stack { blocks, .. } = &mut block.body {
            unnamed(blocks);
        }
    }
}

impl BlockDocument {
    /// Every plugin block, wherever it is nested, in document order.
    pub fn plugin_asks(&self) -> Vec<PluginAsk> {
        self.every_block()
            .into_iter()
            .filter_map(|block| match &block.body {
                BlockBody::Plugin { plugin, kind, refers, .. } => Some(PluginAsk {
                    id: block.id.clone().unwrap_or_default(),
                    plugin: plugin.clone(),
                    kind: kind.clone(),
                    arguments: crate::encode(refers).unwrap_or_else(|_| String::from("{}")),
                }),
                _ => None,
            })
            .collect()
    }

    /// The document with each plugin block put in its place from `answered`, by block id: the blocks its plugin
    /// answered, else its snapshot as a card, else a line naming the plugin that did not answer. **Checked whole**, and
    /// where the answers together break a rule of the document, every plugin block is its snapshot or line instead.
    pub fn resolved(&self, answered: &BTreeMap<String, Result<Vec<Block>, String>>) -> BlockDocument {
        let mut resolved = self.clone();
        resolved.blocks = placed(&self.blocks, &|block| answered.get(block.id.as_deref().unwrap_or_default()).cloned());
        let checked = serde_json::to_value(&resolved).ok().map(read_document);
        match checked {
            Some(Ok(document)) => document,
            Some(Err(problems)) => {
                let why = format!("its answer did not fit the document: {}", problems.0.first().map(String::as_str).unwrap_or_default());
                let mut fallen = self.clone();
                fallen.blocks = placed(&self.blocks, &|_| Some(Err(why.clone())));
                fallen
            }
            None => {
                let mut fallen = self.clone();
                fallen.blocks = placed(&self.blocks, &|_| Some(Err(String::from("its answer could not be read back"))));
                fallen
            }
        }
    }
}

type Answer = Option<Result<Vec<Block>, String>>;

/// `blocks` with each plugin block, nested or not, replaced by what `answer` says of it.
fn placed(blocks: &[Block], answer: &dyn Fn(&Block) -> Answer) -> Vec<Block> {
    blocks
        .iter()
        .map(|block| match &block.body {
            BlockBody::Plugin { .. } => in_place_of(block, answer(block)),
            BlockBody::Grid { cols, gap, blocks } => Block {
                body: BlockBody::Grid { cols: *cols, gap: *gap, blocks: placed(blocks, answer) },
                ..block.clone()
            },
            BlockBody::Stack { direction, gap, align, blocks } => Block {
                body: BlockBody::Stack { direction: *direction, gap: *gap, align: *align, blocks: placed(blocks, answer) },
                ..block.clone()
            },
            _ => block.clone(),
        })
        .collect()
}

/// What stands where the plugin block `block` was: one block answered takes its place and id, several sit in a stack
/// that does, and no answer is its snapshot or a line.
fn in_place_of(block: &Block, answer: Answer) -> Block {
    let BlockBody::Plugin { plugin, kind, snapshot, .. } = &block.body else { return block.clone() };
    match answer {
        Some(Ok(mut blocks)) if blocks.len() == 1 => {
            let mut one = blocks.remove(0);
            one.id = block.id.clone();
            one.span = block.span;
            one.row_span = block.row_span;
            one.surface = one.surface.or(block.surface);
            one.tone = one.tone.or(block.tone);
            one
        }
        Some(Ok(blocks)) if !blocks.is_empty() => Block {
            body: BlockBody::Stack { direction: Default::default(), gap: None, align: None, blocks },
            ..block_like(block)
        },
        Some(Err(why)) => unanswered(block, plugin, kind, snapshot.as_ref(), &why),
        _ => unanswered(block, plugin, kind, snapshot.as_ref(), "it was not asked"),
    }
}

/// `block`'s place in its layout, with nothing in it yet.
fn block_like(block: &Block) -> Block {
    Block { id: block.id.clone(), span: block.span, row_span: block.row_span, surface: block.surface, tone: block.tone, body: block.body.clone() }
}

/// The snapshot as a card, one prose block on a card's surface so it nests no deeper than the block it stands for; or,
/// with no snapshot, a small line naming the plugin and why.
fn unanswered(block: &Block, plugin: &str, kind: &str, snapshot: Option<&CardSnapshot>, why: &str) -> Block {
    let (text, size, surface) = match snapshot {
        Some(snapshot) => {
            let words: Vec<&str> = [Some(snapshot.title.as_str()), snapshot.state.as_deref(), snapshot.line.as_deref()]
                .into_iter()
                .flatten()
                .map(str::trim)
                .filter(|one| !one.is_empty())
                .collect();
            let mut said = words.iter().map(|one| plain(one)).collect::<Vec<_>>();
            if let Some(title) = said.first_mut() {
                *title = format!("**{title}**");
            }
            (said.join(" · "), ProseSize::Body, Some(Surface::Card))
        }
        None => {
            let why: String = plain(why).chars().take(MOST_WHY_CHARS).collect();
            (format!("The `{}` plugin did not answer for this {}: {why}", plain(plugin), plain(kind)), ProseSize::Small, block.surface)
        }
    };
    Block { surface, body: BlockBody::Prose { text, size }, ..block_like(block) }
}

/// Words with the marks inline markdown reads taken out, so what a plugin said is said and never drawn as a link.
fn plain(words: &str) -> String {
    words.chars().filter(|c| !matches!(c, '*' | '`' | '[' | ']')).map(|c| if c.is_control() { ' ' } else { c }).collect()
}
