//! A WorkflowDef, in the slice M1 reads.
//!
//! **A field nothing reads is a promise the file makes and the system does not
//! keep**, so this parser refuses one rather than ignoring it.
//! `hard_prerequisite`, `default_gate_policy`, `on_fail` and `on_gaming_flag`
//! are refused; `evidence_scope` and `declare_plan_at` are read, and
//! [`crate::scope`] holds the two keys inside that block that are not.
//!
//! **Three scopes, and each knows less than the one above it.** What is here
//! needs every step at once — the top-level keys, that no two steps share an
//! id, and that a routing edge names a step declared earlier. [`step`] needs
//! one step's keys at once, which is what its two disagreements are asked of.
//! [`mechanical`] needs one list entry and never sees a step. So the file rules
//! cannot be written a layer down, and neither layer down can reach up.
//!
//! **[`MechanicalCheck`] carries fewer variants than the schema has**;
//! `AdvanceGate` now carries every form of it, the `manifest_rule:` pair
//! included and unresolved. Each is an enum rather than a `String` so that
//! widening one is a compile error at every `match` reading it. A `String`
//! would widen silently. The two a Job freezes — `AdvanceGate` and
//! `EvidenceType` — are `core-model`'s, because the record carries them.
//!
//! **A workflow is its steps.** Any step may send the work back to an earlier
//! one through `verdict_routing`, which is the only place a back edge is
//! declared; there is no label to keep in step with it.

mod editing;
mod ends;
mod head;
mod mechanical;
pub(crate) mod step;

pub use editing::{edit_steps, EditFault, Edited, NewStep, StepEdit};
pub use ends::{names_no_lifecycle, EndFault, NamesNoLifecycle};
pub use head::{head_of, WorkflowHead};

pub(crate) use mechanical::artifact_target;
pub use mechanical::MechanicalCheck;
pub use step::Step;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use core_model::{EvidenceType, Lands, Ulid, WorkflowId};
use serde_yaml_ng::Value;

use crate::error::{BadReturn, Fault, LoadError, Refusal};
use crate::roster::Roster;
use crate::yaml::{self, Table};

/// The keys M1 reads at the top level of a WorkflowDef.
const TOP_LEVEL: &[&str] = &["version", "workflow_id", "name", "for_requests", "lands", "carries_no_code", "orchestrates", "steps"];

/// `lands`'s words, all carried.
const LANDS_CARRIED: &[(&str, Lands)] = &[
    ("pull_request", Lands::PullRequest),
    ("report", Lands::Report),
    ("spike", Lands::Spike),
    ("document", Lands::Document),
];
const LANDS_LEGAL: &[&str] = &["pull_request", "report", "spike", "document"];

/// A workflow definition, parsed and validated against nothing but itself.
///
/// **It is not dispatchable.** Its steps name Checks and this type has no way
/// to know whether those names resolve; [`crate::ResolvedWorkflow`] is the type
/// that has been checked against a Manifest, and it is the only one that can be
/// built from this.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkflowDef {
    path: PathBuf,
    id: WorkflowId,
    version: u32,
    name: String,
    for_requests: Option<String>,
    lands: Option<Lands>,
    carries_no_code: bool,
    orchestrates: bool,
    steps: Vec<Step>,
}

impl WorkflowDef {
    /// Read and validate a workflow definition.
    ///
    /// `roster` is what this machine can run a Drone as. See
    /// [`crate::Roster`] for why the list is a parameter rather than something
    /// this crate knows.
    pub fn load(path: &Path, roster: &Roster) -> Result<WorkflowDef, LoadError> {
        let text = std::fs::read_to_string(path).map_err(|cause| LoadError::Unreadable {
            path: path.to_path_buf(),
            cause,
        })?;
        WorkflowDef::parse(path, &text, roster)
    }

    /// Validate a definition already in hand. See [`crate::Manifest::parse`].
    pub fn parse(path: &Path, text: &str, roster: &Roster) -> Result<WorkflowDef, LoadError> {
        let root: Value = serde_yaml_ng::from_str(text).map_err(|cause| LoadError::NotYaml {
            path: path.to_path_buf(),
            cause,
        })?;
        let mut out = Vec::new();
        let parsed = read(path, &root, roster, &mut out);
        match parsed {
            Some(def) if out.is_empty() => Ok(def),
            _ => Err(LoadError::Refused {
                path: path.to_path_buf(),
                refusals: out,
            }),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The definition's own id — **`workflow_id`, the sixth key.**
    ///
    /// Added because a proposal names a `workflow_id` and until this key
    /// existed there was nothing to join that id to: a Job could be proposed
    /// against a workflow invented at the keyboard, stored, and shown on the
    /// board claiming a workflow Fleet had never heard of.
    ///
    /// **Not a new spelling.** `domain/workflow-samples/bug.json` — the
    /// designed definition, which is the authority on the schema — already
    /// carries `workflow_id` at the top level, valued with the slug `bug`. M1's
    /// reduced form simply did not read it. So this reads the key the schema
    /// has, with the value that schema gives it, rather than minting an id
    /// nothing else would agree with.
    pub fn id(&self) -> &WorkflowId {
        &self.id
    }

    pub fn version(&self) -> u32 {
        self.version
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// **What a person asks for when this is the workflow they want**, in their
    /// words rather than the steps'. `None` where the definition says nothing,
    /// which is legal and is most of them.
    ///
    /// Read by one caller, the Job proposer, which is shown each workflow's id,
    /// name and step labels. Those tell one workflow from its neighbours and
    /// say nothing about whether a request is this kind of work at all: `epic`
    /// runs milestones, and nothing in `epic — epic` or `Plan the wave ->
    /// Dispatch the wave` is a word a person asking for a milestone uses — so a
    /// proposer told to decline rather than guess declined. #424.
    ///
    /// **Optional because a required one gets written badly to get past the
    /// parser**, and because every definition written before it existed has to
    /// go on loading. Present and blank is refused: that is a key somebody
    /// started and did not finish, not a definition declaring nothing.
    pub fn for_requests(&self) -> Option<&str> {
        self.for_requests.as_deref()
    }

    /// What the workflow lands in: its own `lands`, or [`Lands::of`]'s
    /// reading of whether any step delivers.
    pub fn lands(&self) -> Lands {
        Lands::of(self.lands, self.steps.iter().any(Step::delivers))
    }

    /// Whether a Job on this workflow writes no code, so it is asked for no branch, slot, test, push,
    /// pull request or merge, and its commands run without a leased slot. **Absent is `false`**, so
    /// every definition written before the key existed goes on loading as it did.
    pub fn carries_no_code(&self) -> bool {
        self.carries_no_code
    }

    /// Whether a Job on this workflow orchestrates other Jobs from its start: Fleet keeps a sub project for it, with
    /// it as the orchestrator, and every Job it starts joins. **Absent is `false`.** Orchestrate declares it, and any
    /// workflow whose Job plans and dispatches other Jobs may.
    pub fn orchestrates(&self) -> bool {
        self.orchestrates
    }

    /// The steps, in file order. **Order is the semantics** — there is no
    /// `order` field, because an array already has one and two statements of
    /// the same thing can disagree.
    pub fn steps(&self) -> &[Step] {
        &self.steps
    }

    /// Whether `other` is this definition with the `instructions` of the step `step` rewritten and
    /// nothing else different: the same id, name, requests, landing, steps in the same order, and in
    /// every step but that one every field. **False where either lacks the step.**
    pub fn differs_only_in_words_of(&self, other: &WorkflowDef, step: &str) -> bool {
        let (Some(_), Some(theirs)) = (
            self.steps.iter().find(|one| one.id().as_str() == step),
            other.steps.iter().find(|one| one.id().as_str() == step),
        ) else {
            return false;
        };
        let told = WorkflowDef {
            path: other.path.clone(),
            steps: self.steps.iter().map(|one| if one.id().as_str() == step { one.told_words_of(theirs) } else { one.clone() }).collect(),
            ..self.clone()
        };
        told == *other
    }
}

fn read(path: &Path, root: &Value, roster: &Roster, out: &mut Vec<Refusal>) -> Option<WorkflowDef> {
    let mut top = Table::open("", root, out)?;

    let version = top
        .required("version", out)
        .and_then(|value| yaml::positive("version", value, out));
    let id = top
        .required("workflow_id", out)
        .and_then(|value| yaml::text("workflow_id", value, out));
    let name = top
        .required("name", out)
        .and_then(|value| yaml::text("name", value, out));
    let for_requests = top
        .optional("for_requests")
        .and_then(|value| yaml::text("for_requests", value, out));
    // **Absent reads off `delivers`, and a word outside the four is a
    // refusal**, so a misspelt landing is not drawn as its fallback.
    let lands = top.optional("lands").and_then(|value| {
        yaml::word("lands", value, LANDS_CARRIED, LANDS_LEGAL, LANDS_LEGAL, out)
    });

    let no_code_key = top.at("carries_no_code");
    let carries_no_code = match top.optional("carries_no_code") {
        None => Some(false),
        Some(value) => yaml::flag(&no_code_key, value, out),
    };
    let orchestrates_key = top.at("orchestrates");
    let orchestrates = match top.optional("orchestrates") {
        None => Some(false),
        Some(value) => yaml::flag(&orchestrates_key, value, out),
    };

    let items = top
        .required("steps", out)
        .and_then(|value| yaml::list("steps", value, out))
        .unwrap_or_default();
    // Paired with the file position each step came from, because a step that
    // failed to parse is dropped and the duplicate-id report below has to name
    // the line the author wrote rather than the index in a shortened list.
    let placed: Vec<(usize, Step)> = items
        .iter()
        .enumerate()
        .filter_map(|(n, (at, item))| Some((n, step::read(at, item, roster, out)?)))
        .collect();
    top.close(TOP_LEVEL, out);

    // Duplicate step ids, reported on the second occurrence and naming the
    // first. Every per-step counter in the system is keyed by this value, so
    // two steps sharing one id would share a retry budget and a verdict.
    let mut first_seen: BTreeMap<&str, usize> = BTreeMap::new();
    for (n, step) in &placed {
        match first_seen.get(step.id().as_str()) {
            Some(first_at) => out.push(Refusal::new(
                format!("steps[{n}].id"),
                Fault::DuplicateStepId {
                    first_at: *first_at,
                },
            )),
            None => {
                first_seen.insert(step.id().as_str(), *n);
            }
        }
    }
    // **A workflow delivers once, or not at all.** Which step sends the work
    // out is what the file declares; two steps declaring it would push the same
    // branch twice and leave a person at the gate with two pull requests and
    // nothing saying which one their answer is about. Reported on the second
    // and naming the first, which is `DuplicateStepId`'s shape and its reason.
    //
    // Zero is not refused, and is the whole point of the key: a workflow whose
    // every step declares `false` produces something that is read rather than
    // merged, and four of the nine shipped workflows are that.
    let mut delivers_at: Option<usize> = None;
    for (n, step) in &placed {
        if !step.delivers() {
            continue;
        }
        match delivers_at {
            Some(first_at) => out.push(Refusal::new(
                format!("steps[{n}].delivers"),
                Fault::TwoDeliveringSteps { first_at },
            )),
            None => delivers_at = Some(*n),
        }
    }

    // **A workflow holds one plan, or none.** A second step that records the
    // plan — whether its whole product is `plan` or it declares
    // `records_plan: true` beside another — would be a second record nothing
    // after either could tell from the first — `TwoDeliveringSteps`'s shape,
    // for the same reason: reported on the second and naming the first.
    //
    // **This is also where `follows_plan` is checked against position**,
    // rather than on the step alone: a step cannot know, by itself, whether
    // anything at or before it in the file records a plan. One pass answers
    // both ways `follows_plan` can still be wrong — on a step strictly
    // before the recording step, or in a workflow with no recording step at
    // all — because each is exactly "no step at this index or earlier
    // records the plan." **The recording step itself is no longer one of
    // them**: `first_at > *n` rather than `>=` is what lets `revert` both
    // record the plan and work it in the same step. `#1006`.
    let mut plan_at: Option<usize> = None;
    for (n, step) in &placed {
        // **Named at whichever key said so.** A step whose whole product is
        // `plan` is refused at that key, exactly as before this field
        // existed; a step that declared `records_plan: true` beside another
        // product is refused at that one instead.
        let plan_key = match step.evidence_type() == Some(EvidenceType::Plan) {
            true => Some(format!("steps[{n}].evidence.submitted.type")),
            false => step
                .records_plan()
                .then(|| format!("steps[{n}].records_plan")),
        };
        if let Some(plan_key) = plan_key {
            match plan_at {
                Some(first_at) => {
                    out.push(Refusal::new(plan_key, Fault::TwoPlanSteps { first_at }))
                }
                None => plan_at = Some(*n),
            }
        }
        if step.follows_plan() && plan_at.is_none_or(|first_at| first_at > *n) {
            out.push(Refusal::new(
                format!("steps[{n}].follows_plan"),
                Fault::FollowsPlanWithNoPlanStep,
            ));
        }
    }

    // **A routing edge has to name a step, and an earlier one.** Every other
    // name in this crate is resolved where it is written rather than at the
    // gate, for the reason `artifact_exists` gives: a step no Drone could pass
    // costs a worktree, a Drone and a retry budget to discover. A routing
    // target is the same name one layer up, and the layer that would otherwise
    // find it is a Job standing at a human gate with nowhere to go.
    //
    // The order is checked here rather than deferred to the step machine
    // because there is nothing there to defer to: the edge a return takes is
    // `advanced -> running`, and a step the Job has not reached has advanced
    // nothing. A step routing at itself is refused for the opposite reason —
    // that move exists and is spelled `retry_limit`, and the two counters are
    // two counters so a Drone that failed four times and a plan asked for a
    // fourth draft do not read alike.
    //
    // Read off the file for `yaml::any_holds`'s reason: a target step dropped
    // for its own unrelated fault is still a step the author wrote. The
    // position is the index in the document, which is what `steps[n]` in the
    // refusal already names.
    let declared = yaml::placed_values(&items, "id");
    for (n, step) in &placed {
        for (verdict, target) in step.verdict_routing() {
            let at = format!("steps[{n}].verdict_routing.{}", verdict.as_wire());
            let value = target.as_str().to_string();
            let found = declared
                .iter()
                .find(|(_, id)| *id == target.as_str())
                .map(|(at, _)| *at);
            let fault = match found {
                None => Fault::RoutesToNoSuchStep {
                    value,
                    declared: declared.iter().map(|(_, id)| (*id).to_string()).collect(),
                },
                Some(target_at) if target_at == *n => Fault::NotAReturn {
                    value,
                    why: BadReturn::Itself,
                },
                Some(target_at) if target_at > *n => Fault::NotAReturn {
                    value,
                    why: BadReturn::Ahead,
                },
                Some(_) => continue,
            };
            out.push(Refusal::new(at, fault));
        }
    }

    let steps: Vec<Step> = placed.iter().map(|(_, step)| step.clone()).collect();

    Some(WorkflowDef {
        path: path.to_path_buf(),
        id: WorkflowId::carried(Ulid::carried(id?)),
        version: version?,
        name: name?,
        for_requests,
        lands,
        carries_no_code: carries_no_code?,
        orchestrates: orchestrates?,
        steps,
    })
}
