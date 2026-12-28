//! CLI and handler integration tests for the vice RetroArch core specialization.

use super::{
    assert_config_error_exit_78, configure_core, configure_distribution, launch_dir_from_arguments,
    recorded_arguments, run_cli, BIN,
};
use nitropod::json::{parse, Json};
use nitropod::{evaluate, schema, GameManifest, Handler, RetroarchHandler, Root, TemplateRef};

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use crate::support::TempRoot;

const PRESET_ID: &str = "0f1e2d3c-4b5a-5c6d-8e7f-000000000001";
const PRESET_PATH: &str = "presets/nes/0f1e2d3c-4b5a-5c6d-8e7f-000000000001.json";
const VICE_CORE_PATH: &str = "catalog/retroarch/cores/vice-1.0.json";
const TEMPLATE_PATH: &str = "templates/nes/retroarch.json";
const MACHINE_ROW_PATH: &str = "coreOptions.vice.nitropod_vice_machine";
const X64_LIBRARY: &str = "/opt/cores/vice-x64/vice_x64_libretro.so";
const X128_LIBRARY: &str = "/opt/cores/vice-x128/vice_x128_libretro.so";
const XVIC_LIBRARY: &str = "/opt/cores/vice-xvic/vice_xvic_libretro.so";
const SID_ONLY_CORE_OPTIONS: &str = "vice_sid_engine = \"FastSID\"\n";

fn vice_flavors() -> Json {
    parse(
        r#"{
          "x64": {"library": "/opt/cores/vice-x64/vice_x64_libretro.so"},
          "x64dtv": {"library": "/opt/cores/vice-x64dtv/vice_x64dtv_libretro.so"},
          "x64sc": {"library": "/opt/cores/vice-x64sc/vice_x64sc_libretro.so"},
          "x128": {"library": "/opt/cores/vice-x128/vice_x128_libretro.so"},
          "xpet": {"library": "/opt/cores/vice-xpet/vice_xpet_libretro.so"},
          "xplus4": {"library": "/opt/cores/vice-xplus4/vice_xplus4_libretro.so"},
          "xvic": {
            "library": "/opt/cores/vice-xvic/vice_xvic_libretro.so",
            "libretroDirectory": "/opt/custom/vice-xvic"
          }
        }"#,
    )
    .expect("vice flavors json")
}

fn vice_option_defs() -> Json {
    parse(
        r#"[
          {
            "key": "vice_sid_engine",
            "origin": "manual",
            "type": {"enum": ["FastSID", "ReSID"]},
            "default": "FastSID",
            "metadata": {"label": "SID Engine", "category": "Audio"}
          },
          {
            "key": "nitropod_vice_machine",
            "origin": "manual",
            "type": {
              "enum": ["auto", "x64", "x64dtv", "x64sc", "x128", "xpet", "xplus4", "xvic"]
            },
            "default": "auto",
            "metadata": {
              "label": "Machine",
              "category": "System",
              "valueLabels": {
                "auto": "Auto (C64)",
                "x64": "C64 (fast)",
                "x64dtv": "C64 DTV",
                "x64sc": "C64 (accurate)",
                "x128": "C128",
                "xpet": "PET",
                "xplus4": "Plus/4",
                "xvic": "VIC-20"
              }
            },
            "apply": {}
          }
        ]"#,
    )
    .expect("vice option definitions json")
}

fn configure_vice_core(scratch: &TempRoot, flavors: Option<Json>) {
    configure_core(scratch, "vice", "1.0", X64_LIBRARY, Some("vice"), flavors);
    scratch.mutate(VICE_CORE_PATH, |core| {
        core.insert("options", vice_option_defs());
    });
    scratch.mutate(TEMPLATE_PATH, |template| {
        let cores = template
            .as_object_mut()
            .expect("template object")
            .get_mut("cores")
            .expect("cores field");
        let mut exposure = Json::object();
        exposure.insert(
            "exposed",
            Json::Array(vec![
                Json::String("vice_sid_engine".to_string()),
                Json::String("nitropod_vice_machine".to_string()),
            ]),
        );
        exposure.insert("fixed", Json::object());
        let mut per_core = Json::object();
        per_core.insert("vice", exposure);
        cores.insert("perCore", per_core);
    });
}

fn configure_vice_root(scratch: &TempRoot) {
    configure_distribution(
        scratch,
        "video_vsync = \"true\"\nlibretro_directory = \"/opt/old/cores\"\n",
    );
    configure_vice_core(scratch, Some(vice_flavors()));
}

fn write_rom(scratch: &TempRoot) -> PathBuf {
    let dir = scratch.path().join("roms/c64");
    fs::create_dir_all(&dir).expect("create rom dir");
    let rom = dir.join("disk.d64");
    fs::write(&rom, b"disk image").expect("write rom");
    rom
}

fn write_game_manifest(scratch: &TempRoot, label: &str, vice_config: &str) -> PathBuf {
    let dir = scratch.path().join(format!("roms/c64/{label}"));
    fs::create_dir_all(&dir).expect("create manifest dir");
    fs::write(dir.join("disk.d64"), b"disk image").expect("write rom");
    let manifest = dir.join("game.game");
    fs::write(
        &manifest,
        format!(
            r#"{{"schema":"nitropod.game","version":1,"content":"disk.d64","engines":{{"vice":{}}}}}"#,
            vice_config
        ),
    )
    .expect("write game manifest");
    manifest
}

fn set_preset_option(scratch: &TempRoot, key: &str, value: &str) {
    scratch.mutate(PRESET_PATH, |preset| {
        let selection = preset
            .as_object_mut()
            .expect("preset object")
            .get_mut("selection")
            .expect("selection field");
        selection.insert(key, Json::String(value.to_string()));
    });
}

fn array_mut(value: &mut Json) -> &mut Vec<Json> {
    match value {
        Json::Array(items) => items,
        _ => panic!("expected array"),
    }
}

fn add_machine_enum_value(scratch: &TempRoot, value: &str) {
    scratch.mutate(VICE_CORE_PATH, |core| {
        let options = array_mut(
            core.as_object_mut()
                .expect("core object")
                .get_mut("options")
                .expect("options"),
        );
        let machine = options
            .iter_mut()
            .find(|option| {
                option.get("key").and_then(Json::as_str) == Some("nitropod_vice_machine")
            })
            .expect("machine option");
        let values = array_mut(
            machine
                .as_object_mut()
                .expect("option object")
                .get_mut("type")
                .expect("type")
                .as_object_mut()
                .expect("type object")
                .get_mut("enum")
                .expect("enum"),
        );
        values.push(Json::String(value.to_string()));
    });
}

fn run_nitropod(scratch: &TempRoot, args: &[&str]) -> Output {
    Command::new(BIN)
        .args(["--root"])
        .arg(scratch.path())
        .args(args)
        .output()
        .expect("run nitropod")
}

fn assert_launch(
    scratch: &TempRoot,
    content: &Path,
    expected_content: &Path,
    label: &str,
    library: &str,
    directory: &str,
) {
    let record = scratch.path().join(format!("record-{label}"));
    let output = run_cli(scratch, content, &record);
    assert_eq!(
        output.status.code(),
        Some(0),
        "case {} stderr: {}",
        label,
        String::from_utf8_lossy(&output.stderr)
    );
    let arguments = recorded_arguments(&record);
    assert_eq!(arguments[0], "-L", "case {}", label);
    assert_eq!(arguments[1], library, "case {}", label);
    assert_eq!(
        arguments.last().map(String::as_str),
        Some(expected_content.to_string_lossy().as_ref()),
        "case {}",
        label
    );
    let launch_dir = launch_dir_from_arguments(&arguments);
    let retroarch_cfg =
        fs::read_to_string(launch_dir.join("retroarch.cfg")).expect("retroarch.cfg");
    let libretro_lines = retroarch_cfg
        .lines()
        .filter(|line| line.starts_with("libretro_directory = "))
        .collect::<Vec<_>>();
    assert_eq!(
        libretro_lines,
        vec![format!("libretro_directory = \"{}\"", directory)],
        "case {}",
        label
    );
    let core_options =
        fs::read_to_string(launch_dir.join("core_options.cfg")).expect("core_options.cfg");
    assert_eq!(core_options, SID_ONLY_CORE_OPTIONS, "case {}", label);
}

#[test]
fn vice_defaults_to_x64_flavor_without_game_manifest() {
    let scratch = TempRoot::from_fixture("engines-vice-default");
    configure_vice_root(&scratch);
    let rom = write_rom(&scratch);
    assert_launch(
        &scratch,
        &rom,
        &rom,
        "default",
        X64_LIBRARY,
        "/opt/cores/vice-x64",
    );
}

#[test]
fn vice_auto_option_falls_through_to_game_manifest_machine() {
    let scratch = TempRoot::from_fixture("engines-vice-auto-manifest");
    configure_vice_root(&scratch);
    let manifest = write_game_manifest(&scratch, "auto_x128", r#"{"machine":"x128"}"#);
    let content = manifest.parent().expect("manifest dir").join("disk.d64");
    assert_launch(
        &scratch,
        &manifest,
        &content,
        "auto-manifest",
        X128_LIBRARY,
        "/opt/cores/vice-x128",
    );
}

#[test]
fn vice_explicit_configure_option_overrides_game_manifest_machine() {
    let cases = [
        (
            "xvic",
            "engines-vice-explicit-xvic",
            XVIC_LIBRARY,
            "/opt/custom/vice-xvic",
        ),
        (
            "x64",
            "engines-vice-explicit-x64",
            X64_LIBRARY,
            "/opt/cores/vice-x64",
        ),
    ];
    for (machine, fixture_label, library, directory) in cases {
        let scratch = TempRoot::from_fixture(fixture_label);
        configure_vice_root(&scratch);
        set_preset_option(&scratch, MACHINE_ROW_PATH, machine);
        let manifest = write_game_manifest(&scratch, machine, r#"{"machine":"x128"}"#);
        let content = manifest.parent().expect("manifest dir").join("disk.d64");
        assert_launch(&scratch, &manifest, &content, machine, library, directory);
    }
}

#[test]
fn vice_machine_option_is_exposed_in_options_protocol() {
    let scratch = TempRoot::from_fixture("engines-vice-options");
    configure_vice_root(&scratch);
    let output = run_nitropod(&scratch, &["options", "--system", "nes"]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let document = parse(&String::from_utf8(output.stdout).expect("utf8 stdout"))
        .expect("options document json");
    schema::validate_schema("nitropod.options", &document).expect("options schema");
    let rows = document
        .get("rows")
        .and_then(Json::as_array)
        .expect("rows array");
    let row = rows
        .iter()
        .find(|row| row.get("path").and_then(Json::as_str) == Some(MACHINE_ROW_PATH))
        .expect("nitropod_vice_machine row");
    let expected = parse(
        r#"{
          "path": "coreOptions.vice.nitropod_vice_machine",
          "label": "Machine",
          "widget": "choice",
          "group": ["Core Options", "System"],
          "choices": [
            {"label": "Auto (C64)", "value": "auto"},
            {"label": "C64 (fast)", "value": "x64"},
            {"label": "C64 DTV", "value": "x64dtv"},
            {"label": "C64 (accurate)", "value": "x64sc"},
            {"label": "C128", "value": "x128"},
            {"label": "PET", "value": "xpet"},
            {"label": "Plus/4", "value": "xplus4"},
            {"label": "VIC-20", "value": "xvic"}
          ],
          "value": "auto",
          "default": "auto",
          "explicit": false,
          "availability": {"available": true},
          "problems": []
        }"#,
    )
    .expect("expected option row json");
    assert_eq!(row, &expected);
    let sid_row = rows
        .iter()
        .find(|row| {
            row.get("path").and_then(Json::as_str) == Some("coreOptions.vice.vice_sid_engine")
        })
        .expect("vice_sid_engine row");
    assert_eq!(sid_row.get("value").and_then(Json::as_str), Some("FastSID"));
    assert_eq!(
        sid_row.get("default").and_then(Json::as_str),
        Some("FastSID")
    );
}

#[test]
fn vice_explicit_option_selected_is_absent_from_core_options_cfg() {
    let scratch = TempRoot::from_fixture("engines-vice-explicit-cfg");
    configure_vice_root(&scratch);
    set_preset_option(&scratch, MACHINE_ROW_PATH, "xpet");
    let rom = write_rom(&scratch);
    assert_launch(
        &scratch,
        &rom,
        &rom,
        "explicit-cfg",
        "/opt/cores/vice-xpet/vice_xpet_libretro.so",
        "/opt/cores/vice-xpet",
    );
}

#[test]
fn vice_rejects_unknown_machine_and_missing_flavors() {
    let scratch = TempRoot::from_fixture("engines-vice-unknown");
    configure_vice_root(&scratch);
    let manifest = write_game_manifest(&scratch, "unknown_game", r#"{"machine":"c64"}"#);
    let record = scratch.path().join("record-unknown-game");
    let output = run_cli(&scratch, &manifest, &record);
    let message = assert_config_error_exit_78(output, &record, "unknown_game");
    assert_eq!(
        message,
        "unknown vice machine \"c64\"; known flavors: x128, x64, x64dtv, x64sc, xpet, xplus4, xvic"
    );

    let option_scratch = TempRoot::from_fixture("engines-vice-unknown-option");
    configure_vice_root(&option_scratch);
    add_machine_enum_value(&option_scratch, "c64");
    set_preset_option(&option_scratch, MACHINE_ROW_PATH, "c64");
    let manifest = write_game_manifest(&option_scratch, "unknown_option", r#"{"machine":"x128"}"#);
    let record = option_scratch.path().join("record-unknown-option");
    let output = run_cli(&option_scratch, &manifest, &record);
    let message = assert_config_error_exit_78(output, &record, "unknown_option");
    assert_eq!(
        message,
        "unknown vice machine \"c64\"; known flavors: x128, x64, x64dtv, x64sc, xpet, xplus4, xvic"
    );

    let missing_scratch = TempRoot::from_fixture("engines-vice-missing-flavors");
    configure_distribution(&missing_scratch, "video_vsync = \"true\"\n");
    configure_vice_core(&missing_scratch, None);
    let rom = write_rom(&missing_scratch);
    let record = missing_scratch.path().join("record-missing-flavors");
    let output = run_cli(&missing_scratch, &rom, &record);
    let message = assert_config_error_exit_78(output, &record, "missing_flavors");
    assert_eq!(
        message,
        "core \"vice\" has no flavors configured for vice machine \"x64\""
    );
}

#[test]
fn vice_rejects_malformed_engines_vice_manifest_sections() {
    let scratch = TempRoot::from_fixture("engines-vice-bad-config");
    configure_vice_root(&scratch);
    let cases = [
        (
            "unknown_field",
            r#"{"extra":true}"#,
            "engines.vice has unknown field \"extra\"",
        ),
        (
            "non_string_machine",
            r#"{"machine":1}"#,
            "engines.vice.machine must be a string",
        ),
        (
            "empty_machine",
            r#"{"machine":""}"#,
            "engines.vice.machine must not be empty",
        ),
        (
            "non_object",
            r#"[]"#,
            "$.engines.vice: expected type \"object\", got array",
        ),
    ];
    for (label, config, expected) in cases {
        let manifest = write_game_manifest(&scratch, label, config);
        let record = scratch.path().join(format!("record-bad-{label}"));
        let output = run_cli(&scratch, &manifest, &record);
        let message = assert_config_error_exit_78(output, &record, label);
        assert!(
            message.contains(expected),
            "case {} message {:?} missing {:?}",
            label,
            message,
            expected
        );
    }
}

#[test]
fn vice_specialization_rejects_non_object_engine_config_directly() {
    let scratch = TempRoot::from_fixture("engines-vice-direct-non-object");
    configure_vice_root(&scratch);
    let rom = write_rom(&scratch);
    let root = Root::load(scratch.path()).expect("load root");
    let preset = root.presets.get(PRESET_ID).expect("preset");
    let evaluation = evaluate(&root, "nes", preset).expect("evaluate preset");
    let template = root.template("nes-retroarch").expect("nes template");
    assert!(matches!(template, TemplateRef::Retroarch(_)));
    let game = GameManifest {
        is_manifest: true,
        manifest_dir: rom.parent().expect("rom parent").to_path_buf(),
        content: rom,
        engines: BTreeMap::from([("vice".to_string(), Json::Array(Vec::new()))]),
    };
    let launch_dir = scratch.path().join("launch");
    let error = RetroarchHandler
        .compose_for_game(&root, template, &evaluation.config, &game, &launch_dir)
        .expect_err("non-object engines.vice must fail directly");
    assert_eq!(error.code(), "config_error");
    assert_eq!(error.to_string(), "engines.vice must be a JSON object");
}
