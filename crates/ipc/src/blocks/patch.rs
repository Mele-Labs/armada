//! JSON Patch on a block document, by block id. A path's first step names a block by its id, wherever it is nested,
//! or one of the document's own fields; the rest is an RFC 6901 pointer inside that block. Hand-written, since a
//! patch crate knows array indexes and not ids.

use serde_json::{Map, Value};

use super::check::{kind_of, DocumentProblems};

const OP_FIELDS: [&str; 5] = ["op", "path", "value", "after", "before"];
/// The document's own fields a patch replaces.
const OWN_FIELDS: [&str; 3] = ["title", "kind", "theme"];

/// `document` with each op of `patch` applied in order, or every op that could not be applied, named by its place
/// in the patch. The result is not checked here: [`super::read_document`] reads it whole.
pub fn patched(mut document: Value, patch: &[Value]) -> Result<Value, DocumentProblems> {
    let problems: Vec<String> = patch
        .iter()
        .enumerate()
        .filter_map(|(at, op)| applied(&mut document, op).err().map(|why| format!("`patch[{at}]` {why}")))
        .collect();
    match problems.is_empty() {
        true => Ok(document),
        false => Err(DocumentProblems(problems)),
    }
}

fn applied(document: &mut Value, op: &Value) -> Result<(), String> {
    let Value::Object(fields) = op else {
        return Err(format!("is {}. An op is an object with `op` and `path`", kind_of(op)));
    };
    let strange: Vec<String> = fields.keys().filter(|key| !OP_FIELDS.contains(&key.as_str())).map(|key| format!("`{key}`")).collect();
    if !strange.is_empty() {
        return Err(format!("has {}, which an op does not take. Fields: {}", strange.join(", "), OP_FIELDS.join(", ")));
    }
    let verb = fields.get("op").and_then(Value::as_str).unwrap_or_default();
    if !["add", "replace", "remove", "move"].contains(&verb) {
        return Err(String::from("needs `op`: add, replace, remove or move"));
    }
    let path = text(fields, "path")?;
    let beside = match (text(fields, "after")?, text(fields, "before")?) {
        (Some(_), Some(_)) => return Err(String::from("has both `after` and `before`. Give one")),
        (Some(id), None) => Some((id, 1)),
        (None, Some(id)) => Some((id, 0)),
        (None, None) => None,
    };
    let value = fields.get("value").cloned();
    let needs_value = || value.clone().ok_or_else(|| format!("needs `value` for `{verb}`"));
    match (verb, path, beside) {
        ("add", None, Some((anchor, offset))) => {
            let (list, at) = list_of(document, anchor)?;
            let at = at + offset;
            list.splice(at..at, blocks_of(needs_value()?));
            Ok(())
        }
        ("add", Some("/-"), None) => {
            let blocks = needs_value().map(blocks_of)?;
            match document.get_mut("blocks") {
                Some(Value::Array(list)) => {
                    list.extend(blocks);
                    Ok(())
                }
                _ => Err(String::from("appends to the document's `blocks`, and the document has no list there")),
            }
        }
        ("move", Some(path), Some((anchor, offset))) => {
            let id = whole_block(path)?;
            if id == anchor {
                return Err(format!("moves `{id}` beside itself"));
            }
            let (list, at) = list_of(document, id)?;
            let block = list.remove(at);
            match list_of(document, anchor) {
                Ok((list, at)) => {
                    list.insert(at + offset, block);
                    Ok(())
                }
                Err(_) => Err(format!("names `{anchor}`, which is not a block outside `{id}`")),
            }
        }
        (_, _, Some(_)) => Err(String::from("takes `after` or `before` only to add blocks beside one, or to move one")),
        ("move", ..) => Err(String::from("moves a block with `path` `/<id>` and `after` or `before`")),
        (_, None, None) => Err(String::from("needs `path`, such as `/<id>` or `/<id>/text`, or `after` or `before` to add beside a block")),
        (verb, Some(path), None) => in_place(document, verb, path, value),
    }
}

/// An op on a path: a document's own field, a whole block by its id, or a place inside a block.
fn in_place(document: &mut Value, verb: &str, path: &str, value: Option<Value>) -> Result<(), String> {
    let Some(rest) = path.strip_prefix('/') else {
        return Err(format!("has `path` `{path}`. A path starts with `/`"));
    };
    let (first, inner) = match rest.split_once('/') {
        Some((first, inner)) => (unescaped(first), Some(inner)),
        None => (unescaped(rest), None),
    };
    if OWN_FIELDS.contains(&first.as_str()) {
        return match (verb, inner, value) {
            ("replace", None, Some(value)) => {
                if let Value::Object(fields) = document {
                    fields.insert(first, value);
                }
                Ok(())
            }
            _ => Err(format!("names the document's `{first}`, which takes `replace` with a `value`, as a whole")),
        };
    }
    if first == "blocks" || first == "changes" || first == "-" {
        return Err(format!("names `/{first}`. Name a block by its id, add with `/-` or `after`, or give `changes` beside the patch"));
    }
    let (list, at) = list_of(document, &first)?;
    let Some(inner) = inner else {
        return match (verb, value) {
            ("remove", _) => {
                list.remove(at);
                Ok(())
            }
            ("replace", Some(Value::Object(mut block))) => {
                block.entry("id").or_insert_with(|| Value::String(first.clone()));
                list[at] = Value::Object(block);
                Ok(())
            }
            ("replace", Some(other)) => Err(format!("replaces block `{first}` with {}. A block is an object", kind_of(&other))),
            ("replace", None) => Err(String::from("needs `value` for `replace`")),
            _ => Err(format!("adds at block `{first}` itself. Add beside it with `after` or `before`, or inside it with a path such as `/{first}/blocks/-`")),
        };
    };
    let tokens: Vec<String> = inner.split('/').map(unescaped).collect();
    pointed(&mut list[at], &tokens, verb, value).map_err(|why| format!("has `path` `{path}`: {why}"))
}

/// RFC 6902 `add`, `replace` or `remove` at `tokens` inside `target`.
fn pointed(target: &mut Value, tokens: &[String], verb: &str, value: Option<Value>) -> Result<(), String> {
    let Some((last, above)) = tokens.split_last() else { return Err(String::from("it names nothing")) };
    let mut parent = target;
    for token in above {
        parent = match parent {
            Value::Object(fields) => fields.get_mut(token),
            Value::Array(items) => token.parse::<usize>().ok().and_then(|at| items.get_mut(at)),
            _ => None,
        }
        .ok_or_else(|| format!("the block holds nothing at `{token}`"))?;
    }
    let needs = |value: Option<Value>| value.ok_or_else(|| format!("`{verb}` needs `value`"));
    match parent {
        Value::Object(fields) => match verb {
            "add" => {
                fields.insert(last.clone(), needs(value)?);
                Ok(())
            }
            "replace" if fields.contains_key(last) => {
                fields.insert(last.clone(), needs(value)?);
                Ok(())
            }
            "remove" if fields.remove(last).is_some() => Ok(()),
            _ => Err(format!("the block has no `{last}` to {verb}")),
        },
        Value::Array(items) => {
            let index = match last.as_str() {
                "-" if verb == "add" => items.len(),
                index => index.parse::<usize>().map_err(|_| format!("`{index}` is not a place in a list"))?,
            };
            let limit = if verb == "add" { items.len() } else { items.len().saturating_sub(1) };
            if items.is_empty() && verb != "add" || index > limit {
                return Err(format!("the list holds {} and has no place {index}", items.len()));
            }
            match verb {
                "add" => items.insert(index, needs(value)?),
                "replace" => items[index] = needs(value)?,
                _ => {
                    items.remove(index);
                }
            }
            Ok(())
        }
        other => Err(format!("`{last}` is inside {}, which holds no fields", kind_of(other))),
    }
}

/// The id a path `/<id>` names, where it names a whole block and no more.
fn whole_block(path: &str) -> Result<&str, String> {
    match path.strip_prefix('/') {
        Some(id) if !id.is_empty() && !id.contains('/') => Ok(id),
        _ => Err(format!("has `path` `{path}`, and a move names a whole block as `/<id>`")),
    }
}

/// The list holding the block with id `id`, wherever it is nested, and its place in that list.
fn list_of<'a>(document: &'a mut Value, id: &str) -> Result<(&'a mut Vec<Value>, usize), String> {
    let not_found = || format!("names `{id}`, and no block has that id");
    let mut list = match document.get_mut("blocks") {
        Some(Value::Array(list)) => list,
        _ => return Err(not_found()),
    };
    let chain = chain_to(list, id).ok_or_else(not_found)?;
    let (last, above) = chain.split_last().ok_or_else(not_found)?;
    for at in above {
        list = match list.get_mut(*at).and_then(|block| block.get_mut("blocks")) {
            Some(Value::Array(inner)) => inner,
            _ => return Err(not_found()),
        };
    }
    Ok((list, *last))
}

/// The places, list by list, that lead to the block with id `id`.
fn chain_to(blocks: &[Value], id: &str) -> Option<Vec<usize>> {
    for (at, block) in blocks.iter().enumerate() {
        if block.get("id").and_then(Value::as_str) == Some(id) {
            return Some(vec![at]);
        }
        if let Some(Value::Array(inner)) = block.get("blocks") {
            if let Some(mut chain) = chain_to(inner, id) {
                chain.insert(0, at);
                return Some(chain);
            }
        }
    }
    None
}

/// One block, or a list of blocks, as the blocks to put in place.
fn blocks_of(value: Value) -> Vec<Value> {
    match value {
        Value::Array(blocks) => blocks,
        block => vec![block],
    }
}

fn text<'a>(fields: &'a Map<String, Value>, name: &str) -> Result<Option<&'a str>, String> {
    match fields.get(name) {
        None => Ok(None),
        Some(Value::String(text)) => Ok(Some(text.as_str())),
        Some(other) => Err(format!("has `{name}` as {}. It must be a string", kind_of(other))),
    }
}

/// An RFC 6901 token as written: `~1` is `/` and `~0` is `~`.
fn unescaped(token: &str) -> String {
    token.replace("~1", "/").replace("~0", "~")
}
