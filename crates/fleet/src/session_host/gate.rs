//! The hook a hosted session runs before a write: **the lease is taken on the
//! first one, and until then nothing can write the main checkout**. Since 23.49.
//!
//! The process's directory is fixed when it starts, so the lease cannot move it
//! in place. The hook leases the slot, denies the write, and the turn ends;
//! `hearing::moved_into` then resumes the session with the slot as its
//! directory. **The built-in worktree tool is refused**: the harness lets it
//! through by name, and a resume keeps its worktree over that directory (spike 24).
//! A session resumed with no slot is leased one before its process starts
//! ([`Fleet::leased_for_resume`]), so no first call moves it. **A line the hook
//! cannot read as a read is a write**, so a shell line it does not know leases a
//! slot rather than touching the checkout.
//!
//! **A full pool queues the session** (`queueing`) rather than telling it to try
//! again: it is denied, told its place and told to stop, and Fleet leases and moves
//! it when a slot frees.

use std::sync::Arc;

use adapter_traits::{SlotLeased, WorktreeSpec};
use ipc::{GateAnswer, ManifestId, SessionGate, SessionMode, SessionRow};
use store::{AttachmentState, Holder, KeptAttachment, KeptHosting};

use super::following::Standing;
use super::places::{inside, kept_inside, normalised, place_of, run_from, worked_in, written_by, Place};
use super::serving::mode_of;
use super::Move;
use crate::daemon::Fleet;
use crate::repositories::Served;

/// What a call does to the checkout, as far as its name and input say.
enum Touch {
    Nothing,
    File(String),
    Shell(String),
}

/// Whether a tool can write the checkout: the ones a lease is taken on.
fn can_write(tool: &str) -> bool {
    matches!(tool, "Write" | "Edit" | "MultiEdit" | "NotebookEdit" | "Bash")
}

/// A subagent asked for on a model not in `on`. A process keeps the allowlist it started with and
/// lives past a switch, so this is what holds a Job the switch did not move.
fn subagent_off(gate: &SessionGate, on: &[String]) -> Option<GateAnswer> {
    if !matches!(gate.tool_name.as_str(), "Agent" | "Task") {
        return None;
    }
    let model = gate.tool_input.get("model")?.as_str()?;
    (!on.iter().any(|one| one == model))
        .then(|| GateAnswer::deny(format!("The model `{model}` is switched off. Name one of {}, or none.", on.join(", "))))
}

/// The acts that speak for the whole Job: claiming it done, giving back its slots, setting what it waits on.
const JOB_ACTS: [&str; 3] = ["all_done", "finish_up", "waiting_for"];

/// A subagent's Job act, through the door or as `armada job <act>` in a shell. **The door places a call by the
/// Job's process, which a subagent shares**, so the gate is the one place that knows a subagent made it; let
/// through, it is taken as the Job's own (armada-fa6n).
fn subagent_job_act(gate: &SessionGate) -> Option<GateAnswer> {
    gate.agent_id.as_ref()?;
    let act = match gate.tool_name.strip_prefix(&format!("mcp__{}__", ipc::door::SERVER)) {
        Some(called) => JOB_ACTS.into_iter().find(|act| *act == called),
        None if gate.tool_name == "Bash" => {
            let line = gate.tool_input.get("command").and_then(|said| said.as_str()).unwrap_or_default();
            let words: Vec<&str> =
                line.split(|c: char| c.is_whitespace() || ";&|()".contains(c)).filter(|word| !word.is_empty()).collect();
            words.windows(3).find_map(|three| {
                let armada = three[0] == "armada" || three[0].ends_with("/armada");
                (armada && three[1] == "job").then(|| JOB_ACTS.into_iter().find(|act| *act == three[2])).flatten()
            })
        }
        None => None,
    }?;
    Some(GateAnswer::deny(format!(
        "A subagent does not call {act}: the Job it works for does. Put it in your final message to the Job instead."
    )))
}

/// The harness's own worktree tool. **Its worktree outlives a resume**, so the move into a slot
/// leaves the session there, writing nowhere: the harness holds it to that worktree, and this gate
/// reads the worktree as the main checkout.
fn own_worktree(gate: &SessionGate) -> Option<GateAnswer> {
    (gate.tool_name == "EnterWorktree").then(|| {
        GateAnswer::deny(
            "A job Fleet hosts does not cut its own worktree. Fleet leases one at its first write \
             and moves the job there, so make the edit where you stand.",
        )
    })
}

/// A subagent dispatched with `isolation: "worktree"`. The harness cuts its tree under
/// `<repo>/.claude/worktrees/`, inside the main checkout, so this gate reads every write there as
/// a write to the checkout and sends it to the job's slot, which the harness then refuses: the
/// subagent can write nowhere. A job leases slots and never uses the harness's trees.
fn isolated_agent(gate: &SessionGate) -> Option<GateAnswer> {
    if !matches!(gate.tool_name.as_str(), "Agent" | "Task") {
        return None;
    }
    (gate.tool_input.get("isolation")?.as_str()? == "worktree").then(|| {
        GateAnswer::deny(
            "A job Fleet hosts does not dispatch a subagent with `isolation: \"worktree\"`: the tree \
             the harness cuts is read as the main checkout, so the subagent could write nowhere. \
             Lease it a slot with `armada worktree lease <branch>`, dispatch without `isolation`, \
             and put the slot's absolute path in the brief.",
        )
    })
}

fn touch(gate: &SessionGate) -> Touch {
    let text = |key: &str| gate.tool_input.get(key).and_then(|said| said.as_str());
    match gate.tool_name.as_str() {
        "Write" | "Edit" | "MultiEdit" | "NotebookEdit" => match text("file_path").or(text("notebook_path")) {
            Some(path) => Touch::File(path.to_string()),
            None => Touch::Nothing,
        },
        "Bash" => match text("command") {
            Some(command) if adapters::reads_only(command) => Touch::Nothing,
            Some(command) => Touch::Shell(command.to_string()),
            None => Touch::Shell(String::new()),
        },
        _ => Touch::Nothing,
    }
}

impl Fleet {
    pub async fn gated(self: &Arc<Self>, gate: SessionGate) -> GateAnswer {
        let id = gate.session_id.clone();
        let Ok((session, mut hosting)) = self.session_and_hosting(&id).await else {
            return GateAnswer::pass();
        };
        if session.state == store::SessionState::Ended {
            return GateAnswer::pass();
        }
        // Every call of a hosted session that is open, whatever the gate then decides.
        self.call_seen(&gate);
        if let Some(answer) = subagent_off(&gate, &self.models_on()) {
            return answer;
        }
        if let Some(answer) = subagent_job_act(&gate) {
            return answer;
        }
        if let Some(answer) = own_worktree(&gate) {
            return answer;
        }
        if let Some(answer) = isolated_agent(&gate) {
            return answer;
        }
        // Another project's checkout is refused to a project's session before any lease.
        if let (true, Some(project)) = (hosting.operator, hosting.project.as_deref()) {
            if let Some(answer) = self.operator_gated(&gate, project) {
                return answer;
            }
        }
        // A tool the hook only reaches Fleet on so it can be noted holds nothing, so it does not
        // read the pool or the Manifest.
        if !can_write(&gate.tool_name) {
            return GateAnswer::pass();
        }
        if mode_of(&hosting.mode) == SessionMode::Plan {
            return GateAnswer::pass();
        }
        // While the Check bay is on, its run is the one compile a change gets: none in a slot.
        if let Some(answer) = self.bay_refused(&gate, &hosting.manifest_id) {
            return answer;
        }
        // Before the write rules: `armada` reads, so a lone check never reaches them.
        if let Some(answer) = in_the_background(&gate, mode_of(&hosting.mode)) {
            return answer;
        }
        // A project's first mate holds no repository and no slot: it writes in its own folder and nowhere else.
        if hosting.operator {
            let folder = hosting.project.as_deref().map(|project| self.operator_dir().join(project).to_string_lossy().into_owned());
            return first_mate_wrote(&gate, &folder.unwrap_or_default());
        }
        // A Mod Job writes its mods without asking him: the mods folder is outside its directory,
        // so Claude Code would otherwise ask about every file of a mod he asked for.
        if let (true, Touch::File(path)) = (hosting.mod_job, touch(&gate)) {
            let mods = normalised(&self.mods_dir().to_string_lossy());
            if absolute(&gate, &path).starts_with(&format!("{}/", mods.trim_end_matches('/'))) {
                let asks = mode_of(&hosting.mode) == SessionMode::Ask;
                return GateAnswer::rewrite(gate.tool_input.clone(), asks, "a Mod Job writes in the mods folder");
            }
        }
        let served = match self.served_named(Some(&ManifestId::carried(&hosting.manifest_id))) {
            Ok(served) => served,
            // A Mod Job in the mods folder has no repository, so there is no slot to keep it to.
            Err(_) if hosting.manifest_id.is_empty() && hosting.mod_job => return GateAnswer::pass(),
            // A Side Job in a loose folder writes in place: there is no repository to lease from.
            Err(_) if hosting.manifest_id.is_empty() && hosting.side_job => return GateAnswer::pass(),
            // Setup's session, until its root's Manifest is served (the owner, 13 Oct 2026).
            Err(_) if hosting.manifest_id.is_empty() => {
                let root = session.cwd.clone();
                match self.set_up_since(session, &mut hosting).await {
                    Some(served) => served,
                    None => return setting_up(&gate, &root),
                }
            }
            Err(_) => return GateAnswer::pass(),
        };
        // A Job on a workflow that carries no code, and a lead, runs the commands and scripts its
        // environment allows without a slot: they are not changes to the repository. Its own pages
        // under `.armada/documents` are ignored by git, so they take none either; any other write
        // into the checkout still takes the lease below.
        let no_code = self.carries_no_code(&served, hosting.workflow.as_deref()) || self.leads(&id).await;
        let root = served.root().trim_end_matches('/').to_string();
        // The pool is read here, so the ledger's slot is the pool's before it decides.
        let hosting = self.follow_the_pool(&id, &served, hosting).await;
        let own = hosting.lease_slot;
        // A slot it came by some other way ends its wait.
        if own.is_some() {
            self.line_left(&id).await;
        }
        let directory = Self::directory_of(&served, &hosting);
        // Where the call lands, against the main checkout and the pool. A relative path lands
        // where the call stands: in a slot if it stands in one, and otherwise the session's own
        // directory, which is a slot or the checkout.
        let lands = |path: &str| match path.starts_with('/') {
            true => place_of(path, &root),
            false if gate.cwd.starts_with('/') => {
                let at = normalised(&format!("{}/{path}", gate.cwd.trim_end_matches('/')));
                match place_of(&at, &root) {
                    Place::Slot(slot) => Place::Slot(slot),
                    _ => Place::Main,
                }
            }
            false => Place::Main,
        };
        let touching = touch(&gate);
        if matches!(touching, Touch::Nothing) {
            return GateAnswer::pass();
        }
        // A Job it started holds its slot under its own id. The starter may write there, so it can
        // keep the work of a child that stopped before committing (armada-dr8u).
        let started: Vec<String> =
            self.started_tree(&id).await.map(|tree| tree.into_iter().map(|(child, _)| child).collect()).unwrap_or_default();
        let held = |slot: u32| {
            let at = adapter_traits::slot_path(&root, slot);
            own == Some(slot)
                || self.held_by_the_tree(&id, &at) == Standing::Ours
                || matches!(
                    adapters::leasing::holder_of(std::path::Path::new(&at)),
                    Some(adapters::leasing::Holder::Hosted(child)) if started.contains(&child)
                )
        };
        // Setup's window stays open once its Manifest is served: an app's armada.yml written a
        // turn later belongs in the checkout, where a slot branch would never bring it.
        if let (true, Touch::File(path)) = (hosting.setup, &touching) {
            if setup_file(&absolute(&gate, path), &root) {
                return GateAnswer::pass();
            }
        }
        if let (Some(slot), true) = (own, self.hosts().of(&id).state().moving.is_some()) {
            return GateAnswer::deny(waiting_to_move(slot, &directory));
        }
        let written = match &touching {
            Touch::File(path) => Some(path.clone()),
            _ => None,
        };
        let answer = match touching {
            Touch::Nothing => GateAnswer::pass(),
            Touch::File(path) => match (lands(&path), own) {
                (Place::Elsewhere, _) => GateAnswer::pass(),
                (Place::Slot(slot), _) if held(slot) => GateAnswer::pass(),
                (Place::Slot(slot), _) => GateAnswer::deny(not_held(&path, slot)),
                (Place::Main, None) if no_code && own_page(&absolute(&gate, &path), &root) => GateAnswer::pass(),
                (Place::Main, None) => self.leased(&id, &served).await,
                (Place::Main, Some(_)) if path.starts_with('/') => GateAnswer::deny(format!(
                    "{path} is in the main checkout. This job writes in its own slot at \
                     {directory}: use the same path under it."
                )),
                // A relative path is read against the session's own directory.
                (Place::Main, Some(_)) => GateAnswer::pass(),
            },
            Touch::Shell(_) if no_code => GateAnswer::pass(),
            Touch::Shell(command) => {
                if own.is_none() {
                    return self.leased(&id, &served).await;
                }
                let hit = written_by(&command, &gate.cwd)
                    .into_iter()
                    .find_map(|path| match lands(&path) {
                        Place::Main => Some(format!(
                            "That command writes {path} in the main checkout. This job writes \
                             in its own slot at {directory}: use the same path under it."
                        )),
                        Place::Slot(slot) if !held(slot) => Some(not_held(&path, slot)),
                        _ => None,
                    });
                // A `cd` moves every relative write after it, so the directory it ends in is judged.
                let hit = hit.or_else(|| {
                    worked_in(&command, &gate.cwd)
                        .into_iter()
                        .find_map(|entered| match lands(&entered) {
                            Place::Main => Some(format!(
                                "That command works in {entered}, in the main checkout. This \
                                 job writes in its own slot at {directory}: work there."
                            )),
                            Place::Slot(slot) if !held(slot) => Some(not_held(&entered, slot)),
                            _ => None,
                        })
                });
                // **A working directory persists between calls**, so a line that runs something
                // without going anywhere is judged by where the call stands.
                let hit = hit.or_else(|| {
                    run_from(&command, &gate.cwd).and_then(|here| match lands(&here) {
                        Place::Slot(slot) if !held(slot) => Some(not_held(&here, slot)),
                        _ => None,
                    })
                });
                match hit {
                    Some(why) => GateAnswer::deny(why),
                    None => GateAnswer::pass(),
                }
            }
        };
        // A write let through inside any slot the session holds is a file it has written there,
        // for the check of who else writes it. `docs/concepts/fleet.md`, *Write clashes*.
        if let (Some(path), Some(_), GateAnswer::Pass {}) = (written, own, &answer) {
            let inside = match lands(&path) {
                Place::Slot(slot) if held(slot) => {
                    let at = adapter_traits::slot_path(&root, slot);
                    // The pool then names the session on a lease its subagent took, which a
                    // process holder cannot say once it is gone.
                    if own != Some(slot) {
                        let _ = adapters::leasing::note_session(std::path::Path::new(&at), &id);
                    }
                    let whole = absolute(&gate, &path);
                    Some(crate::clashing::repository_relative(&whole, &at, &self.host().home))
                }
                // A relative path is read against the session's own directory.
                Place::Main if !path.starts_with('/') => Some(path.clone()),
                _ => None,
            };
            if let Some(inside) = inside.filter(|inside| !inside.starts_with('/')) {
                let who = crate::clashing::Who::Session(id.clone());
                self.writes().wrote(&who, served.manifest().id().as_str(), [inside], &self.now());
            }
        }
        answer
    }

    /// Setup's session once its root's Manifest is served: bound to it from here
    /// on, so it leases a slot like any other. `None` while there is none.
    async fn set_up_since(
        &self,
        mut session: store::KeptSession,
        hosting: &mut store::KeptHosting,
    ) -> Option<Served> {
        let manifest = self
            .repositories()
            .at(&session.cwd)?
            .manifest()?
            .id()
            .clone();
        let served = self.repositories().serving(manifest.as_str())?;
        hosting.manifest_id = manifest.as_str().to_string();
        // Only Setup's session reaches here, including one started before the mark was kept.
        hosting.setup = true;
        session.manifest_id = Some(hosting.manifest_id.clone());
        {
            let mut store = self.store().lock().await;
            let _ = store.keep_hosting(hosting);
            let _ = store.keep_session(&session);
        }
        let _ = self.published_hosted(&session.id).await;
        Some(served)
    }

    /// Whether the workflow a Job follows declares `carries_no_code`. A Job on no workflow, or one
    /// the repository no longer holds, carries code as it always did.
    pub fn carries_no_code(&self, served: &Served, workflow: Option<&str>) -> bool {
        let Some(workflow) = workflow else { return false };
        served
            .workflows()
            .get(&core_model::WorkflowId::carried(core_model::Ulid::carried(workflow)))
            .is_some_and(|held| held.carries_no_code())
    }

    /// [`Self::carries_no_code`] for the workflow `session` follows, or `session` is a lead. A
    /// session Fleet does not host, or whose repository is not served, carries code.
    pub async fn job_carries_no_code(&self, session: &str) -> bool {
        if self.leads(session).await {
            return true;
        }
        let hosting = self.store().lock().await.hosting(session).ok().flatten();
        let Some(hosting) = hosting else { return false };
        let Some(served) = self.repositories().serving(&hosting.manifest_id) else { return false };
        self.carries_no_code(&served, hosting.workflow.as_deref())
    }

    /// Whether `session` is a lead: the orchestrator of an open sub project. **A lead never lands**,
    /// so it carries no code whatever workflow it follows, and holds no slot.
    pub async fn leads(&self, session: &str) -> bool {
        self.store().lock().await.sub_project_orchestrated_by(session).ok().flatten().is_some()
    }

    /// A first write into the checkout. **Behind everyone already waiting**, so a slot
    /// freed between two of them is not taken by the newer. When the pool is full the
    /// session is queued, and `queueing` leases it a slot when one frees.
    async fn leased(&self, id: &str, served: &Served) -> GateAnswer {
        let queue = self.hosts().slot_queue();
        let manifest = served.manifest().id().as_str();
        // A slot added for a command that is asking is its own until it leases it.
        let held_back = queue.reserved(manifest, Some(id), std::time::Instant::now());
        let taken = match queue.ahead_of(manifest, id) {
            0 if !held_back => self.take_lease(id, served).await,
            _ => Taken::Full,
        };
        match taken {
            Taken::Gone => GateAnswer::pass(),
            Taken::Held { slot, directory } => {
                self.line_left(id).await;
                GateAnswer::deny(waiting_to_move(slot, &directory))
            }
            Taken::Refused(why) => GateAnswer::deny(why),
            Taken::Resumed => GateAnswer::deny(String::from("the job is paused, and only the person resumes it")),
            Taken::Full => {
                let ahead = self.line_joined(manifest, id).await;
                GateAnswer::deny(queued(ahead))
            }
            Taken::Moving(moving) => {
                self.line_left(id).await;
                self.slot_wait_began(id, "move").await;
                GateAnswer::deny(format!(
                    "This job writes only inside a worktree leased for it, and it had none \
                     until this write. Slot {} is leased on branch {} at {}, and Fleet is \
                     moving the job there now. Stop here: make no more writes this turn. Reads \
                     and Fleet's own tools, such as all_done, still work. Agents and background \
                     tasks still working finish first and the move waits for them, so stop any \
                     you no longer need. You will be told when you are in the slot, and then \
                     repeat this write there.",
                    moving.slot, moving.branch, moving.directory
                ))
            }
        }
    }

    /// A session about to be resumed with no slot is given one first, and its process starts in
    /// it. **A resumed session otherwise starts in the main checkout and is moved by whatever its
    /// first tool call is**, which cost it that call and a turn. A full pool, or a line of
    /// sessions already waiting, leaves the hosting as it was and the first write queues as before.
    pub async fn leased_for_resume(
        &self,
        served: &Served,
        hosting: &KeptHosting,
    ) -> KeptHosting {
        let id = hosting.session_id.as_str();
        let manifest = served.manifest().id().as_str();
        let queue = self.hosts().slot_queue();
        let unleased = hosting.lease_slot.is_none() && mode_of(&hosting.mode) != SessionMode::Plan;
        // A Job that carries no code, a lead among them, wakes where it stands: it writes nothing
        // a slot holds, and a lead wakes on every child's notice.
        if !unleased || self.job_carries_no_code(id).await {
            return hosting.clone();
        }
        // Behind a line already: the call is raised now, and the first write queues as before.
        if queue.ahead_of(manifest, id) != 0 {
            self.line_joined(manifest, id).await;
            return hosting.clone();
        }
        match self.take_lease(id, served).await {
            // No process runs yet, so there is nothing to move.
            Taken::Moving(_) => self.hosts().of(id).state().moving = None,
            Taken::Held { .. } => {}
            Taken::Full => {
                self.line_joined(manifest, id).await;
                return hosting.clone();
            }
            Taken::Refused(_) | Taken::Gone | Taken::Resumed => return hosting.clone(),
        }
        self.line_left(id).await;
        match self.session_and_hosting(id).await {
            Ok((_, leased)) => leased,
            Err(_) => hosting.clone(),
        }
    }

    /// The session is in the repository's line for a slot, and the person has been asked what to
    /// do about it if this is its first time there. How many are ahead of it.
    pub(super) async fn line_joined(&self, manifest: &str, id: &str) -> usize {
        let queue = self.hosts().slot_queue();
        let since = self.instant();
        let (mut ahead, placed) = queue.join(manifest, id, &since);
        if let Some(place) = placed {
            self.line_kept(manifest, id, place, &since).await;
            ahead = queue.ahead_of(manifest, id);
            self.slot_wait_began(id, "line").await;
            let _ = self.published_hosted(id).await;
        }
        // A slot may have been given back between the lease and the join.
        queue.freed();
        ahead
    }

    /// Lease a slot for the session and cut its branch. **One at a time**, so
    /// two writes in one turn lease one slot. Shared by the gate and by the grant
    /// that serves a queued session, which is why it answers a verdict and not a
    /// [`GateAnswer`]. **A paused session is refused**: no write or message lifts a pause.
    pub(super) async fn take_lease(&self, id: &str, served: &Served) -> Taken {
        self.lease_taken(id, served, false).await
    }

    /// [`Self::take_lease`] for the person's Resume of a paused Job, at once or when the line grants
    /// the slot. **The only lease that seats a paused Job**: any other finds it paused and refuses.
    pub(super) async fn take_lease_resuming(&self, id: &str, served: &Served) -> Taken {
        self.lease_taken(id, served, true).await
    }

    async fn lease_taken(&self, id: &str, served: &Served, resuming: bool) -> Taken {
        let runtime = self.hosts().of(id);
        let _one_at_a_time = runtime.lease.lock().await;
        let Ok((session, mut hosting)) = self.session_and_hosting(id).await else {
            return Taken::Gone;
        };
        if session.state == store::SessionState::Ended {
            return Taken::Gone;
        }
        if let Some(slot) = hosting.lease_slot {
            return Taken::Held {
                slot,
                directory: Self::directory_of(served, &hosting),
            };
        }
        if hosting.paused_at.is_some() && !resuming {
            return Taken::Refused(String::from("the job is paused, and only the person resumes it"));
        }
        let pool = self.slot_pool(served);
        // **A paused session is seated on its own branch at the tip**, not on a fresh one.
        let parked_on = hosting.paused_at.is_some().then(|| hosting.lease_branch.clone()).flatten();
        let leased = match &parked_on {
            Some(branch) => self.vcs().lease_existing_slot(&pool, branch, id),
            None => match WorktreeSpec::for_job(served.root(), &format!("session-{}", &id[..8])) {
                Ok(spec) => self.vcs().lease_slot(&pool, &spec, id),
                Err(why) => return Taken::Refused(format!("no slot could be named: {why:?}")),
            },
        };
        let (slot, directory, branch) = match leased {
            Ok(SlotLeased::Took { slot, worktree, .. }) => (
                slot,
                worktree.path().to_string(),
                worktree.branch().to_string(),
            ),
            Ok(SlotLeased::Full) => return Taken::Full,
            Err(why) => {
                return Taken::Refused(format!("A slot could not be leased for this write: {why}"))
            }
        };
        // A pause with no slot kept no branch, so the lease above was a fresh one but the Job was paused all the same.
        let was_paused = hosting.paused_at.is_some();
        hosting.paused_at = None;
        hosting.paused_resuming = false;
        hosting.lease_slot = Some(slot);
        hosting.lease_branch = Some(branch.clone());
        let now = self.now().as_str().to_string();
        let titled = session.title.clone();
        {
            let mut store = self.store().lock().await;
            let _ = store.keep_hosting(&hosting);
            let manifest = hosting.manifest_id.clone();
            for (kind, target) in [("slot", slot.to_string()), ("branch", branch.clone())] {
                let _ = store.attach(
                    &KeptAttachment {
                        holder: Holder::session(id),
                        kind: kind.into(),
                        manifest_id: manifest.clone(),
                        target,
                        state: AttachmentState::Standing,
                        detail: Default::default(),
                        since: now.clone(),
                        changed_at: now.clone(),
                    },
                    true,
                );
            }
            let mut row = session;
            if row.cwd != directory {
                runtime.state().left = Some(std::mem::replace(&mut row.cwd, directory.clone()));
            }
            row.last_seen_at = now;
            let _ = store.keep_session(&row);
        }
        self.session_slot(id, titled, Some(hosting.manifest_id.clone()), slot, true);
        // No process runs and none is moved: the Resume (`pause_lifted`) sends what it has to the
        // Job, and that starts its process in this directory.
        if was_paused {
            let _ = self.published_hosted(id).await;
            return Taken::Resumed;
        }
        let moving = Move {
            slot,
            branch: branch.clone(),
            directory,
            // A subagent's write with the agent's own turn over, or a grant to an idle Job.
            held: matches!(runtime.state().turn, ipc::SessionTurn::Idle),
        };
        runtime.state().moving = Some(moving.clone());
        self.row_put(
            id,
            SessionRow::Lease {
                id: self.row_id(id),
                at: self.instant(),
                slot,
                branch,
            },
        )
        .await;
        let _ = self.published_hosted(id).await;
        Taken::Moving(moving)
    }
}

/// What taking a session's lease came to.
pub(super) enum Taken {
    /// Leased now, and `Runtime::moving` says the session is to be moved into it.
    Moving(Move),
    /// It held a slot already.
    Held { slot: u32, directory: String },
    /// It was paused and holds its slot again: the person's Resume, at once or from the line.
    Resumed,
    /// Every slot is held.
    Full,
    /// The pool would not lease, and why.
    Refused(String),
    /// The session is ended or unreadable, and has no use for a slot.
    Gone,
}

/// The files Setup's session writes in the checkout, by name at any depth, plus
/// `.git/info/exclude` (the owner, 14 Oct 2026: a monorepo has one `armada.yml` per app).
const SETUP_NAMES: [&str; 2] = ["armada.yml", ".gitignore"];

/// A file tool's path, made absolute against where the call stands, `.` and `..` resolved.
fn absolute(gate: &SessionGate, path: &str) -> String {
    match path.starts_with('/') {
        true => normalised(path),
        false => normalised(&format!("{}/{path}", gate.cwd.trim_end_matches('/'))),
    }
}

/// Whether `at`, absolute and normalised, is a setup file of `root`'s own checkout. Nothing
/// under a slot, and nothing else under `.git`.
fn setup_file(at: &str, root: &str) -> bool {
    let root = root.trim_end_matches('/');
    if place_of(at, root) != Place::Main || at == root {
        return false;
    }
    if at == format!("{root}/.git/info/exclude") {
        return true;
    }
    let named = at.rsplit('/').next().unwrap_or_default();
    !at.starts_with(&format!("{root}/.git/")) && SETUP_NAMES.contains(&named)
}

/// Whether `at`, absolute and normalised, is one of a Job's own pages in `root`'s checkout: under
/// `.armada/documents/`, which git ignores, so writing it changes nothing in the repository.
fn own_page(at: &str, root: &str) -> bool {
    let root = root.trim_end_matches('/');
    place_of(at, root) == Place::Main && at.starts_with(&format!("{root}/.armada/documents/")) && !at.contains("/../")
}

/// A project's first mate's call: **a write lands only under its own `folder`**, its pages under
/// `.armada/documents/` there and its scratch files. A shell line passes where [`kept_inside`] reads it.
/// **Its harness folder is refused** (`adapters::project_skills::HARNESS_DIR`): the skills there are
/// links into its project's checkouts, and its settings are not its own to change.
fn first_mate_wrote(gate: &SessionGate, folder: &str) -> GateAnswer {
    let folder = normalised(folder);
    let held = folder.len() > 1;
    let harness = adapters::project_skills::HARNESS_DIR;
    let own = |path: &str| inside(path, &folder) && !inside(path, &format!("{folder}/{harness}"));
    match touch(gate) {
        Touch::Nothing => GateAnswer::pass(),
        Touch::File(path) if held && own(&absolute(gate, &path)) => GateAnswer::pass(),
        Touch::Shell(command) if held && !command.contains(harness) && kept_inside(&command, &gate.cwd, &folder) => GateAnswer::pass(),
        Touch::File(_) | Touch::Shell(_) => GateAnswer::deny(format!(
            "A first mate writes only under its own folder, {folder}, and never in its {harness} there. Write a \
             page under {folder}/.armada/documents/ and a scratch file anywhere else under {folder}, with the \
             Write or Edit tool. A shell line that names a path outside it, a variable, a `~`, a `..` or a \
             pattern, or runs an interpreter, is refused."
        )),
    }
}

/// Setup's session's call, before `root` has a Manifest. A relative path is read
/// against where the call stands.
fn setting_up(gate: &SessionGate, root: &str) -> GateAnswer {
    let root = root.trim_end_matches('/');
    match touch(gate) {
        Touch::Nothing => GateAnswer::pass(),
        Touch::File(path) if setup_file(&absolute(gate, &path), root) => GateAnswer::pass(),
        Touch::File(_) | Touch::Shell(_) => GateAnswer::deny(format!(
            "Until this repository's armada.yml is served, this job writes only a file named \
             armada.yml or .gitignore anywhere under {root}, and {root}/.git/info/exclude, with \
             the Write or Edit tool. Nothing else is written here."
        )),
    }
}

/// **A check runs in the background, so the person can reach the session while it runs**
/// (#2415). The harness wakes the session when it ends. A subagent's call is left alone: one
/// handed a background result ends its turn and reports before the check has finished. A line
/// that also writes is refused, since backgrounding it would hide whether the write happened.
fn in_the_background(gate: &SessionGate, mode: SessionMode) -> Option<GateAnswer> {
    let command = gate.tool_input.get("command").and_then(|said| said.as_str())?;
    if gate.tool_name != "Bash" || gate.agent_id.is_some() || gate.in_background() {
        return None;
    }
    match adapters::check_line(command) {
        adapters::CheckLine::NoCheck => None,
        adapters::CheckLine::Alone => Some(GateAnswer::rewrite(
            gate.backgrounded(),
            mode == SessionMode::Ask,
            "Fleet runs a check in the background, so the person can reach the job while it runs.",
        )),
        adapters::CheckLine::Chained => Some(GateAnswer::deny(
            "A check runs in the background, so the person can reach this job while it runs. \
             Run the check on a line of its own, then the rest once you are told it ended.",
        )),
    }
}

fn not_held(path: &str, slot: u32) -> String {
    format!(
        "{path} is in slot {slot}, which is not leased by this job or by anything it \
         started. Lease a slot for it with `armada worktree lease <branch>`, or write in the \
         slot this job already holds."
    )
}

fn queued(ahead: usize) -> String {
    let place = match ahead {
        0 => String::from("first in the queue"),
        n => format!("{n} ahead of it in the queue"),
    };
    format!(
        "Every worktree slot is in use, so this job waits for one. It is {place}. End your \
         turn now and say nothing to the owner about it: no waiting_for item and no question, \
         since waiting is the default and Fleet sends this job nothing while it waits. Reads \
         and Fleet's own tools still work. When a slot frees, Fleet moves the job there and \
         tells it once, and then it repeats this write."
    )
}

fn waiting_to_move(slot: u32, directory: &str) -> String {
    format!(
        "Slot {slot} is leased for this job at {directory}, and Fleet is moving the job \
         there once its agents and background tasks have finished. Make no more writes this \
         turn: you will be told when you are in the slot."
    )
}
