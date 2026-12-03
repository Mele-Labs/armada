//! A rule as a sentence: its moment, its conditions and its act said in plain words, the choices each field offers, and the
//! rule as the text of its piece draft. The vocabulary is the wire's: the variants of `ipc::RuleWhen`, `RuleCondition` and
//! `RuleAct` are what a field offers, and what fills them is what the editor already reads: the workflow's steps, the
//! lifecycles and their states, `ipc::PlanGate`, the workflows Fleet runs and the watch recipes.
//!
//! **The draft text is the piece's JSON** (`ipc::LifecyclePiece::Rule`), as `PieceDraft.text` says, and Fleet writes the file
//! from it. A word list the wire holds only in a doc comment is a const here, naming where it is said.

use std::rc::Rc;

use ipc::{LifecycleDefinition, LifecyclePiece, LifecycleRule, PieceScope, PlanGate, ReviewTrigger, RuleAct, RuleAmong, RuleCondition, RuleDoing, RuleNarrowing, RuleOnFailure, RuleReviewTool, RuleTarget, RuleWhen, StateReadFrom};

/// `RuleWhen::Job`'s `event`, as the variant's doc comment lists them, with how each reads after "When".
pub const JOB_EVENTS: [(&str, &str); 4] = [("started", "the Job starts"), ("pull_request_opened", "a pull request is opened"), ("landed", "the Job lands"), ("ended", "the Job ends")];

/// `RuleCondition::Instances`' `quantity`, as the variant's doc comment lists them.
pub const QUANTITIES: [&str; 3] = ["every", "any", "no"];

/// `RuleDoing.kind`: the kind of act an autonomy default is set for, as the field's doc comment lists them.
const KINDS: [&str; 10] = ["tracker_write", "forge_write", "draft", "start_job", "start_watch", "tell_agent", "run_command", "run_agent", "run_review_tools", "run_judges"];

/// What the choices are filled from.
#[derive(Clone, Debug, Default)]
pub struct Vocab {
    /// The workflow's steps, `(id, name)`.
    pub steps: Vec<(String, String)>,
    /// The lifecycles that run, in the order Fleet lists them.
    pub lifecycles: Vec<LifecycleDefinition>,
    /// The workflows Fleet runs, `(id, name)`.
    pub workflows: Vec<(String, String)>,
    /// The watch recipes a start may name.
    pub recipes: Vec<String>,
    /// Each kind of act's autonomy where no rule sets one: Armada's own, with each layer that sets some laid over it.
    pub defaults: Vec<(String, String)>,
    /// The review tools a repository has, `(id, name)`, which a rule may run.
    pub review_tools: Vec<(String, String)>,
    /// The judge types a project sees, `(id, name)`, which a rule may run.
    pub judges: Vec<(String, String)>,
}

/// What a field's choice sets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Set {
    When(RuleWhen),
    Condition(RuleCondition),
    Act(RuleAct),
}

/// What picking a choice does.
#[derive(Clone)]
pub enum Next {
    /// The field is set.
    Set(Set),
    /// A second choice in the same field.
    More(Vec<Opt>),
    /// Words typed in the same field, which make the value. `name` is what the box is called.
    Words { name: &'static str, make: Rc<dyn Fn(String) -> Set> },
    /// The files picker, under the button the menu stood on.
    Files,
}

/// One choice of a field.
#[derive(Clone)]
pub struct Opt {
    pub label: String,
    pub next: Next,
}

fn opt(label: impl Into<String>, next: Next) -> Opt {
    Opt { label: label.into(), next }
}

fn set(label: impl Into<String>, what: Set) -> Opt {
    opt(label, Next::Set(what))
}

fn lower(word: &str) -> String {
    word.to_lowercase()
}

fn capital(word: &str) -> String {
    let mut chars = word.chars();
    chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

fn spoken(word: &str) -> String {
    word.replace('_', " ")
}

fn capitalised(word: &str) -> String {
    let mut chars = word.chars();
    chars.next().map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
}

fn words_of(text: &str) -> Vec<String> {
    text.split(',').map(|one| one.trim().to_string()).filter(|one| !one.is_empty()).collect()
}

/// A line cut to what a field has room for.
pub fn short(said: &str, most: usize) -> String {
    if said.chars().count() <= most {
        said.to_string()
    } else {
        format!("{}…", said.chars().take(most).collect::<String>().trim_end())
    }
}

impl Vocab {
    fn lifecycle(&self, id: &str) -> Option<&LifecycleDefinition> {
        self.lifecycles.iter().find(|one| one.id == id)
    }

    fn lifecycle_name(&self, id: &str) -> String {
        self.lifecycle(id).map_or_else(|| spoken(id), |one| one.name.clone())
    }

    fn step_name(&self, id: &str) -> String {
        self.steps.iter().find(|(one, _)| one == id).map_or_else(|| capital(&spoken(id)), |(_, name)| name.clone())
    }

    /// A state's name, in `lifecycle` where it is said, else in the first lifecycle that has it.
    fn state_name(&self, lifecycle: Option<&str>, state: &str) -> String {
        let held = lifecycle.and_then(|id| self.lifecycle(id)).into_iter().chain(self.lifecycles.iter());
        for one in held {
            if let Some(found) = one.states.iter().find(|held| held.id == state) {
                return found.label.clone();
            }
        }
        capital(&spoken(state))
    }

    /// The first lifecycle whose states are read from the tracker, and the first read from the forge.
    fn tracker(&self) -> Option<&LifecycleDefinition> {
        self.lifecycles.iter().find(|one| one.states.iter().any(|state| matches!(state.read, StateReadFrom::Tracker { .. })))
    }

    fn forge(&self) -> Option<&LifecycleDefinition> {
        self.lifecycles.iter().find(|one| one.states.iter().any(|state| matches!(state.read, StateReadFrom::Forge { .. })))
    }

    /// A review tool's name, where the repository has it, else its id said as words.
    pub fn review_tool_name(&self, id: &str) -> String {
        self.review_tools.iter().find(|(one, _)| one == id).map_or_else(|| capitalised(&spoken(id)), |(_, name)| name.clone())
    }

    /// A judge's name, where the project sees it, else its id said as words.
    pub fn judge_name(&self, id: &str) -> String {
        self.judges.iter().find(|(one, _)| one == id).map_or_else(|| capitalised(&spoken(id)), |(_, name)| name.clone())
    }

    /// What a kind of act is set to where no rule says.
    pub fn default_for(&self, kind: &str) -> Option<&str> {
        self.defaults.iter().find(|(one, _)| one == kind).map(|(_, autonomy)| autonomy.as_str())
    }
}

/// The lifecycle a target looks at, where the rule's moment names it for the instance that set it off.
fn lifecycle_of<'a>(among: &'a RuleAmong, when: &'a RuleWhen) -> Option<&'a str> {
    match among {
        RuleAmong::Entered => match when {
            RuleWhen::Enters { lifecycle, .. } => Some(lifecycle),
            _ => None,
        },
        RuleAmong::LinkedFrom { lifecycle } | RuleAmong::LinkingTo { lifecycle } | RuleAmong::Held { lifecycle } => Some(lifecycle),
    }
}

// ---- said in words ---------------------------------------------------------------------------

pub fn when_phrase(vocab: &Vocab, when: &RuleWhen) -> String {
    match when {
        RuleWhen::StepStarts { step } => format!("{} starts", vocab.step_name(step)),
        RuleWhen::StepEnds { step } => format!("{} ends", vocab.step_name(step)),
        RuleWhen::Enters { lifecycle, state } => format!("{} enters {}", vocab.lifecycle_name(lifecycle), vocab.state_name(Some(lifecycle), state)),
        RuleWhen::GateCloses { gate } => gate_phrase(gate),
        RuleWhen::Job { event } => JOB_EVENTS.iter().find(|(word, _)| word == event).map_or_else(|| spoken(event), |(_, said)| (*said).to_string()),
    }
}

/// A gate closing, said as what happened. The match is whole, so a gate the wire adds is said here before it builds.
fn gate_phrase(gate: &str) -> String {
    match PlanGate::from_word(gate) {
        PlanGate::PlanApproved => "the plan is approved".into(),
        PlanGate::WalkApproved => "the walk is approved".into(),
        PlanGate::SketchApproved => "the sketch is approved".into(),
        PlanGate::DocumentApproved => "the document is approved".into(),
        PlanGate::YouApproved => "you approve".into(),
        PlanGate::ChecksGreen => "the checks pass".into(),
        PlanGate::Merged => "it merges".into(),
        PlanGate::JobsEnded => "every Job it started ends".into(),
        PlanGate::None => format!("the {} gate closes", spoken(gate)),
    }
}

fn among_phrase(vocab: &Vocab, among: &RuleAmong) -> String {
    match among {
        RuleAmong::Entered => "the one that entered".into(),
        RuleAmong::Held { lifecycle } => format!("{} held", lower(&vocab.lifecycle_name(lifecycle))),
        RuleAmong::LinkedFrom { lifecycle } => format!("{} it came from", lower(&vocab.lifecycle_name(lifecycle))),
        RuleAmong::LinkingTo { lifecycle } => format!("{} that came from it", lower(&vocab.lifecycle_name(lifecycle))),
    }
}

pub fn condition_phrase(vocab: &Vocab, condition: &RuleCondition) -> String {
    match condition {
        RuleCondition::Instances { among, quantity, in_state } => {
            let lifecycle = match among {
                RuleAmong::Held { lifecycle } | RuleAmong::LinkedFrom { lifecycle } | RuleAmong::LinkingTo { lifecycle } => Some(lifecycle.as_str()),
                RuleAmong::Entered => None,
            };
            format!("{quantity} {} is in {}", among_phrase(vocab, among), vocab.state_name(lifecycle, in_state))
        }
        RuleCondition::Workflow { workflow } => format!("the Job follows {}", vocab.workflows.iter().find(|(id, _)| id == workflow).map_or_else(|| spoken(workflow), |(_, name)| name.clone())),
        RuleCondition::AtStep { step } => format!("the Job is on {}", vocab.step_name(step)),
        RuleCondition::PullRequestOpened => "the Job has opened a pull request".into(),
        RuleCondition::ChangesFiles { .. } => "the pull request changes files".into(),
    }
}

/// What an act is done to, as the words after its verb.
fn target_phrase(vocab: &Vocab, target: &RuleTarget) -> String {
    let who = match &target.among {
        RuleAmong::Entered => "the one that entered".to_string(),
        RuleAmong::Held { lifecycle } => format!("each {}", lower(&vocab.lifecycle_name(lifecycle))),
        RuleAmong::LinkedFrom { lifecycle } => format!("the {} it came from", lower(&vocab.lifecycle_name(lifecycle))),
        RuleAmong::LinkingTo { lifecycle } => format!("each {} that came from it", lower(&vocab.lifecycle_name(lifecycle))),
    };
    let lifecycle = match &target.among {
        RuleAmong::Held { lifecycle } | RuleAmong::LinkedFrom { lifecycle } | RuleAmong::LinkingTo { lifecycle } => Some(lifecycle.as_str()),
        RuleAmong::Entered => None,
    };
    match &target.in_state {
        Some(state) => format!("{who} in {}", vocab.state_name(lifecycle, state)),
        None => who,
    }
}

pub fn act_phrase(vocab: &Vocab, act: &RuleAct) -> String {
    let said = |words: &str, lead: &str| if words.trim().is_empty() { lead.to_string() } else { format!("{lead}: {}", words.trim()) };
    match act {
        RuleAct::TrackerAssign { to, target } => format!("assign {} to {to}", target_phrase(vocab, target)),
        RuleAct::TrackerMove { to, target } => {
            let lifecycle = match &target.among {
                RuleAmong::Held { lifecycle } | RuleAmong::LinkedFrom { lifecycle } | RuleAmong::LinkingTo { lifecycle } => Some(lifecycle.as_str()),
                RuleAmong::Entered => None,
            };
            format!("move {} to {}", target_phrase(vocab, target), vocab.state_name(lifecycle, to))
        }
        RuleAct::TrackerClose { target } => format!("close {}", target_phrase(vocab, target)),
        RuleAct::ForgeRequestReviewers { from, target } => format!("ask {} to review {}", from.join(", "), target_phrase(vocab, target)),
        RuleAct::ForgeMarkReady { target } => format!("mark {} ready for review", target_phrase(vocab, target)),
        RuleAct::ForgeMerge { target } => format!("merge {}", target_phrase(vocab, target)),
        RuleAct::ForgeAutoMerge { target } => format!("merge {} once checks pass", target_phrase(vocab, target)),
        RuleAct::Draft { template, target } => format!("draft {} for {}", spoken(template), target_phrase(vocab, target)),
        RuleAct::StartJob { workflow, prompt } => match workflow {
            Some(workflow) => said(prompt, &format!("start a Job on {}", spoken(workflow))),
            None => said(prompt, "start a Job"),
        },
        RuleAct::StartWatch { recipe, deploy, .. } => match deploy {
            Some(deploy) => format!("start the {} watch on {deploy}", spoken(recipe)),
            None => format!("start the {} watch", spoken(recipe)),
        },
        RuleAct::Tell { message } => said(message, "tell the agent"),
        RuleAct::Wake => "wake the agent".into(),
        RuleAct::RunCommand { command } => said(command, "run a command"),
        RuleAct::RunSkill { skill } => format!("run the {skill} skill"),
        RuleAct::RunDrone { prompt } => said(prompt, "run a Drone"),
        RuleAct::RunReviewTools { tools, .. } => {
            let named: Vec<String> = tools.iter().map(|tool| vocab.review_tool_name(&tool.id)).collect();
            format!("run review tools {}", named.join(", "))
        }
        RuleAct::RunJudges { judges } => format!("run judges {}", judges.iter().map(|id| vocab.judge_name(id)).collect::<Vec<_>>().join(", ")),
    }
}

/// The kind of act an autonomy default is set for, by the act's variant.
pub fn kind_of(act: &RuleAct) -> &'static str {
    let at = match act {
        RuleAct::TrackerAssign { .. } | RuleAct::TrackerMove { .. } | RuleAct::TrackerClose { .. } => 0,
        RuleAct::ForgeRequestReviewers { .. } | RuleAct::ForgeMarkReady { .. } | RuleAct::ForgeMerge { .. } | RuleAct::ForgeAutoMerge { .. } => 1,
        RuleAct::Draft { .. } => 2,
        RuleAct::StartJob { .. } => 3,
        RuleAct::StartWatch { .. } => 4,
        RuleAct::Tell { .. } | RuleAct::Wake => 5,
        RuleAct::RunCommand { .. } => 6,
        RuleAct::RunSkill { .. } | RuleAct::RunDrone { .. } => 7,
        RuleAct::RunReviewTools { .. } => 8,
        RuleAct::RunJudges { .. } => 9,
    };
    KINDS[at]
}

// ---- the rule ---------------------------------------------------------------------------------

/// What the rule does with its acts: its own word, else what the first act's kind is set to.
pub fn autonomy_of<'a>(vocab: &'a Vocab, rule: &'a LifecycleRule) -> &'a str {
    rule.autonomy.as_deref().or_else(|| rule.does.first().and_then(|one| vocab.default_for(&one.kind))).unwrap_or("acts")
}

/// Whether the rule asks first.
pub fn asks(vocab: &Vocab, rule: &LifecycleRule) -> bool {
    autonomy_of(vocab, rule) == "asks"
}

/// The act as the rule's doing, with the autonomy it comes to.
pub fn doing(vocab: &Vocab, rule_autonomy: Option<&str>, act: RuleAct) -> RuleDoing {
    let kind = kind_of(&act).to_string();
    let autonomy = rule_autonomy.or_else(|| vocab.default_for(&kind)).unwrap_or("acts").to_string();
    RuleDoing { what: act, kind, autonomy }
}

/// The rule asking first or not. Off is the absence of the word where nothing asks by default; where the act's kind asks
/// by default, off is the word `acts`, which is what says it does not.
pub fn with_asks(vocab: &Vocab, rule: &mut LifecycleRule, on: bool) {
    let default_asks = rule.does.first().and_then(|one| vocab.default_for(&one.kind)) == Some("asks");
    rule.autonomy = match (on, default_asks) {
        (true, _) => Some("asks".into()),
        (false, true) => Some("acts".into()),
        (false, false) => None,
    };
    for one in &mut rule.does {
        one.autonomy = rule.autonomy.clone().or_else(|| vocab.default_for(&one.kind).map(String::from)).unwrap_or_else(|| "acts".into());
    }
}

/// A rule with nothing said yet but who it is, to be filled field by field.
pub fn blank(id: &str, name: &str, scope: PieceScope, when: RuleWhen, does: Vec<RuleDoing>) -> LifecycleRule {
    LifecycleRule { id: id.into(), name: name.into(), scope, when, conditions: Vec::new(), does, autonomy: None, on_failure: RuleOnFailure { retries: 1, then: "tell_agent".into() } }
}

/// The rule as the text of its piece draft.
pub fn text_of(rule: &LifecycleRule) -> String {
    serde_json::to_string(&LifecyclePiece::Rule { rule: rule.clone() }).unwrap_or_default()
}

/// The rule a piece draft's text holds.
pub fn rule_of(text: &str) -> Option<LifecycleRule> {
    match ipc::decode::<LifecyclePiece>("piece", text.as_bytes()) {
        Ok(LifecyclePiece::Rule { rule }) => Some(rule),
        _ => None,
    }
}

/// The text with the rule kept at `scope`.
pub fn scoped(text: &str, scope: &PieceScope) -> Option<String> {
    let mut rule = rule_of(text)?;
    rule.scope = scope.clone();
    Some(text_of(&rule))
}

/// `current` with what `change` set taken back to what `before` had, a field at a time. None where a later change set that
/// field again, so taking this one back would take the later one with it.
pub fn undone(current: &str, change: &str, before: &str) -> Option<String> {
    let (mut now, was, then) = (rule_of(current)?, rule_of(change)?, rule_of(before)?);
    macro_rules! field {
        ($field:ident) => {
            if was.$field != then.$field {
                if now.$field != was.$field {
                    return None;
                }
                now.$field = then.$field.clone();
            }
        };
    }
    field!(name);
    field!(when);
    field!(conditions);
    field!(does);
    field!(autonomy);
    field!(on_failure);
    Some(text_of(&now))
}

/// The nodes a rule's edge runs between, `(from, to)`, where the rule's moment and its first act name them: a step or a
/// state it enters, and the state its act moves something to or looks at. None where the rule is set off by a gate or the Job
/// as a whole, or its act names no state, which the canvas does not draw.
pub fn ends_of(rule: &LifecycleRule) -> Option<(String, String)> {
    let from = match &rule.when {
        RuleWhen::StepStarts { step } | RuleWhen::StepEnds { step } => format!("workflow/{step}"),
        RuleWhen::Enters { lifecycle, state } => format!("{lifecycle}/{state}"),
        _ => return None,
    };
    let (target, state) = match &rule.does.first()?.what {
        RuleAct::TrackerMove { to, target } => (target, to.clone()),
        RuleAct::TrackerAssign { target, .. } | RuleAct::TrackerClose { target } | RuleAct::ForgeRequestReviewers { target, .. } | RuleAct::ForgeMarkReady { target } | RuleAct::ForgeMerge { target } | RuleAct::ForgeAutoMerge { target } | RuleAct::Draft { target, .. } => {
            (target, target.in_state.clone()?)
        }
        _ => return None,
    };
    Some((from, format!("{}/{state}", lifecycle_of(&target.among, &rule.when)?)))
}

// ---- the choices ------------------------------------------------------------------------------

fn each_state(vocab: &Vocab) -> impl Iterator<Item = (&LifecycleDefinition, &ipc::LifecycleStateDefinition)> {
    vocab.lifecycles.iter().flat_map(|one| one.states.iter().map(move |state| (one, state)))
}

/// What the When field offers: a step starting or ending, a state entered, a gate closing, or something the Job does.
pub fn when_options(vocab: &Vocab) -> Vec<Opt> {
    let mut out = Vec::new();
    if !vocab.steps.is_empty() {
        let starts = vocab.steps.iter().map(|(id, _)| RuleWhen::StepStarts { step: id.clone() }).map(|when| set(when_phrase(vocab, &when), Set::When(when))).collect();
        let ends = vocab.steps.iter().map(|(id, _)| RuleWhen::StepEnds { step: id.clone() }).map(|when| set(when_phrase(vocab, &when), Set::When(when))).collect();
        out.push(opt("A step starts", Next::More(starts)));
        out.push(opt("A step ends", Next::More(ends)));
    }
    let entered: Vec<Opt> = each_state(vocab).map(|(one, state)| RuleWhen::Enters { lifecycle: one.id.clone(), state: state.id.clone() }).map(|when| set(when_phrase(vocab, &when), Set::When(when))).collect();
    if !entered.is_empty() {
        out.push(opt("A state is entered", Next::More(entered)));
    }
    let gates: Vec<Opt> = PlanGate::ALL.into_iter().filter(|gate| !gate.is_none()).map(|gate| RuleWhen::GateCloses { gate: gate.word().into() }).map(|when| set(when_phrase(vocab, &when), Set::When(when))).collect();
    out.push(opt("A gate closes", Next::More(gates)));
    for (event, _) in JOB_EVENTS {
        let when = RuleWhen::Job { event: event.into() };
        out.push(set(capital(&when_phrase(vocab, &when)), Set::When(when)));
    }
    out
}

/// What an If field offers: how many instances stand in a state, the workflow the Job follows, the step it is on, or that it
/// has opened a pull request.
pub fn condition_options(vocab: &Vocab) -> Vec<Opt> {
    let mut out = Vec::new();
    for quantity in QUANTITIES {
        let states: Vec<Opt> = each_state(vocab)
            .map(|(one, state)| RuleCondition::Instances { among: RuleAmong::Held { lifecycle: one.id.clone() }, quantity: quantity.into(), in_state: state.id.clone() })
            .map(|condition| set(condition_phrase(vocab, &condition), Set::Condition(condition)))
            .collect();
        if !states.is_empty() {
            out.push(opt(format!("{} held instance is in a state", capital(quantity)), Next::More(states)));
        }
    }
    if !vocab.workflows.is_empty() {
        let followed = vocab.workflows.iter().map(|(id, _)| RuleCondition::Workflow { workflow: id.clone() }).map(|condition| set(condition_phrase(vocab, &condition), Set::Condition(condition))).collect();
        out.push(opt("The Job follows a workflow", Next::More(followed)));
    }
    if !vocab.steps.is_empty() {
        let on = vocab.steps.iter().map(|(id, _)| RuleCondition::AtStep { step: id.clone() }).map(|condition| set(condition_phrase(vocab, &condition), Set::Condition(condition))).collect();
        out.push(opt("The Job is on a step", Next::More(on)));
    }
    out.push(set(capital(&condition_phrase(vocab, &RuleCondition::PullRequestOpened)), Set::Condition(RuleCondition::PullRequestOpened)));
    out.push(set("The pull request changes files", Set::Condition(RuleCondition::ChangesFiles { files: Vec::new() })));
    out
}

/// What a Do field offers. An act on a ticket or a pull request is done to the one that set the rule off where the moment is
/// that lifecycle, else to each one the Job holds.
pub fn act_options(vocab: &Vocab, when: Option<&RuleWhen>) -> Vec<Opt> {
    let target = |lifecycle: &LifecycleDefinition| RuleTarget {
        among: match when {
            Some(RuleWhen::Enters { lifecycle: entered, .. }) if *entered == lifecycle.id => RuleAmong::Entered,
            _ => RuleAmong::Held { lifecycle: lifecycle.id.clone() },
        },
        in_state: None,
    };
    let mut out = Vec::new();
    if let Some(tracker) = vocab.tracker() {
        let noun = lower(&tracker.name);
        let moves = tracker.states.iter().map(|state| RuleAct::TrackerMove { to: state.id.clone(), target: target(tracker) }).map(|act| set(act_phrase(vocab, &act), Set::Act(act))).collect();
        out.push(opt(format!("Move each {noun}"), Next::More(moves)));
        let on = target(tracker);
        out.push(opt(format!("Assign each {noun}"), Next::Words { name: "Assignee", make: Rc::new({
            let on = on.clone();
            move |to| Set::Act(RuleAct::TrackerAssign { to, target: on.clone() })
        }) }));
        out.push(set(format!("Close each {noun}"), Set::Act(RuleAct::TrackerClose { target: on })));
    }
    if let Some(forge) = vocab.forge() {
        let noun = lower(&forge.name);
        let on = target(forge);
        out.push(opt(format!("Ask reviewers on each {noun}"), Next::Words { name: "Reviewers", make: Rc::new({
            let on = on.clone();
            move |said| Set::Act(RuleAct::ForgeRequestReviewers { from: words_of(&said), target: on.clone() })
        }) }));
        out.push(set(format!("Mark each {noun} ready"), Set::Act(RuleAct::ForgeMarkReady { target: on.clone() })));
        out.push(set(format!("Merge each {noun}"), Set::Act(RuleAct::ForgeMerge { target: on.clone() })));
        out.push(set(format!("Merge each {noun} once checks pass"), Set::Act(RuleAct::ForgeAutoMerge { target: on.clone() })));
        out.push(opt("Draft a message", Next::Words { name: "Template", make: Rc::new(move |template| Set::Act(RuleAct::Draft { template, target: on.clone() })) }));
    }
    out.push(opt("Start a Job", Next::Words { name: "Prompt", make: Rc::new(|prompt| Set::Act(RuleAct::StartJob { workflow: None, prompt })) }));
    if !vocab.recipes.is_empty() {
        let recipes = vocab.recipes.iter().map(|recipe| RuleAct::StartWatch { recipe: recipe.clone(), values: Default::default(), deploy: None }).map(|act| set(act_phrase(vocab, &act), Set::Act(act))).collect();
        out.push(opt("Start a watch", Next::More(recipes)));
    }
    out.push(opt("Tell the agent", Next::Words { name: "Message", make: Rc::new(|message| Set::Act(RuleAct::Tell { message })) }));
    out.push(set("Wake the agent", Set::Act(RuleAct::Wake)));
    out.push(opt("Run a command", Next::Words { name: "Command", make: Rc::new(|command| Set::Act(RuleAct::RunCommand { command })) }));
    out.push(opt("Run a skill", Next::Words { name: "Skill", make: Rc::new(|skill| Set::Act(RuleAct::RunSkill { skill })) }));
    out.push(opt("Run a Drone", Next::Words { name: "Prompt", make: Rc::new(|prompt| Set::Act(RuleAct::RunDrone { prompt })) }));
    if !vocab.review_tools.is_empty() {
        let tools = vocab.review_tools.iter().map(|(id, name)| set(name.clone(), Set::Act(RuleAct::RunReviewTools { tools: vec![RuleReviewTool { id: id.clone(), only: RuleNarrowing::default(), on: ReviewTrigger::when_unsaid(), blocking: false, off: false, ask: false }], cap_cents: None }))).collect();
        out.push(opt("Run review tools", Next::More(tools)));
    }
    if !vocab.judges.is_empty() {
        let judges = vocab.judges.iter().map(|(id, name)| set(name.clone(), Set::Act(RuleAct::RunJudges { judges: vec![id.clone()] }))).collect();
        out.push(opt("Run judges", Next::More(judges)));
    }
    out
}

// ---- the review tools a rule runs ---------------------------------------------------------------

/// The tools an act runs, where it runs review tools.
pub fn review_picks(act: &RuleAct) -> Option<&[RuleReviewTool]> {
    match act {
        RuleAct::RunReviewTools { tools, .. } => Some(tools),
        _ => None,
    }
}

/// The act's spend cap, where it runs review tools: an edit to its tools keeps it.
pub fn review_cap(act: &RuleAct) -> Option<u32> {
    match act {
        RuleAct::RunReviewTools { cap_cents, .. } => *cap_cents,
        _ => None,
    }
}

/// What one narrowing entry is: a workflow, files or a feature.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Narrows {
    Workflow,
    Files,
    Feature,
}

/// Each entry that narrows a tool, in the order the chips are drawn: its workflows, then its files, then its features. The
/// entry, and how its chip says it.
pub fn narrowing_chips(vocab: &Vocab, only: &RuleNarrowing) -> Vec<(Narrows, String, String)> {
    let workflows = only.workflows.iter().map(|id| (Narrows::Workflow, id.clone(), format!("follows {}", vocab.workflows.iter().find(|(one, _)| one == id).map_or_else(|| spoken(id), |(_, name)| name.clone()))));
    let files = only.paths.iter().map(|glob| (Narrows::Files, glob.clone(), format!("changes {glob}")));
    let features = only.features.iter().map(|slug| (Narrows::Feature, slug.clone(), format!("touches feature {slug}")));
    workflows.chain(files).chain(features).collect()
}

/// How many chips a tool's narrowing is drawn as.
pub fn narrowing_count(only: &RuleNarrowing) -> usize {
    only.workflows.len() + only.paths.len() + only.features.len()
}

/// The act with `tools` and `cap_cents`, or none where the last was taken out: a rule that runs review tools runs at
/// least one.
fn with_picks(tools: Vec<RuleReviewTool>, cap_cents: Option<u32>) -> Option<RuleAct> {
    (!tools.is_empty()).then_some(RuleAct::RunReviewTools { tools, cap_cents })
}

/// The act with the tool at `at` taken out. None where it was the last.
pub fn without_tool(picks: &[RuleReviewTool], cap_cents: Option<u32>, at: usize) -> Option<RuleAct> {
    let mut tools = picks.to_vec();
    if at < tools.len() {
        tools.remove(at);
    }
    with_picks(tools, cap_cents)
}

/// The act with the `n`th entry of the tool at `at`'s narrowing taken out, in the order `narrowing_chips` lists them.
pub fn without_narrowing(picks: &[RuleReviewTool], cap_cents: Option<u32>, at: usize, n: usize) -> Option<RuleAct> {
    let mut tools = picks.to_vec();
    let only = &mut tools.get_mut(at)?.only;
    let (workflows, files) = (only.workflows.len(), only.paths.len());
    if n < workflows {
        only.workflows.remove(n);
    } else if n < workflows + files {
        only.paths.remove(n - workflows);
    } else if n - workflows - files < only.features.len() {
        only.features.remove(n - workflows - files);
    }
    with_picks(tools, cap_cents)
}

/// What Add tool offers: each tool the repository has that the rule does not run yet, which adds it with no narrowing.
pub fn add_tool_options(vocab: &Vocab, picks: &[RuleReviewTool], cap_cents: Option<u32>) -> Vec<Opt> {
    vocab
        .review_tools
        .iter()
        .filter(|(id, _)| !picks.iter().any(|one| one.id == *id))
        .map(|(id, name)| {
            let mut tools = picks.to_vec();
            tools.push(RuleReviewTool { id: id.clone(), only: RuleNarrowing::default(), on: ReviewTrigger::when_unsaid(), blocking: false, off: false, ask: false });
            set(name.clone(), Set::Act(RuleAct::RunReviewTools { tools, cap_cents }))
        })
        .collect()
}

/// What Add workflow, files or feature offers for the tool at `at`: a workflow to pick, and words for files and a feature.
pub fn add_narrowing_options(vocab: &Vocab, picks: &[RuleReviewTool], cap_cents: Option<u32>, at: usize) -> Vec<Opt> {
    let Some(held) = picks.get(at) else { return Vec::new() };
    let with = |change: Rc<dyn Fn(&mut RuleNarrowing, String)>| {
        let picks = picks.to_vec();
        move |said: String| {
            let mut tools = picks.clone();
            let said = said.trim().to_string();
            if !said.is_empty() {
                change(&mut tools[at].only, said);
            }
            Set::Act(RuleAct::RunReviewTools { tools, cap_cents })
        }
    };
    let mut out = Vec::new();
    let workflows: Vec<Opt> = vocab
        .workflows
        .iter()
        .filter(|(id, _)| !held.only.workflows.contains(id))
        .map(|(id, name)| {
            let make = with(Rc::new(|only, said| only.workflows.push(said)));
            set(name.clone(), make(id.clone()))
        })
        .collect();
    if !workflows.is_empty() {
        out.push(opt("Workflow", Next::More(workflows)));
    }
    out.push(opt("Files", Next::Files));
    out.push(opt("Feature", Next::Words { name: "Feature", make: Rc::new(with(Rc::new(|only, said| only.features.push(said)))) }));
    out
}

// ---- the judges a rule runs ---------------------------------------------------------------------

/// The judges an act runs, where it runs judges.
pub fn judge_picks(act: &RuleAct) -> Option<&[String]> {
    match act {
        RuleAct::RunJudges { judges } => Some(judges),
        _ => None,
    }
}

/// The act with the judge at `at` taken out. None where it was the last: a rule that runs judges runs at least one.
pub fn without_judge(picks: &[String], at: usize) -> Option<RuleAct> {
    let mut judges = picks.to_vec();
    if at < judges.len() {
        judges.remove(at);
    }
    (!judges.is_empty()).then_some(RuleAct::RunJudges { judges })
}

/// What + Judge offers: each judge type the project sees that the act does not run yet.
pub fn add_judge_options(vocab: &Vocab, picks: &[String]) -> Vec<Opt> {
    vocab
        .judges
        .iter()
        .filter(|(id, _)| !picks.contains(id))
        .map(|(id, name)| {
            let mut judges = picks.to_vec();
            judges.push(id.clone());
            set(name.clone(), Set::Act(RuleAct::RunJudges { judges }))
        })
        .collect()
}

// ---- the files a condition or a tool picks --------------------------------------------------------

/// What one line of a file list is, as its chip draws it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileKind {
    Folder,
    File,
    Except,
}

/// A file list line as a chip: what it is, and the words the chip says. An except line reads `except <path>`.
pub fn file_chip(line: &str) -> (FileKind, String) {
    match line.strip_prefix('!') {
        Some(path) => (FileKind::Except, format!("except {path}")),
        None if line.ends_with('/') => (FileKind::Folder, line.to_string()),
        None => (FileKind::File, line.to_string()),
    }
}

/// The lines with `line` added at the end, once.
pub fn with_line(lines: &[String], line: &str) -> Vec<String> {
    let mut out = lines.to_vec();
    let line = line.trim();
    if !line.is_empty() && !out.iter().any(|one| one == line) {
        out.push(line.to_string());
    }
    out
}

/// The lines with the one at `at` taken out.
pub fn without_line(lines: &[String], at: usize) -> Vec<String> {
    let mut out = lines.to_vec();
    if at < out.len() {
        out.remove(at);
    }
    out
}

/// How a rule's file list reads as the line under a judge's name: the first lines joined by `, `, an except line as
/// `except <path>`, and `, …` where more follow.
pub fn only_when_said(lines: &[String]) -> Option<String> {
    const FIRST: usize = 3;
    if lines.is_empty() {
        return None;
    }
    let first: Vec<String> = lines.iter().take(FIRST).map(|line| match line.strip_prefix('!') {
        Some(path) => format!("except {path}"),
        None => line.clone(),
    }).collect();
    let more = if lines.len() > FIRST { ", \u{2026}" } else { "" };
    Some(format!("Only when the PR changes {}{more}", first.join(", ")))
}

/// The file lines of a condition, where it is one that picks files.
pub fn files_of(condition: &RuleCondition) -> Option<&[String]> {
    match condition {
        RuleCondition::ChangesFiles { files } => Some(files),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vocab() -> Vocab {
        Vocab { judges: vec![("adversarial".into(), "Adversarial".into()), ("system-design".into(), "System design".into()), ("api-review".into(), "API review".into())], ..Vocab::default() }
    }

    #[test]
    fn a_folder_a_file_and_an_exception_each_read_as_their_own_chip() {
        assert_eq!(file_chip("db/migrations/"), (FileKind::Folder, "db/migrations/".to_string()));
        assert_eq!(file_chip("db/schema.sql"), (FileKind::File, "db/schema.sql".to_string()));
        assert_eq!(file_chip("*.sql"), (FileKind::File, "*.sql".to_string()));
        assert_eq!(file_chip("!db/migrations/README.md"), (FileKind::Except, "except db/migrations/README.md".to_string()));
    }

    #[test]
    fn a_line_is_added_once_and_taken_out_by_its_place() {
        let lines = vec!["db/".to_string()];
        let more = with_line(&lines, "  *.sql ");
        assert_eq!(more, ["db/", "*.sql"]);
        assert_eq!(with_line(&more, "*.sql"), more);
        assert_eq!(with_line(&more, "   "), more);
        assert_eq!(without_line(&more, 0), ["*.sql"]);
        assert_eq!(without_line(&more, 9), more);
    }

    #[test]
    fn the_line_under_a_judge_joins_the_first_lines_and_says_except_for_an_exception() {
        assert_eq!(only_when_said(&[]), None);
        assert_eq!(only_when_said(&["db/migrations/".into()]).as_deref(), Some("Only when the PR changes db/migrations/"));
        assert_eq!(only_when_said(&["db/".into(), "!db/seeds.sql".into()]).as_deref(), Some("Only when the PR changes db/, except db/seeds.sql"));
    }

    #[test]
    fn run_judges_lists_the_judge_types_and_the_act_says_each_by_name() {
        let options = act_options(&vocab(), None);
        let run = options.iter().find(|one| one.label == "Run judges").expect("Run judges is offered");
        let Next::More(judges) = &run.next else { panic!("a list of judges") };
        assert_eq!(judges.iter().map(|one| one.label.as_str()).collect::<Vec<_>>(), ["Adversarial", "System design", "API review"]);
        let act = RuleAct::RunJudges { judges: vec!["system-design".into(), "api-review".into()] };
        assert_eq!(act_phrase(&vocab(), &act), "run judges System design, API review");
        assert_eq!(kind_of(&act), "run_judges");
    }

    #[test]
    fn a_judge_not_run_yet_is_offered_to_add_and_the_last_one_cannot_be_taken_out() {
        let added = add_judge_options(&vocab(), &["system-design".to_string()]);
        assert_eq!(added.iter().map(|one| one.label.as_str()).collect::<Vec<_>>(), ["Adversarial", "API review"]);
        let Next::Set(Set::Act(RuleAct::RunJudges { judges })) = &added[0].next else { panic!("sets the act") };
        assert_eq!(judges, &["system-design", "adversarial"]);
        assert_eq!(without_judge(&["a".into(), "b".into()], 0), Some(RuleAct::RunJudges { judges: vec!["b".into()] }));
        assert_eq!(without_judge(&["a".into()], 0), None);
    }

    #[test]
    fn the_if_menu_offers_files_and_the_condition_starts_with_no_line() {
        let options = condition_options(&vocab());
        let files = options.iter().find(|one| one.label == "The pull request changes files").expect("offered");
        assert!(matches!(&files.next, Next::Set(Set::Condition(RuleCondition::ChangesFiles { files })) if files.is_empty()));
    }

    #[test]
    fn a_review_tool_s_files_narrowing_opens_the_picker_and_not_a_words_box() {
        let picks = vec![RuleReviewTool { id: "risks".into(), only: RuleNarrowing::default(), on: ReviewTrigger::when_unsaid(), blocking: false, off: false, ask: false }];
        let options = add_narrowing_options(&vocab(), &picks, None, 0);
        assert!(matches!(options.iter().find(|one| one.label == "Files").map(|one| &one.next), Some(Next::Files)));
    }
}
