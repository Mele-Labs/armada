//! `offer_preview` and `withdraw_preview`: a Job offers its branch for the owner's preview, and takes
//! the offer back. What Fleet does with an offer is `crate::previewing`.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::{Arc, OnceLock};

use api::Refusal;
use ipc::{
    CarSwitchedOff, OfferApproved, OfferPreview, PreviewOffered, PreviewState, PreviewStep, PreviewWithdrawn, SessionId, SwitchOffCar, WireError, WithdrawPreview,
    PICTURES_AT_MOST,
};
use store::{Holder, KeptApproved, KeptCard, KeptStep};

use crate::daemon::Fleet;
use crate::previewing::{base_ref_of, MAIN, READY};
use crate::repositories::Served;

const NO_BRANCH: &str = "fleet.preview_no_branch";
const BRANCH_UNKNOWN: &str = "fleet.preview_branch_unknown";
const NOT_AHEAD: &str = "fleet.preview_not_ahead";
const ABOUT_NEEDED: &str = "fleet.preview_about_needed";
const ABOUT_INVALID: &str = "fleet.preview_about_invalid";
const NOT_OFFERED: &str = "fleet.preview_not_offered";
const LOOK_INVALID: &str = "fleet.preview_look_invalid";
const STEPS_INVALID: &str = "fleet.preview_steps_invalid";
const STEP_ACT_UNKNOWN: &str = "fleet.preview_step_act_unknown";
const STEP_ACT_IN_SLOT: &str = "fleet.preview_step_act_in_slot";
const STEP_RUN_INVALID: &str = "fleet.preview_step_run_invalid";
const STEP_OPEN_INVALID: &str = "fleet.preview_step_open_invalid";
const STEP_SERVER_UNKNOWN: &str = "fleet.preview_step_server_unknown";
const STEP_REQUEST_UNKNOWN: &str = "fleet.preview_step_request_unknown";
const APPROVED_REVISION: &str = "fleet.preview_approved_revision_unknown";
const PICTURES_INVALID: &str = "fleet.preview_pictures_invalid";
const WORDS_INVALID: &str = "fleet.preview_words_invalid";

/// The most his quoted words say.
const WORDS_AT_MOST: usize = 2000;
/// What a picture may be, by its extension, as `get_repository_file` reads one.
const PICTURE_KINDS: [&str; 6] = ["png", "jpg", "jpeg", "gif", "webp", "svg"];

/// The most an `about` says.
const ABOUT_AT_MOST: usize = 120;
/// The most a `look` says.
const LOOK_AT_MOST: usize = 300;
/// The most steps a note has: Bridge binds the keys 1 to 9.
const STEPS_AT_MOST: usize = 9;
/// The most a step says.
const STEP_AT_MOST: usize = 120;
/// The most a `run` line is.
const RUN_AT_MOST: usize = 500;
/// The most features an offer names, each a slug as long as a slug is.
const FEATURES_AT_MOST: usize = 12;
const FEATURE_AT_MOST: usize = 80;
const FEATURES_INVALID: &str = "fleet.preview_feature_invalid";
/// The most tests a car names for the train's test lane, and the most a name is.
const TESTS_AT_MOST: usize = 50;
const TEST_AT_MOST: usize = 200;
const TESTS_INVALID: &str = "fleet.preview_tests_invalid";
const CAR_UNKNOWN: &str = "fleet.train_car_unknown";

/// What a Job is told when it offers a branch with no `look`.
fn look_wanted(branch: &str, in_slot: bool) -> String {
    let takes = match in_slot {
        true => "at most one of `run`, `open`, `server` or `request` that takes him there, which his Try it runs".to_string(),
        false => format!("the `act` id from {REGISTRY} that takes him there"),
    };
    format!(
        "Your offer of {branch} has no look, so his preview note says nothing on where to look. Offer it again with `look`, one line on what he should look at, and `steps`, each a `say` and {takes}. The preview-app skill has an example."
    )
}

/// Where the acts registry is, in the repository.
const REGISTRY: &str = "crates/core-model/domain/actions.toml";
/// The most of the registry read from a branch; it is well under this.
const REGISTRY_AT_MOST: usize = 4 << 20;

/// The ids of the acts registry, `crates/core-model/domain/actions.toml`, read once from the copy built in: each
/// `[actions.<id>]` header, read by line as the gate's `rules_actions` reads it.
fn act_ids() -> &'static BTreeSet<String> {
    static IDS: OnceLock<BTreeSet<String>> = OnceLock::new();
    IDS.get_or_init(|| act_ids_in(include_str!("../../../core-model/domain/actions.toml")))
}

fn act_ids_in(registry: &str) -> BTreeSet<String> {
    registry
        .lines()
        .filter_map(|line| line.trim().strip_prefix("[actions.")?.strip_suffix(']').map(str::to_string))
        .collect()
}

/// Whether `target` is an http or https address, or a file under the slot `cwd`: what a step's `open` may be.
pub(crate) fn opens_in(cwd: &str, target: &str) -> bool {
    if target.starts_with("http://") || target.starts_with("https://") {
        return !target.contains(char::is_whitespace);
    }
    let joined = if Path::new(target).is_absolute() { Path::new(target).to_path_buf() } else { Path::new(cwd).join(target) };
    match (std::fs::canonicalize(&joined), std::fs::canonicalize(cwd)) {
        (Ok(file), Ok(slot)) => file.is_file() && file.starts_with(slot),
        _ => false,
    }
}

impl Fleet {
    /// `offer_preview`: keep the Job's offer of a branch at the tip it stands at, and ask for a check.
    /// **The answer is that the check has begun**: what it found reaches the Job as a notice.
    ///
    /// **A Job of another repository than the one whose preview this Fleet builds offers into its own slot**: the
    /// tip is read in its checkout, there is no registry of acts to read, and the offer is `ready` at once, with
    /// no check and no Refresh. Its steps may carry no `act`.
    pub async fn preview_offered(self: &Arc<Self>, caller: Option<api::Caller>, offer: OfferPreview) -> Result<PreviewOffered, Refusal> {
        let id = self.waiting_session(caller, offer.session_id.as_ref())?;
        let manifest = self.store().lock().await.session(&id).ok().flatten().and_then(|session| session.manifest_id);
        let in_slot = self.runs_in_slot(manifest.as_deref());
        let place = self.preview_place().filter(|_| !in_slot);
        let served = match &place {
            Some((_, served)) => Some(served.clone()),
            None => manifest.as_deref().and_then(|manifest| self.served_named(Some(&ipc::ManifestId::carried(manifest))).ok()),
        };
        let held = self.preview_branch(&id, offer.branch.as_deref(), served.as_ref()).await?;
        let cwd = {
            let store = self.store().lock().await;
            let session = store
                .session(&id)
                .map_err(|why| self.ledger_fault(why))?
                .ok_or_else(|| self.hosted_refusal(NO_BRANCH, "a job Fleet knows"))?;
            if session.state == store::SessionState::Ended {
                return Err(self.closed(&id));
            }
            session.cwd
        };
        // A try in the slot is read where the Job works, which is its slot and not the folder it was started in.
        let cwd = match in_slot {
            true => self.job_dir(&id).await.unwrap_or(cwd),
            false => cwd,
        };
        let root = match &place {
            Some((checkout, _)) => checkout.clone(),
            None => std::path::PathBuf::from(&cwd),
        };
        let (tip, ahead, acts) = {
            let (root, branch, read_acts) = (root, held.clone(), place.is_some());
            // A Job that tries in its own slot is measured against its own repository's base; the preview's is `main`.
            let own = served.clone().filter(|_| in_slot);
            tokio::task::spawn_blocking(move || {
                let tip = adapters::branch_tip(&root.to_string_lossy(), &branch)?;
                let base = own.as_ref().map_or_else(|| MAIN.to_string(), |served| base_ref_of(&root, served));
                let ahead = !adapters::onto_base::is_ancestor(&root, &tip, &base);
                // The registry as the branch holds it, since that is the tree his preview build runs.
                let acts = read_acts
                    .then(|| adapters::territory::text_at(&root, &tip, REGISTRY, REGISTRY_AT_MOST).ok().flatten().filter(|read| !read.cut).map(|read| act_ids_in(&read.text)))
                    .flatten();
                Some((tip, ahead, acts))
            })
            .await
            .ok()
            .flatten()
            .ok_or_else(|| self.hosted_refusal(BRANCH_UNKNOWN, &format!("a branch this repository holds: {held} is not one")))?
        };
        if !ahead {
            return Err(self.hosted_refusal(NOT_AHEAD, &format!("a branch with commits main lacks: {held} has none past main")));
        }
        let about = self.preview_about(&id, &held, offer.about.as_deref()).await?;
        // The acts a step may name: the registry's at the tip. None where the try runs in the slot, which has none.
        let acts = place.is_some().then(|| acts.unwrap_or_else(|| act_ids().clone()));
        let (look, steps) = self.preview_note(&id, &held, &cwd, served.as_ref(), offer.look.as_deref(), offer.steps.as_deref(), acts.as_ref()).await?;
        let card = self.preview_card(&id, &held, &cwd, &offer).await?;
        let at = self.now().as_str().to_string();
        {
            let mut store = self.store().lock().await;
            store.keep_preview_offered(&id, &held, &tip, &about, look.as_deref(), &steps, &at).map_err(|why| self.ledger_fault(why))?;
            // Nothing checks it: it is ready as it stands.
            if in_slot {
                store.keep_preview_checked(&id, &held, &tip, READY, None, &[], &at).map_err(|why| self.ledger_fault(why))?;
            }
            store.keep_build_note_card(&held, &tip, &card).map_err(|why| self.ledger_fault(why))?;
            // The round of a preview stop in the Job's plan, which the plan card counts.
            crate::plan_keeping::round_offered(&mut store, &id).map_err(|why| self.ledger_fault(why))?;
        }
        // A car the lane has not seen, or whose tests the Job chose again, is queued for them.
        if !in_slot {
            let seen = self.store().lock().await.build_note_of(&held, &tip).ok().flatten().is_some_and(|note| note.lane.is_some());
            if !seen || offer.tests.is_some() {
                self.lane_asked(&id, &held, &tip).await;
            }
        }
        // An offer with nothing to look at leaves his preview note empty: the Job is asked for one.
        if look.is_none() {
            let _ = self.told_by_fleet(&id, &look_wanted(&held, in_slot), ipc::Notice::BuildMoved).await;
        }
        if !in_slot {
            self.preview_moved().await;
        }
        self.ready_cards_moved(&id).await;
        if !in_slot {
            self.preview_check_wanted();
        }
        Ok(PreviewOffered { branch: held, tip, state: if in_slot { PreviewState::Ready } else { PreviewState::Checking } })
    }

    /// `withdraw_preview`: take the Job's offer of a branch away and check the rest again.
    pub async fn preview_withdrawn(self: &Arc<Self>, caller: Option<api::Caller>, withdraw: WithdrawPreview) -> Result<PreviewWithdrawn, Refusal> {
        let id = self.waiting_session(caller, withdraw.session_id.as_ref())?;
        let manifest = self.store().lock().await.session(&id).ok().flatten().and_then(|session| session.manifest_id);
        let served = manifest.as_deref().and_then(|manifest| self.served_named(Some(&ipc::ManifestId::carried(manifest))).ok());
        let branch = self.preview_branch(&id, withdraw.branch.as_deref(), served.as_ref()).await?;
        let at = self.now().as_str().to_string();
        // The tip the running build holds the branch at, which the next refresh would otherwise carry forward. **A Job that
        // tries in its own slot has none**: the build is the preview repository's, and a branch of the same name there is
        // not this Job's, so its tip is never withdrawn from here.
        let held = match self.runs_in_slot(manifest.as_deref()) {
            true => None,
            false => self.preview_build().and_then(|(_, tips)| tips.get(&branch).cloned()),
        };
        let removed = self.offer_taken_back(&id, &branch, held, &at).await?;
        if !removed {
            return Err(Refusal::NotFound(WireError::raised(NOT_OFFERED, format!("{branch} is not on the preview list from this job"), self.run_id())));
        }
        self.preview_moved().await;
        self.ready_cards_moved(&id).await;
        self.preview_check_wanted();
        Ok(PreviewWithdrawn { branch })
    }

    /// Take the Job's offer of `branch` back: its card withdrawn, its open cards with it, and each tip it stood at,
    /// with `held`, the one the running build holds it at, kept withdrawn so the next build leaves it out. Whether
    /// there was an offer or a card to take.
    async fn offer_taken_back(&self, id: &str, branch: &str, held: Option<String>, at: &str) -> Result<bool, Refusal> {
        let mut store = self.store().lock().await;
        let offered = store.preview_offered_of(id, branch).map_err(|why| self.ledger_fault(why))?;
        // Its card says so: the note of the tip the offer stood at.
        if let Some(offered) = &offered {
            store.keep_build_note_withdrawn(branch, &offered.tip, at).map_err(|why| self.ledger_fault(why))?;
        }
        let removed = store.remove_preview_offered(id, branch).map_err(|why| self.ledger_fault(why))?;
        // A branch whose offer already left the list still holds its open cards: they are taken back too.
        let noted = store.keep_build_notes_withdrawn_of(id, branch, at).map_err(|why| self.ledger_fault(why))?;
        if removed || noted > 0 {
            for tip in offered.iter().map(|one| one.tip.clone()).chain(held) {
                store.keep_preview_withdrawn(branch, &tip, at).map_err(|why| self.ledger_fault(why))?;
            }
        }
        Ok(removed || noted > 0)
    }

    /// `switch_off_car`: the owner takes a car off the train, as its Job's `withdraw_preview` would, so the next build
    /// leaves it out, and its Job is told.
    pub async fn car_switched_off(self: &Arc<Self>, asked: SwitchOffCar) -> Result<CarSwitchedOff, Refusal> {
        let branch = asked.branch.trim().to_string();
        let offer = match self.train_on() {
            true => self.store().lock().await.preview_offered_all().map_err(|why| self.ledger_fault(why))?.into_iter().find(|one| one.branch == branch),
            false => None,
        };
        let Some(offer) = offer else {
            return Err(Refusal::NotFound(WireError::raised(CAR_UNKNOWN, format!("{branch} is not on the train"), self.run_id())));
        };
        let at = self.now().as_str().to_string();
        let held = self.preview_build().and_then(|(_, tips)| tips.get(&branch).cloned());
        self.offer_taken_back(&offer.session_id, &branch, held, &at).await?;
        self.lane_left(&branch);
        self.preview_moved().await;
        self.ready_cards_moved(&offer.session_id).await;
        self.preview_check_wanted();
        let said = format!("The owner switched {branch} off the train, so the next build leaves it out.");
        let _ = self.told_by_fleet(&offer.session_id, &said, ipc::Notice::BuildMoved).await;
        Ok(CarSwitchedOff { branch, session_id: SessionId::carried(offer.session_id.as_str()) })
    }

    /// The branch named, or the one branch the Job holds a slot on.
    async fn preview_branch(&self, id: &str, named: Option<&str>, served: Option<&Served>) -> Result<String, Refusal> {
        if let Some(named) = named.map(str::trim).filter(|named| !named.is_empty()) {
            return Ok(named.to_string());
        }
        let held = match served {
            Some(served) => crate::build_notices::branches_held(&*self.store().lock().await, served).remove(id).unwrap_or_default(),
            None => Default::default(),
        };
        let mut held = held.into_iter();
        match (held.next(), held.next()) {
            (Some(only), None) => Ok(only),
            (None, _) => Err(self.hosted_refusal(NO_BRANCH, "a branch to name in `branch`: this job holds none")),
            (Some(_), Some(_)) => Err(self.hosted_refusal(NO_BRANCH, "a branch to name in `branch`: this job holds more than one")),
        }
    }

    /// What to look at and the steps there: the ones given, checked, else the ones the last offer kept. **An empty
    /// `look` clears it and an empty list of steps clears them**; none given keeps.
    #[allow(clippy::too_many_arguments)]
    async fn preview_note(
        &self,
        id: &str,
        branch: &str,
        cwd: &str,
        served: Option<&Served>,
        look: Option<&str>,
        steps: Option<&[PreviewStep]>,
        acts: Option<&BTreeSet<String>>,
    ) -> Result<(Option<String>, Vec<KeptStep>), Refusal> {
        let look = match look.map(str::trim) {
            Some(look) if look.chars().count() > LOOK_AT_MOST || look.contains(['\n', '\r']) => {
                return Err(self.hosted_refusal(LOOK_INVALID, &format!("look as one line of at most {LOOK_AT_MOST} characters")));
            }
            given => given,
        };
        let given = match steps {
            Some(steps) => Some(self.preview_steps(id, cwd, served, steps, acts).await?),
            None => None,
        };
        let kept = self.store().lock().await.preview_offered_of(id, branch).map_err(|why| self.ledger_fault(why))?;
        let look = match look {
            Some(look) => Some(look.to_string()).filter(|look| !look.is_empty()),
            None => kept.as_ref().and_then(|one| one.look.clone()),
        };
        let steps = given.unwrap_or_else(|| kept.map(|one| one.steps).unwrap_or_default());
        Ok((look, steps))
    }

    /// `steps` as kept, or the refusal naming what is wrong with them. `acts` are the registry's ids at the offered
    /// tip, and none where the try runs in the Job's slot, which has no acts. **A step does at most one thing**:
    /// `act`, `run`, `open`, `server` or `request`, and each is checked as it will be used.
    async fn preview_steps(&self, id: &str, cwd: &str, served: Option<&Served>, steps: &[PreviewStep], acts: Option<&BTreeSet<String>>) -> Result<Vec<KeptStep>, Refusal> {
        if steps.len() > STEPS_AT_MOST {
            return Err(self.hosted_refusal(STEPS_INVALID, &format!("at most {STEPS_AT_MOST} steps: {} were given", steps.len())));
        }
        let mut kept = Vec::new();
        for (at, step) in steps.iter().enumerate() {
            let number = at + 1;
            let say = step.say.trim();
            if say.is_empty() || say.chars().count() > STEP_AT_MOST || say.contains(['\n', '\r']) {
                return Err(self.hosted_refusal(STEPS_INVALID, &format!("step {number} with a `say` of one line of at most {STEP_AT_MOST} characters")));
            }
            let given = |value: &Option<String>| value.as_deref().map(str::trim).filter(|value| !value.is_empty()).map(str::to_string);
            let (act, run, open, server, request) = (given(&step.act), given(&step.run), given(&step.open), given(&step.server), given(&step.request));
            let named: Vec<&str> =
                [("act", &act), ("run", &run), ("open", &open), ("server", &server), ("request", &request)].into_iter().filter(|(_, value)| value.is_some()).map(|(name, _)| name).collect();
            if named.len() > 1 {
                return Err(self.hosted_refusal(STEPS_INVALID, &format!("step {number} with at most one of act, run, open, server and request: it names {}", named.join(" and "))));
            }
            if let Some(act) = &act {
                match acts {
                    None => {
                        return Err(self.hosted_refusal(
                            STEP_ACT_IN_SLOT,
                            &format!("a step with no act, since acts are Bridge's and only Armada has them: step {number} names `{act}`. Use `run`, `open`, `server` or `request`"),
                        ));
                    }
                    Some(acts) if !acts.contains(act.as_str()) => {
                        return Err(self.hosted_refusal(STEP_ACT_UNKNOWN, &format!("an act id from {REGISTRY} on the offered branch: step {number} names `{act}`")));
                    }
                    Some(_) => {}
                }
            }
            if let Some(run) = &run {
                if run.chars().count() > RUN_AT_MOST || run.contains(['\n', '\r']) {
                    return Err(self.hosted_refusal(STEP_RUN_INVALID, &format!("step {number} with a `run` of one line of at most {RUN_AT_MOST} characters")));
                }
                // Only a try in the slot runs it, and a line the shell cannot read would never print its exit code.
                if acts.is_none() {
                    let line = run.clone();
                    if let Some(why) = tokio::task::spawn_blocking(move || crate::session_running::job_line::syntax_refused(&line)).await.ok().flatten() {
                        return Err(self.hosted_refusal(STEP_RUN_INVALID, &format!("step {number} with a `run` the shell reads through: {why}")));
                    }
                }
            }
            if let Some(open) = &open {
                if !opens_in(cwd, open) {
                    return Err(self.hosted_refusal(
                        STEP_OPEN_INVALID,
                        &format!("step {number} with an `open` that is an http or https address or a file in the slot: `{open}` is neither"),
                    ));
                }
            }
            if let Some(server) = &server {
                let declared = served.map(|served| served.manifest().server_names()).unwrap_or_default();
                if !declared.contains(server) {
                    let held = if declared.is_empty() { "it declares none".to_string() } else { format!("it declares {}", declared.join(", ")) };
                    return Err(self.hosted_refusal(STEP_SERVER_UNKNOWN, &format!("a server the repository's Manifest declares: step {number} names `{server}` and {held}")));
                }
            }
            if let Some(request) = &request {
                if !self.request_saved(id, request).await {
                    return Err(self.hosted_refusal(
                        STEP_REQUEST_UNKNOWN,
                        &format!("a saved request named `Collection / Name`: step {number} names `{request}`, which get_requests does not list"),
                    ));
                }
            }
            kept.push(KeptStep { say: say.to_string(), act, run, open, server, request });
        }
        Ok(kept)
    }

    /// Whether the Job's repository holds a saved request `Collection / Name`: the collection by its id or name, and
    /// the request by its id or name, as a send names one.
    async fn request_saved(&self, id: &str, named: &str) -> bool {
        let Some((collection, request)) = named.split_once(" / ") else {
            return false;
        };
        let (collection, request) = (collection.trim(), request.trim());
        let Ok(read) = api::Requests::get_requests(self, None, ipc::RequestBy::Owner, None, Some(ipc::SessionId::carried(id))).await else {
            return false;
        };
        read.collections
            .iter()
            .filter(|one| one.item.id == collection || one.item.name == collection)
            .any(|one| one.item.requests.iter().any(|saved| saved.id == request || saved.name == request))
    }

    /// What the offer gives its Ready to try card: each part given, checked, else the one the Job's last offer of
    /// the branch kept. **Empty pictures or words clear them**; none given keeps.
    async fn preview_card(&self, id: &str, branch: &str, cwd: &str, offer: &OfferPreview) -> Result<KeptCard, Refusal> {
        let kept = self.store().lock().await.build_note_newest(id, branch).map_err(|why| self.ledger_fault(why))?.map(|one| one.card).unwrap_or_default();
        let approved = match &offer.approved {
            Some(named) => Some(self.preview_approved(id, named).await?),
            None => kept.approved,
        };
        let pictures = match &offer.pictures {
            Some(given) => self.preview_pictures(cwd, given)?,
            None => kept.pictures,
        };
        let words = match offer.words.as_deref().map(str::trim) {
            Some(words) if words.chars().count() > WORDS_AT_MOST => {
                return Err(self.hosted_refusal(WORDS_INVALID, &format!("words of at most {WORDS_AT_MOST} characters")));
            }
            Some(words) => Some(words.to_string()).filter(|words| !words.is_empty()),
            None => kept.words,
        };
        let features = match &offer.feature {
            Some(given) => self.preview_features(given)?,
            None => kept.features,
        };
        let tests = match &offer.tests {
            Some(given) => Some(self.preview_tests(given)?),
            None => kept.tests,
        };
        Ok(KeptCard { approved, pictures, words, features, tests })
    }

    /// The artifact the Job names as the one he approved, as it reads now: refused where the Job holds none by
    /// that id or title, or no such revision.
    async fn preview_approved(&self, id: &str, named: &OfferApproved) -> Result<KeptApproved, Refusal> {
        let artifact = self.artifact_named(id, &named.artifact).await?;
        let artifact = self.artifact_held(id, &artifact).await?;
        let newest = artifact.revisions.last().map_or(1, |one| one.number);
        let revision = match named.revision {
            None => newest,
            Some(asked) if artifact.revisions.iter().any(|one| one.number == asked) => asked,
            Some(asked) => {
                return Err(self.hosted_refusal(APPROVED_REVISION, &format!("a revision `{}` holds: {asked} is not one, and {newest} is the newest", artifact.id)));
            }
        };
        // When he approved it is what the ledger kept of his answer.
        let ledger = self.store().lock().await.attachments_of(&Holder::session(id)).map_err(|why| self.ledger_fault(why))?;
        let approved_at = ledger
            .iter()
            .find(|one| one.target == artifact.id && one.detail.get("settled").map(String::as_str) == Some("approved"))
            .and_then(|one| one.detail.get("settled_at").cloned());
        let form = match artifact.form {
            ipc::ArtifactForm::Sketch => "sketch",
            ipc::ArtifactForm::Draft => "draft",
            ipc::ArtifactForm::Page => "page",
            ipc::ArtifactForm::Doc => "doc",
        };
        Ok(KeptApproved { artifact: artifact.id, title: artifact.title, form: form.to_string(), revision, approved_at })
    }

    /// The features the offer serves, each a slug as `list_features` names it, once. **A slug the project does not
    /// hold is kept**, as `show_window`'s `feature` keeps one, for the Operator to confirm.
    fn preview_features(&self, given: &[String]) -> Result<Vec<String>, Refusal> {
        let mut slugs: Vec<String> = Vec::new();
        for slug in given.iter().map(|slug| slug.trim()).filter(|slug| !slug.is_empty()) {
            if slug.chars().count() > FEATURE_AT_MOST || slug.contains(char::is_whitespace) {
                return Err(self.hosted_refusal(FEATURES_INVALID, &format!("feature slugs of at most {FEATURE_AT_MOST} characters with no space: `{slug}` is not one")));
            }
            if !slugs.iter().any(|kept| kept == slug) {
                slugs.push(slug.to_string());
            }
        }
        if slugs.len() > FEATURES_AT_MOST {
            return Err(self.hosted_refusal(FEATURES_INVALID, &format!("at most {FEATURES_AT_MOST} features: {} were given", slugs.len())));
        }
        Ok(slugs)
    }

    /// The tests the Job chose for its car, each a name as `armada check test` takes it, once.
    fn preview_tests(&self, given: &[String]) -> Result<Vec<String>, Refusal> {
        let mut names: Vec<String> = Vec::new();
        for name in given.iter().map(|name| name.trim()) {
            if name.is_empty() || name.chars().count() > TEST_AT_MOST || name.contains(char::is_whitespace) {
                return Err(self.hosted_refusal(TESTS_INVALID, &format!("test names of at most {TEST_AT_MOST} characters with no space: `{name}` is not one")));
            }
            if !names.iter().any(|kept| kept == name) {
                names.push(name.to_string());
            }
        }
        if names.len() > TESTS_AT_MOST {
            return Err(self.hosted_refusal(TESTS_INVALID, &format!("at most {TESTS_AT_MOST} tests: {} were given", names.len())));
        }
        Ok(names)
    }

    /// The pictures, each a picture file, resolved against the Job's checkout where relative.
    fn preview_pictures(&self, cwd: &str, given: &[String]) -> Result<Vec<String>, Refusal> {
        if given.len() > PICTURES_AT_MOST {
            return Err(self.hosted_refusal(PICTURES_INVALID, &format!("at most {PICTURES_AT_MOST} pictures: {} were given", given.len())));
        }
        given
            .iter()
            .map(|path| {
                let path = path.trim();
                let at = std::path::Path::new(cwd).join(path);
                let kind = at.extension().and_then(|ext| ext.to_str()).map(str::to_ascii_lowercase);
                let picture = kind.is_some_and(|kind| PICTURE_KINDS.contains(&kind.as_str()));
                if path.is_empty() || !picture || !at.is_file() {
                    return Err(self.hosted_refusal(PICTURES_INVALID, &format!("pictures that are png, jpeg, gif, webp or svg files: `{path}` is not one")));
                }
                Ok(at.to_string_lossy().into_owned())
            })
            .collect()
    }

    /// The line on what the branch holds: the one given, else the one kept from the last offer.
    async fn preview_about(&self, id: &str, branch: &str, given: Option<&str>) -> Result<String, Refusal> {
        let given = given.map(str::trim).filter(|about| !about.is_empty());
        if let Some(about) = given {
            return if about.chars().count() > ABOUT_AT_MOST || about.contains(['\n', '\r']) {
                Err(self.hosted_refusal(ABOUT_INVALID, &format!("about as one line of at most {ABOUT_AT_MOST} characters")))
            } else {
                Ok(about.to_string())
            };
        }
        let kept = self.store().lock().await.preview_offered_of(id, branch).map_err(|why| self.ledger_fault(why))?;
        kept.map(|one| one.about).ok_or_else(|| self.hosted_refusal(ABOUT_NEEDED, "about, one line on what this branch holds, with a first offer of it"))
    }
}
