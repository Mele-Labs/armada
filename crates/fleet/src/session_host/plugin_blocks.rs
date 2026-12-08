//! A block document served with each plugin block put in its place: Fleet calls the resolver the block's plugin names
//! for its kind, with the block's `ref`, and serves what it answered, so Bridge and Pocket draw only blocks they know.
//! `docs/concepts/mods.md`, *Plugin mods*.
//!
//! **Bounded, and kept a little while.** Each call is the server started for it and stopped after it, as a tracker
//! mod's is, every call of a document at once, each given [`RESOLVE_WITHIN`]. An answer, or a refusal, is kept for
//! [`KEPT_FOR`], so a page drawn again does not start every server again.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ipc::blocks::{read_answer, read_kept, Block, PluginAsk};

use crate::daemon::Fleet;
use crate::mods::plugin::{self, Plugin};

/// How long one resolver call may take, its server's start included.
pub const RESOLVE_WITHIN: Duration = Duration::from_secs(5);
/// How long an answer is kept before the plugin is asked again.
pub const KEPT_FOR: Duration = Duration::from_secs(30);
/// The most answers kept at once.
const MOST_KEPT: usize = 256;
/// The most plugin blocks of one document that are asked about. The rest stand as their snapshots.
pub const MOST_ASKS: usize = 20;

type Answer = Result<Vec<Block>, String>;

/// What plugins answered lately, by the call that asked.
#[derive(Clone, Default)]
pub struct PluginAnswers(Arc<Mutex<HashMap<String, (Instant, Answer)>>>);

impl PluginAnswers {
    fn kept(&self, key: &str) -> Option<Answer> {
        let held = self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        held.get(key).filter(|(at, _)| at.elapsed() < KEPT_FOR).map(|(_, answer)| answer.clone())
    }

    fn keep(&self, key: String, answer: Answer) {
        let mut held = self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        held.retain(|_, (at, _)| at.elapsed() < KEPT_FOR);
        if held.len() < MOST_KEPT {
            held.insert(key, (Instant::now(), answer));
        }
    }
}

impl Fleet {
    /// `text`, a kept revision of a block document of the Job `id`, with each plugin block put in its place. The plugins
    /// are the Job's project's and the owner's own. **Never refuses**: a document that does not read is served as kept.
    pub(super) async fn plugins_resolved(&self, id: &str, text: String) -> String {
        let Ok(document) = read_kept(text.as_bytes()) else { return text };
        let asks = document.plugin_asks();
        if asks.is_empty() {
            return text;
        }
        let project = self.store().lock().await.hosting(id).ok().flatten().and_then(|hosting| hosting.project);
        let switches = self.mod_switches_read().await.unwrap_or_default();
        let (mods, kit, kept) = (self.mods_dir(), self.kit_folder(), self.plugin_answers().clone());
        let answers = tokio::task::spawn_blocking(move || {
            let plugins = plugin::applying(&mods, &kit, project.as_deref(), &switches);
            answered(&plugins, &asks, &kept)
        })
        .await
        .unwrap_or_default();
        ipc::encode(&document.resolved(&answers)).unwrap_or(text)
    }

    /// Each plugin's server a Job in `project`, or in none, is started with, by the plugin's name: its project's that
    /// are on and valid, then the owner's own of every other name.
    /// Boxed here: built inline in `process_of`, its future sat in every sender's debug frame and put a test thread's
    /// 2 MiB stack past its end.
    pub(crate) fn plugin_servers<'a>(
        &'a self,
        project: Option<&'a str>,
    ) -> std::pin::Pin<Box<impl std::future::Future<Output = Vec<(String, Vec<String>)>> + 'a>> {
        Box::pin(async move {
            let switches = self.mod_switches_read().await.unwrap_or_default();
            let (mods, kit, project) = (self.mods_dir(), self.kit_folder(), project.map(str::to_string));
            let plugins = tokio::task::spawn_blocking(move || plugin::applying(&mods, &kit, project.as_deref(), &switches)).await.unwrap_or_default();
            plugins.into_iter().map(|one| (one.name, one.run)).collect()
        })
    }
}

/// Each ask's answer by its block's id: one kept from lately, else the plugin's resolver called now, every call at once,
/// and a call two blocks share made once.
pub fn answered(plugins: &[Plugin], asks: &[PluginAsk], kept: &PluginAnswers) -> BTreeMap<String, Answer> {
    let mut out = BTreeMap::new();
    let mut calls: BTreeMap<String, (Vec<String>, String, String)> = BTreeMap::new();
    let mut waiting = Vec::new();
    for (at, ask) in asks.iter().enumerate() {
        if at >= MOST_ASKS {
            out.insert(ask.id.clone(), Err(format!("a document asks plugins about {MOST_ASKS} blocks at most")));
            continue;
        }
        let Some(found) = plugins.iter().find(|one| one.name == ask.plugin) else {
            out.insert(ask.id.clone(), Err(String::from("no plugin of that name is on for this Job")));
            continue;
        };
        let Some(tool) = found.resolvers.get(&ask.kind) else {
            out.insert(ask.id.clone(), Err(format!("its plugin.toml names no resolver for `{}`", ask.kind)));
            continue;
        };
        let key = format!("{}\u{0}{tool}\u{0}{}", found.run.join("\u{1}"), ask.arguments);
        if let Some(answer) = kept.kept(&key) {
            out.insert(ask.id.clone(), answer);
            continue;
        }
        calls.entry(key.clone()).or_insert_with(|| (found.run.clone(), tool.clone(), ask.arguments.clone()));
        waiting.push((ask.id.clone(), key));
    }
    let running: Vec<(String, std::thread::JoinHandle<Answer>)> = calls
        .into_iter()
        .map(|(key, (run, tool, arguments))| {
            let call = std::thread::spawn(move || {
                adapters::taught_tracker::call_tool(&run, &[], &tool, &arguments, RESOLVE_WITHIN).and_then(|bytes| read_answer(&bytes))
            });
            (key, call)
        })
        .collect();
    let mut heard = BTreeMap::new();
    for (key, call) in running {
        let answer = call.join().unwrap_or_else(|_| Err(String::from("the call stopped before it answered")));
        kept.keep(key.clone(), answer.clone());
        heard.insert(key, answer);
    }
    for (id, key) in waiting {
        if let Some(answer) = heard.get(&key) {
            out.insert(id, answer.clone());
        }
    }
    out
}
