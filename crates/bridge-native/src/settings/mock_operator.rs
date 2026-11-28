//! The walk's and the tests' Operator settings, by project: what `GET /operator/settings` lists and what
//! `POST /operator/settings` changes. Armada's Operator is named Ops in amber and set in places; Storefront's and
//! Ledger's are left at their defaults. Each value is resolved as Fleet resolves it (`crates/fleet/src/operator/settings.rs`).

use ipc::{OperatorActs, OperatorRole, OperatorRoleWords, OperatorSettings, OperatorSettingsList, OperatorSettingsSet, OperatorStyle, OperatorToolsSet, ProjectOperatorSettings, SetOperatorSettings};

use super::wire::Refused;

/// This Mac's own Operator model and effort, as the mock settings hold them (`models.operator`, `effort.operator`).
const MAC_MODEL: &str = "sonnet";
const MAC_EFFORT: &str = "harness default";
/// The style an Operator runs in where he picked none (`adapters::OPERATOR_STYLE`).
const STYLE: &str = "armada:Operator";
/// What an Operator is called where he named none (`DEFAULT_NAME`).
const NAME: &str = "Operator";

/// Fleet's code for a value that is none of the project's to keep.
const INVALID: &str = "fleet.operator_setting_invalid";

pub struct MockOperator {
    /// Each project and what he set for it.
    pub sets: Vec<(String, String, OperatorSettingsSet)>,
    pub styles: Vec<OperatorStyle>,
    pub roles: Vec<OperatorRoleWords>,
    /// Every change the page sent, oldest first, for a test to read.
    pub calls: Vec<SetOperatorSettings>,
}

fn resolved(set: &OperatorSettingsSet) -> OperatorSettings {
    let role = set.role.unwrap_or_default();
    let said = |value: &Option<String>| value.clone().filter(|word| !word.trim().is_empty());
    OperatorSettings {
        on: set.on.unwrap_or(true),
        model: said(&set.model).unwrap_or_else(|| MAC_MODEL.into()),
        effort: said(&set.effort).unwrap_or_else(|| MAC_EFFORT.into()),
        role,
        words: set.words.clone().unwrap_or_default(),
        prompt: set.prompt.clone().unwrap_or_default(),
        output_style: said(&set.output_style).unwrap_or_else(|| STYLE.into()),
        tools: set.tools.unwrap_or_default().over(role),
        decisions: set.decisions.unwrap_or_default(),
        name: said(&set.name).unwrap_or_else(|| NAME.into()),
        accent: set.accent.clone(),
        acts: set.acts,
    }
}

fn is_hex(accent: &str) -> bool {
    accent.len() == 7 && accent.starts_with('#') && accent[1..].chars().all(|c| c.is_ascii_hexdigit())
}

impl MockOperator {
    pub fn new() -> MockOperator {
        let armada = OperatorSettingsSet {
            model: Some("opus".into()),
            effort: Some("high".into()),
            role: Some(OperatorRole::Dispatcher),
            words: Some("Keep the native Bridge moving and tell me when two Jobs touch the same file.".into()),
            tools: Some(OperatorToolsSet { merge: Some(true), file_issues: Some(false), ..OperatorToolsSet::default() }),
            name: Some("Ops".into()),
            accent: Some("#E0A458".into()),
            acts: Some(OperatorActs::AskBeforeStarting),
            ..OperatorSettingsSet::default()
        };
        let style = |name: &str, description: &str, sample: &str| OperatorStyle { name: name.into(), description: Some(description.into()), sample: Some(sample.into()) };
        MockOperator {
            sets: vec![
                ("armada".into(), "Armada".into(), armada),
                ("storefront".into(), "Storefront".into(), OperatorSettingsSet::default()),
                ("ledger".into(), "Ledger".into(), OperatorSettingsSet::default()),
            ],
            styles: vec![
                style(STYLE, "A picture first, tables over paragraphs. Every decision is also a card.", "Job 12 and Job 14 both change paging.rs. The sketch marks the overlap, and a card asks which lands first."),
                style("armada:Armada", "Plain, concise replies that put what you must do in the Needs you band.", "Job 12 and Job 14 both change paging.rs. Land Job 12 first, then Job 14 rebases onto it."),
            ],
            roles: vec![
                OperatorRoleWords { role: OperatorRole::Partner, words: "Your role is partner. You work beside him in this project: you answer what he asks, and you start Jobs, end them and land pull requests on his word.".into() },
                OperatorRoleWords { role: OperatorRole::Dispatcher, words: "Your role is dispatcher. You turn what arrives in this project and what he tells you into Jobs, and you keep them moving. You land nothing.".into() },
                OperatorRoleWords { role: OperatorRole::Reviewer, words: "Your role is reviewer. You read what waits on him in this project and give him your read and your pick. You start no Job, end none and land nothing.".into() },
            ],
            calls: Vec::new(),
        }
    }

    pub fn list(&self) -> OperatorSettingsList {
        let projects = self.sets.iter().map(|(project, name, set)| ProjectOperatorSettings { project: project.clone(), project_name: name.clone(), settings: resolved(set), set: set.clone(), session_id: None }).collect();
        OperatorSettingsList { projects, styles: self.styles.clone(), roles: self.roles.clone() }
    }

    /// Fleet's answer to a change: checked whole first, nothing kept on a refusal, an empty word the same as unset.
    pub fn set(&mut self, change: SetOperatorSettings) -> Result<OperatorSettingsList, Refused> {
        self.calls.push(change.clone());
        if let Some(accent) = change.set.accent.as_deref().filter(|accent| !accent.is_empty() && !is_hex(accent)) {
            return Err(Refused { key: None, said: format!("the accent {accent} is not a colour written #rrggbb"), code: Some(INVALID.into()) });
        }
        let Some((_, _, kept)) = self.sets.iter_mut().find(|(project, _, _)| *project == change.project) else {
            return Err(Refused { key: None, said: format!("there is no project {}", change.project), code: Some("fleet.no_such_project".into()) });
        };
        let mut tools = kept.tools.unwrap_or_default();
        for name in &change.unset {
            match name.as_str() {
                "on" => kept.on = None,
                "model" => kept.model = None,
                "effort" => kept.effort = None,
                "role" => kept.role = None,
                "words" => kept.words = None,
                "prompt" => kept.prompt = None,
                "output_style" => kept.output_style = None,
                "decisions" => kept.decisions = None,
                "name" => kept.name = None,
                "accent" => kept.accent = None,
                "acts" => kept.acts = None,
                "tools" => tools = OperatorToolsSet::default(),
                "tools.start_jobs" => tools.start_jobs = None,
                "tools.merge" => tools.merge = None,
                "tools.end_jobs" => tools.end_jobs = None,
                "tools.file_issues" => tools.file_issues = None,
                other => return Err(Refused { key: None, said: format!("`{other}` is no setting of an Operator that can be unset"), code: Some(INVALID.into()) }),
            }
        }
        let word = |into: &mut Option<String>, from: &Option<String>| {
            if let Some(word) = from {
                *into = (!word.is_empty()).then(|| word.clone());
            }
        };
        let set = &change.set;
        word(&mut kept.model, &set.model);
        word(&mut kept.effort, &set.effort);
        word(&mut kept.words, &set.words);
        word(&mut kept.prompt, &set.prompt);
        word(&mut kept.output_style, &set.output_style);
        word(&mut kept.name, &set.name);
        word(&mut kept.accent, &set.accent);
        kept.on = set.on.or(kept.on);
        kept.role = set.role.or(kept.role);
        kept.decisions = set.decisions.or(kept.decisions);
        kept.acts = set.acts.or(kept.acts);
        if let Some(changed) = set.tools {
            tools.start_jobs = changed.start_jobs.or(tools.start_jobs);
            tools.merge = changed.merge.or(tools.merge);
            tools.end_jobs = changed.end_jobs.or(tools.end_jobs);
            tools.file_issues = changed.file_issues.or(tools.file_issues);
        }
        kept.tools = (tools != OperatorToolsSet::default()).then_some(tools);
        Ok(self.list())
    }
}
