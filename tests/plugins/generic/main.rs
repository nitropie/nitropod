//! Generic handler composition and real-binary stub golden tests.

#[path = "../../support/mod.rs"]
mod support;

#[path = "../../support/json.rs"]
mod support_json;

use nitropod::json::{parse, Json};
use nitropod::schema;
use nitropod::{evaluate, handler_for, LaunchPlan, Preset, Root, StdinPolicy};

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use support::TempRoot;

const BIN: &str = env!("CARGO_BIN_EXE_nitropod");
const PRESET_N64: &str = "presets/n64/0f1e2d3c-4b5a-5c6d-8e7f-000000000005.json";

struct Stubs {
    emulator: PathBuf,
    wrapper: PathBuf,
}

fn fixture(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(relative)
}

fn fixture_text(relative: &str) -> String {
    fs::read_to_string(fixture(relative)).unwrap_or_else(|error| panic!("{}: {}", relative, error))
}

fn json_object_mut<'a>(value: &'a mut Json, key: &str) -> &'a mut Json {
    value
        .as_object_mut()
        .unwrap_or_else(|| panic!("not an object while looking for {}", key))
        .get_mut(key)
        .unwrap_or_else(|| panic!("missing field {}", key))
}

fn json_array_mut(value: &mut Json) -> &mut Vec<Json> {
    match value {
        Json::Array(items) => items,
        _ => panic!("expected array"),
    }
}

fn configure_stubs(scratch: &TempRoot) -> Stubs {
    let bin = scratch.path().join("bin");
    fs::create_dir_all(&bin).expect("create bin");
    let emulator = bin.join("stub-emulator");
    fs::copy(fixture("generic/stub-emulator.sh"), &emulator).expect("copy emulator stub");
    fs::set_permissions(&emulator, fs::Permissions::from_mode(0o755)).expect("chmod emulator stub");
    let wrapper = bin.join("stub-gamemode");
    fs::copy(fixture("generic/stub-gamemode.sh"), &wrapper).expect("copy wrapper stub");
    fs::set_permissions(&wrapper, fs::Permissions::from_mode(0o755)).expect("chmod wrapper stub");
    scratch.mutate(
        "catalog/generic/executables/mupen64plus-2.6.0.json",
        |document| {
            document.insert(
                "exec",
                Json::String(emulator.to_string_lossy().into_owned()),
            );
        },
    );
    scratch.mutate("catalog/tools/gamemode-1.8.2.json", |document| {
        document.insert("exec", Json::String(wrapper.to_string_lossy().into_owned()));
    });
    Stubs { emulator, wrapper }
}

fn remove_gamemode_tool(scratch: &TempRoot) {
    fs::remove_file(scratch.path().join("catalog/tools/gamemode-1.8.2.json"))
        .expect("remove gamemode tool");
    scratch.mutate(support::TOOL_ALIASES_FIXTURE, |document| {
        document
            .as_object_mut()
            .expect("aliases object")
            .get_mut("tools")
            .and_then(|tools| tools.as_object_mut())
            .expect("tool aliases")
            .remove("gamemode");
    });
}

fn write_config(scratch: &TempRoot, name: &str, selection: Json) -> PathBuf {
    let directory = scratch.path().join("configs");
    fs::create_dir_all(&directory).expect("create configs");
    let path = directory.join(name);
    let mut document = Json::object();
    document.insert("schema", Json::String("nitropod.preset".to_string()));
    document.insert("version", Json::Number(1));
    document.insert(
        "uuid",
        Json::String("11111111-2222-5333-8444-555555555555".to_string()),
    );
    document.insert("name", Json::String(name.to_string()));
    document.insert("origin", Json::String("user".to_string()));
    document.insert(
        "template",
        Json::String("n64-mupen64plus-standalone".to_string()),
    );
    document.insert("selection", selection);
    fs::write(&path, format!("{}\n", document.to_pretty_string())).expect("write config");
    path
}

fn make_content(scratch: &TempRoot, name: &str) -> PathBuf {
    let media = scratch.path().join("media");
    fs::create_dir_all(&media).expect("create media");
    let content = media.join(name);
    fs::write(&content, b"content-bytes").expect("write content");
    content
}

fn run_command(scratch: &TempRoot, args: &[String]) -> Output {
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

#[allow(clippy::too_many_arguments)]
fn run_generic(
    scratch: &TempRoot,
    root: &Path,
    system: &str,
    config: &Path,
    content: &Path,
    emulator_record: &Path,
    wrapper_record: &Path,
    emulator_exit: &str,
) -> Output {
    let home = scratch.path().join("home");
    let runtime = scratch.path().join("runtime");
    let tmp = scratch.path().join("tmp");
    fs::create_dir_all(&home).expect("create HOME");
    fs::create_dir_all(&runtime).expect("create XDG_RUNTIME_DIR");
    fs::create_dir_all(&tmp).expect("create TMPDIR");
    Command::new(BIN)
        .arg("--root")
        .arg(root)
        .args(["run", "--system", system, "--config"])
        .arg(config)
        .arg("--")
        .arg(content)
        .env("HOME", &home)
        .env("XDG_RUNTIME_DIR", &runtime)
        .env("TMPDIR", &tmp)
        .env("EMULATOR_RECORD", emulator_record)
        .env("GAMEMODE_RECORD", wrapper_record)
        .env("EMULATOR_EXIT", emulator_exit)
        .output()
        .expect("run nitropod binary")
}

fn root_args(root: &Path, rest: &[&str]) -> Vec<String> {
    let mut args = vec!["--root".to_string(), root.to_string_lossy().into_owned()];
    args.extend(rest.iter().map(|value| (*value).to_string()));
    args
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
        "stdout must be empty: {}",
        String::from_utf8_lossy(&output.stdout)
    );
    let stderr = String::from_utf8(output.stderr).expect("stderr utf8");
    let document = parse(stderr.trim()).expect("stderr JSON error");
    schema::validate_schema("error", &document).expect("error schema");
    document
}

fn recorded_lines(path: &Path) -> Vec<String> {
    fs::read_to_string(path)
        .unwrap_or_else(|error| panic!("read record {:?}: {}", path, error))
        .lines()
        .map(str::to_string)
        .collect()
}

fn golden_lines(relative: &str, replacements: &[(&str, &str)]) -> Vec<String> {
    let mut text = fixture_text(relative);
    for (from, to) in replacements {
        text = text.replace(from, to);
    }
    text.lines().map(str::to_string).collect()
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

fn preset_with_selection(selection: Json) -> Preset {
    let mut document = Json::object();
    document.insert("schema", Json::String("nitropod.preset".to_string()));
    document.insert("version", Json::Number(1));
    document.insert(
        "uuid",
        Json::String("11111111-2222-5333-8444-555555555555".to_string()),
    );
    document.insert("name", Json::String("gamemode".to_string()));
    document.insert("origin", Json::String("user".to_string()));
    document.insert(
        "template",
        Json::String("n64-mupen64plus-standalone".to_string()),
    );
    document.insert("selection", selection);
    Preset::from_json(&document).expect("preset")
}

fn preset_with_gamemode(on: bool) -> Preset {
    let mut selection = Json::object();
    selection.insert(
        "options.gamemode",
        Json::String(if on { "on" } else { "off" }.to_string()),
    );
    preset_with_selection(selection)
}

fn compose_generic(root: &Root, preset: &Preset, content: &Path, launch_dir: &Path) -> LaunchPlan {
    let evaluation = evaluate(root, "n64", preset).expect("evaluate generic preset");
    let template = root
        .template("n64-mupen64plus-standalone")
        .expect("generic template");
    handler_for(template)
        .compose(root, template, &evaluation.config, content, launch_dir)
        .expect("compose generic plan")
}

#[test]
fn compose_generic_plan_plain_and_gamemode_wrapper() {
    let scratch = TempRoot::from_fixture("generic-plan");
    let stubs = configure_stubs(&scratch);
    let root = Root::load(scratch.path()).expect("load generic root");
    let content = make_content(&scratch, "My Game (USA);$(echo nope).z64");
    let launch_dir = scratch.path().join("planned-launch");

    let plain_preset = root
        .presets
        .get("0f1e2d3c-4b5a-5c6d-8e7f-000000000005")
        .expect("n64 preset");
    let plain = compose_generic(&root, plain_preset, &content, &launch_dir);
    assert_eq!(plain.program, stubs.emulator.to_string_lossy());
    assert_eq!(
        plain.args,
        vec!["--fullscreen".to_string(), "%ROM%".to_string()]
    );
    assert_eq!(plain.rom, Some(content.clone()));
    assert!(plain.prefix_args.is_empty());
    assert!(plain.files.is_empty());
    assert!(plain.links.is_empty());
    assert_eq!(plain.stdin, StdinPolicy::Inherit);
    assert!(!launch_dir.exists());

    let wrapper_preset = preset_with_gamemode(true);
    let wrapped = compose_generic(&root, &wrapper_preset, &content, &launch_dir);
    assert_eq!(wrapped.program, stubs.wrapper.to_string_lossy());
    assert_eq!(
        wrapped.prefix_args,
        vec![stubs.emulator.to_string_lossy().into_owned()]
    );
    assert_eq!(
        wrapped.args,
        vec!["--fullscreen".to_string(), "%ROM%".to_string()]
    );
    assert_eq!(wrapped.rom, Some(content.clone()));
    assert!(wrapped.files.is_empty());
    assert!(wrapped.links.is_empty());
    assert_eq!(wrapped.stdin, StdinPolicy::Inherit);
    assert!(!launch_dir.exists());

    let off_preset = preset_with_gamemode(false);
    let off = compose_generic(&root, &off_preset, &content, &launch_dir);
    assert_eq!(off.program, stubs.emulator.to_string_lossy());
    assert_eq!(
        off.args,
        vec!["--fullscreen".to_string(), "%ROM%".to_string()]
    );
    assert!(off.prefix_args.is_empty());
}

#[test]
fn wrap_with_requires_covering_rule_at_load() {
    let scratch = TempRoot::from_fixture("generic-wrap-rule-mismatch");
    configure_stubs(&scratch);
    scratch.mutate("templates/n64/mupen64plus-standalone.json", |document| {
        let rules = json_array_mut(json_object_mut(document, "rules"));
        *json_object_mut(json_object_mut(&mut rules[0], "requires"), "tool") =
            Json::String("gamemode@1.8.2".to_string());
    });
    let error = Root::load(scratch.path()).expect_err("wrap without matching rule must fail");
    assert_eq!(error.code(), "invalid_document");
    assert_eq!(
        error.to_string(),
        "invalid \"nitropod.generic.template\" document at templates/n64/mupen64plus-standalone.json: wrapWith tool \"gamemode@latest\" on option \"options.gamemode\" value \"on\" needs an unconditional matching requires-tool rule"
    );

    let scratch = TempRoot::from_fixture("generic-wrap-no-rule");
    configure_stubs(&scratch);
    scratch.mutate("templates/n64/mupen64plus-standalone.json", |document| {
        document.insert("rules", Json::Array(Vec::new()));
    });
    let error = Root::load(scratch.path()).expect_err("wrap without any rule must fail");
    assert_eq!(error.code(), "invalid_document");
    assert!(error
        .to_string()
        .contains("needs an unconditional matching requires-tool rule"));

    let scratch = TempRoot::from_fixture("generic-wrap-conditional-rule");
    configure_stubs(&scratch);
    remove_gamemode_tool(&scratch);
    scratch.mutate("templates/n64/mupen64plus-standalone.json", |document| {
        let rules = json_array_mut(json_object_mut(document, "rules"));
        rules[0].insert(
            "when",
            parse(r#"[{"path": "options.extra", "equals": "on"}]"#)
                .expect("conditional when predicate"),
        );
    });
    let error =
        Root::load(scratch.path()).expect_err("conditional-only coverage must be rejected at load");
    assert_eq!(error.code(), "invalid_document");
    assert_eq!(
        error.to_string(),
        "invalid \"nitropod.generic.template\" document at templates/n64/mupen64plus-standalone.json: wrapWith tool \"gamemode@latest\" on option \"options.gamemode\" value \"on\" needs an unconditional matching requires-tool rule"
    );

    let scratch = TempRoot::from_fixture("generic-wrap-bad-apply-value");
    configure_stubs(&scratch);
    scratch.mutate("templates/n64/mupen64plus-standalone.json", |document| {
        let options = json_object_mut(document, "options");
        let gamemode = json_object_mut(options, "gamemode");
        json_object_mut(gamemode, "apply").insert("maybe", Json::Array(Vec::new()));
    });
    let error = Root::load(scratch.path()).expect_err("apply value outside enum must fail");
    assert_eq!(error.code(), "invalid_document");
    assert!(error
        .to_string()
        .contains("apply value \"maybe\" is not one of its values"));

    let scratch = TempRoot::from_fixture("generic-wrap-other-action");
    configure_stubs(&scratch);
    scratch.mutate("templates/n64/mupen64plus-standalone.json", |document| {
        let options = json_object_mut(document, "options");
        let gamemode = json_object_mut(options, "gamemode");
        let actions = json_array_mut(json_object_mut(json_object_mut(gamemode, "apply"), "on"));
        actions[0] = parse(r##"{"action": "contentSuffix", "suffix": "#X"}"##)
            .expect("unsupported generic action");
    });
    let error =
        Root::load(scratch.path()).expect_err("generic apply schema must reject other actions");
    assert_eq!(error.code(), "invalid_document");
}

#[test]
fn two_wraps_apply_in_option_then_action_order() {
    let scratch = TempRoot::from_fixture("generic-two-wraps");
    let stubs = configure_stubs(&scratch);
    scratch.write_json(
        "catalog/tools/outertool-1.0.0.json",
        &parse(
            r#"{
              "schema": "nitropod.tool",
              "version": 1,
              "name": "outertool",
              "release": "1.0.0",
              "exec": "/opt/nitropie/bin/outertool"
            }"#,
        )
        .expect("outertool"),
    );
    scratch.mutate(support::TOOL_ALIASES_FIXTURE, |document| {
        let tools = json_object_mut(document, "tools")
            .as_object_mut()
            .expect("tool aliases");
        let mut table = Json::object();
        table.insert("latest", Json::String("1.0.0".to_string()));
        tools.insert("outertool".to_string(), table);
    });
    scratch.mutate("templates/n64/mupen64plus-standalone.json", |document| {
        let options = json_object_mut(document, "options");
        options.insert(
            "aa_outer",
            parse(
                r#"{
                      "type": {"enum": ["off", "on"]},
                      "default": "off",
                      "metadata": {"label": "Outer wrap"},
                      "apply": {
                        "on": [{"action": "wrapWith", "tool": "outertool@latest"}],
                        "off": []
                      }
                    }"#,
            )
            .expect("outer option"),
        );
        let rules = json_array_mut(json_object_mut(document, "rules"));
        rules.push(
            parse(
                r#"{
                      "id": "outer_required",
                      "if": {"path": "options.aa_outer", "equals": "on"},
                      "requires": {"tool": "outertool@latest"}
                    }"#,
            )
            .expect("outer rule"),
        );
    });
    let root = Root::load(scratch.path()).expect("load two-wrap root");
    let content = make_content(&scratch, "test.z64");
    let launch_dir = scratch.path().join("planned-launch");
    let selection =
        parse(r#"{"options.aa_outer": "on", "options.gamemode": "on"}"#).expect("selection");
    let preset = preset_with_selection(selection);
    let evaluation = evaluate(&root, "n64", &preset).expect("evaluate two wraps");
    let template = root
        .template("n64-mupen64plus-standalone")
        .expect("generic template");
    let plan = handler_for(template)
        .compose(&root, template, &evaluation.config, &content, &launch_dir)
        .expect("compose two wraps");
    assert_eq!(plan.program, stubs.wrapper.to_string_lossy());
    assert_eq!(
        plan.prefix_args,
        vec![
            "/opt/nitropie/bin/outertool".to_string(),
            stubs.emulator.to_string_lossy().into_owned(),
        ]
    );
    assert_eq!(
        plan.args,
        vec!["--fullscreen".to_string(), "%ROM%".to_string()]
    );
    assert_eq!(plan.rom, Some(content));
}

#[test]
fn another_tool_rule_on_same_trigger_does_not_change_wrapper() {
    let scratch = TempRoot::from_fixture("generic-other-tool-rule");
    let stubs = configure_stubs(&scratch);
    scratch.mutate("templates/n64/mupen64plus-standalone.json", |document| {
        let rules = json_array_mut(json_object_mut(document, "rules"));
        rules.push(
            parse(
                r#"{
                      "id": "helper_required",
                      "if": {"path": "options.gamemode", "equals": "on"},
                      "when": [{"path": "options.gamemode", "equals": "on"}],
                      "requires": {"tool": "helper@latest"}
                    }"#,
            )
            .expect("helper rule"),
        );
    });
    let root = Root::load(scratch.path()).expect("load helper-rule root");
    let preset = preset_with_gamemode(true);
    let report = nitropod::validate_preset(&root, "n64", &preset).expect("validate helper rule");
    assert_eq!(report.status, nitropod::ValidationStatus::Incompatible);
    assert_eq!(
        report.problems,
        vec![nitropod::Problem {
            path: "options.gamemode".to_string(),
            kind: nitropod::ProblemKind::RuleViolated,
            rule: Some("helper_required".to_string()),
            fix: None,
            paths: vec![
                "options.gamemode".to_string(),
                "options.gamemode".to_string(),
            ],
        }]
    );
    let content = make_content(&scratch, "test.z64");
    let launch_dir = scratch.path().join("planned-launch");
    let plan = compose_generic(&root, &preset, &content, &launch_dir);
    assert_eq!(plan.program, stubs.wrapper.to_string_lossy());
    assert_eq!(
        plan.prefix_args,
        vec![stubs.emulator.to_string_lossy().into_owned()]
    );
    assert_eq!(
        plan.args,
        vec!["--fullscreen".to_string(), "%ROM%".to_string()]
    );
}

#[test]
fn wrapper_target_with_literal_rom_token_stays_literal() {
    let scratch = TempRoot::from_fixture("generic-literal-target-token");
    configure_stubs(&scratch);
    let token_target = scratch.path().join("bin").join("emulator-%ROM%");
    fs::copy(fixture("generic/stub-emulator.sh"), &token_target).expect("copy token target stub");
    fs::set_permissions(&token_target, fs::Permissions::from_mode(0o755))
        .expect("chmod token target stub");
    scratch.mutate(
        "catalog/generic/executables/mupen64plus-2.6.0.json",
        |document| {
            document.insert(
                "exec",
                Json::String(token_target.to_string_lossy().into_owned()),
            );
        },
    );
    let content = make_content(&scratch, "test.z64");
    let mut selection = Json::object();
    selection.insert("options.gamemode", Json::String("on".to_string()));
    let config = write_config(&scratch, "gamemode-on.json", selection);
    let emulator_record = scratch.path().join("emulator-record");
    let wrapper_record = scratch.path().join("wrapper-record");
    let output = run_generic(
        &scratch,
        scratch.path(),
        "n64",
        &config,
        &content,
        &emulator_record,
        &wrapper_record,
        "0",
    );
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
    let content_string = content.to_string_lossy().into_owned();
    let target_string = token_target.to_string_lossy().into_owned();
    assert_eq!(
        recorded_lines(&emulator_record),
        vec!["--fullscreen".to_string(), content_string.clone()]
    );
    assert_eq!(
        recorded_lines(&wrapper_record),
        vec![target_string, "--fullscreen".to_string(), content_string]
    );
}

#[test]
fn run_golden_generic_plain_stub() {
    let scratch = TempRoot::from_fixture("generic-golden-plain");
    let _stubs = configure_stubs(&scratch);
    let content = make_content(&scratch, "My Game (USA);$(echo nope) & 'x'.z64");
    let config = scratch.path().join(PRESET_N64);
    let emulator_record = scratch.path().join("emulator-record");
    let wrapper_record = scratch.path().join("wrapper-record");
    let output = run_generic(
        &scratch,
        scratch.path(),
        "n64",
        &config,
        &content,
        &emulator_record,
        &wrapper_record,
        "13",
    );
    assert_eq!(
        output.status.code(),
        Some(13),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
    let content_string = content.to_string_lossy().into_owned();
    assert_eq!(
        recorded_lines(&emulator_record),
        golden_lines(
            "generic/golden-plain-argv.txt",
            &[("@CONTENT@", &content_string)]
        )
    );
    assert!(!wrapper_record.exists());
}

#[test]
fn run_golden_generic_gamemode_wrapper_stub() {
    let scratch = TempRoot::from_fixture("generic-golden-wrapper");
    let stubs = configure_stubs(&scratch);
    let content = make_content(&scratch, "My Game (USA);$(echo nope) & 'x'.z64");
    let mut selection = Json::object();
    selection.insert("options.gamemode", Json::String("on".to_string()));
    let config = write_config(&scratch, "gamemode-on.json", selection);
    let emulator_record = scratch.path().join("emulator-record");
    let wrapper_record = scratch.path().join("wrapper-record");
    let output = run_generic(
        &scratch,
        scratch.path(),
        "n64",
        &config,
        &content,
        &emulator_record,
        &wrapper_record,
        "9",
    );
    assert_eq!(
        output.status.code(),
        Some(9),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
    let content_string = content.to_string_lossy().into_owned();
    let emulator_string = stubs.emulator.to_string_lossy().into_owned();
    assert_eq!(
        recorded_lines(&emulator_record),
        golden_lines(
            "generic/golden-plain-argv.txt",
            &[("@CONTENT@", &content_string)]
        )
    );
    assert_eq!(
        recorded_lines(&wrapper_record),
        golden_lines(
            "generic/golden-gamemode-argv.txt",
            &[
                ("@EMULATOR@", &emulator_string),
                ("@CONTENT@", &content_string),
            ]
        )
    );
}

#[test]
fn run_supports_multiple_and_absent_rom_placeholders() {
    let scratch = TempRoot::from_fixture("generic-placeholders");
    let _stubs = configure_stubs(&scratch);
    let content = make_content(&scratch, "My Game (USA);$(echo nope).z64");
    let content_string = content.to_string_lossy().into_owned();
    let config = scratch.path().join(PRESET_N64);
    let emulator_record = scratch.path().join("emulator-record");
    let wrapper_record = scratch.path().join("wrapper-record");
    scratch.mutate("templates/n64/mupen64plus-standalone.json", |document| {
        document.insert(
            "args",
            parse(r#"["--first=%ROM%", "%ROM%", "--both=%ROM%:%ROM%"]"#)
                .expect("multiple placeholder args"),
        );
    });
    let output = run_generic(
        &scratch,
        scratch.path(),
        "n64",
        &config,
        &content,
        &emulator_record,
        &wrapper_record,
        "0",
    );
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        recorded_lines(&emulator_record),
        vec![
            format!("--first={}", content_string),
            content_string.clone(),
            format!("--both={}:{}", content_string, content_string),
        ]
    );
    assert!(!wrapper_record.exists());

    scratch.mutate("templates/n64/mupen64plus-standalone.json", |document| {
        document.insert(
            "args",
            parse(r#"["--no-content", "--flag"]"#).expect("absent placeholder args"),
        );
    });
    let output = run_generic(
        &scratch,
        scratch.path(),
        "n64",
        &config,
        &content,
        &emulator_record,
        &wrapper_record,
        "0",
    );
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        recorded_lines(&emulator_record),
        vec!["--no-content".to_string(), "--flag".to_string()]
    );
    assert!(!wrapper_record.exists());
}

#[test]
fn validate_and_options_report_missing_gamemode_tool_unavailable() {
    let scratch = TempRoot::from_fixture("generic-missing-tool-report");
    let _stubs = configure_stubs(&scratch);
    remove_gamemode_tool(&scratch);
    let mut selection = Json::object();
    selection.insert("options.gamemode", Json::String("on".to_string()));
    let config = write_config(&scratch, "gamemode-on.json", selection);
    let config_text = config.to_string_lossy().into_owned();

    let output = run_command(
        &scratch,
        &root_args(
            scratch.path(),
            &["validate", "--system", "n64", "--config", &config_text],
        ),
    );
    let validation = success_document(output);
    assert_eq!(
        validation.get("schema").and_then(Json::as_str),
        Some("nitropod.validate-result")
    );
    assert_eq!(
        validation.get("status").and_then(Json::as_str),
        Some("incompatible")
    );
    assert_eq!(
        validation.get("template").and_then(Json::as_str),
        Some("n64-mupen64plus-standalone")
    );
    assert_eq!(
        validation.get("problems"),
        Some(
            &parse(
                r#"[{
                  "path": "options.gamemode",
                  "kind": "rule-violated",
                  "rule": "gamemode_required",
                  "paths": ["options.gamemode"],
                  "value": "on"
                }]"#
            )
            .expect("validation problem")
        )
    );
    schema::validate_schema("validate-result", &validation).expect("validation schema");

    let output = run_command(
        &scratch,
        &root_args(
            scratch.path(),
            &["options", "--system", "n64", "--config", &config_text],
        ),
    );
    let options = success_document(output);
    assert_eq!(
        options.get("schema").and_then(Json::as_str),
        Some("nitropod.options")
    );
    schema::validate_schema("options", &options).expect("options schema");
    let gamemode = row(&options, "options.gamemode");
    assert_eq!(
        gamemode.get("availability"),
        Some(
            &parse(r#"{"available": false, "reason": "gamemode_required"}"#).expect("availability")
        )
    );
    assert_eq!(
        gamemode.get("problems"),
        Some(
            &parse(
                r#"[{
                  "kind": "rule-violated",
                  "message": "rule requirement is not satisfied",
                  "rule": "gamemode_required",
                  "paths": ["options.gamemode"]
                }]"#
            )
            .expect("row problems")
        )
    );
    assert_eq!(
        row(&options, "executable").get("availability"),
        Some(&parse(r#"{"available": true}"#).expect("availability"))
    );

    scratch.write_json(
        "presentation/n64/mupen64plus-standalone.json",
        &parse(
            r#"{
              "schema": "nitropod.presentation",
              "version": 1,
              "template": "n64-mupen64plus-standalone",
              "rows": [],
              "errors": {"gamemode_required": "Install GameMode"}
            }"#,
        )
        .expect("generic presentation"),
    );
    let output = run_command(
        &scratch,
        &root_args(
            scratch.path(),
            &["options", "--system", "n64", "--config", &config_text],
        ),
    );
    let options = success_document(output);
    schema::validate_schema("options", &options).expect("options schema");
    let gamemode = row(&options, "options.gamemode");
    assert_eq!(
        gamemode.get("availability"),
        Some(
            &parse(r#"{"available": false, "reason": "Install GameMode"}"#).expect("availability")
        )
    );
    assert_eq!(
        gamemode
            .get("problems")
            .and_then(Json::as_array)
            .and_then(|problems| problems.first())
            .and_then(|problem| problem.get("message"))
            .and_then(Json::as_str),
        Some("Install GameMode")
    );
}

fn set_optional_gamemode(scratch: &TempRoot, optional: bool, default: &str, clear_rules: bool) {
    scratch.mutate("templates/n64/mupen64plus-standalone.json", |document| {
        {
            let options = json_object_mut(document, "options");
            let gamemode = json_object_mut(options, "gamemode");
            gamemode.insert("default", Json::String(default.to_string()));
            let actions = json_array_mut(json_object_mut(json_object_mut(gamemode, "apply"), "on"));
            actions[0]
                .as_object_mut()
                .expect("wrapWith action object")
                .insert("optional".to_string(), Json::Bool(optional));
        }
        if clear_rules {
            document.insert("rules", Json::Array(Vec::new()));
        }
    });
}

#[test]
fn optional_wrap_with_tool_present_wraps_like_strict() {
    let scratch = TempRoot::from_fixture("generic-optional-present");
    let stubs = configure_stubs(&scratch);
    set_optional_gamemode(&scratch, true, "on", true);
    let root = Root::load(scratch.path()).expect("load optional root");
    let content = make_content(&scratch, "test.z64");
    let launch_dir = scratch.path().join("planned-launch");
    let preset = preset_with_selection(Json::object());
    let plan = compose_generic(&root, &preset, &content, &launch_dir);
    assert_eq!(plan.program, stubs.wrapper.to_string_lossy());
    assert_eq!(
        plan.prefix_args,
        vec![stubs.emulator.to_string_lossy().into_owned()]
    );
    assert!(plan.notes.is_empty());
    assert_eq!(
        plan.args,
        vec!["--fullscreen".to_string(), "%ROM%".to_string()]
    );

    let config = write_config(&scratch, "default-on.json", Json::object());
    let emulator_record = scratch.path().join("emulator-record");
    let wrapper_record = scratch.path().join("wrapper-record");
    let output = run_generic(
        &scratch,
        scratch.path(),
        "n64",
        &config,
        &content,
        &emulator_record,
        &wrapper_record,
        "0",
    );
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
    let content_string = content.to_string_lossy().into_owned();
    let emulator_string = stubs.emulator.to_string_lossy().into_owned();
    assert_eq!(
        recorded_lines(&emulator_record),
        vec!["--fullscreen".to_string(), content_string.clone()]
    );
    assert_eq!(
        recorded_lines(&wrapper_record),
        vec![emulator_string, "--fullscreen".to_string(), content_string]
    );
}

#[test]
fn optional_wrap_with_tool_absent_is_compatible_and_runs_unwrapped() {
    let scratch = TempRoot::from_fixture("generic-optional-absent");
    configure_stubs(&scratch);
    remove_gamemode_tool(&scratch);
    set_optional_gamemode(&scratch, true, "on", true);
    let content = make_content(&scratch, "test.z64");
    let config = write_config(&scratch, "default-on.json", Json::object());
    let config_text = config.to_string_lossy().into_owned();

    let output = run_command(
        &scratch,
        &root_args(
            scratch.path(),
            &["validate", "--system", "n64", "--config", &config_text],
        ),
    );
    let validation = success_document(output);
    assert_eq!(
        validation.get("status").and_then(Json::as_str),
        Some("compatible")
    );
    assert_eq!(validation.get("problems"), Some(&Json::Array(Vec::new())));

    let output = run_command(
        &scratch,
        &root_args(
            scratch.path(),
            &["options", "--system", "n64", "--config", &config_text],
        ),
    );
    let options = success_document(output);
    let gamemode = row(&options, "options.gamemode");
    assert_eq!(
        gamemode.get("availability"),
        Some(&parse(r#"{"available": true}"#).expect("availability"))
    );
    assert_eq!(gamemode.get("default").and_then(Json::as_str), Some("on"));
    assert_eq!(gamemode.get("value").and_then(Json::as_str), Some("on"));
    assert_eq!(gamemode.get("problems"), Some(&Json::Array(Vec::new())));

    let emulator_record = scratch.path().join("emulator-record");
    let wrapper_record = scratch.path().join("wrapper-record");
    let output = run_generic(
        &scratch,
        scratch.path(),
        "n64",
        &config,
        &content,
        &emulator_record,
        &wrapper_record,
        "0",
    );
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "nitropod: wrapper tool \"gamemode@latest\" is not applied: unknown tool ref \"gamemode@latest\" at <resolve>\n"
    );
    let content_string = content.to_string_lossy().into_owned();
    assert_eq!(
        recorded_lines(&emulator_record),
        vec!["--fullscreen".to_string(), content_string]
    );
    assert!(!wrapper_record.exists());
}

#[test]
fn compose_strict_missing_gamemode_tool_keeps_required_tool_error() {
    let scratch = TempRoot::from_fixture("generic-strict-missing-compose");
    configure_stubs(&scratch);
    remove_gamemode_tool(&scratch);
    let root = Root::load(scratch.path()).expect("load strict root");
    let content = make_content(&scratch, "test.z64");
    let launch_dir = scratch.path().join("planned-launch");
    let evaluation = evaluate(&root, "n64", &preset_with_gamemode(true)).expect("evaluate");
    let template = root
        .template("n64-mupen64plus-standalone")
        .expect("generic template");
    let error = handler_for(template)
        .compose(&root, template, &evaluation.config, &content, &launch_dir)
        .expect_err("strict wrapper without tool must fail");
    assert_eq!(error.code(), "config_error");
    assert_eq!(
        error.to_string(),
        "required tool \"gamemode@latest\" is unavailable: unknown tool ref \"gamemode@latest\" at <resolve>"
    );
}

#[test]
fn optional_wrap_with_requires_tool_rule_is_rejected_at_load() {
    let scratch = TempRoot::from_fixture("generic-optional-rule");
    configure_stubs(&scratch);
    set_optional_gamemode(&scratch, true, "off", false);
    let error = Root::load(scratch.path()).expect_err("optional wrapper with rule must fail");
    assert_eq!(error.code(), "invalid_document");
    assert_eq!(
        error.to_string(),
        "invalid \"nitropod.generic.template\" document at templates/n64/mupen64plus-standalone.json: optional wrapWith tool \"gamemode@latest\" on option \"options.gamemode\" value \"on\" must not have an unconditional matching requires-tool rule"
    );
}

#[test]
fn run_missing_gamemode_tool_refuses_before_exec() {
    let scratch = TempRoot::from_fixture("generic-missing-tool-run");
    let _stubs = configure_stubs(&scratch);
    remove_gamemode_tool(&scratch);
    let content = make_content(&scratch, "test.z64");
    let mut selection = Json::object();
    selection.insert("options.gamemode", Json::String("on".to_string()));
    let config = write_config(&scratch, "gamemode-on.json", selection);
    let emulator_record = scratch.path().join("emulator-record");
    let wrapper_record = scratch.path().join("wrapper-record");
    let output = run_generic(
        &scratch,
        scratch.path(),
        "n64",
        &config,
        &content,
        &emulator_record,
        &wrapper_record,
        "0",
    );
    let error = error_document(output);
    assert_eq!(
        error.get("code").and_then(Json::as_str),
        Some("config_error")
    );
    assert_eq!(
        error.get("path").and_then(Json::as_str),
        Some("options.gamemode")
    );
    assert_eq!(
        error.get("message").and_then(Json::as_str),
        Some("preset is incompatible: options.gamemode: rule-violated (rule gamemode_required)")
    );
    assert!(!emulator_record.exists());
    assert!(!wrapper_record.exists());
    assert!(!scratch.path().join("runtime/nitropod").exists());
}
