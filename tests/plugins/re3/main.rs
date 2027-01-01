//! Integration tests for the standalone re3 template, protocol, validation, and handler.

#[path = "../../support/mod.rs"]
mod support;

#[path = "../../support/json.rs"]
mod support_json;

#[path = "../../support/display_tool.rs"]
mod display_tool;

use nitropod::json::{parse, Json};
use nitropod::schema;
use nitropod::{Re3Template, Root, RE3_TEMPLATE_SCHEMA_ID};

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use support::TempRoot;

const BIN: &str = env!("CARGO_BIN_EXE_nitropod");
const PRESET_ID: &str = "0f1e2d3c-4b5a-5c6d-8e7f-0000000000a5";
const GAME_DIR: &str = "Grand Theft Auto III";

const STUB: &str = r#"#!/bin/sh
{
  printf 'PWD=%s\n' "$(pwd)"
  printf 'HOME=%s\n' "$HOME"
  printf 'USERFILES=%s\n' "$RE3_USERFILES"
  printf 'INI=%s\n' "$RE3_INI"
  printf 'SET=%s\n' "$RE3_SET"
  printf 'TXD_IMG=%s\n' "$RE3_TXD_IMG"
  printf 'TXD_DIR=%s\n' "$RE3_TXD_DIR"
  printf 'CAPS=%s\n' "$RE3_CAPS_DAT"
  printf 'WIDTH=%s\n' "${RE3_WIDTH:-unset}"
  printf 'HEIGHT=%s\n' "${RE3_HEIGHT:-unset}"
  printf 'SAVE_DIR_OK=%s\n' "$(test -d "$RE3_USERFILES" && echo yes || echo no)"
  printf 'GAME_EXE=%s\n' "$(cat gta3.exe 2>/dev/null)"
  printf 'PAYLOAD_DB=%s\n' "$(cat gamecontrollerdb.txt 2>/dev/null)"
  printf 'MODELS_IMG=%s\n' "$(cat models/gta3.img 2>/dev/null)"
  printf 'PAYLOAD_MODEL=%s\n' "$(cat models/payload.dff 2>/dev/null)"
  printf 'GXT=%s\n' "$(cat TEXT/american.gxt 2>/dev/null)"
  printf 'GAME_TEXT_ONLY=%s\n' "$(cat TEXT/game.gxt 2>/dev/null)"
  printf 'LOWER_TEXT=%s\n' "$(ls | grep -qx text && echo yes || echo no)"
  printf 'DIR_MARKER=%s\n' "$(cat .nitropod-owner >/dev/null 2>&1 && echo yes || echo no)"
} > "$STUB_RECORD"
exit 0
"#;

fn write_stub(path: &Path, script: &str) {
    fs::create_dir_all(path.parent().expect("parent")).expect("create bin dir");
    fs::write(path, script).expect("write stub");
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("chmod stub");
}

/// Creates the root catalog, the re3 template and preset, and a game data
/// directory that is the manifest's content. Returns the paths the launcher
/// needs plus the gamefiles payload directory.
fn setup_re3_root(scratch: &TempRoot, options: Json) -> (PathBuf, PathBuf, PathBuf, PathBuf) {
    let exe = scratch.path().join("bin/re3");
    write_stub(&exe, STUB);

    let payload = scratch.path().join("payload");
    fs::create_dir_all(&payload).expect("create payload dir");
    fs::write(payload.join("gamecontrollerdb.txt"), b"payload-db").expect("write payload db");
    fs::create_dir_all(payload.join("models")).expect("create payload models");
    fs::write(payload.join("models/payload.dff"), b"payload-dff").expect("write payload model");
    fs::create_dir_all(payload.join("TEXT")).expect("create payload text");
    fs::write(payload.join("TEXT/american.gxt"), b"payload-gxt").expect("write payload gxt");

    scratch.write_executable_entry("re3", "1.0", "re3", &exe, Some(&payload));
    scratch.write_executable_aliases(&[("re3", &[("latest", "1.0")])]);

    let mut template = parse(
        r#"{
          "schema": "nitropod.re3.template",
          "version": 1,
          "id": "gta3-re3",
          "system": "gta3",
          "executable": {
            "choices": ["re3@1.0"],
            "default": "re3@1.0"
          },
          "saveDir": "~/saves/gta3/re3",
          "configDir": "~/config/gta3/re3",
          "cacheDir": "~/cache/gta3/re3",
          "options": {},
          "rules": []
        }"#,
    )
    .expect("template json");
    template.insert("options", options.clone());
    if options.get("gamemode").is_some() {
        template.insert(
            "rules",
            parse(
                r#"[
              {"id": "gamemode_required",
               "if": {"path": "options.gamemode", "equals": "on"},
               "requires": {"tool": "gamemode@latest"}}
            ]"#,
            )
            .expect("rules json"),
        );
    }
    scratch.write_json("templates/gta3/gta3-re3.json", &template);

    let preset = parse(&format!(
        r#"{{
          "schema": "nitropod.preset",
          "version": 1,
          "uuid": "{PRESET_ID}",
          "name": "Default",
          "origin": "device",
          "template": "gta3-re3",
          "selection": {{}}
        }}"#
    ))
    .expect("preset json");
    scratch.write_json(&format!("presets/gta3/{PRESET_ID}.json"), &preset);

    let system = parse(&format!(
        r#"{{
          "schema": "nitropod.system",
          "version": 1,
          "system": "gta3",
          "templates": ["gta3-re3"],
          "presets": ["{PRESET_ID}"],
          "systemDefault": "{PRESET_ID}"
        }}"#
    ))
    .expect("system json");
    scratch.write_json("systems/gta3.json", &system);

    let game_dir = scratch.path().join("roms/gta3").join(GAME_DIR);
    fs::create_dir_all(game_dir.join("models")).expect("create game dir");
    fs::write(game_dir.join("gta3.exe"), b"game-exe").expect("write content");
    fs::write(game_dir.join("models/gta3.img"), b"game-img").expect("write img");
    fs::write(game_dir.join("gamecontrollerdb.txt"), b"game-db").expect("write game db");
    fs::create_dir_all(game_dir.join("text")).expect("create game text");
    fs::write(game_dir.join("text/american.gxt"), b"game-gxt").expect("write game gxt");
    fs::write(game_dir.join("text/game.gxt"), b"game-only-gxt").expect("write game-only gxt");
    let manifest = scratch
        .path()
        .join("roms/gta3")
        .join("Grand Theft Auto III.game");
    fs::write(
        &manifest,
        r#"{"schema":"nitropod.game","version":1,"content":"Grand Theft Auto III"}"#,
    )
    .expect("write manifest");

    let fake_home = scratch.path().join("fake-home");
    let runtime = scratch.path().join("runtime");
    fs::create_dir_all(&runtime).expect("create runtime");
    fs::set_permissions(&runtime, fs::Permissions::from_mode(0o700)).expect("chmod runtime");
    (fake_home, runtime, manifest, payload)
}

fn run_cli(
    scratch: &TempRoot,
    fake_home: &Path,
    runtime: &Path,
    args: &[&str],
    record: Option<&Path>,
) -> Output {
    let mut cmd = Command::new(BIN);
    cmd.arg("--root")
        .arg(scratch.path())
        .args(args)
        .env("HOME", fake_home)
        .env("XDG_RUNTIME_DIR", runtime);
    if let Some(record) = record {
        cmd.env("STUB_RECORD", record);
    }
    cmd.output().expect("run nitropod")
}

fn record_value(record: &Path, key: &str) -> String {
    let text = fs::read_to_string(record).expect("read record");
    text.lines()
        .find_map(|line| line.strip_prefix(&format!("{key}=")))
        .unwrap_or_else(|| panic!("record has no {key}: {text}"))
        .to_string()
}

fn assert_config_error_exit_78(output: Output, label: &str) {
    assert_eq!(
        output.status.code(),
        Some(78),
        "case {label} stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stderr = String::from_utf8(output.stderr).expect("utf8 stderr");
    let error = parse(&stderr).expect("error json");
    schema::validate_schema("nitropod.error", &error).expect("error schema");
    assert!(
        error.get("code").and_then(Json::as_str) == Some("config_error")
            || error.get("code").and_then(Json::as_str) == Some("io_error"),
        "case {label}: {stderr}"
    );
}

fn gamemode_options() -> Json {
    parse(
        r#"{
          "gamemode": {
            "type": {"enum": ["off", "on"]},
            "default": "off",
            "metadata": {"label": "Game mode"},
            "apply": {"on": [{"action": "wrapWith", "tool": "gamemode@latest"}]}
          }
        }"#,
    )
    .expect("options json")
}

fn optional_gamemode_options(default: &str) -> Json {
    parse(&format!(
        r#"{{
          "gamemode": {{
            "type": {{"enum": ["off", "on"]}},
            "default": "{default}",
            "metadata": {{"label": "Game mode"}},
            "apply": {{
              "on": [{{"action": "wrapWith", "tool": "gamemode@latest", "optional": true}}],
              "off": []
            }}
          }}
        }}"#
    ))
    .expect("optional options json")
}

fn clear_re3_rules(scratch: &TempRoot) {
    scratch.mutate("templates/gta3/gta3-re3.json", |document| {
        document.insert("rules", Json::Array(Vec::new()));
    });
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

fn row<'a>(document: &'a Json, path: &str) -> &'a Json {
    document
        .get("rows")
        .and_then(Json::as_array)
        .expect("rows")
        .iter()
        .find(|row| row.get("path").and_then(Json::as_str) == Some(path))
        .unwrap_or_else(|| panic!("missing row {path}"))
}

#[test]
fn re3_schema_and_parser_validate_positive_and_negative_cases() {
    let valid = parse(
        r#"{
          "schema": "nitropod.re3.template",
          "version": 1,
          "id": "gta3-re3",
          "system": "gta3",
          "executable": {
            "choices": ["re3@1.0"],
            "default": "re3@1.0"
          },
          "saveDir": "~/saves/gta3/re3",
          "configDir": "~/config/gta3/re3",
          "cacheDir": "~/cache/gta3/re3",
          "options": {},
          "rules": []
        }"#,
    )
    .expect("valid json");
    schema::validate_schema(RE3_TEMPLATE_SCHEMA_ID, &valid).expect("valid schema");
    let parsed = Re3Template::from_json(&valid).expect("parse valid");
    assert_eq!(parsed.save_dir, "~/saves/gta3/re3");
    assert_eq!(parsed.config_dir, "~/config/gta3/re3");
    assert_eq!(parsed.cache_dir, "~/cache/gta3/re3");
    assert_eq!(parsed.ini_file, "re3.ini");
    assert_eq!(parsed.set_file, "gta3.set");

    let valid_revc = parse(
        r#"{
          "schema": "nitropod.re3.template",
          "version": 1,
          "id": "gtavc-revc",
          "system": "gtavc",
          "executable": {
            "choices": ["revc@1.0", "revc@2.0"],
            "default": "revc@1.0"
          },
          "saveDir": "~/saves/gtavc/revc",
          "configDir": "~/config/gtavc/revc",
          "cacheDir": "~/cache/gtavc/revc",
          "iniFile": "reVC.ini",
          "setFile": "gta_vc.set",
          "options": {},
          "rules": []
        }"#,
    )
    .expect("valid revc json");
    schema::validate_schema(RE3_TEMPLATE_SCHEMA_ID, &valid_revc).expect("valid revc schema");
    let parsed_revc = Re3Template::from_json(&valid_revc).expect("parse valid revc");
    assert_eq!(parsed_revc.ini_file, "reVC.ini");
    assert_eq!(parsed_revc.set_file, "gta_vc.set");

    let invalid_cases = [
        (
            "relative_save_dir",
            r#"{"schema":"nitropod.re3.template","version":1,"id":"g","system":"gta3","executable":{"choices":["re3@1.0"],"default":"re3@1.0"},"saveDir":"saves/gta3","configDir":"~/config","cacheDir":"~/cache","options":{},"rules":[]}"#,
        ),
        (
            "traversal_config_dir",
            r#"{"schema":"nitropod.re3.template","version":1,"id":"g","system":"gta3","executable":{"choices":["re3@1.0"],"default":"re3@1.0"},"saveDir":"~/saves","configDir":"~/config/../evil","cacheDir":"~/cache","options":{},"rules":[]}"#,
        ),
        (
            "string_executable",
            r#"{"schema":"nitropod.re3.template","version":1,"id":"g","system":"gta3","executable":"re3@1.0","saveDir":"~/saves","configDir":"~/config","cacheDir":"~/cache","options":{},"rules":[]}"#,
        ),
        (
            "default_not_in_choices",
            r#"{"schema":"nitropod.re3.template","version":1,"id":"g","system":"gta3","executable":{"choices":["re3@1.0"],"default":"re3@2.0"},"saveDir":"~/saves","configDir":"~/config","cacheDir":"~/cache","options":{},"rules":[]}"#,
        ),
        (
            "ini_file_with_slash",
            r#"{"schema":"nitropod.re3.template","version":1,"id":"g","system":"gta3","executable":{"choices":["re3@1.0"],"default":"re3@1.0"},"saveDir":"~/saves","configDir":"~/config","cacheDir":"~/cache","iniFile":"sub/re3.ini","options":{},"rules":[]}"#,
        ),
        (
            "set_file_parent_traversal",
            r#"{"schema":"nitropod.re3.template","version":1,"id":"g","system":"gta3","executable":{"choices":["re3@1.0"],"default":"re3@1.0"},"saveDir":"~/saves","configDir":"~/config","cacheDir":"~/cache","setFile":"..","options":{},"rules":[]}"#,
        ),
        (
            "missing_cache_dir",
            r#"{"schema":"nitropod.re3.template","version":1,"id":"g","system":"gta3","executable":{"choices":["re3@1.0"],"default":"re3@1.0"},"saveDir":"~/saves","configDir":"~/config","options":{},"rules":[]}"#,
        ),
        (
            "unknown_field",
            r#"{"schema":"nitropod.re3.template","version":1,"id":"g","system":"gta3","executable":{"choices":["re3@1.0"],"default":"re3@1.0"},"saveDir":"~/saves","configDir":"~/config","cacheDir":"~/cache","extra":true,"options":{},"rules":[]}"#,
        ),
    ];
    for (label, text) in invalid_cases {
        let value = parse(text).expect("json");
        assert!(
            Re3Template::from_json(&value).is_err(),
            "expected error for {label}"
        );
    }
}

#[test]
fn re3_launch_composes_farm_env_and_working_dir() {
    let scratch = TempRoot::from_fixture("re3-plan");
    let (fake_home, runtime, manifest, _payload) =
        setup_re3_root(&scratch, parse("{}").expect("empty options"));
    let preset_path = scratch
        .path()
        .join(format!("presets/gta3/{PRESET_ID}.json"));
    let record = scratch.path().join("record");

    let out = run_cli(
        &scratch,
        &fake_home,
        &runtime,
        &[
            "run",
            "--system",
            "gta3",
            "--config",
            &preset_path.to_string_lossy(),
            "--",
            &manifest.to_string_lossy(),
        ],
        Some(&record),
    );
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    let home = fake_home.to_string_lossy().into_owned();
    assert_eq!(
        record_value(&record, "USERFILES"),
        format!("{home}/saves/gta3/re3/{GAME_DIR}")
    );
    assert_eq!(
        record_value(&record, "INI"),
        format!("{home}/config/gta3/re3/{GAME_DIR}/re3.ini")
    );
    assert_eq!(
        record_value(&record, "SET"),
        format!("{home}/config/gta3/re3/{GAME_DIR}/gta3.set")
    );
    assert_eq!(
        record_value(&record, "TXD_IMG"),
        format!("{home}/cache/gta3/re3/{GAME_DIR}/txd.img")
    );
    assert_eq!(
        record_value(&record, "TXD_DIR"),
        format!("{home}/cache/gta3/re3/{GAME_DIR}/txd.dir")
    );
    assert_eq!(
        record_value(&record, "CAPS"),
        format!("{home}/cache/gta3/re3/{GAME_DIR}/CAPS.DAT")
    );
    assert_eq!(record_value(&record, "SAVE_DIR_OK"), "yes");
    assert_eq!(record_value(&record, "WIDTH"), "unset");
    assert_eq!(record_value(&record, "HEIGHT"), "unset");
    assert_eq!(record_value(&record, "DIR_MARKER"), "yes");
    assert_eq!(record_value(&record, "GAME_EXE"), "game-exe");
    assert_eq!(record_value(&record, "MODELS_IMG"), "game-img");
    assert_eq!(record_value(&record, "PAYLOAD_DB"), "payload-db");
    assert_eq!(record_value(&record, "PAYLOAD_MODEL"), "payload-dff");
    assert_eq!(record_value(&record, "GXT"), "payload-gxt");
    assert_eq!(record_value(&record, "GAME_TEXT_ONLY"), "game-only-gxt");
    assert_eq!(record_value(&record, "LOWER_TEXT"), "no");
    let working_dir = record_value(&record, "PWD");
    let runtime_text = fs::canonicalize(&runtime).expect("canonicalize runtime");
    assert!(
        working_dir.starts_with(runtime_text.to_string_lossy().as_ref()),
        "working dir {working_dir} is inside the runtime"
    );

    for dir in [
        format!("{home}/saves/gta3/re3/{GAME_DIR}"),
        format!("{home}/config/gta3/re3/{GAME_DIR}"),
        format!("{home}/cache/gta3/re3/{GAME_DIR}"),
    ] {
        assert!(Path::new(&dir).is_dir(), "ensure_dirs created {dir}");
    }
}

#[test]
fn re3_launch_wraps_with_gamemode_when_selected() {
    let scratch = TempRoot::from_fixture("re3-gamemode");
    let (fake_home, runtime, manifest, _payload) = setup_re3_root(&scratch, gamemode_options());
    let wrapper = scratch.path().join("bin/stub-gamemode");
    write_stub(
        &wrapper,
        "#!/bin/sh\nprintf 'WRAPPED=%s\\n' \"$1\" > \"$GAMEMODE_RECORD\"\nexec \"$@\"\n",
    );
    scratch.mutate("catalog/tools/gamemode-1.8.2.json", |document| {
        document.insert("exec", Json::String(wrapper.to_string_lossy().into_owned()));
    });

    let gamemode_preset = scratch.path().join("gamemode-preset.json");
    fs::write(
        &gamemode_preset,
        r#"{
          "schema": "nitropod.preset",
          "version": 1,
          "uuid": "0f1e2d3c-4b5a-5c6d-8e7f-0000000000a6",
          "name": "Game mode",
          "origin": "device",
          "template": "gta3-re3",
          "selection": {"options.gamemode": "on"}
        }"#,
    )
    .expect("write gamemode preset");

    let record = scratch.path().join("record");
    let gamemode_record = scratch.path().join("gamemode-record");
    let mut cmd = Command::new(BIN);
    cmd.arg("--root")
        .arg(scratch.path())
        .args(["run", "--system", "gta3", "--config"])
        .arg(&gamemode_preset)
        .arg("--")
        .arg(&manifest)
        .env("HOME", &fake_home)
        .env("XDG_RUNTIME_DIR", &runtime)
        .env("STUB_RECORD", &record)
        .env("GAMEMODE_RECORD", &gamemode_record);
    let out = cmd.output().expect("run nitropod");
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let wrapped = fs::read_to_string(&gamemode_record).expect("read gamemode record");
    let stub = scratch.path().join("bin/re3");
    assert_eq!(wrapped, format!("WRAPPED={}\n", stub.to_string_lossy()));
    assert!(record.exists(), "the wrapped game stub ran");
}

#[test]
fn re3_optional_wrap_with_tool_present_wraps_like_strict() {
    let scratch = TempRoot::from_fixture("re3-optional-present");
    let (fake_home, runtime, manifest, _payload) =
        setup_re3_root(&scratch, optional_gamemode_options("on"));
    clear_re3_rules(&scratch);
    let wrapper = scratch.path().join("bin/stub-gamemode");
    write_stub(
        &wrapper,
        "#!/bin/sh\nprintf 'WRAPPED=%s\\n' \"$1\" > \"$GAMEMODE_RECORD\"\nexec \"$@\"\n",
    );
    scratch.mutate("catalog/tools/gamemode-1.8.2.json", |document| {
        document.insert("exec", Json::String(wrapper.to_string_lossy().into_owned()));
    });

    let preset_path = scratch
        .path()
        .join(format!("presets/gta3/{PRESET_ID}.json"));
    let record = scratch.path().join("record");
    let gamemode_record = scratch.path().join("gamemode-record");
    let out = {
        let mut cmd = Command::new(BIN);
        cmd.arg("--root")
            .arg(scratch.path())
            .args(["run", "--system", "gta3", "--config"])
            .arg(&preset_path)
            .arg("--")
            .arg(&manifest)
            .env("HOME", &fake_home)
            .env("XDG_RUNTIME_DIR", &runtime)
            .env("STUB_RECORD", &record)
            .env("GAMEMODE_RECORD", &gamemode_record);
        cmd.output().expect("run nitropod")
    };
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.stderr.is_empty());
    let wrapped = fs::read_to_string(&gamemode_record).expect("read gamemode record");
    let stub = scratch.path().join("bin/re3");
    assert_eq!(wrapped, format!("WRAPPED={}\n", stub.to_string_lossy()));
    assert!(record.exists(), "the wrapped game stub ran");
}

#[test]
fn re3_optional_wrap_with_tool_absent_is_compatible_and_runs_unwrapped() {
    let scratch = TempRoot::from_fixture("re3-optional-absent");
    let (fake_home, runtime, manifest, _payload) =
        setup_re3_root(&scratch, optional_gamemode_options("on"));
    clear_re3_rules(&scratch);
    remove_gamemode_tool(&scratch);
    let preset_path = scratch
        .path()
        .join(format!("presets/gta3/{PRESET_ID}.json"));
    let preset_text = preset_path.to_string_lossy().into_owned();

    let out = run_cli(
        &scratch,
        &fake_home,
        &runtime,
        &["validate", "--system", "gta3", "--config", &preset_text],
        None,
    );
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.stderr.is_empty());
    let validation = parse(&String::from_utf8(out.stdout).expect("stdout utf8")).expect("json");
    assert_eq!(
        validation.get("status").and_then(Json::as_str),
        Some("compatible")
    );
    assert_eq!(validation.get("problems"), Some(&Json::Array(Vec::new())));

    let out = run_cli(
        &scratch,
        &fake_home,
        &runtime,
        &["options", "--system", "gta3", "--config", &preset_text],
        None,
    );
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.stderr.is_empty());
    let options = parse(&String::from_utf8(out.stdout).expect("stdout utf8")).expect("json");
    let gamemode = row(&options, "options.gamemode");
    assert_eq!(
        gamemode.get("availability"),
        Some(&parse(r#"{"available": true}"#).expect("availability"))
    );
    assert_eq!(gamemode.get("default").and_then(Json::as_str), Some("on"));
    assert_eq!(gamemode.get("value").and_then(Json::as_str), Some("on"));
    assert_eq!(gamemode.get("problems"), Some(&Json::Array(Vec::new())));

    let record = scratch.path().join("record");
    let out = run_cli(
        &scratch,
        &fake_home,
        &runtime,
        &[
            "run",
            "--system",
            "gta3",
            "--config",
            &preset_text,
            "--",
            &manifest.to_string_lossy(),
        ],
        Some(&record),
    );
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&out.stderr),
        "nitropod: wrapper tool \"gamemode@latest\" is not applied: unknown tool ref \"gamemode@latest\" at <resolve>\n"
    );
    assert!(record.exists(), "the unwrapped game stub ran");
}

#[test]
fn re3_optional_wrap_with_requires_tool_rule_is_rejected_at_load() {
    let scratch = TempRoot::from_fixture("re3-optional-rule");
    setup_re3_root(&scratch, optional_gamemode_options("off"));
    let error = Root::load(scratch.path()).expect_err("optional wrapper with rule must fail");
    assert_eq!(error.code(), "invalid_document");
    assert_eq!(
        error.to_string(),
        "invalid \"nitropod.re3.template\" document at templates/gta3/gta3-re3.json: optional wrapWith tool \"gamemode@latest\" on option \"options.gamemode\" value \"on\" must not have an unconditional matching requires-tool rule"
    );
}

#[test]
fn re3_strict_missing_gamemode_tool_refuses_before_exec() {
    let scratch = TempRoot::from_fixture("re3-strict-absent");
    let (fake_home, runtime, manifest, _payload) = setup_re3_root(&scratch, gamemode_options());
    remove_gamemode_tool(&scratch);
    let preset_path = scratch
        .path()
        .join(format!("presets/gta3/{PRESET_ID}.json"));
    scratch.mutate(&format!("presets/gta3/{PRESET_ID}.json"), |document| {
        document.insert(
            "selection",
            parse(r#"{"options.gamemode": "on"}"#).expect("selection"),
        );
    });
    let preset_text = preset_path.to_string_lossy().into_owned();

    let out = run_cli(
        &scratch,
        &fake_home,
        &runtime,
        &["validate", "--system", "gta3", "--config", &preset_text],
        None,
    );
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let validation = parse(&String::from_utf8(out.stdout).expect("stdout utf8")).expect("json");
    assert_eq!(
        validation.get("status").and_then(Json::as_str),
        Some("incompatible")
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

    let out = run_cli(
        &scratch,
        &fake_home,
        &runtime,
        &["options", "--system", "gta3", "--config", &preset_text],
        None,
    );
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let options = parse(&String::from_utf8(out.stdout).expect("stdout utf8")).expect("json");
    let gamemode = row(&options, "options.gamemode");
    assert_eq!(
        gamemode.get("availability"),
        Some(
            &parse(r#"{"available": false, "reason": "gamemode_required"}"#).expect("availability")
        )
    );

    let record = scratch.path().join("record");
    let out = run_cli(
        &scratch,
        &fake_home,
        &runtime,
        &[
            "run",
            "--system",
            "gta3",
            "--config",
            &preset_text,
            "--",
            &manifest.to_string_lossy(),
        ],
        Some(&record),
    );
    assert_eq!(out.status.code(), Some(78));
    let error = parse(&String::from_utf8(out.stderr).expect("stderr utf8")).expect("error json");
    assert_eq!(
        error.get("code").and_then(Json::as_str),
        Some("config_error")
    );
    assert_eq!(
        error.get("message").and_then(Json::as_str),
        Some("preset is incompatible: options.gamemode: rule-violated (rule gamemode_required)")
    );
    assert!(!record.exists());
}

#[test]
fn re3_passes_the_resolved_display_as_size_env_and_nothing_without_it() {
    for (width, height, hz) in [(1280u32, 720u32, 50u32), (1920u32, 1080u32, 60u32)] {
        let scratch = TempRoot::from_fixture("re3-display");
        let (fake_home, runtime, manifest, _payload) =
            setup_re3_root(&scratch, parse("{}").expect("empty options"));
        scratch.mutate("templates/gta3/gta3-re3.json", |doc| {
            doc.insert(
                "display",
                parse(r#"{"accept": "any", "default": "max:1280x720"}"#).expect("display json"),
            );
        });
        let bin = display_tool::install(&scratch);
        display_tool::answer(
            &bin,
            "resolve.json",
            &display_tool::resolve_answer(0, width, height, hz),
        );
        let preset_path = scratch
            .path()
            .join(format!("presets/gta3/{PRESET_ID}.json"));
        let record = scratch.path().join("record");
        let out = run_cli(
            &scratch,
            &fake_home,
            &runtime,
            &[
                "run",
                "--system",
                "gta3",
                "--config",
                &preset_path.to_string_lossy(),
                "--",
                &manifest.to_string_lossy(),
            ],
            Some(&record),
        );
        assert_eq!(
            out.status.code(),
            Some(0),
            "stderr: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(record_value(&record, "WIDTH"), width.to_string());
        assert_eq!(record_value(&record, "HEIGHT"), height.to_string());
    }

    let scratch = TempRoot::from_fixture("re3-no-display");
    let (fake_home, runtime, manifest, _payload) =
        setup_re3_root(&scratch, parse("{}").expect("empty options"));
    scratch.mutate("templates/gta3/gta3-re3.json", |doc| {
        doc.insert(
            "display",
            parse(r#"{"accept": "any", "default": "max:1280x720"}"#).expect("display json"),
        );
    });
    let preset_path = scratch
        .path()
        .join(format!("presets/gta3/{PRESET_ID}.json"));
    let record = scratch.path().join("record");
    let out = run_cli(
        &scratch,
        &fake_home,
        &runtime,
        &[
            "run",
            "--system",
            "gta3",
            "--config",
            &preset_path.to_string_lossy(),
            "--",
            &manifest.to_string_lossy(),
        ],
        Some(&record),
    );
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(record_value(&record, "WIDTH"), "unset");
    assert_eq!(record_value(&record, "HEIGHT"), "unset");
}

#[test]
fn re3_selects_alternate_executable_version_and_its_data_dir_and_custom_config_files() {
    let scratch = TempRoot::from_fixture("re3-versions");
    let (fake_home, runtime, manifest, _payload_v1) =
        setup_re3_root(&scratch, parse("{}").expect("empty options"));

    let exe_v2 = scratch.path().join("bin/re3-v2");
    write_stub(
        &exe_v2,
        r#"#!/bin/sh
{
  printf 'VERSION=2.0\n'
  printf 'INI=%s\n' "$RE3_INI"
  printf 'SET=%s\n' "$RE3_SET"
  printf 'PAYLOAD_DB=%s\n' "$(cat gamecontrollerdb.txt 2>/dev/null)"
} > "$STUB_RECORD"
exit 0
"#,
    );
    let payload_v2 = scratch.path().join("payload-v2");
    fs::create_dir_all(&payload_v2).expect("create payload v2");
    fs::write(payload_v2.join("gamecontrollerdb.txt"), b"payload-db-v2")
        .expect("write payload v2 db");

    scratch.write_executable_entry("re3", "2.0", "re3 custom", &exe_v2, Some(&payload_v2));
    scratch.mutate("templates/gta3/gta3-re3.json", |doc| {
        doc.insert(
            "executable",
            parse(r#"{"choices": ["re3@latest", "re3@1.0", "re3@2.0"], "default": "re3@latest"}"#)
                .expect("choice set"),
        );
        doc.insert("iniFile", Json::String("reVC.ini".to_string()));
        doc.insert("setFile", Json::String("gta_vc.set".to_string()));
    });

    let opts_out = run_cli(
        &scratch,
        &fake_home,
        &runtime,
        &["options", "--system", "gta3"],
        None,
    );
    assert_eq!(
        opts_out.status.code(),
        Some(0),
        "options stderr: {}",
        String::from_utf8_lossy(&opts_out.stderr)
    );
    let opts_doc = parse(&String::from_utf8(opts_out.stdout).expect("utf8")).expect("options json");
    let rows = opts_doc
        .get("rows")
        .and_then(Json::as_array)
        .expect("rows array");
    let exe_row = rows
        .iter()
        .find(|row| row.get("path").and_then(Json::as_str) == Some("executable"))
        .expect("executable row");
    let choices: Vec<&str> = exe_row
        .get("choices")
        .and_then(Json::as_array)
        .expect("choices")
        .iter()
        .filter_map(|choice| choice.get("value").and_then(Json::as_str))
        .collect();
    assert_eq!(choices, vec!["re3@latest", "re3@1.0", "re3@2.0"]);

    let v2_preset = scratch.path().join("v2-preset.json");
    fs::write(
        &v2_preset,
        r#"{
          "schema": "nitropod.preset",
          "version": 1,
          "uuid": "0f1e2d3c-4b5a-5c6d-8e7f-0000000000a7",
          "name": "re3 v2",
          "origin": "device",
          "template": "gta3-re3",
          "selection": {"executable": "re3@2.0"}
        }"#,
    )
    .expect("write v2 preset");

    let record = scratch.path().join("record-v2");
    let out = run_cli(
        &scratch,
        &fake_home,
        &runtime,
        &[
            "run",
            "--system",
            "gta3",
            "--config",
            &v2_preset.to_string_lossy(),
            "--",
            &manifest.to_string_lossy(),
        ],
        Some(&record),
    );
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let home = fake_home.to_string_lossy().into_owned();
    assert_eq!(record_value(&record, "VERSION"), "2.0");
    assert_eq!(record_value(&record, "PAYLOAD_DB"), "payload-db-v2");
    assert_eq!(
        record_value(&record, "INI"),
        format!("{home}/config/gta3/re3/{GAME_DIR}/reVC.ini")
    );
    assert_eq!(
        record_value(&record, "SET"),
        format!("{home}/config/gta3/re3/{GAME_DIR}/gta_vc.set")
    );
}

#[test]
fn re3_rejects_missing_gamefiles_missing_data_dir_and_missing_executable() {
    let scratch = TempRoot::from_fixture("re3-neg");
    let (fake_home, runtime, manifest, _payload) =
        setup_re3_root(&scratch, parse("{}").expect("empty options"));
    let preset_path = scratch
        .path()
        .join(format!("presets/gta3/{PRESET_ID}.json"));

    let record = scratch.path().join("record-missing-payload");
    scratch.write_executable_entry(
        "re3",
        "1.0",
        "re3",
        &scratch.path().join("bin/re3"),
        Some(&scratch.path().join("missing-payload")),
    );
    let out = run_cli(
        &scratch,
        &fake_home,
        &runtime,
        &[
            "run",
            "--system",
            "gta3",
            "--config",
            &preset_path.to_string_lossy(),
            "--",
            &manifest.to_string_lossy(),
        ],
        Some(&record),
    );
    assert_config_error_exit_78(out, "missing gamefiles");
    assert!(!record.exists(), "stub must not run for missing gamefiles");

    let no_data_dir = TempRoot::from_fixture("re3-no-data-dir");
    let (nd_home, nd_runtime, _nd_manifest, _nd_payload) =
        setup_re3_root(&no_data_dir, parse("{}").expect("empty options"));
    no_data_dir.write_executable_entry(
        "re3",
        "1.0",
        "re3",
        &no_data_dir.path().join("bin/re3"),
        None,
    );
    let nd_out = run_cli(
        &no_data_dir,
        &nd_home,
        &nd_runtime,
        &["presets", "--system", "gta3"],
        None,
    );
    assert_eq!(nd_out.status.code(), Some(78));
    let nd_err = parse(&String::from_utf8(nd_out.stderr).expect("utf8")).expect("err json");
    assert_eq!(
        nd_err.get("code").and_then(Json::as_str),
        Some("invalid_document")
    );

    let missing_exe = TempRoot::from_fixture("re3-missing-exe");
    let (m_home, m_runtime, _m_manifest, _m_payload) =
        setup_re3_root(&missing_exe, parse("{}").expect("empty options"));
    missing_exe.mutate("templates/gta3/gta3-re3.json", |doc| {
        doc.insert(
            "executable",
            parse(r#"{"choices": ["nonexistent@1.0"], "default": "nonexistent@1.0"}"#)
                .expect("choice set"),
        );
    });
    let m_out = run_cli(
        &missing_exe,
        &m_home,
        &m_runtime,
        &["presets", "--system", "gta3"],
        None,
    );
    assert_eq!(m_out.status.code(), Some(78));
    let m_err = parse(&String::from_utf8(m_out.stderr).expect("utf8")).expect("err json");
    assert_eq!(
        m_err.get("code").and_then(Json::as_str),
        Some("unknown_ref")
    );
}
