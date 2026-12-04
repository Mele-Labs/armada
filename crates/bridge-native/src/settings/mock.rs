//! The walk's and the tests' Fleet for Settings. Its settings.json is Classic's mock
//! (`classic-final:packages/surfaces/settings/src/fake-settings.ts`, written out as `mock-settings.json`), so the two apps
//! are compared on the same rows. A save is answered as Fleet answers it (`savedInto`), and refused as
//! `crates/config/src/settings/check.rs` refuses one.

use std::collections::BTreeMap;

use ipc::{Projects, RepositorySummary, ResolvedReviews, ResolvedValue, ResolvedValues, SettingKind, SettingValue, SettingsList, ValueLayer, ValuesSet};

use super::wire::Refused;

/// The files of the repository the walk of the judges a rule runs reads, as Fleet lists a checkout.
pub const MOCK_REPOSITORY_FILES: [&str; 14] = [
    "README.md",
    "db/schema.sql",
    "db/seeds.sql",
    "db/migrations/001_init.sql",
    "db/migrations/002_orders.sql",
    "db/migrations/003_invoices.sql",
    "db/migrations/README.md",
    "crates/store/Cargo.toml",
    "crates/store/src/lib.rs",
    "crates/store/src/orders.rs",
    "docs/api.md",
    "docs/schema-notes.md",
    "docs/runbook.md",
    "docs/billing/invoices.md",
];

pub struct MockFleet {
    pub list: SettingsList,
    pub repositories: Vec<RepositorySummary>,
    pub projects: Projects,
    /// What Kit sets for every project (`values.yml` in Kit's folder).
    pub kit: ValuesSet,
    /// Whether the mock answers: a walk turns it off to show Settings with Fleet gone.
    pub connected: bool,
    /// How many times settings.json was asked to open.
    pub opened: usize,
    /// Every save it took, oldest first, for a test to read.
    pub saves: Vec<BTreeMap<String, Option<SettingValue>>>,
    pub preferences: ipc::Preferences,
    /// Words a save is refused for, as Fleet refuses one outside a set: the walk of a refused save names one.
    pub refuses: Vec<String>,
    /// The mods on this machine, as the walk's scenario lists them (`crate::mock::mods`).
    pub mods: Vec<ipc::ModSummary>,
    /// The checked sheet of each theme mod that is on and valid.
    pub sheets: BTreeMap<String, String>,
    /// What `GET /workflows` answers on All (`settings_workflows`).
    pub workflows: Vec<ipc::WorkflowSummary>,
    /// Each definition's file, by place, as `mock_workflows.rs` answers the Workflows page's acts from them.
    pub definitions: Vec<super::mock_workflows::Held>,
    /// The changes an agent was asked to draft, as `mock_workflows.rs` keeps them until approved or dismissed.
    pub changes: Vec<super::mock_workflows::Kept>,
    /// The drafts of workflows and pieces `PUT` to it, until published or discarded.
    pub drafts: super::mock_workflows::Drafts,
    /// The versions each place's workflows have had, and what each copy began from.
    pub versions: super::mock_workflows::Versions,
    /// What `GET /models` answers: Classic's mock models (`classic-final:apps/desktop/src/renderer/src/mock/kit-models.ts`).
    pub models: ipc::ModelChoices,
    /// The Phone Gateway Settings › Macs reads (`gateway.rs`).
    pub gateway: super::gateway::MockGateway,
    /// What a press would have opened in the browser or put on the clipboard: a walk touches neither of his.
    pub handed: Vec<String>,
    /// The project each Job was started for, by Job id (`HostedFacts.project`): the walk's Native Bridge
    /// foundation was started for Armada.
    pub job_projects: Vec<(&'static str, &'static str)>,
    /// Whether a repository's copy has its workflow lane drawn from its text, as Fleet draws it: the walk of choosing what
    /// to take sets it, where the other walks keep the lanes file's steps.
    pub lanes_from_text: bool,
    /// The claims store each project names, and the calls the page made on them (`mock_store.rs`).
    pub stores: super::mock_store::MockStores,
    /// Each project's first mate contract, as `GET /projects/project/:project/first_mate` answers it.
    pub first_mates: BTreeMap<String, ipc::FirstMateContract>,
    /// Each project's examples under the lines its first mate brings, as `list_brings_examples` answers them.
    pub brings_examples: BTreeMap<String, Vec<ipc::BringsExample>>,
    /// The presses of Settings › Account's Register on GitHub, and what Fleet answers them with.
    pub sign_in_app: super::sign_in_app::MockSignInApp,
    /// The logins signed in on this Mac and the sign-in in flight (`mock_account.rs`).
    pub accounts: super::mock_account::MockAccounts,
    /// The review tools every repository defines, as `GET /review_tools/:repository` lists them.
    pub review_tools: Vec<crate::reviews::model::ReviewTool>,
    /// The same definitions as `GET /review_tools/:repository` resolves them: kind, and where each was read from.
    pub resolved_tools: Vec<ipc::ReviewTool>,
    /// Every judge type, wherever kept: Armada's five, and what Kit and the repository add to them.
    pub judge_types: Vec<ipc::JudgeType>,
    /// The trackers whose token a mod reads from this Mac's keychain, as `list_tracker_tokens` answers them.
    pub trackers: Vec<ipc::TrackerTokenRow>,
    /// Each save and removal of a tracker's token, as `save_tracker_token:<tracker>`, for a test to read. Never the token.
    pub tracker_calls: Vec<String>,
}

/// The trackers Settings lists on the walk of a tracker's token: Shortcut, whose token is kept, and Linear, which has none.
/// Every other scenario lists none.
pub fn tracker_rows() -> Vec<ipc::TrackerTokenRow> {
    if !crate::mock::scenario_is(crate::project_board::SHOP_SCENARIO) {
        return Vec::new();
    }
    mock_trackers()
}

/// Shortcut, whose token this Mac holds, and Linear, which wants one.
pub fn mock_trackers() -> Vec<ipc::TrackerTokenRow> {
    vec![
        ipc::TrackerTokenRow { tracker: "shortcut".into(), how: Some("A Shortcut API token, made under Settings, API Tokens".into()), url: Some("https://app.shortcut.com/settings/account/api-tokens".into()), kept: true },
        ipc::TrackerTokenRow { tracker: "linear".into(), how: Some("A Linear personal API key, made under Settings, Security and access".into()), url: Some("https://linear.app/settings/account/security".into()), kept: false },
    ]
}

/// What Fleet runs on All, as Classic's Workflows page is walked on (`mock/workflows-managed.ts`): Armada's four,
/// armada's own copy of `feature`, sample-web's own `bug`, and Yours `docs_only`.
pub fn settings_workflows() -> Vec<ipc::WorkflowSummary> {
    ipc::decode("workflows", include_bytes!("mock-workflows.json")).unwrap_or_else(|why| panic!("the mock workflows do not decode: {why}"))
}

/// Classic's four mock models, as Fleet's `list_models` would answer them.
pub fn kit_models() -> ipc::ModelChoices {
    let levels = r#"["low","medium","high","xhigh","max"]"#;
    let said = format!(
        r#"{{"models":["opus","fable","sonnet"],"default":"sonnet","session":"opus","harnesses":["claude"],"read":{{"what":"read"}},"offered":[
        {{"name":"opus","display":"Opus 5.5","version":"opus-5-5","description":"For complex work and everyday tasks","efforts":{levels},"on":true}},
        {{"name":"fable","display":"Fable 5.1","version":"fable-5-1","description":"For your toughest challenges","efforts":{levels},"on":true}},
        {{"name":"sonnet","display":"Sonnet 5.5","version":"sonnet-5-5","description":"Most efficient for simpler tasks","efforts":{levels},"on":true}},
        {{"name":"haiku","display":"Haiku 5.5","version":"haiku-5-5","description":"Fastest for quick answers","efforts":{levels},"on":false}}]}}"#
    );
    ipc::decode("ModelChoices", said.as_bytes()).unwrap_or_else(|why| panic!("the mock models do not decode: {why}"))
}

/// The mock settings with Classic's mock Models choices in force, and the model rows Classic's fake settings
/// leave out, written as Fleet serves them (`crates/config/src/settings/models.rs`).
fn with_models(mut list: SettingsList) -> SettingsList {
    let text = |word: &str| SettingValue::Text(word.into());
    let like = |list: &SettingsList, key: &str| list.settings.iter().find(|one| one.key == key).cloned();
    let efforts = SettingKind::Choice { options: ["harness default", "low", "medium", "high", "xhigh", "max"].map(String::from).to_vec() };
    let added = [
        ("models.proposer", "models.review", "Review model", "The model an agent run about a pull request in the Reviews tab runs on.", "opus"),
        ("models.proposer", "models.judge", "Judge model", "The model a step naming none of its own is judged on.", "sonnet"),
        ("models.proposer", "models.retro", "Retro model", "The model a Job's retro is written on, once the Job ends.", "sonnet"),
        ("models.proposer", "models.secondOpinion", "Second opinion model", "The model a judged gaming flag is read a second time on.", "opus"),
        ("effort.judge", "effort.proposer", "Job proposer effort", "How hard the Job proposer thinks reading a request.", "harness default"),
    ];
    for (from, key, title, description, value) in added {
        if like(&list, key).is_some() {
            continue;
        }
        let Some(mut one) = like(&list, from) else { continue };
        (one.key, one.title, one.description, one.value, one.saved) = (key.into(), title.into(), description.into(), text(value), None);
        list.settings.push(one);
    }
    for one in &mut list.settings {
        match one.key.as_str() {
            "models.roster" => one.value = SettingValue::List(["opus", "fable", "sonnet"].map(text).to_vec()),
            "models.proposerChoices" => one.value = SettingValue::List(["opus", "sonnet"].map(text).to_vec()),
            "models.default" => one.value = text("sonnet"),
            "effort.default" => one.value = text("high"),
            _ => {}
        }
        if one.key.starts_with("effort.") {
            one.kind = efforts.clone();
        }
    }
    list
}

/// The review tools every mock repository resolves: Armada's, this project's own and Kit's.
fn resolved_tools() -> Vec<ipc::ReviewTool> {
    let one = |id: &str, name: &str, source: ipc::ReviewToolSource| ipc::ReviewTool { id: id.into(), kind: ipc::ReviewToolKind::Tool, name: name.into(), prompt: format!("Read the change for {}.", name.to_lowercase()), model: None, effort: None, harness: None, source, replaces: None, hides: None };
    vec![
        one("risks", "Risks", ipc::ReviewToolSource::Armada),
        one("bugs", "Possible bugs", ipc::ReviewToolSource::Armada),
        one("adversarial-review", "Adversarial review", ipc::ReviewToolSource::Repository),
        one("simplify", "Simplify", ipc::ReviewToolSource::Kit),
    ]
}

pub fn settings() -> SettingsList {
    ipc::decode("SettingsList", include_bytes!("mock-settings.json")).unwrap_or_else(|why| panic!("the mock settings do not decode: {why}"))
}

impl MockFleet {
    pub fn new() -> MockFleet {
        let mut projects = crate::mock::projects();
        // The first project lands on its own, always merges, and reviews its plans; its pull requests' and walks'
        // reviews fall through, to Kit and to the default. The rest come from Kit and the defaults.
        if let Some(first) = projects.projects.first_mut() {
            first.values = Some(ValuesSet {
                delivery: Some("auto_land".into()),
                auto_merge: Some("always".into()),
                reviews: Some(ipc::ReviewsSet { plans: Some("review_and_approve".into()), ..ipc::ReviewsSet::default() }),
                ..ValuesSet::default()
            });
        }
        // Every project asks each Job how work lands, opens drafts, merges once checks pass, and reviews pull requests.
        let kit = ValuesSet {
            delivery: Some("ask".into()),
            pr_mode: ipc::PrMode::from_wire("draft"),
            auto_merge: Some("checks-pass".into()),
            review_model: Some("opus".into()),
            reviews: Some(ipc::ReviewsSet { pull_requests: Some("review".into()), ..ipc::ReviewsSet::default() }),
            ..ValuesSet::default()
        };
        let tool = |id: &str, name: &str| crate::reviews::model::ReviewTool { id: id.into(), name: name.into(), said: name.to_lowercase(), first: false };
        let mut fleet = MockFleet {
            judge_types: crate::mock::judge_types_kept(),
            review_tools: vec![tool("bugs", "Possible bugs"), tool("risks", "Risks"), tool("user-impact", "User impact")],
            resolved_tools: resolved_tools(),
            kit, list: with_models(settings()), models: kit_models(), workflows: settings_workflows(), definitions: super::mock_workflows::definitions(), changes: Vec::new(), drafts: Default::default(), versions: Default::default(), repositories: crate::mock::repositories(), projects, connected: true, opened: 0, saves: Vec::new(),
            preferences: ipc::Preferences::default(),
            refuses: Vec::new(),
            gateway: super::gateway::MockGateway::new(),
            handed: Vec::new(),
            job_projects: vec![("mock-02", "armada")],
            lanes_from_text: false,
            stores: super::mock_store::MockStores::new(),
            first_mates: BTreeMap::from([("armada".to_string(), first_mate())]),
            brings_examples: BTreeMap::from([("armada".to_string(), brings_examples())]),
            sign_in_app: super::sign_in_app::MockSignInApp::new(),
            accounts: super::mock_account::MockAccounts::new(),
            trackers: tracker_rows(),
            tracker_calls: Vec::new(),
            mods: crate::mock::mods(),
            sheets: crate::mock::mods().iter().filter(|row| row.enabled && row.valid).filter_map(|row| crate::mock::mod_sheet(&row.name).map(|css| (row.name.clone(), css.to_string()))).collect(),
        };
        fleet.seed_versions();
        fleet
    }

    /// The sign-in app has its client id, as Fleet writes it once GitHub sends the browser back.
    pub fn sign_in_app_registered(&mut self) {
        if let Some(one) = self.list.settings.iter_mut().find(|one| one.key == "account.clientId") {
            one.value = SettingValue::Text("Iv1.8a61f9b3a7aba766".into());
        }
    }

    pub fn settings(&self) -> Result<SettingsList, Refused> {
        if !self.connected {
            return Err(Refused::said("Fleet is not connected"));
        }
        Ok(self.list.clone())
    }

    /// Fleet's answer to a save: the whole change checked first, nothing written on a refusal, and a key that
    /// applies at a restart marked as waiting for one.
    pub fn save(&mut self, changes: &BTreeMap<String, Option<SettingValue>>) -> Result<SettingsList, Refused> {
        if !self.connected {
            return Err(Refused::said("Fleet is not connected"));
        }
        for (key, value) in changes {
            let Some(one) = self.list.settings.iter().find(|one| &one.key == key) else {
                return Err(Refused { refusal: None, key: Some(key.clone()), said: format!("settings.json names `{key}`, which is not a setting Armada has"), code: None });
            };
            if let Some(value) = value {
                if let Some(why) = fault(&one.kind, value) {
                    return Err(Refused { refusal: None, key: Some(key.clone()), said: format!("`{key}` {why}"), code: None });
                }
            }
        }
        self.saves.push(changes.clone());
        for one in &mut self.list.settings {
            let Some(change) = changes.get(&one.key) else { continue };
            let wanted = change.clone().unwrap_or_else(|| one.default.clone());
            one.saved = change.clone();
            if one.applies == ipc::SettingApplies::AtRestart {
                one.pending_restart = wanted != one.value;
            } else if one.overridden_by_env.is_none() {
                one.value = wanted;
            }
        }
        Ok(self.list.clone())
    }

    /// A preference saved as Fleet takes it: a switch for the names that are switches, a word or text for the rest.
    pub fn save_put(&mut self, name: &str, put: super::wire::Put) -> Result<ipc::Preferences, Refused> {
        match put {
            super::wire::Put::Text(text) => self.save_preference(name, text),
            super::wire::Put::Switch(on) => self.save_switch(name, on),
        }
    }

    /// A switch, kept as Fleet keeps it. A name that is not a switch is refused by name.
    pub fn save_switch(&mut self, name: &str, on: bool) -> Result<ipc::Preferences, Refused> {
        if !self.connected {
            return Err(Refused::said("Fleet is not connected"));
        }
        let held = &mut self.preferences;
        match name {
            "first_run_answered" => held.first_run_answered = on,
            "listen_end_summary" => held.listen_end_summary = on,
            "listen_needs_you" => held.listen_needs_you = on,
            "listen_progress" => held.listen_progress = on,
            "buttons_words" => held.buttons_words = on,
            other => return Err(Refused::said(format!("there is no preference {other}"))),
        }
        Ok(self.preferences.clone())
    }

    /// A preference that is text, kept as Fleet keeps it: key bindings it would not read are refused whole, and a
    /// word outside its set is refused as `fleet.unacceptable_choice`.
    pub fn save_preference(&mut self, name: &str, text: String) -> Result<ipc::Preferences, Refused> {
        if !self.connected {
            return Err(Refused::said("Fleet is not connected"));
        }
        let unacceptable = |text: &str| Refused { refusal: None, key: None, said: format!("`{text}` is not a choice of `{name}`"), code: Some("fleet.unacceptable_choice".into()) };
        if self.refuses.contains(&text) {
            return Err(unacceptable(&text));
        }
        match name {
            "take_in" => self.preferences.take_in = ipc::TakeIn::from_word(&text).ok_or_else(|| unacceptable(&text))?,
            "answer_with" => self.preferences.answer_with = ipc::AnswerWith::from_word(&text).ok_or_else(|| unacceptable(&text))?,
            "read_results" => self.preferences.read_results = ipc::ReadResults::from_word(&text).ok_or_else(|| unacceptable(&text))?,
            "look_results" => self.preferences.look_results = ipc::LookResults::from_word(&text).ok_or_else(|| unacceptable(&text))?,
            "look_questions" => self.preferences.look_questions = ipc::LookQuestions::from_word(&text).ok_or_else(|| unacceptable(&text))?,
            // Blank takes his choice back: the Mac's own voice.
            "listen_voice" => self.preferences.listen_voice = text.trim().to_string(),
            _ => return self.save_text(name, text),
        }
        Ok(self.preferences.clone())
    }

    fn save_text(&mut self, name: &str, text: String) -> Result<ipc::Preferences, Refused> {
        match name {
            "key_bindings" => {
                // Empty takes the person's changes back, as Fleet does.
                if let Some(problem) = (!text.trim().is_empty()).then(|| ipc::key_bindings::problems(&text)).unwrap_or_default().into_iter().next() {
                    return Err(Refused::said(format!("key_bindings: {problem}")));
                }
                self.preferences.key_bindings = text;
            }
            "theme" => self.preferences.theme = text,
            // Empty takes his choice back; text Fleet would not read is refused whole.
            "layout_choices" => {
                if let Some(problem) = (!text.is_empty()).then(|| ipc::layout::problems(&text)).unwrap_or_default().into_iter().next() {
                    return Err(Refused::said(format!("layout_choices: {problem}")));
                }
                self.preferences.layout_choices = text;
            }
            "time_format" => {
                if let Some(problem) = (!text.is_empty()).then(|| ipc::time_format::problems(&text)).unwrap_or_default().into_iter().next() {
                    return Err(Refused::said(format!("time_format: {problem}")));
                }
                self.preferences.time_format = text;
            }
            "motion" => {
                if let Some(problem) = (!text.is_empty()).then(|| ipc::motion::problems(&text)).unwrap_or_default().into_iter().next() {
                    return Err(Refused::said(format!("motion: {problem}")));
                }
                self.preferences.motion = text;
            }
            other => return Err(Refused::said(format!("there is no preference {other}"))),
        }
        Ok(self.preferences.clone())
    }

    /// A mod's switch, kept per machine as Fleet keeps it, answered with its row. A mod switched off has no sheet to draw.
    pub fn set_mod_enabled(&mut self, name: &str, enabled: bool) -> Result<ipc::ModSummary, Refused> {
        if !self.connected {
            return Err(Refused::said("Fleet is not connected"));
        }
        let row = self.mods.iter_mut().find(|row| row.name == name).ok_or_else(|| Refused::said(format!("There is no mod named {name}.")))?;
        row.enabled = enabled;
        if !enabled {
            self.sheets.remove(name);
        } else if let Some(css) = crate::mock::mod_sheet(name) {
            self.sheets.insert(name.to_string(), css.to_string());
        }
        Ok(row.clone())
    }

    /// Promote, as Fleet answers one where no pull request could open: the Job and its branch, with the commit on it.
    pub fn promote_mod(&mut self, name: &str) -> Result<ipc::ModPromoted, Refused> {
        if !self.connected {
            return Err(Refused::said("Fleet is not connected"));
        }
        let said = format!(r#"{{"name":"{name}","session_id":"01SESSIONPROMOTEAAAAAAAAAA","title":"Add the {name} theme mod","branch":"armada/mod-{name}","commit":"4f2a9c1","pull_request_not_opened":"No remote to push to."}}"#);
        ipc::decode("ModPromoted", said.as_bytes()).map_err(|why| Refused::said(why.to_string()))
    }

    /// What Fleet's check of a mod read: quiet-ci's one rule, batching CI failures except where one blocks a merge.
    pub fn validate_mod(&self, name: &str) -> Result<ipc::ModChecked, Refused> {
        let row = self.mods.iter().find(|row| row.name == name).ok_or_else(|| Refused::said(format!("There is no mod named {name}.")))?;
        let fleet = match row.kind {
            Some(ipc::ModKind::Fleet) => r#","fleet":{"rule":[{"notice":"pr_checks_failed","does":"batch","where":"everywhere","when":[{"if":"blocks_merge","does":"tell"}]}]}"#,
            Some(ipc::ModKind::Layout) => r#","layout":"{\"version\":1,\"rail\":{\"hidden\":[\"guides\"]}}""#,
            Some(ipc::ModKind::Words) => r#","words":{"name":"Jira key","pattern":"[A-Z][A-Z0-9]+-\\d+","example":"STORE-1234","address":[{"repository":"armada","template":"https://acme.atlassian.net/browse/{match}","found":"settings"},{"repository":"*","template":"https://jira.example.com/browse/{match}","found":"pull_request #2140"}]}"#,
            _ => "",
        };
        let said = format!(r#"{{"name":"{name}","valid":true,"problems":[]{fleet}}}"#);
        ipc::decode("ModChecked", said.as_bytes()).map_err(|why| Refused::said(why.to_string()))
    }

    /// A workflow's lanes at a level, as `get_workflow_lanes` answers: the default's and each repository's. The
    /// default's marks what armada changes; armada's own level is where Platform and Mobile tie on Mark ready.
    pub fn workflow_lanes(&self, workflow: &str, scope: &str) -> Result<ipc::JobLanesView, Refused> {
        if !self.connected {
            return Err(Refused::said("Fleet is not connected"));
        }
        let served = self.repositories.iter().filter_map(|one| one.manifest.as_ref()).any(|manifest| manifest.id.as_str() == scope);
        if scope != "default" && !served {
            return Err(Refused {
                refusal: None,
                key: None,
                said: format!("`{scope}` is not a level of this repository's lanes: the default's, a Workspace that holds it, or a repository read with it"),
                code: Some("fleet.no_such_lanes_level".into()),
            });
        }
        let mut lanes: ipc::JobLanesView = ipc::decode("JobLanesView", include_bytes!("mock-lanes.json")).map_err(|why| Refused::said(why.to_string()))?;
        lanes.workflow = workflow.to_string();
        // The workflow's lane is headed with the workflow asked for, as Fleet heads it.
        if let Some(head) = lanes.lanes.first_mut() {
            let words = workflow.replace('_', " ");
            head.title = words[..1].to_uppercase() + &words[1..];
        }
        if self.lanes_from_text {
            if let Some(text) = self.repository_text(workflow, scope) {
                lanes = crate::lanes_editor::with_steps_of(lanes, &text);
            }
        }
        // A rule a publish wrote is kept now: its chip is drawn as the others are.
        if !self.drafts.published_rules().is_empty() {
            let lifecycles = self.lifecycles(scope).map(|read| read.lifecycles.into_iter().map(|one| one.lifecycle).collect()).unwrap_or_default();
            lanes = crate::lanes_editor::with_rules_kept(lanes, self.drafts.published_rules(), lifecycles);
        }
        // A lane a publish wrote is kept now: it is drawn under the others.
        if !self.drafts.published_lifecycles().is_empty() {
            lanes = crate::lanes_editor::with_lifecycles_kept(lanes, self.drafts.published_lifecycles());
        }
        let ready = lanes.rules.iter_mut().find(|edge| edge.rule == "ready");
        match (scope, ready) {
            ("default", Some(ready)) => ready.differs = vec!["Platform".into(), "armada".into()],
            ("armada", Some(ready)) => {
                ready.differs = vec!["armada".into()];
                ready.clash = Some("Platform and Mobile differ".into());
            }
            _ => {}
        }
        if scope == "default" {
            if let Some(open) = lanes.lanes.iter_mut().flat_map(|lane| lane.nodes.iter_mut()).find(|node| node.id == "pull_request/open") {
                open.differs = vec!["sample-web".into()];
            }
        }
        Ok(lanes)
    }

    /// `GET /lifecycles/lanes`: the mock lanes with the workflow's lane taken out, and the rules that run between its steps.
    /// A project's level is a Workspace's, which the mock does not keep: it reads the default's.
    pub fn lifecycle_lanes(&self, scope: &str) -> Result<ipc::JobLanesView, Refused> {
        let level = if scope.starts_with("workspace:") { "default" } else { scope };
        let mut lanes = self.workflow_lanes("feature", level)?;
        let steps: Vec<String> = lanes.lanes.iter().filter(|lane| lane.kind == ipc::LaneKind::Workflow).flat_map(|lane| lane.nodes.iter().map(|node| node.id.clone())).collect();
        lanes.lanes.retain(|lane| lane.kind != ipc::LaneKind::Workflow);
        lanes.rules.retain(|edge| !steps.contains(&edge.from) && !steps.contains(&edge.to));
        lanes.workflow.clear();
        Ok(lanes)
    }

    /// `GET /lifecycles`: the Ticket and Pull request the mock lanes draw, as Armada carries them.
    pub fn lifecycles(&self, manifest: &str) -> Result<ipc::RepositoryLifecycles, Refused> {
        if !self.connected {
            return Err(Refused::said("Fleet is not connected"));
        }
        let state = |id: &str, label: &str, read: ipc::StateReadFrom| ipc::LifecycleStateDefinition { id: id.into(), label: label.into(), read };
        let tracker = |label: &str| ipc::StateReadFrom::Tracker { words: vec![label.into()] };
        let forge = |fact: &str| ipc::StateReadFrom::Forge { fact: fact.into() };
        let moves = |pairs: &[(&str, &str)]| pairs.iter().map(|(from, to)| ipc::LifecycleTransition { from: (*from).into(), to: (*to).into() }).collect();
        let carried = || ipc::PieceKept { rank: ipc::PieceRank { reach: "everywhere".into(), source: "armada".into(), home: false }, path: None, overridden_by: None, hides: None };
        let ticket = ipc::LifecycleDefinition {
            id: "ticket".into(),
            name: "Ticket".into(),
            scope: ipc::PieceScope::Everywhere,
            states: vec![state("todo", "Todo", tracker("Todo")), state("in_progress", "In Progress", tracker("In Progress")), state("in_review", "In Review", tracker("In Review")), state("done", "Done", tracker("Done"))],
            transitions: moves(&[("todo", "in_progress"), ("in_progress", "in_review"), ("in_review", "done")]),
            ends: vec!["done".into()],
        };
        let pull_request = ipc::LifecycleDefinition {
            id: "pull_request".into(),
            name: "Pull request".into(),
            scope: ipc::PieceScope::Everywhere,
            states: vec![state("draft", "Draft", forge("draft")), state("open", "Open", forge("ready")), state("merged", "Merged", forge("merged"))],
            transitions: moves(&[("draft", "open"), ("open", "merged")]),
            ends: vec!["merged".into()],
        };
        let mut lifecycles = vec![ipc::AppliedLifecycle { lifecycle: ticket, kept: carried() }, ipc::AppliedLifecycle { lifecycle: pull_request, kept: carried() }];
        let carried_ids: Vec<String> = lifecycles.iter().map(|one| one.lifecycle.id.clone()).collect();
        for written in self.drafts.published_lifecycles().iter().filter(|written| !carried_ids.contains(&written.id)) {
            let kept = ipc::PieceKept { rank: ipc::PieceRank { reach: "everywhere".into(), source: "kit".into(), home: false }, path: Some(format!("~/.armada/kit/lifecycles/{}.yml", written.id)), overridden_by: None, hides: None };
            lifecycles.push(ipc::AppliedLifecycle { lifecycle: written.clone(), kept });
        }
        // A lane a draft holds is listed with those that run, as Fleet lists what a repository has under it.
        let running: Vec<String> = lifecycles.iter().map(|one| one.lifecycle.id.clone()).collect();
        for drafted in self.drafted_lifecycles(manifest).into_iter().filter(|drafted| !running.contains(&drafted.id)) {
            let kept = ipc::PieceKept { rank: ipc::PieceRank { reach: "repository".into(), source: "repository".into(), home: false }, path: None, overridden_by: None, hides: None };
            lifecycles.push(ipc::AppliedLifecycle { lifecycle: drafted, kept });
        }
        Ok(ipc::RepositoryLifecycles { manifest_id: ipc::ManifestId::carried(manifest), lifecycles, left_out: Vec::new() })
    }

    /// `GET /lifecycles/rules`: the rules the mock lanes draw a chip for, then any a draft published since. A rule
    /// published again replaces the one of its id.
    pub fn lifecycle_rules(&self, manifest: &str) -> Result<ipc::RepositoryLifecycleRules, Refused> {
        if !self.connected {
            return Err(Refused::said("Fleet is not connected"));
        }
        let mut read: ipc::RepositoryLifecycleRules = ipc::decode("RepositoryLifecycleRules", include_bytes!("mock-rules.json")).map_err(|why| Refused::said(why.to_string()))?;
        read.manifest_id = ipc::ManifestId::carried(manifest);
        for rule in self.drafts.published_rules() {
            let kept = ipc::PieceKept { rank: ipc::PieceRank { reach: "everywhere".into(), source: "kit".into(), home: false }, path: Some(format!("~/.armada/kit/rules/{}.yml", rule.id)), overridden_by: None, hides: None };
            read.rules.retain(|one| one.rule.id != rule.id);
            read.rules.push(ipc::AppliedRule { rule: rule.clone(), kept });
        }
        Ok(read)
    }

    /// `GET /autonomy`: Armada's own default for each kind of act, and no layer over it.
    pub fn autonomy_defaults(&self, manifest: &str) -> Result<ipc::RepositoryAutonomy, Refused> {
        if !self.connected {
            return Err(Refused::said("Fleet is not connected"));
        }
        let armada = [("tracker_write", "asks"), ("forge_write", "asks"), ("draft", "asks"), ("start_job", "asks"), ("start_watch", "acts"), ("tell_agent", "acts"), ("run_command", "acts"), ("run_agent", "acts"), ("run_review_tools", "acts"), ("run_judges", "acts")]
            .into_iter()
            .map(|(kind, autonomy)| ipc::ActKindDefault { kind: kind.into(), autonomy: autonomy.into() })
            .collect();
        Ok(ipc::RepositoryAutonomy { manifest_id: ipc::ManifestId::carried(manifest), armada, layers: Vec::new(), left_out: Vec::new() })
    }

    /// `GET /watches/recipes`: the recipes a watch may start from.
    pub fn watch_recipes(&self) -> Result<ipc::WatchRecipeList, Refused> {
        if !self.connected {
            return Err(Refused::said("Fleet is not connected"));
        }
        let recipe = |name: &str| format!(r#"{{"name":"{name}","values":[],"command":["true"],"source":"machine","every_seconds":60}}"#);
        let said = format!(r#"{{"recipes":[{},{}]}}"#, recipe("deploy"), recipe("release"));
        ipc::decode("WatchRecipeList", said.as_bytes()).map_err(|why| Refused::said(why.to_string()))
    }

    /// A tracker mod's try, passed against the first repository, as Fleet answers one.
    pub fn try_tracker_mod(&mut self, name: &str) -> Result<ipc::TrackerTry, Refused> {
        if !self.connected {
            return Err(Refused::said("Fleet is not connected"));
        }
        let said = br#"{"at":"2026-11-12T10:00:00Z","manifest_id":"armada","passed":true,"listed":12,"read":"ACME-7"}"#;
        let tried: ipc::TrackerTry = ipc::decode("TrackerTry", said).map_err(|why| Refused::said(why.to_string()))?;
        let row = self.mods.iter_mut().find(|row| row.name == name).ok_or_else(|| Refused::said(format!("There is no mod named {name}.")))?;
        row.tried = Some(tried.clone());
        row.stale = false;
        Ok(tried)
    }

    pub fn tracker_tokens(&self) -> Result<ipc::TrackerTokens, Refused> {
        if !self.connected {
            return Err(Refused::said("Fleet is not connected"));
        }
        Ok(ipc::TrackerTokens { trackers: self.trackers.clone() })
    }

    /// The token is kept, as Fleet keeps it in the keychain: the row says so from then on.
    pub fn save_tracker_token(&mut self, tracker: &str) -> Result<ipc::TrackerTokenSaved, Refused> {
        if !self.connected {
            return Err(Refused::said("Fleet is not connected"));
        }
        let row = self.trackers.iter_mut().find(|row| row.tracker == tracker).ok_or_else(|| Refused::said(format!("No tracker mod reads a token for {tracker}")))?;
        row.kept = true;
        self.tracker_calls.push(format!("save_tracker_token:{tracker}"));
        Ok(ipc::TrackerTokenSaved { tracker: tracker.to_string(), tried: None })
    }

    /// The token leaves the keychain, and the list is answered again.
    pub fn remove_tracker_token(&mut self, tracker: &str) -> Result<ipc::TrackerTokens, Refused> {
        if !self.connected {
            return Err(Refused::said("Fleet is not connected"));
        }
        let row = self.trackers.iter_mut().find(|row| row.tracker == tracker).ok_or_else(|| Refused::said(format!("No tracker mod reads a token for {tracker}")))?;
        row.kept = false;
        self.tracker_calls.push(format!("remove_tracker_token:{tracker}"));
        self.tracker_tokens()
    }

    /// Create mod's empty Mod Job, started.
    pub fn start_mod_session(&self) -> Result<ipc::ModSessionStarted, Refused> {
        if !self.connected {
            return Err(Refused::said("Fleet is not connected"));
        }
        ipc::decode("ModSessionStarted", br#"{"session_id":"01SESSIONMODJOBAAAAAAAAAAA","title":"Mod Job"}"#).map_err(|why| Refused::said(why.to_string()))
    }

    /// What a project's values come to: its own over Kit's, Kit's over the defaults, a kind of review at a time.
    pub fn values(&self, project: &str) -> Result<ResolvedValues, Refused> {
        let own = self.projects.projects.iter().find(|one| one.id == project).ok_or_else(|| Refused::said(format!("there is no project {project}")))?.values.clone().unwrap_or_default();
        Ok(self.resolved(Some(&own), Some(project)))
    }

    /// What every project uses: Kit's over the defaults.
    pub fn every_values(&self) -> Result<ResolvedValues, Refused> {
        if !self.connected {
            return Err(Refused::said("Fleet is not connected"));
        }
        Ok(self.resolved(None, None))
    }

    fn resolved(&self, own: Option<&ValuesSet>, project: Option<&str>) -> ResolvedValues {
        let kit = &self.kit;
        let word = |own: Option<String>, kit: Option<String>, default: Option<&str>| match (own, kit) {
            // What the project overrides: Kit's word, else nothing below sets it.
            (Some(value), kit) => ResolvedValue {
                value: Some(value),
                from: ValueLayer::Project,
                inherited_from: Some(if kit.is_some() { ValueLayer::Kit } else { ValueLayer::Default }),
                inherited: kit,
                ..ResolvedValue::default()
            },
            (None, Some(value)) => ResolvedValue { value: Some(value), from: ValueLayer::Kit, ..ResolvedValue::default() },
            (None, None) => ResolvedValue { value: default.map(String::from), from: ValueLayer::Default, ..ResolvedValue::default() },
        };
        let own_look = own.and_then(|own| own.look.clone()).unwrap_or_default();
        let kit_look = kit.look.clone().unwrap_or_default();
        let own_reviews = own.and_then(|own| own.reviews.clone()).unwrap_or_default();
        let kit_reviews = kit.reviews.clone().unwrap_or_default();
        let kind = |own: Option<String>, kit: Option<String>| word(own, kit, Some("off"));
        let (plans, pull_requests, walks) = (kind(own_reviews.plans, kit_reviews.plans), kind(own_reviews.pull_requests, kit_reviews.pull_requests), kind(own_reviews.walks, kit_reviews.walks));
        let nearest = [plans.from, pull_requests.from, walks.from].into_iter().max_by_key(|from| *from as u8).unwrap_or_default();
        let reviews = ResolvedReviews {
            plans: plans.value.clone().unwrap_or_default(),
            pull_requests: pull_requests.value.clone().unwrap_or_default(),
            walks: walks.value.clone().unwrap_or_default(),
            from: nearest,
            plans_from: Some(plans.from),
            pull_requests_from: Some(pull_requests.from),
            walks_from: Some(walks.from),
            plans_inherited: plans.inherited.clone(),
            plans_inherited_from: plans.inherited_from,
            pull_requests_inherited: pull_requests.inherited.clone(),
            pull_requests_inherited_from: pull_requests.inherited_from,
            walks_inherited: walks.inherited.clone(),
            walks_inherited_from: walks.inherited_from,
        };
        let pick = |field: fn(&ValuesSet) -> Option<String>| (own.and_then(field), field(kit));
        let (own_mode, kit_mode) = pick(|set| set.pr_mode.map(|mode| mode.as_wire().to_string()));
        let (own_merge, kit_merge) = pick(|set| set.auto_merge.clone());
        let (own_model, kit_model) = pick(|set| set.review_model.clone());
        let (own_starts, kit_starts) = pick(|set| set.agent_starts.clone());
        let (own_delivery, kit_delivery) = pick(|set| set.delivery.clone());
        let tracker = own.and_then(|own| own.tracker.clone());
        // Off wins: the machine's list, then the repositories', then the project's, as Fleet adds them up where no
        // repository is asked about. The repositories' hold where every one the project keeps switched it off.
        let workflows = match (own, project) {
            (Some(own), Some(project)) => {
                let off = super::workflows::off_of(self.list.settings.iter().find(|one| one.key == super::workflows::OFF).map(|one| &one.value));
                let kept: Vec<&str> = self.projects.projects.iter().filter(|one| one.id == project).flat_map(|one| one.members.iter().map(|member| member.manifest_id.as_str())).collect();
                let ids: std::collections::BTreeSet<&str> = self.workflows.iter().map(|one| one.id.as_str()).collect();
                ids.into_iter()
                    .map(|id| {
                        let in_every = !kept.is_empty() && kept.iter().all(|manifest| off.repositories.get(*manifest).is_some_and(|ids| ids.iter().any(|one| one == id)));
                        let from = if off.machine.iter().any(|one| one == id) {
                            ValueLayer::Machine
                        } else if in_every {
                            ValueLayer::Repository
                        } else if own.workflows_off.iter().any(|one| one == id) {
                            ValueLayer::Project
                        } else {
                            ValueLayer::Default
                        };
                        ipc::ResolvedWorkflow { id: id.to_string(), on: from == ValueLayer::Default, from }
                    })
                    .collect()
            }
            _ => Vec::new(),
        };
        ResolvedValues {
            pr_mode: word(own_mode, kit_mode, Some("ready")),
            auto_merge: word(own_merge, kit_merge, Some("never")),
            review_model: word(own_model, kit_model, None),
            layout: word(own_look.layout, kit_look.layout, None),
            theme: word(own_look.theme, kit_look.theme, Some("dark")),
            density: word(own_look.density, kit_look.density, Some("default")),
            tracker: Some(ipc::ResolvedTracker { from: if tracker.is_some() { ValueLayer::Project } else { ValueLayer::Default }, value: tracker }),
            reviews: Some(reviews),
            agent_starts: Some(word(own_starts, kit_starts, Some("at_once"))),
            jobs_at_once: None,
            // The first project's word is the one Fleet learned from his first answer, until he changes it.
            delivery: Some(ResolvedValue { learned: own_delivery.as_deref() == Some("auto_land"), ..word(own_delivery, kit_delivery, None) }),
            autonomy: Vec::new(),
            workflows,
        }
    }

    /// `GET /judge_types/:repository?project=`: what the project sees, as Fleet resolves it.
    pub fn judge_types(&self, project: Option<&str>) -> Result<Vec<ipc::JudgeType>, Refused> {
        if !self.connected {
            return Err(Refused::said("Fleet is not connected"));
        }
        Ok(crate::mock::judge_types_seen(&self.judge_types, project))
    }

    /// `GET /manifest/files` on the mock repository: its files, and the folders they stand in, whose paths hold the letters of
    /// `query` in order.
    pub fn files_found(&self, query: &str) -> Result<ipc::FilesFound, Refused> {
        if !self.connected {
            return Err(Refused::said("Fleet is not connected"));
        }
        let typed = query.trim().to_lowercase();
        let has = |path: &&str| typed.is_empty() || crate::new_project::fuzzy(&typed, &path.to_lowercase()).is_some();
        let paths: Vec<String> = MOCK_REPOSITORY_FILES.iter().filter(|path| has(path)).map(|path| path.to_string()).collect();
        let mut folders: Vec<String> = Vec::new();
        for path in MOCK_REPOSITORY_FILES {
            let mut at = 0;
            while let Some(next) = path[at..].find('/') {
                at += next;
                let folder = path[..at].to_string();
                if !folders.contains(&folder) {
                    folders.push(folder);
                }
                at += 1;
            }
        }
        folders.retain(|folder| typed.is_empty() || crate::new_project::fuzzy(&typed, &folder.to_lowercase()).is_some());
        Ok(ipc::FilesFound { paths, folders })
    }

    /// `POST /judge_types/:repository`: a copy kept in Kit, for all projects or one, or in the repository. A name already
    /// kept in that place is refused unless the save says to replace it.
    pub fn save_judge_type(&mut self, save: ipc::SaveJudgeType) -> Result<(), Refused> {
        if !self.connected {
            return Err(Refused::said("Fleet is not connected"));
        }
        let id = save.name.trim().to_lowercase().split_whitespace().collect::<Vec<_>>().join("-");
        if id.is_empty() {
            return Err(Refused::said("A judge needs a name"));
        }
        let (source, project) = match save.scope {
            ipc::ReviewToolScope::Kit => (ipc::ReviewToolSource::Kit, save.project.clone()),
            ipc::ReviewToolScope::Repository => (ipc::ReviewToolSource::Repository, None),
        };
        let replaces = self.judge_types.iter().find(|one| one.id == id && one.source == ipc::ReviewToolSource::Armada).map(|_| ipc::ReviewToolSource::Armada);
        let held = self.judge_types.iter().position(|one| one.id == id && one.source == source && one.project == project);
        match held {
            Some(_) if !save.overwrite => return Err(Refused { refusal: None, key: None, said: format!("{} is already kept there", save.name.trim()), code: Some("fleet.judge_type_exists".into()) }),
            Some(at) => {
                self.judge_types[at].name = save.name.trim().to_string();
                self.judge_types[at].prompt = save.prompt;
            }
            None => self.judge_types.push(ipc::JudgeType { id, name: save.name.trim().to_string(), prompt: save.prompt, source, project, replaces, hides: None }),
        }
        Ok(())
    }

    /// `POST /judge_types/:repository/delete`: Kit's copy goes, and what it replaced shows again.
    pub fn delete_judge_type(&mut self, delete: ipc::DeleteJudgeType) -> Result<(), Refused> {
        if !self.connected {
            return Err(Refused::said("Fleet is not connected"));
        }
        let source = match delete.scope {
            ipc::ReviewToolScope::Kit => ipc::ReviewToolSource::Kit,
            ipc::ReviewToolScope::Repository => ipc::ReviewToolSource::Repository,
        };
        let project = if source == ipc::ReviewToolSource::Kit { delete.project } else { None };
        let at = self.judge_types.iter().position(|one| one.id == delete.id && one.source == source && one.project == project).ok_or_else(|| Refused::said(format!("There is no {} to delete", delete.id)))?;
        self.judge_types.remove(at);
        Ok(())
    }

    /// `GET /review_tools/:repository` as Fleet resolves it, the same for every repository.
    pub fn review_tools_resolved(&self) -> Result<ipc::ReviewTools, Refused> {
        if !self.connected {
            return Err(Refused::said("Fleet is not connected"));
        }
        Ok(ipc::ReviewTools { tools: self.resolved_tools.clone(), left_out: Vec::new() })
    }

    /// `POST /review_tools/:repository`: the tool written where `scope` says, refused as Fleet refuses a blank one or an id
    /// already there without `overwrite`. A tool of Armada's written in Kit is Kit's from then on, and replaces Armada's.
    pub fn save_review_tool(&mut self, save: ipc::SaveReviewTool) -> Result<ipc::ReviewTools, Refused> {
        if !self.connected {
            return Err(Refused::said("Fleet is not connected"));
        }
        if save.name.trim().is_empty() || save.prompt.trim().is_empty() {
            return Err(Refused { code: Some("fleet.review_tool_blank".into()), ..Refused::said("A check needs a name and a prompt") });
        }
        let id = save.name.trim().to_lowercase().split_whitespace().collect::<Vec<_>>().join("-");
        let source = match save.scope {
            ipc::ReviewToolScope::Kit => ipc::ReviewToolSource::Kit,
            ipc::ReviewToolScope::Repository => ipc::ReviewToolSource::Repository,
        };
        let model = save.model.filter(|model| !model.trim().is_empty());
        let effort = save.effort.filter(|effort| !effort.trim().is_empty());
        let harness = save.harness.filter(|harness| !harness.trim().is_empty());
        match self.resolved_tools.iter_mut().find(|one| one.id == id) {
            Some(held) if held.source == source && !save.overwrite => return Err(Refused { code: Some("fleet.review_tool_exists".into()), ..Refused::said(format!("There is a check named {} already", save.name.trim())) }),
            Some(held) => {
                if held.source != source {
                    held.replaces = Some(held.source);
                    held.source = source;
                }
                held.prompt = save.prompt;
                held.model = model;
                held.effort = effort;
                held.harness = harness;
            }
            None => self.resolved_tools.push(ipc::ReviewTool { id, kind: save.kind, name: save.name.trim().to_string(), prompt: save.prompt, model, effort, harness, source, replaces: None, hides: None }),
        }
        Ok(ipc::ReviewTools { tools: self.resolved_tools.clone(), left_out: Vec::new() })
    }

    /// For the walk of the review checks: work-api's rule as the design drew it. Possible bugs on PR opened and push,
    /// blocking, on all files; SQL safety on push, blocking, on src/db/**; API breaking changes on Job ready, advisory, on
    /// api/**, Ask me; Risks off. A cap of $4.00 per pull request.
    pub fn review_checks_project(&mut self) {
        let member = ipc::ProjectMember { manifest_id: ipc::ManifestId::carried("sample-api"), folder: None };
        self.projects.projects.push(ipc::Project { id: "work-api".into(), name: "work-api".into(), members: vec![member], ..ipc::Project::default() });
        let tool = |id: &str, name: &str, model: &str, source: ipc::ReviewToolSource| ipc::ReviewTool { id: id.into(), kind: ipc::ReviewToolKind::Tool, name: name.into(), prompt: format!("Read the change for {}.", name.to_lowercase()), model: Some(model.into()), effort: None, harness: None, source, replaces: None, hides: None };
        self.resolved_tools = vec![
            ipc::ReviewTool { effort: Some("high".into()), ..tool("bugs", "Possible bugs", "opus", ipc::ReviewToolSource::Armada) },
            tool("sql-safety", "SQL safety", "sonnet", ipc::ReviewToolSource::Repository),
            tool("api-breaking-changes", "API breaking changes", "opus", ipc::ReviewToolSource::Armada),
            tool("risks", "Risks", "opus", ipc::ReviewToolSource::Armada),
        ];
        let pick = |id: &str, on: &[ipc::ReviewTrigger], blocking: bool, paths: &[&str]| ipc::RuleReviewTool {
            id: id.into(),
            only: ipc::RuleNarrowing { paths: paths.iter().map(|one| one.to_string()).collect(), ..ipc::RuleNarrowing::default() },
            on: on.to_vec(),
            blocking,
            off: false,
            ask: false,
        };
        use ipc::ReviewTrigger::{Opened, Push, Ready};
        let act = ipc::RuleAct::RunReviewTools {
            tools: vec![pick("bugs", &[Opened, Push], true, &[]), pick("sql-safety", &[Push], true, &["src/db/**"]), ipc::RuleReviewTool { ask: true, ..pick("api-breaking-changes", &[Ready], false, &["api/**"]) }],
            cap_cents: Some(400),
        };
        let rule = ipc::LifecycleRule {
            id: "review_my_prs".into(),
            name: "Review my PRs".into(),
            scope: ipc::PieceScope::Within { id: "work-api".into() },
            when: ipc::RuleWhen::Job { event: "pull_request_opened".into() },
            conditions: Vec::new(),
            does: vec![ipc::RuleDoing { what: act, kind: "run_review_tools".into(), autonomy: "acts".into() }],
            autonomy: None,
            on_failure: ipc::RuleOnFailure { retries: 1, then: "tell_agent".into() },
        };
        self.drafts.keep_rule(rule);
    }

    /// `POST /lifecycles/pieces/save`: a rule is kept as a published rule, so the next read of the rules has it.
    pub fn save_lifecycle_piece(&mut self, save: ipc::SaveLifecyclePiece) -> Result<ipc::LifecyclePieceSaved, Refused> {
        if !self.connected {
            return Err(Refused::said("Fleet is not connected"));
        }
        let ipc::LifecyclePiece::Rule { rule } = save.piece else { return Err(Refused::said("The mock keeps rules only")) };
        let (id, scope) = (rule.id.clone(), rule.scope.clone());
        let replaced = self.drafts.keep_rule(rule);
        Ok(ipc::LifecyclePieceSaved { kind: ipc::LifecyclePieceKind::Rule, file: format!("~/.armada/kit/rules/{id}.yml"), id, scope, replaced })
    }

    /// `GET /review_tools/:repository`, the same for every repository.
    pub fn review_tools(&self) -> Result<Vec<crate::reviews::model::ReviewTool>, Refused> {
        if !self.connected {
            return Err(Refused::said("Fleet is not connected"));
        }
        Ok(self.review_tools.clone())
    }

    /// Kit's values kept whole, as Fleet does. Kit names no tracker.
    pub fn save_kit_values(&mut self, values: ValuesSet) -> Result<ipc::KitValuesSaved, Refused> {
        if values.tracker.is_some() {
            return Err(Refused::said("Kit's values name no tracker: a tracker is a project's"));
        }
        self.kit = values.clone();
        Ok(ipc::KitValuesSaved { file: "~/.armada/kit/values.yml".into(), values })
    }

    /// The edit: the project's values replaced whole, as Fleet does.
    pub fn set_values(&mut self, project: &str, values: ValuesSet) -> Result<Projects, Refused> {
        let one = self.projects.projects.iter_mut().find(|one| one.id == project).ok_or_else(|| Refused::said(format!("there is no project {project}")))?;
        for word in [&values.reviews.as_ref().and_then(|set| set.plans.clone()), &values.reviews.as_ref().and_then(|set| set.pull_requests.clone())].into_iter().flatten() {
            if !["off", "review", "review_and_approve"].contains(&word.as_str()) {
                return Err(Refused::said(format!("reviews takes off, review or review_and_approve, not {word}")));
            }
        }
        one.values = Some(values);
        Ok(self.projects.clone())
    }

    /// The edit with `shared_with_macs` alone. A project whose file was not read cannot be written.
    /// `delete_project`: the project goes. A copy of another Mac's goes too, as Fleet sends the act to the Mac that keeps it.
    pub fn delete_project(&mut self, project: &str) -> Result<Projects, Refused> {
        let at = self.projects.projects.iter().position(|one| one.id == project).ok_or_else(|| Refused::said(format!("there is no project {project}")))?;
        self.projects.projects.remove(at);
        Ok(self.projects.clone())
    }

    /// For the walk of deleting a project: Storefront holds four tasks, and Pricing is a copy another Mac keeps.
    /// For the walk of the review tools a rule runs: the project work-api, and its rule Review my PRs running Risks, Adversarial
    /// review, which only a change to the billing feature takes, and Simplify. Possible bugs is off.
    pub fn review_rule_project(&mut self) {
        let member = ipc::ProjectMember { manifest_id: ipc::ManifestId::carried("sample-api"), folder: None };
        self.projects.projects.push(ipc::Project { id: "work-api".into(), name: "work-api".into(), members: vec![member], ..ipc::Project::default() });
        let pick = |id: &str, features: &[&str]| ipc::RuleReviewTool { id: id.into(), only: ipc::RuleNarrowing { features: features.iter().map(|one| one.to_string()).collect(), ..ipc::RuleNarrowing::default() }, on: ipc::ReviewTrigger::when_unsaid(), blocking: false, off: false, ask: false };
        let act = ipc::RuleAct::RunReviewTools { tools: vec![pick("risks", &[]), pick("adversarial-review", &["billing"]), pick("simplify", &[])], cap_cents: None };
        let rule = ipc::LifecycleRule {
            id: "review_my_prs".into(),
            name: "Review my PRs".into(),
            scope: ipc::PieceScope::Within { id: "work-api".into() },
            when: ipc::RuleWhen::Job { event: "pull_request_opened".into() },
            conditions: Vec::new(),
            does: vec![ipc::RuleDoing { what: act, kind: "run_review_tools".into(), autonomy: "acts".into() }],
            autonomy: None,
            on_failure: ipc::RuleOnFailure { retries: 1, then: "tell_agent".into() },
        };
        self.drafts.keep_rule(rule);
        // The tools in the order the sketch lists them.
        self.resolved_tools.sort_by_key(|tool| ["risks", "adversarial-review", "simplify", "bugs"].iter().position(|id| *id == tool.id).unwrap_or(usize::MAX));
    }

    /// For the walk of the judges a rule runs: the project work-api, three judge types, and the rule that has System design read a
    /// pull request only when it changes the migrations, README apart.
    pub fn judge_rules_project(&mut self) {
        let member = ipc::ProjectMember { manifest_id: ipc::ManifestId::carried("sample-api"), folder: None };
        self.projects.projects.push(ipc::Project { id: "work-api".into(), name: "work-api".into(), members: vec![member], ..ipc::Project::default() });
        self.judge_types.retain(|one| ["adversarial", "system-design", "api-review"].contains(&one.id.as_str()));
        let mut rule = super::judge_rule::made_rule("system-design", "System design", "work-api");
        rule.conditions.push(ipc::RuleCondition::ChangesFiles { files: vec!["db/migrations/".into(), "!db/migrations/README.md".into()] });
        self.drafts.keep_rule(rule);
    }

    pub fn deletable_projects(&mut self) {
        let task = |n: usize| ipc::ProjectRow::Task {
            id: format!("task-{n}"),
            manifest_id: ipc::ManifestId::carried("armada"),
            title: format!("Task {n}"),
            notes: String::new(),
            state: ipc::ProjectTaskState::Open,
            held_by: None,
            parent: None,
            issues: Vec::new(),
            pulls: Vec::new(),
        };
        if let Some(one) = self.projects.projects.iter_mut().find(|one| one.id == "storefront") {
            one.rows = (1..=4).map(task).collect();
        }
        self.projects.projects.push(ipc::Project { id: "pricing".into(), name: "Pricing".into(), rows: (5..=7).map(task).collect(), mac: Some("mac-air".into()), ..ipc::Project::default() });
    }

    /// `merge_projects`: the gone project's tasks, repositories and values come into the kept one, a held task open, and
    /// the gone project goes. Refused as Fleet refuses it.
    pub fn merge_projects(&mut self, merge: ipc::MergeProjects) -> Result<Projects, Refused> {
        let refused = |code: &str, said: &str| Refused { refusal: None, key: None, said: said.into(), code: Some(code.into()) };
        let find = |id: &str| self.projects.projects.iter().position(|one| one.id == id).ok_or_else(|| refused("fleet.no_such_project", &format!("There is no project {id}")));
        let (kept_at, gone_at) = (find(&merge.kept)?, find(&merge.gone)?);
        let (kept, gone) = (&self.projects.projects[kept_at], &self.projects.projects[gone_at]);
        if kept.name != gone.name {
            return Err(refused("fleet.merge_names_differ", "The two projects have different names"));
        }
        if kept.id == gone.id || kept.mac.is_some() == gone.mac.is_some() {
            return Err(refused("fleet.merge_not_a_pair", "A merge takes one project of this Mac's and one copy of another Mac's"));
        }
        if !kept.shared_with_macs {
            return Err(refused("fleet.merge_kept_not_shared", "Share the project to keep with your other Macs first"));
        }
        let gone = self.projects.projects.remove(gone_at);
        let kept_at = self.projects.projects.iter().position(|one| one.id == merge.kept).unwrap_or(kept_at);
        let kept = &mut self.projects.projects[kept_at];
        let mut rows = gone.rows;
        for row in &mut rows {
            if let ipc::ProjectRow::Task { state, held_by, .. } = row {
                if *state == ipc::ProjectTaskState::Held {
                    *state = ipc::ProjectTaskState::Open;
                    *held_by = None;
                }
            }
        }
        kept.rows.extend(rows);
        for member in gone.members {
            if !kept.members.contains(&member) {
                kept.members.push(member);
            }
        }
        kept.values = match (kept.values.take(), gone.values) {
            (Some(held), Some(other)) => Some(ValuesSet::merged(&held, &other, &merge.from_gone)),
            (held, other) => held.or(other),
        };
        Ok(self.projects.clone())
    }

    /// For the walk of merging two projects of one name: this Mac's Pricing is shared once it says so, and mac-air's copy
    /// holds a task for a Job there, a repository this Mac's lacks, and two values set differently.
    pub fn mergeable_projects(&mut self) {
        let task = |n: usize, held: bool| ipc::ProjectRow::Task {
            id: format!("task-{n}"),
            manifest_id: ipc::ManifestId::carried("pricing-web"),
            title: format!("Task {n}"),
            notes: String::new(),
            state: if held { ipc::ProjectTaskState::Held } else { ipc::ProjectTaskState::Open },
            held_by: held.then(|| ipc::ProjectHolder { session_id: "mock-04".into(), title: Some("Price tiers".into()) }),
            parent: None,
            issues: Vec::new(),
            pulls: Vec::new(),
        };
        let member = |repository: &str| ipc::ProjectMember { manifest_id: ipc::ManifestId::carried(repository), folder: None };
        let own = ipc::Project {
            id: "pricing".into(),
            name: "Pricing".into(),
            rows: (1..=5).map(|n| task(n, false)).collect(),
            members: vec![member("armada")],
            values: Some(ValuesSet { delivery: Some("auto_land".into()), auto_merge: Some("always".into()), ..ValuesSet::default() }),
            ..ipc::Project::default()
        };
        let copy = ipc::Project {
            id: "pricing-air".into(),
            name: "Pricing".into(),
            rows: (6..=12).map(|n| task(n, n == 12)).collect(),
            members: vec![member("armada"), member("pricing-web")],
            values: Some(ValuesSet { delivery: Some("open_pr".into()), auto_merge: Some("never".into()), agent_starts: Some("ask_me".into()), ..ValuesSet::default() }),
            mac: Some("mac-air".into()),
            ..ipc::Project::default()
        };
        self.projects.projects.extend([own, copy]);
        self.job_projects.extend([("mock-03", "pricing"), ("mock-04", "pricing-air")]);
    }

    pub fn share_with_macs(&mut self, project: &str, on: bool) -> Result<Projects, Refused> {
        let one = self.projects.projects.iter_mut().find(|one| one.id == project).ok_or_else(|| Refused::said(format!("there is no project {project}")))?;
        if let Some(why) = &one.unread {
            return Err(Refused::said(why.clone()));
        }
        one.shared_with_macs = on;
        Ok(self.projects.clone())
    }

    /// A project that saved none answers the default, as Fleet does.
    pub fn first_mate(&self, project: &str) -> Result<ipc::FirstMateContract, Refused> {
        Ok(self.first_mates.get(project).cloned().unwrap_or_else(|| ipc::FirstMateContract { project: project.to_string(), ..Default::default() }))
    }

    /// Saved whole, refused as Fleet refuses a blank line.
    pub fn save_first_mate(&mut self, project: &str, contract: ipc::FirstMateContract) -> Result<ipc::FirstMateContract, Refused> {
        if contract.rules.iter().chain(&contract.brings).any(|line| line.trim().is_empty()) {
            return Err(Refused::said("A rule or a line of what it brings you is blank."));
        }
        // A new cap is read against today's spend afresh; the mock's spend sits under any cap raised.
        let past = self.first_mates.get(project).filter(|was| was.daily_tokens == contract.daily_tokens).and_then(|was| was.past_cap_since.clone());
        let kept = ipc::FirstMateContract { project: project.to_string(), saved_at: Some("2026-12-03T09:00:00Z".to_string()), past_cap_since: past, ..contract };
        self.first_mates.insert(project.to_string(), kept.clone());
        Ok(kept)
    }

    /// The examples of the lines the contract has now, in its order, as Fleet answers them.
    pub fn brings_examples(&self, project: &str) -> ipc::BringsExamples {
        let lines = self.first_mate(project).map(|contract| contract.brings).unwrap_or_default();
        let kept = self.brings_examples.get(project).cloned().unwrap_or_default();
        ipc::BringsExamples { examples: lines.iter().filter_map(|line| kept.iter().find(|one| one.line == *line).cloned()).collect() }
    }

    /// Kept in place of the line's last, refused as Fleet refuses a line the contract lacks or a blank field.
    pub fn write_brings_example(&mut self, project: &str, write: ipc::WriteBringsExample) -> Result<ipc::BringsExample, Refused> {
        let lines = self.first_mate(project).map(|contract| contract.brings).unwrap_or_default();
        if !lines.contains(&write.line) || write.would_bring.trim().is_empty() || write.would_not.trim().is_empty() {
            return Err(Refused::said("An example is blank, or its line is not in the contract."));
        }
        let kept = ipc::BringsExample { line: write.line, would_bring: write.would_bring, would_not: write.would_not, written_at: "2026-12-03T09:00:00Z".to_string() };
        let examples = self.brings_examples.entry(project.to_string()).or_default();
        examples.retain(|one| one.line != kept.line);
        examples.push(kept.clone());
        Ok(kept)
    }

    pub fn project_store(&self, project: &str) -> Result<ipc::ProjectStoreState, Refused> {
        self.stores.read(project)
    }

    pub fn set_project_store(&mut self, project: &str, store: Option<ipc::JoinStore>) -> Result<ipc::ProjectStoreState, Refused> {
        self.stores.set(project, store)
    }

    pub fn deploy_project_store(&mut self, project: &str, deploy: ipc::DeployProjectStore) -> Result<ipc::StoreDeployed, Refused> {
        self.stores.deploy(project, deploy)
    }

    /// `set_project_workflow`: off adds the id to the project's list, on takes it away.
    /// For the walk of a workflow off in every repository a project keeps: the repository holds it off from the start.
    pub fn off_in_repository(&mut self, manifest: &str, id: &str) {
        let Some(one) = self.list.settings.iter_mut().find(|one| one.key == super::workflows::OFF) else { return };
        let off = super::workflows::off_of(Some(&one.value));
        one.value = super::workflows::switched(&off, id, false, Some(manifest));
    }

    pub fn set_project_workflow(&mut self, project: &str, workflow: &str, on: bool) -> Result<Projects, Refused> {
        let one = self.projects.projects.iter_mut().find(|one| one.id == project).ok_or_else(|| Refused::said(format!("there is no project {project}")))?;
        let values = one.values.get_or_insert_with(ValuesSet::default);
        values.workflows_off.retain(|id| id != workflow);
        if !on {
            values.workflows_off.push(workflow.to_string());
        }
        Ok(self.projects.clone())
    }
}

/// What is wrong with `value` as `kind`, as `check.rs` says it, or `None`.
fn fault(kind: &SettingKind, value: &SettingValue) -> Option<String> {
    match (kind, value) {
        (SettingKind::Integer { min, max, .. }, SettingValue::Integer(n)) if (min..=max).contains(&n) => None,
        (SettingKind::Integer { min, max, unit }, _) => Some(format!("must be a whole number of {} from {min} to {max}", unit.as_deref().unwrap_or(""))),
        (SettingKind::Seconds { min, max }, SettingValue::Integer(n)) if (min..=max).contains(&n) => None,
        (SettingKind::Seconds { min, max }, _) => Some(format!("must be whole seconds from {min} to {max}")),
        (SettingKind::Boolean, SettingValue::Bool(_)) => None,
        (SettingKind::Boolean, _) => Some("must be true or false".into()),
        (SettingKind::Choice { options }, SettingValue::Text(word)) if options.contains(word) => None,
        (SettingKind::Choice { options }, _) => Some(format!("must be one of {}", options.join(", "))),
        (SettingKind::Text, SettingValue::Text(_)) => None,
        (SettingKind::Prompt, SettingValue::Text(text)) if text.trim().is_empty() => Some("must not be blank; remove the key to use the prompt Armada ships".into()),
        (SettingKind::Prompt, SettingValue::Text(_)) => None,
        (SettingKind::Text | SettingKind::Prompt, _) => Some("must be text".into()),
        (SettingKind::TextList, SettingValue::List(items)) if !items.is_empty() && items.iter().all(|item| matches!(item, SettingValue::Text(_))) => None,
        (SettingKind::TextList, _) => Some("must be a list of text with at least one item".into()),
        (SettingKind::Json, _) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn change(key: &str, value: Option<SettingValue>) -> BTreeMap<String, Option<SettingValue>> {
        [(key.to_string(), value)].into_iter().collect()
    }

    #[test]
    fn a_save_is_answered_whole_and_a_reset_takes_the_shipped_value_back() {
        let mut fleet = MockFleet::new();
        let saved = fleet.save(&change("limits.dronesAtOnce", Some(SettingValue::Integer(5)))).expect("taken");
        let one = saved.settings.iter().find(|one| one.key == "limits.dronesAtOnce").expect("the row");
        assert_eq!((one.value.clone(), one.saved.clone()), (SettingValue::Integer(5), Some(SettingValue::Integer(5))));
        let reset = fleet.save(&change("limits.dronesAtOnce", None)).expect("taken");
        let one = reset.settings.iter().find(|one| one.key == "limits.dronesAtOnce").expect("the row");
        assert_eq!((one.value.clone(), one.saved.clone()), (one.default.clone(), None));
    }

    #[test]
    fn a_value_out_of_range_is_refused_naming_its_key_and_nothing_is_written() {
        let mut fleet = MockFleet::new();
        let refused = fleet.save(&change("limits.dronesAtOnce", Some(SettingValue::Integer(99)))).expect_err("refused");
        assert_eq!(refused.key.as_deref(), Some("limits.dronesAtOnce"));
        assert!(fleet.saves.is_empty());
    }

    #[test]
    fn a_key_that_applies_at_a_restart_waits_for_one() {
        let mut fleet = MockFleet::new();
        let Some(one) = fleet.list.settings.iter().find(|one| one.applies == ipc::SettingApplies::AtRestart && matches!(one.kind, SettingKind::Seconds { .. })).cloned() else {
            panic!("the mock holds a key that applies at a restart")
        };
        let SettingKind::Seconds { min, .. } = one.kind else { unreachable!() };
        let saved = fleet.save(&change(&one.key, Some(SettingValue::Integer(min)))).expect("taken");
        assert!(saved.settings.iter().find(|row| row.key == one.key).is_some_and(|row| row.pending_restart));
    }

    #[test]
    fn a_way_is_kept_as_a_word_and_a_word_outside_its_set_is_refused_as_fleet_refuses_it() {
        use super::super::wire::Put;
        let mut fleet = MockFleet::new();
        let saved = fleet.save_put("take_in", Put::Text("listen".into())).expect("a word of the set");
        assert_eq!(saved.take_in, ipc::TakeIn::Listen);
        for (name, word) in [("answer_with", "buttons"), ("read_results", "thread_only"), ("look_results", "walk_visible"), ("look_questions", "pictures_whole")] {
            fleet.save_put(name, Put::Text(word.into())).unwrap_or_else(|why| panic!("{name}: {}", why.said));
        }
        let kept = fleet.preferences.clone();
        assert_eq!((kept.answer_with, kept.read_results, kept.look_results, kept.look_questions), (ipc::AnswerWith::Buttons, ipc::ReadResults::ThreadOnly, ipc::LookResults::WalkVisible, ipc::LookQuestions::PicturesWhole));
        let refused = fleet.save_put("take_in", Put::Text("shout".into())).expect_err("not a word of the set");
        assert!(refused.is("fleet.unacceptable_choice"));
        assert_eq!(refused.said, "`shout` is not a choice of `take_in`");
        assert_eq!(fleet.preferences.take_in, ipc::TakeIn::Listen, "a refused word changes nothing");
    }

    #[test]
    fn a_switch_is_kept_and_a_name_that_is_not_a_switch_is_refused() {
        use super::super::wire::Put;
        let mut fleet = MockFleet::new();
        assert!(!fleet.preferences.first_run_answered && fleet.preferences.buttons_words && !fleet.preferences.listen_progress);
        fleet.save_put("first_run_answered", Put::Switch(true)).expect("a switch");
        fleet.save_put("buttons_words", Put::Switch(false)).expect("a switch");
        fleet.save_put("listen_progress", Put::Switch(true)).expect("a switch");
        let kept = fleet.preferences.clone();
        assert!(kept.first_run_answered && !kept.buttons_words && kept.listen_progress);
        assert!(fleet.save_put("take_in", Put::Switch(true)).is_err(), "a word is not a switch");
        // The voice is text; blank is the Mac's own.
        fleet.save_put("listen_voice", Put::Text("com.apple.voice.zoe".into())).expect("text");
        assert_eq!(fleet.preferences.listen_voice, "com.apple.voice.zoe");
        fleet.save_put("listen_voice", Put::Text(String::new())).expect("blank");
        assert_eq!(fleet.preferences.listen_voice, "");
    }

    #[test]
    fn a_word_the_walk_names_is_refused_whatever_set_it_is_asked_in() {
        use super::super::wire::Put;
        let mut fleet = MockFleet::new();
        fleet.refuses.push("pictures_whole".into());
        assert!(fleet.save_put("look_questions", Put::Text("pictures_whole".into())).is_err());
        assert_eq!(fleet.preferences.look_questions, ipc::LookQuestions::PicturesMix);
        assert!(fleet.save_put("look_questions", Put::Text("pictures_mix".into())).is_ok());
    }
}

/// What Armada's first mate wrote under each line it brings.
fn brings_examples() -> Vec<ipc::BringsExample> {
    let example = |line: &str, would_bring: &str, would_not: &str| ipc::BringsExample { line: line.into(), would_bring: would_bring.into(), would_not: would_not.into(), written_at: "2026-12-02T18:05:00Z".into() };
    vec![
        example("ui", "A new row in the Jobs list", "A colour token renamed with no change on screen"),
        example("Anything that changes how a Job lands", "A Job that turns off the merge queue for its branch", "A Job that adds a test to the landing checks"),
    ]
}

/// Armada's first mate, as the walk of its contract opens on it.
fn first_mate() -> ipc::FirstMateContract {
    use ipc::{FirstMateSwitch as Switch, FirstMateSwitchMode as Mode, FirstMateSwitchName as Name};
    ipc::FirstMateContract {
        project: "armada".into(),
        on: true,
        brings: vec!["ui".into(), "Anything that changes how a Job lands".into()],
        pinned_paths: vec!["crates/ipc/**".into(), "docs/contracts/**".into()],
        switches: vec![
            Switch { name: Name::AnswerSimpleAsks, mode: Mode::Trial },
            Switch { name: Name::NudgeStuckJobs, mode: Mode::Acting },
            Switch { name: Name::FoldDuplicateWork, mode: Mode::Off },
        ],
        rules: vec!["Never approve a look".into(), "Ask before ending a Job I started".into()],
        words: "Bring me UI changes, and anything that changes how a Job lands.\nSimple is a question the docs already answer.\nSpeak up when two Jobs change the same file.\nNever approve a look.\nAsk before ending a Job I started.".into(),
        saved_at: Some("2026-12-02T18:00:00Z".into()),
        daily_tokens: Some(2_000_000),
        past_cap_since: Some("2026-12-03T15:42:00Z".into()),
        ..Default::default()
    }
}
