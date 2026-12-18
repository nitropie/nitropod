//! Effective configuration, rules, validation, repair and template-default tests.

mod support;

#[path = "support/json.rs"]
mod support_json;

use nitropod::json::{parse, Json};
use nitropod::{
    evaluate, repair_preset, validate_candidate, validate_preset, validate_preset_json,
    CandidatePreset, DocumentError, Fix, Preset, Problem, ProblemKind, ResolvedSelection, Root,
    RuleViolation, SelectionValue, ValidationStatus, GENERIC_TEMPLATE_SCHEMA_ID,
    RETROARCH_TEMPLATE_SCHEMA_ID,
};

use std::collections::BTreeMap;

use support::{fixture_root, TempRoot};

const PRESET_FCEUMM_GAMEGENIE_UUID: &str = "0f1e2d3c-4b5a-5c6d-8e7f-000000000002";

fn load_fixture() -> Root {
    Root::load(&fixture_root()).expect("fixture root must load")
}

fn field_mut<'a>(value: &'a mut Json, key: &str) -> &'a mut Json {
    value
        .as_object_mut()
        .expect("object")
        .get_mut(key)
        .unwrap_or_else(|| panic!("missing field {}", key))
}

fn array_mut(value: &mut Json) -> &mut Vec<Json> {
    match value {
        Json::Array(items) => items,
        _ => panic!("expected array"),
    }
}

fn candidate_preset(template: &str, selection: Vec<(&str, Json)>) -> Preset {
    let mut object = Json::object();
    object.insert("schema", Json::String("nitropod.preset".to_string()));
    object.insert("version", Json::Number(1));
    object.insert(
        "uuid",
        Json::String("11111111-2222-5333-8444-555555555555".to_string()),
    );
    object.insert("name", Json::String("candidate".to_string()));
    object.insert("origin", Json::String("user".to_string()));
    object.insert("template", Json::String(template.to_string()));
    let mut selection_object = BTreeMap::new();
    for (path, value) in selection {
        selection_object.insert(path.to_string(), value);
    }
    object.insert("selection", Json::Object(selection_object));
    Preset::from_json(&object).expect("candidate preset must parse")
}

fn text(value: &str) -> Json {
    Json::String(value.to_string())
}

fn value(text: &str) -> SelectionValue {
    SelectionValue::Value(text.to_string())
}

fn single_problem(report: &nitropod::ValidationReport) -> &Problem {
    assert_eq!(report.status, ValidationStatus::Incompatible);
    assert_eq!(report.problems.len(), 1, "problems: {:?}", report.problems);
    &report.problems[0]
}

fn option_def(key: &str, label: &str, values: &[&str], default: &str) -> Json {
    let mut option = Json::object();
    option.insert("key", Json::String(key.to_string()));
    option.insert("origin", Json::String("manual".to_string()));
    let mut type_object = Json::object();
    type_object.insert(
        "enum",
        Json::Array(
            values
                .iter()
                .map(|item| Json::String((*item).to_string()))
                .collect(),
        ),
    );
    option.insert("type", type_object);
    option.insert("default", Json::String(default.to_string()));
    let mut metadata = Json::object();
    metadata.insert("label", Json::String(label.to_string()));
    metadata.insert("category", Json::String("video".to_string()));
    option.insert("metadata", metadata);
    option
}

fn n64_retroarch_root(label: &str) -> Root {
    let temp = TempRoot::from_fixture(label);
    temp.mutate(
        "catalog/retroarch/distributions/retroarch-1.21.0.json",
        |document| {
            let config = array_mut(field_mut(document, "config"));
            config.push(option_def(
                "video_driver",
                "Video driver",
                &["gl", "vulkan"],
                "gl",
            ));
            config.push(option_def(
                "video_hard_sync",
                "Hard sync",
                &["true", "false"],
                "true",
            ));
        },
    );

    let mut core_doc = temp.read_json("catalog/retroarch/cores/nestopia-1.40.json");
    core_doc.insert("name", Json::String("mupen64plus-next".to_string()));
    core_doc.insert("release", Json::String("2.0.0".to_string()));
    core_doc.insert(
        "library",
        Json::String("/opt/nitropie/cores/mupen64plus_next_libretro.so".to_string()),
    );
    field_mut(&mut core_doc, "metadata").insert(
        "displayName",
        Json::String("Nintendo - N64 (Mupen64Plus-Next)".to_string()),
    );
    temp.write_json(
        "catalog/retroarch/cores/mupen64plus-next-2.0.0.json",
        &core_doc,
    );
    let mut parallel_doc = temp.read_json("catalog/retroarch/cores/nestopia-1.40.json");
    parallel_doc.insert("name", Json::String("parallel-n64".to_string()));
    parallel_doc.insert("release", Json::String("1.0.0".to_string()));
    parallel_doc.insert(
        "library",
        Json::String("/opt/nitropie/cores/parallel_n64_libretro.so".to_string()),
    );
    field_mut(&mut parallel_doc, "metadata").insert(
        "displayName",
        Json::String("Nintendo - N64 (ParaLLEl N64)".to_string()),
    );
    temp.write_json(
        "catalog/retroarch/cores/parallel-n64-1.0.0.json",
        &parallel_doc,
    );
    temp.mutate("catalog/retroarch/aliases.json", |document| {
        let cores = field_mut(document, "cores");
        let aliases = cores.as_object_mut().expect("cores aliases");
        let mut mupen = Json::object();
        mupen.insert("latest", Json::String("2.0.0".to_string()));
        aliases.insert("mupen64plus-next".to_string(), mupen);
        let mut parallel = Json::object();
        parallel.insert("latest", Json::String("1.0.0".to_string()));
        aliases.insert("parallel-n64".to_string(), parallel);
    });

    let template = parse(
        r#"{
          "schema": "nitropod.retroarch.template",
          "version": 1,
          "id": "n64-retroarch",
          "system": "n64",
          "distribution": {
            "choices": ["retroarch@latest"],
            "default": "retroarch@latest"
          },
          "config": {
            "exposed": ["video_threaded", "video_driver", "video_hard_sync"],
            "fixed": {}
          },
          "cores": {
            "choices": ["mupen64plus-next@latest", "parallel-n64@latest"],
            "default": "mupen64plus-next@latest",
            "perCore": {
              "mupen64plus-next": { "exposed": [], "fixed": {} },
              "parallel-n64": { "exposed": [], "fixed": {} }
            }
          },
          "systemFiles": [],
          "rules": [
            {
              "id": "n64_threaded_hard_sync",
              "if": {
                "path": "config.video_threaded",
                "equals": "true"
              },
              "when": [
                {
                  "path": "config.video_driver",
                  "equals": "gl"
                },
                {
                  "path": "core",
                  "equals": "mupen64plus-next@latest"
                }
              ],
              "implies": {
                "path": "config.video_hard_sync",
                "equals": "false"
              }
            }
          ]
        }"#,
    )
    .expect("template JSON");
    temp.write_json("templates/n64/retroarch.json", &template);
    temp.mutate("systems/n64.json", |document| {
        array_mut(field_mut(document, "templates")).push(Json::String("n64-retroarch".to_string()));
    });
    Root::load(temp.path()).expect("n64 retroarch fixture root")
}

#[test]
fn effective_config_combines_catalog_defaults_sparse_overrides_and_fixed_values() {
    let root = load_fixture();
    let fixture_preset = root
        .presets
        .get(PRESET_FCEUMM_GAMEGENIE_UUID)
        .expect("fixture preset")
        .clone();
    let evaluation = evaluate(&root, "nes", &fixture_preset).expect("evaluate fixture preset");
    assert_eq!(evaluation.config.system, "nes");
    assert_eq!(evaluation.config.template, "nes-retroarch");
    assert_eq!(
        evaluation.config.distribution,
        Some(ResolvedSelection {
            reference: "retroarch@latest".to_string(),
            name: "retroarch".to_string(),
            release: "1.21.0".to_string(),
        })
    );
    assert_eq!(
        evaluation.config.core,
        Some(ResolvedSelection {
            reference: "fceumm@latest".to_string(),
            name: "fceumm".to_string(),
            release: "fb919fb".to_string(),
        })
    );
    assert_eq!(evaluation.config.executable, None);
    assert!(evaluation.violations.is_empty());

    let expected: BTreeMap<String, SelectionValue> = BTreeMap::from([
        ("core".to_string(), value("fceumm@latest")),
        ("distribution".to_string(), value("retroarch@latest")),
        ("config.video_threaded".to_string(), value("false")),
        ("config.run_ahead_enabled".to_string(), value("true")),
        ("config.run_ahead_frames".to_string(), value("1")),
        ("config.audio_latency".to_string(), value("32")),
        (
            "config.savefile_directory".to_string(),
            value("~/saves/nes"),
        ),
        (
            "config.savestate_directory".to_string(),
            value("~/saves/nes"),
        ),
        (
            "coreOptions.fceumm.fceumm_game_genie".to_string(),
            value("enabled"),
        ),
        ("systemFiles.gamegenie".to_string(), value("gamegenie-rom")),
    ]);
    assert_eq!(evaluation.config.values, expected);

    let sparse = candidate_preset(
        "nes-retroarch",
        vec![("config.video_threaded", text("true"))],
    );
    let sparse_evaluation = evaluate(&root, "nes", &sparse).expect("evaluate sparse preset");
    assert_eq!(sparse_evaluation.config.values.len(), 10);
    assert_eq!(
        sparse_evaluation.config.value("config.video_threaded"),
        Some(&value("true"))
    );
    assert_eq!(
        sparse_evaluation
            .config
            .value("coreOptions.fceumm.fceumm_game_genie"),
        Some(&value("disabled"))
    );
    assert_eq!(
        sparse_evaluation.config.value("systemFiles.gamegenie"),
        Some(&SelectionValue::Null)
    );
    assert_eq!(
        sparse_evaluation.config.value("config.run_ahead_enabled"),
        Some(&value("true"))
    );
    assert!(sparse_evaluation.violations.is_empty());

    let fixed_override = candidate_preset(
        "nes-retroarch",
        vec![
            ("config.video_threaded", text("true")),
            ("config.run_ahead_enabled", text("false")),
            ("config.savefile_directory", text("/tmp/saves")),
        ],
    );
    let fixed_evaluation =
        evaluate(&root, "nes", &fixed_override).expect("evaluate fixed override attempt");
    assert_eq!(
        fixed_evaluation.config.value("config.video_threaded"),
        Some(&value("true"))
    );
    assert_eq!(
        fixed_evaluation.config.value("config.run_ahead_enabled"),
        Some(&value("true"))
    );
    assert_eq!(
        fixed_evaluation.config.value("config.savefile_directory"),
        Some(&value("~/saves/nes"))
    );
}

#[test]
fn fixed_template_values_cannot_be_overridden() {
    let root = load_fixture();
    let fixed_override = candidate_preset(
        "nes-retroarch",
        vec![
            ("config.run_ahead_enabled", text("false")),
            ("config.run_ahead_frames", text("9")),
            ("config.savefile_directory", text("/tmp/saves")),
        ],
    );
    let evaluation = evaluate(&root, "nes", &fixed_override).expect("evaluate fixed override");
    assert_eq!(
        evaluation.config.value("config.run_ahead_enabled"),
        Some(&value("true"))
    );
    assert_eq!(
        evaluation.config.value("config.run_ahead_frames"),
        Some(&value("1"))
    );
    assert_eq!(
        evaluation.config.value("config.savefile_directory"),
        Some(&value("~/saves/nes"))
    );
}

#[test]
fn effective_config_uses_changed_alias_catalog_defaults_without_persisting_implicit_values() {
    let temp = TempRoot::from_fixture("changed-alias-default");
    let mut new_core = temp.read_json("catalog/retroarch/cores/fceumm-fb919fb.json");
    new_core.insert("release", Json::String("newrelease".to_string()));
    new_core.insert(
        "library",
        Json::String("/opt/nitropie/cores/fceumm-new_libretro.so".to_string()),
    );
    let options = array_mut(field_mut(&mut new_core, "options"));
    *field_mut(&mut options[0], "default") = Json::String("enabled".to_string());
    temp.write_json("catalog/retroarch/cores/fceumm-newrelease.json", &new_core);
    temp.mutate("catalog/retroarch/aliases.json", |document| {
        let cores = field_mut(document, "cores");
        let fceumm = field_mut(cores, "fceumm");
        *field_mut(fceumm, "latest") = Json::String("newrelease".to_string());
    });
    let root = Root::load(temp.path()).expect("root with changed alias default");
    let preset = candidate_preset(
        "nes-retroarch",
        vec![("systemFiles.gamegenie", text("gamegenie-rom"))],
    );
    let before = preset.to_json();
    let evaluation = evaluate(&root, "nes", &preset).expect("evaluate changed alias preset");
    let core = evaluation.config.core.as_ref().expect("selected core");
    assert_eq!(core.reference, "fceumm@latest");
    assert_eq!(core.name, "fceumm");
    assert_eq!(core.release, "newrelease");
    assert_eq!(
        evaluation
            .config
            .value("coreOptions.fceumm.fceumm_game_genie"),
        Some(&value("enabled"))
    );
    assert_eq!(
        evaluation.config.value("systemFiles.gamegenie"),
        Some(&value("gamegenie-rom"))
    );
    assert!(!preset
        .selection
        .contains_key("coreOptions.fceumm.fceumm_game_genie"));
    assert_eq!(preset.to_json(), before);
    let serialized = preset.to_json();
    let serialized_selection = serialized
        .get("selection")
        .and_then(Json::as_object)
        .expect("selection");
    assert_eq!(
        serialized_selection
            .keys()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        vec!["systemFiles.gamegenie"]
    );
}

#[test]
fn rule_requires_system_file_slot_reports_exact_violation() {
    let root = load_fixture();
    let active = candidate_preset(
        "nes-retroarch",
        vec![("coreOptions.fceumm.fceumm_game_genie", text("enabled"))],
    );
    let evaluation = evaluate(&root, "nes", &active).expect("evaluate active slot rule");
    assert_eq!(
        evaluation.config.value("systemFiles.gamegenie"),
        Some(&SelectionValue::Null)
    );
    assert_eq!(
        evaluation.violations,
        vec![RuleViolation {
            rule_id: "game_genie_rom_required".to_string(),
            path: "systemFiles.gamegenie".to_string(),
            paths: vec![
                "coreOptions.fceumm.fceumm_game_genie".to_string(),
                "systemFiles.gamegenie".to_string(),
            ],
        }]
    );
    let report = validate_preset(&root, "nes", &active).expect("validate active slot rule");
    assert_eq!(
        *single_problem(&report),
        Problem {
            path: "systemFiles.gamegenie".to_string(),
            kind: ProblemKind::RuleViolated,
            rule: Some("game_genie_rom_required".to_string()),
            fix: None,
            paths: vec![
                "coreOptions.fceumm.fceumm_game_genie".to_string(),
                "systemFiles.gamegenie".to_string(),
            ],
        }
    );

    let inactive = candidate_preset("nes-retroarch", Vec::new());
    let inactive_evaluation =
        evaluate(&root, "nes", &inactive).expect("evaluate inactive slot rule");
    assert!(inactive_evaluation.violations.is_empty());
    let inactive_report =
        validate_preset(&root, "nes", &inactive).expect("validate inactive slot rule");
    assert_eq!(inactive_report.status, ValidationStatus::Compatible);
    assert!(inactive_report.problems.is_empty());
}

#[test]
fn rule_requires_tool_reports_exact_violation() {
    let root = load_fixture();
    let active = candidate_preset(
        "n64-mupen64plus-standalone",
        vec![("options.gamemode", text("on"))],
    );
    let satisfied = evaluate(&root, "n64", &active).expect("evaluate with installed tool");
    assert!(satisfied.violations.is_empty());

    let mut without_tool = root.clone();
    without_tool
        .tools
        .remove(&("gamemode".to_string(), "1.8.2".to_string()));
    let missing_tool = evaluate(&without_tool, "n64", &active).expect("evaluate missing tool");
    assert_eq!(
        missing_tool.violations,
        vec![RuleViolation {
            rule_id: "gamemode_required".to_string(),
            path: "options.gamemode".to_string(),
            paths: vec!["options.gamemode".to_string()],
        }]
    );
    let report = validate_preset(&without_tool, "n64", &active).expect("validate missing tool ref");
    assert_eq!(
        *single_problem(&report),
        Problem {
            path: "options.gamemode".to_string(),
            kind: ProblemKind::RuleViolated,
            rule: Some("gamemode_required".to_string()),
            fix: None,
            paths: vec!["options.gamemode".to_string()],
        }
    );

    let inactive = candidate_preset(
        "n64-mupen64plus-standalone",
        vec![("options.gamemode", text("off"))],
    );
    let inactive_evaluation =
        evaluate(&without_tool, "n64", &inactive).expect("evaluate inactive tool rule");
    assert!(inactive_evaluation.violations.is_empty());
    let inactive_report =
        validate_preset(&without_tool, "n64", &inactive).expect("validate inactive tool rule");
    assert_eq!(inactive_report.status, ValidationStatus::Compatible);
    assert!(inactive_report.problems.is_empty());
}

#[test]
fn rule_implies_with_all_of_when_uses_n64_threaded_video_and_hard_sync() {
    let root = n64_retroarch_root("n64-threaded-hard-sync");
    let active = candidate_preset(
        "n64-retroarch",
        vec![("config.video_threaded", text("true"))],
    );
    let evaluation = evaluate(&root, "n64", &active).expect("evaluate active implies rule");
    assert_eq!(
        evaluation.config.core,
        Some(ResolvedSelection {
            reference: "mupen64plus-next@latest".to_string(),
            name: "mupen64plus-next".to_string(),
            release: "2.0.0".to_string(),
        })
    );
    assert_eq!(
        evaluation.config.value("config.video_threaded"),
        Some(&value("true"))
    );
    assert_eq!(
        evaluation.config.value("config.video_driver"),
        Some(&value("gl"))
    );
    assert_eq!(
        evaluation.config.value("config.video_hard_sync"),
        Some(&value("true"))
    );
    assert_eq!(
        evaluation.violations,
        vec![RuleViolation {
            rule_id: "n64_threaded_hard_sync".to_string(),
            path: "config.video_hard_sync".to_string(),
            paths: vec![
                "config.video_threaded".to_string(),
                "config.video_driver".to_string(),
                "core".to_string(),
                "config.video_hard_sync".to_string(),
            ],
        }]
    );
    let report = validate_preset(&root, "n64", &active).expect("validate active implies rule");
    assert_eq!(
        *single_problem(&report),
        Problem {
            path: "config.video_hard_sync".to_string(),
            kind: ProblemKind::RuleViolated,
            rule: Some("n64_threaded_hard_sync".to_string()),
            fix: None,
            paths: vec![
                "config.video_threaded".to_string(),
                "config.video_driver".to_string(),
                "core".to_string(),
                "config.video_hard_sync".to_string(),
            ],
        }
    );

    let trigger_false = candidate_preset("n64-retroarch", Vec::new());
    assert!(evaluate(&root, "n64", &trigger_false)
        .expect("evaluate trigger false")
        .violations
        .is_empty());

    let first_when_false = candidate_preset(
        "n64-retroarch",
        vec![
            ("config.video_threaded", text("true")),
            ("config.video_driver", text("vulkan")),
        ],
    );
    assert!(evaluate(&root, "n64", &first_when_false)
        .expect("evaluate first when false")
        .violations
        .is_empty());

    let second_when_false = candidate_preset(
        "n64-retroarch",
        vec![
            ("config.video_threaded", text("true")),
            ("core", text("parallel-n64@latest")),
        ],
    );
    assert!(evaluate(&root, "n64", &second_when_false)
        .expect("evaluate second when false")
        .violations
        .is_empty());

    let implies_met = candidate_preset(
        "n64-retroarch",
        vec![
            ("config.video_threaded", text("true")),
            ("config.video_hard_sync", text("false")),
        ],
    );
    assert!(evaluate(&root, "n64", &implies_met)
        .expect("evaluate implies met")
        .violations
        .is_empty());
}

#[test]
fn validate_reports_compatible_and_removed_option_with_drop_fix() {
    let root = load_fixture();
    let compatible = root
        .presets
        .get(PRESET_FCEUMM_GAMEGENIE_UUID)
        .expect("fixture preset");
    let report = validate_preset(&root, "nes", compatible).expect("validate compatible preset");
    assert_eq!(report.status, ValidationStatus::Compatible);
    assert!(report.problems.is_empty());

    let removed = candidate_preset(
        "nes-retroarch",
        vec![
            ("config.removed_flag", text("true")),
            ("config.video_threaded", text("true")),
        ],
    );
    let report = validate_preset(&root, "nes", &removed).expect("validate removed option");
    assert_eq!(
        *single_problem(&report),
        Problem {
            path: "config.removed_flag".to_string(),
            kind: ProblemKind::RemovedOption,
            rule: None,
            fix: Some(Fix::Drop),
            paths: Vec::new(),
        }
    );
}

#[test]
fn validate_reports_value_not_allowed_and_type_changed_with_reset_fix() {
    let root = load_fixture();
    let invalid = candidate_preset(
        "nes-retroarch",
        vec![("config.video_threaded", text("maybe"))],
    );
    let report = validate_preset(&root, "nes", &invalid).expect("validate invalid enum value");
    assert_eq!(
        *single_problem(&report),
        Problem {
            path: "config.video_threaded".to_string(),
            kind: ProblemKind::ValueNotAllowed,
            rule: None,
            fix: Some(Fix::Reset {
                default: value("false"),
            }),
            paths: Vec::new(),
        }
    );

    let wrong_type = candidate_preset("nes-retroarch", vec![("config.video_threaded", Json::Null)]);
    let report = validate_preset(&root, "nes", &wrong_type).expect("validate null option value");
    assert_eq!(
        *single_problem(&report),
        Problem {
            path: "config.video_threaded".to_string(),
            kind: ProblemKind::TypeChanged,
            rule: None,
            fix: Some(Fix::Reset {
                default: value("false"),
            }),
            paths: Vec::new(),
        }
    );

    let invalid_core_option = candidate_preset(
        "nes-retroarch",
        vec![("coreOptions.fceumm.fceumm_game_genie", text("sometimes"))],
    );
    let report =
        validate_preset(&root, "nes", &invalid_core_option).expect("validate core option value");
    assert_eq!(
        *single_problem(&report),
        Problem {
            path: "coreOptions.fceumm.fceumm_game_genie".to_string(),
            kind: ProblemKind::ValueNotAllowed,
            rule: None,
            fix: Some(Fix::Reset {
                default: value("disabled"),
            }),
            paths: Vec::new(),
        }
    );
}

#[test]
fn validate_reports_missing_ref_with_repoint_or_no_fix() {
    let root = load_fixture();
    let missing_core = candidate_preset("nes-retroarch", vec![("core", text("fceumm@removed"))]);
    let report = validate_preset(&root, "nes", &missing_core).expect("validate missing core ref");
    assert_eq!(
        *single_problem(&report),
        Problem {
            path: "core".to_string(),
            kind: ProblemKind::MissingRef,
            rule: None,
            fix: Some(Fix::Repoint {
                reference: "fceumm@latest".to_string(),
            }),
            paths: Vec::new(),
        }
    );

    let missing_distribution = candidate_preset(
        "nes-retroarch",
        vec![("distribution", text("retroarch@removed"))],
    );
    let report = validate_preset(&root, "nes", &missing_distribution)
        .expect("validate missing distribution ref");
    assert_eq!(
        *single_problem(&report),
        Problem {
            path: "distribution".to_string(),
            kind: ProblemKind::MissingRef,
            rule: None,
            fix: Some(Fix::Repoint {
                reference: "retroarch@latest".to_string(),
            }),
            paths: Vec::new(),
        }
    );

    let missing_executable = candidate_preset(
        "n64-mupen64plus-standalone",
        vec![("executable", text("mupen64plus@removed"))],
    );
    let report = validate_preset(&root, "n64", &missing_executable)
        .expect("validate missing executable ref");
    assert_eq!(
        *single_problem(&report),
        Problem {
            path: "executable".to_string(),
            kind: ProblemKind::MissingRef,
            rule: None,
            fix: Some(Fix::Repoint {
                reference: "mupen64plus@latest".to_string(),
            }),
            paths: Vec::new(),
        }
    );

    let no_latest = candidate_preset("nes-retroarch", vec![("core", text("missing-core@v1"))]);
    let report =
        validate_preset(&root, "nes", &no_latest).expect("validate missing ref without latest");
    assert_eq!(
        *single_problem(&report),
        Problem {
            path: "core".to_string(),
            kind: ProblemKind::MissingRef,
            rule: None,
            fix: None,
            paths: Vec::new(),
        }
    );

    let missing_file = candidate_preset(
        "nes-retroarch",
        vec![("systemFiles.gamegenie", text("missing-rom"))],
    );
    let report =
        validate_preset(&root, "nes", &missing_file).expect("validate missing system-file ref");
    assert_eq!(
        *single_problem(&report),
        Problem {
            path: "systemFiles.gamegenie".to_string(),
            kind: ProblemKind::MissingRef,
            rule: None,
            fix: None,
            paths: Vec::new(),
        }
    );
}

#[test]
fn validate_reports_rule_violated_without_fix() {
    let root = load_fixture();
    let active = candidate_preset(
        "nes-retroarch",
        vec![("coreOptions.fceumm.fceumm_game_genie", text("enabled"))],
    );
    let report = validate_preset(&root, "nes", &active).expect("validate violated rule");
    assert_eq!(
        *single_problem(&report),
        Problem {
            path: "systemFiles.gamegenie".to_string(),
            kind: ProblemKind::RuleViolated,
            rule: Some("game_genie_rom_required".to_string()),
            fix: None,
            paths: vec![
                "coreOptions.fceumm.fceumm_game_genie".to_string(),
                "systemFiles.gamegenie".to_string(),
            ],
        }
    );
}

#[test]
fn validate_reports_schema_too_new_without_fix() {
    let root = load_fixture();
    let mut candidate = candidate_preset("nes-retroarch", Vec::new()).to_json();
    candidate.insert("version", Json::Number(2));
    assert_eq!(
        CandidatePreset::from_json(&candidate).expect("candidate parse"),
        CandidatePreset::SchemaTooNew {
            schema: "nitropod.preset".to_string(),
            version: 2,
        }
    );
    let report = validate_preset_json(&root, "nes", &candidate).expect("validate too-new schema");
    assert_eq!(
        *single_problem(&report),
        Problem {
            path: "$".to_string(),
            kind: ProblemKind::SchemaTooNew,
            rule: None,
            fix: None,
            paths: Vec::new(),
        }
    );
    let candidate_value = CandidatePreset::SchemaTooNew {
        schema: "nitropod.preset".to_string(),
        version: 2,
    };
    let report =
        validate_candidate(&root, "nes", &candidate_value).expect("validate too-new candidate");
    assert_eq!(report.problems.len(), 1);
    assert_eq!(report.problems[0].kind, ProblemKind::SchemaTooNew);
}

#[test]
fn repair_applies_automatic_fixes_and_revalidates_mixed_candidate() {
    let root = load_fixture();
    let mixed = candidate_preset(
        "nes-retroarch",
        vec![
            ("config.removed_flag", text("true")),
            ("config.video_threaded", text("maybe")),
            ("core", text("fceumm@removed")),
            ("distribution", text("retroarch@1.21.0")),
            ("coreOptions.fceumm.fceumm_game_genie", text("enabled")),
        ],
    );
    let result = repair_preset(&root, "nes", &mixed).expect("repair mixed candidate");
    let expected: BTreeMap<String, SelectionValue> = BTreeMap::from([
        ("core".to_string(), value("fceumm@latest")),
        ("distribution".to_string(), value("retroarch@1.21.0")),
        (
            "coreOptions.fceumm.fceumm_game_genie".to_string(),
            value("enabled"),
        ),
    ]);
    assert_eq!(result.selection, expected);
    assert_eq!(result.preset.selection, expected);
    assert_eq!(result.validation.status, ValidationStatus::Incompatible);
    assert_eq!(
        result.validation.problems,
        vec![Problem {
            path: "systemFiles.gamegenie".to_string(),
            kind: ProblemKind::RuleViolated,
            rule: Some("game_genie_rom_required".to_string()),
            fix: None,
            paths: vec![
                "coreOptions.fceumm.fceumm_game_genie".to_string(),
                "systemFiles.gamegenie".to_string(),
            ],
        }]
    );
    assert!(result
        .validation
        .problems
        .iter()
        .all(|problem| problem.fix.is_none()));

    let automatic_only = candidate_preset(
        "nes-retroarch",
        vec![
            ("config.removed_flag", text("true")),
            ("config.video_threaded", Json::Null),
            ("core", text("fceumm@removed")),
            ("systemFiles.gamegenie", text("gamegenie-rom")),
        ],
    );
    let result = repair_preset(&root, "nes", &automatic_only).expect("repair automatic-only");
    let expected: BTreeMap<String, SelectionValue> = BTreeMap::from([
        ("core".to_string(), value("fceumm@latest")),
        ("systemFiles.gamegenie".to_string(), value("gamegenie-rom")),
    ]);
    assert_eq!(result.selection, expected);
    assert_eq!(result.validation.status, ValidationStatus::Compatible);
    assert!(result.validation.problems.is_empty());

    let no_fix_missing = candidate_preset(
        "nes-retroarch",
        vec![
            ("config.removed_flag", text("true")),
            ("core", text("missing-core@v1")),
        ],
    );
    let result = repair_preset(&root, "nes", &no_fix_missing).expect("repair mixed with no-fix");
    let expected: BTreeMap<String, SelectionValue> =
        BTreeMap::from([("core".to_string(), value("missing-core@v1"))]);
    assert_eq!(result.selection, expected);
    assert_eq!(result.validation.status, ValidationStatus::Incompatible);
    assert_eq!(
        result.validation.problems,
        vec![Problem {
            path: "core".to_string(),
            kind: ProblemKind::MissingRef,
            rule: None,
            fix: None,
            paths: Vec::new(),
        }]
    );
}

fn add_nestopia_option(temp: &TempRoot) {
    temp.mutate("catalog/retroarch/cores/nestopia-1.40.json", |document| {
        array_mut(field_mut(document, "options")).push(option_def(
            "nestopia_option",
            "Nestopia option",
            &["off", "on"],
            "off",
        ));
    });
    temp.mutate("templates/nes/retroarch.json", |document| {
        let cores = field_mut(document, "cores");
        let per_core = field_mut(cores, "perCore");
        let nestopia = field_mut(per_core, "nestopia");
        *field_mut(nestopia, "exposed") =
            Json::Array(vec![Json::String("nestopia_option".to_string())]);
    });
}

fn repair_selector_root(label: &str) -> Root {
    let temp = TempRoot::from_fixture(label);
    add_nestopia_option(&temp);
    Root::load(temp.path()).expect("repair selector fixture root")
}

fn unresolved_core_root(label: &str) -> Root {
    let temp = TempRoot::from_fixture(label);
    add_nestopia_option(&temp);
    temp.mutate("templates/nes/retroarch.json", |document| {
        let cores = field_mut(document, "cores");
        let choices = array_mut(field_mut(cores, "choices"));
        for choice in choices {
            if choice.as_str() == Some("nestopia@latest") {
                *choice = Json::String("nestopia@1.40".to_string());
            }
        }
    });
    temp.mutate(
        "presets/nes/0f1e2d3c-4b5a-5c6d-8e7f-000000000003.json",
        |document| {
            let selection = field_mut(document, "selection");
            *field_mut(selection, "core") = Json::String("nestopia@1.40".to_string());
        },
    );
    temp.mutate("catalog/retroarch/aliases.json", |document| {
        let cores = field_mut(document, "cores");
        cores
            .as_object_mut()
            .expect("cores aliases")
            .remove("nestopia");
    });
    Root::load(temp.path()).expect("unresolved core fixture root")
}

fn unresolved_distribution_root(label: &str) -> Root {
    let temp = TempRoot::from_fixture(label);
    let mut distribution = temp.read_json("catalog/retroarch/distributions/retroarch-1.21.0.json");
    distribution.insert("release", Json::String("1.20.0".to_string()));
    field_mut(&mut distribution, "metadata").insert("semver", Json::String("1.20.0".to_string()));
    distribution.insert("config", Json::Array(Vec::new()));
    temp.write_json(
        "catalog/retroarch/distributions/retroarch-1.20.0.json",
        &distribution,
    );
    temp.mutate("templates/nes/retroarch.json", |document| {
        let distribution = field_mut(document, "distribution");
        *field_mut(distribution, "choices") = Json::Array(vec![
            Json::String("retroarch@1.20.0".to_string()),
            Json::String("retroarch@1.21.0".to_string()),
        ]);
        *field_mut(distribution, "default") = Json::String("retroarch@1.20.0".to_string());
    });
    temp.mutate("catalog/retroarch/aliases.json", |document| {
        let distributions = field_mut(document, "distributions");
        distributions
            .as_object_mut()
            .expect("distribution aliases")
            .remove("retroarch");
    });
    Root::load(temp.path()).expect("unresolved distribution fixture root")
}

#[test]
fn repair_preserves_dependent_core_option_when_selector_has_no_fix() {
    let root = unresolved_core_root("unresolved-core-preserve");
    let candidate = candidate_preset(
        "nes-retroarch",
        vec![
            ("config.removed_flag", text("true")),
            ("config.video_threaded", text("maybe")),
            ("core", text("nestopia@old")),
            ("coreOptions.nestopia.nestopia_option", text("on")),
        ],
    );
    let report =
        validate_preset(&root, "nes", &candidate).expect("validate unresolved core candidate");
    assert_eq!(report.status, ValidationStatus::Incompatible);
    assert_eq!(
        report.problems,
        vec![
            Problem {
                path: "config.removed_flag".to_string(),
                kind: ProblemKind::RemovedOption,
                rule: None,
                fix: Some(Fix::Drop),
                paths: Vec::new(),
            },
            Problem {
                path: "config.video_threaded".to_string(),
                kind: ProblemKind::ValueNotAllowed,
                rule: None,
                fix: Some(Fix::Reset {
                    default: value("false"),
                }),
                paths: Vec::new(),
            },
            Problem {
                path: "core".to_string(),
                kind: ProblemKind::MissingRef,
                rule: None,
                fix: None,
                paths: Vec::new(),
            },
        ]
    );

    let result = repair_preset(&root, "nes", &candidate).expect("repair unresolved core candidate");
    let expected: BTreeMap<String, SelectionValue> = BTreeMap::from([
        ("core".to_string(), value("nestopia@old")),
        (
            "coreOptions.nestopia.nestopia_option".to_string(),
            value("on"),
        ),
    ]);
    assert_eq!(result.selection, expected);
    assert_eq!(result.validation.status, ValidationStatus::Incompatible);
    assert_eq!(
        result.validation.problems,
        vec![Problem {
            path: "core".to_string(),
            kind: ProblemKind::MissingRef,
            rule: None,
            fix: None,
            paths: Vec::new(),
        }]
    );
}

#[test]
fn repair_preserves_dependent_config_option_when_selector_has_no_fix() {
    let root = unresolved_distribution_root("unresolved-distribution-preserve");
    let candidate = candidate_preset(
        "nes-retroarch",
        vec![
            ("config.removed_flag", text("true")),
            ("config.video_threaded", text("true")),
            ("coreOptions.fceumm.fceumm_game_genie", text("bogus")),
            ("distribution", text("retroarch@old")),
        ],
    );
    let report = validate_preset(&root, "nes", &candidate)
        .expect("validate unresolved distribution candidate");
    assert_eq!(report.status, ValidationStatus::Incompatible);
    assert_eq!(
        report.problems,
        vec![
            Problem {
                path: "config.removed_flag".to_string(),
                kind: ProblemKind::RemovedOption,
                rule: None,
                fix: Some(Fix::Drop),
                paths: Vec::new(),
            },
            Problem {
                path: "coreOptions.fceumm.fceumm_game_genie".to_string(),
                kind: ProblemKind::ValueNotAllowed,
                rule: None,
                fix: Some(Fix::Reset {
                    default: value("disabled"),
                }),
                paths: Vec::new(),
            },
            Problem {
                path: "distribution".to_string(),
                kind: ProblemKind::MissingRef,
                rule: None,
                fix: None,
                paths: Vec::new(),
            },
        ]
    );

    let result =
        repair_preset(&root, "nes", &candidate).expect("repair unresolved distribution candidate");
    let expected: BTreeMap<String, SelectionValue> = BTreeMap::from([
        ("config.video_threaded".to_string(), value("true")),
        ("distribution".to_string(), value("retroarch@old")),
    ]);
    assert_eq!(result.selection, expected);
    assert_eq!(result.validation.status, ValidationStatus::Incompatible);
    assert_eq!(
        result.validation.problems,
        vec![Problem {
            path: "distribution".to_string(),
            kind: ProblemKind::MissingRef,
            rule: None,
            fix: None,
            paths: Vec::new(),
        }]
    );
}

#[test]
fn repair_uses_repaired_selector_context_and_preserves_valid_option() {
    let root = repair_selector_root("repair-preserve-option");
    let candidate = candidate_preset(
        "nes-retroarch",
        vec![
            ("core", text("nestopia@old")),
            ("coreOptions.nestopia.nestopia_option", text("on")),
        ],
    );
    let report =
        validate_preset(&root, "nes", &candidate).expect("validate repoint preserving option");
    assert_eq!(report.status, ValidationStatus::Incompatible);
    assert_eq!(
        report.problems,
        vec![Problem {
            path: "core".to_string(),
            kind: ProblemKind::MissingRef,
            rule: None,
            fix: Some(Fix::Repoint {
                reference: "nestopia@latest".to_string(),
            }),
            paths: Vec::new(),
        }]
    );

    let result = repair_preset(&root, "nes", &candidate).expect("repair repoint preserving option");
    let expected: BTreeMap<String, SelectionValue> = BTreeMap::from([
        ("core".to_string(), value("nestopia@latest")),
        (
            "coreOptions.nestopia.nestopia_option".to_string(),
            value("on"),
        ),
    ]);
    assert_eq!(result.selection, expected);
    assert_eq!(result.validation.status, ValidationStatus::Compatible);
    assert!(result.validation.problems.is_empty());
}

#[test]
fn repair_drops_option_newly_obsolete_after_repoint() {
    let root = repair_selector_root("repair-obsolete-option");
    let candidate = candidate_preset(
        "nes-retroarch",
        vec![
            ("core", text("nestopia@old")),
            ("coreOptions.fceumm.fceumm_game_genie", text("enabled")),
        ],
    );
    let report =
        validate_preset(&root, "nes", &candidate).expect("validate repoint obsolete option");
    assert_eq!(
        report.problems,
        vec![
            Problem {
                path: "core".to_string(),
                kind: ProblemKind::MissingRef,
                rule: None,
                fix: Some(Fix::Repoint {
                    reference: "nestopia@latest".to_string(),
                }),
                paths: Vec::new(),
            },
            Problem {
                path: "coreOptions.fceumm.fceumm_game_genie".to_string(),
                kind: ProblemKind::RemovedOption,
                rule: None,
                fix: Some(Fix::Drop),
                paths: Vec::new(),
            },
        ]
    );

    let result = repair_preset(&root, "nes", &candidate).expect("repair repoint obsolete option");
    let expected: BTreeMap<String, SelectionValue> =
        BTreeMap::from([("core".to_string(), value("nestopia@latest"))]);
    assert_eq!(result.selection, expected);
    assert_eq!(result.validation.status, ValidationStatus::Compatible);
    assert!(result.validation.problems.is_empty());
}

#[test]
fn reported_repoint_must_be_admissible_under_template() {
    let temp = TempRoot::from_fixture("repoint-inadmissible");
    let mut core = temp.read_json("catalog/retroarch/cores/nestopia-1.40.json");
    core.insert("name", Json::String("not-allowed".to_string()));
    core.insert("release", Json::String("1.0.0".to_string()));
    core.insert(
        "library",
        Json::String("/opt/nitropie/cores/not_allowed_libretro.so".to_string()),
    );
    field_mut(&mut core, "metadata")
        .insert("displayName", Json::String("Not allowed core".to_string()));
    temp.write_json("catalog/retroarch/cores/not-allowed-1.0.0.json", &core);
    temp.mutate("catalog/retroarch/aliases.json", |document| {
        let cores = field_mut(document, "cores");
        let mut aliases = Json::object();
        aliases.insert("latest", Json::String("1.0.0".to_string()));
        cores
            .as_object_mut()
            .expect("cores aliases")
            .insert("not-allowed".to_string(), aliases);
    });
    let root = Root::load(temp.path()).expect("inadmissible repoint root");
    let candidate = candidate_preset("nes-retroarch", vec![("core", text("not-allowed@old"))]);
    let report = validate_preset(&root, "nes", &candidate).expect("validate inadmissible repoint");
    assert_eq!(
        *single_problem(&report),
        Problem {
            path: "core".to_string(),
            kind: ProblemKind::MissingRef,
            rule: None,
            fix: None,
            paths: Vec::new(),
        }
    );
    let result = repair_preset(&root, "nes", &candidate).expect("repair inadmissible repoint");
    let expected: BTreeMap<String, SelectionValue> =
        BTreeMap::from([("core".to_string(), value("not-allowed@old"))]);
    assert_eq!(result.selection, expected);
    assert_eq!(result.validation.status, ValidationStatus::Incompatible);
    assert_eq!(
        result.validation.problems,
        vec![Problem {
            path: "core".to_string(),
            kind: ProblemKind::MissingRef,
            rule: None,
            fix: None,
            paths: Vec::new(),
        }]
    );
}

#[test]
fn load_rejects_missing_required_choice_defaults() {
    let cases = [
        (
            "templates/nes/retroarch.json",
            vec!["distribution", "default"],
            RETROARCH_TEMPLATE_SCHEMA_ID,
            "$.distribution: missing required property \"default\"",
        ),
        (
            "templates/nes/retroarch.json",
            vec!["cores", "default"],
            RETROARCH_TEMPLATE_SCHEMA_ID,
            "$.cores: missing required property \"default\"",
        ),
        (
            "templates/n64/mupen64plus-standalone.json",
            vec!["executable", "default"],
            GENERIC_TEMPLATE_SCHEMA_ID,
            "$.executable: missing required property \"default\"",
        ),
    ];
    for (index, (relative, path, schema, message)) in cases.into_iter().enumerate() {
        let temp = TempRoot::from_fixture(&format!("missing-choice-default-{}", index));
        temp.mutate(relative, |document| {
            let parent = field_mut(document, path[0]);
            parent
                .as_object_mut()
                .expect("choice object")
                .remove(path[1]);
        });
        let error = Root::load(temp.path()).expect_err("missing default must fail to load");
        assert_eq!(error.code(), "invalid_document");
        assert_eq!(
            error,
            DocumentError::InvalidDocument {
                location: relative.to_string(),
                schema: schema.to_string(),
                message: message.to_string(),
            }
        );
    }
}

#[test]
fn load_rejects_missing_or_null_required_slot_defaults_and_accepts_optional_null() {
    let temp = TempRoot::from_fixture("required-slot-null");
    temp.mutate("templates/nes/retroarch.json", |document| {
        let slots = array_mut(field_mut(document, "systemFiles"));
        *field_mut(&mut slots[0], "required") = Json::Bool(true);
    });
    let error = Root::load(temp.path()).expect_err("required slot with null default must fail");
    assert_eq!(
        error,
        DocumentError::InvalidDocument {
            location: "templates/nes/retroarch.json".to_string(),
            schema: RETROARCH_TEMPLATE_SCHEMA_ID.to_string(),
            message: "required system-file slot \"gamegenie\" needs a non-null default".to_string(),
        }
    );

    let temp = TempRoot::from_fixture("required-slot-missing-default");
    temp.mutate("templates/nes/retroarch.json", |document| {
        let slots = array_mut(field_mut(document, "systemFiles"));
        *field_mut(&mut slots[0], "required") = Json::Bool(true);
        slots[0]
            .as_object_mut()
            .expect("slot object")
            .remove("default");
    });
    let error = Root::load(temp.path()).expect_err("required slot without default must fail");
    assert_eq!(
        error,
        DocumentError::InvalidDocument {
            location: "templates/nes/retroarch.json".to_string(),
            schema: RETROARCH_TEMPLATE_SCHEMA_ID.to_string(),
            message: "$.systemFiles[0]: missing required property \"default\"".to_string(),
        }
    );

    let root = load_fixture();
    let optional_candidate = candidate_preset("nes-retroarch", Vec::new());
    let evaluation =
        evaluate(&root, "nes", &optional_candidate).expect("optional null slot must evaluate");
    assert_eq!(
        evaluation.config.value("systemFiles.gamegenie"),
        Some(&SelectionValue::Null)
    );
    let report = validate_preset(&root, "nes", &optional_candidate)
        .expect("optional null slot must validate");
    assert_eq!(report.status, ValidationStatus::Compatible);
    assert!(report.problems.is_empty());

    let temp = TempRoot::from_fixture("required-slot-valid-default");
    temp.mutate("templates/nes/retroarch.json", |document| {
        let slots = array_mut(field_mut(document, "systemFiles"));
        *field_mut(&mut slots[0], "required") = Json::Bool(true);
        *field_mut(&mut slots[0], "default") = Json::String("gamegenie-rom".to_string());
    });
    let root = Root::load(temp.path()).expect("required slot with valid default must load");
    let evaluation = evaluate(&root, "nes", &optional_candidate).expect("required slot default");
    assert_eq!(
        evaluation.config.value("systemFiles.gamegenie"),
        Some(&value("gamegenie-rom"))
    );
    let report = validate_preset(&root, "nes", &optional_candidate)
        .expect("required slot default must validate");
    assert_eq!(report.status, ValidationStatus::Compatible);
    assert!(report.problems.is_empty());
}
