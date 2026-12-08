//! What Fleet holds, as a proposal may name it: the workflows, the Manifests
//! and the models.
//!
//! # Three shapes, because a composer had none
//!
//! Bridge's create form offered a text field for `workflow_id` and another for
//! `owner_manifest_id`, and the comment above it said why: nothing served
//! either, so the form fell back to whatever ids were already on the Board and
//! a typed one otherwise. A pasted id is an id nothing checked — a proposal
//! naming a workflow that does not exist was accepted, stored, and shown on the
//! board claiming a workflow Fleet had never heard of.
//!
//! Fleet now refuses that at creation. These three exist so a person is not
//! guessing at a value the other end will refuse: a picker offers what Fleet
//! holds, and what Fleet holds is what it will accept.
//!
//! # None of them carries a name a Manifest does not have
//!
//! [`ManifestSummary`] has no `name`, because `armada.yml` has no key for one —
//! `version`, `id`, `checks` and `commands` are the whole schema and every
//! other key is refused. It carries the **repository** it was read from
//! instead, which is a fact rather than an invention. What a Manifest should be
//! called, and where that name would come from, is a schema decision and is
//! reported rather than decided here.

use serde::{Deserialize, Serialize};

use crate::checks::{DeclaredCheck, DeclaredJudge};
use crate::enums::AdvanceGate;
use crate::ids::{ManifestId, StepId, WorkflowId};
use crate::workflow_versions::BasedOn;

/// One step of a workflow, as the definition declares it.
///
/// **This is the one place a step's Checks are read from**, and `get_job`
/// answers from the same values rather than a second copy on the Job. A
/// declaration stored twice is a registry that drifts; the Job's frozen rows
/// carry where a step *got to*, which is a different fact with a different
/// authority.
///
/// **The same declarations [`StepDetail`](crate::StepDetail) carries** — the
/// Checks, what the step asks the Judge, and what it takes to advance — in the
/// same shapes. What a person approves before a dispatch and what the rail
/// shows during one are one sentence read at two moments, so a second
/// vocabulary for the earlier one would be two spellings of one declaration.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkflowStep {
    pub step_id: StepId,
    /// What a person reads. **Never absent and never blank** — the id stands in
    /// where the definition declares no label, for the reason
    /// [`StepDetail::label`](crate::StepDetail::label) does the same.
    pub label: String,
    /// The Checks the step declares, in the order it declares them.
    ///
    /// **Empty is the sentence "this step declares no check."** A WorkflowDef
    /// may write `mechanical_checks: []` or leave the key out and the two mean
    /// the same thing, so the wire spells it one way — always a list, never
    /// absent — and a reader never has to infer an ungated step from a gap.
    pub checks: Vec<DeclaredCheck>,
    /// What the step asks of the Judge, in the order it asks it. Counts and
    /// panel sizes; **the questions themselves do not cross**, which is
    /// [`DeclaredJudge`]'s own rule and not a second one here.
    ///
    /// **Empty is "the Judge is never called on this step"**, which is most
    /// steps — and it is a sentence rather than a gap for the reason `checks`
    /// is. Absent has no meaning on this shape: a workflow Fleet is serving is
    /// a workflow Fleet holds, so there is no "cannot say" to spell, which is
    /// what the same field on [`StepDetail`](crate::StepDetail) is optional for.
    ///
    /// **An inert entry does not cross**, on the same ground the rail's does:
    /// the domain spells a disabled judge check and an absent one identically,
    /// so an entry that asks nothing and looks for nothing would make a step
    /// preview as judged when no Judge will be called.
    pub judge_checks: Vec<DeclaredJudge>,
    /// What it takes to advance past this step.
    ///
    /// **This is the whole of what a preview was missing.** A workflow that
    /// will stop and wait for a person at `handoff` is what somebody is
    /// agreeing to when they approve the dispatch, and it previewed as a step
    /// with nothing on it — the same defect the rail had, one moment earlier
    /// and on the surface where the decision is actually taken.
    pub advance_gate: AdvanceGate,
    /// Whether this is the step the workflow sends the work out on.
    ///
    /// **At most one step of a workflow says yes** — `crates/config/src/
    /// workflow.rs` refuses a definition declaring two — so a picker can say
    /// "this workflow never opens a pull request" the moment a person is
    /// looking at it, the same sentence [`StepDetail::delivers`]
    /// (`crate::StepDetail::delivers`) lets a rail say once a Job is running.
    /// `false` on every step of a workflow that delivers nothing.
    #[serde(default)]
    pub delivers: bool,
    /// Checks declared `runs_at: handoff` that this step's gate leaves to a
    /// later step, by name. [`StepDetail`](crate::StepDetail)'s own field,
    /// before a dispatch. Since 13.48, #849.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub held_for_handoff: Vec<String>,
    /// Where this step goes on a verdict that neither advances nor ends —
    /// the back edge, which `verdict_routing` alone declares. `None` on a step
    /// that sends the work nowhere, which is most steps. Since 14.3, #1149.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verdict_routing_target: Option<StepId>,
    /// How many times this step may be returned to before the Job escalates.
    /// **Present exactly where [`verdict_routing_target`](Self::verdict_routing_target)
    /// is** — a target with no cap could not stop, and a cap on a step that
    /// routes nowhere would answer a question a preview never asks. Since
    /// 14.3, #1149.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub iteration_cap: Option<u32>,
    /// Which phase of the run the step is in: its own declaration, or
    /// delivery where it delivers and the work otherwise. **Resolved by
    /// Fleet**, so the fallback is spelled once. Since 23.19.
    pub phase: StepPhase,
    /// What the step does for the Job, a line or two for a person deciding
    /// whether to approve it. Absent where the workflow wrote none. Since 23.31.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
}

/// Which part of a Job's run a step belongs to, in the order a Job meets them.
/// **Read as opaque** by Bridge, which lays a lane per value. Since 23.19.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepPhase {
    Setup,
    Work,
    Delivery,
}

impl From<core_model::StepPhase> for StepPhase {
    fn from(phase: core_model::StepPhase) -> StepPhase {
        match phase {
            core_model::StepPhase::Setup => StepPhase::Setup,
            core_model::StepPhase::Work => StepPhase::Work,
            core_model::StepPhase::Delivery => StepPhase::Delivery,
        }
    }
}

/// What a workflow ends in, which the Job view's Landing draws. A Mod Job is
/// not one of these: Bridge reads `SessionRecord.mod`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Lands {
    PullRequest,
    Report,
    Spike,
    Document,
}

impl From<core_model::Lands> for Lands {
    fn from(lands: core_model::Lands) -> Lands {
        match lands {
            core_model::Lands::PullRequest => Lands::PullRequest,
            core_model::Lands::Report => Lands::Report,
            core_model::Lands::Spike => Lands::Spike,
            core_model::Lands::Document => Lands::Document,
        }
    }
}

/// One workflow Fleet holds, as a picker offers it.
///
/// The steps are what each one declares rather than the whole definition: a
/// composer needs the count and the words to say "4 steps, ending at close",
/// and what each step will gate on before anybody approves it. The evidence
/// types are still `get_job`'s business.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkflowSummary {
    /// What a proposal's `workflow_id` must name. **The only value Fleet
    /// accepts** — anything else is refused at creation.
    pub id: WorkflowId,
    /// What a person reads. Distinct from the id so a rename does not dangle
    /// the Jobs that ran under the old word.
    pub name: String,
    pub version: u32,
    /// The steps, in order. Order is the semantics; there is no ordinal field.
    pub steps: Vec<WorkflowStep>,
    /// The `armada.yml` this workflow's Checks resolved against. Holding a
    /// resolved workflow means every Check its steps name was declared there.
    pub manifest_id: ManifestId,
    /// Where the definition came from: `armada`, `kit`, `repository` or `project`. Empty from a Fleet
    /// older than the field.
    #[serde(default)]
    pub source: String,
    /// The project whose copy this is, where `source` is `project`. **Absent otherwise.**
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    /// The definition's `for_requests` line: the one sentence saying what kind of request this
    /// workflow is for, which the proposer reads when it picks one. **Absent where the
    /// definition declares none**, and from a Fleet older than 21.1. Since 21.1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub for_requests: Option<String>,
    /// What the workflow ends in: its own `lands`, or `pull_request` where a
    /// step delivers and `document` otherwise. **Resolved by Fleet**, so the
    /// fallback is spelled once.
    pub lands: Lands,
    /// The file this definition was read from, as Fleet read it: a path, or a
    /// bracketed name where Armada carries it. Empty from a Fleet older than
    /// 23.33.
    #[serde(default)]
    pub file: String,
    /// **The definitions of this id a more specific place replaced**, one per
    /// place, so a list can draw each as a row of its own beside the one that
    /// runs. Absent where nothing is replaced. Since 23.33.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub overrides: Vec<OverriddenWorkflow>,
    /// `repository` where this is Kit's or a project's and hides a repository definition of the
    /// same id that says something else, so a list can mark it. **Absent where
    /// the two are the same**, or nothing is hidden.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hides: Option<String>,
    /// What this copy of one of Armada's workflows began from. **Absent** on Armada's own and on a copy made before Fleet kept
    /// it, which is never guessed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub based_on: Option<BasedOn>,
    /// This is a copy with a `based_on`, and Armada's carried text of the id is no longer that text: Armada shipped a new
    /// version of it. **Absent where false.**
    #[serde(default, skip_serializing_if = "is_false")]
    pub armada_changed: bool,
}

/// A definition of a workflow id that a more specific place replaced (protocol
/// 23.33). It does not run; it can still be read with `get_workflow`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OverriddenWorkflow {
    /// `armada`, `repository` or `kit`; a project's own is never replaced.
    pub source: String,
    /// The definition's file, as Fleet read it.
    pub file: String,
    /// The project whose copy this is, where `source` is `project`. Never, today, since a project's is
    /// not replaced; here so a copy is named the way every other read names one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
}

/// One definition as `get_workflow` answers it (protocol 23.33): the file's
/// text, in the shape `save_workflow` takes back.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkflowDefinition {
    pub workflow_id: WorkflowId,
    /// `armada`, `kit`, `repository` or `project`.
    pub source: String,
    /// The project whose copy this is, where `source` is `project`. **Absent otherwise.**
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    /// The file as Fleet read it.
    pub file: String,
    /// The definition whole, as the file holds it. **Text, not a tree**, so what
    /// an editor changes and sends to `save_workflow` is the same string.
    pub definition: String,
    /// The place whose definition of this id runs instead, where this one is
    /// replaced. Absent where this is the one that runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overridden_by: Option<String>,
    /// What this copy began from, as on `WorkflowSummary`. **Absent** on Armada's own, on a copy with no base, and on the
    /// base itself, which is `source: "base"` and whose own `version` and `hash` are here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub based_on: Option<BasedOn>,
}

/// A definition this Fleet runs without, and why. #425: named only in
/// Fleet's log before, where a person picking a workflow never looks.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeftOutWorkflow {
    /// Absent where the file did not parse far enough to say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<WorkflowId>,
    /// `armada`, `kit`, `repository` or `project`. A repository's own is left out the way
    /// Kit's is; before 23.33 one that did not fit refused Fleet's start.
    pub source: String,
    /// The project whose copy this is, where `source` is `project` and the file is one project's.
    /// **Absent where two projects' files of one id were left out together**: `said` names both.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    /// The definition's file, as Fleet read it.
    pub file: String,
    /// The whole sentence Fleet prints at start, rendered and never matched on.
    pub said: String,
    /// Whose definition of the same id runs instead, where one does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instead: Option<String>,
}

/// Where a saved workflow definition lives (protocol 23.28).
///
/// **Yours first, then narrower**, so a repository runs, for each workflow id, the first of: a project it
/// belongs to, Kit's, its own, and Armada's (`docs/concepts/workflow.md`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkflowScope {
    /// `<repository>/.armada/workflows/`: this repository's own, which Kit's and a project's beat by id
    /// and which beats Armada's.
    Repository,
    /// `~/.armada/workflows/`: every repository on this machine. Beats the repository's own.
    Kit,
    /// `~/.armada/workflows/projects/<id>/`: one project's, for each repository it holds. Beats Kit's.
    /// Serialized as `{"project":{"id":"…"}}`, where the other two are bare words.
    Project { id: String },
}

impl WorkflowScope {
    /// The word `LeftOutWorkflow.source` and `WorkflowSummary.source` use for this place.
    pub fn as_wire(&self) -> &'static str {
        match self {
            WorkflowScope::Repository => "repository",
            WorkflowScope::Kit => "kit",
            WorkflowScope::Project { .. } => "project",
        }
    }

    /// The project this is for, where it is one's.
    pub fn project(&self) -> Option<&str> {
        match self {
            WorkflowScope::Project { id } => Some(id),
            _ => None,
        }
    }
}

/// `save_workflow`'s body (protocol 23.28): one definition, and where it goes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveWorkflow {
    pub scope: WorkflowScope,
    /// The definition, whole, as JSON text. What `workflow_id` names is the
    /// file's name, so nothing else says where in the scope it goes.
    pub definition: String,
    /// **Required to replace a definition that is already there.** Absent is
    /// `false`, and a save that would replace one is refused without it, so
    /// replacing is something a caller says rather than something that happens.
    #[serde(default)]
    pub overwrite: bool,
}

/// What `save_workflow` wrote.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkflowSaved {
    pub workflow_id: WorkflowId,
    pub scope: WorkflowScope,
    /// The file as written, absolute.
    pub file: String,
    /// Whether a definition of this id was there and is now replaced.
    pub replaced: bool,
    /// Whose definition of this id runs in this repository now: `armada`, `kit`,
    /// `repository` or `project`. Not the scope's where a narrower place holds the id
    /// too. Absent where none does, which a definition that was checked does
    /// not reach.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runs_from: Option<String>,
}

/// One Manifest Fleet holds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManifestSummary {
    /// What a proposal's `owner_manifest_id` must name.
    pub id: ManifestId,
    /// The repository the Manifest was read from — its directory's own name.
    ///
    /// **Not a name the Manifest declares**, because it declares none. This is
    /// the most useful true thing available: a person reading a Job wants to
    /// know which project it runs against, and a ULID does not say.
    pub repository: String,
    /// The absolute path of the `armada.yml`, for the case where two
    /// repositories share a directory name.
    pub path: String,
    /// Where this repository's Job records live: a Judge's brief, a Drone's
    /// transcript, a Job's log, a Check's output, a kept deliverable. **Never
    /// under `path`'s directory.** `crate::checks::CheckRun::output_path`,
    /// `Judged::brief_path` and `KeptDeliverable::path` are relative to this,
    /// not to the repository — Fleet moved these off the checkout entirely,
    /// into a folder of its own per repository, so a Bridge that still joined
    /// them onto `path`'s parent would open nothing. Absolute, on
    /// `ManifestSummary::path`'s own ground: two processes on one machine
    /// agreeing where a file is, never written down, so `$HOME` appearing
    /// here is not the leak `fleet::redaction` refuses elsewhere.
    pub records_root: String,
    pub version: u32,
    /// The Checks it declares, by name. What gates a Job here.
    pub checks: Vec<String>,
    /// `never`, `checks-pass` or `always`, as `armada.yml` writes it. Empty
    /// from a Fleet older than the field.
    #[serde(default)]
    pub auto_merge: String,
    /// `human_always` or `auto_if_judge_passes`, for
    /// [`auto_merge`](ManifestSummary::auto_merge)'s reasons.
    #[serde(default)]
    pub review_gate: String,
    /// What a person's own `armada.yml` for this repository, kept in Kit, did to it. **Absent
    /// where Kit holds none.**
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kit: Option<ManifestFromKit>,
    /// The `armada.yml` says `connectors: false`: Jobs here start without the person's connectors
    /// unless the person's own switch for the repository says otherwise. Absent where it says
    /// nothing or `true`.
    #[serde(default, skip_serializing_if = "is_false")]
    pub connectors_off: bool,
}

/// A person's own `armada.yml` for a repository, kept in Kit as `manifests/<owner--name>.yml`.
/// `docs/concepts/manifest.md`, *Kit's copy*.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManifestFromKit {
    /// Kit's file, absolute.
    pub file: String,
    /// The repository has no `armada.yml`, and Kit's is the Manifest.
    #[serde(default, skip_serializing_if = "is_false")]
    pub whole: bool,
    /// The Checks and Commands read from Kit's file, in the order it writes them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub names: Vec<ManifestKitName>,
    /// Names Kit's file holds that the repository does not declare. **Always empty now**: such a name
    /// is in `names` with `added`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub not_read: Vec<ManifestKitName>,
    /// Kit's file would not merge, and the repository's own stands: the sentence that says why.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left_out: Option<String>,
}

/// One Check or Command a person's own `armada.yml` supplied.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManifestKitName {
    /// `check` or `command`.
    pub kind: String,
    pub name: String,
    /// The repository declares this name and says something else for it, which Kit's hides.
    /// Absent where the two are the same.
    #[serde(default, skip_serializing_if = "is_false")]
    pub hides: bool,
    /// The repository declares no such name, and Kit's added it. Absent otherwise.
    #[serde(default, skip_serializing_if = "is_false")]
    pub added: bool,
    /// Whether a Check is part of a gate: on an added Check, and on each Check of a copy that is the
    /// whole Manifest. Absent on a Command and on a Check that replaces the repository's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gates: Option<bool>,
}

/// The models a Job may name, and the one it gets when it names none.
///
/// **The models are the harness's own**, asked of it once Fleet has started and again
/// when a caller asks fresh; until it has answered, or where it cannot, they are the
/// built-in names and `read` says why. `models` is the ones switched on (`models.roster`,
/// absent meaning all), and `offered` is every one with its facts and its switch.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelChoices {
    /// Every model a proposal may name, in the order a picker offers them.
    pub models: Vec<String>,
    /// The one a proposal that names none is given: `models.default` as it stands
    /// when asked. Always a member of `models`, so a picker can select it
    /// without a lookup that can miss.
    pub default: String,
    /// The one a Session that names none starts on: `models.session` as it stands
    /// when asked. Always a member of `models`. Required: Bridge and Fleet ship together.
    pub session: String,
    /// The agent harnesses a Drone may run under, in the harness's own name.
    /// **One today.** A step's tuning naming any other is refused, naming
    /// these. Absent from a Fleet before 23.23. Since 23.23.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub harnesses: Vec<String>,
    /// Every model the harness offers by an alias, each with its own facts and whether
    /// Jobs may use it. **The rows a Models page draws**; `models` is the ones that are `on`.
    /// Where the harness could not be read these are the built-in names, bare, and
    /// [`read`](ModelChoices::read) says why.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub offered: Vec<OfferedModel>,
    /// Whether `offered` was read from the harness, or is the built-in names.
    #[serde(default)]
    pub read: ModelsRead,
    /// Every agent CLI a Job may run on, the machine's own first, each with its models
    /// and whether this machine has it installed. Absent from a Fleet before 5 Dec 2026.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub runs_on: Vec<HarnessChoice>,
}

/// One agent CLI a Job may name in `StartSession::harness`, and the models it offers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HarnessChoice {
    /// What a Job names, and what a picker shows.
    pub name: String,
    /// Whether this machine can start it. A Job naming one that is not is refused.
    pub installed: bool,
    /// Whether it is `harness.agent`: what a Job naming none runs on.
    #[serde(default, skip_serializing_if = "is_false")]
    pub default: bool,
    /// The models it takes, by the name a Job gives `model`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub models: Vec<OfferedModel>,
    /// Whether `models` was read from the CLI, or is the built-in names.
    #[serde(default)]
    pub read: ModelsRead,
}

/// One model the harness offers, named without a version.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OfferedModel {
    /// What a Job names: the alias, with no version in it.
    pub name: String,
    /// The harness's label for it, version included. Empty where it was not read.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub display: String,
    /// The version the alias points at today, as the harness spells it. Empty where it was not read.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub version: String,
    /// The harness's own words for what it is for. Empty where it was not read.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// The efforts it takes, weakest first. Empty where it was not read or it takes none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub efforts: Vec<String>,
    /// Whether Jobs may use it: `models.roster` holds it, or holds nothing.
    pub on: bool,
}

/// Whether the models were asked of the harness. Tagged on `what`, as every kind in `get_kit_inventory` is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "what", rename_all = "snake_case")]
pub enum ModelsRead {
    /// The harness answered.
    Read,
    /// It was not asked yet, or could not answer. `why` is a sentence a person reads.
    NotRead { why: String },
}

impl Default for ModelsRead {
    /// Nothing has asked: what a Fleet from before the field says by saying nothing.
    fn default() -> ModelsRead {
        ModelsRead::NotRead { why: String::new() }
    }
}

fn is_false(value: &bool) -> bool {
    !*value
}
