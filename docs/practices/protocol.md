# Protocol: the Fleet/Bridge seam

Armada has exactly one place where Fleet's types leave Rust: the wire between
Fleet (the daemon) and its clients, Bridge (the native desktop app) and Pocket
(the phone app). Every other boundary in the system is a function call or a
file. This one is a process boundary between binaries with independent release
cadence and independent lifetimes, and everything in this document exists
because that combination has already gone wrong once, in v1, and cost real
debugging time figuring out which side was lying.

Bridge links `crates/ipc`, so it shares Fleet's types. Pocket's types are
generated from them. **The Electron Bridge kept a hand-written
TypeScript copy in `classic-final:packages/protocol` and is deleted.** An entry below that
names the Electron Bridge's half cites it at the tag `classic-final`.

If your change touches `crates/ipc`, the route table in
`crates/api/src/routes/`, or the WebSocket event stream, read this first.

<!-- split: one file per section; re-run the split on the whole doc -->

| Section |
|---|
| [The protocol ID](protocol/the-protocol-id.md) |
| [DTOs, not domain types](protocol/dtos-not-domain-types.md) |
| [Pocket's wire types are generated](protocol/pockets-wire-types-are-generated.md) |
| [Changes that read like they break nothing](protocol/changes-that-read-like-they-break-nothing.md) |
| [What Bridge does with the ID it reads](protocol/what-bridge-does-with-the-id-it-reads.md) |
| [Why a mismatch is dangerous here specifically](protocol/why-a-mismatch-is-dangerous-here-specifically.md) |
| [The v0 lifeboat](protocol/the-v0-lifeboat.md) |
| [The first socket: the fleet's facts](protocol/the-first-socket-the-fleets-facts.md) |
| [The unmeasured risk: the WebSocket sink has no back-pressure](protocol/the-unmeasured-risk-the-websocket-sink-has-no-back-pressure.md) |
| [The run sockets: one run, one server](protocol/the-run-sockets-one-run-one-server.md) |
| [The Helm socket: retired](protocol/the-helm-socket-retired.md) |
| [The Commander routes and the wave routes: gone](protocol/the-commander-routes-and-the-wave-routes-gone.md) |
| [Changes before IDs](protocol/changes-before-ids.md) |
| Protocols 10.x to 21.x, archived: `git show ecfffb2c1ebd:docs/practices/protocol/protocol-<major>-<minor>-<title>.md` |
| [Other things specific to this seam](protocol/other-things-specific-to-this-seam.md) |
| [Protocol 22.0: a task in between, a task that failed, and the Record's two new signers](protocol/protocol-22-0-a-task-in-between-a-task-that-failed-and-the-records-two.md) |
| [Protocol 22.1: the merge line, read off disk](protocol/protocol-22-1-the-merge-line-read-off-disk.md) |
| [Protocol 23.0: a node sits inside a Zone or a Cluster](protocol/protocol-23-0-a-node-sits-inside-a-zone-or-a-cluster.md) |
| [Protocol 23.1: a Drone per task, and the task a change moved](protocol/protocol-23-1-a-drone-per-task-and-the-task-a-change-moved.md) |
| [Protocol 23.2: what landed, and what was sent back](protocol/protocol-23-2-what-landed-and-what-was-sent-back.md) |
| [Protocol 23.3: the files a fix holds off the Jobs that hit its test](protocol/protocol-23-3-the-files-a-fix-holds-off-the-jobs-that-hit-its-test.md) |
| [Protocol 23.4: groups, a task that failed, and two acts on them](protocol/protocol-23-4-groups-a-task-that-failed-and-two-acts-on-them.md) |
| [Protocol 23.5: a pull request's title and comment count, after it merges](protocol/protocol-23-5-a-pull-requests-title-and-comment-count-after-it-merges.md) |
| [Protocol 23.6: a model per task, and a person's edit to a task](protocol/protocol-23-6-a-model-per-task-and-a-persons-edit-to-a-task.md) |
| [Protocol 23.7: one Check's log on a merge line](protocol/protocol-23-7-one-checks-log-on-a-merge-line.md) |
| [Protocol 23.8: the proposal is what runs](protocol/protocol-23-8-the-proposal-is-what-runs.md) |
| [Protocol 23.9: a node is added inside a Zone](protocol/protocol-23-9-a-node-is-added-inside-a-zone.md) |
| [Protocol 23.10: several Drones at once, and one of them addressed](protocol/protocol-23-10-several-drones-at-once-and-one-of-them-addressed.md) |
| [Protocol 23.11: a Drone resting at the gate, and turns nobody counted](protocol/protocol-23-11-a-drone-resting-at-the-gate-and-turns-nobody-counted.md) |
| [Protocol 23.12: a Job's retro, and who acted](protocol/protocol-23-12-a-jobs-retro-and-who-acted.md) |
| [Protocol 23.13: an Epic's wave, released in one press](protocol/protocol-23-13-an-epics-wave-released-in-one-press.md) |
| [Protocol 23.14: each wave's line, and the order a wave waits in](protocol/protocol-23-14-each-waves-line-and-the-order-a-wave-waits-in.md) |
| [Protocol 23.15: where a retro item's fix lands](protocol/protocol-23-15-where-a-retro-items-fix-lands.md) |
| [Protocol 23.17: a person reshapes the slot pool](protocol/protocol-23-17-a-person-reshapes-the-slot-pool.md) |
| [Protocol 23.18: walk notes, kept on the Job, and a server started for review](protocol/protocol-23-18-walk-notes-kept-on-the-job-and-a-server-started-for.md) |
| [Protocol 23.19: a step's phase, and the grants a canvas draws](protocol/protocol-23-19-a-steps-phase-and-the-grants-a-canvas-draws.md) |
| [Protocol 23.20: a step tuned at the press](protocol/protocol-23-20-a-step-tuned-at-the-press.md) |
| [Protocol 23.21: a branch that does not exist yet](protocol/protocol-23-21-a-branch-that-does-not-exist-yet.md) |
| [Protocol 23.22: where an approved Job lands, set once](protocol/protocol-23-22-where-an-approved-job-lands-set-once.md) |
| [Protocol 23.23: the harness a step runs under](protocol/protocol-23-23-the-harness-a-step-runs-under.md) |
| [Protocol 23.24: how the work leaves the worktree, as approved](protocol/protocol-23-24-how-the-work-leaves-the-worktree-as-approved.md) |
| [Protocol 23.25: a note sent back to the proposer](protocol/protocol-23-25-a-note-sent-back-to-the-proposer.md) |
| [Protocol 23.27: a retro item says where it stands](protocol/protocol-23-27-a-retro-item-says-where-it-stands.md) |
| [Protocol 23.26: a retro item has parts, and a person answers it](protocol/protocol-23-26-a-retro-item-has-parts-and-a-person-answers-it.md) |
| [Protocol 23.28: a workflow definition saved, and the folders read again](protocol/protocol-23-28-a-workflow-definition-saved-and-the-folders-read-again.md) |
| [Protocol 23.29: a Scout reads a stranded slot](protocol/protocol-23-29-a-scout-reads-a-stranded-slot.md) |
| [Protocol 23.33: where a workflow came from, one read whole, and a start that leaves out](protocol/protocol-23-33-where-a-workflow-came-from-one-read-whole-and-a-start.md) |
| [Protocol 23.34: Helm is told when a person is on Workflows](protocol/protocol-23-34-helm-is-told-when-a-person-is-on-workflows.md) |
| [Protocol 23.30: a Scout's Finding picked up](protocol/protocol-23-30-a-scouts-finding-picked-up.md) |
| [Protocol 23.31: what a step does, in words](protocol/protocol-23-31-what-a-step-does-in-words.md) |
| [Protocol 23.35: Accept changes the Kit](protocol/protocol-23-35-accept-changes-the-kit.md) |
| [Protocol 23.36: a merge held behind a need](protocol/protocol-23-36-a-merge-held-behind-a-need.md) |
| [Protocol 23.37: Clear commits uncommitted files](protocol/protocol-23-37-clear-commits-uncommitted-files.md) |
| [Protocol 23.39: pause and resume a Job](protocol/protocol-23-39-pause-and-resume-a-job.md) |
| [Protocol 23.40: who asked for a run, and a Drone's asked runs](protocol/protocol-23-40-who-asked-for-a-run-and-a-drones-asked-runs.md) |
| [Protocol 23.41: the hub on the merge line](protocol/protocol-23-41-the-hub-on-the-merge-line.md) |
| [Protocol 23.42: acting on main's red, and what merged](protocol/protocol-23-42-acting-on-mains-red-and-what-merged.md) |
| [Protocol 23.43: the job ledger](protocol/protocol-23-43-the-job-ledger.md) |
| [Protocol 23.44: a held red, and each merge's run on main](protocol/protocol-23-44-a-held-red-and-each-merges-run-on-main.md) |
| [Protocol 23.46: needs on the job ledger](protocol/protocol-23-46-needs-on-the-job-ledger.md) |
| [Protocol 23.48: acts on a pull request](protocol/protocol-23-48-acts-on-a-pull-request.md) |
| [Protocol 23.49: a job Fleet hosts](protocol/protocol-23-49-a-job-fleet-hosts.md) |
| [Protocol 23.50: taking a Job over](protocol/protocol-23-50-taking-a-job-over.md) |
| [Protocol 23.51: a session started on a Job, and the commands an agent names](protocol/protocol-23-51-a-session-started-on-a-job-and-the-commands-an-agent.md) |
| [Protocol 23.52: a job's name](protocol/protocol-23-52-a-jobs-name.md) |
| [Protocol 23.56: a command and a compaction in a terminal job's thread](protocol/protocol-23-56-a-command-and-a-compaction-in-a-terminal-jobs-thread.md) |
| [Protocol 23.58: Triggers on the wire](protocol/protocol-23-58-triggers-on-the-wire.md) |
| [Protocol 23.69: a job forked from an ended one](protocol/protocol-23-69-a-job-forked-from-an-ended-one.md) |
| [Protocol 23.62: a mod that is out of date](protocol/protocol-23-62-a-mod-that-is-out-of-date.md) |
| [Protocol 23.64: Checks reported while they wait](protocol/protocol-23-64-checks-reported-while-they-wait.md) |
| [Protocol 23.68: steps added to one Job, and the repository's Draft default](protocol/protocol-23-68-steps-added-to-one-job-and-the-repositorys-draft-default.md) |
| [Protocol 23.68: a failed Trigger's repair on the wire](protocol/protocol-23-68-a-failed-triggers-repair-on-the-wire.md) |
| [Protocol 23.68: a Trigger that blocks holds the Job](protocol/protocol-23-68-a-trigger-that-blocks-holds-the-job.md) |
| [Protocol 23.68: a draft default for pull requests](protocol/protocol-23-68-a-draft-default-for-pull-requests.md) |
| [A saved Trigger runs a Drone](protocol/a-saved-trigger-runs-a-drone.md) |
| [Protocol 23.78: a Job's retro in its thread](protocol/protocol-23-78-a-jobs-retro-in-its-thread.md) |
| [Protocol 23.77: Start Job on a retro item](protocol/protocol-23-77-start-job-on-a-retro-item.md) |
| [Protocol 23.78: a slash command run in a terminal Job](protocol/protocol-23-78-a-slash-command-run-in-a-terminal-job.md) |
| [Protocol 23.89: a run's end is a row in the thread](protocol/protocol-23-89-a-runs-end-is-a-row-in-the-thread.md) |
| [Protocol 23.88: a Job's run is on a terminal](protocol/protocol-23-88-a-jobs-run-is-on-a-terminal.md) |
| [Protocol 23.76: a shell block run from a Job's thread](protocol/protocol-23-76-a-shell-block-run-from-a-jobs-thread.md) |
| [Protocol 23.75: a Job's Checks](protocol/protocol-23-75-a-jobs-checks.md) |
| [Protocol 23.74: a guided review of the open retro items](protocol/protocol-23-74-a-guided-review-of-the-open-retro-items.md) |
| [Protocol 23.87: one file of a pull request, read when it is opened](protocol/protocol-23-87-one-file-of-a-pull-request-read-when-it-is-opened.md) |
| [Protocol 23.86: a Job's standing, and the replied and done items](protocol/protocol-23-86-a-jobs-standing-and-the-replied-and-done-items.md) |
| [Protocol 23.85: the model a hosted Job resolved](protocol/protocol-23-85-the-model-a-hosted-job-resolved.md) |
| [Protocol 23.83: a pull request's page and the writes on it](protocol/protocol-23-83-a-pull-requests-page-and-the-writes-on-it.md) |
| [Protocol 23.81: write clashes between agents](protocol/protocol-23-81-write-clashes-between-agents.md) |
| [Protocol 23.80: a Job an agent started](protocol/protocol-23-80-a-job-an-agent-started.md) |
| [Protocol 23.84: a Job's running turn stopped](protocol/protocol-23-84-a-jobs-running-turn-stopped.md) |
| [Protocol 23.92: a Job paused and resumed](protocol/protocol-23-92-a-job-paused-and-resumed.md) |
| [Protocol 23.93: a Job's shared terminal](protocol/protocol-23-93-a-jobs-shared-terminal.md) |
| [Protocol 23.94: a workflow kept for one project](protocol/protocol-23-94-a-workflow-kept-for-one-project.md) |
| [Protocol 23.95: a workflow edited as a draft and published](protocol/protocol-23-95-a-workflow-edited-as-a-draft-and-published.md) |
| [Protocol 23.96: a workflow with versions and a base](protocol/protocol-23-96-a-workflow-with-versions-and-a-base.md) |
| [Protocol 23.97: moving running Jobs to a new workflow version](protocol/protocol-23-97-moving-running-jobs-to-a-new-workflow-version.md) |
| [Protocol 23.79: a Job forked at a message](protocol/protocol-23-79-a-job-forked-at-a-message.md) |
| [Protocol 23.73: Skill and Drone steps run](protocol/protocol-23-73-skill-and-drone-steps-run.md) |
| [Protocol 23.72: repair on an added step](protocol/protocol-23-72-repair-on-an-added-step.md) |
| [Protocol 23.70: the merge queue on the hub](protocol/protocol-23-70-the-merge-queue-on-the-hub.md) |
| [Protocol 23.71: a Job's question answered](protocol/protocol-23-71-a-jobs-question-answered.md) |
| [Merge pressed while the forge's checks run](protocol/merge-pressed-while-the-forges-checks-run.md) |
| [Mods: a theme or a layout a job can make](protocol/mods-a-theme-or-a-layout-a-job-can-make.md) |
| [settings.json: every Machine setting, described and saved](protocol/settings-json-every-machine-setting-described-and-saved.md) |
| [A call's arguments are no longer served](protocol/a-calls-arguments-are-no-longer-served.md) |
| [Autopilot: a repository works its own backlog](protocol/autopilot-a-repository-works-its-own-backlog.md) |
| [A Job's Now: what runs, what is wrong, what it waits on](protocol/a-jobs-now-what-runs-what-is-wrong-what-it-waits-on.md) |
| [Autopilot's follow-ups](protocol/autopilots-follow-ups.md) |
| [Routing a thought: Helm reads words for where they belong](protocol/routing-a-thought-helm-reads-words-for-where-they-belong.md) |
| [Helm's message box: files, tags, model and effort, the `/` list](protocol/helms-message-box-files-tags-model-and-effort-the-list.md) |
| [The plan's windows, and what the limit holds](protocol/the-plans-windows-and-what-the-limit-holds.md) |
| [The Job model steps down](protocol/the-job-model-steps-down.md) |
| [A Job's own default model](protocol/a-jobs-own-default-model.md) |
| [A Job's harness](protocol/a-jobs-harness.md) |
| [The Fleet's timeline: kept as it happens, read as a window](protocol/the-fleets-timeline-kept-as-it-happens-read-as-a-window.md) |
| [When a Job's Drone was last told](protocol/when-a-jobs-drone-was-last-told.md) |
| [A Job's missing tools](protocol/a-jobs-missing-tools.md) |
| [A stranded slot's last holder, and whether Fleet told it](protocol/a-stranded-slots-last-holder-and-whether-fleet-told-it.md) |
| [An agent lists Jobs in a line each](protocol/an-agent-lists-jobs-in-a-line-each.md) |
| [An agent lists features in a line each](protocol/an-agent-lists-features-in-a-line-each.md) |
| [What a Job is doing, from its tool calls](protocol/what-a-job-is-doing-from-its-tool-calls.md) |
| [A Job's build record](protocol/a-jobs-build-record.md) |
| [A Job's plan and its file touches](protocol/a-jobs-plan-and-its-file-touches.md) |
| [Protocol 23.91: a Job's request is read, and its workflow is on the record](protocol/protocol-23-91-a-jobs-request-is-read-and-its-workflow-is-on-the-record.md) |
| [A terminal's permission prompt is a call](protocol/a-terminals-permission-prompt-is-a-call.md) |
| [A Job whose settings hooks are skipped](protocol/a-job-whose-settings-hooks-are-skipped.md) |
| [Helm is a Job](protocol/helm-is-a-job.md) |
| [A waiting item's steps](protocol/a-waiting-items-steps.md) |
| [A Job moves to another repository](protocol/a-job-moves-to-another-repository.md) |
| [A Job hands off to a new one](protocol/a-job-hands-off-to-a-new-one.md) |
| [An issue is named by its tracker's reference](protocol/an-issue-is-named-by-its-trackers-reference.md) |
| [Saved issue queries and the query writer](protocol/saved-issue-queries-and-the-query-writer.md) |
| [A Job's kept follow-ups, and settling one](protocol/a-jobs-kept-follow-ups-and-settling-one.md) |
| [A bay's history: the pool's own record, and the slot's reflog](protocol/a-bays-history-the-pools-own-record-and-the-slots-reflog.md) |
| [A Job walks any page: `steps` on `show_window`](protocol/a-job-walks-any-page-steps-on-show-window.md) |
| [A Job's window: origins and a sign-in](protocol/a-jobs-window-origins-and-a-sign-in.md) |
| [The Reviews tab: the lists waiting on a person, a page's threads and a review's comments](protocol/the-reviews-tab-the-lists-waiting-on-a-person-a-pages-threads-and-a.md) |
| [The Reviews tab: agent runs and review tools](protocol/the-reviews-tab-agent-runs-and-review-tools.md) |
| [The review tools a rule runs on a pull request: `mark_check_finding`, the `pr_checks` row and `review_checks`](protocol/the-checks-a-rule-runs-on-a-pull-request.md) |
| [A comment on several lines, and a fix for a finding](protocol/a-comment-on-several-lines-and-a-fix-for-a-finding.md) |
| [Change sets, an overview and practices: three run kinds and a catalogue](protocol/change-sets-an-overview-and-practices.md) |
| [A Job's running Check: its log live, and a stop](protocol/a-jobs-running-check-its-log-live-and-a-stop.md) |
| [A Job's reach past its slots: the folder answers](protocol/a-jobs-reach-past-its-slots-the-folder-answers.md) |
| [A Job follows the Jobs its plan was handed to](protocol/a-job-follows-the-jobs-its-plan-was-handed-to.md) |
| [A Job waits on another](protocol/a-job-waits-on-another.md) |
| [A Job reads and commands the Jobs it started](protocol/a-job-reads-and-commands-the-jobs-it-started.md) |
| [A full pool shows a wait: `slot_wait`](protocol/a-full-pool-shows-a-wait-slot-wait.md) |
| [A Job's delivery question](protocol/a-jobs-delivery-question.md) |
| [A Job starts on its start card](protocol/a-job-starts-on-its-start-card.md) |
| [A sketch wireframes a screen: the `screen` node](protocol/a-sketch-wireframes-a-screen-the-screen-node.md) |
| [A sketch draws HTML in the repository's styles: the `mock` node, `get_style_sources` and `get_kept_styles`](protocol/a-sketch-draws-html-the-mock-node.md) |
| [A sketch reads the design catalogue: `get_design_catalogue`](protocol/a-sketch-reads-the-design-catalogue.md) |
| [The Design place reads its library: `get_design_library`, `propose_component` and `answer_component`](protocol/the-design-place-reads-its-library.md) |
| [Autopilot starts Sessions, not Jobs](protocol/autopilot-starts-sessions-not-jobs.md) |
| [Sessions absorb Jobs, group 1: the Job arms and piloting a Job leave the wire](protocol/sessions-absorb-jobs-group-1-the-job-arms-and-piloting-a-job-leave-the.md) |
| [Sessions absorb Jobs, group 2: the Job surface leaves the wire](protocol/sessions-absorb-jobs-group-2-the-job-surface-leaves-the-wire.md) |
| [A Job's Loadout](protocol/a-jobs-loadout.md) |
| [A Job's attachment history](protocol/a-jobs-attachment-history.md) |
| [Needs are deleted](protocol/needs-are-deleted.md) |
| [A write clash's file is read as two patches](protocol/a-write-clashs-file-is-read-as-two-patches.md) |
| [Usage a turn at a time](protocol/usage-a-turn-at-a-time.md) |
| [The usage summary](protocol/the-usage-summary.md) |
| [The usage rules](protocol/the-usage-rules.md) |
| [What the burn was spent on](protocol/what-the-burn-was-spent-on.md) |
| [The waste in the burn](protocol/the-waste-in-the-burn.md) |
| [Settings that change the burn](protocol/settings-that-change-the-burn.md) |
| [A Job's burn over time](protocol/a-jobs-burn-over-time.md) |
| [Where a Job's time went](protocol/where-a-jobs-time-went.md) |
| [A question kept whole: the `kept` ask state](protocol/a-question-refused-for-a-walk-is-kept-whole.md) |
| [Sessions are called Jobs: four tools listed under new names](protocol/sessions-are-called-jobs-four-tools-listed-under-new-names.md) |
| [Every file of a pull request, read as its patch](protocol/every-file-of-a-pull-request-read-as-its-patch.md) |
| [A walk's notes, sent as one turn: `send_session_notes`](protocol/a-walks-notes-sent-as-one-turn.md) |
| [The owner's notes on a pull request's lines: `list_pull_request_notes` and four more](protocol/the-owners-notes-on-a-pull-requests-lines.md) |
| [What Fleet remembers of a pull request: seen heads, viewed files, his review, the inbox, the compare and layouts](protocol/what-fleet-remembers-of-a-pull-request.md) |
| [The disk in `get_health`: free space, the two floors, the last pass and what the next would drop](protocol/the-disk-in-get-health.md) |
| [A Job's MCP servers: `get_session_mcp`, `act_on_session_mcp`](protocol/a-jobs-mcp-servers.md) |
| [A Job's quick replies: `get_session_quick`](protocol/a-jobs-quick-replies.md) |
| [A background act's failure: `act.failed`](protocol/a-background-acts-failure-act-failed.md) |
| [Kit's Add and Remove: a plugin or a skill](protocol/kit-add-and-remove-a-plugin-or-a-skill.md) |
| [A Kit piece's file: `get_kit_file`, `save_kit_file`, `open_kit_piece`](protocol/a-kit-pieces-file-read-saved-and-opened.md) |
| [The shared home: Kit's rows against it, three acts, and what syncs](protocol/the-shared-home.md) |
| [Kit over the Mac link: each kind's switch, each row against every linked Mac, and a clash settled](protocol/kit-over-the-mac-link.md) |
| [A Mod Job: `start_mod_session`, `mod` and `made_by`](protocol/a-mod-job.md) |
| [A Job is judged on demand: `ask_judge`, `send_judge_note`, `dismiss_judge_note`, `mark_judge_read`](protocol/a-job-is-judged-on-demand.md) |
| [An aside to a Job: `ask_aside`, `list_asides`, `tell_aside`, `session.aside`](protocol/an-aside-to-a-job.md) |
| [The agents' account signed out: `agent_sign_in.changed`, `get_agent_sign_in`, `start_agent_sign_in`](protocol/the-agents-account-signed-out.md) |
| [A harness installed and signed in: `get_harness_setup`, `install_harness`, `sign_in_harness`, `harness_setup.changed`](protocol/a-harness-installed-and-signed-in.md) |
| [Each harness in the plan reading: `PlanUsage.harnesses`](protocol/each-harness-in-the-plan-reading.md) |
| [A repository's app, run from Bridge: `list_app_runs`, `start_app_run`, `app_run.changed` and four more](protocol/a-repositorys-app-run-from-bridge.md) |
| [What a workflow lands in: `WorkflowSummary.lands`](protocol/what-a-workflow-lands-in.md) |
| [How a Job started, and when each step began: `SessionRecord.started`, `SessionRecord.workflow_visits`](protocol/how-a-job-started-and-when-each-step-began.md) |
| [The step a Job is on, in its column: `SessionRecord.workflow_strip`, `StepReading.warning`](protocol/the-step-a-job-is-on-in-its-column.md) |
| [Projects: tasks and linked issues, across repositories](protocol/projects.md) |
| [His other Macs, Fleet's half: `share_sessions` and seven more](protocol/his-other-macs-fleets-half.md) |
| [The Workflows page: `get_workflow_steps`, `delete_workflow_copy`, `reset_workflow_copy`](protocol/the-workflows-page.md) |
| [Triggers leave the wire](protocol/triggers-leave-the-wire.md) |
| [The pull request a plan's group lands in: `lands_in`](protocol/the-pull-request-a-plan-groups-lands-in.md) |
| [The Job browser: seven acts held for Bridge, `answer_browser_request`, a page's ask in Needs you, and the `browser_reminder` row](protocol/the-job-browser.md) |
| [Several Jobs started in one call: `jobs` on `start_another_session`](protocol/several-jobs-started-in-one-call.md) |
| [Autopilot's boxes: `on_autopilot` and `decisions`](protocol/autopilot-boxes.md) |
| [Autopilot's reports box and weekly cap: `on_autopilot.reports`, `weekly_cap_percent`, `weekly`](protocol/autopilot-reports-and-weekly-cap.md) |
| [Autopilot's answers: `get_autopilot_decisions`, `review_autopilot_decision`, `override_autopilot_decision`](protocol/autopilot-decisions.md) |
| [Sleep leaves the wire](protocol/sleep-leaves-the-wire.md) |
| [A Job's several terminals: `terminal` and `new`, `list_terminals`, `rename_terminal`](protocol/a-jobs-several-terminals.md) |
| [How he works with Jobs, and a question offered as pictures: twelve preferences, `picture` on an option, `answer_waiting_parts`](protocol/how-he-works-with-jobs-and-a-question-offered-as-pictures.md) |
| [A Job's thread, folded by Fleet](protocol/a-jobs-thread-fleet-folds.md) |
| [The merge line, read by Fleet](protocol/the-merge-line-fleet-reads.md) |
| [A Job's in-flight list: `SessionRecord.in_flight`](protocol/a-jobs-in-flight-list.md) |
| [A Job's row mark: `SessionRecord.mark`](protocol/a-jobs-row-mark.md) |
| [A Job's lanes, worked out by Fleet: `SessionRecord.lanes`, and a workflow's for its editor: `get_workflow_lanes`, and the lifecycles' with none: `get_lifecycle_lanes`](protocol/a-jobs-lanes-fleet-works-out.md) |
| [The repair under way, on a Job's card: `SessionRecord.repairing`](protocol/a-jobs-repairing-line.md) |
| [A draft names the pull request it describes: `SessionRecord.pull_request_drafts`, `PullRequestPage.draft`](protocol/a-draft-names-the-pull-request-it-describes.md) |
| [A Job's wait on a held item: `SessionRecord.claim_waits`, `claims_unsent`](protocol/a-jobs-wait-on-a-held-item.md) |
| [What calls the person: `get_calls`, `calls.changed`, `open_call`](protocol/a-jobs-calls.md) |
| [The title bar's views, read by Fleet](protocol/the-title-bars-views-fleet-reads.md) |
| [A Job's artifacts as one record: `get_job_artifacts`](protocol/a-jobs-artifacts-as-one-record.md) |
| [Archiving a Job's artifact: `archive_artifact` and `restore_artifact`](protocol/archiving-a-jobs-artifact.md) |
| [What an artifact is for: `for_line` and `ArtifactFor`](protocol/what-an-artifact-is-for.md) |
| [His Edit of an artifact: `save_artifact_edit`](protocol/his-edit-of-an-artifact.md) |
| [A plan carries its sketches: `sketches` on `record_plan` and `SessionPlan`, and `in_plan` on `JobArtifact`](protocol/a-plan-carries-its-sketches.md) |
| [A plan's headline and its stops: `headline`, `you_see`, `look`, `preview` and `rounds`](protocol/a-plans-headline-and-its-stops.md) |
| [Approve all and Dismiss all: `answer_items` and `dismiss_items`](protocol/approve-all-and-dismiss-all.md) |
| [A page's actions: `press_page_action`, and `presses` on `JobArtifact`](protocol/a-pages-actions.md) |
| [A page's votes: `cast_page_vote`, and `votes` on `JobArtifact`](protocol/a-pages-votes.md) |
| [A page served sealed: `get_artifact_page`](protocol/a-pages-sealed-serving.md) |
| [An artifact's parts: `add_part`, `answer_part`, `get_artifact_page_source`, and `parts` on `JobArtifact`](protocol/an-artifacts-parts.md) |
| [Notes on words and the revision he last saw: `ItemNote` and `mark_artifact_seen`](protocol/a-notes-and-seen.md) |
| [One Job's For you: `get_for_you`, its four acts and `session.for_you`](protocol/for-you.md) |
| [The forge's merge verdict, and one commit's files: `merge_state`, `get_pull_request_commit_patches`](protocol/the-forges-merge-verdict-and-one-commits-files.md) |
| [A question and the reply that answers it: `list_job_questions`, `mark_answer_read`, `SessionRecord.answer_unread`](protocol/a-question-and-the-reply-that-answers-it.md) |
| [A message asks for one of Armada's tools: `TagKind::Tool`](protocol/a-message-asks-for-one-of-armadas-tools.md) |
| [A message tags a request: `TagKind::Request`](protocol/a-message-tags-a-request.md) |
| [A message tags a feature: `TagKind::Feature`](protocol/a-message-tags-a-feature.md) |
| [A message tags a design entry or an artifact: `TagKind::Design` and `TagKind::Artifact`](protocol/a-message-tags-a-design-entry-or-an-artifact.md) |
| [A Job reads an artifact of its project: `get_artifact` and `get_project_artifacts`](protocol/a-job-reads-an-artifact-of-its-project.md) |
| [A check of a feature's docs against its code: `check_docs`, `dismiss_doc_flag`, `start_doc_job` and `check` on `FeatureRead`](protocol/a-check-of-a-features-docs.md) |
| [A project starts its library: `get_library_start` and `draft_module_features`](protocol/a-project-starts-its-library.md) |
| [Areas and the catalog's rules: `change_area`, `reject_in_catalog`, `list_catalog_rules` and `drop_catalog_rule`](protocol/areas-and-catalog-rules.md) |
| [A feature's pictures: `add_feature_picture`, `remove_feature_picture`, `get_feature_picture`, `pictures` and `cover`](protocol/a-features-pictures.md) |
| [A feature's test cases: `draft_test_cases`, `import_test_cases`, `list_test_cases`, `get_test_case`, `write_test_case` and `confirm_test_case`](protocol/a-features-test-cases.md) |
| [UAT rounds: `start_uat_round`, `get_uat_round`, `list_uat_rounds`, `trim_round_case`, `start_uat_session`, `record_case_result`, `waive_round_case`, `sign_off_uat_round`, `set_up_uat_round`, `run_allowed_command` and `record_environment_change`](protocol/uat-rounds.md) |
| [The owner groups Jobs into a sub project: `start_sub_project`, `list_sub_projects` and `ungroup_sub_project`](protocol/the-owner-groups-jobs-into-a-sub-project.md) |
| [Two Jobs settle a clash: `settle_clash`, `SessionRecord.clashes` and `WaitingSource::ClashOrder`](protocol/two-jobs-settle-a-clash.md) |
| [To review, across Jobs: `list_to_review`](protocol/to-review-across-jobs.md) |
| [Fleet's own asks in To review: `answer_fleet_ask`](protocol/fleet-asks-in-to-review.md) |
| [A sub project has an orchestrator: `goal`, `turn_into_orchestrator` and the `goal_met` card](protocol/a-sub-project-has-an-orchestrator.md) |
| [A done claim put to him: `WaitingItem.done`, `DoneClaim` and Yes or No](protocol/a-done-claim-put-to-him.md) |
| [What can be done with a retro item: `reader`, `reopened`, `file_lesson` and `keep_lesson`](protocol/what-can-be-done-with-a-retro-item.md) |
| [A Job shows a live graph: `show_graph`, `graph_points`, `withdraw_graph`, `list_graphs` and `graphs.changed`](protocol/a-job-shows-a-live-graph.md) |
| [A prototype drawn for the phone: `get_prototype_pictures` and `get_prototype_picture`](protocol/a-prototype-drawn-for-the-phone.md) |
| [A Job's branch and worktree in its panes: `get_session_branch_patch` and `search_files?session_id=`](protocol/a-jobs-branch-and-worktree-in-its-panes.md) |
| [One running task stopped from its row: `stop_running`, and `id` and `pid` on `RunningWork`](protocol/stopping-one-running-task.md) |
| [A review run stopped: `stop_review_run` and `stopped`](protocol/a-review-run-stopped.md) |
| [A pull request's file, read whole at its head or its base: `get_pull_request_file_content`](protocol/a-pull-request-file-read-whole-at-its-head-or-base.md) |
| [A thread on several lines](protocol/a-thread-on-several-lines.md) |
| [A file in any copy, read and saved: `read_file`, `save_file`, `start_job_with_edit`](protocol/a-file-in-any-copy-read-and-saved.md) |
| [What a Job worked with: `get_retro_worked_with` and `hand_retro_worked_with`](protocol/what-a-job-worked-with.md) |
| [Open questions](#open-questions) |

## A pinned note, sent whole: `send_session_note`

Since 17 Oct 2026. `docs/concepts/session.md`.
**Additive only**: one operation, one route and the types they carry; no event kind, no error and no field on an existing type.
The protocol ID moves with `crates/ipc/src`, the operation file and the route table, and there is no number to take.
Bridge's half is `classic-final:packages/protocol/src/session-notes.ts`, written by hand, field for field.

| Where | Side | Carries |
| --- | --- | --- |
| `send_session_note` (`POST /sessions/note`, `agent_access = "No"`) | Bridge sends, Fleet answers 202 | `SendSessionNote` `{ session_id, said, address, note_id?, place, state, crop? }`; answered with `NoteSent` `{ session, candidates }` |
| `NotePlace` | Bridge sends | `component?`, `owners?`, `selector`, `element` (`NoteElement` `{ tag, text, label? }`), `nearby?`, `stamp?`, `location`, `screen?`, `layer?` |
| `NoteState` | Bridge sends | `selected?`, `walk?` (`NoteWalk` `{ name, step, of }`), `take?` (`NoteTake` `{ letter, name }`), `scenario?` |
| `NoteCrop` | Bridge sends | `{ media_type, data }`, `data` base64 |
| `Candidate` | Fleet answers | `{ file, line, why, text }`, at most five, best first; `file` is relative to the checkout Fleet searched, `line` is 1-based |

**Bridge's call** is `SessionsHost.sendNote` in main, for a note on a Job's browser; Bridge's own layer sends its notes as one turn (`protocol/a-walks-notes-sent-as-one-turn.md`).
It folds `NoteSent.session` into the held Sessions as a message's answer is, and hands the candidates back to the caller.
An empty array on the wire is the same as an omitted one, so the mirror marks each as optional.

**What the agent reads** is his words, a blank line, then a block headed as where he pointed and not the request.
The block tells the best three candidates, the tabs of `selected` and no button, and the nearest three of the component chain.
No candidate is no line, so a note nothing matched does not say so; the answer still carries all five, which Bridge shows.

**A saved request keeps its runs**, since 10 Nov 2026.
Every send of a saved request through `send_request` is kept as a run, the owner's from Bridge and an agent's, whether or not anything answered.
It is kept in `request_runs` in Fleet's store under the repository and the collection's and request's own ids, so it is written with no Job's thread open and read after the Job has ended.
**A request keeps its newest 200**, `store::RUNS_KEPT`, chosen and not measured, and the write that goes past drops the oldest in the same transaction.
A request's own method and address, a send refused before it went and a `send_requests` batch keep none, since a batch's template names no saved request.
A run holds the request as sent (method, address, headers and body, every `{{name}}` filled but a secret's) and the answer (status, milliseconds, headers, body cut at 256 KiB whatever `pick` and `body_inline` asked of the reply, the bytes it weighed, and any error).
**A secret is `{{name}}` in every field of a run**, hidden before the run is written, as the thread's row is.
The agent's door answers a run as it answers its own send: no `set-cookie`, whoever sent it, and a body cut at 32 KiB.
A run is read inside one repository, so another repository's run id is a 404.
A store that will not keep a run does not fail the send: the answer's `note` says the run was not kept.
`job` is named from the ledger as it stands, and from the title kept with the run where the ledger no longer has the Job.
The ids of a run are opaque to a caller and rise with each run kept.
The protocol ID moves with the files named at the head of this section and there is no number to take: `armada need` has nothing to order.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
Were a pair to meet anyway, a Fleet without the route answers 404, which Bridge words as a send that failed.

**The event stream.** Untouched: the turn it takes publishes `session.changed` as a message does, and nothing new. The open risk below is neither better nor worse.

## Flight controls, and a shell action: `get_flight_controls`, `save_flight_controls`, `run_session_shell`

Since 18 Oct 2026. `docs/concepts/kit.md`, *Flight controls*.
**Additive only**: three operations, three routes and the types they carry; no event kind and no field on an existing type.
The protocol ID moves with `crates/ipc/src`, the operation files, the route table and `classic-final:packages/protocol/src`, and there is no number to take.
Bridge's half is `classic-final:packages/protocol/src/flight-controls.ts`, written by hand, field for field.

| Where | Side | Carries |
| --- | --- | --- |
| `get_flight_controls` (`GET /kit/flight_controls`, `Bridge only`) | Bridge reads | `FlightControlsRead`, tagged by `what`: `read` with `controls`, or `not_read` with `why` |
| `save_flight_controls` (`POST /kit/flight_controls`, `Bridge only`) | Bridge sends the whole file, Fleet answers 200 | `FlightControls` `{ version, job[], deck[] }`; answers `FlightControlsRead`, read again. 422 `fleet.flight_controls_refused` naming the field, 500 `fleet.flight_controls_unwritable` |
| `run_session_shell` (`POST /sessions/shell`, `agent_access = "No"`) | Bridge sends, Fleet answers 200 when the line has ended | `RunSessionShell` `{ session_id, command }`; answers `SessionShellRan` `{ exit, timed_out, output, truncated }`. 422 `fleet.session_shell_refused` |
| `FlightControl` | both | `id`, `name?`, `glyph?`, `key?`, `hidden?`, `text?`, `on_text?`, `off_text?`, `kind?` (`words`, `command`, `shell` or `page`) |

**Fleet does not know the built-in ids**, so it does not check that a `kind` sits only on an id that is not built in, nor that `on_text` and `off_text` sit only on the land tile.
Bridge checks both before it saves.
Fleet checks what it can see: the version, a blank or repeated `id`, and a `key` that is not one of `1` to `9`, `0` or a letter, or is used twice in one list.

**Neither the save nor the shell is an agent tool.**
A saved shell action runs when the person presses it, and `Bridge only` and `No` keep both off the agent door.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
Were a pair to meet anyway, a Fleet without the routes answers 404, which Bridge words as a read or a press that failed.

**The event stream.** Untouched: nothing here publishes an event, and the run is answered on the request that started it.
The open risk below is neither better nor worse.

## An issue read whole: `get_issue`

Since 18 Oct 2026. `docs/concepts/tracker.md`.
**Additive only**: fields on one existing answer and the types they carry; no operation, route, event kind or error.
The protocol ID moves with `crates/ipc/src`, the operation file and `classic-final:packages/protocol/src`, and there is no number to take.
Bridge's half is `classic-final:packages/protocol/src/issues.ts`, written by hand, field for field.

| Where | Side | Carries |
| --- | --- | --- |
| `IssueRead` (`GET /issues/:repository/:reference`) | Fleet writes, Bridge reads | Gains `body` (whole markdown), `author` (login), `opened_at` (RFC 3339), `labels`, `assignees`, `comments` and `linked_pull_requests`. `reference`, `title`, `url` and `state` are unchanged |
| `IssueComment` | Fleet writes | `{ author, at, body }`, oldest first, the first hundred |
| `LinkedPullRequest` | Fleet writes | `{ number, title, url, state }`, `state` one of `open`, `merged`, `closed` |

**One forge request.** The forge's tracker reads the issue, its comments, the pull requests that close it and the ones that name it in one `api graphql` call.
A pull request that closes an issue and names it too is listed once, by address.
A tracker that reads only a title and a state (Jira) answers the new fields empty.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
**The event stream.** Untouched: no event carries an issue. The open risk below is neither better nor worse.

## Starting out: a new project, found folders, how a repository runs, where it is kept

Since 19 Oct 2026. `docs/concepts/kit.md`, `docs/concepts/session/installing-the-claude-code-mod.md`.
**Bridge's half only**: Fleet serves these routes already, and no operation, route or error is added here.
The protocol ID moves with `classic-final:packages/protocol/src`, and there is no number to take.
Bridge's half is `classic-final:packages/protocol/src/session-import.ts` and `run-memory.ts`, with `CreateProject` in `setup.ts`, written by hand, field for field.

| Bridge calls (`window.armada`) | Route | Answers |
| --- | --- | --- |
| `createProject(parent, name)` | `POST /repositories/create` | `LocateAnswer`, as `addRepository` does; listed before it answers |
| `listImportFolders()` | `GET /import/folders` | `ImportFolders` |
| `getImportRuns(path)` | `GET /import/runs?path=` | `ImportRuns` |
| `installAgentMod()` | `POST /import/install_mod` | `ModInstalled`; main sends `{"requested":true}` itself, and no caller can send `false` |
| `getRunMemory(repository)` | `GET /repositories/runs?repository=` | `RunMemory` |
| `getRunMemoryPlace(repository)` / `setRunMemoryPlace(body)` | `GET` / `POST /repositories/runs/place` | `RunMemoryPlace`; `fleet.run_place_refused` and the three `fleet.run_cloud_*` codes arrive as a 422 refusal in Fleet's words |
| `dropRunFact(body)` | `POST /repositories/runs/drop` | `RunMemory`, as it now stands |

Every call but `createProject` answers `OnboardingAnswer<T>`: `{ ok: true, value }` or `{ ok: false, outcome }`.
The waits: the two reads of past sessions wait 120 s and the install 7 min, past Fleet's own bounds, by the comment in `classic-final:apps/desktop/src/main/onboarding.ts`.

**The event stream.** Untouched: nothing here publishes an event. The open risk below is neither better nor worse.

## What holds a plan: `SessionPlan.held_by`

Since 19 Oct 2026. `docs/concepts/session/the-plan.md`.
**Additive only**: one field on an existing type and the type it carries; no operation, route, event kind or error.
The protocol ID moves with `crates/ipc/src` and `classic-final:packages/protocol/src`, and there is no number to take.
Bridge's half is `classic-final:packages/protocol/src/session-plan.ts`, written by hand, field for field. Bridge draws nothing from it yet.

| Where | Side | Carries |
| --- | --- | --- |
| `SessionPlan` (on `SessionRecord.plan`) | Fleet writes, Bridge reads | Gains `held_by`, absent when empty: each window keeping a pending plan from the person |
| `PlanHold` | Fleet writes | `{ url, why }`, `why` one of `unapproved`, `changing`, `changed`, `walk` |

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
**The event stream.** `SessionChanged` carries the record, so it carries the field; no new event.

## A cut command is asked whole: `CallInFlight.whole`

Since 19 Oct 2026. `docs/concepts/session/a-job-fleet-hosts.md`.
**Additive only**: one field on an existing type; no operation, route, event kind or error.
The protocol ID moves with `crates/ipc/src` and `classic-final:packages/protocol/src`, and there is no number to take.
Bridge's half is `classic-final:packages/protocol/src/calls.ts`, written by hand, field for field.

| Where | Side | Carries |
| --- | --- | --- |
| `CallInFlight` (`SessionRow::Ask`, `hosted.asked`) | Fleet writes, Bridge reads | Gains `whole`: the argument as the session sent it, set only where `detail` was cut, absent otherwise. `detail`, `truncated` and `length` are unchanged |

**Bridge's card draws `whole` where it is present**, so a person allowing a command reads all of it; the Needs you row still reads its first line.
This serves an ask's argument where *A call's arguments are no longer served* left none: an ask only, never a row of the activity log.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
**The event stream.** Every event and record that carries an ask carries the field, so a cut command now travels whole on the socket and in the stored thread.
The open risk below is slightly worse: an ask's frame grows with its command, which `CallDetail` does not bound.

## A repository's own tiles: `get_repository_flight_controls`, `save_repository_flight_controls`

Since 19 Oct 2026. `docs/concepts/kit.md`, *Flight controls*.
**Additive only**: two operations, one route path and the types they carry; no event kind and no field on an existing type.
The protocol ID moves with `crates/ipc/src`, the operation files, the route table and `classic-final:packages/protocol/src`, and there is no number to take.
Bridge's half is `classic-final:packages/protocol/src/flight-controls.ts`, written by hand, field for field.

| Where | Side | Carries |
| --- | --- | --- |
| `get_repository_flight_controls` (`GET /repositories/flight_controls?repository=`, `Bridge only`) | Bridge reads | `RepositoryFlightControls` `{ repository, place, read }`: `place` is a `RunPlace`, `read` a `FlightControlsRead` |
| `save_repository_flight_controls` (`POST /repositories/flight_controls`, `Bridge only`) | Bridge sends the whole file, Fleet answers 200 | `SaveRepositoryFlightControls` `{ repository, controls }`; answers `RepositoryFlightControls`, read again. 422 `fleet.flight_controls_refused` naming the field, 422 `fleet.flight_controls_unplaced`, 422 `fleet.run_cloud_*`, 404 `fleet.run_memory_repository_not_served`, 500 `fleet.flight_controls_unwritable` |

**Kept where the repository's runs are**, by the place chosen for them: `flight-controls/<key>.toml` beside `runs/<key>.toml` under Kit's folder, a synced folder or a bucket's prefix.
`place` on the answer says which was read, so Bridge never guesses where a tile lives.
`cloud` with Armada's store, and `repository`, keep the file on this Mac as `this_mac` does, and the answer's `place` says `this_mac`: a repository's tiles are the person's own, and sharing them with collaborators gets designed later.

**Every tile carries a `kind`.** A repository holds a person's own actions; the built-ins' order and hiding stay in `get_flight_controls`.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
Were a pair to meet anyway, a Fleet without the route answers 404, which Bridge would word as a read that failed.

**The event stream.** Untouched: nothing here publishes an event. The open risk below is neither better nor worse.

## Commit to repository: `commit_to_repository`, and the repository's own tiles read

Since 19 Oct 2026. `docs/concepts/kit.md`, *Commit to repository*.
**One route for every kind of piece**: the body's `piece` says which, so a fourth kind is a variant and not a route.
It replaces the parked approach of committing tiles as a save place: `save_repository_flight_controls` never writes the repository.
Bridge's half is `classic-final:packages/protocol/src/committing.ts` and `in_repository` in `classic-final:packages/protocol/src/flight-controls.ts`, written by hand, field for field.
Bridge reads `in_repository` with the open Job's `session_id`, and sends a commit from a tile's sheet, a Kit workflow or a Kit review tool.

| Where | Side | Carries |
| --- | --- | --- |
| `commit_to_repository` (`POST /repositories/commit`, `Bridge only`) | Bridge sends, Fleet answers 200 once committed | `CommitToRepository` `{ repository, session_id?, piece, overwrite?, remove? }`; answers `CommittedToRepository` `{ repository, branch, paths[], commit? }`. 422 `fleet.commit_no_job`, `fleet.commit_not_yours`, `fleet.commit_exists`, `fleet.commit_refused`; 404 `fleet.run_memory_repository_not_served`; 500 `fleet.commit_unwritable` |
| `PieceToCommit` | both | tagged by `kind`: `flight_controls` `{ job[]?, deck[]? }` (tile ids), `workflow` `{ workflow_id }`, `review_tool` `{ id }` |
| `PieceToCommit` | both | Gains, since 30 Oct 2026, `lifecycle` `{ id, scope? }`, `lifecycle_rule` `{ id, scope? }` and `autonomy` `{ id, scope? }`, each the person's own Kit piece selected by the id and scope its file declares, and `remove` on the body to take one out of the repository. Since 10 Nov 2026 there is no `workspace` `{ id }`, since a project is never committed; see *Lifecycles and rules, saved* |
| `get_repository_flight_controls` (`GET /repositories/flight_controls?repository=&session_id=`) | Bridge reads | `RepositoryFlightControls` gains `in_repository`, a `FlightControlsRead` of the repository's own `.armada/flight-controls.toml`, from the tree of the Job `session_id` names, or the checkout with none |

**A copy, never a move.** The person's piece is read and left as it is; the copy is written in the Job's tree and committed alone on its branch.
**With no Job named that holds a slot in the repository, the commit is refused** with `fleet.commit_no_job`, since Fleet does not guess among several Jobs.
An id the branch already holds is a 422 `fleet.commit_exists` without `overwrite`, as `save_review_tool` refuses a clobber.

**Not an agent tool.** `Bridge only`: what is committed can run a shell line for everyone on the repository.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
Were a pair to meet anyway, a Fleet without the route answers 404, and an older Fleet's read lacks `in_repository`.

**The event stream.** Untouched: nothing here publishes an event.

## Kit's wins, and says what it hides: `hides`

Since 19 Oct 2026. `docs/concepts/workflow.md`, *Where a definition comes from*, and `docs/concepts/pull-review.md`, *Review tools*.
**Additive only**: one field on two existing types; no operation, route, event kind or error.
The protocol ID moves with `crates/ipc/src` and `classic-final:packages/protocol/src`, and there is no number to take.
Bridge's half is `classic-final:packages/protocol/src/setup.ts` and `review-runs.ts`, written by hand, field for field.
Bridge marks a workflow row that carries it with the eclipse glyph, its tooltip naming what it hides, and draws it on a review tool's row in the tools menu and in the empty tools pane's list, and on its tab's head, naming what it hides; the menu row's hover also says what it replaces.

| Where | Side | Carries |
| --- | --- | --- |
| `WorkflowSummary` (`list_workflows`) | Fleet writes, Bridge reads | Gains `hides`, `"repository"` where the row is Kit's and replaced a repository definition that says something else; absent otherwise |
| `ReviewTool` (`list_review_tools`, `save_review_tool`) | Fleet writes, Bridge reads | Gains `hides`, the same, as a `ReviewToolSource` |

**What changed under the field is the order.** Kit's now replaces the repository's of the same id, so `OverriddenWorkflow.source` and `ReviewTool.replaces` can say `repository`, and a repository's file is never the one that hides Kit's.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
**The event stream.** Untouched: nothing here publishes an event. The open risk below is neither better nor worse.

## A person's own armada.yml: `ManifestSummary.kit`

Since 19 Oct 2026. `docs/concepts/manifest.md`, *Kit's copy*.
**Additive only**: one field on an existing type and the two types it carries; no operation, route, event kind or error.
The protocol ID moves with `crates/ipc/src`, the operation files and `classic-final:packages/protocol/src`, and there is no number to take.
Bridge's half is `classic-final:packages/protocol/src/setup.ts`, written by hand, field for field.
Bridge marks each Check or Command of `names` with `hides` on the Manifest surface's list, with the eclipse glyph.

| Where | Side | Carries |
| --- | --- | --- |
| `ManifestSummary` (`list_manifests`, and every answer that carries one) | Fleet writes, Bridge reads | Gains `kit`, absent where Kit keeps no copy for the repository |
| `ManifestFromKit` | Fleet writes | `{ file, whole?, names?, not_read?, left_out? }` |
| `ManifestKitName` | Fleet writes | `{ kind, name, hides? }`, `kind` one of `check` or `command` |

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
**The event stream.** Untouched: nothing here publishes an event. The open risk below is neither better nor worse.

## Keep on this Mac: `get_kept_on_this_mac`, `set_kept_on_this_mac`

Since 19 Oct 2026. `docs/concepts/kit.md`, *Kept on this Mac*.
**Additive only**: two operations, one route path, the type they carry and one error code; no event kind and no field on an existing type.
The protocol ID moves with `crates/ipc/src`, the operation files, the route table and `classic-final:packages/protocol/src`, and there is no number to take.
Bridge's half is `classic-final:packages/protocol/src/run-memory.ts`, written by hand, field for field.

| Where | Side | Carries |
| --- | --- | --- |
| `get_kept_on_this_mac` (`GET /repositories/kept_on_this_mac?repository=`, `No`) | Bridge reads | `KeptOnThisMac` `{ repository, kept }`, `false` absent a mark; 404 `fleet.run_memory_repository_not_served` |
| `set_kept_on_this_mac` (`POST /repositories/kept_on_this_mac`, `No`) | Bridge sends `KeptOnThisMac`, Fleet answers 200 | The same, read again; marking moves the run memory place to `this_mac` |
| `set_run_memory_place` | Fleet answers | Gains `422 fleet.run_place_kept_here` for any place but `this_mac` while the repository is marked |

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
Were a pair to meet anyway, a Fleet without the route answers 404, which Bridge would word as a read that failed.
**The event stream.** Untouched: nothing here publishes an event. The open risk below is neither better nor worse.

## A tile the repository committed asks first: `approve_repository_tile`

Since 19 Oct 2026. `docs/concepts/kit.md`, *Flight controls*; `docs/design/who-sees-each-piece-of-configuration.md`, *A tile a teammate committed asks before it runs*.
**Additive only**: one operation, one route, the types it carries, and optional fields on two existing types.
The protocol ID moves with `crates/ipc/src`, the operation files, the route table and `classic-final:packages/protocol/src`, and there is no number to take.
Bridge's half is `classic-final:packages/protocol/src/flight-controls.ts`, written by hand, field for field.

| Where | Side | Carries |
| --- | --- | --- |
| `approve_repository_tile` (`POST /repositories/flight_controls/approve`, `agent_access = "No"`) | Bridge sends, Fleet answers 200 | `ApproveRepositoryTile` `{ repository, session_id?, tile_id, command_hash }`; answers `RepositoryFlightControls`, read again. 422 `fleet.tile_command_changed`, 422 `fleet.tile_not_in_repository`, 404 `fleet.run_memory_repository_not_served`, 500 `fleet.tile_approval_unwritable` |
| `run_session_shell` | Bridge sends | `RunSessionShell` gains `repository_tile?` `{ repository, id }`, set for a tile that came from the repository, which then runs the repository's command, not `command`. Refused with 422 `fleet.tile_not_approved` while that command is not approved, and `fields` carry `repository`, `tile_id`, `command` (the repository's) and `command_hash`; 422 `fleet.tile_not_in_repository` for an id the repository does not hold |
| `get_repository_flight_controls` | Bridge reads | `RepositoryFlightControls` gains `asking?`, a `TileAsk` `{ id, command_hash, command, approved }` for each shell tile of `in_repository`; left out where there is none |

**The approval names a hash, so it cannot cover a later command.**
Fleet reads the tile as committed now and refuses a `command_hash` that is not its current command.
A press with `repository_tile` names the tile, not the command: Fleet reads the tile's command from the repository's committed `.armada/flight-controls.toml` itself, from the tree of the Job the press names, then hashes and checks that, and runs it.
The `command` the press sent is not used, and a `repository_tile` id the repository does not hold is refused with 422 `fleet.tile_not_in_repository`.
A tile that changed asks again.

**Kept on this Mac only**, in `~/.armada/approved-tiles/<owner--name>.toml` by tile id, never in the store, a synced folder or a bucket.
Only a press with `repository_tile` asks: a person's own tile, and one imported from a package, never carries it.
A tile has no working directory yet, so the hash covers the command text alone.

**Not an agent tool.** `agent_access = "No"`: an agent that could approve a tile could run its command.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.

## Share: `share_package`, `read_package`, `add_package`, `list_unbound_pieces`, `bind_unbound_piece`

Since 19 Oct 2026. `docs/concepts/kit.md`, *Share*; `docs/design/who-sees-each-piece-of-configuration.md`, *Share is a package*.
**Additive only**: five operations, five paths under `/share` and the types they carry; no event kind and no field on an existing type.
**Fleet makes the text and reads it**: Bridge writes the file and the clipboard, and takes the text from a dropped file or a paste.
Bridge's half is `classic-final:packages/protocol/src/sharing.ts`, written by hand, field for field.
Bridge calls all five: Share and Copy on a piece, and Import for a package dropped or pasted on its window.

| Where | Side | Carries |
| --- | --- | --- |
| `share_package` (`POST /share/package`, `Bridge only`) | Bridge sends the chosen pieces, Fleet answers 200 | `SharePieces` `{ pieces: [{ repository, piece }] }`, `piece` being `commit_to_repository`'s `PieceToCommit`; answers `SharedPackage` `{ file_name, text }`. 422 `fleet.share_not_yours`; 404 `fleet.run_memory_repository_not_served` |
| `read_package` (`POST /share/read`, `Bridge only`) | Bridge sends the text, Fleet answers 200 and writes nothing | `PackageText` `{ text }`; answers `PackageRead` `{ pieces[] }`, each `{ kind, id, name, list?, action?, commands[], remote?, repository?, exists }`. 422 `fleet.share_malformed` |
| `add_package` (`POST /share/add`, `Bridge only`) | Bridge sends the text | `AddPackage` `{ text, replace? }`; answers `PackageAdded` `{ pieces[] }`, each `{ kind, id, name, list?, remote?, repository?, landed, unbound_id? }`, `landed` being `added`, `replaced` or `unbound`. 422 `fleet.share_malformed`, `fleet.share_exists`, `fleet.share_refused`, a workflow's own `fleet.workflow_*`; 500 `fleet.share_unwritable` |
| `list_unbound_pieces` (`GET /share/unbound`, `Bridge only`) | Bridge reads | `UnboundPieces` `{ pieces[] }`, each `{ unbound_id, kind, id, name, list?, commands[], remote? }` |
| `bind_unbound_piece` (`POST /share/bind`, `Bridge only`) | Bridge sends | `BindUnboundPiece` `{ unbound_id, repository, replace? }`; answers `PieceAdded`. 404 `fleet.share_no_unbound_piece`, `fleet.run_memory_repository_not_served`; 422 as `add_package` |

**Share does not carry lifecycles, rules or autonomy defaults yet, and a project is not a piece.** `share_package` with one of those `PieceToCommit` kinds is a 422 `fleet.share_refused` saying so, and the package text has no piece for them.
**`read_package` is a command** because the text travels in the body, and the route table holds a query to `GET`.
**The text is a `version` key and one `[[piece]]` table per piece**: its `kind` (`tile`, `workflow` or `review_tool`), the piece as stored, and `remote` where the repository has one.
A remote is `owner/name`, as the central store's slug is.
Nothing else is in it: no path, user name, machine, Kit place or timestamp.

**A piece lands on the one repository whose remote is its own.**
A remote that names none of the repositories Fleet serves, or several, keeps the piece unbound in Kit's folder `unbound/` on this Mac, and `bind_unbound_piece` writes it once onto a repository the person chooses.
Only the pieces the package holds are written.
**An id Kit holds, a repository's tiles that would break a rule, and a workflow `save_workflow` would refuse are found for every piece before the first is written**, and leave Kit as it was.
A workflow is checked against the repository's Checks as `save_workflow` checks it.
**A file that cannot be written leaves the pieces written before it written**: workflows come first, then review tools, then each repository's tiles one repository at a time, then the unbound pieces.
A workflow and a review tool have one place in Kit for every repository, so a package holding one id of either for two repositories is refused on read, naming the id.

**Not an agent tool.** `Bridge only`: what is added can run a shell line on the person's Mac.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
Were a pair to meet anyway, a Fleet without the routes answers 404.
**The event stream.** Untouched: nothing here publishes an event.

## Kit's armada.yml follows the place, and commits: `PieceToCommit::Manifest`

Since 19 Oct 2026. `docs/concepts/manifest.md`, *Kit's copy*; `docs/concepts/kit.md`, *Commit to repository*.
**One new variant on a type that exists, and no operation, route, event kind or error code.**
The protocol ID moves with `crates/ipc/src` and `classic-final:packages/protocol/src`, and there is no number to take.
Bridge's half is `classic-final:packages/protocol/src/committing.ts`, written by hand, field for field.
Bridge sends it nowhere yet.

| Where | Side | Carries |
| --- | --- | --- |
| `PieceToCommit` (`commit_to_repository`) | Bridge sends | Gains `manifest`, tagged by `kind` and carrying nothing: the person's own `armada.yml` for `repository` |
| `fleet.commit_exists` | Fleet answers | Now also where the Job's branch already holds `armada.yml` and `overwrite` was not asked for |
| `fleet.commit_not_yours` | Fleet answers | Now also where Kit holds no `armada.yml` for the repository, or its place would not answer |
| `fleet.commit_refused` | Fleet answers | Now also where Kit's copy is not a whole Manifest |
| `ManifestFromKit.file` | Fleet writes | A path on this Mac, or the bucket address where the copy is kept in a bucket |
| `PieceKind` (`read_package`, `add_package`, `list_unbound_pieces`) | Fleet writes | Gains `manifest`, with id and name `armada.yml` |
| A Share package's `[[piece]]` | both | Gains `kind = "manifest"` with `text`, the file as Kit holds it, and `remote` |
| `fleet.share_not_yours`, `fleet.share_exists`, `fleet.share_refused`, `fleet.share_unwritable`, `fleet.share_malformed` | Fleet answers | Now also for a manifest piece: Kit holds none, Kit holds one and `replace` was not asked for, the place would not answer, the place would not take the write, the text is not a mapping of keys |

**The place is the tiles' place.**
Kit's copy is read from, and written to, the folder, synced folder or bucket the repository's tiles are kept in, and from `~/.armada` while the repository is kept on this Mac.
A place that cannot be read reads as no copy: `ManifestSummary.kit.left_out` names it where the repository has an `armada.yml`, and Fleet's log names it where it has none.
`armada check` reads the place the same way, from the store file Fleet keeps, and reads this Mac where there is none.

**Share carries the same piece.**
`share_package` takes `{kind:"manifest"}` in `PieceToShare.piece` and packages Kit's file for that repository with its remote.
`read_package` lists it with every Check and Command `run` line it would add as `commands`, and `repository` the one served repository whose remote is its own.
`add_package` writes it to the place the matched repository's Kit copy is kept in, refuses one that exists unless `replace`, and keeps it unbound where the remote matches none, as for any other piece.
A place that would not answer is refused with `fleet.share_refused` before anything is written, and the file is written after workflows and review tools and before tiles.
A package's manifest need not be a whole Manifest: a copy that names only the Checks and Commands it changes is what a person keeps beside a repository's own file.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
Were a pair to meet anyway, an older Fleet refuses a `manifest` piece as a body it cannot read.
**The event stream.** Untouched: nothing here publishes an event.

## A setup Session keeps the person's own armada.yml: `save_kit_manifest`

Since 19 Oct 2026. `docs/concepts/manifest.md`, *Kit's copy*; `docs/design/who-sees-each-piece-of-configuration.md`, *Every piece takes the same places*.
**Additive only**: one operation, one route, and the two types it carries.
The protocol ID moves with `crates/ipc/src`, the operation file and the route table, and there is no number to take.
Bridge's half is `classic-final:packages/protocol/src/sharing.ts`, written by hand, field for field, and Bridge sends it nowhere.

| Where | Side | Carries |
| --- | --- | --- |
| `save_kit_manifest` (`POST /repositories/kit_manifest`, `agent_access = "Yes"`) | A setup Session's agent sends, Fleet answers 200 | `SaveKitManifest` `{ repository, text }`; answers `KitManifestSaved` `{ repository, file }`. 422 `fleet.kit_manifest_elsewhere`, 422 `fleet.kit_manifest_refused`, 422 `fleet.kit_manifest_unplaced`, 404 `fleet.run_memory_repository_not_served`, 500 `fleet.kit_manifest_unwritable` |

**Fleet writes it, so the file gate stays as it is.**
A Session in a repository with no `armada.yml` yet writes only that file, `.gitignore` and `.git/info/exclude` under the repository's root, and Kit's copy may be in a synced folder or a bucket.
The door offers the tool to such a Session beside `record_plan`, and to every other agent inside a Manifest as it offers any `Yes` row.

**Through the door, only for the calling Job's own repository.**
A person's own copy wins over the repository's and can replace a Check, so an agent that could keep one for another repository could weaken that repository's gate.
The Job is placed by its connection, and any other root is refused with 422 `fleet.kit_manifest_elsewhere`, as is a call the door cannot place on a Job.
Bridge's call carries no connection and may keep one for any repository Fleet serves.

**It follows the place.**
The text is written through `KitManifest::write`: to the folder, synced folder or bucket the repository's tiles are kept in, and to `~/.armada` on this Mac where that place is This Mac or the repository, or none was chosen.
A copy already there is replaced whole.

**The text is checked first, and a refusal says why in plain words.**
It is a whole Manifest, or a copy naming only the Checks and Commands it changes: a mapping holding only `checks` and `commands`, each entry with a `run` line.
Anything else is refused with a message that starts *Nothing was saved.*, and a place that would not answer is refused before it is written to.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
**The event stream.** Untouched: nothing here publishes an event.

## A Check only yours is added: `ManifestKitName.added`, `ManifestKitName.gates`

Since 20 Oct 2026. `docs/concepts/manifest.md`, *Kit's copy*.
**Additive only**: two optional fields on an existing type; no operation, route, event kind or error.
The protocol ID moves with `crates/ipc/src` and `classic-final:packages/protocol/src`, and there is no number to take.
Bridge's half is `classic-final:packages/protocol/src/setup.ts`, written by hand, field for field.
Bridge draws nothing from it yet.

| Where | Side | Carries |
| --- | --- | --- |
| `ManifestKitName` | Fleet writes, Bridge reads | Gains `added`, `true` where the repository declares no such name and Kit's added it; absent otherwise |
| `ManifestKitName` | Fleet writes, Bridge reads | Gains `gates`, whether a Check is part of a gate: on an added Check, and on each Check of a copy that is the whole Manifest; absent on a Command and on a Check that replaces the repository's |
| `ManifestFromKit.not_read` | Fleet writes | Always absent now: a name the repository does not declare is in `names` with `added` |

**An added Check gates only where Kit's copy writes `gate: true` on it.**
A Check Kit's replaces by name gates as the repository's did, and `gate` on it is refused with the rest of Kit's copy.
Neither field is sent as `null`.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
**The event stream.** Untouched: nothing here publishes an event.

## Commit to repository starts a Job of its own: `commit_to_repository`

Since 21 Oct 2026. `docs/concepts/kit.md`, *Commit to repository*, and `.claude/decisions/2026-10-21-commit-starts-a-job-of-its-own.md`.
**Not additive**: a field leaves a body, an error code goes, and fields are added to an answer.
The protocol ID moves with `crates/ipc/src` and `classic-final:packages/protocol/src`, and there is no number to take.
Bridge's half is `classic-final:packages/protocol/src/committing.ts`, written by hand, field for field.

| Where | Side | Carries |
| --- | --- | --- |
| `CommitToRepository` | Bridge sends | Loses `session_id`; the body refuses it as an unknown field |
| `CommittedToRepository` | Fleet answers | Gains `session_id`, the Job made for this commit, and its own `branch` |
| `CommittedToRepository` | Fleet answers | `commit` is always present now |
| `CommittedToRepository` | Fleet answers | Gains `pull_request`, the address where one opened, and `pull_request_not_opened`, why not where none did |
| `fleet.commit_no_job` | Fleet refuses | Gone: no Job need be open |

**Every refusal is decided against main's tree in the checkout, before the Job is made.**
`fleet.commit_exists` now names what main holds, and also refuses a piece main holds exactly as it would be written.
`fleet.commit_refused` also refuses where no slot could be leased for the Job, which is closed again.
**A pull request that does not open is not a refusal**: the answer is a 200 with the commit on the Job's pushed branch, and `pull_request_not_opened` says why.
The Job is a hosted Session that runs no agent, and holds its pull request on its row as a claim does.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
**The event stream.** Unchanged in kind: the new Job is published as `SessionChanged`, as every Job's start is.
**The Job's commit can also be a deletion.** `remove` on the body, since 30 Oct 2026, deletes the file instead of writing one: `committed_in_removing` removes each path from the Job's tree and hands `commit_paths` every path, and a path the tree no longer holds is committed as a deletion by that call (`a_deleted_path_and_an_untracked_one_are_both_committed` in `adapters`).
`paths` in the answer then lists what was removed.

## A Fleet notice is muted: `set_notice_mute`, and `notice` on a message row

Since 21 Oct 2026. **Additive only**: one operation and route, the types it carries, and one optional field on an existing row.
The protocol ID moves with `crates/ipc/src`, the operation file and the route table, and there is no number to take.
Bridge's half is `classic-final:packages/protocol/src/notices.ts` and `notice` on `message` in `hosted-sessions.ts`, written by hand, field for field.
Bridge calls neither yet.

| Where | Side | Carries |
| --- | --- | --- |
| `set_notice_mute` (`POST /notices/mute`, `No`) | Bridge sends `SetNoticeMute` `{ notice, scope, muted }`, Fleet answers 200 | The same body; `scope` is `job` or `hour` with `session_id`, or `repo` with `manifest_id`; `muted: false` lifts it; 422 `fleet.notice_mute_unnamed` |
| `SessionRow` `message` | Fleet sends | Gains optional `notice`, set on Fleet's own notice only. Every notice Fleet writes to a Session carries its word (`behind_base`, `pr_checks_failed`, `write_clash` and the rest of `crates/ipc/src/notices.rs`); a row of its own kind (`linked`, `moved`, `started`) carries none |

**A mute stops the send of every notice, and is kept on disk.** `told_by_fleet` reads it for any word, before a Fleet mod's rule.
A notice it holds back is not marked told, so lifting the mute resumes it, and an hour mute ends at its time across a restart.
**A notice switched off in Settings is off for every Job.** `features.noticesOff` lists the words, and the same check holds the notice back as a mute does, so switching it on resumes it (`crates/config/settings.toml`, *Notices switched off*).
**Rows are stored, not rebuilt**, so a row kept before this change has no `notice` and is never read as one.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
**The event stream.** Untouched.

## The Logbook: `get_logbook` and four acts on an entry

Since 22 Oct 2026. `docs/concepts/logbook.md`. **Additive only**: five operations and routes and the types they carry; no event kind and no field on an existing type.
The protocol ID moves with `crates/ipc/src`, the operation files, the route table and `classic-final:packages/protocol/src`, and there is no number to take.
Bridge's half is `classic-final:packages/protocol/src/logbook.ts`, written by hand, field for field. Bridge calls none of them yet.

| Where | Side | Carries |
| --- | --- | --- |
| `get_logbook` (`GET /logbook?repository=&section=&state=`, `agent_access = "Yes"`) | Bridge reads | `Logbook` `{ entries }` of `LogbookEntry`. `repository` is a root, and absent the answer is the habits and this Mac's alone; `section` and `state` absent narrow nothing, so every state is listed. A root Fleet does not serve is a 404 `fleet.run_memory_repository_not_served` |
| `edit_logbook_entry` (`POST /logbook/entries/:entry_id/edit`) | Bridge sends `{ text }`, Fleet answers the entry | The old text goes on `history` with `by: "person"`, `edited` is true. 404 `fleet.no_such_logbook_entry`; 422 `fleet.logbook_entry_not_kept`, `fleet.logbook_text_refused`, `fleet.logbook_text_forgotten` |
| `lock_logbook_entry` (`POST /logbook/entries/:entry_id/lock`) | Bridge sends `{ locked }`, Fleet answers the entry | Refused as an edit is |
| `forget_logbook_entry` (`POST /logbook/entries/:entry_id/forget`) | Bridge sends nothing, Fleet answers `{ id }` | The text, and every text it had, goes on the deny list. A second forget is a 404 `fleet.no_such_logbook_entry` |
| `teach_logbook_entry` (`POST /logbook/entries`) | Bridge sends `{ section, repository?, kind, text, paths?, source? }`, Fleet answers the entry | Stands at once, with no Job behind it; `source` `{ session_id, cite }` is what Teach was pressed on and becomes its one evidence row. 422 `fleet.logbook_repository_missing` for a `repo` entry naming none; teaching forgotten text lifts the forgetting |

**An id is a number for an entry Fleet keeps, and a word and a hash (`runs-…`, `machine-…`) for one read in from run memory or the machine note.** The acts refuse the second kind with `fleet.logbook_entry_not_kept`: Fleet rebuilds them on every read.
**`LogbookEvidence.says` is optional**, since a list does not read each Job's record back. `last_tripped` is the latest time a Job tripped on the entry, read off its evidence.
**`LogbookEntry.title` is optional**, added 28 Oct 2026: a few words Distil writes with the entry, absent on one written before titles were until a later Distil run gives it one.
A Bridge that predates it ignores the field.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
**The event stream.** Untouched.

## Teaching: `read_teaching`, `save_teaching` and `list_word_rules`

Since 22 Oct 2026. **Additive only**: three operations and routes and the types they carry; no event kind and no field on an existing type but `taught_on` on `ModSummary` and three `ModKind` words.
Since 23 Oct 2026 the words part's `address` is `{ template, found }` and not a string (the one read of it is Bridge's, and the IDs differ), `WordRule` gains `found`, `ModSummary` gains `entry`, and `ModChecked` gains `words` and `fleet`.
The protocol ID moves with `crates/ipc/src`, the operation files, the route table and `classic-final:packages/protocol/src`, and there is no number to take.
Since 23 Oct 2026, again, a Fleet rule gains `matches` and `when` and the proposal's `fleet` part gains `untestable`, all optional and left out when absent.
Since 30 Oct 2026 a proposal gains a sixth part, `rule`, a lifecycle rule with `untestable`, `TeachingSourceKind` gains `ticket`, and `SavedTeaching` gains `rule`, the rule piece written; all optional, and no number to take.
Bridge's half is `classic-final:packages/protocol/src/teaching.ts` and the `ModKind` union in `classic-final:packages/protocol/src/mods.ts`, written by hand, field for field.
Its calls are `readTeaching`, `saveTeaching` and `listWordRules` (`classic-final:apps/desktop/src/shared/api/teaching.ts`, served by `classic-final:apps/desktop/src/main/teaching.ts`); `read_teaching` waits as a model call does.
**A teaching is a Logbook entry for the agent note, mods by what it changes and a rule piece for a rule**; `save_teaching` makes all three, so Bridge files nothing itself.
`docs/concepts/mods.md` is the mod files.

| Where | Side | Carries |
| --- | --- | --- |
| `read_teaching` (`POST /teachings/read`) | Bridge sends `{ words?, message?, said, repository?, reach, session_id?, source? }` (`reach` is `repository` or `everywhere`, `source` is `{ kind, text, ids? }` with `kind` one of `words`, `command`, `notice`, `task`, `check`, `pull_request`, `ticket`, `panel`, `row`, `title_bar`), Fleet answers `{ note?, words?, fleet?, tweak?, layout?, rule? }` | One model call, nothing kept. `note` is `{ section, kind, text }`, `words` is `{ name, pattern, example, address? }` with `address` `{ template, found }` (`found` is `settings`, `pull_request #N` or `person`) for the request's repository where the person wrote one or Fleet found one, `fleet` is `{ notice, does, where, matches?, when?, untestable? }` (`when` is a list of `{ if, does }` with `if` one of `blocks_merge`, `open_pull_request`, `working`, `owner_away`; `untestable` is the person's own words for a condition outside those), `tweak` is a list of `{ token, was, now, used_in?, note? }`, `layout` is `{ name, layout }`, `rule` is a lifecycle rule as `list_lifecycle_rules` answers one with `untestable?` beside it (the person's own words for a condition a rule's `if` cannot hold; Fleet gives the `scope` from the reach and the `id` from the name, and holds the rule to what a rule piece is held to when it is read); at least one is present. 422 `fleet.teaching_words_refused`, `fleet.teaching_note_refused`, `fleet.teaching_rule_refused`, `fleet.teaching_tweak_refused`, `fleet.teaching_layout_refused`, `fleet.teaching_input_refused`, `fleet.teaching_nothing_read`; 500 `fleet.teaching_read_failed` |
| `save_teaching` (`POST /teachings`) | Bridge sends the parts as left, then `{ reach, repository?, session_id?, cite?, source? }`, Fleet answers `{ entry?, mods, rule? }` | Held to what `read_teaching` holds a proposal to, all before any write. The note becomes a Logbook entry with `{ session_id, cite }` as its evidence; each other part becomes an enabled mod, except a `rule`, which is not a mod and becomes a rule piece in Kit (`rule` in the answer is the `save_lifecycle_piece` answer for it). With `session_id` and a note the Session is told "From now on: <note>": queued behind a turn in progress, never refused |
| `list_word_rules` (`GET /teachings/words?repository=&session_id=`, `agent_access = "Yes"`) | Bridge reads | `{ rules }` of `{ mod_name, name, pattern, example, address, found }`: one per enabled, valid Words mod with an address for the repository, its own before the one for every repository. 404 `fleet.run_memory_repository_not_served` |

**`read_teaching` looks for the address first** when it proposes words and a repository is given: a Words mod with the same pattern that already has one, then the two sources below, the pull request search held to a ten second bound.
`save_teaching` writes the address the proposal carries, `found` as it came.
**A Words mod with no address for a repository is looked for**, off the request, when a save without one names the repository or `list_word_rules` is read for it: the Manifest's tracker first (`found = "settings"`, through `Tracker::address_template`), then up to five recently merged pull requests' text (`found = "pull_request #N"`).
**Where neither says, the Session is asked once**: `WaitingSource` gains `words_address`, a derived item with id `words:<mod>:<manifest id>`, text `Where does <name> open in <manifest id>?`, an `answer` act, and options of each address any Words mod holds (label the address, description the repositories using it) then `Other`.
`answer_waiting` with a `choice` of an address, or `Other` and `text`, writes it to the mod as `found = "person"`; 422 `fleet.session_waiting_empty` for an address with no `{match}`.
Dismissing it is kept: it is not asked again for that mod and repository.
**Skew for `words_address`.** A Bridge before this reads an item of a source it does not know; the IDs differ and the lifeboat serves.

**A Fleet rule that says `call` raises `WaitingSource::FleetCall`**, a derived item with id `call:<n>`, the words the Session was told as its text and a `message` act that opens the Job.
Dismissing it settles it and tells the agent nothing.
A Bridge before this reads an item of a source it does not know; the IDs differ and the lifeboat serves.

**Removed**: `list_taught_links` and `forget_taught_link`, with the `taught_links` table, which never shipped. Forgetting a Logbook entry removes the mods whose `mod.toml` records it as `entry`.
**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
**The event stream.** Untouched.

## A Fleet notice disputed: `dispute_fleet` and the `disputed` row

Since 19 Oct 2026. `docs/concepts/session/what-fleet-tells-a-job.md`.
**Additive only**: one operation, one route, the types it carries and one thread row; no event kind and no field on an existing type.
The protocol ID moves with `crates/ipc/src`, the operation files, the route table and `classic-final:packages/protocol/src`, and there is no number to take.
Bridge's half is the `disputed` row in `classic-final:packages/protocol/src/hosted-sessions.ts`, written by hand, field for field.

| Where | Side | Carries |
| --- | --- | --- |
| `dispute_fleet` (`POST /sessions/dispute_fleet`, `agent_access = "Yes"`) | An agent sends, Fleet answers 200 | `DisputeFleet` `{ why, notice_words?, session_id? }`, `notice_words` since 13 Nov 2026: the opening words of the disputed notice, which ties the dispute to the newest Fleet message holding them, else the latest; answers `FleetDisputed` `{ dispute_id, review_session_id?, joined }`. Refused with `fleet.dispute_refused` for an empty `why` or a job Fleet has told nothing; a job Fleet does not host, or an ended one, is refused as `all_done` refuses it |
| `SessionRow::Disputed` (`kind: "disputed"`) | Bridge reads | `{ id, at, notice, why, spotted, review? }`: `notice` is the Fleet message row's id, `spotted` is `called` or `read`, `review` the review job's session id, absent where none was started |

**The review job's title is `Disputed: <a few words>`**, named by one `models.dispute` call, or `Disputed notice` where that call names nothing usable.
**A review job Fleet starts carries `started_by`, naming the disputing job, and that job `started_to`**, as a job an agent started does; no `started` row is written, since the `disputed` row names the review.
**The review's brief is words, not wire**: it asks for a verdict, two to four choices put to the person, and no change until the person picks.
**No review is started where `features.disputeReviews` is off**, as it ships: the dispute is kept, the row is written, and `review_session_id` and `review` are absent.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
**The event stream.** The row is published as any other `SessionRow`; no new event kind.

## A fault in Armada reported: `report_bug`, `list_bug_reports`, `keep_bug_report`, `drop_bug_report` and `bug_reports.changed`

Since 29 Oct 2026. `crates/ipc/src/bug_reports.rs`.
**Additive only**: four operations, four routes, one event kind and the `bug_reports` table; no field on an existing type.
The protocol ID moves with `crates/ipc/src`, the operation files, the route table and `classic-final:packages/protocol/src`, and there is no number to take.
Bridge's half is `classic-final:packages/protocol/src/bug-reports.ts`, written by hand, field for field.

| Where | Side | Carries |
| --- | --- | --- |
| `report_bug` (`POST /sessions/report_bug`, `agent_access = "Yes"`) | An agent sends, Fleet answers 200 | `ReportBug` `{ title, what, steps?, errors?, logs?, session_id? }`; answers `BugReported` `{ report_id }`. Refused with `fleet.bug_report_refused` for an empty `title` or `what`; a call that places no job is refused as `all_done` refuses it |
| `list_bug_reports` (`GET /bug_reports`) | Bridge sends, Fleet answers 200 | `BugReports` `{ reports }`, newest first |
| `keep_bug_report` (`POST /bug_reports/:report_id/keep`) | Bridge sends, Fleet answers 200 | No body; answers the `BugReport` with `kept` set. 404 `fleet.no_such_bug_report` for an id that names none |
| `drop_bug_report` (`POST /bug_reports/:report_id/drop`) | Bridge sends, Fleet answers 200 | No body; answers `BugReportDropped` `{ id }`. 404 `fleet.no_such_bug_report` for an id that names none, a second drop too |
| `bug_reports.changed` (`Event::BugReportsChanged`) | Bridge reads | `BugReports`: every report on this Mac, whole, after one was made, kept or dropped |

**The report is kept in Fleet's store on this Mac and posted nowhere.** Fleet writes to no forge on the owner's behalf: no issue is opened and nothing is commented.
**The job is the one whose process holds the connection**, as `all_done`'s is, and a terminal job is served.
The job's title is kept with the report as it stood, so a report reads after its job is gone.
**`steps`, `errors` and `logs` are each trimmed per line and a blank line is left out.** They may be empty.
`title` and `what` may not.
**`kept` is when the owner kept the report and is absent until then.** Keeping one again keeps the first time.
Whether he has read one is Bridge's own and is not on the wire.
**The store.** `bug_reports` is additive, `crates/store/migrations/20261029T1600Z-bug_reports.table.sql`, with no foreign key: a report outlives its job.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
**The event stream.** `bug_reports.changed` is a new kind; a Bridge that missed one reads `list_bug_reports` on the resync that follows a `Missed`.

## A Job's two asks: `raise_conflict` and `ask_held`

Since 14 Nov 2026. `crates/ipc/src/job_asks.rs`.
**Additive only**: two operations, two routes, the `job_asks` table and two `WaitingSource` values (`job_conflict`, `job_held`).

| Where | Side | Carries |
| --- | --- | --- |
| `raise_conflict` (`POST /sessions/raise_conflict`, `agent_access = "Yes"`) | An agent sends, Fleet answers 200 | `RaiseConflict` `{ with, files, wire, mine, theirs, breaks, session_id? }`; answers `ConflictRaised` `{ id, folded }`. Refused with `fleet.conflict_refused` and a sentence naming the part |
| `ask_held` (`POST /sessions/ask_held`, `agent_access = "Yes"`) | An agent sends, Fleet answers 200 | `AskHeld` `{ pull? or branch?, session_id? }`; answers `HeldAsked` `{ id, answer? }`. Refused with `fleet.held_refused` and a sentence naming the part |
| `withdraw_held` (`POST /sessions/withdraw_held`, `agent_access = "Yes"`), since 16 Nov 2026 | An agent sends, Fleet answers 200 | `WithdrawHeld` `{ pull? or branch?, session_id? }`; answers `HeldWithdrawn` `{ id }`. Settles the Job's own open landing question with no answer and sends it nothing. Refused with `fleet.held_refused` and a sentence naming the part, or where the Job holds no open question about it |
| `job_conflict`, `job_held` (`WaitingSource`) | Bridge reads | The sending Job's Needs you item. Choices: `Tell <sender> to change`, `Tell <other>`, `Hold both`; `Land it`, `Hold it`. Answered by `answer_waiting` with a `choice`. A `job_conflict` is never dismissed. A `job_held` is dismissed with `dismiss_waiting` (`dismiss` is `plain`), which settles it with no answer and sends the Job `held? <pull or branch>: He dismissed it with no answer.`; its text reads `Should "<title>" (#N) land? Asked by <Job>` |

**Fleet answers a landing question with no call where the forge shows the pull request merged or closed**, and the same words are sent to the Job as a Fleet message.
**Nothing is written to a forge.**
**The store.** `job_asks` is additive, `crates/store/migrations/20261114T0500Z-job_asks.table.sql`, keyed by the ask's id and its round, with no foreign key: an ask outlives its Jobs.

## A reported bug is fixed by the Job started on it: `report` on `TagKind`, and `fixed` on `BugReport`

Since 31 Oct 2026. `crates/ipc/src/hosted_sessions.rs`, `crates/ipc/src/bug_reports.rs`.
**Additive only**: one `TagKind`, one optional field on `BugReport`, one `bug_reports` migration; no operation, route or event kind.
The protocol ID moves with `crates/ipc/src` and `classic-final:packages/protocol/src`, and there is no number to take.

| Where | Side | Carries |
| --- | --- | --- |
| `TagKind::Report` (`report`) on a `SessionTag` | Bridge sends, Fleet reads | `id` is the report's id and `title` its title. It rides the Job's first message, as an issue's tag does. Fleet writes the line the agent reads, `reported bug "<title>"` |
| `Attachment` of kind `report`, target the report's id, `detail.title` | Fleet writes, Bridge reads | Held by the Job the tag was sent to. Taken only where `bug_reports` has the id, so a tag for a dropped report holds nothing. **Given back** when the Job ends, whether by `all_done`, by Bridge ending it or by discarding it, so a row that is not `given_back` is the Job a report is being worked in |
| `BugReport.fixed` | Fleet writes, Bridge reads | `{ at, pull_request, title, url }`, absent while the report stands open: when the pull request merged, its number, title and address. Set once, by the first merge of a pull request one of the report's Jobs held; it is not taken back |

**A merged pull request fixes the reports of the Jobs that held it, in any repository.** `merges_told` marks them, with no backlog needed.
It reads the Jobs that **held** the pull request, standing or given back, and every `report` row each held, so a Job that ended after opening the pull request still fixes its report when the pull request merges later.
It runs for the pull requests `Mine` owns, one a Job holds but another account opened fixes nothing.
`bug_reports.changed` is published when a report was marked, and only then.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.

## Keep on this Mac is gone: `get_kept_on_this_mac`, `set_kept_on_this_mac`

Since 21 Oct 2026. `docs/concepts/kit.md`, *A private repository*; `.claude/decisions/2026-10-21-the-place-rows-are-the-choice.md`.
**Removal only**: the two operations, the `/repositories/kept_on_this_mac` route, `KeptOnThisMac` and `SetKeptOnThisMac` in `classic-final:packages/protocol/src/run-memory.ts`, and the refusal `fleet.run_place_kept_here`.
The earlier section on them stands as what the 19 Oct build did.
Bridge called neither, so nothing in it changes.

| Where | Side | Carries |
| --- | --- | --- |
| `set_run_memory_place` | Fleet answers | No longer refuses a place for a repository that was marked; the place chosen is the place kept |
| A repository's tiles and Kit's copy of its `armada.yml` | Fleet reads and writes | Follow the repository's place, `this_mac` where none was chosen |

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
**The store.** `run_memory_kept_here` stays in the file, unread: dropping it is a breaking migration, which every build before this one would refuse the file for.
**The event stream.** Untouched.

## Requests: collections of saved requests, environments of variables, and a send filled from them

Since 19 Oct 2026; rewritten 21 Oct 2026, before any build shipped it, so nothing here is kept for an older client.
The per-host kept header is retired: `set_request_cookie`, `forget_request_cookie`, `list_request_hosts`, `list_request_environments` and `save_request_environments` are gone, with their types and the global `~/.armada/requests.toml`.
The protocol ID moves with `crates/ipc/src`, the operation files, the route table and `classic-final:packages/protocol/src`, and there is no number to take.
Bridge's half is `classic-final:packages/protocol/src/requests.ts` and the `requested` and `saved` rows in `hosted-sessions.ts`, written by hand, field for field.

| Where | Side | Carries |
| --- | --- | --- |
| `get_requests` (`GET /requests?repository=&session_id=`, `agent_access = "Yes"`) | Bridge or an agent reads | `Requests` `{ repository, place, collections[], environments[], not_read[] }`: each collection a `RequestCollection` `{ id, name, headers[], requests[] }` and each environment a `RequestEnvironmentRead` `{ name, production?, variables[], sites[]?, accounts[]?, log?, allowed[]? }`, both with `place` and `hides`; `not_read` each `{ place, why }`. Through the agent's door a command secret carries no `command` or `op`. 422 `fleet.requests_unplaced` |
| `save_request_collection` (`POST /requests/collections`, `No`) | Bridge sends one collection whole | `SaveRequestCollection` `{ repository?, session_id?, collection }`; answers `Requests`. 422 `fleet.request_collection_refused`, 409 `fleet.requests_unread`, 500 `fleet.requests_unwritable` |
| `save_request_environment` (`POST /requests/environments`, `No`) | Bridge sends one environment whole | `SaveRequestEnvironment` `{ repository?, session_id?, environment }`, each variable a `VariableWrite`, **the one type holding a secret's value**; answers `Requests`. 422 `fleet.request_environment_refused`, 409 `fleet.requests_unread`, 500 `fleet.requests_unwritable` or `fleet.request_secret_unkept` |
| `delete_request_environment` (`POST /requests/environments/delete`, `No`) | Bridge sends one environment's name | `DeleteRequestEnvironment` `{ repository?, session_id?, name }`; answers `Requests`. 404 `fleet.no_such_request_environment` where the person's own holds none of that name, 409 `fleet.requests_unread`, 500 `fleet.requests_unwritable` or `fleet.request_secret_unkept` |
| `save_request_to_collection` (`POST /requests/collections/request`, `Yes`) | An agent sends | `SaveRequestToCollection` `{ session_id?, collection, request }`, `collection` an id or a name and `request` a `RequestToSave` `{ name, method, url, headers[], body? }`; answers `RequestSaved` `{ collection_id, request_id }` |
| `send_request` (`POST /requests/send`, `Yes`) | Bridge or an agent sends, Fleet answers 200 | `SendRequest` `{ session_id?, repository?, saved? \| method, url, collection?, environment?, headers[], body? \| body_file? }`, `saved` being `{ collection, request }`; answers `RequestSent` `{ url, status?, ms, headers[], body, truncated, error?, note?, saved? }`, `saved` a `RequestBodySaved` `{ path, bytes, truncated }` on an agent's send alone. 422 `fleet.request_refused`, 409 `fleet.request_commands_unallowed`, 500 `fleet.request_secret_unkept` or `fleet.request_unsent` |
| `send_requests` (`POST /requests/send_many`, `Yes`) | An agent sends one template for each body file and each value, Fleet answers 200 | `SendRequests` `{ session_id?, repository?, environment?, template { method, url, headers[], collection? }, body_files[], vary? { name, values[] }, concurrency?, stop_after? }`; answers `RequestsSent` `{ folder, lines[], note? }`, each line `{ name, status?, ms, saved?, error?, skipped? }`. 422 `fleet.request_refused` or `fleet.requests_unplaced`, 409 `fleet.request_commands_unallowed`, 500 `fleet.request_secret_unkept` or `fleet.request_unsent` |
| `list_request_runs` (`GET /requests/runs?repository=&session_id=&collection=&request=&by=&status=&before=&limit=`, `Yes`) | Bridge or an agent reads | `RequestRuns` `{ runs[], next? }`, each run a `RequestRunSummary` `{ id, at, by, job?, method, url, status?, ms, error?, summary }`, `job` a `RequestRunJob` `{ id, title? }`. `collection` and `request` are ids, required. `by` is `owner` or `agent`, `status` is `2xx`, `3xx`, `4xx`, `5xx` or `failed`, `limit` is 50 and at most 200, `before` is a run's `id`. 422 `fleet.requests_unplaced`, `api.request_run_refused` or `fleet.request_run_refused` |
| `get_request_run` (`GET /requests/runs/one?repository=&session_id=&id=`, `Yes`) | Bridge or an agent reads one run | `RequestRun` `{ id, at, by, job?, collection, request, environment?, sent { method, url, headers[], body? }, answer { status?, ms, headers[], body, truncated, bytes, content_type?, error? } }`. 404 `fleet.no_such_request_run`, 422 `api.request_run_refused` or `fleet.request_run_refused` |
| `SessionRow::Requested` (`kind: "requested"`) | Fleet writes, Bridge reads | `{ id, at, by, method, url, environment?, headers?, body?, status?, ms, error?, response, truncated? }`, `by` one of `owner`, `agent`; `cookie_host` and `kept_header` are gone |
| `SessionRow::Saved` (`kind: "saved"`) | Fleet writes, Bridge reads | `{ id, at, name, collection, collection_id, request }`, `request` the saved request's id |

**Two files per repository, the same type at either place.** The person's own is `requests/<key>.toml` at the repository's place, as `get_repository_flight_controls` reads its file, and `place` says which.
The repository's is its committed `.armada/requests.toml`, which no save writes.
Both are `RequestsFile`, version 1, spelled by hand as `[[collection]]`, `[[collection.requests]]` and `[[environment]]` with `variables`.
The person's own wins by collection `id` and environment `name`, is marked `hides`, and the repository's it hides is not listed.

**A file that will not read is never drawn as empty.** It is named in `not_read` and none of its items are listed.
A save while the person's own will not read is a 409 `fleet.requests_unread`, so it is never written over.

**A variable is plain or secret, and a secret's value is in no file and no answer.**
A file spells a secret as its name and `secret = true`, and one spelling a value does not read.
`VariableRead` answers a plain one's `value` and a secret's `set`, and has no field for a secret's value.
`VariableWrite` carries it once, Bridge to Fleet, into the Keychain; a secret sent without one keeps the one kept, and a variable left out is forgotten with its Keychain item.
Deleting an environment forgets each of its secrets first, and a Keychain that will not forget one leaves the file unwritten.
Its `Debug` is written by hand and prints no value.
A commit or package of the file carries a secret's name and never its value.

**A command secret is read by running a command, and runs only once the person allowed it** (since 30 Nov 2026, armada-90r5.2).
A file spells one `{ name, secret = true, command = "…" }`, or `op = "op://…"` for the 1Password preset, and never with a `value`; `VariableWrite` and `VariableRead` spell it the same way, with `runs: true` on the read.
`VariableRead::Command` carries its command to Bridge, and through the agent's door it carries none: `get_requests` reads the door as `send_request` does.
Fleet runs it in the person's login shell at the moment of use and keeps nothing it prints; the preset runs `op read`, the reference an argument the shell never parses.
A send naming one of an environment whose commands are not allowed as they read now is a 409 `fleet.request_commands_unallowed`, nothing run and nothing sent, and from a Job it raises `WaitingSource::SecretCommands` on that Job's Needs you.
His `Allow` is kept in `secret_command_allows` against the commands' text, so a changed command asks again; `Refuse` takes the ask back. The agent is told either with `Notice::SecretCommands`.
What a command prints is hidden in everything answered, as a Keychain secret's value is.

**An environment holds what a UAT round reaches through it**: `[[environment.site]]` `{ name, url, version? }`, the version check `{ url, pick? }` or `{ command }`; `[[environment.account]]` `{ name, username, password, site?, code?, sign_in? }`, `password` and `code` naming secret variables of the same environment and `sign_in` `{ form }` or `{ api, cookie, page? }` ([Signing in a test account](protocol/the-job-browser.md#signing-in-a-test-account)); `[environment.log]` `{ command }` or `{ file }`; `[[environment.allowed]]` `{ name, command }`; and `production = true`.
Each is absent where it holds nothing, so a file from before reads unchanged.
A save refuses a blank or doubled name, an address that is not `http` or `https`, and an account whose password names no secret.
`requesting::round_environment` refuses a production environment as a round's.

**A send fills every `{{name}}` in Fleet**, in the address, the headers and the body, from the environment named, secrets included.
A saved request goes with its collection's headers under its own; its own request takes the named `collection`'s the same way.
A `{{name}}` that is not filled is sent as written, and `note` names it.
**Everything answered and written carries a secret as `{{name}}`**: the answer, the row, the told words and any error.
A value shorter than six characters is not hidden, as a kept cookie's was not, so a short value is not matched inside ordinary words.

**Who sent it is the door it came through.** A request carrying Bridge's or the phone's caller header is the owner's; the agent's door and a request naming nobody are an agent's.
An agent's answer drops `set-cookie` and is cut at 32 KiB, and the agent is not told what it already holds.
**An agent's whole body is saved**, since 30 Oct 2026: read off the wire to 16 MiB, secrets hidden over all of it, and written to `requests/<row id>.json` or `.txt` under the Job's scratch folder, which goes when the Job ends.
`saved` names the file, the bytes written and whether the body ran past 16 MiB; a write that fails leaves it out and says why in `note`.
Only a Job whose thread is open gets a file, so a name Fleet does not know never becomes a path.
`saved` is optional and Bridge sends only as the owner, so a Bridge without the field reads every answer it is sent.
An owner's send with a Job open writes the row and tells that Job's agent, in the shape a run's end is told.
An agent's `save_request_to_collection` writes a `saved` row and tells the agent nothing.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
Were a pair to meet anyway, a Fleet without the routes answers 404, which Bridge words as a read or send that failed.

**The event stream.** A `requested` or `saved` row is published as `session.row` like any other, and nothing new.
The open risk below is unchanged by this rewrite: a `requested` row still carries up to 16 KiB of answer and 64 KiB of request body, and a `saved` row is small.
The saved body goes to a file and never to the stream, so it leaves the risk where it was.
A run is written to the store and not published, so the two reads add nothing to the stream and leave the open risk where it was.

## One file a Job wrote, as its change: `get_session_file_change`

Since 22 Oct 2026. `docs/concepts/fleet.md`, *Write clashes*, has the write table it checks against.
**Additive only**: one operation, one route and the type it answers; no event kind, no error on an existing operation and no field on an existing type.
The protocol ID moves with `crates/ipc/src`, the operation file and the route table, and there is no number to take.
Bridge's half is `SessionFileChange` in `classic-final:packages/protocol/src/territory.ts`, written by hand, field for field.
Bridge's call is `ClashesHost.fileChange` in main; no channel, preload entry or screen reads it yet.

| Where | Side | Carries |
| --- | --- | --- |
| `get_session_file_change` (`GET /sessions/file_change?session_id=&path=&seen=`, `Bridge only`) | Bridge asks, Fleet answers 200 | `SessionFileChange` `{ stamp, diff, cut?, unchanged? }`. 404 `fleet.no_such_session`, 409 `fleet.session_no_worktree`, 409 `fleet.session_path_not_edited`, 500 `fleet.session_file_change_unread` |

**Only a path the write table credits the Job with is read**, and git is not asked for any other. The read is one literal path's `git diff` against the working tree, never the tree whole.
**`stamp` is opaque.** Sent back as `seen`, an equal one is answered `unchanged` with an empty `diff`.
**Bridge asks on a `session.edited` entry naming the file, never on a timer.** The operation's notes carry the cost.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
**The event stream.** Untouched: the read is asked over HTTP and publishes nothing, so the open risk below is neither better nor worse.

## Where a failed Check failed: `blame` on the `check` row

Since 22 Oct 2026. `docs/concepts/cockpit.md`, *A Job open*.
**Additive only**: one optional field on an existing thread row and the type it carries; no operation, route, event kind or error.
The protocol ID moves with `crates/ipc/src` and `classic-final:packages/protocol/src`, and there is no number to take.
Bridge's half is `CheckBlame` and `blame` on the `check` row in `classic-final:packages/protocol/src/hosted-sessions.ts`, written by hand, field for field.

| Where | Side | Carries |
| --- | --- | --- |
| `SessionRow::Check` (`kind: "check"`) | Fleet writes, Bridge reads | Gains `blame`, absent while running, on a pass, and where the log names no file in the slot; never `null` |
| `CheckBlame` | Fleet writes | `{ path, line? }`: `path` relative to the slot the run stood in, `line` 1-based |

**Read once, as the run ends, from the log `end` carries**, its last 64 KiB, by `adapters::check_blame`: rustc's `-->` under an error, a Rust panic's location, vitest's `❯` frames and `FAIL` header, a node `at` frame, and tsc's two spellings.
A source file wins over a test file wherever the log names both, and only a file on disk in the slot is kept.
The row is stored as written, so no read of the thread parses a log, and a row kept before this change has no `blame`.
**The Field draws its blame line from `blame` alone**; the run's `target` is no longer read for it, so a row with no `blame` draws no line.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
**The event stream.** The row is published as `session.row` and the Session as `session.changed`, as before; a failed row grows by one short path.
The open risk below is neither better nor worse.

## What the Logbook hands out mid-task: `recall` and `get_logbook_for_subagent`

Since 22 Oct 2026. `docs/concepts/logbook.md`, *Recall*.
**Additive only**: two operations, two routes and the types they answer; no event kind, no error on an existing operation and no field on an existing type.
The protocol ID moves with `crates/ipc/src`, the operation files, the route table and `classic-final:packages/protocol/src`, and there is no number to take.
Bridge's half is `classic-final:packages/protocol/src/logbook.ts`, written by hand, field for field; no screen reads either yet.

| Where | Side | Carries |
| --- | --- | --- |
| `recall` (`GET /logbook/recall?query=&section=&manifest_id=`, `Yes`) | An agent asks, Fleet answers 200 | `Recalled` `{ entries[] }`, each `{ section, kind, state, text, confirmed_by }`. 422 `fleet.session_unnamed` for a blank `query` or a `section` that is not `repo`, `habits` or `machine` |
| `get_logbook_for_subagent` (`POST /logbook/subagent`, `No`) | The Armada mod asks, Fleet answers 200 | Body `SubagentAsk` `{ session_id, prompt }`; `ForSubagent` `{ text }`, empty where the Logbook holds nothing |

**The start note is not on the wire.** It is built in Fleet and handed to the process as `--append-system-prompt`, so the Logbook note changes no type.
**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
A mod newer than its Fleet gets a 404 from `/logbook/subagent` and hands the subagent nothing.

## Watches on the wire: `start_watch`, `weigh_watch`, `stop_watch`, `list_watches`

Since 22 Oct 2026. The design is *Fleet watches CI and deploys for a Job*, under `docs/design/`, and spike 36 is what backs it.
Four operations, four routes, one event kind and the types they carry. `weigh_watch`'s `ours` carries a `sentence` since its first build, which a body without one is refused for.
The protocol ID moves with `crates/ipc/src`, the operation files, the route table and `classic-final:packages/protocol/src`, and there is no number to take.
Bridge's half is `classic-final:packages/protocol/src/watches.ts`, written by hand, field for field; no main-process call, channel or screen reads it yet.

| Where | Side | Carries |
| --- | --- | --- |
| `start_watch` (`POST /watches/start`, `agent_access = "Yes"`) | An agent starts one | `StartWatch` `{ session_id?, name, recipe, values? \| command[], every, gives_up_after?, follows?, set_aside[]? }`; answers `WatchSummary`. 400 for neither shape or both; 422 `fleet.watches_unplaced`, `fleet.watch_refused`, `fleet.watch_recipe_unknown`, `fleet.watch_value_refused`, `fleet.watch_too_often`, `fleet.watch_gives_up_too_late`; 409 `fleet.watch_limit_reached` |
| `weigh_watch` (`POST /watches/weigh`, `Yes`) | An agent weighs a failed reading | `WeighWatch` `{ session_id?, watch, verdict: "ours", sentence }` or `{ ..., verdict: "not_ours", sentence, parts[] }`; answers `WatchSummary`. 404 `fleet.no_such_watch`; 409 `fleet.watch_ended`, `fleet.watch_not_failed`; 422 `fleet.watch_part_unreported`, `fleet.watch_refused` |
| `stop_watch` (`POST /watches/stop`, `Yes`) | Bridge's Stop, or an agent | `StopWatch` `{ session_id?, watch }`; answers `WatchSummary`, ended `stopped`, or as it stands where it had ended. 404 `fleet.no_such_watch` |
| `list_watches` (`GET /watches?session_id=`, `Yes`) | Bridge or an agent reads | `WatchList` `{ session_id, watches[] }`, the newest first. 422 `fleet.watches_unplaced`, `fleet.no_such_session` |
| `watches.changed` (event, Bridge only) | Fleet publishes on any change to one of a Job's watches | `WatchList`, whole |
| `WatchSummary` | Fleet writes | `{ id, session_id, name, command[], recipe?, every_seconds, gives_up_after_seconds, follows?, environment?, state, live, started_at, last?, readings[]?, set_aside[]?, verdicts[]? }`; `readings` the newest 50, oldest first, `last` the newest; a verdict `{ at, verdict, sentence, parts[]? }`, `state` one of `waiting`, `running`, `passed`, `failed`, `gave_up`, `broken`, `stopped` |
| `WatchReading` | Fleet writes | `kind: "read"` `{ at, state, finished, says, link?, parts[]? }` or `kind: "broken"` `{ at, why, output? }` |

**DTOs, not `core_model::Watch`.** The domain type keeps every part a reading carried and the last reading whole, so a weighing can be held to them; neither list reaches the wire.
**The command's line is not the wire.** `ipc::read_watch_line` reads a command's last line into `core_model::Reading`, in `ipc` because untyped JSON is read there and in `store` only, and nothing serialises it back.
**A value fills one whole argument.** A recipe's item written `{sha}` is replaced by `values.sha`, and no item is read by a shell.
**The Job is the connection's** where Fleet hosts it, else the body's `session_id`, as `send_request`'s is. A placed Job weighs and stops its own watches only; Bridge places none and stops any.

**Run and kept.** The store keeps every watch, its newest 50 readings, set-asides, verdicts and the notices told, so a restart carries on (`store::KeptWatch`).
Fleet runs due watches on a 5 second timer of their own, `fleet::watches::running`.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
**The event stream.** `watches.changed` carries a Job's watches whole, history included, on a start, a weighing, a Stop, an end and a reading that reads differently from the one before.
A reading that reads the same is published at most every 5 minutes, so Bridge's age of a reading stays near and the stream does not carry 50 readings every 30 seconds; a reading carries up to 81 parts, 5.3 KB, in spike 36.

### Setting a watch up: `try_watch`, `list_watch_recipes`, `save_watch_recipe`, and a terminal watch

Since 26 Oct 2026. Three operations, three routes and the types they carry, and four optional fields on what was there.
The protocol ID moves with `crates/ipc/src`, the operation files, the route table and `classic-final:packages/protocol/src`, and there is no number to take.
Bridge's half is `classic-final:packages/protocol/src/watches.ts`, written by hand; nothing in Bridge reads the new types yet.

| Where | Side | Carries |
| --- | --- | --- |
| `try_watch` (`POST /watches/try`, `Yes`) | An agent runs one reading | `TryWatch` `{ session_id?, recipe, values? \| command[] }`; answers `WatchTried` `{ reading, command[], cwd, path, login_shell, scratch }`. 400 for both shapes, neither, or any other key; 422 `fleet.watches_unplaced`, `fleet.watch_recipe_unknown`, `fleet.watch_value_refused`, `fleet.watch_refused` |
| `list_watch_recipes` (`GET /watches/recipes?session_id=`, `Yes`) | An agent reads the recipes | `WatchRecipeList` `{ recipes[], left_out[]? }`, each `{ name, values[], command[], source, every_seconds, gives_up_after_seconds?, environment? }`, `source` one of `armada`, `repository`, `machine`. 422 `fleet.no_such_session` |
| `save_watch_recipe` (`POST /watches/recipes/save`, `Yes`) | An agent keeps a recipe on this Mac | `SaveWatchRecipe` `{ session_id?, name, script?, command[]?, every, gives_up_after?, environment?, replace? }`; answers `WatchRecipeSaved` `{ recipe, file, script?, replaced }`. 409 `fleet.watch_recipe_shipped`, `fleet.watch_recipe_exists`; 422 `fleet.watch_refused`, `fleet.watch_too_often`, `fleet.watch_gives_up_too_late`; 500 `fleet.watch_recipe_unwritten` |
| `StartWatch` | Gains a third shape | `{ ..., in_terminal, regex?, gives_up_after? }`, a terminal watch. 409 `fleet.watch_terminal_closed` where the Job has no terminal open |
| `WatchSummary` | Gains three fields | `in_terminal?`, `regex?` (sent only as `true`), and `login_shell?`, `{ kind: "read" }` or `{ kind: "fell_back", why }`, while Fleet holds the watch's environment |

**The command's line is written by Armada too.** `ipc::watch_line` writes the line `armada watch-line` prints for the recipes Armada ships, and `ipc::read_watch_line` reads it back whole; it is still not the wire to Bridge.
**Always loaded.** An operation file may say `always_loaded = true`; the door then lists that tool with the harness's `_meta` key, which the harness adapter names (`AgentHarness::always_loads_tool`).
The key is on the agent's tools list only, and Bridge reads nothing of it.
A tool earns it only when most Jobs call it and its definition is under about 1k tokens (2.7 characters to the token); every definition sits in each request of every thread.
`waiting_for`, `all_done` and `finish_up` are the three: of 459 Job threads on one Mac, 21 Oct to 4 Nov, 63%, 88% and 87% called them.
`record_plan` and `show_window` were called by 78% and 57%, but their descriptions alone run near 3k characters, so they stay behind a search.
The seven watch tools were called by a fifth of Jobs at most and run from 0.8k to 5.3k characters, so they load behind a search, and the rules name the `select:` line that loads them.

### Tidying a Job's watches: a run of readings, ended watches on asking, and `delete_watch`

Since 26 Oct 2026. The protocol ID moves with `crates/ipc/src`, the operation files, the route table and `classic-final:packages/protocol/src`, and there is no number to take.

| Where | Side | Carries |
| --- | --- | --- |
| `WatchReading` | Fleet writes | Gains `count?` and `last_at?` on both kinds. In `readings`, back-to-back readings that read the same are one: `at` the first, `last_at` the last, `count` how many, absent for one. A read is the same in `state`, `finished`, `says`, `link` and `parts`; a broken one in `why`, with the last one's `output` |
| `WatchSummary.last` | Fleet writes | The newest reading as taken, never a run, so its `at` is its own |
| `delete_watch` (`POST /watches/delete`, `Yes`) | Bridge's delete control, or an agent | `DeleteWatch` `{ session_id?, watch }`; answers the Job's `WatchList` after, live and ended, and publishes `watches.changed`. The store forgets the watch, its readings, set-asides, verdicts and notices. 409 `fleet.watch_live` for a live one, "Stop it first."; 404 `fleet.no_such_watch` |
| `list_watches` (`GET /watches?session_id=&ended=`) | Bridge or an agent reads | Live watches only, unless `ended=true`. Any value but `true` or `false` is a 400 `api.undecodable_request`. Bridge asks for ended ones, as `watches.changed` carries them whole |

**The store keeps every reading.** Only the answer collapses them, in `ipc::collapsed`.

### A watch that ended not ours: `not_ours` and `watch_not_ours`

Since 26 Oct 2026. The protocol ID moves with `crates/ipc/src`, the operation files, the route table and `classic-final:packages/protocol/src`, and there is no number to take.

| Where | Side | Carries |
| --- | --- | --- |
| `WatchState` (`WatchSummary.state`) | Fleet writes | Gains `not_ours`: every counted part passed while a part set aside still reads `failed`. An end once the reading is finished; never `passed`. The readings keep their own states |
| `WaitingSource` (`WaitingItem.source`) | Fleet writes | Gains `watch_not_ours`: id `watch_not_ours:<watch id>`, text `<watch>: <parts> failed`, act `answer` whose `target` is the watch id, options `Ignore` (choice 0) and `Fix it` (choice 1). Derived on every read from the store's watch, while the Job is live |
| `answer_waiting` on it | Bridge writes | `Ignore` settles it and sends nothing; `Fix it` sends the agent the parts, each sentence and the link, then settles it; words alone are a message to the agent. `dismiss_waiting` settles it too |

| `weigh_watch` `not_ours` | An agent writes | Gains `evidence?`, `{ links[]?, logs[]?, errors[]? }`: links to what was watched, log files the agent saved, and the exact error lines. Refused with `ours`. Kept with the verdict, blank entries dropped |
| `read_watch_log` (`GET /watches/log?watch=&log=`, `agent_access = "No"`) | Bridge reads | `ReadWatchLog` `{ watch, log }`; answers `WatchLog` `{ watch, log, text }`, the file whole. Only a path a kept reading of that watch carries is read; any other is a 404 `fleet.no_such_watch_log`. Bridge's main process opens only files a Job's ledger names, so the side panel reads a log through Fleet |
| `WatchVerdictGiven.evidence` | Fleet writes | The same, on the verdict as kept; absent where it carried none |
| `WatchPart` | Fleet writes | Gains `link?`, `error?` and `tail?`: where to look at the part, the exact lines it failed on, and the last lines of its own log, as the command's line gave them. The line's `parts[]` takes the same three, so a hand-written command can give them |
| `WatchReading.log` | Fleet writes | Both kinds gain `log?`: the path of a file under Fleet's state holding the whole stdout and stderr of a run that failed or broke, as much as the run captured (the last 64 KiB of each stream), its first line saying when either was cut. A run of readings carries its last one's. Deleting the watch, or the Job ending, deletes the file |

**No new field on the item.** Bridge reads the watch from `watches.changed` by the act's `target`, so Escalate's summary is drawn from what the session already holds and nothing reaches Fleet.
**The event stream.** No new event: the Job's row is published again when a watch ends, a weighing that ends one included, so the item arrives with it.

### A pull request dismissed from what holds a Job open: `dismiss_wait`

Since 30 Oct 2026. The protocol ID moves with `crates/ipc/src`, the operation file and the route table, and there is no number to take.

| Where | Side | Carries |
| --- | --- | --- |
| `dismiss_wait` (`POST /watches/dismiss_wait`, `agent_access = "No"`) | Bridge writes | `DismissWait` `{ session_id, pull_request }`: the cross on a pull request row of the Waiting band. Answers the Job's `SessionRecord` and publishes `session.changed`. A pull request the Job holds no `pr` attachment for is a 404 `fleet.no_such_pull_request_held`; one already dismissed is answered as it stands |
| `HeldOpenBy::PullRequest` (`SessionRecord.held_open_by`) | Fleet writes | No longer lists a pull request once dismissed. The pull request itself, its auto-merge and the agent's notice of its merge or failure are untouched |
| `Attachment.detail` of a `pr` row | Fleet writes | Gains `wait_dismissed = "true"` once dismissed, carried through every later read of the forge and report of the mod. No new field on the wire type |

**Why a detail key.** The dismissal belongs to one Job's hold on one pull request, which is the attachment row, and `detail` is already the map Fleet writes that row's facts into.

## Not a question: `misread` on `dismiss_waiting`

Since 23 Oct 2026. `docs/concepts/session/waiting-on-the-person.md`, *A question that asks nothing*.
**Additive only**: one optional field on an existing body; no operation, route, event kind or error.
The protocol ID moves with `crates/ipc/src` and `classic-final:packages/protocol/src`, and there is no number to take.
Bridge's half is `misread` on `DismissWaiting` in `classic-final:packages/protocol/src/sessions.ts`, written by hand.

| Where | Side | Carries |
| --- | --- | --- |
| `DismissWaiting` (`POST /sessions/waiting/dismiss`) | Bridge writes, Fleet reads | Gains `misread`, sent only as `true`; absent reads as `false` |

**Only an item Fleet read from a reply takes it**: on a `replied` item Fleet drops the item as before and keeps its text in `reply_misreads`; on any other source the dismiss is refused and the item stands.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
**The event stream.** Untouched: the Session is published as `session.changed` as on any dismiss, so the open risk below is neither better nor worse.

## A question: `confirm_waiting` and `confirmed`

Since 23 Oct 2026, the thumbs up beside *Not a question* above.
**One operation and one field**: a new route, and an optional field on an existing type; no event kind or error.
Bridge's half is `ConfirmWaiting` and `confirmed` on `WaitingItem` in `classic-final:packages/protocol/src/sessions.ts`, written by hand.

| Where | Side | Carries |
| --- | --- | --- |
| `ConfirmWaiting` (`POST /sessions/waiting/confirm`) | Bridge writes, Fleet reads | `session_id` and `item_id`; answered with the Session's record |
| `WaitingItem.confirmed` | Fleet writes, Bridge reads | `true` on a `replied` item whose text is in `reply_confirmed`; sent only as `true` |
| `WaitingItem.approves` | the agent writes, Fleet reads and writes, Bridge reads | `true` on an item the agent raised to ask him to approve a result; sent only as `true`, absent means false. Fleet gives it exactly two options, Approve then Ask for changes, and his Approve closes a `you_approved` gate |

**Only an item Fleet read from a reply takes it**: on a `replied` item Fleet keeps its text in `reply_confirmed` and the item stays; on any other source the confirm is refused and the item stands unconfirmed.

**Skew.** As above.
**The event stream.** The Session is published as `session.changed`, so the open risk below is neither better nor worse.

## A closed item is kept whole: `closed`, `reopen_waiting` and `list_closed_waiting`

Since 29 Oct 2026. `docs/concepts/session/waiting-on-the-person.md`, *A closed item is kept whole*.
**Two operations and one field**: a command Bridge sends, a query an agent reads, and a list on the Session's record; no event kind.
Bridge's half is `ClosedWaiting`, `ClosedWaitingList`, `ReopenWaiting` and `closed` on `SessionRecord` in `classic-final:packages/protocol/src/sessions.ts`, written by hand.

| Where | Side | Carries |
| --- | --- | --- |
| `SessionRecord.closed` | Fleet writes, Bridge reads | `ClosedWaiting` `{ item, at, ended? }`, newest first, at most 50: `item` the `WaitingItem` as it stood, `at` when it was closed, `ended` sent only as `true`. Absent when none |
| `reopen_waiting` (`POST /sessions/waiting/reopen`, `agent_access = "No"`) | Bridge sends, Fleet answers 200 | `ReopenWaiting` `{ session_id, item_id }`; answered with the `SessionRecord`. 409 `fleet.session_waiting_unheld` for an id nothing closed holds; 422 `fleet.session_waiting_unreopenable` for one with `ended` |
| `list_closed_waiting` (`GET /sessions/waiting/closed?session_id=`, `agent_access = "Yes"`) | An agent reads | `ClosedWaitingList` `{ session_id, closed[] }`, the same entries. 422 `fleet.session_waiting_unnamed` for a call that places no Job |

**Kept at the close.** `dismiss_waiting` writes the item's snapshot into new nullable columns of `session_waiting_dismissed` (additive, `20261029T0100Z-session_waiting.closed`).
The id stays dismissed until `reopen_waiting` deletes the row.
**`ended`** is read on every record by lifting every closed item's dismissal in a second pass over the same reads and asking which ids come back; the agent's own items are reopenable while the Job lives.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
**The event stream.** The Session is published as `session.changed` on a close and a reopen, as on any dismiss.
The record gains up to 50 small entries, so the open risk below is neither better nor much worse.

## The Job open when a note was pinned: `SessionNote.job`

Since 23 Oct 2026. The pinned note above, `docs/concepts/session.md`.
**One optional field on an existing type**: no operation, route, event kind or error.
Bridge's half is `job` on `SessionNote` in `classic-final:packages/protocol/src/session-notes.ts`, written by hand.

| Where | Side | Carries |
| --- | --- | --- |
| `SessionNote.job` | Bridge sends | Labelled lines naming the Job open when he pinned the note: its title and id, branch and transcript; left off when empty |

They name the Job and no more: Report's messages, tool calls and timeline, carried with a note, read as the task and buried his words.
**Fleet puts them after his words and a blank line**, under a line calling them background, not the task, and before the handoff.
A batch puts them in the block of the note that carries them.
Bridge sends them on the first note of a send alone, and none to the Job that is open.

**Skew.** As above.
**The event stream.** Untouched.

## A draft withdrawn: `withdraw_draft`, and `withdrawn` on `DraftHow`

Since 27 Oct 2026. `docs/concepts/session/proposing-a-draft.md`.
**One operation and one enum value**: a new route, its body, and a value on an existing enum; no event kind and no field on an existing type.
The protocol ID moves with `crates/ipc/src`, the operation file and the route table, and with `classic-final:packages/protocol/src` for Bridge's half.
Bridge's half is `"withdrawn"` in `DraftHow` in `classic-final:packages/protocol/src/hosted-sessions.ts`, written by hand.

| Where | Side | Carries |
| --- | --- | --- |
| `DraftHow` (on `DraftSettled.how`, a `draft` row's `settled`) | Fleet writes, Bridge reads | Gains `withdrawn`: dropped by the person's Dismiss or the job's `withdraw_draft`. `words` is his reason, absent when he gave none and always absent for the job's own |
| `withdraw_draft` (`POST /sessions/withdraw_draft`, `agent_access = "Yes"`) | An agent writes | `WithdrawDraft` `{ draft, session_id? }`, `draft` the `draft:<row id>` or the bare row id; answers the `SessionRecord`, or through the door a receipt `{ session_id, withdrawn }`. 422 `fleet.draft_withdraw_not_open` for another job's draft, a settled one or an unknown id, with nothing written; 422 `fleet.draft_withdraw_unnamed` for a call that places no job |
| `dismiss_waiting` on a `draft:<row id>` | Bridge writes | No new field. Fleet now sends the job `Withdrawn: <title>` and `Do not propose it again.`, with the reason on a line after it where it is not blank, and settles the row `withdrawn` only once that is sent |

**A Bridge that matches `DraftHow` exhaustively** meets a value it did not know; the mirror gains it in the same change, and equal IDs hold the two together.

**Skew.** As above.
**The event stream.** No new event: either way of withdrawing publishes `session.changed`, as an answer does. The open risk below is neither better nor worse.

## A quiz round withdrawn: `withdraw_quiz`

`docs/concepts/quiz.md`.
**One operation**: a new route and its body; no event kind, no enum value and no field on an existing type. The protocol ID moves with `crates/ipc/src`, the operation file and the route table.

| Where | Side | Carries |
| --- | --- | --- |
| `withdraw_quiz` (`POST /sessions/withdraw_quiz`, `agent_access = "Yes"`) | An agent writes | `WithdrawQuiz` `{ round, session_id? }`, `round` the id `quiz` answered with or the item's `quiz:<round>`; answers the `SessionRecord`, or through the door a receipt `{ session_id, withdrawn }`. 422 `fleet.quiz_withdraw_not_open` for another job's round, one answered, dismissed or withdrawn, or an unknown id, with nothing written |

**Skew.** As above.
**The event stream.** No new event: it publishes `session.changed`, as an answer does.

## A Job an agent started waits in its parent's Needs you: `held_child`, `queued` and `started`

Since 28 Oct 2026. `docs/concepts/session.md`, *A Job an agent started*.
**Two enum values and one optional field**: no operation, route, event kind or error.
The protocol ID moves with `crates/ipc/src`, the operation files and `classic-final:packages/protocol/src`, and there is no number to take.
Bridge's half is `held_child` on `WaitingSource` in `classic-final:packages/protocol/src/sessions.ts`, and `queued` on `StartHeld` and `started` on `LinkedEvent` in `hosted-sessions.ts`, written by hand.

| Where | Side | Carries |
| --- | --- | --- |
| `WaitingSource` (`WaitingItem.source`) | Fleet writes, Bridge reads | Gains `held_child`: id `start:<child id>`, text `Press Start on "<child title>"`, act `message` whose `target` is the child's id. Derived from a `started_to` child still held on its start card; dropped when the child starts or ends |
| `answer_waiting`, `dismiss_waiting` on it | Bridge writes | Both refused 422 `fleet.session_waiting_empty`, and the item stands: `begin_session` on the child is what settles it |
| `StartHeld.queued` (`hosted.start`) | Fleet writes, Bridge reads | `bool`, left out when false. Start was pressed while the proposer was still reading; the Job starts when the reading ends |
| `BeginSession.delivery` | Bridge writes | No new field. While the proposer is reading, the press is queued and `delivery` may be absent: the reading's landing is taken |
| `LinkedEvent` (a `linked` row's `event`) | Fleet writes, Bridge reads | Gains `started`: a Job the parent's agent started left its start card, written in the parent's thread |

**Fleet writes all three since the change after it.** The item is read off the child on every read of the parent, the queued press is in memory as the reading is, and `started` is told once per child.
**A Bridge that matches `WaitingSource` or `LinkedEvent` exhaustively** meets values it did not know; the mirror gained them first, and equal IDs hold the two together.

**Skew.** As above.
**The event stream.** No new event: the item and `queued` ride the `session.changed` a hosted Job already publishes, and `started` one more `session.row` on the parent.
The open risk below is neither better nor worse.

## A sketch approved or sent back: `answer_sketch`, and `asked`, `drawn` and `settled` on a sketch

Since 28 Oct 2026. `crates/ipc/operations/answer_sketch.toml`.
**One operation and keys of a sketch's `detail`**: a new route, its body and one enum; no event kind and no field on an existing type.
The protocol ID moves with `crates/ipc/src`, the operation file and the route table, and with `classic-final:packages/protocol/src` for Bridge's half.
Bridge's half is `AnswerSketch` and `SketchHow` in `classic-final:packages/protocol/src/sessions.ts`, written by hand, `answerSketch` on its Fleet client, and the `detail` keys read by `sketchOf` in `classic-final:packages/screens/src/sessions-wire.ts`.

| Where | Side | Carries |
| --- | --- | --- |
| `answer_sketch` (`POST /sessions/sketch/answer`, `agent_access = "No"`) | Bridge writes | `AnswerSketch` `{ session_id, sketch, drawn, how, words? }`, `how` `approved` or `sent_back`; answers the `SessionRecord`. 409 `fleet.sketch_redrawn` for a `drawn` that is not the sketch's now; 422 `fleet.sketch_not_open`, `fleet.sketch_answer_empty` and `fleet.sketch_answer_unnamed`, with nothing written or sent |
| `detail.asked`, `detail.drawn` on an artifact of form `sketch` | Fleet writes, Bridge reads | `asked` `"true"` on every sketch `show_sketch` draws unless the call passed `asks: false`, and `drawn` an id new on every draw. A plan's sketch has neither |
| `detail.settled`, `detail.settled_at`, `detail.words` | Fleet writes, Bridge reads | How he answered, `approved` or `sent_back`, when, and his note. Gone when the title is drawn again |

**Not the agent's `waiting_for` item**: the owner answers a sketch on its card, and since 29 Oct Fleet raises it in his Needs you as `sketch` (below).
The job is told as his message, as a draft's answer is, and the rail reads an approval back off that message.

**Skew.** As above.
**The event stream.** No new event: an answer publishes `session.changed`, as a draft's does. The open risk below is neither better nor worse.

## Fleet offers a refresh of the preview: `preview_offer`, and `moved` on a left-out branch

Since 28 Oct 2026. Fleet stopped raising `preview_offer` on 13 Nov 2026 and the module is gone; the value stays on the wire.
**One enum value and one optional field**: no operation, route, event kind or error.
The protocol ID moves with `crates/ipc/src` and `classic-final:packages/protocol/src`, and there is no number to take.
Bridge's half is `preview_offer` on `WaitingSource` in `classic-final:packages/protocol/src/sessions.ts` and `moved` on `left_out` in `building.ts`, written by hand, and it came first.

| Where | Side | Carries |
| --- | --- | --- |
| `WaitingSource` (`WaitingItem.source`) | Fleet writes, Bridge reads | Gains `preview_offer`: id `preview:<branch>@<tip>`, text `<branch> moved since the preview left it out: <why>`, act `run` whose `target` is `scripts/preview --restart`. Raised on each live Job holding a branch the preview left out, once that branch's local tip moves past the one it was left out at, and not for a branch left out for a breaking migration. Kept once a (Job, branch, tip, build), so a Fleet restart raises nothing again; dropped once the build changes |
| `dismiss_waiting` on it | Bridge writes | No new field. Skip: the id is dismissed and the agent is told nothing. The same tip is not offered again; a newer one is |
| `answer_waiting` on it | Bridge writes | Refused 422 `fleet.session_waiting_empty`, and the item stands. Refresh preview runs the command, as the Fleet panel's switch does |
| `FleetBuildReport.left_out[].moved` | Fleet writes, Bridge reads | `bool`, left out when false. The branch's local tip is not the one it was left out at. Read off local refs, so the report never waits on the network |

**Fleet no longer restarts the preview by itself.** Before this, the sweep ran `scripts/preview --restart` when a left-out branch moved; now it only offers, and the restart waits for the owner's press.
The build notice does not take an offer for a restart wait it answers, so a new build never sends the agent an answer to it.
**A Bridge that matches `WaitingSource` exhaustively** meets a value it did not know; the mirror gained it first, and equal IDs hold the two together.

**Skew.** As above.
**The event stream.** No new event: a new offer publishes `session.changed` on its Job, and so does a build change that drops one.
The open risk below is neither better nor worse.

## A Job offers a branch for the preview: `offer_preview`, `get_preview_offers`

Since 13 Nov 2026. `crates/fleet/src/previewing.rs`, `crates/ipc/src/preview.rs`.
**Five operations, one event kind and a table.** The protocol ID moves with `crates/ipc/src` and `crates/ipc/operations/`, and there is no number to take.
`classic-final:packages/protocol/src` has no half of these yet: no Bridge draws the row, and the native Bridge reads the answer when it is built to.

| Where | Side | Carries |
| --- | --- | --- |
| `offer_preview`, `withdraw_preview` | The Job writes | `POST /sessions/offer_preview` and `/sessions/withdraw_preview`, `agent_access = "Yes"`, placed by the connection as `defer_later` is. Answered `PreviewOffered { branch, tip, state }` and `PreviewWithdrawn { branch }` |
| `get_preview_offers` | Bridge reads | `GET /fleet/build/offers`, `PreviewOffers { offers, refresh?, left_out? }`. A row is `{branch, tip, session_id, title, about, offered_at, state, why?, files?, in_build, mac?}`, `mac` the id of the Mac the offer lives on and absent for this Mac's own, and `refresh` is `{id, branches}`. `left_out` is `[{mac, name, why}]`, the Macs whose ready offers are left out of the refresh, absent when none is. The ready offers of every paired Mac that is awake and on this build are in `offers` and `refresh` |
| `share_preview_offers` | the Gateway calls | `GET /other_mac/preview_offers`, `PreviewOffers`, cut to this Mac's own ready offers that are on origin; `preview_offers.changed` crosses cut the same way |
| `hold_other_mac_preview_offers` | the Gateway calls | `PUT /other_macs/preview_offers`, `OtherMacPreviewOffers { mac, offers }`, replacing all held from it, then a check of both Macs' offers. Answers `MacNamed` |
| `skip_preview_refresh` | Bridge writes | `POST /fleet/build/offers/skip`, `SkipPreviewRefresh { id }`, `Bridge only` |
| `preview_offers.changed` | Fleet writes, Bridge reads | `PreviewOffers`, whole, published when the answer differs from the last one sent, as `write_clashes.changed` is |
| `get_build_notes` | Bridge reads | `GET /fleet/build/notes`, `BuildNotes { commit?, notes }`. A note is `{branch, tip, session_id, title, about, look?, steps?, job_ended, looked_at, verdict?}`, `verdict` `good` or `needs_work`, and a step is `{say, act?}` |
| `mark_build_note_looked_at`, `send_build_note_feedback` | Bridge writes | `POST /fleet/build/notes/looked_at` with `MarkBuildNoteLookedAt { branch, tip, verdict? }`, answered `BuildNotes`, and `POST /fleet/build/notes/feedback` with `SendBuildNoteFeedback { branch, tip, words }`, answered `BuildNoteFeedbackSent { session_id, started }`. `agent_access = "No"`, and a 403 `api.the_persons_own` from inside a Job |
| `build_notes.changed` | Fleet writes, Bridge reads | `BuildNotes`, whole, published when the answer differs from the last one sent |
| Notices to the Job | Fleet writes | `Notice::BuildMoved`: no new value, so no client that matches `Notice` gains one |

**A Bridge that matches `Event` exhaustively** meets a kind it did not know. Native matches with a fallback.
`OfferPreview` gained `look` and `steps`, each absent to keep what the last offer said.
**Skew.** As above.
**Answers across Macs.** An answer on an `in_slot` card goes from either Mac: `ready_in_this_build` reads the Job's thread from the holder to see the card's `in_slot` and passes it, and a thread it cannot read, with no build here holding the branch, for a Job of a repository this Mac serves that has no `scripts/preview`, sends it as `ready_answer_unread` for the holder to gate: queued while the holder sleeps, and refused there unless the card is in-slot.
**A `request` step** sends with `server:<name>` of the last `server` step above it on the card, and with no environment where none is.
**The store.** One additive migration, `preview_offered.table`: `preview_offered` and `preview_refresh_skipped`.
A second, `preview_notes.table`, adds `look` and `steps` to `preview_offered` and the `build_notes` table.

## A try runs in the Job's slot: `try_ready_to_try`, and what a step may be

Since 30 Nov 2026. `crates/fleet/src/try_running.rs`, `crates/ipc/src/preview.rs`.
**One operation, and fields on existing types**: a new route and its body, and optional fields that are skipped when empty; no event kind and no error type.
The protocol ID moves with `crates/ipc/src` and `crates/ipc/operations/`, and Pocket's copy is generated by `cargo xtask verify-wire --write`.

| Where | Side | Carries |
| --- | --- | --- |
| `try_ready_to_try` | Bridge writes | `POST /sessions/ready_to_try/try`, `TryReadyToTry { session_id, branch, tip }`, `agent_access = "No"`, answered `ReadyTryStarted { started }` as soon as the steps have begun. Served only by the Fleet that holds the Job: no Mac is forwarded to, so it is not in Bridge's `crosses` |
| `PreviewStep` | The Job writes, Bridge reads | Gains `run`, `open`, `server` and `request`, beside `act`: at most one of the five |
| `OfferPreview.feature` | The Job writes | The slugs of the features the try serves, kept with the note |
| `ThreadReadyToTry.in_slot`, `step_states` | Fleet writes, Bridge reads | `in_slot` where the card runs in the Job's slot; `step_states`, one `{state, why?}` a step in the same order, `waiting`, `running`, `done` or `failed` |

**A Bridge that leaves the fields out** draws the card as before, since each is absent where empty. **The card moves as `job_thread.tail`**: each step's start and end moves it, so no event is added.
**Skew.** A Fleet that predates the route answers 404, and a Bridge that predates the fields draws the steps by their `say` alone.
**The store.** One additive migration, `build_notes.features`: a JSON list on the note. A step's new fields ride in the `steps` column's JSON, which the store reads by hand, so it adds none.

## Fleet asks about an act a rule planned: `rule_act`, and the `lifecycle_rule` notice

Since 30 Oct 2026. `crates/fleet/src/session_host/rule_asks.rs`, `crates/fleet/src/lifecycles/acting.rs`.
**Two enum values**: no operation, route, event kind, error or type on the wire.
The protocol ID moves with `crates/ipc/src` and `classic-final:packages/protocol/src`, and there is no number to take.
Bridge's half is `rule_act` on `WaitingSource` in `classic-final:packages/protocol/src/sessions.ts` and `lifecycle_rule` in `notices.ts`, written by hand.

| Where | Side | Carries |
| --- | --- | --- |
| `WaitingSource` (`WaitingItem.source`) | Fleet writes, Bridge reads | Gains `rule_act`: id `rule_act:<row id>`, text the act in the owner's words (`Move ARM-41 to In progress`) or, once it failed past its retries, what failed, act `answer` whose `target` is the id, and exactly two options, `Do it` and `Skip`, labels only. On a failed act the first label is `Try again`. A draft act raises none: it is proposed at once and the `draft` item is the ask. Read off the kept act on every read, so a restart keeps it; gone once the Job ends |
| `answer_waiting` on it | Bridge writes | No new field. Choice 0 hands the act to Fleet to carry out, and choice 1 records it skipped. Neither sends the agent anything. Words alone are a 422 `fleet.session_waiting_empty`; a second answer finds it settled and is a 409 |
| `dismiss_waiting` on it | Bridge writes | No new field. It is Skip |
| `Notice` (`SessionRow::Message.notice`, a mute's `notice`) | Fleet writes, Bridge reads | Gains `lifecycle_rule`: a rule of the Job told its agent something, or woke it, or told it what failed. It is muted, taught and given a Fleet rule as any other notice is |

**A Job started before this holds no copy of the rules**, so it plans nothing and raises nothing; the store gained tables for the copy, the acts and what was last seen, and no table or column was changed.
**A Bridge that matches `WaitingSource` or `Notice` exhaustively** meets a value it did not know; the mirror gained both first, and equal IDs hold the two together.

**Skew.** As above.
**The event stream.** No new event: a planned or settled act publishes `session.changed` on its Job.
The open risk below is neither better nor worse.

## A note sent to a Job is kept on it: the `note` artifact

Since 29 Oct 2026. `docs/concepts/session/waiting-on-the-person.md`.
**One new value of an open field**: no operation, route, event kind, error or type on the wire.
`Attachment.detail` is already a map of strings, so the form needs no new type; the protocol ID moves with `crates/ipc/src`, where the note file's reading and rewriting live, and there is no number to take.
Bridge's half is `classic-final:apps/desktop/src/shared/note-artifacts.ts`, which reads the detail into `NoteArtifact`.

| Where | Side | Carries |
| --- | --- | --- |
| `Attachment` of kind `artifact`, `detail.form` `note`, target `note:<id>` | Fleet writes, Bridge reads | `note`, `title`, `text`, `tag`, `status` (`open`, `done`, `returned`) and `sent`; `component`, `screen`, `address`, `file` and `picture` where known, the last two absolute paths |

**The event stream.** No new event: keeping a note, marking it done and a close settling it each publish `session.changed` on its Job.
Bridge's main reads a note file rewritten off that list (`NotesWatch`) and tells the dev-only annotation layer on `annotations:changed`, which is not Fleet's seam.
The open risk below is neither better nor worse: a close settling notes publishes one more `session.changed` on its Job, once.

## A sketch waits in Needs you: `sketch` on `WaitingSource`

Since 29 Oct 2026. `crates/fleet/src/session_host/sketching.rs`, `sketch_items`.
**One enum value**: no operation, route, event kind or error.
The protocol ID moves with `crates/ipc/src` and `classic-final:packages/protocol/src`, and there is no number to take.
Bridge's half is `sketch` on `WaitingSource` in `classic-final:packages/protocol/src/sessions.ts`, written by hand.

| Where | Side | Carries |
| --- | --- | --- |
| `WaitingSource` (`WaitingItem.source`) | Fleet writes, Bridge reads | Gains `sketch`: id the sketch's target `sketch:<title>`, text its title, act `message` on the Job. Derived on every read for each sketch with `detail.asked` and no `detail.settled`; never kept |
| `dismiss_waiting` on it | Bridge writes | No new field. The id is dismissed and the Job is sent `Owner dismissed "<title>"`. Drawing the title again lifts the dismissal |
| `answer_waiting` on it | Bridge writes | Refused 422 `fleet.session_waiting_empty`, and the item stands: `answer_sketch` answers it |
| `replied:<turn ended>` on a step that ends on his reply | Fleet writes, Bridge reads | No new value: a `replied` item, text `<step>: you reply`, raised at a turn end where nothing else waits, a reply that only reports included |

**A Bridge that matches `WaitingSource` exhaustively** meets a value it did not know; the mirror gained it in the same change, and equal IDs hold the two together.

## Lifecycles and rules, read: `list_lifecycles`, `list_lifecycle_rules`, `list_autonomy_defaults`, `get_job_lifecycles` and `job_lifecycles.changed`

Since 30 Oct 2026. The design is *Workspaces, lifecycles and rules*; `crates/ipc/src/lifecycles.rs`.
**Additive only, and reads only**: four operations, four routes and one event kind; no field on an existing type, and nothing saves a piece or moves an instance.
Bridge draws a Job's lanes from `get_job_lifecycles`, kept current by `job_lifecycles.changed`, and the Job's waiting line from `workflow_waiting_on`; it reads a Job once when the Job first appears and again after a `Missed`.
A Job whose read carries `acts` has its repository's `list_lifecycle_rules` read as well, since an act is drawn on the edge its rule is.
The other three reads are drawn by nothing yet.
**The two Workspace reads are gone.** A Workspace is a project now, and `list_projects` and `list_holding_projects` answer what they did: `docs/practices/protocol/projects.md`.
The protocol ID moves with `crates/ipc/src`, the operation files, the route table and `classic-final:packages/protocol/src`, and there is no number to take.
Bridge's half is `classic-final:packages/protocol/src/lifecycles.ts`, written by hand, field for field, and `classic-final:apps/desktop/src/shared/api/lifecycles.ts` with its main-process host.

| Where | Side | Carries |
| --- | --- | --- |
| `list_lifecycles` (`GET /lifecycles?manifest_id=`, Bridge only) | Bridge reads | `RepositoryLifecycles` `{ manifest_id, lifecycles[], left_out[] }`; an `AppliedLifecycle` is `{ lifecycle, kept }`, a `LifecycleDefinition` `{ id, name, scope, states[], transitions[], ends[] }` |
| `list_lifecycle_rules` (`GET /lifecycles/rules?manifest_id=`, Bridge only) | Bridge reads | `RepositoryLifecycleRules` `{ manifest_id, rules[], left_out[] }`; an `AppliedRule` is `{ rule, kept }`, a `LifecycleRule` `{ id, name, scope, when, conditions[], does[], autonomy?, on_failure }` |
| `list_autonomy_defaults` (`GET /autonomy?manifest_id=`, Bridge only) | Bridge reads | `RepositoryAutonomy` `{ manifest_id, armada[], layers[], left_out[] }`; an `ActKindDefault` is `{ kind, autonomy }`, `armada` holds one for every kind of act, and an `AutonomyLayer` is `{ id, scope, kept, defaults[] }` with only the kinds the file set. 422 `fleet.unacceptable_proposal` for a repository Fleet does not serve |
| `get_job_lifecycles` (`GET /sessions/lifecycles?session_id=`, `agent_access = "Yes"`) | Bridge or an agent reads | `JobLifecycles` `{ session_id, lifecycles[], instances[], moves[], acts? }`; a `RuleActReading` in `acts` is `{ rule, text, course, standing, said?, at, settled_at?, on?, entered? }`. 422 `fleet.job_lifecycles_unplaced`; 404 `fleet.no_such_session` |
| `job_lifecycles.changed` (event, Bridge only) | Fleet publishes | `JobLifecycles`, whole, after an instance was taken on or moved |
| `SessionRecord.workflow_waiting_on` | Fleet writes where the Job's step is served | A list of sentences, `Waiting on PR #812: Approved`, one for each lifecycle end the Job's current step lists that has not come, in the order the step lists them. Left out when empty: the step waits on no lifecycle, or an end has come |
| `StepReading.ends_any` (`get_workflow_steps`) | Fleet writes | A delivering step gated by a lifecycle now reads `every pr is approved, then it is merged`; `ends_when` still says only `it is merged` |

**`list_autonomy_defaults` serves the layers and not a resolved table.** Each layer is one file `save_lifecycle_piece` writes with `piece.kind = "autonomy"`; Fleet reads them as it reads the rules, so a layer scoped to a project is read from every member repository's `.armada/autonomy/`, and a layer scoped to another repository does not.
`layers` are widest first, in the order they are laid: `kept.rank.reach` (`everywhere`, `workspace`, a project, `repository`), then the repository's committed copy before Kit's, then by id, and a later layer's kind wins; a layer with `kept.overridden_by` is not laid.
A rule's own `autonomy` is over all of them.
`armada` is `ActKind::default_autonomy` for every kind, in the order of the kinds, so a kind no layer set shows Armada's.

**`HeldInstance.ended_at` is left out unless ending the Job ended the instance**, so a Fleet older than the field answers as it did and Bridge reads every instance as live.
Ending a Job keeps each instance no end state had taken as ended, standing where it was, and raises `job_lifecycles.changed`; a Job that holds nothing raises nothing.
`finish_up` is refused 409 `fleet.lifecycles_in_flight` while the Job holds one in a state its lifecycle does not end on (an unread or unmapped instance holds nothing), and `lifecycles_clear` is the notice that tells the agent that was refused once the last is over (`crates/ipc/operations/finish_up.toml`).
`all_done` is taken, and each one in flight is a row of the done card (`protocol/a-done-claim-put-to-him.md`).

**`acts` are the acts the Job's rules planned, oldest first, and are left out when there are none**, so a Fleet older than the field answers as it did and Bridge draws no act.
`course` is `acts` or `asks`; `standing` is `planned`, `asked`, `stuck`, `done`, `skipped`, `told` or `not_carried`; `text` is the one line the owner reads, as it was kept, and `said` is what failed or why nothing here carries it.
`on` is the instance an act is done to and `entered` the one whose entering a state set it off; both are left out for an act done to none.
**Nothing links an act to the card it asked in the thread**, so a rule that asked has no card to open from the lanes yet.
**`job_lifecycles.changed` carries the acts a rule planned on a move**, since the move is kept and heard before it is raised, and not the ones it settled afterwards: a Bridge reads those at its next read.

**The reach word `workspace` names a project**, and it stays so that it is never read as the Manifest's monorepo `workspaces`, `WorkspaceCommands` or `ScannedWorkspace`; `rank.home` is true for a piece read from another member of the project it is scoped to, and not for the repository's own.
For the same reason a rule is `LifecycleRule`, and `FleetRule` stays the notice rule `fleet.toml` carries.
**DTOs, not `core_model` types.** `fleet::lifecycles::wire` converts field by field, and a closed set it matches on is matched exhaustively, so a new state source, act or scope fails to compile there rather than reaching Bridge unnamed.
Closed sets cross as strings and are listed in the mirror's comments, as `protocol.ts` says.
**`kept` says where a piece came from and what became of it.** `rank` is `{ reach, source, home? }`; `path` is absent for what Armada carries; `overridden_by` is the rank of the one that runs instead; `hides` is the place a Kit file replaced because it says something else.
The one that runs for each id comes first.
**`left_out` is a file Fleet could not read and the sentence a person reads for it.** A file that will not read names no scope, so a file set aside in any member of a project that holds the repository is in its `left_out`, whichever member it is in.
A project's own file that will not read is `Projects.left_out`, in `docs/practices/protocol/projects.md`.
Everything is read when asked and never cached.
**A rule's `autonomy` is the rule's own word and absent when it has none**; each act in `does` carries the autonomy it will run under on `list_lifecycle_rules`, resolved from the rule's own word, else the repository's laid layers (`list_autonomy_defaults`), else the default for its kind.
A rule saved or kept from a Job's copy carries no resolved act.
**A Job's read follows the repository's current pieces.** Its definitions are `lifecycles_that_apply`, the same ones that read its instances.
When a Job's copy is frozen on start, that function changes and this follows.
**The Job is the one the connection places** where Fleet hosts it, else `session_id`, as a watch's is.
A Job that holds nothing, which is every Job that began before lifecycles existed, answers three empty lists.
A `label` is what a person reads for an instance: the ticket's key, `PR #812`, the Job's title or its id when it has none.
**The waiting line rides the Job's row and has no event of its own.** `workflow_waiting_on` is derived each time the row is drawn, as `workflow_step` is, and the row is drawn again when an instance moves under a step that waits on a lifecycle.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
**The event stream.** `job_lifecycles.changed` is a new kind.
It is raised when a Job takes an instance on and when a read finds one somewhere else, and not for a repeat read or a Job that holds nothing.
It carries the Job's definitions each time, a few KB at a handful per Job, so a Bridge that missed one needs only the next, or `get_job_lifecycles` on the resync that follows a `Missed`.
**It makes the unbounded WebSocket sink a little worse and does nothing about it.** The load is small and rare next to a Drone's rows, and the bounded broadcast with drop-oldest is still the fix.

## A Job's own copy: `get_job_copy`, `change_session_steps`, `change_job_copy`, `keep_job_workflow`, `keep_job_piece` and `propose_workflow_change`

Since 30 Oct 2026. The design is *Workspaces, lifecycles and rules*, *Changing one Job*; `crates/ipc/src/job_copy.rs`, `crates/fleet/src/session_host/job_copying.rs`.
**Additive**: seven operations, seven routes and one event kind, `set_session_workflow` and `skip_session_step` opened to the agent, and four fields on existing types.
The agent changes its own Job's copy of its workflow, lifecycles and rules with a tool, the owner does the same from the Job's lanes, and both go through the same operations.
**A change applies to that Job at once and to no other**: the files in the repository and in Kit, and every other Job's copy, stay as they are.
Only Keep for every Job proposes it for the others, and that waits on the owner's Approve.
Bridge's half is `classic-final:packages/protocol/src/job-copy.ts`, written by hand, and `classic-final:apps/desktop/src/shared/api/lifecycles.ts` with its main-process host.

| Where | Side | Carries |
| --- | --- | --- |
| `get_job_copy` (`GET /sessions/copy?session_id=`, `agent_access = "Yes"`) | Bridge or an agent reads | `JobCopy` `{ session_id, workflow?, own?, steps[], lifecycles[], rules[], changes[] }`; a `JobCopyStep` is `{ id, label, about?, instructions?, ends_on[], skipped? }`, a `JobCopyChange` `{ lane, item, text, by, at, dropped? }` |
| `change_session_steps` (`POST /sessions/workflow/steps`, `Yes`) | Bridge or an agent sends | `ChangeSessionSteps` `{ session_id, change }`, a `StepChange` tagged by `kind`: `add`, `move`, `reword` or `drop`. Answers the `JobCopy` |
| `change_job_copy` (`POST /sessions/copy`, `Yes`) | Bridge or an agent sends | `ChangeJobCopy` `{ session_id, kind, id, text? }`, `kind` `lifecycle` or `rule`; a blank `id` with a `text` takes the id the file declares, and no `text` drops the piece. Answers the `JobCopy` |
| `keep_job_workflow` (`POST /sessions/copy/keep`, Bridge only) | Bridge sends | `KeepJobWorkflow` `{ session_id, source? }`. Answers the `WorkflowChange` kept, `origin` `{ kind: "job" }`, `state` `ready` |
| `keep_job_piece` (`POST /sessions/copy/keep_piece`, Bridge only) | Bridge sends | `KeepJobPiece` `{ session_id, kind, id }`, `kind` `rule` or `lifecycle`. Answers a `JobPieceProposed` `{ change, kind, id, scope, replaces }` |
| `list_keep_drafts` (`GET /lifecycles/keep_drafts?manifest_id=`, Bridge only) | Bridge reads | `KeepDrafts` `{ manifest_id, drafts[] }`; a `KeepDraft` is `{ kind, id, text }`, `kind` `rule` or `lifecycle`, `text` the piece's file as Approve would save it. The open `keep_job_piece` proposals of that repository, one per piece with the newest text standing, oldest first. 422 `fleet.unacceptable_proposal` for a repository Fleet does not serve |
| `keep_drafts.changed` (event, Bridge only) | Fleet publishes | `KeepDraftsChanged` `{ manifest_id }` and no draft. Raised once a proposal is kept, once his Approve saves it and once his Dismiss drops it; a refused Approve raises nothing |
| `propose_workflow_change` (`POST /workflows/changes/propose?manifest_id=`, `Yes`) | An agent sends | `ProposeWorkflowChange` `{ workflow_id, source, definition }`. Answers the `WorkflowChange` kept |
| `set_session_workflow`, `skip_session_step` | `Yes` now | An agent calls them on its own Job; the answer is a receipt (`workflow`, `workflow_step`, `skipped_steps`) |
| `JobLifecycles.rules`, `JobLifecycles.changes` | Fleet writes | The rules the Job's copy holds, which are the ones that run for it, and what was changed in the copy, for the lanes to mark. Both are left out when empty |
| `SessionRecord.workflow_copy` | Fleet writes | The Job's own `WorkflowSummary` once it changed a step. The rail and the lanes read it in place of the repository's |
| `TimelineKind` `session.copy` | Fleet writes | `says` names the change (`step added: Dispatch after Approve plan`, `rule dropped: deploy_watch`), `detail` is `by the Job` or `by you` |
| `ChangeOrigin` `{ kind: "job" }` | Fleet writes | A drafted change a Job proposed, with no model behind it |

**The Job is the one the connection places**, as a watch's is, and the person's request names it.
A call through the agent door that places no Job is refused 422 `fleet.job_copy_unplaced`; every other caller is the owner and `session_id` names the Job.
**A workflow is copied at the first change to its steps**, as the file the Job followed read then, so the Job keeps that text while the repository's changes; until then it follows the repository's.
A lifecycle or a rule is changed in the copy the Job froze on start (`job_copies`); 422 `fleet.job_holds_no_copy` for a Job started before copies were kept.
A step is edited as text and the result is read by the loader again, so an edit that does not fit is refused with the loader's own sentence (422 `fleet.job_workflow_unfit`, `fleet.job_copy_step_refused`, `fleet.job_copy_piece_refused`) and the Job keeps what it had.
The rail keeps a step's state by step id, so an edit needs nothing rewritten: a skip stays on its step when one is added before it, and a step taken out is forgotten when the rail is next read.
Switching the workflow gives up the copy and the marks with it.

**A mark is kept with who made it**, `job` or `you`, on `job_copy_marks`: a step is marked as `workflow` with its id, a rule as `rule` with its id, and a lifecycle by its own id with no item.
A step or a rule that was dropped has no node to draw, so its mark is listed under the lanes and drawn on nothing.
`job_lifecycles.changed` is raised after each change, and `session.changed` carries `workflow_copy`, so a Bridge re-reads nothing of its own.

**Keep for every Job is the workflow half.** `keep_job_workflow` and `propose_workflow_change` keep a `workflow_changes` row `ready` at once, with a `draft` row on the Job, and the owner's Approve saves it as any drafted change.
`send_back_workflow_change` refuses it (422 `fleet.workflow_change_not_sendable`), since no model drafted it.
**A rule or a lifecycle is kept one piece at a time**, from its own row under the lanes: `keep_job_piece` proposes the piece the copy holds as a file in Kit within the Job's repository, the repository's own level.
`save_lifecycle_piece` writes at once and has no held form, so the proposal waits in the `workflow_changes` row a workflow's does: `piece` is `rule` or `lifecycle`, `source` is `kit`, `workflow_id` is the piece's id, and `before` and `after` are Kit's file now and the piece as a save would write it.
A `draft` row on the Job carries it, named `Rule <id>` or `Lifecycle <id>`, and the owner's Approve on that draft is the save, through `save_lifecycle_piece`'s own: it replaces Kit's file only where the row began from it (409 `fleet.workflow_changed_since` where Kit's changed since), and his Dismiss drops the row.
**It is approved from the Job's draft and not from the Workflows page**: `list_workflow_changes` never lists a piece, and `approve_workflow_change` and `dismiss_workflow_change` answer 404 for one.
The Workflows page marks the pieces that wait, with the clock, and draws one the repository does not hold from the draft's text, so it reads `list_keep_drafts` for its repository and reads it again on `keep_drafts.changed`.
The event names the repository and carries no draft: it is raised from the three places that move a proposal, never from an agent's tool call, a few bytes at the owner's pace, so it adds nothing to the unbounded sink of the event stream, and a Bridge that missed one reads the list on the resync after a `Missed`.
A lifecycle drawn only from a draft has no file, so the page offers no Name and no Delete for it.
A piece the Job dropped is marked `dropped` on its `JobCopyChange` and is refused (422 `fleet.job_copy_piece_refused`), as is one as the Job froze it and one Kit already holds.
Fleet writes nothing to a tracker or a forge for any of this.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.

## Lifecycles and rules, saved: `save_lifecycle_piece`, `delete_lifecycle_piece`, and `commit_to_repository` for pieces

Since 30 Oct 2026. The design is *Workspaces, lifecycles and rules*; `crates/ipc/src/piece_saving.rs`.
**Additive only** when it was written: two operations and two routes, and a field and four variants on types that exist, all optional or new.
Since 10 Nov 2026 the `workspace` variant is gone from `PieceToCommit`, from `piece` and from `LifecyclePieceKind`, with nothing to take: the protocol ID moves with the files.
The protocol ID moves with `crates/ipc/src`, the operation files, the route table and `classic-final:packages/protocol/src`, and there is no number to take.
Bridge's half is the mirror in `classic-final:packages/protocol/src`, written by hand, field for field.

| Where | Side | Carries |
| --- | --- | --- |
| `save_lifecycle_piece` (`POST /lifecycles/pieces/save`, Bridge only) | Bridge sends, Fleet answers 200 | `SaveLifecyclePiece` `{ piece, overwrite? }`, `piece` tagged by `kind`: `lifecycle` `{ lifecycle }` (a `LifecycleDefinition`), `rule` `{ rule }` (a `LifecycleRule`) or `autonomy` `{ autonomy: { id, scope?, defaults } }`. Answers `LifecyclePieceSaved` `{ kind, id, scope, file, replaced }`. 422 `fleet.piece_unfit`, `fleet.piece_exists`; 500 `fleet.piece_unwritable` |
| `delete_lifecycle_piece` (`POST /lifecycles/pieces/delete`, Bridge only) | Bridge sends, Fleet answers 200 | `DeleteLifecyclePiece` `{ kind, id, scope? }`; answers `LifecyclePieceDeleted` `{ kind, id, scope, file }`. 422 `fleet.piece_not_kept`; 500 `fleet.piece_unwritable` |
| `PieceToCommit` (`commit_to_repository`) | Bridge sends | Gains `lifecycle` `{ id, scope? }`, `lifecycle_rule` `{ id, scope? }` and `autonomy` `{ id, scope? }`; `scope` is a `PieceScope`, everywhere where absent. Since 10 Nov 2026 `workspace` `{ id }` is gone from it and `workspace` from `save_lifecycle_piece`'s `piece`, since a project is never committed or saved as a piece: `docs/practices/protocol/projects.md` |
| `CommitToRepository.remove` | Bridge sends | Optional, false where absent: delete the piece from the repository instead of copying it in |
| `fleet.commit_refused` | Fleet answers | Now also for a piece committed to a repository its scope does not belong to, `remove` of a kind that cannot be removed, and `remove` of a piece main does not hold |
| `fleet.share_refused` | Fleet answers | Now also for these three kinds, which Share does not carry yet |

**The DTOs a read answered are the input.** Bridge sends what it was sent, changed; Fleet writes the file syntax, so no client holds a second copy of the format.
`fleet::piece_saving::text` makes the text from structs shaped like the file, and `config::piece_text` is the only place YAML is produced.
**The piece's own parser reads that text before anything is written** (`lifecycle`, `rule` or `autonomy` in `config`).
A piece it refuses is a 422 `fleet.piece_unfit` carrying the parser's own sentence with every fault and its key, and nothing is created: not the folder, not a staged file.
A test round-trips the parsers' own fixtures through the DTO, the writer and the parser, so the writer cannot drift from the format.
**A piece is its kind, id and scope, and not its id.** `ticket` everywhere and `ticket` within a repository are two files that rank against each other.
The file that holds one is found by the id and scope it declares, whatever it is called (`.json`, `.yml` or `.yaml`), as `save_workflow` finds a definition.
Without `overwrite` a save of a held piece is a 422 `fleet.piece_exists` naming the file; with it the file that declared the piece is replaced in place and any second file declaring it is removed.
A new file is `<id>.yml`, or `<id>.<scope>.yml` within a scope, and never takes the name of a file that declares something else: the name gains `-2`, `-3` and on.
Kit's folder is made where absent, and nothing outside it is touched.
**Reads need nothing re-read or published**: the three repository reads read the files each time.

**Commit takes the three kinds the way it takes a workflow.** Kit's file is found by the id and scope it declares and copied into `.armada/<folder>/` under its own name, in place of the file on main that declares the piece, with `overwrite` only, and never over a file that declares something else.
**Where it may be committed follows its scope.** A piece scoped within a project (`workspace` on the wire) may be committed to any repository the project holds and to no other, since every member reads it from every other member's `.armada/`; a commit to one that is not a member is refused and says so.
A piece scoped within a repository's Manifest id goes to that repository, and a scope that is neither a project nor a repository Fleet serves is refused.
A project is never committed: it is kept on this Mac, in a synced folder or in the cloud.
**`remove` is built for these three kinds.** It deletes the file on main that declares the piece, in a Job of its own with a pull request, as a copy does.
Any other kind, or a piece main does not hold, is a 422 `fleet.commit_refused`.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
Were a pair to meet anyway, a Fleet without the routes answers 404, and one without `remove` refuses a commit body that carries it, since `CommitToRepository` denies unknown fields, so a removal is never read as a copy.
**No event.** Nothing is published: a save is read by the next read.

## A ticket's status taught: `teach_ticket_word`, and `status` on an `issue` row

Since 3 Nov 2026. `crates/ipc/src/piece_saving.rs` and `crates/fleet/src/piece_saving/teaching.rs`.
**Additive only**: one operation, one route and one detail key, all new.
The protocol ID moves with `crates/ipc/src`, the operation files, the route table and `classic-final:packages/protocol/src`.

| Where | Side | Carries |
| --- | --- | --- |
| `teach_ticket_word` (`POST /lifecycles/ticket/teach`, Bridge only) | Bridge sends, Fleet answers 200 | `TeachTicketWord` `{ manifest_id, word, state }`; answers `TicketWordTaught` `{ saved, jobs }`, `saved` a `LifecyclePieceSaved` and `jobs` the session ids of the live Jobs whose copy took the word. 422 `fleet.piece_unfit`; 404 for a repository Fleet does not serve; 500 `fleet.piece_unwritable` |
| `status` in an `issue` row's `detail` | Fleet writes, Bridge reads | The tracker's own word for the issue's state, as the Ticket lifecycle reads it: its `Status` field, else `Open` or `Closed`. Written beside `state` each time the issue ledger reads the tracker |
| `bridge:teach-ticket-word` (`teachTicketWord`) | Renderer asks main | The body above, checked for its shape in main before Fleet is asked |

**The Ticket that runs for the repository is the start**, so the words its tracker declares and those a person listed carry over.
`word` is taken off every state that lists it, matched exactly, and added to `state`'s.
It is written through `save_lifecycle_piece`'s own save, with overwrite, at one scope.
That scope is the running Ticket's own where it is scoped to the repository or to a project, since a Kit file there outranks a committed one at the same reach.
Otherwise it is the project that holds the repository, the lowest id where several do, and else the repository itself.
A repository's committed `.armada/` is never written.
**Every live Job the scope reaches has the same move made on its own copy's Ticket**, so what it changed in its copy stays.
This is the one place a Job's frozen copy changes after it starts, by the owner's choice: a ticket in front of him moves the moment he says what its status means.
Each ticket those Jobs hold whose last tracker word is `word` is read again against the Ticket it read before, so the move is recorded and `job_lifecycles.changed` goes out without waiting for the tracker's next read.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
**The event stream gains no event**, but one teaching publishes a burst: `job_lifecycles.changed` for each ticket that moved and the row and lanes of each Job whose copy took the word.
The burst is bounded by the live Jobs in the scope and adds nothing the unbounded WebSocket sink does not already carry; it does not make that sink safer.

## A document asks for his approval: `answer_document`, `document` on `WaitingSource`, and `asked`, `revision`, `kept_at` and `settled` on a document

Since 30 Oct 2026. `crates/ipc/operations/answer_document.toml`, `crates/fleet/src/session_host/document_answers.rs`.
**One operation, one enum value and keys of a document's `detail`**: a new route, its body and one enum; no event kind and no field on an existing type.
The protocol ID moves with `crates/ipc/src`, the operation file and the route table, and with `classic-final:packages/protocol/src` for Bridge's half.
Bridge's half is `AnswerDocument` and `DocumentHow` in `classic-final:packages/protocol/src/sessions.ts`, written by hand, and `document` on its `WaitingSource`.

| Where | Side | Carries |
| --- | --- | --- |
| `answer_document` (`POST /sessions/document/answer`, `agent_access = "No"`) | Bridge writes | `AnswerDocument` `{ session_id, document, revision, how, words? }`: `document` the item id `document:<path>`, `revision` the `detail.revision` he read, `how` `approved` or `sent_back`; answers the `SessionRecord`. 409 `fleet.document_revised` for a revision that is not the newest; 422 `fleet.document_not_open`, `fleet.document_answer_empty` and `fleet.document_answer_unnamed`, with nothing written or sent |
| `detail.asked`, `detail.revision`, `detail.kept_at` on an artifact of form `document` | Fleet writes, Bridge reads | `asked` `"true"`, `revision` the newest revision's number as text, `"1"` and on, and `kept_at` when it was kept, as `settled_at` is written; all three on every newly kept revision only. Bridge places the card by `kept_at`, since `changed_at` moves on an answer. A document kept before this has none and asks nothing |
| `detail.settled`, `detail.settled_at`, `detail.words` | Fleet writes, Bridge reads | How he answered, `approved` or `sent_back`, when, and his words. Gone when a new revision is kept, since the store replaces a row's detail whole |
| `WaitingSource` (`WaitingItem.source`) | Fleet writes, Bridge reads | Gains `document`: id `document:<path>`, text the page's title, act `message` on the Job. Derived on every read for each document with `detail.asked` and no `detail.settled`; never kept |
| `dismiss_waiting` on it | Bridge writes | No new field. The Job is sent `Owner dismissed "<title>"`, and a new revision lifts the dismissal |
| `answer_waiting` on it | Bridge writes | Refused 422 `fleet.session_waiting_empty`, and the item stands: `answer_document` answers it |
| `ends_on` | A workflow's file | Gains `document_approved`: he approved the newest revision of a page the Job wrote, read off the kept artifact and never off the thread |

**The Job is told as his message**, as a sketch's answer is: `Approved document: <title>, revision <n>` and `Go on from it as written.`, his words on the line after, or `Sent back document: <title>, revision <n>`, his note, and `Revise the page at <path> and write it again.`
The revision is settled only once the message is sent.

**Skew.** As for `answer_sketch`: the IDs differ and the lifeboat serves.
**The event stream.** No new event: an answer publishes `session.changed`.

## A slot's commits of its own: `ahead` on `WorktreeSlot`

Since 30 Oct 2026. `crates/ipc/src/holding.rs`, `crates/adapters/src/leasing/reading.rs`.
**One optional field on an existing type**: no route, no event kind and no enum value.
Bridge's half is `ahead` on `WorktreeSlot` in `classic-final:packages/protocol/src/holding.ts`, written by hand and read by nothing yet.

| Where | Side | Carries |
| --- | --- | --- |
| `WorktreeSlot.ahead` (`list_worktrees`, `GET /worktrees`) | Fleet writes, Bridge reads | Commits on the slot's checkout the base does not have, counted in the same walk as `behind`. Absent where `behind` is |

**Why Fleet carries it.** A Job is told to merge the base only when its slot has commits of its own, since a branch level with an old base has nothing stale to push (`crates/fleet/src/behind_bay.rs`).
**Skew.** An older Fleet sends no `ahead`, and Bridge draws nothing from it.

## A Job's summary: `so_far` on `SessionRecord`

Since 2 Nov 2026. `crates/ipc/src/sessions.rs`, `crates/fleet/src/session_host/account.rs`, `crates/store/migrations/20261102T1200Z-session_so_far.table.sql`.
**One optional field on an existing type**: no route, no event kind and no enum value.
The protocol ID moves with `crates/ipc/src`, and Bridge's half is `so_far` on `SessionRecord` in `classic-final:packages/protocol/src/sessions.ts`, written by hand.

| Where | Side | Carries |
| --- | --- | --- |
| `SessionRecord.so_far` (`list_sessions`, `session.changed`) | Fleet writes, Bridge reads | One or two plain sentences on what the Job has done so far, at most 280 characters. Absent until one is written, for a Job that has ended and for a Job run in a terminal |

**Why a field on the record.** The summary is the Job's and not one message's, so it does not live on `activity`, which a message from him clears.
**When it goes out.** Fleet publishes `session.changed` when the summary changes, after a turn ends and after a question or permission is put to him.
**Skew.** An older Fleet sends no `so_far`, and Bridge draws nothing from it.

## The debug report: `get_debug_report`

Since 2 Nov 2026. The protocol ID moves with `crates/ipc/src`, the operation file and the route table, and there is no number to take.
Bridge's half is `DebugReport` in `classic-final:packages/protocol/src/debug-report.ts`, written by hand.

| Where | Side | Carries |
| --- | --- | --- |
| `get_debug_report` (`GET /debug_report?root=`, `agent_access = "Yes"`) | Bridge writes, Fleet reads | Optional `root`, a repository root: with it the report has a `This repository` block, without it none. Answers `DebugReport` `{ text }` |

**One string, laid out as the Doctor and error payloads are**: no fences, rows indented two spaces, labels padded to the longest plus three.
`Install`, `Mod`, `This repository <name>`, a `Job <title>` block for each live Job, `GitHub calls`, `Recent trouble`, and a last line `fleet protocol <id>  taken <time>`.
**`GitHub calls` is what spent the limit every caller on this login shares** (`adapters::forge_tally`), held in memory for two hours and lost when Fleet restarts.
Fleet's own calls to GitHub's API are counted by the source line that asked, REST or GraphQL, and answered, rate-limited or failed: the last hour, its peak minute, the top callers, and the first and latest rate-limit refusals with no words of GitHub's.
The Jobs' own `gh` is the turns of the last hour whose first call was a `gh` command, which is what a turn's record keeps, so a turn of several counts once.
Fleet's log has one line for each minute that made a call, and one for the first rate-limit refusal with GitHub's words.
**Names, versions and states only.** No message, prompt or file content, no log sentence, and the home folder is `~`. Nothing is uploaded: a person copies the text.
**The builder is `ipc::debug_report::render`**, one pure function over gathered facts, so Fleet and the CLI lay out the same text.
A Job's `tools` and `skills` are the names its opening line gave, with another server's tools and another plugin's skills already dropped (*A Job that came up without its tools*).
**`Recent trouble` reads Fleet's log file**, the newest of where launchd's plist says it writes, `~/Library/Logs/Armada/<label>.log` and `scripts/dev`'s file in the temp folder, from its last 200 lines and no further back than a day.
A line is kept for its time, level and target, and its `fields.code` where that is a lowercase name.
Its `msg` and every other field are free text and are never read, and a line that is not JSON has no level and is left out.
A newest file last written more than a day ago is named as such and its lines are not printed.
**`armada report`** prints the same text on standard output and exits 0. Where Fleet does not answer it prints `Install`, the line `Fleet   did not answer`, `Recent trouble` and `taken <time>`, with no fleet protocol.
**Bridge adds its own protocol** by putting `bridge protocol <id>  ` ahead of the last line of either text, since only Bridge knows it.
It reads Fleet's text over the connection and, where that fails or Fleet is not connected, has main run `armada report` (`classic-final:apps/desktop/src/main/debug-report.ts`).

## The Revert press: `revert_fleet_build`, and four fields on `FleetBuildReport`

Since 5 Nov 2026. The protocol ID moves with `crates/ipc/src`, the operation file and the route table, and there is no number to take.
Bridge's half is `running`, `previous`, `carried` and `reverting` on `FleetBuildReport`, and `FleetBuildReverting`, in `classic-final:packages/protocol/src/building.ts`, written by hand.

| Where | Side | Carries |
| --- | --- | --- |
| `revert_fleet_build` (`POST /fleet/build/revert`, `agent_access = "Bridge only"`) | Bridge writes, Fleet reads | No body. Answers 202 `FleetBuildReverting` `{ commit }`, the commit reverted to. 409 `fleet.build_not_revertible` (no previous build, or launchd's Fleet not on `builds/current`), `fleet.build_restarting`, `fleet.build_reverting`; 500 `fleet.build_revert_not_started` |
| `FleetBuildReport.running` | Fleet writes, Bridge reads | `{ built_at, commit }` of the build `builds/current` names, the commit whole. Left out where none is kept |
| `FleetBuildReport.previous` | Fleet writes, Bridge reads | `{ built_at, commit, bridge_reopens?, takes_out?, brings_back? }` of the build `builds/previous` names. `bridge_reopens` is left out when false; the lists when empty. Each Job is named by the title of the live Job holding its branch, or by the branch. Left out where no previous build is kept or launchd's Fleet is not on `builds/current` |
| `FleetBuildReport.carried` | Fleet writes, Bridge reads | The titles of the hosted Jobs with a turn under way, sorted. Left out when none |
| `FleetBuildReport.reverting` | Fleet writes, Bridge reads | `bool`, left out when false. `Armada/revert.status` reads `running` and is under two minutes old |
| `FleetBuildReport.failed` | Fleet writes, Bridge reads | Gains a second source: the line `armada build revert` left in `revert.status` after `failed`, shown where the restart has no failure of its own |

**Fleet writes `revert.status` as `running`, then starts `builds/previous/armada build revert` detached and unmarked**, as `change_fleet_build` starts its wrapper.
The command removes the file on success, and on failure writes `failed`, the build `current` names, and one line, which is history once `current` names another.
**Bridge marks the report `reverting` at once and reads every two seconds** until the report says neither `reverting` nor `restarting`, as it does for a restart.
**A Bridge that predates these fields** reads a report without them as one with no kept builds, which draws no Revert.
**`previous` is left out where the build before is marked `unhealthy`**, one `armada build settle` swapped back from, so no Revert is drawn onto it and `revert_fleet_build` refuses it as `fleet.build_not_revertible`.

## The snapshot: `pick_fleet_build_job`, `swap_fleet_build`, `keep_fleet_build`, and four fields on `FleetBuildReport`

Since 6 Nov 2026. The protocol ID moves with `crates/ipc/src`, the three operation files, the route table and `classic-final:packages/protocol/src`, and there is no number to take.
Bridge's half is `picked`, `snapshot`, `trying` and `swapping` on `FleetBuildReport`, `PickedJob`, `KeptSnapshot`, `SnapshotState`, `PickFleetBuildJob`, `FleetBuildSnapshotting`, `FleetBuildSwapping` and `FleetBuildKept`, in `classic-final:packages/protocol/src/building.ts`, written by hand.

| Where | Side | Carries |
| --- | --- | --- |
| `pick_fleet_build_job` (`POST /fleet/build/pick`, `agent_access = "Bridge only"`) | Bridge writes, Fleet reads | Body `PickFleetBuildJob` `{ branch, picked }`, both required. Answers 202 `FleetBuildSnapshotting` `{ picked }`, the branches picked now. 409 `fleet.build_not_offered` (no served repository holds `scripts/restart-build`), `fleet.build_restarting`, `fleet.build_snapshotting`; 500 `fleet.build_not_started` |
| `swap_fleet_build` (`POST /fleet/build/swap`, `agent_access = "Bridge only"`) | Bridge writes, Fleet reads | No body. Answers 202 `FleetBuildSwapping` `{ commit }`, the commit of the snapshot swapped onto. 409 `fleet.build_not_swappable` (no snapshot, it is the build running, it was swapped back from, or launchd's Fleet not on `builds/current`), `fleet.build_restarting`, `fleet.build_reverting`, `fleet.build_swapping`; 500 `fleet.build_swap_not_started` |
| `keep_fleet_build` (`POST /fleet/build/keep`, `agent_access = "Bridge only"`) | Bridge writes, Fleet reads | No body. Answers 200 `FleetBuildKept` `{ told }`, the titles of the Jobs told to land. `[]` where nothing was being tried. 500 `fleet.build_not_kept` where Keep could not be written |
| `FleetBuildReport.picked` | Fleet writes, Bridge reads | `[{ branch, title? }]`, the branches in `Armada/preview-picked`, or the running build's own Jobs until the person picks. `title` is the title of the live Job holding the branch, left out where none does. Left out when empty |
| `FleetBuildReport.snapshot` | Fleet writes, Bridge reads | `{ state, stage?, built_at?, commit?, jobs?, bridge_reopens?, failed? }`. `state` is `building`, `ready` or `failed`. Left out where none of them holds |
| `FleetBuildReport.trying` | Fleet writes, Bridge reads | The titles of the running build's Jobs that Keep has not been pressed on, or the branch where no Job holds it. Left out when none |
| `FleetBuildReport.swapping` | Fleet writes, Bridge reads | `bool`, left out when false. `Armada/swap.status` reads `running` and is under two minutes old |
| `FleetBuildReport.failed` | Fleet writes, Bridge reads | Gains a third source: the line `armada build swap` left in `swap.status` after `failed`, shown where neither the restart nor the revert has a failure of its own |

`snapshot.state` is decided in this order:

| State | When | Fields |
| --- | --- | --- |
| `building` | `snapshot.status` reads `running` and is under 20 minutes old | `stage`, the status file's third line, where it has one |
| `failed` | `snapshot.status` reads `failed`, the build, the commit, then a message | `failed`, the message |
| `ready` | `Armada/snapshot` names a kept build that is not the one running, not marked unhealthy, with launchd's Fleet on `builds/current` | `built_at`, `commit`, `jobs` (titles, or branches where no Job holds one) and `bridge_reopens` |

**`pick_fleet_build_job` writes the branch into, or out of, `preview-picked`, writes `snapshot.status` as `running`, removes `snapshot`, then starts `scripts/restart-build snapshot` detached and unmarked**, as `change_fleet_build` starts its wrapper.
The snapshot is built and kept and nothing that runs is touched.
It is offered on `main` as well as the preview, so the tree the running build came from is not asked.
A start that failed removes the status and answers 500.

**`swap_fleet_build` writes `swap.status` as `running`, then starts `builds/current/armada build swap` detached and unmarked.**
The build running now runs it, since it settles the swap and swaps back from a Fleet that does not answer.
The command ends `swap.status` itself.

**`keep_fleet_build` marks the running build in `kept-tried`, so `trying` empties, then tells each live hosted Job holding a branch that was being tried to land it.**
The text is `The person kept <branch> in the app they use. Land it: finish its pull request and let it merge.`
A branch no live Job holds is skipped, and so is a Job that could not be told.

**A Bridge that predates these fields** reads a report without them as one with no snapshot, which draws no Swap and no Keep.

## Open questions

Naming these rather than deciding them, per this document's brief:

- **[broadcast-capacity]** The bounded broadcast channel's capacity, and whether it's one number
  for all event types or tuned per event type.
- **[lifeboat-router]** Whether the lifeboat's four routes live inside the
  same `axum` `Router` as the main protocol or a separate one. Either can satisfy "no shared
  dependency with the versioned protocol"; which one hasn't been decided.

## Organize the Logbook, and an entry's topic: `organize_logbook`, `apply_organize_logbook`, `topic` on `LogbookEntry`

Since 30 Oct 2026. `crates/ipc/operations/organize_logbook.toml`, `crates/ipc/operations/apply_organize_logbook.toml`, `crates/fleet-logbook/src/organizing.rs`, `crates/fleet-logbook/src/sorting.rs`.
**Additive only**: two operations and routes, one optional field and new types. `tidy_logbook` stays.
The protocol ID moves with `crates/ipc/src`, the operation files, the route table and `classic-final:packages/protocol/src`.
Bridge's half is written by hand in `classic-final:packages/protocol/src/logbook.ts`.

| Where | Side | Carries |
| --- | --- | --- |
| `LogbookEntry.topic` | Fleet writes | `git`, `slots`, `testing`, `tools` or `mac`; absent until the sorter places the entry, and then Other |
| `organize_logbook` (`POST /logbook/organize`, `agent_access = "No"`) | Bridge sends, Fleet answers 200 | `OrganizeLogbook` `{ action, repository? }`, `action` one of `merge`, `stale`, `bugs`; answers `OrganizingLogbook` `{ running }` at once; the look runs on a task of its own and its `OrganizedLogbook` `{ action, proposals, failed }` is `Logbook.organize.last` (`organize.running` while it goes), held until applied or dismissed. Writes nothing |
| `dismiss_organize_logbook` (`POST /logbook/organize/dismiss`, `agent_access = "No"`) | Bridge sends, Fleet answers 200 | No body; answers `{}`; drops `organize.last` |
| `OrganizeProposal` | Fleet writes | `{ id, entry_ids, text, note }`: a merge lists the kept entry first in `entry_ids` and carries the text it would read; `stale` and `bugs` name one entry, `note` saying how long or the fault |
| `apply_organize_logbook` (`POST /logbook/organize/apply`, `agent_access = "No"`) | Bridge sends, Fleet answers 200 | `ApplyOrganizeLogbook` `{ action, proposals }`; answers `AppliedOrganizeLogbook` `{ action, applied, reported }`. `bugs` writes nothing and answers the proposals as `reported` |

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.

## A plan group's gate: `gate` on `PlanGroupInput` and `SessionPlanGroup`

Since 8 Nov 2026. `crates/ipc/src/session_plan.rs`, `crates/store/migrations/20261108T2100Z-session_plan.group_gate.sql`.
**One enum and one optional field on two existing types**: no operation, route, event kind or error.
Bridge's half is `PlanGate` and `gate` in `classic-final:packages/protocol/src/session-plan.ts`, written by hand.

| Where | Side | Carries |
| --- | --- | --- |
| `PlanGroupInput.gate` (`record_plan`) | the agent writes, Fleet reads | The fact that ends the group: `plan_approved`, `walk_approved`, `sketch_approved`, `document_approved`, `you_approved`, `checks_green`, `merged` or `none`. Absent is `none`; a word not on the list is refused with the list |
| `SessionPlanGroup.gate` (`list_sessions`, `session.changed`) | Fleet writes, Bridge reads | The gate as the agent named it. Absent is `none` |

**Why it is a field and not a word read beside the body**, as `seen` is: the gate is what Fleet will record against, so it rides the wire type and a decoder refuses a word it does not know.
**Skew.** An older Fleet drops `gate` from a plan it is sent, as every Fleet before this one did, and sends none; Bridge reads that as `none`.

## A gate's close: `gate_closed` on `SessionPlanGroup`

Since 8 Nov 2026. `crates/ipc/src/session_plan.rs`, `crates/fleet/src/gate_keeping.rs`, `crates/store/migrations/20261108T2200Z-session_gates.table.sql`.
**One type and one optional field on an existing type**: no operation, route, event kind or error.
Bridge's half is `GateClose` and `gate_closed` in `classic-final:packages/protocol/src/session-plan.ts`, written by hand.

| Where | Side | Carries |
| --- | --- | --- |
| `SessionPlanGroup.gate_closed` (`list_sessions`, `session.changed`) | Fleet writes, Bridge reads | `at`, `fact` (one line), `commit` where there is one, `already_red` where any test was red at the base too, `skipped` where he skipped the group. Absent while the gate is open |

**Written once.** A close is a `session_gates` row, read with the plan; nothing works it out again on a later draw.
**The live stretch is Bridge's to draw** from these: the first group whose gate is open.
**Skew.** An older Fleet sends no `gate_closed`, and Bridge draws every gate open.

## A gate's Checks: `gate_checks` on `SessionPlanGroup`

Since 8 Nov 2026. `crates/ipc/src/session_plan.rs`, `crates/fleet/src/gate_checks.rs`, `crates/store/migrations/20261108T2300Z-session_gate_checks.table.sql`.
**One type and one optional field on an existing type**: no operation, route, event kind or error.
Bridge's half is `GateChecks` and `gate_checks` in `classic-final:packages/protocol/src/session-plan.ts`, written by hand.

| Where | Side | Carries |
| --- | --- | --- |
| `SessionPlanGroup.gate_checks` (`list_sessions`, `session.changed`) | Fleet writes, Bridge reads | `commit` (seven characters), `state` (`running` or `red`), `failed` where any test failed here and passes at the base on main, `already_red` where any failed at the base too. Only on the first group gated on `checks_green` that is open |

**Absent once the gate closes**, and absent from a group whose gate is not `checks_green`.
The latest run of a Job is one `session_gate_checks` row, replaced by the next run and removed when the gate closes, and read with the plan.
**Skew.** An older Fleet sends no `gate_checks`, and Bridge draws the gate with no run under it.

## A held `all_done`: `gate_closed`, `gate_hold`, `WaitingSource::Gate`, `SessionPlan.held`

Since 1 Dec 2026 `all_done` holds no new call, and an open gate is a row of the done card ([A done claim put to him](protocol/a-done-claim-put-to-him.md)).
Since 8 Nov 2026. `crates/ipc/src/session_plan.rs`, `crates/ipc/src/notices.rs`, `crates/fleet/src/gate_holding.rs`, `crates/store/migrations/20261109T0000Z-session_gate_holds.table.sql`.
**Two notice words, one source, one optional field and one receipt field**: no operation, route, event kind or error.
Bridge's half is `gate_closed` and `gate_hold` in `classic-final:packages/protocol/src/notices.ts`, `gate` in `WaitingSource` and `GateHeld` and `held` in `classic-final:packages/protocol/src/session-plan.ts`, written by hand.

| Where | Side | Carries |
| --- | --- | --- |
| Notice `gate_closed` (thread rows, `set_notice_mute`) | Fleet writes, Bridge reads | One line, `Gate closed on "<group title>": <fact>.`, once for each row written |
| Notice `gate_hold` | Fleet writes, Bridge reads | A red run of a gate's Checks, `Checks failed at <sha>: <tests>.` with `Already red on main: <tests>.` where any were, or `all_done could not finish: <reason>.` |
| `WaitingSource::Gate` (`list_sessions`, `session.changed`) | Fleet writes, Bridge reads | Id `gate:<group id>`, text `"<group title>" waits on <what>` an `answer` act on the Job, and the options `Approve` (choice 0) and `Skip this group` (choice 1), each with a description of what it does. Never kept, and not dismissed |
| `SessionPlan.held` (`list_sessions`, `session.changed`) | Fleet writes, Bridge reads | `group`, the first group in plan order whose gate is open, and `since`, when the agent first said it was done. Absent when no call is held or no gate is open |
| `all_done` receipt | Fleet writes, the agent reads | `held`, one line saying which group's gate the call waits on. Absent when the call was taken |

**Derived on every read.** The item is built from the plan, the hold and what runs, so it goes when the gate closes or the hold clears.
**Skew.** An older Fleet sends no `held` and no `gate` item, and Bridge draws neither.


## A rule's gate moment: `RuleWhen::GateCloses`

Since 8 Nov 2026. `crates/ipc/src/lifecycles.rs`, `crates/core-model/src/rule/when.rs`, `crates/config/src/rule/moment.rs`.
**One variant on an existing enum**: no operation, route, event kind or error.
Bridge's half is the `gate_closes` member of `RuleWhen` in `classic-final:packages/protocol/src/lifecycles.ts`, written by hand.

| Where | Side | Carries |
| --- | --- | --- |
| `RuleWhen` `{ kind: "gate_closes", gate }` (`get_job_lifecycles`, the rule pieces Teach proposes and Bridge saves) | Fleet writes, Bridge reads and writes | `gate`, one of `plan_approved`, `walk_approved`, `sketch_approved`, `document_approved`, `you_approved`, `checks_green` or `merged`. Never `none` |

**A rule file writes it as `when: { gate_closes: merged }`**, and a word outside the list is refused naming the list.
**Bridge draws a rule of this kind with no node on the lanes**, as it does a Job event.

## One walk stop per part, and a plan approval that stays: `ShowWindow.group`, `RecordPlan.ask_again`

Since 8 Nov 2026. `crates/ipc/src/sessions.rs`, `crates/ipc/src/session_plan.rs`, `crates/ipc/src/hosted_sessions.rs`, `crates/store/migrations/20261109T0100Z-session_gate_walks.table.sql`, `crates/store/migrations/20261109T0100Z-session_plan.asked_version.sql`.
**Three optional fields on existing types**: no operation, route, event kind or error code that was not there.
Bridge's half is `group` on `ShowWindow` in `classic-final:packages/protocol/src/sessions.ts`, `group` on the `window` row in `classic-final:packages/protocol/src/hosted-sessions.ts` and `ask_again` on `RecordPlan` in `classic-final:packages/protocol/src/session-plan.ts`, written by hand.

| Where | Side | Carries |
| --- | --- | --- |
| `ShowWindow.group` (`show_window`) | the agent writes, Fleet reads | The id of the plan group the walk is the part of. 422 `fleet.window_group_unknown` naming the ids the plan has, or saying the Job has no plan, with nothing written |
| `window` row `group` (`session.row`) | Fleet writes, Bridge reads | The same id, kept when the walk ends. Absent on a walk shown for no group |
| `RecordPlan.ask_again` (`record_plan`) | the agent writes, Fleet reads | `true` puts a version recorded after an approved one to him again. Absent or `false`: the version stands on the earlier approval |

**A version that stands is already approved.** `SessionPlan.approved` and `approved_at` read as the earlier approval's, so Bridge draws no Approve on that card; one that asked again reads `approved: false` as every new version did before.
**A gate can open again.** `SessionPlanGroup.gate_closed` goes absent once a walk is shown for the group after the close, and comes back with a new close when that walk is approved.
**Skew.** An older Fleet drops `group` and `ask_again` from a call, and Bridge reads a `window` row with none as a walk of no group.

## A hand off told to a parent: `SessionRow::Linked.replaces`

Since 6 Nov 2026. `docs/concepts/session/a-handed-off-job.md`.
**Additive only**: one field on an existing type; no operation, route, event kind or error.
The protocol ID moves with `crates/ipc/src` and `classic-final:packages/protocol/src`, and there is no number to take.
Bridge's half is `classic-final:packages/protocol/src/hosted-sessions.ts`, written by hand, field for field.

| Where | Side | Carries |
| --- | --- | --- |
| `SessionRow::Linked` (a parent's thread) | Fleet writes, Bridge and Pocket read | Gains `replaces`, absent but on the row that tells a parent its child was handed on: the id of the Job the new one took the place of |

Bridge and Pocket draw no row for it: the row that started the old Job stands for both, and opening it opens the new one.

## A draft turned into a Document: `convert_draft_to_document`

Since 10 Nov 2026. `docs/concepts/session/proposing-a-draft.md`.
**One operation, one route and two types**: no event kind and no field on an existing type.
The protocol ID moves with `crates/ipc/src`, the operation file and the route table, and there is no number to take.
Bridge's half is `ConvertDraftToDocument` and `DraftDocument` in `classic-final:packages/protocol/src/sessions.ts`, written by hand, field for field.

| Where | Side | Carries |
| --- | --- | --- |
| `convert_draft_to_document` (`POST /sessions/draft/document`, `agent_access = "No"`) | Bridge sends, Fleet answers 200 | `ConvertDraftToDocument` `{ session_id, draft_id }`, `draft_id` the `draft:<row id>` or the bare row id; answered with `DraftDocument` `{ name, path, told }`: the page's name without `.html`, its path in the Job's worktree (the `target` of its `artifact` attachment) and whether the Job was sent its turn |
| Refusals | Fleet writes | 404 `fleet.draft_convert_unknown` for a draft the Job has no row for; 409 `fleet.draft_convert_settled`; 422 `fleet.draft_convert_proposal` for a draft that proposes a change; 409 `fleet.draft_convert_no_worktree`; 500 `fleet.draft_convert_unwritten`. Nothing is written for a refusal |

**What Fleet does.** It writes `.armada/documents/<slug>.html` (never over a page that is there), settles the draft `withdrawn` with no words, keeps the page as the Job's own write is kept, and sends the Job one turn in Fleet's words.
A paused Job holds no slot, so it is refused with `fleet.draft_convert_no_worktree`.
One paused between that check and the send has the turn kept for its Resume, as a person's turn is, and one that has ended is sent nothing; `told` is false for both.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
**The event stream.** No new event: the draft settling and the page's kept row publish `session.changed`, as they do for any other settling. The open risk below is neither better nor worse.

## An edit to a sent message: `edit_session_message` and `SessionRow::Message.edited_at`

Since 10 Nov 2026. `docs/concepts/session/editing-a-sent-message.md`.
**One operation, one route and one field on an existing type**: no event kind. Error codes are declared outside the protocol ID's files and move nothing.
The protocol ID moves with `crates/ipc/src`, the operation file and the route table, and there is no number to take: `armada need` has nothing to order.
Bridge's half is `EditSessionMessage` and `edited_at` on the `message` row in `classic-final:packages/protocol/src/hosted-sessions.ts`, written by hand, field for field.
Electron draws nothing from it yet.

| Where | Side | Carries |
| --- | --- | --- |
| `edit_session_message` (`POST /sessions/message/edit`, `agent_access = "No"`) | Bridge sends, Fleet answers 202 | `EditSessionMessage` `{ session_id, row_id, text }`; answered with the `SessionRecord` |
| `message` row `edited_at` (`session.row`) | Fleet writes, Bridge reads | When the words were changed after the agent had been sent them. Absent on a message never edited, on a message changed while Fleet still held its turn, and on every row kept before it |

**Refused with nothing changed**: 422 `fleet.session_row_unknown` for a row the thread does not hold or that is not a message; 422 `fleet.session_row_not_his` for a message that is not the person's; 422 `fleet.session_message_empty`; 409 `fleet.session_closed` for an ended Job; 422 `fleet.session_command_refused` for a terminal Job; 422 `fleet.no_such_session`.
**Words the same as the row's are a no-op that succeeds.**

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
A row with `edited_at` reads on a Bridge that does not know it as an unedited one.

**The event stream.** Untouched in kind: the edited row is one `session.row`, as any row put again by id is. The open risk below is neither better nor worse.

## A Job's Needs you worked out once: `get_needs_you`, `done_waiting` and `withdraw_document`

Since 10 Nov 2026. `docs/concepts/session/waiting-on-the-person.md`.
**Three operations, one route each, and the types they carry**: no event kind and no field on an existing type. `NeedsYou` is not carried on `SessionRecord`, so no list and no `session.changed` grows.
The protocol ID moves with `crates/ipc/src`, the operation files, the route table and `classic-final:packages/protocol/src`, and there is no number to take.
Bridge's half is `NeedsYou`, `NeedsYouSection`, `NeedsYouRow`, `NeedsYouGlyph`, `NeedsYouAct`, `WithdrawDocument` and `DoneWaiting` in `classic-final:packages/protocol/src/sessions.ts`, written by hand, field for field.
Electron draws nothing from it: it is frozen.
The native Bridge reads it.

| Where | Side | Carries |
| --- | --- | --- |
| `get_needs_you` (`GET /sessions/needs_you?session_id=`, `agent_access = "No"`) | Bridge reads | `NeedsYou` `{ session_id, sections[], fold, review_in_band, glyphs[] }`; a section is `{ kind, label, rows[] }`, `kind` one of `questions`, `to_do`, `to_review`, `walks`, `commands`, `pull_requests`, `restart`, `done`, none empty; a row is `{ id, source, text, since, glyph, act, dismiss }` |
| `NeedsYouGlyph` | Fleet writes | `{ kind, said }`: `kind` one of `question`, `reply`, `read_from_reply`, `walk`, `answer`, `pull_request`, `run`, `message`, `steps`, `waiting`, `linked_job`, `todo`, `plan`, `sketch`, `draft`, `document`, `restart`, `done`; `said` its tooltip |
| `NeedsYouAct` | Fleet writes | Tagged by `kind`: `open_plan`, `open_sketch { title }`, `open_document { path }`, `open_draft { row }`, `walk { url }`, `answer { options[], other }`, `reply`, `run { command }`, `steps { steps[], command? }`, `approve_pr { target }`, `open_job { id }`, `message`, `restart { label, build, adopt, command }`, `done { steps? }`, `none` |
| `NeedsYouRow.dismiss` | Fleet writes | `none`, `plain`, `skip`, `reason` or `not_a_question`. Not `none` means `dismiss_waiting` takes the item; `not_a_question` is sent with `misread` |
| `done_waiting` (`POST /sessions/waiting/done`, `agent_access = "No"`) | Bridge sends, Fleet answers 200 | `DoneWaiting` `{ session_id, item_id, note? }`; answered with the `SessionRecord`. The item closes as a dismissed one does and the Job is sent `Done: <text>` and the note |
| `withdraw_document` (`POST /sessions/withdraw_document`, `agent_access = "Yes"`) | The agent sends | `WithdrawDocument` `{ path, session_id? }`; answered with the `SessionRecord`, through the door a receipt `{ session_id, withdrawn }` |

**Refused with nothing changed**: `done_waiting` 409 `fleet.session_waiting_unheld` for an item nothing holds, 422 `fleet.session_waiting_empty` for one the agent did not state; `withdraw_document` 422 `fleet.document_withdraw_not_held` for a page the Job holds no Document at (another Job's included), 422 `fleet.document_withdraw_ambiguous` for a name that fits two, 422 `fleet.document_withdraw_unnamed` where nothing places a Job; `get_needs_you` 422 `fleet.session_waiting_unnamed`.
**Every `waiting_for` source is one row of one section**, by the table in `crates/fleet/src/session_host/needs_you.rs`, which a test holds to the one in the concept doc.
`dismiss_waited` reads the same `refused_dismissal` that marks a row `none`, so a row offering a dismissal is one Fleet takes.
**`list_to_review` is fed from these rows**, one list across Jobs that replaces Needs you as the place he looks: [To review, across Jobs](protocol/to-review-across-jobs.md).

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
**The event stream.** No new event, and none grows: `done_waiting` and `withdraw_document` publish `session.changed` as `dismiss_waiting` does.
The view is read, not pushed, so a Bridge that draws it reads it again on `session.changed`.
The open risk below is neither better nor worse.

## A document written as blocks: `write_document`, and a `.json` revision read as JSON

Since 3 Dec 2026. The schema is `BlockDocument` in `crates/ipc/src/blocks.rs`; `crates/ipc/operations/write_document.toml` is the contract.
**One new operation and its two types**, `WriteDocument` and `DocumentWritten`, and no field on an existing type: a block document is a `Page` artifact whose id ends in `.json`, kept on the row a page is kept on.
The native Bridge reads `BlockDocument` off `ipc` and draws it. Pocket's copy is generated.

| Where | Side | Carries |
| --- | --- | --- |
| `write_document` (`POST /sessions/documents/write`, `agent_access = "Yes"`) | The agent sends | `WriteDocument` `{ name, document?, patch?, changes?, review?, session_id? }`, one of `document` and `patch`; answered with `DocumentWritten` `{ path, revision, ids }`, through the door too, never the document |
| `get_artifact_page_source` | Bridge reads | A `.json` revision as kept, with `Content-Type: application/json`. A page's is HTML as before |
| `get_artifact_page` | Bridge reads | Refuses a block document with 422 `fleet.page_is_blocks`: it has no HTML to seal |
| `cast_page_vote` | Bridge sends | On a block document, each takes block of the kept revision is a `pick` vote, its block id the vote's id |
| `save_artifact_edit` | Bridge sends | Refuses a block document with 422 `fleet.edit_not_words`: a suggested edit in the margin changes one block's words instead |

**Refused with nothing kept**: `write_document` 422 `fleet.document_refused` naming each problem's place, such as `blocks[4].rows[2]` or `patch[2]`, at most twelve and a count of the rest; 422 `fleet.document_unknown` for a patch with no document of that name; 422 `fleet.document_unnamed` for a call that places no Job.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
**The event stream.** No new event: a revision kept publishes `session.changed` as a page's does, and a write that keeps nothing publishes nothing.
The answer is ids alone, so a Job's write is small on the wire both ways.
The open risk below is neither better nor worse.

## A plugin's card in a document, and plugin mods

Since 4 Dec 2026. `docs/concepts/mods.md`, *Plugin mods*.
**Additive only**: one block type, one `ModKind` word and one `ModOrigin` word; no operation, route, event kind or error.
The protocol ID moves with `crates/ipc/src` and the operation files, and Pocket's copy is generated.

| Where | Side | Carries |
| --- | --- | --- |
| `BlockBody::Plugin`, `type` `plugin` | The agent writes, Fleet reads | `{ plugin, kind, ref, snapshot? }`: a plugin mod's name, a kind its `plugin.toml` names a resolver for, the resolver's arguments as an object of at most 4096 bytes, and a `CardSnapshot` |
| `get_artifact_page_source` | Bridge reads | **Never a plugin block**: Fleet serves each as the blocks its plugin answered, or as its snapshot or a line naming the plugin, so a Bridge that predates the type draws the document |
| `ModKind` | Fleet writes | Gains `plugin` |
| `ModOrigin` | Fleet writes | Gains `project`, for a project's plugin, whose `name` is `project:<project>:<folder>` |

**The native Bridge draws a plugin block as its snapshot's card** where one reaches it, which only its mock serves.
**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
**The event stream.** No new event: `mods.changed` carries a project's plugin rows as it carries every other.
The open risk below is neither better nor worse.

## A draft written as blocks: `propose_draft`'s `blocks`, and a `list` block

Since 4 Dec 2026. `crates/ipc/operations/propose_draft.toml` is the contract; the two forms are `crates/ipc/src/blocks/markdown.rs`.
**Additive only**: one optional field on the call, one on the draft row, and two block types, `list` and `markdown`, which `write_document` takes too.
Pocket's copy is generated.

| Where | Side | Carries |
| --- | --- | --- |
| `ProposeDraft.blocks` (`POST /sessions/draft`) | The agent sends | The draft as blocks, one of this and `text`: prose, heading, list, markdown, code, table, callout and quote only. Any other is refused 422 `fleet.draft_refused` naming its id |
| `SessionRow::Draft.blocks` | Fleet sends | The blocks as the Job wrote them, `text` being their Markdown. Absent for a draft sent as text, and once his Edit replaced the words |
| `BlockBody::List` `{ type: list, items, ordered? }` | Both | Items one under another, each inline markdown |
| `BlockBody::Markdown` `{ type: markdown, text }` | Both | Markdown with GFM's tables, kept as written and drawn as the blocks `ipc::blocks::markdown::blocks_of` reads it as. A note on its words, a table cell's or a list item's too, names this block. Refused without `text`. Bridge draws a draft sent as text as one of these, `b1`, holding the text byte for byte |

**The text is the Markdown.** `before`, the revisions, a pull request's link and his Approve are all on `text`, so a Job handed its draft back reads Markdown either way.
**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
**The event stream.** No new event: a draft row publishes `session.changed` as before.

## A table cell reads as inline markdown

Since 5 Dec 2026. **No wire change**: a `Cell` is still a string, or `{ text, tone }`; what changes is what the string means.
A text cell's words are inline markdown as a prose block's are (`` `code` ``, `**strong**`, `*em*`, `[words](https://...)`), on the Mac and in Pocket.
A status or a number cell is read as written: a status stays a dot and a word.
`crates/ipc/operations/write_document.toml` says so to the Job that writes the document.

## A table's row ids, and a quiz's page written as blocks

Since 4 Dec 2026. `crates/ipc/operations/quiz.toml` and `discuss_quiz_question.toml` are the contract; the page is `crates/fleet/src/session_host/quiz_page.rs`.
**Additive only**: one optional field on the table block, which `write_document` takes too, and no operation, route, event kind or error.

| Where | Side | Carries |
| --- | --- | --- |
| `BlockBody::Table.row_ids` `{ type: table, columns, rows, row_ids? }` | Both | An id for each row, one a row, shaped and unique as a block's. A note on a row anchors on it as `MarginAnchor.block`, and the block reader draws Discuss on a row that has one |
| `QuizView.page` | Fleet sends | The quiz's page, now a block document `quiz-<title slug>.json`, its Decisions rows `q-<id>`. A quiz whose page was HTML keeps it |
| `DiscussQuizQuestion` (`POST /sessions/quiz/discuss`) | Bridge sends | Unchanged. The thread it opens anchors on the question's row, `block` `q-<id>`, the one Discuss on the page opens through `comment_margin` |

**More like this on the page is the round's own toggle**, kept in Bridge until he sends the round with `answer_quiz_round`'s `more_like_this`, so nothing new crosses the wire for it.
On an answered row, which has no round to go with, it sends the Job a message through `send_session_message`, `More questions like "<question>"`, and reads sent while the page is open.
**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
**The event stream.** No new event: each revision of the page publishes `session.changed` as a page's does.

## A thread read cut at a row: `get_job_thread`'s `upto`

Since 12 Nov 2026. `docs/practices/protocol/a-jobs-thread-fleet-folds.md`.
**Additive only**: one optional query parameter and the optional field it fills on an existing type; no operation, route, event kind or error.
The protocol ID moves with `crates/ipc/src`, the operation file and `classic-final:packages/protocol/src`, and there is no number to take: `armada need` has nothing to order.
Bridge's half is `upto` on `JobThreadRead` in `classic-final:packages/protocol/src/job-thread.ts`, written by hand, field for field.
The native Bridge passes the `forked_from` attachment's `detail.at` to draw the thread a fork was cut from.

| Where | Side | Carries |
| --- | --- | --- |
| `JobThreadRead.upto` (`GET /sessions/thread?upto=`) | Bridge sends, Fleet reads | A row id. Fleet cuts the thread's rows after that row, included, then folds, then windows with `before` and `limit` as it does for the whole thread. Absent is the whole thread |

**Cut, then fold, then window.** A run of calls that went on past the row ends at it, so an item is never the whole run when the cut falls inside it.
A timeline change after the row's time is left out, and so is any item after the one that holds the row: a document, a Judge line or a change written after it.
**Not held.** The read does not replace the live thread Fleet keeps for `job_thread.tail`, and no event follows it.
**The head is empty**: `asked`, `open_call`, `lapsed`, `plan`, `sketch` absent, `fleet_acts` empty, and `trail` with `started` only (the Job's start, which `ThreadTrail` cannot go without) and no `bays` or `opened`.
No ask is open for the fold either, so the last Fleet turn of the cut closes as it would with none, and a sketch card stays where its row is.
An approved plan's card stays when its `plan` row is inside the cut.
**Refused with nothing changed**: 422 `fleet.thread_item_unknown` for an `upto` no row of the thread holds, the code an unknown `before` already has. A `before` past the cut is the same refusal.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
**The event stream.** Untouched: a cut read subscribes nothing. The open risk below is neither better nor worse.

## A subagent's report, its folded thread and its change event: `ToolSubagent.report`, `SessionSubagent.items` and `session.subagent`

Since 12 Nov 2026. The thread Fleet folds is `docs/practices/protocol/a-jobs-thread-fleet-folds.md`.
**Two fields on existing types and one event kind**: no operation, route or error.
The route table gains the `session.subagent` line the event stream lists, and the operation file `crates/ipc/operations/session.subagent.toml`.
The protocol ID moves with `crates/ipc/src`, the operation file and the route table, and there is no number to take: `armada need` has nothing to order.
Bridge's half is `report` on `ToolSubagent`, `items` on `SessionSubagent` and `SessionSubagentChanged` with the `session.subagent` member of `Event`, in `classic-final:packages/protocol/src/hosted-sessions.ts` and `events.ts`, written by hand, field for field.
Electron draws none of it: it is frozen.
The native Bridge reads it.

| Where | Side | Carries |
| --- | --- | --- |
| `ToolSubagent.report` (an `Agent` row's `subagent`, in `session.row` and `get_session`) | Fleet writes, Bridge reads | `Option<String>` / `report?: string`. What the subagent handed back, set when it settles `finished`, read off its transcript as `get_session_subagent` reads it. Absent for a `running` or `cut_off` subagent, for one whose transcript cannot be read, and on every row kept before it |
| `SessionSubagent.items` (`get_session_subagent`) | Fleet writes, Bridge reads | `Vec<ThreadItem>` / `items?: ThreadItem[]`. `rows` folded as a Job's thread folds them, with no ledger, timeline or pin: the same drawn and undrawn rows and the same runs of calls, and no sketch, file, document, change, judged or plan card. Absent where it is empty. `rows` stays as it was |
| `session.subagent` (`GET /events`, `agent_access = "Bridge only"`) | Fleet publishes, Bridge reads | `SessionSubagentChanged` `{ session_id, subagent_id }`, `subagent_id` the `ToolSubagent.id` that `get_session_subagent` takes. It carries no rows: a client holding that subagent reads `GET /sessions/subagent` again |

**When it is published.** Beside each put of a running subagent's row (which is at most once a second, `LATEST_EVERY`) and once when the subagent settles, whether Fleet drew its row or read it off the thread.
A process that goes and cuts its subagents off publishes one for each, since each has settled too; a client then reads it once and expects no more.
**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.

**The event stream.** One kind added, and it is better than polling: a native Bridge that held `get_session_subagent` on a 1.5 s timer reads it on this event instead, and the event is at most one a second per running subagent.
It rides the same sink as every event, so the open risk below is neither better nor worse for the stream.
A reconnecting client reads the subagent again, as it reads a Job, rather than trusting that it kept every event.

## A file of a Job, read by Fleet: `get_repository_file` and `RepositoryFile`

Since 12 Nov 2026. `docs/concepts/session/showing-a-file.md`.
**One operation, one route and one type**: no event kind and no field on an existing type. Error codes are declared outside the protocol ID's files and move nothing.
The protocol ID moves with `crates/ipc/src`, the operation file and the route table, and there is no number to take: `armada need` has nothing to order.
The native Bridge's file panel and Pocket do not read the agent's disk, so Fleet reads the file by the rules Electron's panel reads it by (`locate`, `inCheckout` and `read` in `classic-final:apps/desktop/src/main/file-panel.ts`, `namesFile` and `typeOfFile` in `session-file.ts`), and Electron keeps its own read.
Bridge's half is `RepositoryFile` in `classic-final:packages/protocol/src/repository-file.ts`, written by hand, field for field.

| Where | Side | Carries |
| --- | --- | --- |
| `get_repository_file` (`GET /sessions/repository_file?session_id=&path=`, `agent_access = "No"`) | Bridge reads | `RepositoryFile`, tagged by `kind`: `text` `{ text, type }` with `type` `text/markdown` for `.md` and `.markdown`, else `text/plain`; or `picture` `{ bytes, type }` with `bytes` base64 and `type` `image/png`, `image/jpeg`, `image/gif`, `image/webp` or `image/svg+xml` by extension |

**Where it reads.** A path the Job's ledger names, wherever it is on disk, resolved against the record's `cwd` when relative: an `artifact` of `form` `file` or `image` whose target is the path, a note's `picture`, or a document's or sketch's kept `revisions`.
The mod and a hosted Fleet both record every image a Job `Read`s as an `image` artifact, so those read here.
Otherwise a path that, links followed, is a regular file strictly inside the Job's canonical `cwd`.
Nothing else is read.
Electron's second candidate, the repository root a slot's `cwd` is under, can never pass that test, so it is not tried.
The Job may be hosted or a terminal one: only its record is read.

**Refused with nothing read**, in this order: 422 `fleet.repository_file_not_addressable` for no such Job or a path neither rule places; 422 `fleet.repository_file_too_big` over 8 MiB, judged by the size before the file is read; 422 `fleet.repository_file_binary` for a file that is not a picture and holds a NUL in its first 4096 bytes or is not UTF-8; 500 `fleet.repository_file_unreadable` for any other failure to read it.
A refusal is never an answer of `RepositoryFile`, so a client that gets a `RepositoryFile` has one to draw.
**The ledger is the Job's own.** A path an agent has recorded can be read from anywhere on the disk, as Electron's panel reads it, and the route is `agent_access = "No"`: an agent cannot ask for a file back through it.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
**The event stream.** Untouched: the route is read, not pushed, and a file is read when a client opens it. The open risk below is neither better nor worse.

## A sketch's chip kept on the message: `SentSketch`, `SendSessionMessage.sketches`, `SessionRow::Message.sketches`

Since 12 Nov 2026. `docs/concepts/session/waiting-on-the-person.md` names neither; the native Bridge's composer reads them.
**Additive only**: one type, one optional field on two existing types; no operation, route, event kind or error.
The protocol ID moves with `crates/ipc/src` and `classic-final:packages/protocol/src`, and there is no number to take.
Bridge's half is `SentSketch` and the fields in `classic-final:packages/protocol/src/hosted-sessions.ts`, written by hand, field for field.
Electron draws none of it: it is frozen, and keeps its chip in window memory as it did.
Every field is optional and defaults empty, so an older answer and an older row read on a Bridge that knows them.

| Where | Side | Carries |
| --- | --- | --- |
| `SentSketch` | Bridge sends, Fleet writes | `{ id, title }`: the sketch's own id and the title on its chip |
| `SendSessionMessage.sketches` (`send_session_message`) | Bridge sends | The sketches the composer sent with the words, each still sent as a picture in `attachments`. Absent when none |
| `message` row `sketches` (`session.row`) | Fleet writes, Bridge reads | The same, kept on the person's row Fleet writes for that send, and on a held Job's first row when Start writes it. Absent on a message with none, and on every row kept before it. **Not on `sent` rows**: Fleet writes no new ones |

**A terminal Job keeps none.** Its person rows are read off the transcript, which carries no files either, so the chip would need a table of its own to outlive the window.
Bridge draws no chip on a terminal Job's rows until that is decided.
**What changed under the field is the order.** `written_row` takes the sketches beside the files and tags, and a held Job's first turn (`FirstTurn`) keeps them in the store's own JSON, so no migration.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
**The event stream.** Untouched in kind: the row is one `session.row`, as any row put again by id is. Nothing here sends more events, so the open risk below is neither better nor worse.

## A tool row's picture and message: `SessionRow::Tool.image` and `SessionRow::Tool.message`

Since 12 Nov 2026. `docs/concepts/session.md`, *A terminal session's thread*.
**Additive only**: two optional fields on an existing variant and two new types, `ToolMessage` and `MessagePeer`; no operation, route, event kind or error, and no new `SessionRow` or `SessionVoice` variant.
The protocol ID moves with `crates/ipc/src` and `classic-final:packages/protocol/src`, and there is no number to take: `armada need` has nothing to order.
Bridge's half is `image`, `message`, `ToolMessage` and `MessagePeer` in `classic-final:packages/protocol/src/hosted-sessions.ts`, written by hand, field for field.
Electron draws a `tool` row's `text` as it did and reads neither field.
The native Bridge draws the picture on the row and names the Job a message went to.

| Where | Side | Carries |
| --- | --- | --- |
| `tool` row `image` (`session.row`, `get_session`, `get_job_thread`) | Fleet writes, Bridge reads | The absolute path, home put back, of the `.png`, `.jpg`, `.jpeg`, `.gif` or `.webp` a `Read` looked at. **No bytes**: a client reads them with `GET /sessions/repository_file?session_id=&path=`, which serves the images the Job's ledger names. Absent on any other call and on every row kept before it |
| `tool` row `message` | Fleet writes, Bridge reads | `ToolMessage` `{ to, summary?, text }` for a `SendMessage` call: `text` is the whole message and `summary` the one line the call's input gave it. Absent on any other call and on every row kept before it |
| `ToolMessage.to` | Fleet writes, Bridge reads | `MessagePeer` `{ name, session_id?, title? }`. `name` is the call's own `to`: `s-<8 hex>`, a `uds:/tmp/cc-socks/<pid>.sock` path or a bare name. `session_id` and `title` are set only where Fleet placed the name on a Job, and `title` is absent for a Job with none |

**How a name is placed.** `s-<8 hex>` is the Job whose id begins with those eight; two Jobs that share them place none.
A socket path is the Job whose **hosted agent** has the pid in its file name.
Fleet keeps a pid for the agent it hosts and for no terminal Job, so a terminal Job is placed by its address and never by its socket.
**Resolved where Fleet writes or takes the row, not where it is served.**
A hosted Job's row is stored and published by `row_put`, so the event and a later `get_session` carry the same peer, and the title is the one the Job had then.
A terminal Job's rows are never written, so they are resolved where Fleet takes them off the transcript, which is every read and every row the watcher publishes.
A subagent's thread (`get_session_subagent`) is not resolved: its `SendMessage` rows keep `name` alone.

**A terminal Job's received messages are rows now.**
The line the CLI writes for another session's message, `Another Claude session sent a message:` around a `<cross-session-message from= from-name=>` wrapper, was skipped and is drawn as a `message` row from `SessionVoice::Session { id, title }`, the voice a hosted Job's delivered message has.
`id` and `title` are the Job's where `from-name`, else the socket, places one, and both are the raw name where it does not.
`text` is the body between the tags: the CLI's note after them, "This came from another Claude session...", is not drawn.
**This is visible in Electron**, which draws any `message` row: a terminal Job's thread starts showing them.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
A row with either field reads on a Bridge that does not know them as a `tool` row with its text.
**The event stream.** No new event.
A `SendMessage` row now carries its message twice, in `text` and in `message.text`, and a terminal Job's thread gains a `session.row` for each message it received, so this makes the unbounded sink slightly worse.
The open risk is otherwise as it was.

## A Side Job: `start_side_job` and `SessionRecord.side_job`

Since 12 Nov 2026. `docs/concepts/session/a-side-job.md`.
Named a quick terminal until 13 Nov 2026, when the owner renamed it a Side Job everywhere: `start_terminal_job`, `POST /sessions/terminal/start`, `StartTerminalJob`, `TerminalJobStarted` and `quick_terminal` took the names below, and the store's `hosted_sessions.quick_terminal` column became `side_job` in the breaking migration `hosted_sessions.side_job`.
**One operation, one route, two types and one field on an existing type**: no event kind. Error codes are declared outside the protocol ID's files and move nothing.
The protocol ID moves with `crates/ipc/src`, the operation file and the route table, and there is no number to take: `armada need` has nothing to order.
Bridge's half is `StartSideJob`, `SideJobStarted` and `side_job` on `SessionRecord` in `classic-final:packages/protocol/src/sessions.ts`, written by hand, field for field.
Electron draws none of it: it is frozen.
The native Bridge sends it from the dispatch sheet, a key and the command palette.

| Where | Side | Carries |
| --- | --- | --- |
| `start_side_job` (`POST /sessions/side_job/start`, `agent_access = "No"`) | Bridge sends, Fleet answers 200 | `StartSideJob` `{ manifest_id?, dir?, title?, model?, effort?, mode?, project?, cols?, rows? }`, exactly one of `manifest_id` and `dir`; answered with `SideJobStarted` `{ session_id, terminal, run_id }`, `terminal` `t1` and `run_id` its run |
| `SessionRecord.side_job` (`list_sessions`, `report_session`, `session.changed`) | Fleet writes, Bridge reads | `bool` / `side_job?: true`. The Job is a Side Job: Bridge opens it onto `t1`. Absent on every other session |

**Refused 422 with nothing made**: both or neither of `manifest_id` and `dir`, a `dir` that is not an absolute path to a directory, a `cols` or `rows` of 0, and every refusal `start_session` makes for its `manifest_id` and `project`.
**A `dir` outside every served repository is a loose folder**: the record has no `manifest_id`, its `cwd` is the folder, and no slot is ever leased for it.
**What the agent reads changes, not the wire**: each message of the person's to a Side Job carries its open terminals' screens ahead of his words, and the thread row keeps his words alone.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
A record with `side_job` reads on a Bridge that does not know it as a plain Job.

**The event stream.** Untouched in kind: the start publishes `session.changed` and `terminal.opened` for `t1`, as a start and an open each do. The open risk below is neither better nor worse.

## The call that ran a Check: `SessionRow::Check.tool_row`

Since 13 Nov 2026. `docs/concepts/session/a-jobs-checks.md`.
**Additive only**: one optional field on an existing thread row; no operation, route, event kind or error.
The protocol ID moves with `crates/ipc/src` and `classic-final:packages/protocol/src`, and there is no number to take.
Bridge's half is `tool_row` on the `check` row in `classic-final:packages/protocol/src/hosted-sessions.ts`, written by hand, field for field.
Electron reads none of it. The native Bridge opens a run from the `tool` row that ran it.

| Where | Side | Carries |
| --- | --- | --- |
| `check` row `tool_row` (`session.row`, `get_session`, `get_job_thread`) | Fleet writes, Bridge reads | The `id` of the `tool` row in the same thread whose call ran the run. Absent where Fleet could not tell, and on every row kept before it |

**Detected off the hosted Job's own stream, never asked of the agent**: `report_session_check` carries no call id.
A shell call of the agent's own whose command runs `armada check` is held from the call until it answers, or, where it was backgrounded, until the task it started ends, since the harness answers a backgrounded call before its command begins.
A run that starts with exactly one held call takes that call's row; none or several leaves it absent.
**The row's id, not the harness's call id**: a hosted thread's rows carry Fleet's own ids, so a call id would match nothing a client holds.
A subagent's calls are no rows of the thread and a terminal Job has no stream Fleet hears, so their runs carry none.
The link is kept on the run in the store, so the row the run's end writes carries it too.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
A row with `tool_row` reads on a Bridge that does not know it as a `check` row.
**The event stream.** No new event; a linked `check` row grows by one short id. The open risk below is neither better nor worse.

## Branches on origin a snapshot can take: `FleetBuildReport.origin`

Since 13 Nov 2026. `docs/practices/running-locally.md`.
**Additive only**: one field on an existing type and the type it carries; no operation, route, event kind or error.
The protocol ID moves with `crates/ipc/src` and `classic-final:packages/protocol/src`, and there is no number to take.
Bridge's half is `OriginBranch` in `classic-final:packages/protocol/src/building.ts`, written by hand, field for field.
Electron reads none of it. The native Bridge draws each as a row of the build switcher, whose press is `pick_fleet_build_job` with the `branch`.

| Where | Side | Carries |
| --- | --- | --- |
| `FleetBuildReport` (`get_fleet_build`) | Fleet writes, Bridge reads | Gains `origin`, absent when empty: the branches on origin ahead of `origin/main`, committed in the last fourteen days, newest first, less those a live Job here holds and those picked |
| `OriginBranch` | Fleet writes | `{ branch, committed_at }`, the tip's commit time |

**So a Mac with no Job on a branch can still try it.** Fleet fetches the whole of origin after `origin main`, in the background, at most every ten minutes, and lists the refs as last fetched.
That fetch is skipped while a restart or a snapshot is building, and while the load is at or over the Check gate's `limits.loadLimit` in its `limits.loadWindow`, never where that limit is off, as it ships (since 28 Nov 2026; it read the fifteen-minute load at 24 before).
`native/refresh-set` is first whenever origin has it.
A pick names the branch, and `scripts/preview --picked` takes a branch no slot here holds at its tip on origin.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
**The event stream.** No new event; Bridge reads `get_fleet_build` on every connection and on a minute's interval.

## What the running build holds: `FleetBuildReport.holds`

Since 14 Nov 2026.
**Additive only**: one field on an existing type, one optional field on `OriginBranch`, and the type `holds` carries; no operation, route, event kind or error.
The protocol ID moves with `crates/ipc/src` and `classic-final:packages/protocol/src`, and there is no number to take.
Bridge's half is `HeldBranch` and `OriginBranch.title` in `classic-final:packages/protocol/src/building.ts`, written by hand, field for field.
Electron reads none of it.

| Where | Side | Carries |
| --- | --- | --- |
| `FleetBuildReport` (`get_fleet_build`) | Fleet writes, Bridge reads | Gains `holds`, absent when empty: the `[[job]]` rows of `builds/current`, whatever Keep or a pick said |
| `HeldBranch` | Fleet writes | `{ branch, title?, landed? }`. `landed` is left out when false |
| `OriginBranch` | Fleet writes | Gains `title?`, the Job here that held the branch last, ended Jobs included |

**`trying` empties after Keep and `picked` follows the person's picks**, so neither says what the running build holds; `holds` does.
`title` is the live Job holding the branch, else the Job whose ledger `branch` row was settled last, which outlives the Job.
A branch no Job here ever held, such as one worked in a worktree cut by hand, has none.
`landed` is the tip the build recorded for the row being on `origin/main` as last fetched, so a branch deleted once it merged still reads landed.
`origin` no longer lists plumbing: the merge queue's `gh-readonly-queue/*`, beads' `__dolt_remote_info__`, and each Mac's `preview/*`.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
**The event stream.** No new event.
## The signed-out account's name: `AgentSignIn.account`

Since 14 Nov 2026. `docs/concepts/session/a-job-whose-sign-in-expired.md`.
**Additive only**: one field on an existing type; no operation, route, event kind or error.
The protocol ID moves with `crates/ipc/src` and `classic-final:packages/protocol/src`, and there is no number to take.
Bridge's half is `classic-final:packages/protocol/src/agent-sign-in.ts`, written by hand, field for field.
Electron reads none of it. The native Bridge names the account with it on the signed-out toast, and says "the agent" where it is absent.

| Where | Side | Carries |
| --- | --- | --- |
| `AgentSignIn` (`get_agent_sign_in`, `start_agent_sign_in`, `agent_sign_in.changed`) | Fleet writes, Bridge reads | Gains `account`, absent when empty: the account's name as a person knows it, from the harness's adapter |

**So Bridge names the account without spelling it.** A vendor's name lives in `adapters` alone, and Fleet fills the field from there on every state it sends.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
**The event stream.** `agent_sign_in.changed` carries the state whole, so it carries the field; no new event.

## Why the forge went quiet: `MergeLineHub.quiet_reason`, `MergeLineView.quiet_reason`

Since 16 Nov 2026. `docs/concepts/fleet.md`, *A forge that does not answer*.
**Additive only**: one optional field on two existing types, and the type it carries; no operation, route, event kind or error.
The protocol ID moves with `crates/ipc/src` and `classic-final:packages/protocol/src`, and there is no number to take.
Bridge's half is `classic-final:packages/protocol/src/merge-lines.ts` and `merge-line-view.ts`, written by hand, field for field.
Electron reads none of it. The native strip says GitHub is rate-limiting us, until `until` where it is present, in place of not answering.

| Where | Side | Carries |
| --- | --- | --- |
| `MergeLineHub` (`get_merge_lines`, `merge_lines.changed`) | Fleet writes, Bridge reads | Gains `quiet_reason`, beside `quiet_since` and absent with it: `QuietReason`, tagged by `kind` |
| `MergeLineView` (`get_merge_line_view`, `merge_line_view.changed`) | Fleet writes, Bridge reads | Gains `quiet_reason`, the hub's as it is |
| `QuietReason` | Fleet writes, Bridge reads | `rate_limited` with `until?`, an instant: when GitHub said to try again, absent where it named no time. `not_answering`: no answer, or a refusal that is not the rate limit |

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
An older Fleet's hub has no field, which a newer Bridge reads as no reason given.
**The event stream.** Both events carry their type whole, so they carry the field; no new event.

## When the merge queue is stuck: `MergeLineHub.queue_stuck`, `MergeLineView.queue_stuck`

Since 25 Nov 2026. `docs/practices/protocol/the-merge-line-fleet-reads.md`.
**Additive only**: one optional field on two existing types, and the two types it carries; no operation, route, event kind or error.
The protocol ID moves with `crates/ipc/src`, and there is no number to take.
It has no TypeScript half: the Electron Bridge was deleted before it landed, and the native strip is its only reader.
The native strip draws an amber band under the red one.

| Where | Side | Carries |
| --- | --- | --- |
| `MergeLineHub` (`get_merge_lines`, `merge_lines.changed`) | Fleet writes, Bridge reads | Gains `queue_stuck`, absent while the queue moves: `QueueStuck` |
| `MergeLineView` (`get_merge_line_view`, `merge_line_view.changed`) | Fleet writes, Bridge reads | Gains `queue_stuck`, the hub's as it is |
| `QueueStuck` | Fleet writes, Bridge reads | `since`, an instant: when Fleet first saw it stuck. `cause`. `job?`: the failing job as the forge names it, absent for a plain wait. `pulls`: the pull requests still in the queue, in queue order. `log_url?`: the failed job's page |
| `QueueStuckCause` | Fleet writes, Bridge reads | Tagged by `kind`: `no_runner`, `timed_out`, `past_estimate` |

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
An older Fleet's hub has no field, which a newer Bridge reads as a queue that moves.
**The event stream.** Both events carry their type whole, so they carry the field; no new event.

## When he was asked to review: `PullReviewRow.asked_at`

Since 17 Nov 2026. `docs/concepts/fleet.md`, *The pull requests waiting on a person*.
**Additive only**: one optional field on an existing type; no operation, route, event kind or error.
The protocol ID moves with `crates/ipc/src` and `classic-final:packages/protocol/src`, and there is no number to take.
Bridge's half is `classic-final:packages/protocol/src/pull-reviews.ts`, written by hand, field for field.
Electron reads none of it. The native inbox puts the longest wait first under Review requested from you.

| Where | Side | Carries |
| --- | --- | --- |
| `PullReviewRow` (`get_review_lists`) | Fleet writes, Bridge reads | Gains `asked_at`, absent when unknown: an instant, when he was last asked to review it |

On the `requested` list it is the forge's latest review request naming him, else when Fleet first told him of the request; on the `team` list the forge's latest naming a team he is on.
The other two lists leave it out.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
An older Fleet's row has no field, which a newer Bridge reads as a wait it does not know and draws after those it does.
**The event stream.** No new event.

## A project picks the login that joins its store: `ProjectStore.account_id`, `JoinStore.account_id`

Since 19 Nov 2026. `docs/concepts/account.md`, `docs/contracts/central-store.md`, *A store per project*.
**Additive only**: one optional field on two existing types; no operation, route, event kind or error. Two fields stop being filled.
The protocol ID moves with `crates/ipc/src` and `classic-final:packages/protocol/src`, and there is no number to take.
Bridge's half is `classic-final:packages/protocol/src/projects.ts` and `project-store.ts`, written by hand, field for field.
Electron sends neither field, so its join keeps the login the project picked.

| Where | Side | Carries |
| --- | --- | --- |
| `ProjectStore` (`get_project_store`, `list_projects`, `projects.changed`) | Fleet writes, Bridge reads | Gains `account_id`, absent when none is picked: the login that joins the store and that the project's repositories claim as, by the profile's numeric account id. Absent sends nothing |
| `JoinStore` (`set_project_store`) | Bridge writes, Fleet reads | Gains `account_id`: the login to join as. Absent keeps the one the project picked |
| `Accounts.unmatched` (`get_accounts` and every account act) | Fleet writes, Bridge reads | Always empty: a repository's owner binds nothing, and one with no choice of its own claims as its project's login |
| `BoundRepository.how` | Fleet writes, Bridge reads | Always `chosen`: `matched` is no longer sent |

**A repository's own choice still wins**, through `set_repository_profile`, in a project that picked a login.
A project that picked none sends nothing, and its store state says "No login is picked for this store." in `macs_unread`.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
**The event stream.** `projects.changed` carries the project whole, so it carries the field; no new event.

## One ask, one item, titled with its question: `question` on `show_sketch` and `add_part`, and `SessionRecord.answers`

Since 20 Nov 2026. `docs/concepts/artifact.md`, *Parts*; `docs/concepts/session/waiting-on-the-person.md`.
The owner ruled it on 19 Nov 2026: one ask, one item, one place, each titled with its question.
**Additive only**: optional fields on existing types and two new types; no operation, route or event kind.
The protocol ID moves with `crates/ipc/src` and `crates/ipc/operations`, and there is no number to take.
The Electron Bridge's half was `classic-final:packages/protocol/src/sessions.ts` and `job-artifacts.ts`, written by hand, field for field.

| Where | Side | Carries |
| --- | --- | --- |
| `ShowSketch` (`show_sketch`) | the agent writes, Fleet reads | Gains `question`: what a sketch that asks puts to him, one line ending in `?`. Required where `asks` is on and no pending plan names the sketch |
| `AddPart` (`add_part`) | the agent writes, Fleet reads | Gains `question` on the part, required on one that asks, and `feature`, the features the artifact is about |
| `ArtifactPart` (`get_job_artifacts`) | Fleet writes, Bridge reads | Gains `question`, absent on a part that asks nothing or was kept before it |
| `SessionRecord` | Fleet writes, Bridge reads | Gains `answers`, absent when empty: each `AnsweredAsk` he gave, oldest first |
| `AnsweredAsk` | Fleet writes, Bridge reads | New: `item`, `question`, `how`, and where he gave them `words`, `pick`, `artifact`, `part` and `notes`, with `at` |
| `AnswerHow` | Fleet writes, Bridge reads | New: `picked`, `approved`, `asked_for_changes`, `dismissed` or `answered` |
| `WaitingItem.text` | Fleet writes, Bridge reads | Unchanged in shape: the question of the ask, so it titles the item |
| `AnswerPart` on takes | Bridge writes, Fleet reads | `sent_back` with `words` is now taken: his Ask for changes, which picks none |

**New refusals**: an ask with no question, or one not worded as one, is a 422 naming why, `fleet.sketch_refused`, `fleet.part_refused` or `fleet.session_waiting_question`.
A drawing beside takes, and a second ask on one artifact, are refused the same way.
**A card of several questions is one item a question**, `ask:<call>` then `ask:<call>#<n>`, and the call is answered once every one is.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
An older Fleet sends no `answers` and no `question`, which a newer Bridge reads as none.
**The event stream.** The record is carried whole, so it carries `answers`; no new event.

## The features a Job writes to, on its row: `SessionRecord.features`

Since 27 Nov 2026. `crates/ipc/src/sessions.rs`, `crates/fleet/src/sessioning/ledger.rs`, `docs/concepts/feature-catalog.md`.
**Additive only**: one optional field on an existing type and one new type, `SessionFeature`; no operation, route, event kind or error.
The protocol ID moves with `crates/ipc/src`, and there is no number to take.

| Where | Side | Carries |
| --- | --- | --- |
| `SessionRecord.features` (`list_sessions`, `session.changed`) | Fleet writes, Bridge reads | Each feature the Job filed a written file under, once, in the library's order: `project`, `slug`, `title`, `area`, `area_title`, `area_place` and `place`. Set while the Job is live and holds a slot, the Jobs `jobs_now` holds; empty otherwise |

**Why a field on the row.** The native Jobs list grouped by feature from every project's `list_features`, read before it could draw a heading.
Fleet already files each written file under the features that own it, so the row reads what was filed, one query a live Job, and the headings draw with the Jobs.
**When it goes out.** Fleet publishes `session.changed` for a Job whose features moved when it files the Job's writes, and files every Job's writes again after `upsert_features`.
**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
An older row carries no `features`, which reads as none.

## A note on a screen goes to its feature's Jobs: `send_notes_to_features`, `claim_note`, `note.claimed`, and `FeatureOfPath.jobs`

Since 27 Nov 2026. `docs/concepts/feature-catalog.md`, *A note on a screen*.
The owner ruled it on 27 Nov 2026: Fleet routes a note by rule and the Jobs decide whose it is.
**Additive only**: two operations, two routes, one event kind, one optional field on an existing type and the types they carry, and a store table.
The protocol ID moves with `crates/ipc/src`, the operation files and the route table, and there is no number to take.

| Where | Side | Carries |
| --- | --- | --- |
| `send_notes_to_features` (`POST /sessions/notes_to_features`, `agent_access = "No"`) | Bridge sends, Fleet answers 202 | `SendNotesToFeatures` `{ manifest_id, project?, paths, words, notes }`, each note a `SessionNote` with its `note_id`; answered with `NotesRouted` `{ features, offered?, started? }`, `offered` and `started` being `FeatureJob`s. One Job in `offered` was given the notes at once, with nothing to claim |
| `claim_note` (`POST /sessions/claim_note`, `agent_access = "Yes"`) | The Job sends, Fleet answers 200 | `ClaimNote` `{ note_id, session_id? }`; answered with `NoteClaimed` `{ note_id, session_id, title, given? }` |
| `note.claimed` | Fleet publishes, Bridge reads | `NoteClaimed`, once a note, when a claim takes it or Fleet gives it away, to a Job it offered it or to one it started because those had all ended |
| `FeatureOfPath` (`get_features_of_path`) | Fleet writes, Bridge reads | Gains `jobs`, absent when empty: the `FeatureJob`s on the feature now, as `list_features` has them |

**New refusals**: `fleet.notes_no_feature` (422) for paths no feature owns, `fleet.notes_unnamed` (422) for a note with no id, `fleet.note_unknown` (404), `fleet.note_not_offered` (422), and `fleet.note_taken` (409), whose message names the Job that holds the note.
**A note sent to a feature's Jobs is written with `sent.sessionId` empty** and `sent.feature` its feature's title, until a claim names the Job; Fleet's `NoteRead` requires the field, so it is written empty and not left out.
**The store gains `note_claims`**, one row a note, so a claim survives a restart; it keeps the note as sent, the project and his words, so a note whose Jobs all ended starts a Job of its own; `20261127T1400Z-note_claims.table.sql`, additive.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
An older Fleet sends no `jobs`, which a newer Bridge reads as none, and so offers "Start a Job for <Feature>"; an older Fleet answers the new routes 404, which Bridge words as a send that failed.
**The event stream.** One new kind, small and rare: a note at most once. Not replayed on a resync; the note's file names the Job in `sent`.

## The Vitals page: `get_vitals`, `change_limit`, `vitals.changed`

Since 28 Nov 2026. `crates/ipc/src/vitals.rs`, `crates/fleet/src/vitals.rs`, `docs/concepts/vitals.md`.
**Additive only**: two operations, one route each, one event kind and the types they carry; nothing existing changes shape.
The protocol ID moves with `crates/ipc/src`, the operation files and the route table, and there is no number to take.

| Where | Side | Carries |
| --- | --- | --- |
| `get_vitals` (`GET /vitals?span=`) | Fleet writes, Bridge reads | `Vitals`: `readings`, each a `VitalsReading`, over `15m`, `1h`, `6h` or `24h`; `cores`, `memory_gb`; `limits`, the page's sixteen `Setting`s; `gate`, a `VitalsGate`; `changes`, each a `LimitChange`, newest first |
| `change_limit` (`POST /limits/change`) | Bridge or any Job writes, Fleet reads | `ChangeLimit` `{ key, value }` or `{ undo }`, answered with `LimitChanged` `{ change, limits }` |
| `vitals.changed` | Fleet writes, Bridge reads | `VitalsChanged` `{ reading?, gate, changes? }`, after each reading and each change |

**A figure the machine would not give is left out**, never sent as `null` or a zero, and so is every other optional field.
`LimitChange.by` is a `LimitChangedBy`, tagged `by`: `owner`, `job` with `session_id` and `title`, or `agent`.
`VitalsGate.short` is a `VitalsShort`, tagged `short`: `memory` with `level` and `at`, or `load` with `load`, `limit` and `window_minutes`.
**Both are `agent_access` `Yes`**, so both are tools at the door and acts of `armada job`: the owner's decision of 28 Nov 2026 that any Job may change a limit, logged with Undo.
**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.

## The machine by Job: `VitalsReading.by_job`

Since 4 Dec 2026. `crates/ipc/src/vitals.rs`, `crates/fleet/src/vitals.rs`, `docs/concepts/vitals.md`, *By Job*.
**Additive only**: fields on an existing type and the types they carry; no operation, route or event kind.
The protocol ID moves with `crates/ipc/src`, and there is no number to take.

| Where | Side | Carries |
| --- | --- | --- |
| `VitalsReading` (`get_vitals`, `vitals.changed`) | Fleet writes, Bridge reads | Gains `by_job`, absent when empty: each a `VitalsShare` `{ who, session_id?, title?, cores, memory_gb, doing? }`, each Job with a process up busiest first, then Fleet, then other apps |

`VitalsShare.who` is a `VitalsWho`, tagged `who` and flat beside the figures: `job` with `session_id` and `title`, `fleet`, or `other_apps`.
`doing` is a `VitalsDoing`: `cargo_check`, `cargo_build`, `tests`, `walk_build` or `agent`, absent while the Job is idle and for Fleet and other apps.
`VitalsReading` also gains `by_job_ms`, absent where the process table would not read, and `by_job_skipped`, absent unless true (4 Dec 2026).
`by_job_ms` is the whole milliseconds the per-Job pass took; `by_job_skipped` says it took longer than Fleet's 50 ms budget, so `by_job` is empty on that reading.
The store keeps both with `by_job`, in the same migration.
**Why.** An agent's own `cargo` read as bare cargo, so the page could not say which Job loads the Mac.
**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.

## The Vitals page's Cleanup: `clean_disk`

Since 30 Nov 2026. `crates/ipc/src/health.rs`, `crates/fleet/src/sweeping.rs`, `crates/ipc/operations/clean_disk.toml`.
**Additive only**: one operation, one route and one type; nothing existing changes shape.
The protocol ID moves with `crates/ipc/src`, the operation file and the route table, and there is no number to take.

| Where | Side | Carries |
| --- | --- | --- |
| `clean_disk` (`POST /disk/cleanup`, no body) | Bridge writes, Fleet answers | `DiskCleanup` `{ freed_bytes, free_after_bytes?, dead_files, folders_removed, at }`: the first served repository's volume gained `freed_bytes` (free after less free before, nought where it fell) and has `free_after_bytes` free now, absent where the volume would not answer; `dead_files` object files and `folders_removed` whole build folders went; `at` is RFC 3339 |

**It answers when it has finished**, which can be seconds: it reads the binaries of every build folder, then runs the sweep's pass under pressure whatever the free space, to the reclaim floor plus twenty gibibytes (`docs/concepts/fleet.md`, *reclaims build output*).
`agent_access` is `Bridge only`. Where Fleet is older the route answers 404.
**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.

## A restart says it is under way: `PreviewOffers.restarting`

Since 28 Nov 2026. `crates/ipc/src/preview.rs`, `crates/fleet/src/previewing.rs`.
**Additive only**: one field on an existing type; no operation, route, event kind or error.
The protocol ID moves with `crates/ipc/src`, and there is no number to take.

| Where | Side | Carries |
| --- | --- | --- |
| `PreviewOffers` (`get_preview_offers`, `GET /fleet/build/offers`) | Fleet writes, Bridge and Pocket read | Gains `restarting`, absent when false: a restart is under way, so every row says `in_build` false until it ends |

**Why.** No build is known while the Mac restarts, so every offer read as not in the preview the moment he pressed Refresh. Pocket now says Building on those rows.
**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves. Pocket reads an older Fleet's answer as no restart.

## A parent settles its children's asks: `with_parent`, `pass_up`, a start's `workflow` and `plan`

Since 1 Dec 2026. `crates/ipc/src/sessions.rs`, `crates/ipc/src/started_jobs.rs`, `crates/ipc/src/session_starts.rs`, `crates/fleet/src/started_jobs.rs`.
**Additive only**: fields on existing types, one variant of an existing enum and one error code; no operation, route or event kind.
The protocol ID moves with `crates/ipc/src` and the operation files, and there is no number to take.

| Where | Side | Carries |
| --- | --- | --- |
| `SessionRecord` | Fleet writes, Bridge and Pocket read | Gains `with_parent`, empty and absent by default: what a started Job asks that waits on the Job above it first, never in `waiting_for` |
| `StartedJob` (`list_started_sessions`, `command_started_sessions`) | Fleet writes, a Job reads | Gains `with_parent`, the same items |
| `StartedAct` (`command_started_sessions`) | A Job writes, Fleet reads | Gains `pass_up`: the item waits on the person on the Job's own row from then on; refused 422 `fleet.started_not_held` for one not held. `approve` also takes a plan item, `plan:<version>` |
| `StartAnotherSession`, `StartAnotherSessions` (`start_another_session`) | A Job writes, Fleet reads | Gain `workflow`, the workflow the Job starts on, and `plan`, a `RecordPlan` recorded for it and approved by the caller before its first turn |

**Why.** Children stopped at their plan step overnight waiting on his Approve, and asked him about their own brief; `docs/concepts/session/a-job-that-started-jobs.md`, *A child asks its parent first*.
**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves. Pocket and Bridge draw nothing of `with_parent`: an item there is not his.

## A project's first mate holds its Jobs' asks first: `with_first_mate`

Since 2 Dec 2026.
`crates/ipc/src/sessions.rs`, `crates/ipc/src/started_jobs.rs`, `crates/fleet/src/started_jobs.rs`, `crates/fleet/src/project_session/channel.rs`.
**Additive only**: a field on two existing types; no operation, route, event kind or error code.
The protocol ID moves with `crates/ipc/src` and the operation files, and there is no number to take.

| Where | Side | Carries |
| --- | --- | --- |
| `SessionRecord` | Fleet writes, Bridge and Pocket read | Gains `with_first_mate`, empty and absent by default: what a Job of a project whose first mate runs holds for that first mate first, never in `waiting_for` |
| `StartedJob` (`list_started_sessions`, `command_started_sessions`) | Fleet writes, a Job reads | Gains `with_first_mate`, the same items |

**Why.**
The first mate is the one channel a Job's asks, walks, previews and drafts go to, and what it drops reaches him by itself after 15 minutes.
`.armada/documents/first-mate.html`.

**Skew.**
The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
Pocket and Bridge draw nothing of `with_first_mate`: an item there is not his yet.

## A child's asks in its starter's queue, and a start apart: `NeedsYou.started`, `NeedsYouRow.from`, `apart`

Since 1 Dec 2026. `crates/ipc/src/needs_you.rs`, `crates/ipc/src/session_starts.rs`, `crates/fleet/src/session_host/needs_you.rs`, `crates/fleet/src/session_host/agent_starting.rs`.
**Additive only**: fields on existing types, two new types they name and one error code; no operation, route or event kind.
The protocol ID moves with `crates/ipc/src` and the operation files, and there is no number to take.

| Where | Side | Carries |
| --- | --- | --- |
| `NeedsYou` (`get_needs_you`) | Fleet writes, Bridge reads | Gains `started`, absent when empty: `StartedAsk` `{ from: StartedFrom { session_id, title }, item: WaitingItem }` for each open ask of every live Job below, after the Job's own, `item.order` following on and `item.why` Fleet's |
| `NeedsYouRow` | Fleet writes, Bridge reads | Gains `from`, a `StartedFrom`, absent on the Job's own rows: the Job below whose ask the row is, which answering and dismissing name |
| `StartAnotherSession`, `StartAnotherSessions` (`start_another_session`) | A Job writes, Fleet reads | Gain `apart`, absent when false: no `started_by` or `started_to` row is written, so the Job is below nobody. With `group`, 422 `fleet.agent_start_apart_group` |

**Why.** He answers a Job's asks one at a time in one card, and wanted the asks of the Jobs it started there too, after its own, unless he asked for a Job that is not its child; `docs/concepts/session/a-job-that-started-jobs.md`, *A child's asks in its starter's queue*.
**The record does not carry them.** `SessionRecord.waiting_for` stays the Job's own, so the Dock count, the marks, To review and Pocket's push count each ask once, and no record build reads the Jobs below.
A Bridge that draws the starter's card reads `get_needs_you` again when a Job below's `waiting_for` changes, since the starter's own record does not change with it.
**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves. An older reader ignores `started` and `from`.

## A first mate's record, and his Undo of an act in it: `list_first_mate_acts`, `undo_first_mate_act`

Since 2 Dec 2026.
`crates/ipc/src/first_mate.rs`, `crates/ipc/operations/list_first_mate_acts.toml`, `crates/ipc/operations/undo_first_mate_act.toml`, `crates/fleet/src/project_session/record.rs`, `crates/fleet/src/project_session/undo.rs`.
**Two operations and their types**: `FirstMateAct`, `FirstMateActs`, `UndoFirstMateAct` and `UndoChoice`; two error codes, 404 `fleet.no_such_first_mate_act` and 422 `fleet.first_mate_act_not_undone`.
The protocol ID moves with `crates/ipc/src` and the operation files, and there is no number to take.

| Where | Side | Carries |
| --- | --- | --- |
| `list_first_mate_acts` (`GET /projects/project/:project/first_mate/acts?since=`) | Bridge and the first mate read | `FirstMateActs` `{ acts }`, the oldest first, each `{ id, project, at, operation, job?, words, outcome, why?, undone_at? }`. The first mate reads its own project's only |
| `undo_first_mate_act` (`POST /projects/project/:project/first_mate/acts/:act/undo`) | Bridge writes, Fleet reads | `UndoFirstMateAct` `{ answer?, choice? }` and answers the `FirstMateAct` with `undone_at`. Listed in `THE_PERSONS_OWN`, and not offered to the first mate |

**Why.**
Fleet keeps every call the first mate makes that is not a read, so it can read what it did for a catch-up or a retro and he can undo one: Fleet reverses it or sends the Job his real answer.
`.armada/documents/first-mate.html`, *The record*.

**Skew.**
The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
Nothing in Bridge draws the record yet.

## A Job's start held for its first mate, and the building cap: `list_held_starts`, `settle_start`, `SessionHeld.to_first_mate`, `building_cap`

Since 3 Dec 2026.
`crates/ipc/src/first_mate.rs`, `crates/ipc/src/session_starts.rs`, `crates/ipc/operations/list_held_starts.toml`, `crates/ipc/operations/settle_start.toml`, `crates/fleet/src/project_session/starts.rs`.
**Two operations and their types**: `HeldStart`, `HeldStarts`, `HeldStartState`, `SettleStart`, `StartOutcome` and `StartToFirstMate`; three error codes, 404 `fleet.no_such_start`, 422 `fleet.start_refused` and 409 `fleet.start_settled`.
Two fields on existing types.
The protocol ID moves with `crates/ipc/src` and the operation files, and there is no number to take.

| Where | Side | Carries |
| --- | --- | --- |
| `SessionHeld` (`start_another_session`) | Fleet writes, a Job reads | Gains `to_first_mate`, absent where a Job was made: `StartToFirstMate` `{ start, said }`, the held start's id and what the Job is told. `session_id` is then blank |
| `FirstMateContract` (`get_first_mate`, `save_first_mate`) | Bridge writes, Fleet reads | Gains `building_cap`, absent for none: how many of the project's Jobs may build at once. A Job builds while its turn is working: one idle between turns, on an open pull request say, is not counted. 0 is refused 422 `fleet.first_mate_refused` |
| `list_held_starts` (`GET /projects/project/:project/first_mate/starts`) | Bridge and the first mate read | `HeldStarts` `{ starts }`, the oldest first, each `{ id, project, job, title, message, kind?, workflow?, held_at, state, outcome?, settled_at? }` |
| `settle_start` (`POST /projects/project/:project/first_mate/starts/:start/settle`) | The first mate writes, Fleet reads | `SettleStart` `{ outcome }`, a `StartOutcome` tagged by `kind`: `started` or `folded` with `session_id`, `filed` with `reference`, the `ask_id` `file_ask` answered, `queued`, `dropped` with `reason`. Answers the `HeldStart` |

**Why.**
Twenty Jobs started from notes compete for one Mac.
A start a Job asks for goes to its project's first mate, which folds it, starts it, queues it past the building cap against Vitals, or files it; one it leaves for 15 minutes starts as before.
`.armada/documents/first-mate.html`, *What goes first*.

**Skew.**
The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
Pocket and Bridge draw nothing of held starts or the cap yet.

## The first mate makes a lead: `start_lead`

Since 3 Dec 2026.
`crates/ipc/src/sub_projects.rs`, `crates/ipc/operations/start_lead.toml`, `crates/fleet/src/feature_library/sub_projects.rs`.
**One operation and its type**, `StartLead`, and one error code, 422 `fleet.sub_project_no_repository`.
The protocol ID moves with `crates/ipc/src` and the operation files, and there is no number to take.

| Where | Side | Carries |
| --- | --- | --- |
| `start_lead` (`POST /projects/project/:project/first_mate/leads`) | The first mate writes, Fleet reads | `StartLead` `{ goal, name?, manifest_id? }`. Answers the `SubProject` kept, `jobs` empty and `orchestrator` the lead |

**Why.**
A goal several Jobs land together becomes a lead, and only the first mate or his Promote makes one (the owner, 3 Dec 2026).
`first-mate-leads-and-plans.html`, *What each piece becomes*.

**Skew.**
The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
Bridge sends nothing new: a lead is drawn as a sub project already is.

## Bug reports go to Armada's first mate first: `list_notes`, `settle_note`, and `BugReport.settled`

Since 3 Dec 2026.
`crates/ipc/src/first_mate.rs`, `crates/ipc/src/bug_reports.rs`, `crates/ipc/operations/list_notes.toml`, `crates/ipc/operations/settle_note.toml`, `crates/fleet/src/project_session/notes.rs`.
**Two operations and their types**: `FirstMateNote`, `FirstMateNotes`, `NoteKind`, `NoteOutcome`, `NoteSettled` and `SettleNote`, and one optional field, `BugReport.settled`; three error codes, 404 `fleet.no_such_held_note`, 422 `fleet.note_not_yours` and 422 `fleet.note_settle_refused`.
The protocol ID moves with `crates/ipc/src` and the operation files, and there is no number to take.

| Where | Side | Carries |
| --- | --- | --- |
| `list_notes` (`GET /first_mate/notes`) | The first mate reads, Bridge reads | `FirstMateNotes` `{ notes }`, the oldest first, each `{ id, kind, title, words, session_id, job_title, project?, held_at, lapsed_at?, settled? }`: for the first mate on the call, the notes still held for it; for Bridge, every note ever held, settled ones too, an annotation by its own id |
| `settle_note` (`POST /first_mate/notes/:note/settle`) | The first mate writes, Fleet reads | `SettleNote` `{ outcome }`, `NoteOutcome` tagged by `kind`: `job` `{ session_id }`, `issue` `{ reference }`, `held`, `dropped` `{ reason }`, `merged_into` `{ note }`. Answers the `FirstMateNote` with `settled` |
| `BugReport.settled` on `list_bug_reports` and `bug_reports.changed` | Fleet writes, Bridge reads | `NoteSettled` `{ outcome, at, by }`, absent until the first mate settled the report. A report still held for a first mate that runs is left out of the list |

**Why.**
Notes about Armada left from any project went straight to him.
Armada's first mate, the first mate of a project that holds Armada's own repository, now sorts a bug report first, and what it did stays on the report so Bridge can show it.
**Nothing waits on it alone**: with it off, or past fifteen minutes unsettled, a report is his as before.
One held while it ran is his on the next tick once it stops running.
`.armada/documents/first-mate-leads-and-plans.html`, *Notes, bugs and the Job cap*.

**Skew.**
The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
His notes on a screen of Armada wait the same way, as `NoteKind` `annotation`, in place of the Job `send_notes_to_features` would start and the ask Fleet would file for one left unsent.
Bridge reads what was done with an annotation from `list_notes`, matching each to its `.armada/annotations/<id>.json` by `id`.
An older reader ignores `settled`.
Nothing in Bridge draws it yet.

## A note made on his other Mac reaches the home Mac's first mate: `hold_note`, `note_back`, `FirstMateNote.mac`, `NoteSettled.mac`

Since 3 Dec 2026.
`crates/ipc/src/mac_acts.rs`, `crates/ipc/src/first_mate.rs`, `crates/fleet/src/project_session/notes_across.rs`.
**Two `JobAct` kinds and their types**: `hold_note` with `NoteFromMac` answered by `NoteTaken`, and `note_back` with `NoteBack`; three optional fields, `FirstMateNote.mac`, `FirstMateNote.from_mac` and `NoteSettled.mac`.
The protocol ID moves with `crates/ipc/src`, and there is no number to take.

| Where | Side | Carries |
| --- | --- | --- |
| `hold_note` on `/other_mac/act` | The Mac a note was made on writes, the Mac holding its shared project reads | `NoteFromMac` `{ id, kind, project, title, words, session_id, job_title, held_at }`, answered `NoteTaken` `{ taken }` |
| `note_back` on `/other_mac/act` | The holding Mac writes, the Mac the note was made on reads | `NoteBack` `{ id, settled?, lapsed_at? }`, answered 204 |
| `FirstMateNote.mac`, `FirstMateNote.from_mac` on `list_notes` | Fleet writes, Bridge and the first mate read | The Mac a note went to, on the Mac it was made on; the Mac it was made on, on the Mac whose first mate holds it |
| `NoteSettled.mac` on `list_notes`, `list_bug_reports` and `bug_reports.changed` | Fleet writes, Bridge reads | The Mac whose first mate settled it, where that was another |

**Why.**
He reports a bug or leaves a note on one Mac, and the first mate of the shared project runs on the Mac that holds it (*Two Macs*, 3 Dec).
`docs/practices/protocol/his-other-macs-fleets-half.md`, *Notes for the first mate*.

**Skew.**
The link is frozen between builds, so neither act crosses until both Macs update.
A Mac that cannot read `hold_note` refuses it, and the sending Mac takes the direct way.
An older reader ignores the three fields.

## A first mate's reading of a Job's ask: `read_item`, `WaitingItem.first_mate`

Since 3 Dec 2026.
`crates/ipc/src/sessions.rs`, `crates/ipc/src/first_mate.rs`, `crates/ipc/operations/read_item.toml`, `crates/fleet/src/project_session/item_reading.rs`.
**One operation and its types**: `ReadItem` and `FirstMateReading`, and one optional field, `WaitingItem.first_mate`; three error codes, 404 `fleet.item_reading_elsewhere`, 422 `fleet.item_reading_closed` and 422 `fleet.item_reading_refused`, and it reuses 422 `fleet.session_waiting_job`.
The protocol ID moves with `crates/ipc/src` and the operation files, and there is no number to take.

| Where | Side | Carries |
| --- | --- | --- |
| `read_item` (`POST /projects/project/:project/first_mate/items/read`) | The first mate writes, Fleet reads | `ReadItem` `{ session_id, item, read?, about_jobs?, area? }`, at least one of the three. Answers the Job's `SessionRecord` and publishes `session.changed`. A second one on the same ask replaces the first |
| `WaitingItem.first_mate` on `SessionRecord.waiting_for`, `with_parent` and `with_first_mate` | Fleet writes, Bridge and Pocket read | `FirstMateReading` `{ read?, about_jobs?, area?, at }`, absent where the first mate gave none. Present only on an open ask, never on `closed` |

**Why.**
The first mate gets no Job acts, so it could not read a Job's ask through `waiting_for`; its read now sits beside the Job's own.
`.armada/documents/first-mate.html`, *What goes first*.

**Skew.**
The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
An older reader ignores `first_mate`.
Nothing in Bridge draws it yet.

## A lead's start stays the lead's: `StartOutcome::Allowed`, and `fleet.places_of_a_lead`

Since 3 Dec 2026.
`crates/ipc/src/first_mate.rs`, `crates/ipc/operations/settle_start.toml`, `crates/ipc/operations/change_places.toml`, `crates/fleet/src/project_session/starts.rs`, `crates/fleet/src/session_host/started_places.rs`.
**One variant and one error code**: `StartOutcome` gains `allowed`, and `change_places` refuses a lead's agent 422 `fleet.places_of_a_lead`.
The protocol ID moves with `crates/ipc/src` and the operation files, and there is no number to take.

| Where | Side | Carries |
| --- | --- | --- |
| `settle_start` | The first mate writes, Fleet reads | `{"kind":"allowed"}`: Fleet starts the start at once in the asking Job's name, so the Job made is that Job's own |
| `change_places` | A Job's agent writes, Fleet reads | Refused to a lead's own agent: a lead runs two of its Jobs at once, and only the person changes its number |

**Why.**
A lead's starts go through the first mate like any Job's, and a Job the first mate started itself would be the first mate's, not the lead's, so its asks would skip the lead.
`first-mate-leads-and-plans.html`, *Order of building*, step 2.

**Skew.**
The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
Bridge draws no held start yet.

## A first mate past its cap, his reminders, and held starts in its record: `past_cap_since`, `for_him`, `FirstMateAct.detail`

Since 3 Dec 2026.
`crates/ipc/src/first_mate.rs`, `crates/ipc/operations/get_first_mate.toml`, `crates/ipc/operations/set_reminder.toml`, `crates/ipc/operations/list_first_mate_acts.toml`, `crates/ipc/operations/undo_first_mate_act.toml`, `crates/fleet/src/project_session/wakes.rs`, `crates/fleet/src/project_session/record.rs`, `crates/fleet/src/project_session/undo.rs`.
**No new operation**: four optional fields on existing types, and Undo of three more acts, refused with the existing 422 `fleet.first_mate_act_not_undone`.
The protocol ID moves with `crates/ipc/src` and the operation files, and there is no number to take.

| Where | Side | Carries |
| --- | --- | --- |
| `FirstMateContract.past_cap_since` (`get_first_mate`) | Fleet writes, Bridge reads | RFC 3339, since when the first mate is past `daily_tokens` today. Absent under the cap or with none. Held in memory, so after a restart it reads from the first tick that finds it past. Ignored on a save |
| `SetReminder.for_him`, `FirstMateReminder.for_him` (`set_reminder`, `list_reminders`) | The first mate writes, Bridge reads | True where he asked for the reminder, absent for a wake the first mate set for itself |
| `FirstMateAct.detail` (`list_first_mate_acts`) | Fleet writes, Bridge and the first mate read | The kind of act: a `settle_start`'s outcome `kind` (`started`, `folded`, `filed`, `queued`, `allowed`, `dropped`), a `set_reminder`'s `at` or `daily_at`, `dropped` for `drop_reminder`, a `command_started_sessions` act. A `settle_start` keeps `job` as the asking Job and `words` as the start's title, `Queued past the cap of 2, <title>` where it was queued at the cap |
| `undo_first_mate_act` on a `settle_start` | Bridge writes, Fleet reads | `folded`, `dropped` and `queued` hold the start for the first mate again and tell it once. `started` and `filed` stay refused |

**Why.**
Bridge's first mate page shows the daily cap reached and since when, tells his reminders from the first mate's own wakes, and draws a held start's settle in the record with the Job that asked.
`.armada/documents/first-mate.html`, *The record*.

**Skew.**
The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
An older reader ignores the new fields.

## The home Mac's first mate on his other Mac: `Project.first_mate`

Since 3 Dec 2026.
`crates/ipc/src/projects.rs`, `crates/fleet/src/share.rs`, `crates/fleet/src/project_session/contract.rs`.
**One optional field**, `Project.first_mate`, and no operation.
The protocol ID moves with `crates/ipc/src`, and there is no number to take.

| Where | Side | Carries |
| --- | --- | --- |
| `Project.first_mate` on a copy (`list_projects`, `projects.changed`, `share_projects`) | Fleet writes, Fleet and Bridge read | `FirstMateContract`, the contract the Mac holding the project keeps for it, where one is saved. Absent on this Mac's own projects |
| `get_first_mate` on a copy | Bridge calls | Answers the contract the copy carries, or a default one where the holding Mac saved none |

**Why.**
The first mate of a shared project runs on the Mac that holds it, and its row already crosses with the project's Jobs, its items with it.
The other Mac now reads its contract too, so the pinned row there names and switches it as on the home Mac.
A save on the home Mac sends the projects again, so the copy keeps step.
`.armada/documents/first-mate.html`, *Two Macs*.

**Skew.**
The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
An older Fleet holding the copy ignores `first_mate`, and its `get_first_mate` answers a default contract for the copy as before.

## The home Mac's first mate changed from his other Mac: `save_first_mate` on a copy, `share_first_mate_acts`, `undo_first_mate_act_from_mac`

Since 3 Dec 2026.
`crates/ipc/src/projects.rs`, `crates/ipc/src/first_mate.rs`, `crates/ipc/operations/share_first_mate_acts.toml`, `crates/ipc/operations/undo_first_mate_act_from_mac.toml`, `crates/fleet/src/project_session/contract.rs`, `crates/fleet/src/project_session/record.rs`, `crates/fleet/src/project_session/undo.rs`, `crates/pocket/src/mac_link.rs`.
**Two operations, one `ProjectAct` kind and one type**: `share_first_mate_acts`, `undo_first_mate_act_from_mac`, `ProjectAct::SaveFirstMate` and `FirstMateUndoFromMac`.
The protocol ID moves with `crates/ipc/src` and the operation files, and there is no number to take.

| Where | Side | Carries |
| --- | --- | --- |
| `save_first_mate` on a copy | Bridge calls | Sent to the Mac that holds the project as `project_act_from_mac` `save_first_mate { project, contract }`, queued while it cannot be reached and shown on the copy at once. A contract that would not keep is refused here first. Answers the contract as the copy shows it |
| `list_first_mate_acts` on a copy | Bridge calls | Read from the Mac that holds the project through the link, as `share_first_mate_acts` there, each time. Kept nowhere here |
| `undo_first_mate_act` on a copy | Bridge calls | Sent to the Mac that holds the project at once, as `undo_first_mate_act_from_mac` there. **Never queued**: where it cannot be reached, 500 `fleet.other_mac_unreachable`, "<name> can't be reached, so nothing was undone." |

**Why.**
The first mate of a shared project runs on the Mac that holds it, and he settled on 3 Dec that its contract, Record and Undo work from either Mac.
A contract save queues as an edit of the copy does, since it cannot go stale; an Undo can, so the lead ruled it is said and not held.
`.armada/documents/first-mate.html`, *Two Macs*.

**Skew.**
The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
An older holding Mac refuses the `save_first_mate` act as unreadable, and a 404 for the two new routes, which the other Mac passes on.

## A first mate's answers stay small: `get_vitals?summary=`, `list_issues?state=&q=&limit=`, `IssueList.left_out`, `ItemRead`

Since 3 Dec 2026.
`crates/ipc/src/issues.rs`, `crates/ipc/src/first_mate.rs`, `crates/ipc/src/door.rs`, `crates/ipc/operations/get_vitals.toml`, `crates/ipc/operations/list_issues.toml`, `crates/ipc/operations/list_first_mate_acts.toml`, `crates/ipc/operations/read_item.toml`, `crates/api/src/limiting.rs`, `crates/api/src/issues.rs`, `crates/fleet/src/project_session/defaults.rs`.
**Four query parameters, one optional field and one type**: `summary` on `get_vitals`, `state`, `q` and `limit` on `list_issues`, `IssueList.left_out`, and `ItemRead`, which replaces `read_item`'s answer.
The protocol ID moves with `crates/ipc/src` and the operation files, and there is no number to take.

| Where | Side | Carries |
| --- | --- | --- |
| `get_vitals` (`GET /vitals?span=&summary=`) | Bridge, a Job and the first mate read | `summary=true` answers `Vitals` with `readings` the newest alone and `limits` and `changes` empty. Absent is `false`, every reading as before |
| `list_issues` (`GET /issues/:repository?state=&q=&limit=`) | Bridge and the first mate read | `state` (`open` or `closed`), `q` (words in the reference, title, excerpt or a label, any case) and `limit` narrow the answer, never what Fleet holds. Each absent narrows nothing |
| `IssueList.left_out` on `list_issues` | Fleet writes, Bridge and the first mate read | How many more issues matched past `limit`. Absent where none were left out, and on `search_issues` |
| `read_item` (`POST /projects/project/:project/first_mate/items/read`) | The first mate writes, Fleet reads | Answers `ItemRead` `{ session_id, item, reading }`, `reading` the `FirstMateReading` kept, in place of the Job's `SessionRecord`. `session.changed` still carries the whole row |
| The first mate's calls through the door | Fleet fills in | Where it names nothing narrower: `summary=true` on `get_vitals`, `state=open&limit=30` on `list_issues`, and `since` today's local midnight on `list_first_mate_acts`. What it named stands |

**Why.**
An answer past 64 KB is cut at the door, and the first mate handed a subagent each cut one to read whole: `get_vitals` over 15 minutes answered 97 KB, `list_first_mate_acts` 66 KB, `read_item` the Job's 74 KB row and `list_issues` 326 KB.
The defaults are filled into the first mate's call at the door (`Admitting::call_resolved`), so Bridge's and a Job's calls answer as before.

**Skew.**
The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
**`read_item`'s answer is not additive**: it was the Job's `SessionRecord` and is now `ItemRead`.
Its only reader is the first mate, through the door, which reads it as JSON; Bridge and Pocket never call it.
An older reader of `list_issues` ignores `left_out`, and an older Fleet ignores the new query parameters and answers the whole list.

## A pushed commit checked in the Check bay: notice `check_bay`

Since 3 Dec 2026.
`crates/ipc/src/notices.rs`, `crates/fleet/src/check_bay.rs`.
**One notice word**: no operation, route, event kind, field or error.
The protocol ID moves with `crates/ipc/src`, and there is no number to take.

| Where | Side | Carries |
| --- | --- | --- |
| Notice `check_bay` (thread rows, `set_notice_mute`) | Fleet writes, Bridge and Pocket read | `Check bay passed at <sha> on <branch>, <time> after the push.`, or `Check bay failed at <sha> on <branch>, <time> after the push:` with one line `- <path>:<line>: <message>` for each error, ten at most and the rest counted, or the last lines of a command that named no error with a file and line; ` on <branch>` is left out where the push named no branch |

**Why.**
While `features.checkBay` is on, a Job builds nothing in its own slot, so the bay's verdict is how it learns whether its commit compiles.
`concepts/manifest.md`, *The Check bay*.

**Skew.**
The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
A thread row carries the word as text, so an older reader keeps the row; an older Fleet refuses `set_notice_mute` for the word.

## The tests a car runs on the train: `OfferPreview.tests`

Since 4 Dec 2026.
`crates/ipc/src/preview.rs`, `crates/ipc/operations/offer_preview.toml`, `crates/fleet/src/session_host/preview_acts.rs`, `crates/store/migrations/20261204T0900Z-build_notes.lane.sql`.
**One optional field and one error code**: `OfferPreview.tests`, and 422 `fleet.preview_tests_invalid`.
The protocol ID moves with `crates/ipc/src` and the operation files, and there is no number to take.

| Where | Side | Carries |
| --- | --- | --- |
| `OfferPreview.tests` (`offer_preview`) | A Job writes, Fleet reads | The test names the train's test lane runs for the car, as `armada check test` takes them, at most 50. Absent on a first offer is the test map's suggestion, absent on a re-offer keeps the list chosen, and an empty list runs none |

**Why.**
The owner ruled that the test map suggests, the Job decides, and a dropped suggestion is noted on the car.
`concepts/fleet.md`, *The train*.

**Skew.**
The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
An older Fleet ignores `tests`.

## A car's test lane, and the landing waits for it: `BuildNote.lane`, `ThreadReadyToTry.lane`

Since 4 Dec 2026.
`crates/ipc/src/preview.rs`, `crates/ipc/operations/get_build_notes.toml`, `crates/ipc/operations/answer_ready_to_try.toml`, `crates/ipc/operations/keep_fleet_build.toml`, `crates/fleet/src/train_lane.rs`, `crates/fleet/src/build_noting.rs`, `crates/fleet/src/building.rs`.
**Two optional fields and two types**: `BuildNote.lane` and `ThreadReadyToTry.lane`, each a `TrainLane` `{ state, failed?, dropped? }` with `LaneState`.
An earlier cut of this change also refused `looks_good` with 409 `fleet.ready_to_try_tests_not_passed`; the owner ruled on 4 Dec 2026 that his approval is kept at once and only the landing waits, so the code is gone.
The protocol ID moves with `crates/ipc/src` and the operation files, and there is no number to take.

| Where | Side | Carries |
| --- | --- | --- |
| `BuildNote.lane` (`get_build_notes`, `build_notes.changed`), `ThreadReadyToTry.lane` (a Ready to try card in the thread) | Fleet writes, Bridge and Pocket read | Where the car stands in the test lane at the note's tip: `state` `waiting`, `running`, `passed` or `failed`, `failed` the tests that failed, `dropped` the suggested tests the Job left out. Absent while the train is off and on a card tried in the Job's slot. A tip the lane has not seen reads `waiting` |
| `answer_ready_to_try` `looks_good` | Bridge writes, Fleet reads | No refusal: his verdict and approval are kept at once. While the train runs and the car's lane at that tip is not `passed`, the Job is told it lands once the tests pass, and the lane's pass tells it to land |
| `keep_fleet_build` | Bridge writes, Fleet reads | No new field: while the train runs, a branch whose lane at the tip the running build holds is not `passed` is kept all the same, with its note taking his `good` verdict, and its Job is told it lands once the tests pass |

**Why.**
The owner ruled that the tests have their own lane and gate landing, not his approval.
A later Job draws the lane on the card from `lane`.
`concepts/fleet.md`, *The train*.

**Skew.**
The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
An older reader ignores `lane`.

## A car switched off the train: `switch_off_car`

Since 4 Dec 2026.
`crates/ipc/src/preview.rs`, `crates/ipc/operations/switch_off_car.toml`, `crates/api/src/building.rs`, `crates/api/src/callers.rs`, `crates/fleet/src/session_host/preview_acts.rs`.
**One operation, two types and one error code**: `switch_off_car` (`POST /fleet/build/train/switch_off`), `SwitchOffCar` and `CarSwitchedOff`, and 404 `fleet.train_car_unknown`.
The protocol ID moves with `crates/ipc/src`, the operation files and the route table, and there is no number to take.

| Where | Side | Carries |
| --- | --- | --- |
| `switch_off_car` | Bridge writes, Fleet reads | `SwitchOffCar { branch }`, answered `CarSwitchedOff { branch, session_id }`. The offer is withdrawn as the Job's `withdraw_preview` withdraws it, its tips kept withdrawn so the next build leaves it out, and its Job told `The owner switched <branch> off the train, so the next build leaves it out.` 404 `fleet.train_car_unknown` where the train is off or no Job offers the branch. A Job's call is 403 `api.the_persons_own` |

**Why.**
The owner takes a car off the train without asking its Job to withdraw it.
`concepts/fleet.md`, *The train*.

**Skew.**
The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
Nothing in Bridge calls it yet.

## One Job for several retro items: `start_lessons_session`

Since 4 Dec 2026.
`crates/ipc/src/retro_session.rs`, `crates/ipc/operations/start_lessons_session.toml`, `crates/fleet/src/retro/lessons.rs`, `crates/fleet-retro/src/starting.rs`.
**One operation, two types and three error codes**: `POST /lessons/session`, `StartLessonsSession { lesson_ids }` and `LessonsSessionStarted { lessons, session_id, brief, send_failed? }`, and 422 `fleet.lessons_none_named`, `fleet.lessons_not_open` and `fleet.lessons_in_two_repositories`.
The protocol ID moves with `crates/ipc/src` and the operation files, and there is no number to take.

| Where | Side | Carries |
| --- | --- | --- |
| `start_lessons_session` | Bridge writes, Fleet reads | The ids of the open items one Job takes, in the order its brief lists them. Answered with each item `agreed` and its `session_proposed` the one Job, and the brief sent as that Job's first message. Pressed again on items that stand with one Job, it answers with that Job and starts nothing |

Added on the same day, before it landed: `LessonsSessionStarted.filed`, a list of `LessonFiled { lesson_id, how, issue?, why? }` with `FiledHow` `filing`, `filed`, `added` or `refused`, and `RetroItem.for_cleanup` and `RetroItem.cleanup_filing`.
Where the items' repository keeps a cleanup queue the press is answered at once with each item `filing`, starts no Job, and leaves `session_id` and `brief` empty; each item's `cleanup_filing` on the retro read says where it lands.

**Why.**
The owner ruled that his retro items tick and one press gives them all to one Job, with Resolve alone kept for one item.
`concepts/retro.md`, *Agree and disagree*.
He then ruled that ticked items go to the project's Cleanup Job through beads where the repository keeps a queue.

**Skew.**
The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.

## His message sent now: `send_now`, and `queued` behind any running turn

Since 5 Dec 2026.
`crates/ipc/src/hosted_sessions.rs`, `crates/ipc/src/mac_acts.rs`, `crates/ipc/operations/send_now.toml`, `crates/api/src/hosted_sessions.rs`, `crates/fleet/src/session_host/sending_now.rs`.
**One operation, one type and one act across Macs**: `send_now` (`POST /sessions/send_now`), `SendNow { session_id }`, answered with the `SessionRecord`, and `JobAct::SendNow`.
The protocol ID moves with `crates/ipc/src`, the operation files and the route table, and there is no number to take.

| Where | Side | Carries |
| --- | --- | --- |
| `send_now` | Bridge writes, Fleet reads | Fleet writes the agent's interrupt control line where a turn has begun and a message of his is `queued` behind it. The turn ends as any turn ends, and the words already on the agent's input are the next turn. The process and its background work keep running. With no turn running, or nothing of his queued, nothing is written and the record is answered |
| `SessionRow::Message.queued` | Fleet writes, Bridge reads | Now set on any message of his written while a turn has begun, not only behind a foreground subagent. Cleared at the round of tool results that hands it over where the agent reads words mid-turn, and at the turn's end where it does not |

**Why.**
The owner had no way to make a message sent mid-turn land at once, as Esc then typing does in the CLI.
`concepts/session.md`, *Send now*.

**Skew.**
The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.

## Whose an event is, for a scoped count: `get_events_since?manifest_id=`, and the door naming no Manifest

Since 6 Dec 2026.
`crates/ipc/src/event.rs`, `crates/api/src/stream.rs`, `crates/fleet/src/scoping.rs`.
**One type and one refusal**: `EventReach` (`Machine`, `Manifest`, `Session`, `Unsaid`), read by `Event::reach`, and 422 `fleet.unacceptable_proposal` for a door call that names no Manifest.
The protocol ID moves with `crates/ipc/src`, and there is no number to take.

A count scoped to one repository keeps the events about its Manifest and the machine's, and leaves out the rest.
**A kind is the machine's only where `Event::reach` declares it**, so a kind added later is left out of a scoped count until its body names a Manifest or it is declared.
A body names its Manifest at its top level as `manifest_id`, or inside the one record it carries whole.
A kind whose `manifest_id` is optional is left out where it is absent.

| Reach | Kinds |
| --- | --- |
| Its Manifest, at the top level | `server.starting`, `server.serving`, `server.exited`, `app_run.changed`, `studio.changed`, `studio.deleted`, `studio.job_acted`, `operator.words_sent`, `session.changed`, `autopilot.changed`, `keep_drafts.changed`, `act.failed` |
| Its Manifest, inside the record | `review_run.changed` (`run`), `review_walk.changed` (`walk`), `timeline.appended` (`event`) |
| The machine's, counted for every repository | `mods.changed`, `settings.changed`, `vitals.changed`, `plan_usage.changed`, `model_downshift.changed`, `kit.changed`, `home_layout.changed`, `agent_sign_in.changed`, `harness_setup.changed` |
| Every repository's, whole | `repositories.changed`, `merge_lines.changed`, `merge_line_view.changed`, `write_clashes.changed`, `preview_offers.changed`, `build_notes.changed`, `calls.changed`, `autopilot.decisions_changed`, `projects.changed`, `queued.changed`, `bug_reports.changed`, `fleet_asks.changed` |
| One Job's, named by `session_id` alone, counted for the Manifest its `session.changed` names | `session.aside`, `session.story`, `session.row`, `session.subagent`, `session.removed`, `session.for_you`, `job_map.changed`, `graphs.changed`, `terminal.opened`, `terminal.exited`, `terminal.shown`, `browser.request`, `browser.ask_answered`, `watches.changed`, `job_lifecycles.changed`, `job_thread.tail`, `job_thread.changed`, `note.claimed` |
| A repository's, named by a path or a project | `manifest.reread` (`path`), `checkout_run.finished`, `review_lists.changed` (`project`), `librarian.step` (`project`) |

The Broadcaster keeps each Job's Manifest from its last `session.changed`, and reads it when it counts, so a Job's events from before its first `session.changed` since Fleet started are counted once that arrives.
A Job with no `session.changed` since Fleet started is counted for no repository.
`armada-fm4j`.
The "every repository's" and "named by a path or a project" rows are left out of every scoped count.
A count without `manifest_id`, which is Bridge's, counts every kind.

The door refuses a handshake or a call that names no Manifest, where it had answered inside the first repository served.
The refusal says the door was called without `?manifest_id=`, names the Manifests served, and points a root with no `armada.yml` at `?without_manifest=true`.
`ping` and `tools/list` are answered as before.

**Why.**
A session counted another repository's activity in its own window, and a client that named no Manifest was quietly given the first repository's answers.
`armada-1026`.

**Skew.**
The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
`armada mcp` names its Manifest on every call, so no shipped client is refused.

## Keys a Manifest holds that Fleet does not read: `ManifestReading.ignored`

Since 6 Dec 2026.
`crates/ipc/src/reading.rs`, `crates/ipc/operations/get_manifest_reading.toml`, `crates/config/src/live.rs`, `crates/armada/src/watching.rs`.
**One optional field on an existing type**: `ManifestReading.ignored`.
The protocol ID moves with `crates/ipc/src` and the operation files, and there is no number to take.

| Where | Side | Carries |
| --- | --- | --- |
| `ManifestReading.ignored` (`get_manifest_reading`, `manifest.reread`) | Fleet writes, Bridge and Jobs read | The top-level keys of `armada.yml` this build does not read, as the file spells them. The rest of the file is adopted. Absent where there are none, and on a refused read |

**Why.**
An unknown key was said only on the daemon's console, which nobody reading the Manifest's state through Fleet sees (armada-ei7y).

**Skew.**
The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
An older reader ignores `ignored`.

## The plan a started Job asks its starter to approve: `StartedJob.plan`

Since 7 Dec 2026.
`crates/ipc/src/started_jobs.rs`.
**Additive only**: a field on an existing type; no operation, route, event kind or error code.
The protocol ID moves with `crates/ipc/src` and the operation files, and there is no number to take.

| Where | Side | Carries |
| --- | --- | --- |
| `StartedJob.plan` (`list_started_sessions`, `command_started_sessions`) | Fleet writes, a Job reads | The `SessionPlan` the Job asks the Job above it, or its first mate, to approve, while `with_parent` or `with_first_mate` holds that `plan:<version>` ask. Absent otherwise |

**Why.**
A parent asked to approve a child's plan had nothing to read it from: `get_artifact` holds no plan, and it messaged the child to paste it, a round trip per approval (armada-0weu).

**Skew.**
The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
An older reader ignores `plan`.

## A restart in a Job's thread: `SessionRow::Restart`

Since 10 Dec 2026.
`crates/ipc/src/hosted_sessions.rs`.
**Additive only**: a variant on an existing tagged enum; no operation, route, event kind or error code.
The protocol ID moves with `crates/ipc/src`, and there is no number to take.

| Where | Side | Carries |
| --- | --- | --- |
| `SessionRow::Restart` (`kind: "restart"`, `session.row`, `get_session`) | Fleet writes, Bridge reads | `{ id, at, stopped_after? }`. Without `stopped_after`, Fleet started the Job's process again after it ended in a turn. With it, Fleet stopped after that many restarts inside five minutes |

**Why.**
A death in a turn wrote a Fleet note, a Fleet message and a repair's notes, four rows for one event, and the message's words were meant for the agent alone.
The continue Fleet sends is kept by this row in its place, as `told_news_by_fleet_as` keeps any row, so the agent reads the words and the thread shows one quiet line ([What a restart does to a job](../concepts/session/a-job-fleet-hosts.md)).

**Skew.**
The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
