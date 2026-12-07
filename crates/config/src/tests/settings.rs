//! The settings table: every entry sound, every typed handle naming an entry
//! of its own kind, a document refused whole on its first fault, and a value
//! resolved variable first, file second, default last.

use std::collections::BTreeMap;
use std::time::Duration;

use store::settings_file::{SettingValue, SettingsDocument};

use crate::settings::{
    self as s, checked, entries, entry, Env, Key, Kind, Resolved, Shipped, Supplied,
};

fn supplied() -> Supplied {
    let prompts = s::prompt_keys().fold(Supplied::new(), |supplied, key| {
        supplied.words(key, "a prompt")
    });
    prompts
        .integer(s::CHECKS_AT_ONCE, 4)
        .words(s::HARNESS_AGENT, "the-cli")
        .words(s::HARNESS_BINARY_PATH, "the-cli")
        .list(s::MODELS_ROSTER, &["big", "middle", "small"])
        .words(s::MODELS_DEFAULT, "big")
        .words(s::MODELS_SESSION, "big")
        .words(s::MODELS_REVIEW, "big")
        .words(s::MODELS_REVIEW_HARNESS, "the-cli")
        .words(s::MODELS_JUDGE_HARNESS, "the-cli")
        .words(s::MODELS_JUDGE, "small")
        .words(s::MODELS_PROPOSER, "small")
        .words(s::MODELS_RETRO, "middle")
        .words(s::MODELS_SECOND_OPINION, "middle")
        .words(s::MODELS_DISPUTE, "small")
        .words(s::MODELS_TEST_MAP, "small")
        .words(s::MODELS_ACCOUNT, "small")
        .words(s::PLAN_DOWNSHIFT_TO, "middle")
        .harnesses(&["the-cli"])
}

fn document(pairs: &[(&str, SettingValue)]) -> SettingsDocument {
    pairs
        .iter()
        .map(|(key, value)| (key.to_string(), value.clone()))
        .collect()
}

fn refusal(pairs: &[(&str, SettingValue)]) -> (Option<String>, String) {
    let refused = checked(&document(pairs), &supplied(), &Env::none()).expect_err("refused");
    (refused.key, refused.reason)
}

#[test]
fn every_entry_is_named_once_in_its_section_and_ships_a_value_of_its_kind() {
    let mut seen = BTreeMap::new();
    for entry in entries() {
        assert!(
            seen.insert(entry.key, ()).is_none(),
            "`{}` twice",
            entry.key
        );
        let (prefix, rest) = entry.key.split_once('.').expect("dotted");
        assert!(
            rest.starts_with(|c: char| c.is_ascii_lowercase()),
            "{}",
            entry.key
        );
        assert!(!rest.contains(['.', '_', '-']), "camelCase: {}", entry.key);
        // A prompt's prefix names its group, Prompts; its section is the
        // family's sub-heading under it.
        let heading = match entry.section {
            s::Section::Prompt(_) => entry.section.group().title(),
            _ => entry.section.title(),
        };
        assert!(
            heading
                .to_lowercase()
                .starts_with(&prefix[..prefix.len().min(5)]),
            "`{}` drawn under {}",
            entry.key,
            entry.section.title()
        );
        // A setting drawn with no sentence names itself in its control's tooltip instead.
        assert!(
            (!entry.description.is_empty() || entry.tip.is_some_and(|tip| !tip.is_empty() && tip != entry.title))
                && !entry.title.is_empty(),
            "{}",
            entry.key
        );
        let fits = match (entry.kind, entry.shipped) {
            (_, Shipped::Supplied) => true,
            (Kind::Integer { min, max, .. }, Shipped::Integer(n)) => (min..=max).contains(&n),
            (Kind::Seconds { min, max }, Shipped::Seconds(n)) => (min..=max).contains(&n),
            (Kind::Boolean, Shipped::Boolean(_)) => true,
            (Kind::Choice(_), Shipped::Text(_))
            | (Kind::Text | Kind::Prompt(_), Shipped::Text(_)) => true,
            (Kind::TextList, Shipped::TextList(items)) => !items.is_empty(),
            (Kind::Json, Shipped::Nothing) => true,
            _ => false,
        };
        assert!(
            fits,
            "`{}` ships {:?} as {:?}",
            entry.key, entry.shipped, entry.kind
        );
    }
    assert!(
        supplied().missing().is_empty(),
        "{:?}",
        supplied().missing()
    );
}

#[test]
fn every_row_an_entry_realises_is_in_the_design_registry() {
    let registry = include_str!("../../settings.toml");
    for entry in entries() {
        if let Some(row) = entry.row {
            assert!(
                registry.contains(&format!("[settings.{row}]")),
                "`{}` names `{row}`",
                entry.key
            );
        }
    }
}

/// A handle that named no entry, or one of another kind, would read a default
/// of nothing. Each is listed here once, beside the kind it must be.
#[test]
fn every_handle_names_an_entry_of_its_kind() {
    let kinds = |key: &str| entry(key).map(|found| found.kind).expect(key);
    for key in [
        s::LIBRARIAN_MODEL_SHARE,
        s::LIBRARIAN_ASK_SHARE,
        s::DRONES_AT_ONCE,
        s::CHECKS_AT_ONCE,
        s::MEMORY_PRESSURE_LEVEL,
        s::CHECKS_WHILE_SHORT,
        s::CHECK_START_SPACING_SECONDS,
        s::LOAD_LIMIT,
        s::LOAD_WINDOW,
        s::COMPILER_CORES_KEPT_BACK,
        s::MEMORY_SPARE_PERCENT,
        s::DISK_FLOOR_GIB,
        s::DISK_RECLAIM_FLOOR_GIB,
        s::STANDING_RULES_KIB,
        s::SLOT_BUILD_TRIM_AFTER_DAYS,
        s::SLOT_BUILD_CEILING_GIB,
        s::PORT_RANGE_BASE,
        s::PORT_BLOCK_GRANULE,
        s::TURN_INTERVAL_MS,
        s::BRIDGE_RECONNECT_MS,
        s::RUN_LOG_DAYS,
        s::PLAN_DOWNSHIFT_AT,
        s::PLAN_PACE_SHARE,
        s::PLAN_PACE_MARGIN,
        s::CONTEXT_WATCH_KTOKENS,
        s::DISPUTE_READ_MINUTES,
        s::WATCHES_AT_ONCE,
        s::WATCHES_PER_JOB,
        s::STARTED_JOBS_AT_ONCE,
        s::QUEUE_REQUEUES_PER_COMMIT,
        s::WATCH_GIVE_UP_MINUTES,
        s::COMPACTION_WINDOW,
        s::COMPACT_FROM_KTOKENS,
        s::WORK_HUNG_MINUTES,
        s::REPAIR_MINUTES,
        s::STEP_QUIET_MINUTES,
        s::PULL_SAFETY_READ_MINUTES,
        s::COMPACT_AFTER_MINUTES,
        s::WALK_BUILD_MINUTES,
        s::WARM_BUILD_MINUTES,
        s::FORGE_BACKOFF_MAX_MINUTES,
        s::BANNER_BATCH_MS,
        s::MERGE_CLAIM_STALE_MINUTES,
        s::TURN_STUCK_MINUTES,
        s::FEATURE_UNUSED_DAYS,
        s::LOGBOOK_FADE_DAYS,
        s::LOGBOOK_FADE_SESSIONS,
        s::FREE_SLOT_CACHE_HOURS,
        s::FREE_SLOT_FOLDER_HOURS,
        s::HELD_SLOT_IDLE_HOURS,
        s::TIMELINE_DAYS,
        s::MAC_ACT_RUN_DAYS,
        s::VITALS_HOURS,
        s::REQUEST_RUNS,
        s::RED_STREAK,
        s::SLOT_BEHIND_COMMITS,
        s::AUTOPILOT_CALLS_PER_PASS,
        s::PRE_PR_TAIL_LINES,
        s::UI_SOUND_VOLUME,
        s::CODE_TEXT_SIZE,
        s::CODE_LINE_HEIGHT,
        s::CODE_TAB_WIDTH,
        s::TOASTS_SHOWN,
        s::TOASTS_KEPT,
        s::WALK_BUILDS_KEPT,
        s::DISK_RECLAIM_MARGIN_GIB,
        s::LOGBOOK_STANDS_AT,
        s::PROJECT_ARTIFACT_ARCHIVE_DAYS,
    ] {
        assert!(
            matches!(kinds(key.name()), Kind::Integer { .. }),
            "{}",
            key.name()
        );
    }
    for key in [
        s::CHECK_SECONDS,
        s::JUDGE_SECONDS,
        s::COMMAND_SECONDS,
        s::PROPOSER_SECONDS,
        s::ASK_HOLD_SECONDS,
        s::SESSION_QUIET_SECONDS,
        s::MERGE_NOTICE_SECONDS,
        s::RESOURCE_POLL_SECONDS,
        s::BUILD_SWEEP_SECONDS,
        s::WATCH_RUN_SECONDS,
        s::WATCH_EVERY_SECONDS,
        s::NOTICE_BATCH_SECONDS,
        s::STOP_NOTICE_SECONDS,
        s::AUTOPILOT_GRACE_SECONDS,
        s::PRE_PR_CHECK_SECONDS,
        s::FORGE_CONNECT_SECONDS,
        s::FORGE_REQUEST_SECONDS,
        s::FORGE_DOWNLOAD_SECONDS,
        s::FORGE_BACKOFF_SECONDS,
        s::BUILDS_DIFFER_SECONDS,
        s::MERGE_LINE_ROTATE_SECONDS,
    ] {
        assert!(
            matches!(kinds(key.name()), Kind::Seconds { .. }),
            "{}",
            key.name()
        );
    }
    for key in [
        s::WORDS_CAN_ACT,
        s::DRAFT_PULL_REQUESTS,
        s::CHECK_BAY,
        s::TRAIN,
        s::OPEN_GUIDES_FIRST_TIME,
        s::WORKFLOWS,
        s::DISPUTE_REVIEWS,
        s::QUIZZES,
        s::JOB_STORY,
        s::FEATURE_CATALOG,
        s::READ_REPLIES_FOR_NEEDS,
        s::NOTIFICATIONS,
        s::UI_SOUNDS,
        s::REDUCE_MOTION,
        s::DEEP_LINKS,
        s::WHERE_THINGS_ARE_OPEN,
        s::OPEN_GROUP,
        s::FIRST_RUN_ANSWERED,
        s::LISTEN_END_SUMMARY,
        s::LISTEN_NEEDS_YOU,
        s::LISTEN_PROGRESS,
        s::LISTEN_OPERATOR,
        s::BUTTONS_WORDS,
        s::CONTEXT_WATCH,
        s::SUMMARY_SHORT_CACHE,
        s::SUMMARY_THINKING,
        s::HARNESS_THINKING_SUMMARIES,
        s::COMPACT_WHILE_WAITING,
    ] {
        assert_eq!(kinds(key.name()), Kind::Boolean, "{}", key.name());
    }
    for key in [
        s::LIBRARIAN_RUNS,
        s::SUBAGENT_CACHE_TTL,
        s::HARNESS_AGENT,
        s::HARNESS_BINARY_PATH,
        s::MODELS_DEFAULT,
        s::MODELS_SESSION,
        s::MODELS_REVIEW,
        s::MODELS_JUDGE,
        s::MODELS_REVIEW_HARNESS,
        s::MODELS_JUDGE_HARNESS,
        s::MODELS_PROPOSER,
        s::MODELS_RETRO,
        s::MODELS_SECOND_OPINION,
        s::MODELS_DISPUTE,
        s::MODELS_TEST_MAP,
        s::MODELS_ACCOUNT,
        s::PLAN_DOWNSHIFT_TO,
        s::PLAN_CONTEXT_HANDOFF,
        s::EFFORT_DEFAULT,
        s::EFFORT_JUDGE,
        s::EFFORT_PROPOSER,
        s::EDITOR_COMMAND,
        s::TERMINAL_APP,
        s::TERMINAL_COMMAND,
        s::OPEN_PULL_REQUESTS_IN,
        s::MACHINE_NAME,
        s::ACCOUNT_CLIENT_ID,
        s::THEME,
        s::SPACING,
        s::TAKE_IN,
        s::ANSWER_WITH,
        s::READ_RESULTS,
        s::LOOK_RESULTS,
        s::LOOK_QUESTIONS,
        s::LISTEN_VOICE,
        s::PROJECT_ARTIFACT_BACKUP_FOLDER,
    ] {
        assert!(
            matches!(kinds(key.name()), Kind::Text | Kind::Choice(_)),
            "{}",
            key.name()
        );
    }
    for key in [s::HARNESS_DRONE_PATH, s::MODELS_ROSTER, s::MODELS_PROPOSER_CHOICES, s::LIBRARIAN_PARTS, s::HARNESS_STOPS_NOT_WATCHED] {
        assert_eq!(kinds(key.name()), Kind::TextList, "{}", key.name());
    }
    for key in [
        s::LAYOUT,
        s::KEY_BINDINGS,
        s::TIME_FORMAT,
        s::MOTION,
        s::HOME_LAYOUT,
        s::ROW_VIEW,
        s::THREAD_LOOK,
        s::REACH_FOLDERS,
        s::WORKFLOWS_OFF,
        s::NOTICES_OFF,
        s::SKILLS_OFF,
        s::CONNECTORS_OFF,
    ] {
        assert_eq!(kinds(key.name()), Kind::Json, "{}", key.name());
    }
    for key in s::prompt_keys() {
        assert!(
            matches!(kinds(key.name()), Kind::Prompt(_)),
            "{}",
            key.name()
        );
    }
    let handles = 31 + 12 + 17 + 30 + 5 + 23 + 50 + 2 + s::prompt_keys().count();
    assert_eq!(
        entries().count(),
        handles,
        "an entry with no handle is a value nothing reads"
    );
}

#[test]
fn a_document_of_known_keys_in_range_is_taken_whole() {
    let pairs = [
        ("limits.dronesAtOnce", SettingValue::Integer(3)),
        ("timeouts.checkSeconds", SettingValue::Integer(600)),
        ("features.onYourWordsCanAct", SettingValue::Bool(false)),
        ("models.judge", SettingValue::Text("middle".into())),
        ("terminal.app", SettingValue::Text("Ghostty".into())),
        (
            "bridge.layout",
            SettingValue::from_json_text(r#"{"version":1}"#).expect("JSON"),
        ),
    ];
    let saved = checked(&document(&pairs), &supplied(), &Env::none()).expect("taken");
    assert_eq!(saved.document(), &document(&pairs));
}

/// One value Bridge owns: Fleet keeps it whole and does not look inside, so a field the thread's look gains later survives.
#[test]
fn the_threads_look_is_one_json_value_that_is_kept_whole() {
    let found = entry("thread.look").expect("thread.look is a setting");
    assert_eq!(found.kind, Kind::Json);
    assert_eq!(found.shipped, Shipped::Nothing);
    assert_eq!(found.section.title(), "Thread");
    assert_eq!(found.section.group(), crate::settings::Group::Appearance);

    let look = SettingValue::from_json_text(
        r#"{"agentName":"Xavier","showTimes":true,"quick":[{"id":"saved:1","text":"Go on","kind":"saved"}],"futureField":[1,2]}"#,
    )
    .expect("JSON");
    let saved = checked(
        &document(&[("thread.look", look.clone())]),
        &supplied(),
        &Env::none(),
    )
    .expect("taken");
    assert_eq!(saved.document(), &document(&[("thread.look", look.clone())]));
    let resolved = Resolved::new(saved, supplied(), Env::none());
    assert_eq!(resolved.get(s::THREAD_LOOK), Some(look));

    let nothing = Resolved::new(
        checked(&document(&[]), &supplied(), &Env::none()).expect("taken"),
        supplied(),
        Env::none(),
    );
    assert_eq!(nothing.get(s::THREAD_LOOK), None, "nothing saved is Bridge's default");
}

/// Main and a preview take turns on one file, so a key one of them wrote is not a fault in
/// the other: it stays in the document, and what the table does have is taken.
#[test]
fn a_key_this_build_does_not_have_is_kept_and_the_rest_is_taken() {
    let pairs = [
        ("limits.dronesAtOnce", SettingValue::Integer(3)),
        ("a.key.of.another.build", SettingValue::Integer(3)),
    ];
    let saved = checked(&document(&pairs), &supplied(), &Env::none()).expect("taken");
    assert_eq!(saved.document(), &document(&pairs));
    assert_eq!(saved.get("limits.dronesAtOnce"), Some(&SettingValue::Integer(3)));
}

#[test]
fn a_value_out_of_range_or_of_another_kind_is_refused_by_its_key() {
    assert_eq!(
        refusal(&[("limits.dronesAtOnce", SettingValue::Integer(12))]),
        (
            Some("limits.dronesAtOnce".to_string()),
            "`limits.dronesAtOnce` must be a whole number of Drones from 1 to 8; settings.json has `12`"
                .to_string()
        )
    );
    assert_eq!(
        refusal(&[("limits.dronesAtOnce", SettingValue::Float(2.5))])
            .0
            .as_deref(),
        Some("limits.dronesAtOnce")
    );
    assert!(
        refusal(&[("features.onYourWordsCanAct", SettingValue::Text("yes".into()))])
            .1
            .contains("true or false")
    );
    assert!(
        refusal(&[("models.judge", SettingValue::Text("enormous".into()))])
            .1
            .contains("must be one of big, middle, small")
    );
    assert!(
        refusal(&[("harness.dronePath", SettingValue::List(vec![]))])
            .1
            .contains("at least one item")
    );
}

/// The effort settings take every level the agent CLI does, and nothing else.
#[test]
fn an_effort_setting_takes_the_cli_levels_up_to_max_and_refuses_the_rest() {
    for key in ["effort.default", "effort.judge", "effort.proposer"] {
        for level in ["harness default", "low", "medium", "high", "xhigh", "max"] {
            let pairs = [(key, SettingValue::Text(level.into()))];
            assert!(
                checked(&document(&pairs), &supplied(), &Env::none()).is_ok(),
                "{key} refused {level}"
            );
        }
        let (refused, reason) = refusal(&[(key, SettingValue::Text("ultra".into()))]);
        assert_eq!(refused.as_deref(), Some(key));
        assert!(reason.contains("must be one of"), "{reason}");
    }
}

/// A file that names a model and a roster together is checked against its own
/// roster, not the one it replaces.
#[test]
fn a_model_is_checked_against_the_roster_the_same_file_names() {
    let pairs = [
        (
            "models.roster",
            SettingValue::List(vec![SettingValue::Text("enormous".into())]),
        ),
        ("models.judge", SettingValue::Text("enormous".into())),
    ];
    assert!(checked(&document(&pairs), &supplied(), &Env::none()).is_ok());
}

/// The account writer's model is its own dial, so raising the Judge does not raise it.
#[test]
fn the_account_writers_model_is_a_setting_and_a_model_off_the_roster_is_refused() {
    let saved = checked(&document(&[("models.account", SettingValue::Text("middle".into()))]), &supplied(), &Env::none())
        .expect("taken");
    let resolved = Resolved::new(saved, supplied(), Env::none());
    assert_eq!(resolved.get(s::MODELS_ACCOUNT), "middle");

    let (key, reason) = refusal(&[("models.account", SettingValue::Text("enormous".into()))]);
    assert_eq!(key.as_deref(), Some("models.account"));
    assert!(reason.contains("must be one of big, middle, small"), "{reason}");
}

#[test]
fn a_variable_wins_over_the_file_and_the_file_over_what_ships() {
    let saved = checked(
        &document(&[
            ("models.judge", SettingValue::Text("middle".into())),
            ("limits.dronesAtOnce", SettingValue::Integer(5)),
        ]),
        &supplied(),
        &Env::none(),
    )
    .expect("taken");
    let env = Env::read(|var| (var == "ARMADA_JUDGE_MODEL").then(|| "elsewhere".to_string()));
    let resolved = Resolved::new(saved, supplied(), env);

    assert_eq!(resolved.get(s::MODELS_JUDGE), "elsewhere");
    assert_eq!(
        resolved.chosen(s::MODELS_JUDGE),
        None,
        "the file gives way to the variable"
    );
    assert_eq!(
        resolved.overridden_by_env(entry("models.judge").expect("there")),
        Some("ARMADA_JUDGE_MODEL")
    );
    assert_eq!(resolved.get(s::DRONES_AT_ONCE), 5);
    assert_eq!(resolved.chosen(s::DRONES_AT_ONCE), Some(5));
    assert_eq!(
        resolved.get(s::CHECK_SECONDS),
        Duration::from_secs(900),
        "nothing saved is what ships"
    );
    assert_eq!(resolved.chosen(s::CHECK_SECONDS), None);
    assert_eq!(resolved.get(s::CHECKS_AT_ONCE), 4, "a supplied default");
    assert_eq!(resolved.get(s::LAYOUT), None);
}

#[test]
fn a_blank_variable_is_unset_and_the_default_model_variable_leads_the_roster() {
    let env = Env::read(|var| match var {
        "ARMADA_MODEL" => Some("newest".to_string()),
        "ARMADA_AGENT_BINARY" => Some("  ".to_string()),
        _ => None,
    });
    let resolved = Resolved::new(crate::settings::Saved::nothing(), supplied(), env);
    assert_eq!(resolved.models(), vec!["newest", "big", "middle", "small"]);
    assert_eq!(resolved.get(s::HARNESS_BINARY_PATH), "the-cli");
}

/// The index on Bridge's left lists groups in one order, and the table walks
/// them in that order so no group appears twice.
#[test]
fn entries_come_group_by_group_in_the_order_bridge_lists_them() {
    use crate::settings::Group;
    let order = [
        Group::Agents,
        Group::Prompts,
        Group::Fleet,
        Group::Features,
        Group::Tools,
        Group::Appearance,
    ];
    let ranks: Vec<usize> = entries()
        .map(|entry| {
            order
                .iter()
                .position(|group| *group == entry.section.group())
                .expect("ordered")
        })
        .collect();
    assert!(ranks.windows(2).all(|pair| pair[0] <= pair[1]), "{ranks:?}");
    assert_eq!(
        entry("bridge.layout").expect("there").section.group(),
        Group::Appearance
    );
}

/// A prompt a person saved keeps every placeholder Fleet fills, and is never
/// blank: a scout told no `{root}` does not know where it is.
#[test]
fn a_prompt_that_drops_a_placeholder_or_is_blank_is_refused() {
    let kept = SettingValue::Text("Read {root} and answer.".into());
    assert!(checked(
        &document(&[("prompts.scoutAsk", kept)]),
        &supplied(),
        &Env::none()
    )
    .is_ok());

    let (key, reason) = refusal(&[(
        "prompts.scoutAsk",
        SettingValue::Text("Read the code.".into()),
    )]);
    assert_eq!(key.as_deref(), Some("prompts.scoutAsk"));
    assert!(reason.contains("must keep {root}"), "{reason}");

    let (_, reason) = refusal(&[(
        "prompts.scoutRescue",
        SettingValue::Text("At {root} on {branch}.".into()),
    )]);
    assert!(
        reason.contains("{commit}, {base}"),
        "every one dropped is named: {reason}"
    );

    let (_, reason) = refusal(&[("prompts.retroWhereFixesLand", SettingValue::Text("  \n ".into()))]);
    assert!(reason.contains("must not be blank"), "{reason}");

    let (_, reason) = refusal(&[("prompts.retroWhereFixesLand", SettingValue::Integer(1))]);
    assert!(reason.contains("must be text"), "{reason}");
}

/// Every prompt sits in the Prompts group under its family's sub-heading, the
/// families run in the order a Drone meets them, and none is empty: Bridge
/// draws the sections in the order the list first names them.
#[test]
fn prompts_run_in_their_sections_in_the_order_a_drone_meets_them() {
    use crate::settings::{Group, Kind, PromptSection, Section};
    for (place, section) in PromptSection::ORDER.iter().enumerate() {
        assert_eq!(
            section.position(),
            place,
            "{} is out of place",
            section.title()
        );
    }
    let mut last = 0;
    let mut seen = std::collections::BTreeSet::new();
    let mut left_the_prompts = false;
    let mut in_the_prompts = false;
    for entry in s::entries() {
        let Kind::Prompt(_) = entry.kind else {
            left_the_prompts |= in_the_prompts;
            continue;
        };
        assert!(
            !left_the_prompts,
            "{} is apart from the other prompts",
            entry.key
        );
        in_the_prompts = true;
        let Section::Prompt(section) = entry.section else {
            panic!("{} is a prompt outside a prompt section", entry.key);
        };
        assert_eq!(entry.section.group(), Group::Prompts, "{}", entry.key);
        assert!(section.position() >= last, "{} breaks the order", entry.key);
        last = section.position();
        seen.insert(section.position());
    }
    for section in PromptSection::ORDER {
        assert!(
            seen.contains(&section.position()),
            "{} holds no prompt",
            section.title()
        );
    }
}

/// A prompt's title is a name a person reads, not its key: it starts with a
/// capital, spells no key, and is the only one of its name in its section.
#[test]
fn every_prompt_title_is_a_readable_name_and_not_its_key() {
    use crate::settings::Kind;
    let mut named = std::collections::BTreeSet::new();
    for entry in s::entries().filter(|entry| matches!(entry.kind, Kind::Prompt(_))) {
        let bare = entry.key.trim_start_matches("prompts.");
        let title = entry.title;
        assert!(
            title.starts_with(|first: char| first.is_uppercase()),
            "{}: {title:?}",
            entry.key
        );
        assert!(
            !title.contains("prompts.") && title != bare,
            "{}: {title:?}",
            entry.key
        );
        assert!(
            !title
                .chars()
                .zip(title.chars().skip(1))
                .any(|(one, two)| one.is_lowercase() && two.is_uppercase()),
            "{}: {title:?} reads as an identifier",
            entry.key
        );
        assert!(
            named.insert((entry.section.title(), title)),
            "{title:?} is twice in {}",
            entry.section.title()
        );
    }
}

/// A file written before the Helm Job went still carries its values: each old key is moved under
/// its new name, and a key that no longer has a setting is no fault.
#[test]
fn a_key_renamed_when_the_helm_job_went_keeps_its_value_under_the_new_name() {
    let mut old = document(&[
        ("features.helmCanAct", SettingValue::Bool(false)),
        ("timeouts.helmAskHoldSeconds", SettingValue::Integer(300)),
        ("effort.helm", SettingValue::Text("low".into())),
        ("prompts.helm", SettingValue::Text("a note".into())),
    ]);
    assert!(crate::settings::carried_over(&mut old));
    assert_eq!(old.get("features.onYourWordsCanAct"), Some(&SettingValue::Bool(false)));
    assert_eq!(old.get("timeouts.askHoldSeconds"), Some(&SettingValue::Integer(300)));
    assert!(old.get("features.helmCanAct").is_none());
    assert!(old.get("timeouts.helmAskHoldSeconds").is_none());
    assert!(
        checked(&old, &supplied(), &Env::none()).is_ok(),
        "a retired key left in the file must not make a load refuse"
    );
    assert!(!crate::settings::carried_over(&mut old), "the second read moves nothing");
}

/// A file written while the Operator stood still holds its three keys, and they read as no fault: the Operator was
/// deleted on 1 Dec 2026 and nothing reads them now.
#[test]
fn a_file_that_still_holds_the_operators_keys_reads_cleanly() {
    let old = document(&[
        ("features.operator", SettingValue::Bool(true)),
        ("models.operator", SettingValue::Text("sonnet".into())),
        ("effort.operator", SettingValue::Text("high".into())),
    ]);
    for key in ["features.operator", "models.operator", "effort.operator"] {
        assert!(entry(key).is_none(), "{key} has no setting");
    }
    assert!(checked(&old, &supplied(), &Env::none()).is_ok(), "a key the Operator left in the file must not make a load refuse");
}

/// A value already under the new name stands over the old one.
#[test]
fn a_value_under_the_new_name_stands_over_the_old_key() {
    let mut both = document(&[
        ("features.helmCanAct", SettingValue::Bool(false)),
        ("features.onYourWordsCanAct", SettingValue::Bool(true)),
    ]);
    assert!(crate::settings::carried_over(&mut both));
    assert_eq!(both.get("features.onYourWordsCanAct"), Some(&SettingValue::Bool(true)));
    assert!(both.get("features.helmCanAct").is_none());
}

#[test]
fn the_disk_floors_ship_at_sixty_to_reclaim_at_and_thirty_to_hold_at() {
    let reclaim = entry("limits.diskReclaimFloorGib").expect("a setting");
    assert_eq!(reclaim.title, "Disk to start reclaiming at");
    assert!(matches!(reclaim.shipped, Shipped::Integer(60)));
    assert!(matches!(reclaim.kind, Kind::Integer { min: 0, max: 500, .. }));
    assert!(matches!(reclaim.applies, s::Applies::Live));

    let hold = entry("limits.diskFloorGib").expect("a setting");
    assert!(matches!(hold.shipped, Shipped::Integer(30)));
    assert!(
        matches!(hold.shipped, Shipped::Integer(held) if held < 100),
        "the hold floor stays under the reclaim floor, or Fleet would hold before it reclaimed"
    );
}

#[test]
fn the_proposer_ships_offered_opus_and_sonnet_only() {
    let shipped = Resolved::default().get(s::MODELS_PROPOSER_CHOICES);
    assert_eq!(shipped, ["opus", "sonnet"]);
}
