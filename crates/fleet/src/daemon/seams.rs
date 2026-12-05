//! What Fleet hands the modules around it.
//!
//! **Accessors rather than `pub` fields**, which is the whole subject of
//! the file: a field would be assignable from the other module, and Fleet's own
//! configuration is fixed at assembly. Most of what is here reads something
//! resolved once.

use std::sync::Arc;

use adapter_traits::{
    CiConfiguration, SpawnConfigRefused, Trackers,
};
use core_model::{Timestamp, Ulid};
use tokio::sync::Mutex;

use super::{Fleet, Local};
use crate::clock::Clock;
use crate::drone::{environment, HostPaths};
use crate::headroom::{Headroom, Machine};
use crate::judging::Explaining;
use crate::mint::Mint;
use crate::review_runs::Reviewing;
use crate::session_proposer::Proposing;

impl Fleet {
    /// What happened, for the timeline. Public so the composition root hands it to the loops that
    /// see things Fleet does not publish.
    pub fn timeline(&self) -> &crate::timeline::Timeline {
        &self.timeline
    }
    /// Which Job's builds run on a loaded machine. [`crate::build_turns`].
    pub fn build_turns(&self) -> &std::sync::Mutex<crate::build_turns::Turns> {
        &self.build_turns
    }

    /// What wakes the worker that does what a Job's rules planned.
    pub fn rule_acts(&self) -> &crate::lifecycles::acting::Owed {
        &self.rule_acts
    }
    /// What this Fleet holds for the projects' sessions.
    pub fn project_session_seat(&self) -> &crate::project_session::Seat {
        &self.project_session
    }
    /// The notes he left on Bridge, as this Fleet watches them.
    pub fn notes_watch(&self) -> &crate::notes_left::NotesWatch {
        &self.notes
    }
    /// The projects the seed of Armada's catalog does not fit.
    pub fn unseedable_projects(&self) -> &std::sync::Mutex<std::collections::BTreeSet<String>> {
        &self.unseedable
    }
    pub fn store(&self) -> &crate::store_lock::StoreLock {
        self.context.store()
    }
    /// The store, the clock and the run id, to hand a subsystem crate.
    pub fn context(&self) -> &fleet_context::Context {
        &self.context
    }
    /// Projects' system maps, for the glue in `crate::system_map`.
    pub fn system_maps(&self) -> &fleet_system_map::SystemMaps {
        &self.system_maps
    }
    /// The retros over the store, and a person's answers to their items. `fleet_retro`.
    pub fn retro_book(&self) -> &fleet_retro::RetroBook {
        &self.retro
    }
    /// The Logbook over the store, for the glue in `crate::logbook`. `fleet_logbook`.
    pub fn logbooks(&self) -> &fleet_logbook::Logbooks {
        &self.logbook
    }
    /// What the Jobs hold, as the store keeps it. `fleet_lifecycles`.
    pub fn lifecycle_book(&self) -> &fleet_lifecycles::LifecycleBook {
        &self.lifecycles
    }
    /// What the Autopilots keep, as the store keeps it. `fleet_autopilot`.
    pub fn autopilot_book(&self) -> &fleet_autopilot::AutopilotBook {
        &self.autopilot
    }
    /// The feature library over the store, for the glue in `crate::feature_library`. `fleet_feature_library`.
    pub fn feature_library(&self) -> &fleet_feature_library::Library {
        &self.feature_library
    }
    pub fn harness(&self) -> &Arc<dyn adapter_traits::AgentHarness + Send + Sync> {
        &self.harness
    }
    pub fn vcs(&self) -> &Arc<dyn super::VersionControl> {
        &self.vcs
    }
    /// The fake version control a test fitted.
    #[cfg(any(test, feature = "test-support"))]
    pub fn fake_vcs(&self) -> &testkit::FakeVcs {
        let vcs: &dyn std::any::Any = &*self.vcs;
        vcs.downcast_ref().expect("this Fleet holds a FakeVcs")
    }
    pub fn work(&self) -> &(dyn adapter_traits::WorkProduct + Send + Sync) {
        &*self.work
    }
    /// Every repository this Fleet serves — `crate::repositories`.
    pub fn repositories(&self) -> &Arc<crate::repositories::Repositories> {
        &self.repositories
    }
    pub fn locating(&self) -> &Arc<dyn crate::repositories::Locating> {
        &self.locating
    }
    /// Reading the setup a person already has — `crate::kit`. **Cloned rather
    /// than borrowed**, because the read happens off this thread.
    pub fn setup(&self) -> Arc<dyn adapter_traits::HarnessSetup + Send + Sync> {
        Arc::clone(&self.setup)
    }
    pub fn port_range(&self) -> crate::ports::PortRange {
        self.port_range
    }
    pub fn run_log_retention(&self) -> std::time::Duration {
        self.tuned(|dials| dials.run_log_retention)
    }
    /// The layer that switched `workflow` off for the repository `manifest` in `project`, or `None` where it is on:
    /// `workflows.off` for the machine and the repository, then the project's own list. **Off wins**, so the layer named
    /// is the furthest that lists it (`ipc::workflows_off`). A project that did not read sets nothing. The main switch is
    /// not asked here.
    pub fn workflow_off_from(&self, manifest: Option<&str>, project: Option<&str>, workflow: &str) -> Option<ipc::ValueLayer> {
        let held = project.and_then(|id| core_model::ScopeId::new(id).ok()).and_then(|scope| self.projects_held().get(&scope).cloned());
        self.workflow_off_from_held(manifest, held.as_ref(), workflow)
    }
    /// [`Fleet::workflow_off_from`] for a project already read, a copy of another Mac's included.
    pub fn workflow_off_from_held(&self, manifest: Option<&str>, held: Option<&core_model::Project>, workflow: &str) -> Option<ipc::ValueLayer> {
        let listed = held.map_or(&[][..], |project| project.values().workflows_off.as_slice());
        self.tuned(|dials| dials.workflows_off.off_from(manifest, listed, workflow))
    }
    /// The layer holding `workflow` off for `project` asked about without one repository: off from `repository` where
    /// every repository the project keeps switches it off (`ipc::workflows_off`). A project that did not read keeps none.
    pub fn workflow_off_across(&self, held: Option<&core_model::Project>, workflow: &str) -> Option<ipc::ValueLayer> {
        let listed = held.map_or(&[][..], |project| project.values().workflows_off.as_slice());
        let manifests: Vec<&str> = held.map_or_else(Vec::new, |project| project.members().iter().map(|one| one.repository().as_str()).collect());
        self.tuned(|dials| dials.workflows_off.off_across(&manifests, listed, workflow))
    }
    /// Whether `workflow` may be followed in the repository `manifest`, for a Job in `project` where it has one: the
    /// main switch is on and no layer switched it off. **The one place they are read together**, so a workflow's
    /// offer, its default, its setting and its rail agree.
    pub fn workflow_on(&self, manifest: &str, project: Option<&str>, workflow: &str) -> bool {
        self.tuned(|dials| dials.workflows) && self.workflow_off_from(Some(manifest), project, workflow).is_none()
    }
    /// `held` less every workflow that is off for the repository `manifest` in `project`: what a picker or the
    /// proposer is shown. Nothing, with the main switch off.
    pub fn workflows_offered(
        &self,
        manifest: &str,
        project: Option<&str>,
        held: &Arc<std::collections::BTreeMap<core_model::WorkflowId, config::ResolvedWorkflow>>,
    ) -> Arc<std::collections::BTreeMap<core_model::WorkflowId, config::ResolvedWorkflow>> {
        if held.keys().all(|id| self.workflow_on(manifest, project, id.as_str())) {
            return Arc::clone(held);
        }
        Arc::new(
            held.iter()
                .filter(|(id, _)| self.workflow_on(manifest, project, id.as_str()))
                .map(|(id, found)| (id.clone(), found.clone()))
                .collect(),
        )
    }
    /// Whether a dispute starts a review, and replies are read for one: `features.disputeReviews`.
    pub fn dispute_reviews_on(&self) -> bool {
        self.tuned(|dials| dials.dispute_reviews)
    }

    /// Whether the close of a reply is read for an ask: `features.readRepliesForNeeds`.
    pub fn reads_replies_on(&self) -> bool {
        self.tuned(|dials| dials.reads_replies)
    }

    /// Whether a Job may run a quiz: `features.quizzes`.
    pub fn quizzes_on(&self) -> bool {
        self.tuned(|dials| dials.quizzes)
    }

    /// Whether his messages are sorted and each Job's story kept: `features.jobStory`.
    pub fn job_story_on(&self) -> bool {
        self.tuned(|dials| dials.job_story)
    }

    /// Whether each project's feature catalog is kept and handed to Jobs: `features.featureCatalog`.
    pub fn feature_catalog_on(&self) -> bool {
        self.tuned(|dials| dials.feature_catalog)
    }

    /// Whether `notice` is switched off for every Job in Settings (`features.noticesOff`). **Read where a notice is
    /// sent, beside the mutes**: off, it is held back as a mute holds it, so switching it on again resumes it.
    pub fn notice_switched_off(&self, notice: ipc::Notice) -> bool {
        self.tuned(|dials| dials.notices_off.iter().any(|word| word == notice.word()))
    }

    /// How far this machine lets a Job on your words act rather than only read. **The one
    /// place `settings.action-authority-tier-1-redirect-enabled-vs-read-only` is resolved to a
    /// value** — `crate::on_your_words` is the one place it is asked, and the door follows that
    /// answer. `#943`.
    pub fn action_authority(&self) -> crate::on_your_words::Authority {
        self.tuned(|dials| dials.action_authority)
    }
    pub fn host(&self) -> &Local {
        &self.host
    }
    /// What sends a request and the secrets it is filled with. See [`crate::requesting`].
    pub fn requests(&self) -> &crate::requesting::Requesting {
        &self.requests
    }
    /// The keychain a project's metric tokens are kept in. See [`crate::project_metrics`].
    pub fn metric_tokens(&self) -> &Arc<dyn adapter_traits::RequestSecrets + Send + Sync> {
        &self.metric_tokens
    }
    /// What the librarian takes a feature's picture with. See [`crate::picture_capture`].
    pub fn capture(&self) -> Arc<dyn crate::picture_capture::Capture> {
        Arc::clone(&self.capture)
    }
    /// The prototype parts being drawn for the phone now. See [`crate::session_host::prototype_pictures`].
    pub fn prototype_drawing(&self) -> &crate::session_host::prototype_pictures::Drawing {
        &self.prototype_drawing
    }
    /// What each project's metric recipes last read. See [`crate::project_metrics`].
    pub fn metrics_held(&self) -> &crate::project_metrics::Readings {
        &self.metric_readings
    }
    /// The graph recipes running now. See [`crate::graphs`].
    pub fn graphs_running(&self) -> &crate::graphs::Running {
        &self.graphs_running
    }
    pub fn mods(&self) -> &crate::mods::Told {
        &self.mods
    }
    /// settings.json as Fleet holds it. See [`crate::settings`].
    pub fn machine_settings(&self) -> &crate::settings::MachineSettings {
        &self.settings
    }
    /// The account this machine is signed in to. See [`crate::signing_in`].
    pub fn signing_in(&self) -> &crate::signing_in::SigningIn {
        &self.signing_in
    }
    /// What a project's store deploy reaches. See [`crate::store_deploy`].
    pub fn deploying(&self) -> &crate::store_deploy::Deploying {
        &self.deploying
    }
    /// How a claim on a red main reaches the store. See [`crate::red_claim`].
    pub fn reaching(&self) -> &Arc<dyn crate::red_claim::Reaching> {
        &self.reaching
    }
    /// One read of the live dials, at one instant. See [`crate::tuning`].
    pub fn tuned<T>(&self, read: impl FnOnce(&crate::tuning::Tuning) -> T) -> T {
        read(
            &self
                .tuning
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        )
    }
    /// What `features.librarian*` say now. See [`crate::feature_library::librarian`].
    pub fn librarian_set(&self) -> crate::feature_library::librarian::Librarian {
        self.tuned(|dials| dials.librarian.clone())
    }
    /// The prompts in force, read once by whoever is building one. See
    /// [`crate::prompts`].
    pub fn prompts(&self) -> crate::prompts::Prompts {
        self.tuned(|dials| dials.prompts.clone())
    }
    /// Put what `settings` chose over the dials as shipped. `crate::settings`' alone.
    pub fn retuned(&self, settings: &config::settings::Resolved) {
        let tuned = self.shipped_tuning.overlaid_by(settings);
        *self
            .tuning
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = tuned;
    }
    /// How long one Check may run. See [`crate::budget::CheckBudget`].
    pub fn budget(&self) -> crate::budget::CheckBudget {
        self.tuned(|dials| dials.budget)
    }
    pub fn usage_following(&self) -> &crate::usage_rules::Following {
        &self.usage_following
    }
    pub fn step_times(&self) -> &crate::step_stalls::StepTimes {
        &self.step_times
    }

    pub fn behind_told(&self) -> &crate::behind_bay::BehindTold {
        &self.behind_told
    }
    pub fn notice_batches(&self) -> &crate::session_host::NoticeBatches {
        &self.notice_batches
    }
    pub fn searched(&self) -> &crate::teaching::Searched {
        &self.searched
    }
    pub fn project_files(&self) -> &crate::project_files::Held {
        &self.project_files
    }
    pub fn plugin_answers(&self) -> &crate::session_host::PluginAnswers {
        &self.plugin_answers
    }
    pub fn review_going(&self) -> &Mutex<std::collections::BTreeSet<String>> {
        &self.review_going
    }
    pub fn review_stops(&self) -> &crate::review_runs::Stops {
        &self.review_stops
    }

    /// What a plain model call needs in order to ask.
    ///
    /// **The Judge's client, budget and dial**: the call is one turn, no
    /// toolset, no directory, on the cheap model `judge_model` derives and not a
    /// fourth spelling of a vendor's name.
    pub fn explaining(&self) -> Result<Explaining, SpawnConfigRefused> {
        Ok(Explaining {
            client: Arc::clone(&self.judge),
            budget: self.tuned(|dials| dials.judge_budget),
            model: self.tuned(|dials| dials.judge_model.clone()),
            environment: environment(
                HostPaths {
                    path: &self.host.path,
                    user: &self.host.user,
                    home: &self.host.home,
                    width: self.places_width(),
                },
                &[],
            )?,
        })
    }

    /// What the dispatch path needs in order to ask the proposer.
    ///
    /// **The Judge's client, and the proposer's own budget.** The call is the same call — one
    /// turn, no toolset, no directory — so the client is shared. The wait is not: a Judge's
    /// budget is the only thing that can end a call nobody is watching, and a proposal has a
    /// person who can end it, so a budget tight enough to be that backstop would take the
    /// decision away from them.
    pub fn proposing(&self) -> Result<Proposing, SpawnConfigRefused> {
        Ok(Proposing {
            client: Arc::clone(&self.judge),
            budget: self.tuned(|dials| dials.proposer_budget),
            model: self.tuned(|dials| dials.proposer_model.clone()),
            environment: environment(
                HostPaths {
                    path: &self.host.path,
                    user: &self.host.user,
                    home: &self.host.home,
                    width: self.places_width(),
                },
                // No worktree, no Manifest ports resolved against one: a Judge and a proposer
                // call carry neither.
                &[],
            )?,
            // What `list_models` serves, narrowed to `models.proposerChoices`.
            choices: crate::models_read::proposer_choices(
                self.models_now().models,
                &self.machine_settings().now().get(config::settings::MODELS_PROPOSER_CHOICES),
            ),
        })
    }

    /// What an agent run about a pull request needs in order to ask: the Judge's client, the
    /// proposer's budget (a run reads a repository and writes a long answer, which the Judge's
    /// two minutes would cut), and `models.review`. **No directory**: the run's own bay is the
    /// one thing it may read, and it is leased per run.
    pub fn reviewing(&self) -> Result<Reviewing, SpawnConfigRefused> {
        Ok(Reviewing {
            client: Arc::clone(&self.judge),
            budget: self.tuned(|dials| dials.proposer_budget),
            model: adapter_traits::Model::named(&self.review_model())?,
            environment: environment(
                HostPaths {
                    path: &self.host.path,
                    user: &self.host.user,
                    home: &self.host.home,
                    width: self.places_width(),
                },
                &[],
            )?,
        })
    }

    /// What writing a Job's retro needs: [`Fleet::explaining`]'s client,
    /// budget and environment, on the retro's own dial.
    ///
    /// **Not the Judge's model.** A retro is read by a person, once per ended
    /// Job, and the cheap tier's was rejected, so it is `retro_model` and a
    /// machine can raise or lower it without moving a Judge's.
    pub fn writing_retros(&self) -> Result<Explaining, SpawnConfigRefused> {
        Ok(Explaining {
            model: self.tuned(|dials| dials.retro_model.clone()),
            ..self.explaining()?
        })
    }

    /// The roster a Job may name and the harnesses, as Fleet started. Its `default` is the one at
    /// start: [`default_model`](Fleet::default_model) is the one in force.
    pub fn models(&self) -> &ipc::ModelChoices {
        &self.models
    }
    /// The models the harness offered, as last asked. See [`crate::models_read`].
    pub fn models_held(&self) -> &crate::models_read::ModelsHeld {
        &self.models_held
    }
    pub fn phone_held(&self) -> &crate::phone::PhoneHeld {
        &self.phone_held
    }
    pub fn review_lists_kept(&self) -> &crate::pull_review_kept::Kept {
        &self.review_lists_kept
    }
    pub fn home_held(&self) -> &crate::home::HomeHeld {
        &self.home_held
    }
    pub fn downshift(&self) -> &crate::model_downshifting::Holding {
        &self.downshift
    }
    pub fn agent_sign_in(&self) -> &crate::session_host::signed_out::Held {
        &self.agent_sign_in
    }
    pub fn harness_setup(&self) -> &crate::harness_setup::HarnessHeld {
        &self.harness_setup
    }
    /// The model a proposal that names none is given. **Read when it is asked**: `models.default`
    /// is live, so a change reaches the next Job.
    pub fn default_model(&self) -> String {
        self.machine_settings().now().get(config::settings::MODELS_DEFAULT)
    }
    /// The model a hosted Session that names none starts on, read when its process starts for
    /// `default_model`'s reason. A Job's Drone never reads it.
    pub fn session_model(&self) -> String {
        self.machine_settings().now().get(config::settings::MODELS_SESSION)
    }
    /// The model an agent run about a pull request runs on, read when the run starts.
    pub fn review_model(&self) -> String {
        self.machine_settings().now().get(config::settings::MODELS_REVIEW)
    }
    /// Which tracker and link reader a repository's choice names. Asked
    /// through `crate::tracking`, per repository.
    pub fn trackers(&self) -> &Arc<dyn Trackers + Send + Sync> {
        &self.trackers
    }
    /// The tracker and what Fleet holds of it — `crate::tracking`.
    pub fn tracking(&self) -> &crate::tracking::Tracking {
        &self.tracking
    }
    /// What reads a repository's CI configuration, for Scan.
    pub fn ci_configuration(&self) -> &Arc<dyn CiConfiguration + Send + Sync> {
        &self.ci_configuration
    }
    pub fn mint(&self) -> &Arc<dyn Mint> {
        &self.mint
    }
    /// **The one clock reading in the crate.** Everything below Fleet takes its
    /// instant as an argument, and this is where the argument comes from.
    pub fn now(&self) -> Timestamp {
        self.clock.now()
    }
    /// The clock itself, for the one thing that outlives a call and still has
    /// to stamp what it writes: a transcript's writer.
    pub fn clock(&self) -> &Arc<dyn Clock> {
        &self.clock
    }
    pub fn run(&self) -> &Ulid {
        &self.run
    }
    pub fn publish(&self, event: ipc::Event) {
        // A Job's For you is read off its row, so a row that moved what it reads tells `session.for_you` after it.
        let for_you = match &event {
            ipc::Event::SessionChanged(record) => self.for_you_after(record),
            _ => Vec::new(),
        };
        self.events.publish(event);
        for told in for_you {
            self.events.publish(told);
        }
    }
    pub fn usage_memo(&self) -> &crate::usage_memo::Memo {
        &self.usage_memo
    }
    /// The last print of each Job's For you, so `session.for_you` goes only where it moved.
    pub fn for_you_prints(&self) -> &std::sync::Mutex<std::collections::HashMap<String, u64>> {
        &self.for_you_prints
    }

    pub fn peers(&self) -> &Arc<dyn crate::peer::PeerOf> {
        &self.peers
    }
    pub fn hosts(&self) -> &crate::session_host::Hosts {
        &self.sessions
    }
    pub fn building(&self) -> &crate::building::Building {
        &self.building
    }
    /// The build this process is: its commit as read at start, its start and its executable's age.
    pub fn running_build(&self) -> ipc::FleetBuild {
        self.running_build.report(&crate::runtime::support_dir(&self.host().home))
    }
    pub fn previewing(&self) -> &crate::previewing::Previewing {
        &self.previewing
    }
    /// The local language model, loaded or not yet.
    pub fn language_model(&self) -> &crate::language_model::LanguageModel {
        &self.language_model
    }
    pub fn reply_reads(&self) -> &Arc<crate::session_host::asks_model::Reads> {
        &self.reply_reads
    }
    pub fn refusal_reads(&self) -> &Arc<crate::session_host::asks_model::Reads> {
        &self.refusal_reads
    }
    pub fn item_vectors(&self) -> &Arc<crate::session_host::dedup::Vectors> {
        &self.item_vectors
    }
    pub fn extract_reads(&self) -> &Arc<crate::session_host::asks_model::Reads<crate::session_host::extracting::Extracted>> {
        &self.extract_reads
    }

    /// The machine reader and the headroom in force: what admission asks before a
    /// Drone starts, and what [`Fleet::room`] asks before a Check does.
    pub fn machine(&self) -> &Arc<dyn Machine> {
        &self.machine
    }
    /// How many Checks run at once on this machine, in force. #284.
    pub fn checks_at_once(&self) -> crate::places::ChecksAtOnce {
        self.places.at_once()
    }
    /// Put a saved Checks-at-once in force. `crate::limits`' alone.
    pub fn rechecked(&self, at_once: crate::places::ChecksAtOnce) {
        self.places.limit(at_once);
    }

    /// The machine's places, for the Vitals page's reading of them.
    pub fn check_places(&self) -> &crate::places::Places {
        &self.places
    }

    /// The Vitals page's sampler state — `crate::vitals`.
    pub fn vitals(&self) -> &crate::vitals::Vitals {
        &self.vitals
    }

    /// How wide one Check may run on this machine right now. #1444.
    pub fn places_width(&self) -> checks_runner::CheckWidth {
        self.places.width()
    }

    /// Put a width in force after a saved Jobs bound moved — the two are one
    /// number, so `crate::limits` sets this wherever it rebounds the roster.
    /// #1444.
    pub fn rewidened(&self, bound: crate::slots::Concurrency) {
        self.places
            .widen(checks_runner::CheckWidth::read(bound.jobs()));
    }
    /// The headroom in force, **by value**: a save replaces it, so a borrow
    /// would be a lock held across whatever the caller did next.
    pub fn headroom(&self) -> Headroom {
        *self
            .headroom
            .lock()
            .expect("the headroom lock is not poisoned")
    }
    /// Put a saved headroom in force. `crate::limits`' alone.
    /// The Jobs bound in force.
    pub fn concurrency(&self) -> crate::slots::Concurrency {
        *self
            .concurrency
            .lock()
            .expect("the concurrency lock is not poisoned")
    }
    pub fn reconcurred(&self, bound: crate::slots::Concurrency) {
        *self
            .concurrency
            .lock()
            .expect("the concurrency lock is not poisoned") = bound;
    }
    pub fn rehoused(&self, headroom: Headroom) {
        *self
            .headroom
            .lock()
            .expect("the headroom lock is not poisoned") = headroom;
    }
    /// The limits the composition root handed in, before anything was saved.
    pub fn shipped(&self) -> crate::limits::Limits {
        self.shipped
    }
    pub fn noticing(&self) -> crate::noticing::Noticing {
        self.tuned(|dials| dials.noticing)
    }
    pub fn rehearsals(&self) -> &crate::rehearsing::Rehearsals {
        &self.rehearsals
    }
    pub fn watches(&self) -> &crate::watches::Watches {
        &self.watches
    }
    pub fn servers(&self) -> &crate::servers::Servers {
        &self.servers
    }
    pub fn native_walks(&self) -> &crate::native_walks::NativeWalks {
        &self.native_walks
    }
    pub fn walk_builds(&self) -> &crate::walk_builds::WalkBuilds {
        &self.walk_builds
    }
    pub fn worktrees_memory(&self) -> &crate::worktrees_kept::Kept {
        &self.kept
    }
    pub fn sweeping(&self) -> &Mutex<crate::noticing::Sweep> {
        &self.sweeping
    }
    pub fn writes(&self) -> &Arc<crate::clashing::Writes> {
        &self.writes
    }
    pub fn job_claims(&self) -> &crate::job_claims::JobClaims {
        &self.job_claims
    }
    pub fn feed(&self) -> &Arc<crate::test_map_feed::Feed> {
        &self.feed
    }
    pub fn base_moves(&self) -> &crate::base_moves::BaseMoves {
        &self.base_moves
    }
    pub fn warm_builds(&self) -> &crate::warm_builds::WarmBuilds {
        &self.warm_builds
    }
    pub fn gate_runs(&self) -> &crate::gate_checks::GateRuns {
        &self.gate_runs
    }
    pub fn check_bay(&self) -> &crate::check_bay::CheckBay {
        &self.check_bay
    }
    /// A room in the machine's line of places, asking as `asking`: what a heavy run outside a
    /// Check holds around itself.
    pub fn room_asking(&self, asking: crate::places::Asking) -> crate::places::Room {
        crate::places::Room::sharing(&self.places, asking, Arc::clone(&self.machine), self.headroom())
    }
    /// How many of the machine's places are held right now.
    #[cfg(any(test, feature = "test-support"))]
    pub fn places_held(&self) -> usize {
        self.places.held()
    }
    pub fn territory(&self) -> &Arc<crate::territory::Territory> {
        &self.territory
    }

    /// What the sweep last found of the disk. A short lock, never held across an await.
    pub fn disk_state(&self) -> &std::sync::Mutex<crate::sweeping::DiskState> {
        &self.disk
    }

    /// The rebase-and-push tail's lock. See the field.
    pub fn merge_end(&self) -> &Mutex<()> {
        &self.merge_end
    }

}
