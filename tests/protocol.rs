//! Protocol v2 real-binary tests.

mod support;

#[path = "support/json.rs"]
mod support_json;

use nitropod::json::{parse, Json};
use nitropod::schema;
use nitropod::{options_document, Root};

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use support::{fixture_root, TempRoot};
use support_json::{array_mut, field_mut, fixture_json, object_mut};

const BIN: &str = env!("CARGO_BIN_EXE_nitropod");
const PRESET_FCEUMM: &str = "presets/nes/0f1e2d3c-4b5a-5c6d-8e7f-000000000001.json";
const PRESET_GAMEGENIE: &str = "presets/nes/0f1e2d3c-4b5a-5c6d-8e7f-000000000002.json";

fn run_binary(scratch: &TempRoot, args: &[String]) -> Output {
    let home = scratch.path().join("home");
    let runtime = scratch.path().join("runtime");
    let tmp = scratch.path().join("tmp");
    fs::create_dir_all(&home).expect("create HOME");
    fs::create_dir_all(&runtime).expect("create XDG_RUNTIME_DIR");
    fs::create_dir_all(&tmp).expect("create TMPDIR");
    Command::new(BIN)
        .args(args)
        .env("HOME", &home)
        .env("XDG_RUNTIME_DIR", &runtime)
        .env("TMPDIR", &tmp)
        .output()
        .expect("run nitropod binary")
}

fn root_args(root: &Path, rest: &[&str]) -> Vec<String> {
    let mut args = vec!["--root".to_string(), root.to_string_lossy().into_owned()];
    args.extend(rest.iter().map(|value| (*value).to_string()));
    args
}

fn config_args(root: &Path, command: &str, config: &Path) -> Vec<String> {
    root_args(
        root,
        &[
            command,
            "--system",
            "nes",
            "--config",
            &config.to_string_lossy(),
        ],
    )
}

fn success_document(output: Output) -> Json {
    assert!(
        output.status.success(),
        "status {:?}, stderr: {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        output.stderr.is_empty(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).expect("stdout utf8");
    parse(&stdout).unwrap_or_else(|error| panic!("stdout is not one JSON document: {}", error))
}

fn error_document(output: Output) -> Json {
    assert_eq!(
        output.status.code(),
        Some(78),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        output.stdout.is_empty(),
        "stdout must be empty on error: {}",
        String::from_utf8_lossy(&output.stdout)
    );
    let stderr = String::from_utf8(output.stderr).expect("stderr utf8");
    let value = parse(stderr.trim()).unwrap_or_else(|error| {
        panic!("stderr is not one JSON document ({}): {:?}", error, stderr)
    });
    schema::validate_schema("error", &value).expect("error matches schema");
    value
}

fn assert_schema_document(
    document: &Json,
    schema_name: &str,
    schema_id: &str,
    expected_version: i64,
) {
    assert_eq!(
        document.get("schema").and_then(Json::as_str),
        Some(schema_id)
    );
    assert_eq!(
        document.get("version").and_then(Json::as_i64),
        Some(expected_version)
    );
    schema::validate_schema(schema_name, document)
        .unwrap_or_else(|error| panic!("{}: {}", schema_id, error));
}

fn fixture_file(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(relative)
}

fn write_config(scratch: &TempRoot, name: &str, document: &Json) -> PathBuf {
    let directory = scratch.path().join("configs");
    fs::create_dir_all(&directory).expect("create config directory");
    let path = directory.join(name);
    fs::write(&path, format!("{}\n", document.to_pretty_string())).expect("write config");
    path
}

fn snapshot_file(path: &Path) -> (Vec<u8>, u64, Vec<String>) {
    let bytes = fs::read(path).expect("read source file");
    let metadata = fs::metadata(path).expect("source metadata");
    let directory = path.parent().expect("source directory");
    let mut entries: Vec<String> = fs::read_dir(directory)
        .expect("read source directory")
        .map(|entry| {
            entry
                .expect("source entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    entries.sort();
    (bytes, metadata.len(), entries)
}

fn row<'a>(document: &'a Json, path: &str) -> &'a Json {
    document
        .get("rows")
        .and_then(Json::as_array)
        .expect("rows")
        .iter()
        .find(|row| row.get("path").and_then(Json::as_str) == Some(path))
        .unwrap_or_else(|| panic!("missing row {}", path))
}

fn set_option_value_labels(
    scratch: &TempRoot,
    relative: &str,
    container: &str,
    labels: &[(&str, &str)],
) {
    scratch.mutate(relative, |document| {
        let options = array_mut(field_mut(document, container));
        let metadata = field_mut(&mut options[0], "metadata");
        let mut map = Json::object();
        for (value, label) in labels {
            map.insert(*value, Json::String((*label).to_string()));
        }
        metadata.insert("valueLabels", map);
    });
}

fn presentation_row_mut<'a>(document: &'a mut Json, path: &str) -> &'a mut Json {
    let rows = array_mut(field_mut(document, "rows"));
    rows.iter_mut()
        .find(|row| row.get("path").and_then(Json::as_str) == Some(path))
        .unwrap_or_else(|| panic!("missing presentation row {}", path))
}

fn make_presentation_row_choice(scratch: &TempRoot, path: &str) {
    scratch.mutate("presentation/nes/retroarch.json", |document| {
        object_mut(presentation_row_mut(document, path)).remove("widget");
    });
}

fn set_presentation_row_values(scratch: &TempRoot, path: &str, values: &[(&str, &str)]) {
    scratch.mutate("presentation/nes/retroarch.json", |document| {
        let mut map = Json::object();
        for (value, label) in values {
            map.insert(*value, Json::String((*label).to_string()));
        }
        presentation_row_mut(document, path).insert("values", map);
    });
}

#[test]
fn protocol_schemas_are_published_for_nitropod_documents() {
    for (name, id, suffix, version) in [
        ("options", "nitropod.options", "options", 2),
        ("presets", "nitropod.presets", "presets", 1),
        (
            "validate-result",
            "nitropod.validate-result",
            "validate-result",
            1,
        ),
        ("error", "nitropod.error", "error", 1),
    ] {
        let text = schema::schema_text(name).expect("protocol schema text");
        let schema_value = parse(text).expect("schema is valid JSON");
        assert_eq!(
            schema_value.get("$id").and_then(Json::as_str),
            Some(format!("urn:nitropie:nitropod:{}:{}", suffix, version).as_str())
        );
        assert_eq!(
            schema_value
                .get("properties")
                .and_then(|properties| properties.get("schema"))
                .and_then(|schema| schema.get("const"))
                .and_then(Json::as_str),
            Some(id)
        );
        assert_eq!(
            schema_value
                .get("properties")
                .and_then(|properties| properties.get("version"))
                .and_then(|version| version.get("const"))
                .and_then(Json::as_i64),
            Some(version)
        );
        assert!(schema::validate_schema(name, &Json::Null).is_err());
    }
}

#[test]
fn options_without_config_emits_exact_presentation_rows() {
    let scratch = TempRoot::from_fixture("protocol-options-default");
    let output = run_binary(
        &scratch,
        &root_args(&fixture_root(), &["options", "--system", "nes"]),
    );
    let document = success_document(output);
    assert_schema_document(&document, "options", "nitropod.options", 2);
    let expected = parse(
        r#"{
          "schema": "nitropod.options",
          "version": 2,
          "system": "nes",
          "template": "nes-retroarch",
          "rows": [
            {
              "path": "core",
              "widget": "choice",
              "label": "Emulator core",
              "choices": [
                {"value": "fceumm@latest", "label": "Nintendo - NES / Famicom (FCEUmm)"},
                {"value": "nestopia@latest", "label": "Nintendo - NES / Famicom (Nestopia UE)"},
                {"value": "quicknes@latest", "label": "Nintendo - NES / Famicom (QuickNES)"}
              ],
              "value": "fceumm@latest",
              "explicit": false,
              "default": "fceumm@latest",
              "availability": {"available": true},
              "problems": []
            },
            {
              "path": "config.video_threaded",
              "widget": "switch",
              "label": "Threaded video",
              "group": ["Video"],
              "on": "true",
              "off": "false",
              "value": "false",
              "explicit": false,
              "default": "false",
              "availability": {"available": true},
              "problems": []
            },
            {
              "path": "coreOptions.fceumm.fceumm_game_genie",
              "widget": "switch",
              "label": "Lock-on Game Genie",
              "group": ["Core Options", "Cheats"],
              "on": "enabled",
              "off": "disabled",
              "value": "disabled",
              "explicit": false,
              "default": "disabled",
              "availability": {"available": true},
              "problems": []
            },
            {
              "path": "systemFiles.gamegenie",
              "widget": "choice",
              "label": "Game Genie ROM",
              "group": ["System Files"],
              "choices": [
                {"value": "gamegenie-rom", "label": "Game Genie (1990)"},
                {"value": null, "label": "None"}
              ],
              "value": null,
              "explicit": false,
              "default": null,
              "availability": {"available": true},
              "problems": []
            },
            {
              "path": "distribution",
              "widget": "choice",
              "label": "RetroArch",
              "choices": [
                {"value": "retroarch@latest", "label": "RetroArch"}
              ],
              "value": "retroarch@latest",
              "explicit": false,
              "default": "retroarch@latest",
              "availability": {"available": true},
              "problems": []
            }
          ]
        }"#,
    )
    .expect("expected options JSON");
    assert_eq!(document, expected);
}

#[test]
fn options_document_uses_metadata_value_labels_with_presentation_precedence_and_raw_fallback() {
    const DISTRIBUTION: &str = "catalog/retroarch/distributions/retroarch-1.21.0.json";
    const FCEUMM_CORE: &str = "catalog/retroarch/cores/fceumm-fb919fb.json";
    const CONFIG_ROW: &str = "config.video_threaded";
    const CORE_ROW: &str = "coreOptions.fceumm.fceumm_game_genie";

    let scratch = TempRoot::from_fixture("protocol-value-labels");
    make_presentation_row_choice(&scratch, CONFIG_ROW);
    make_presentation_row_choice(&scratch, CORE_ROW);

    let root = Root::load(scratch.path()).expect("root without value labels loads");
    let document = options_document(&root, "nes", None).expect("options without value labels");
    assert_eq!(
        row(&document, CONFIG_ROW).get("choices"),
        Some(
            &parse(r#"[{"value":"true","label":"true"},{"value":"false","label":"false"}]"#)
                .expect("raw config choices")
        )
    );
    assert_eq!(
        row(&document, CORE_ROW).get("choices"),
        Some(
            &parse(
                r#"[{"value":"disabled","label":"disabled"},{"value":"enabled","label":"enabled"}]"#
            )
            .expect("raw core choices")
        )
    );

    set_option_value_labels(
        &scratch,
        DISTRIBUTION,
        "config",
        &[("true", "On"), ("false", "Off")],
    );
    set_option_value_labels(
        &scratch,
        FCEUMM_CORE,
        "options",
        &[("disabled", "Off"), ("enabled", "On")],
    );
    let root = Root::load(scratch.path()).expect("root with value labels loads");
    let document = options_document(&root, "nes", None).expect("options with value labels");
    assert_eq!(
        row(&document, CONFIG_ROW).get("choices"),
        Some(
            &parse(r#"[{"value":"true","label":"On"},{"value":"false","label":"Off"}]"#)
                .expect("metadata config choices")
        )
    );
    assert_eq!(
        row(&document, CORE_ROW).get("choices"),
        Some(
            &parse(r#"[{"value":"disabled","label":"Off"},{"value":"enabled","label":"On"}]"#)
                .expect("metadata core choices")
        )
    );

    set_option_value_labels(&scratch, DISTRIBUTION, "config", &[("false", "Off")]);
    let root = Root::load(scratch.path()).expect("root with partial value labels loads");
    let document = options_document(&root, "nes", None).expect("options with partial labels");
    assert_eq!(
        row(&document, CONFIG_ROW).get("choices"),
        Some(
            &parse(r#"[{"value":"true","label":"true"},{"value":"false","label":"Off"}]"#)
                .expect("partial metadata config choices")
        )
    );

    set_option_value_labels(
        &scratch,
        DISTRIBUTION,
        "config",
        &[("true", "On"), ("false", "Off")],
    );
    set_presentation_row_values(&scratch, CONFIG_ROW, &[("true", "Threaded on")]);
    set_presentation_row_values(&scratch, CORE_ROW, &[("enabled", "Cheat on")]);
    let root = Root::load(scratch.path()).expect("root with presentation values loads");
    let document =
        options_document(&root, "nes", None).expect("options with presentation override");
    assert_eq!(
        row(&document, CONFIG_ROW).get("choices"),
        Some(
            &parse(r#"[{"value":"true","label":"Threaded on"},{"value":"false","label":"Off"}]"#)
                .expect("presentation override config choices")
        )
    );
    assert_eq!(
        row(&document, CORE_ROW).get("choices"),
        Some(
            &parse(
                r#"[{"value":"disabled","label":"Off"},{"value":"enabled","label":"Cheat on"}]"#
            )
            .expect("presentation override core choices")
        )
    );
}

#[test]
fn options_with_config_marks_explicit_values_and_keeps_defaults() {
    let scratch = TempRoot::from_fixture("protocol-options-config");
    let config = fixture_root().join(PRESET_GAMEGENIE);
    let output = run_binary(&scratch, &config_args(&fixture_root(), "options", &config));
    let document = success_document(output);
    assert_schema_document(&document, "options", "nitropod.options", 2);
    assert_eq!(
        document.get("template").and_then(Json::as_str),
        Some("nes-retroarch")
    );
    let core = row(&document, "core");
    assert_eq!(
        core.get("value").and_then(Json::as_str),
        Some("fceumm@latest")
    );
    assert_eq!(core.get("explicit").and_then(Json::as_bool), Some(false));
    let threaded = row(&document, "config.video_threaded");
    assert_eq!(threaded.get("value").and_then(Json::as_str), Some("false"));
    assert_eq!(
        threaded.get("explicit").and_then(Json::as_bool),
        Some(false)
    );
    let genie = row(&document, "coreOptions.fceumm.fceumm_game_genie");
    assert_eq!(genie.get("value").and_then(Json::as_str), Some("enabled"));
    assert_eq!(
        genie.get("default").and_then(Json::as_str),
        Some("disabled")
    );
    assert_eq!(genie.get("explicit").and_then(Json::as_bool), Some(true));
    let slot = row(&document, "systemFiles.gamegenie");
    assert_eq!(
        slot.get("value").and_then(Json::as_str),
        Some("gamegenie-rom")
    );
    assert_eq!(slot.get("default"), Some(&Json::Null));
    assert_eq!(slot.get("explicit").and_then(Json::as_bool), Some(true));
    assert_eq!(
        slot.get("problems")
            .and_then(Json::as_array)
            .map(<[Json]>::len),
        Some(0)
    );
}

#[test]
fn options_lists_templates_only_when_system_has_several() {
    let scratch = TempRoot::from_fixture("protocol-options-templates");
    let mut retroarch = scratch.read_json("templates/nes/retroarch.json");
    retroarch.insert("id", Json::String("n64-retroarch".to_string()));
    retroarch.insert("system", Json::String("n64".to_string()));
    scratch.write_json("templates/n64/retroarch.json", &retroarch);
    scratch.mutate("systems/n64.json", |document| {
        document
            .as_object_mut()
            .expect("system index")
            .get_mut("templates")
            .and_then(|value| match value {
                Json::Array(items) => Some(items),
                _ => None,
            })
            .expect("templates")
            .push(Json::String("n64-retroarch".to_string()));
    });
    let output = run_binary(
        &scratch,
        &root_args(scratch.path(), &["options", "--system", "n64"]),
    );
    let document = success_document(output);
    assert_schema_document(&document, "options", "nitropod.options", 2);
    assert_eq!(
        document.get("template").and_then(Json::as_str),
        Some("n64-mupen64plus-standalone")
    );
    let templates = document
        .get("templates")
        .and_then(Json::as_array)
        .expect("templates list");
    assert_eq!(
        templates,
        &vec![
            parse(r#"{"id":"n64-mupen64plus-standalone","label":"Mupen64Plus (standalone)"}"#)
                .expect("template"),
            parse(r#"{"id":"n64-retroarch","label":"RetroArch"}"#).expect("template"),
        ]
    );
    assert_eq!(
        row(&document, "executable")
            .get("label")
            .and_then(Json::as_str),
        Some("Mupen64Plus (standalone)")
    );
    assert_eq!(
        row(&document, "options.gamemode")
            .get("label")
            .and_then(Json::as_str),
        Some("Game mode")
    );

    let mut preset = Json::object();
    preset.insert("schema", Json::String("nitropod.preset".to_string()));
    preset.insert("version", Json::Number(1));
    preset.insert(
        "uuid",
        Json::String("11111111-2222-5333-8444-555555555555".to_string()),
    );
    preset.insert("name", Json::String("n64-retroarch".to_string()));
    preset.insert("origin", Json::String("user".to_string()));
    preset.insert("template", Json::String("n64-retroarch".to_string()));
    let mut selection = Json::object();
    selection.insert("core", Json::String("nestopia@latest".to_string()));
    preset.insert("selection", selection);
    let config = write_config(&scratch, "n64-retroarch.json", &preset);
    let output = run_binary(
        &scratch,
        &root_args(
            scratch.path(),
            &[
                "options",
                "--system",
                "n64",
                "--config",
                &config.to_string_lossy(),
            ],
        ),
    );
    let configured = success_document(output);
    assert_schema_document(&configured, "options", "nitropod.options", 2);
    assert_eq!(
        configured.get("template").and_then(Json::as_str),
        Some("n64-retroarch")
    );
    assert_eq!(
        configured
            .get("templates")
            .and_then(Json::as_array)
            .map(<[Json]>::len),
        Some(2)
    );
    assert_eq!(
        row(&configured, "core").get("value").and_then(Json::as_str),
        Some("nestopia@latest")
    );
    assert_eq!(
        row(&configured, "core")
            .get("explicit")
            .and_then(Json::as_bool),
        Some(true)
    );
}

#[test]
fn presets_embeds_full_indexed_preset_documents_and_system_default() {
    let scratch = TempRoot::from_fixture("protocol-presets");
    let output = run_binary(
        &scratch,
        &root_args(&fixture_root(), &["presets", "--system", "nes"]),
    );
    let document = success_document(output);
    assert_schema_document(&document, "presets", "nitropod.presets", 1);
    let presets = document
        .get("presets")
        .and_then(Json::as_array)
        .expect("presets");
    assert_eq!(presets.len(), 4);
    let expected = vec![
        fixture_json(PRESET_FCEUMM),
        fixture_json(PRESET_GAMEGENIE),
        fixture_json("presets/nes/0f1e2d3c-4b5a-5c6d-8e7f-000000000003.json"),
        fixture_json("presets/nes/0f1e2d3c-4b5a-5c6d-8e7f-000000000004.json"),
    ];
    assert_eq!(presets, &expected);
    for preset in presets {
        assert_schema_document(preset, "preset", "nitropod.preset", 1);
    }
    assert_eq!(
        document.get("systemDefault").and_then(Json::as_str),
        Some("0f1e2d3c-4b5a-5c6d-8e7f-000000000001")
    );
}

#[test]
fn validate_reports_compatible_and_incompatible_problems_with_fixes() {
    let scratch = TempRoot::from_fixture("protocol-validate");
    let compatible = fixture_root().join(PRESET_GAMEGENIE);
    let output = run_binary(
        &scratch,
        &config_args(&fixture_root(), "validate", &compatible),
    );
    let document = success_document(output);
    assert_schema_document(&document, "validate-result", "nitropod.validate-result", 1);
    assert_eq!(
        document.get("status").and_then(Json::as_str),
        Some("compatible")
    );
    assert_eq!(
        document.get("template").and_then(Json::as_str),
        Some("nes-retroarch")
    );
    assert_eq!(document.get("problems"), Some(&Json::Array(Vec::new())));

    let broken = parse(
        r#"{
          "schema": "nitropod.preset",
          "version": 1,
          "uuid": "0f1e2d3c-4b5a-5c6d-8e7f-000000000002",
          "name": "broken",
          "origin": "user",
          "template": "nes-retroarch",
          "selection": {
            "config.removed_flag": "true",
            "config.video_threaded": "maybe",
            "core": "fceumm@removed",
            "coreOptions.fceumm.fceumm_game_genie": "enabled"
          }
        }"#,
    )
    .expect("broken preset");
    let config = write_config(&scratch, "broken.json", &broken);
    let output = run_binary(&scratch, &config_args(&fixture_root(), "validate", &config));
    let result = success_document(output);
    assert_schema_document(&result, "validate-result", "nitropod.validate-result", 1);
    assert_eq!(
        result.get("status").and_then(Json::as_str),
        Some("incompatible")
    );
    let expected_problems = parse(
        r#"[
          {
            "path": "config.removed_flag",
            "kind": "removed-option",
            "value": "true",
            "fix": {"kind": "drop"}
          },
          {
            "path": "config.video_threaded",
            "kind": "value-not-allowed",
            "value": "maybe",
            "fix": {"kind": "reset", "to": "false"}
          },
          {
            "path": "core",
            "kind": "missing-ref",
            "value": "fceumm@removed",
            "fix": {"kind": "repoint", "to": "fceumm@latest"}
          },
          {
            "path": "systemFiles.gamegenie",
            "kind": "rule-violated",
            "rule": "game_genie_rom_required",
            "paths": [
              "coreOptions.fceumm.fceumm_game_genie",
              "systemFiles.gamegenie"
            ]
          }
        ]"#,
    )
    .expect("expected problems");
    assert_eq!(result.get("problems"), Some(&expected_problems));

    let options_output = run_binary(&scratch, &config_args(&fixture_root(), "options", &config));
    let options = success_document(options_output);
    assert_schema_document(&options, "options", "nitropod.options", 2);
    let slot_problems = row(&options, "systemFiles.gamegenie")
        .get("problems")
        .and_then(Json::as_array)
        .expect("row problems");
    assert_eq!(slot_problems.len(), 1);
    assert_eq!(
        slot_problems[0].get("kind").and_then(Json::as_str),
        Some("rule-violated")
    );
    assert_eq!(
        slot_problems[0].get("rule").and_then(Json::as_str),
        Some("game_genie_rom_required")
    );
    assert_eq!(
        slot_problems[0].get("message").and_then(Json::as_str),
        Some("Lock-on Game Genie needs the Game Genie ROM.")
    );
    assert_eq!(
        slot_problems[0]
            .get("paths")
            .and_then(Json::as_array)
            .map(<[Json]>::len),
        Some(2)
    );
    let threaded_problems = row(&options, "config.video_threaded")
        .get("problems")
        .and_then(Json::as_array)
        .expect("threaded problems");
    assert_eq!(
        threaded_problems,
        &vec![parse(
            r#"{
              "kind": "value-not-allowed",
              "message": "value is not allowed",
              "fix": {"kind": "reset", "to": "false"}
            }"#
        )
        .expect("problem")]
    );
}

#[test]
fn repair_prints_repaired_preset_and_leaves_source_untouched() {
    let scratch = TempRoot::from_fixture("protocol-repair");
    let original = parse(
        r#"{
          "schema": "nitropod.preset",
          "version": 1,
          "uuid": "0f1e2d3c-4b5a-5c6d-8e7f-000000000002",
          "name": "broken",
          "origin": "user",
          "aliases": ["lr-broken"],
          "template": "nes-retroarch",
          "selection": {
            "config.removed_flag": "true",
            "config.video_threaded": "maybe",
            "core": "fceumm@removed",
            "coreOptions.fceumm.fceumm_game_genie": "enabled"
          }
        }"#,
    )
    .expect("original preset");
    let config = write_config(&scratch, "repair-source.json", &original);
    let before = snapshot_file(&config);
    let output = run_binary(&scratch, &config_args(&fixture_root(), "repair", &config));
    let repaired = success_document(output);
    assert_schema_document(&repaired, "preset", "nitropod.preset", 1);
    let expected = parse(
        r#"{
          "schema": "nitropod.preset",
          "version": 1,
          "uuid": "0f1e2d3c-4b5a-5c6d-8e7f-000000000002",
          "name": "broken",
          "origin": "user",
          "aliases": ["lr-broken"],
          "template": "nes-retroarch",
          "selection": {
            "core": "fceumm@latest",
            "coreOptions.fceumm.fceumm_game_genie": "enabled"
          }
        }"#,
    )
    .expect("expected repaired preset");
    assert_eq!(repaired, expected);
    assert_eq!(snapshot_file(&config), before);
}

#[test]
fn presentation_falls_back_to_catalog_metadata_then_raw_path() {
    let scratch = TempRoot::from_fixture("protocol-presentation-fallback");
    fs::remove_file(scratch.path().join("presentation/nes/retroarch.json"))
        .expect("remove presentation document");
    let config = fixture_root().join(PRESET_GAMEGENIE);
    let output = run_binary(&scratch, &config_args(scratch.path(), "options", &config));
    let document = success_document(output);
    assert_schema_document(&document, "options", "nitropod.options", 2);
    let paths: Vec<&str> = document
        .get("rows")
        .and_then(Json::as_array)
        .expect("rows")
        .iter()
        .map(|row| row.get("path").and_then(Json::as_str).expect("path"))
        .collect();
    assert_eq!(
        paths,
        vec![
            "distribution",
            "config.video_threaded",
            "core",
            "coreOptions.fceumm.fceumm_game_genie",
            "systemFiles.gamegenie"
        ]
    );
    assert_eq!(
        row(&document, "distribution")
            .get("label")
            .and_then(Json::as_str),
        Some("RetroArch")
    );
    assert_eq!(
        row(&document, "config.video_threaded")
            .get("label")
            .and_then(Json::as_str),
        Some("Threaded Video")
    );
    assert_eq!(
        row(&document, "config.video_threaded")
            .get("widget")
            .and_then(Json::as_str),
        Some("choice")
    );
    assert!(row(&document, "config.video_threaded").get("on").is_none());
    assert_eq!(
        row(&document, "core").get("label").and_then(Json::as_str),
        Some("Nintendo - NES / Famicom (FCEUmm)")
    );
    assert_eq!(
        row(&document, "coreOptions.fceumm.fceumm_game_genie")
            .get("label")
            .and_then(Json::as_str),
        Some("Game Genie Add-On")
    );
    assert_eq!(
        row(&document, "systemFiles.gamegenie")
            .get("label")
            .and_then(Json::as_str),
        Some("Game Genie add-on cartridge")
    );
    assert_eq!(
        row(&document, "systemFiles.gamegenie").get("choices"),
        Some(
            &parse(
                r#"[
                  {"value": "gamegenie-rom", "label": "Game Genie add-on cartridge"},
                  {"value": null, "label": "null"}
                ]"#,
            )
            .expect("choices")
        )
    );

    let output = run_binary(
        &scratch,
        &root_args(scratch.path(), &["options", "--system", "nes"]),
    );
    let defaulted = success_document(output);
    assert_schema_document(&defaulted, "options", "nitropod.options", 2);
    let slot = row(&defaulted, "systemFiles.gamegenie");
    assert_eq!(
        slot.get("label").and_then(Json::as_str),
        Some("systemFiles.gamegenie")
    );
    assert_eq!(slot.get("value"), Some(&Json::Null));
    assert_eq!(slot.get("default"), Some(&Json::Null));
}

#[test]
fn validate_rejects_stored_v1_and_too_new_documents_without_reading_them() {
    let scratch = TempRoot::from_fixture("protocol-v1-validation");
    for (fixture, expected_kind, expected_template) in [
        ("protocol/v1-option-set.json", "unknown-schema", Json::Null),
        (
            "protocol/v1-launch-presets.json",
            "unknown-schema",
            Json::Null,
        ),
        ("protocol/unknown-schema.json", "unknown-schema", Json::Null),
        ("protocol/schema-too-new.json", "schema-too-new", Json::Null),
    ] {
        let config = fixture_file(fixture);
        let before = snapshot_file(&config);
        let output = run_binary(&scratch, &config_args(&fixture_root(), "validate", &config));
        let document = success_document(output);
        assert_schema_document(&document, "validate-result", "nitropod.validate-result", 1);
        assert_eq!(
            document.get("status").and_then(Json::as_str),
            Some("incompatible"),
            "{}",
            fixture
        );
        assert_eq!(
            document.get("template"),
            Some(&expected_template),
            "{}",
            fixture
        );
        assert_eq!(
            document.get("problems"),
            Some(
                &parse(&format!(r#"[{{"path":"$","kind":"{}"}}]"#, expected_kind))
                    .expect("problem")
            ),
            "{}",
            fixture
        );
        let keys: Vec<&str> = document
            .as_object()
            .expect("object")
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(
            keys,
            vec!["problems", "schema", "status", "system", "template", "version"]
        );
        assert_eq!(snapshot_file(&config), before);
    }
}

#[test]
fn validate_reports_unknown_template_as_incompatible() {
    let scratch = TempRoot::from_fixture("protocol-unknown-template");
    let preset = parse(
        r#"{
          "schema": "nitropod.preset",
          "version": 1,
          "uuid": "0f1e2d3c-4b5a-5c6d-8e7f-000000000099",
          "name": "missing-template",
          "origin": "user",
          "template": "missing-template",
          "selection": {}
        }"#,
    )
    .expect("preset");
    let config = write_config(&scratch, "unknown-template.json", &preset);
    let output = run_binary(&scratch, &config_args(&fixture_root(), "validate", &config));
    let document = success_document(output);
    assert_schema_document(&document, "validate-result", "nitropod.validate-result", 1);
    assert_eq!(
        document.get("status").and_then(Json::as_str),
        Some("incompatible")
    );
    assert_eq!(
        document.get("problems"),
        Some(&parse(r#"[{"path":"template","kind":"unknown-template"}]"#).expect("problems"))
    );
}

#[test]
fn run_validates_before_dispatch() {
    let scratch = TempRoot::from_fixture("protocol-run-dispatch");
    let broken = parse(
        r#"{
          "schema": "nitropod.preset",
          "version": 1,
          "uuid": "0f1e2d3c-4b5a-5c6d-8e7f-000000000002",
          "name": "rule-broken",
          "origin": "user",
          "template": "nes-retroarch",
          "selection": {
            "coreOptions.fceumm.fceumm_game_genie": "enabled"
          }
        }"#,
    )
    .expect("broken preset");
    let broken_config = write_config(&scratch, "run-broken.json", &broken);
    let output = run_binary(
        &scratch,
        &root_args(
            &fixture_root(),
            &[
                "run",
                "--system",
                "nes",
                "--config",
                &broken_config.to_string_lossy(),
                "--",
                "/tmp/test.nes",
            ],
        ),
    );
    let error = error_document(output);
    assert_eq!(
        error.get("code").and_then(Json::as_str),
        Some("config_error")
    );
    assert_eq!(
        error.get("path").and_then(Json::as_str),
        Some("systemFiles.gamegenie")
    );
    assert_eq!(
        error.get("message").and_then(Json::as_str),
        Some("preset is incompatible: systemFiles.gamegenie: rule-violated (rule game_genie_rom_required)")
    );
    let runtime = scratch.path().join("runtime");
    assert!(!runtime.join("nitropod").exists());

    let malformed_config = fixture_file("protocol/malformed.txt");
    let output = run_binary(
        &scratch,
        &root_args(
            &fixture_root(),
            &[
                "run",
                "--system",
                "nes",
                "--config",
                &malformed_config.to_string_lossy(),
                "--",
                "/tmp/test.nes",
            ],
        ),
    );
    let error = error_document(output);
    assert_eq!(
        error.get("code").and_then(Json::as_str),
        Some("invalid_document")
    );
    assert_eq!(
        error.get("path").and_then(Json::as_str),
        Some(malformed_config.to_string_lossy().as_ref())
    );
    assert!(!runtime.join("nitropod").exists());
}

#[test]
fn removed_v1_entry_points_and_usage_fail_with_named_json_errors() {
    let scratch = TempRoot::from_fixture("protocol-cli-errors");
    let config = fixture_root().join(PRESET_FCEUMM);
    let output = run_binary(
        &scratch,
        &root_args(
            &fixture_root(),
            &[
                "migrate",
                "--system",
                "nes",
                "--config",
                &config.to_string_lossy(),
            ],
        ),
    );
    let error = error_document(output);
    assert_eq!(error.get("code").and_then(Json::as_str), Some("usage"));

    let output = run_binary(
        &scratch,
        &[
            "--emulator".to_string(),
            "fake".to_string(),
            "options".to_string(),
            "--system".to_string(),
            "nes".to_string(),
        ],
    );
    let error = error_document(output);
    assert_eq!(error.get("code").and_then(Json::as_str), Some("usage"));

    let output = run_binary(
        &scratch,
        &[
            "options".to_string(),
            "--system".to_string(),
            "nes".to_string(),
        ],
    );
    let error = error_document(output);
    assert_eq!(error.get("code").and_then(Json::as_str), Some("usage"));

    let missing_root = scratch.path().join("missing-root");
    let output = run_binary(
        &scratch,
        &root_args(&missing_root, &["options", "--system", "nes"]),
    );
    let error = error_document(output);
    assert_eq!(
        error.get("code").and_then(Json::as_str),
        Some("missing_directory")
    );
    assert_eq!(
        error.get("path").and_then(Json::as_str),
        Some(missing_root.to_string_lossy().as_ref())
    );

    let v1_config = fixture_file("protocol/v1-option-set.json");
    let output = run_binary(
        &scratch,
        &root_args(
            &fixture_root(),
            &[
                "options",
                "--system",
                "nes",
                "--config",
                &v1_config.to_string_lossy(),
            ],
        ),
    );
    let error = error_document(output);
    assert_eq!(
        error.get("code").and_then(Json::as_str),
        Some("unknown_schema_id")
    );

    let malformed_config = fixture_file("protocol/malformed.txt");
    let output = run_binary(
        &scratch,
        &config_args(&fixture_root(), "validate", &malformed_config),
    );
    let error = error_document(output);
    assert_eq!(
        error.get("code").and_then(Json::as_str),
        Some("invalid_document")
    );
}

#[test]
fn validate_maps_type_changed_to_contract_kind_and_rejects_non_contract_schema_kinds() {
    let scratch = TempRoot::from_fixture("protocol-type-changed-wire");
    let preset = parse(
        r#"{
          "schema": "nitropod.preset",
          "version": 1,
          "uuid": "0f1e2d3c-4b5a-5c6d-8e7f-000000000002",
          "name": "null-options",
          "origin": "user",
          "template": "nes-retroarch",
          "selection": {
            "config.video_threaded": null,
            "coreOptions.fceumm.fceumm_game_genie": null
          }
        }"#,
    )
    .expect("preset");
    let config = write_config(&scratch, "null-options.json", &preset);
    let output = run_binary(&scratch, &config_args(&fixture_root(), "validate", &config));
    let document = success_document(output);
    assert_schema_document(&document, "validate-result", "nitropod.validate-result", 1);
    let expected_problems = parse(
        r#"[
          {
            "path": "config.video_threaded",
            "kind": "value-not-allowed",
            "value": null,
            "fix": {"kind": "reset", "to": "false"}
          },
          {
            "path": "coreOptions.fceumm.fceumm_game_genie",
            "kind": "value-not-allowed",
            "value": null,
            "fix": {"kind": "reset", "to": "disabled"}
          }
        ]"#,
    )
    .expect("expected problems");
    assert_eq!(document.get("problems"), Some(&expected_problems));

    let mut rejected = document.clone();
    rejected
        .as_object_mut()
        .expect("result object")
        .get_mut("problems")
        .and_then(|value| match value {
            Json::Array(items) => items.first_mut(),
            _ => None,
        })
        .expect("first problem")
        .insert("kind", Json::String("type-changed".to_string()));
    assert!(schema::validate_schema("validate-result", &rejected).is_err());
    rejected
        .as_object_mut()
        .expect("result object")
        .get_mut("problems")
        .and_then(|value| match value {
            Json::Array(items) => items.first_mut(),
            _ => None,
        })
        .expect("first problem")
        .insert("kind", Json::String("not-a-contract-kind".to_string()));
    assert!(schema::validate_schema("validate-result", &rejected).is_err());

    let output = run_binary(&scratch, &config_args(&fixture_root(), "options", &config));
    let options = success_document(output);
    assert_schema_document(&options, "options", "nitropod.options", 2);
    let mut broken_options = options;
    broken_options
        .as_object_mut()
        .expect("options object")
        .get_mut("rows")
        .and_then(|value| match value {
            Json::Array(items) => items
                .iter_mut()
                .find(|row| row.get("path").and_then(Json::as_str) == Some("config.video_threaded"))
                .and_then(|row| row.as_object_mut())
                .and_then(|row| row.get_mut("problems"))
                .and_then(|value| match value {
                    Json::Array(items) => items.first_mut(),
                    _ => None,
                }),
            _ => None,
        })
        .expect("config row problem")
        .insert("kind", Json::String("type-changed".to_string()));
    assert!(schema::validate_schema("options", &broken_options).is_err());
}

#[test]
fn options_emit_strings_for_type_changed_non_slot_rows_and_null_for_valid_slot() {
    let scratch = TempRoot::from_fixture("protocol-null-row-values");
    let preset = parse(
        r#"{
          "schema": "nitropod.preset",
          "version": 1,
          "uuid": "0f1e2d3c-4b5a-5c6d-8e7f-000000000002",
          "name": "null-options",
          "origin": "user",
          "template": "nes-retroarch",
          "selection": {
            "config.video_threaded": null,
            "coreOptions.fceumm.fceumm_game_genie": null,
            "systemFiles.gamegenie": null
          }
        }"#,
    )
    .expect("nes preset");
    let config = write_config(&scratch, "nes-null-options.json", &preset);
    let output = run_binary(&scratch, &config_args(&fixture_root(), "options", &config));
    let document = success_document(output);
    assert_schema_document(&document, "options", "nitropod.options", 2);
    let threaded = row(&document, "config.video_threaded");
    assert_eq!(
        threaded.get("value"),
        Some(&Json::String("false".to_string()))
    );
    assert_eq!(threaded.get("explicit").and_then(Json::as_bool), Some(true));
    assert_eq!(
        threaded.get("problems"),
        Some(
            &parse(
                r#"[{
                  "kind": "value-not-allowed",
                  "message": "value is not allowed",
                  "fix": {"kind": "reset", "to": "false"}
                }]"#
            )
            .expect("problems")
        )
    );
    let genie = row(&document, "coreOptions.fceumm.fceumm_game_genie");
    assert_eq!(
        genie.get("value"),
        Some(&Json::String("disabled".to_string()))
    );
    assert_eq!(
        genie.get("problems"),
        Some(
            &parse(
                r#"[{
                  "kind": "value-not-allowed",
                  "message": "value is not allowed",
                  "fix": {"kind": "reset", "to": "disabled"}
                }]"#
            )
            .expect("problems")
        )
    );
    let slot = row(&document, "systemFiles.gamegenie");
    assert_eq!(slot.get("value"), Some(&Json::Null));
    assert_eq!(slot.get("default"), Some(&Json::Null));
    assert_eq!(slot.get("explicit").and_then(Json::as_bool), Some(true));
    assert_eq!(slot.get("problems"), Some(&Json::Array(Vec::new())));

    let generic = parse(
        r#"{
          "schema": "nitropod.preset",
          "version": 1,
          "uuid": "0f1e2d3c-4b5a-5c6d-8e7f-000000000006",
          "name": "null-gamemode",
          "origin": "user",
          "template": "n64-mupen64plus-standalone",
          "selection": {
            "options.gamemode": null
          }
        }"#,
    )
    .expect("generic preset");
    let generic_config = write_config(&scratch, "n64-null-options.json", &generic);
    let output = run_binary(
        &scratch,
        &root_args(
            &fixture_root(),
            &[
                "options",
                "--system",
                "n64",
                "--config",
                &generic_config.to_string_lossy(),
            ],
        ),
    );
    let generic_options = success_document(output);
    assert_schema_document(&generic_options, "options", "nitropod.options", 2);
    let gamemode = row(&generic_options, "options.gamemode");
    assert_eq!(
        gamemode.get("value"),
        Some(&Json::String("off".to_string()))
    );
    assert_eq!(
        gamemode.get("default"),
        Some(&Json::String("off".to_string()))
    );
    assert_eq!(gamemode.get("explicit").and_then(Json::as_bool), Some(true));
    assert_eq!(
        gamemode.get("problems"),
        Some(
            &parse(
                r#"[{
                  "kind": "value-not-allowed",
                  "message": "value is not allowed",
                  "fix": {"kind": "reset", "to": "off"}
                }]"#
            )
            .expect("problems")
        )
    );
}

#[test]
fn malformed_empty_schema_header_is_named_error_while_nonempty_legacy_is_incompatible() {
    let scratch = TempRoot::from_fixture("protocol-empty-schema");
    let empty_schema = fixture_file("protocol/empty-schema.json");
    let before = snapshot_file(&empty_schema);
    let output = run_binary(
        &scratch,
        &config_args(&fixture_root(), "validate", &empty_schema),
    );
    let error = error_document(output);
    assert_eq!(
        error.get("code").and_then(Json::as_str),
        Some("invalid_document")
    );
    assert_eq!(
        error.get("path").and_then(Json::as_str),
        Some(empty_schema.to_string_lossy().as_ref())
    );
    let message = error
        .get("message")
        .and_then(Json::as_str)
        .expect("message");
    assert!(message.contains(empty_schema.to_string_lossy().as_ref()));
    assert!(message.contains("must be a non-empty string"));
    assert_eq!(snapshot_file(&empty_schema), before);

    let legacy = fixture_file("protocol/v1-option-set.json");
    let legacy_before = snapshot_file(&legacy);
    let output = run_binary(&scratch, &config_args(&fixture_root(), "validate", &legacy));
    let document = success_document(output);
    assert_schema_document(&document, "validate-result", "nitropod.validate-result", 1);
    assert_eq!(
        document.get("status").and_then(Json::as_str),
        Some("incompatible")
    );
    assert_eq!(
        document.get("problems"),
        Some(&parse(r#"[{"path":"$","kind":"unknown-schema"}]"#).expect("problems"))
    );
    assert_eq!(snapshot_file(&legacy), legacy_before);
}
