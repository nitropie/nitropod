//! Integration tests for the standalone yquake2 template, protocol, validation, and handler.

#[path = "../../support/mod.rs"]
mod support;

#[path = "../../support/json.rs"]
mod support_json;

#[path = "../../support/display_tool.rs"]
mod display_tool;

use nitropod::json::{parse, Json};
use nitropod::schema;
use nitropod::{evaluate, handler_for, Root, Yquake2Template, YQUAKE2_TEMPLATE_SCHEMA_ID};

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use support::TempRoot;

const BIN: &str = env!("CARGO_BIN_EXE_nitropod");
const PRESET_ID: &str = "0f1e2d3c-4b5a-5c6d-8e7f-000000000090";

fn write_stub(path: &Path, tag: &str) {
    fs::create_dir_all(path.parent().expect("parent")).expect("create bin dir");
    fs::write(
        path,
        format!(
            "#!/bin/sh\n{{\n  printf 'TAG={tag}\\n'\n  printf 'HOME=%s\\n' \"$HOME\"\n  printf 'DIR_OK=%s\\n' \"$(test -d \"$HOME\" && echo yes || echo no)\"\n  for arg in \"$@\"; do printf 'ARG=%s\\n' \"$arg\"; done\n}} > \"$STUB_RECORD\"\nexit 0\n"
        ),
    )
    .expect("write stub");
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("chmod stub");
}

fn setup_yquake2_root(scratch: &TempRoot, options_override: Option<Json>) -> (PathBuf, PathBuf) {
    let bin = scratch.path().join("bin");
    let exe_base = bin.join("yquake2");
    let exe_xatrix = bin.join("yquake2-the-reckoning");
    let exe_rogue = bin.join("yquake2-ground-zero");
    write_stub(&exe_base, "baseq2");
    write_stub(&exe_xatrix, "xatrix");
    write_stub(&exe_rogue, "rogue");

    scratch.write_executable_catalog(&[
        ("yquake2", &exe_base),
        ("yquake2-the-reckoning", &exe_xatrix),
        ("yquake2-ground-zero", &exe_rogue),
    ]);

    let options = options_override.unwrap_or_else(|| {
        parse(
            r#"{
              "renderer": {
                "type": {"enum": ["gles3", "soft"]},
                "default": "gles3",
                "metadata": {
                  "label": "Renderer",
                  "category": "Video",
                  "valueLabels": {"gles3": "GLES 3", "soft": "Software"}
                }
              },
              "vsync": {
                "type": {"enum": ["on", "off"]},
                "default": "on",
                "metadata": {"label": "VSync", "category": "Video"}
              }
            }"#,
        )
        .expect("options json")
    });

    let mut template = parse(
        r#"{
          "schema": "nitropod.yquake2.template",
          "version": 1,
          "id": "quake2-yquake2",
          "system": "quake2",
          "executables": {
            "baseq2": "yquake2@1.0",
            "xatrix": "yquake2-the-reckoning@1.0",
            "rogue": "yquake2-ground-zero@1.0"
          },
          "defaultExtension": "baseq2",
          "saveDir": "~/saves/ports/quake2",
          "options": {},
          "rules": []
        }"#,
    )
    .expect("template json");
    template.insert("options", options);
    scratch.write_json("templates/quake2/quake2-yquake2.json", &template);

    let preset = parse(&format!(
        r#"{{
          "schema": "nitropod.preset",
          "version": 1,
          "uuid": "{PRESET_ID}",
          "name": "Default",
          "origin": "device",
          "template": "quake2-yquake2",
          "selection": {{}}
        }}"#
    ))
    .expect("preset json");
    scratch.write_json(&format!("presets/quake2/{PRESET_ID}.json"), &preset);

    let system = parse(&format!(
        r#"{{
          "schema": "nitropod.system",
          "version": 1,
          "system": "quake2",
          "templates": ["quake2-yquake2"],
          "presets": ["{PRESET_ID}"],
          "systemDefault": "{PRESET_ID}"
        }}"#
    ))
    .expect("system json");
    scratch.write_json("systems/quake2.json", &system);

    let fake_home = scratch.path().join("fake-home");
    let runtime = scratch.path().join("runtime");
    fs::create_dir_all(&runtime).expect("create runtime");
    fs::set_permissions(&runtime, fs::Permissions::from_mode(0o700)).expect("chmod runtime");
    (fake_home, runtime)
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

fn assert_config_error_exit_78(output: Output, record: &Path, label: &str) -> String {
    assert_eq!(
        output.status.code(),
        Some(78),
        "case {label} stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!record.exists(), "stub must not run for {label}");
    let stderr = String::from_utf8(output.stderr).expect("utf8 stderr");
    let error = parse(&stderr).expect("error json");
    schema::validate_schema("nitropod.error", &error).expect("error schema");
    assert_eq!(
        error.get("code").and_then(Json::as_str),
        Some("config_error"),
        "case {label}"
    );
    error
        .get("message")
        .and_then(Json::as_str)
        .expect("error message")
        .to_string()
}

fn parse_record(record: &Path) -> (String, String, String, Vec<String>) {
    let text = fs::read_to_string(record).expect("read record");
    let mut tag = String::new();
    let mut home = String::new();
    let mut dir_ok = String::new();
    let mut args = Vec::new();
    for line in text.lines() {
        if let Some(v) = line.strip_prefix("TAG=") {
            tag = v.to_string();
        } else if let Some(v) = line.strip_prefix("HOME=") {
            home = v.to_string();
        } else if let Some(v) = line.strip_prefix("DIR_OK=") {
            dir_ok = v.to_string();
        } else if let Some(v) = line.strip_prefix("ARG=") {
            args.push(v.to_string());
        }
    }
    (tag, home, dir_ok, args)
}

#[test]
fn yquake2_schema_and_parser_validate_positive_and_negative_cases() {
    let valid = parse(
        r#"{
          "schema": "nitropod.yquake2.template",
          "version": 1,
          "id": "quake2-yquake2",
          "system": "quake2",
          "executables": {"baseq2": "yquake2@1.0"},
          "defaultExtension": "baseq2",
          "saveDir": "~/saves/quake2",
          "options": {},
          "rules": []
        }"#,
    )
    .expect("valid json");
    schema::validate_schema(YQUAKE2_TEMPLATE_SCHEMA_ID, &valid).expect("valid schema");
    schema::validate_schema("yquake2-template", &valid).expect("valid alias");
    let parsed = Yquake2Template::from_json(&valid).expect("parse valid");
    assert_eq!(parsed.cfg_dir, "yquake2");

    let mut custom_cfg = valid.clone();
    custom_cfg.insert("cfgDir", Json::String("yq2-custom".to_string()));
    assert_eq!(
        Yquake2Template::from_json(&custom_cfg)
            .expect("parse custom cfgDir")
            .cfg_dir,
        "yq2-custom"
    );

    let invalid_cases = [
        (
            "empty_executables",
            r#"{"schema":"nitropod.yquake2.template","version":1,"id":"q2","system":"quake2","executables":{},"defaultExtension":"baseq2","saveDir":"~/saves","options":{},"rules":[]}"#,
        ),
        (
            "default_not_in_executables",
            r#"{"schema":"nitropod.yquake2.template","version":1,"id":"q2","system":"quake2","executables":{"baseq2":"yquake2@1.0"},"defaultExtension":"rogue","saveDir":"~/saves","options":{},"rules":[]}"#,
        ),
        (
            "relative_save_dir",
            r#"{"schema":"nitropod.yquake2.template","version":1,"id":"q2","system":"quake2","executables":{"baseq2":"yquake2@1.0"},"defaultExtension":"baseq2","saveDir":"saves/q2","options":{},"rules":[]}"#,
        ),
        (
            "traversal_save_dir",
            r#"{"schema":"nitropod.yquake2.template","version":1,"id":"q2","system":"quake2","executables":{"baseq2":"yquake2@1.0"},"defaultExtension":"baseq2","saveDir":"~/saves/../evil","options":{},"rules":[]}"#,
        ),
        (
            "traversal_cfg_dir",
            r#"{"schema":"nitropod.yquake2.template","version":1,"id":"q2","system":"quake2","executables":{"baseq2":"yquake2@1.0"},"defaultExtension":"baseq2","saveDir":"~/saves","cfgDir":"../evil","options":{},"rules":[]}"#,
        ),
        (
            "slash_cfg_dir",
            r#"{"schema":"nitropod.yquake2.template","version":1,"id":"q2","system":"quake2","executables":{"baseq2":"yquake2@1.0"},"defaultExtension":"baseq2","saveDir":"~/saves","cfgDir":"a/b","options":{},"rules":[]}"#,
        ),
        (
            "traversal_extension_key",
            r#"{"schema":"nitropod.yquake2.template","version":1,"id":"q2","system":"quake2","executables":{"../bad":"yquake2@1.0"},"defaultExtension":"../bad","saveDir":"~/saves","options":{},"rules":[]}"#,
        ),
        (
            "unknown_field",
            r#"{"schema":"nitropod.yquake2.template","version":1,"id":"q2","system":"quake2","executables":{"baseq2":"yquake2@1.0"},"defaultExtension":"baseq2","saveDir":"~/saves","extra":true,"options":{},"rules":[]}"#,
        ),
    ];
    for (label, text) in invalid_cases {
        let value = parse(text).expect("json");
        assert!(
            Yquake2Template::from_json(&value).is_err(),
            "expected error for {label}"
        );
    }
}

#[test]
fn yquake2_options_v2_and_repair_work() {
    let scratch = TempRoot::from_fixture("yquake2-protocol");
    let (fake_home, runtime) = setup_yquake2_root(&scratch, None);
    let out = run_cli(
        &scratch,
        &fake_home,
        &runtime,
        &["options", "--system", "quake2"],
        None,
    );
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let doc = parse(&String::from_utf8(out.stdout).expect("utf8")).expect("options json");
    schema::validate_schema("nitropod.options", &doc).expect("options schema");
    assert_eq!(doc.get("version").and_then(Json::as_i64), Some(2));
    let rows = doc
        .get("rows")
        .and_then(Json::as_array)
        .expect("rows array");
    assert_eq!(rows.len(), 2);
    for row in rows {
        assert_eq!(
            row.get("group").and_then(Json::as_array),
            Some(&vec![Json::String("Video".to_string())][..])
        );
    }
    let renderer_row = rows
        .iter()
        .find(|row| row.get("path").and_then(Json::as_str) == Some("options.renderer"))
        .expect("renderer row");
    assert_eq!(
        renderer_row
            .get("choices")
            .and_then(Json::as_array)
            .and_then(|arr| arr.first())
            .and_then(|c| c.get("label"))
            .and_then(Json::as_str),
        Some("GLES 3")
    );

    let bad_preset = scratch.path().join("bad-preset.json");
    fs::write(
        &bad_preset,
        format!(
            r#"{{
              "schema": "nitropod.preset",
              "version": 1,
              "uuid": "{PRESET_ID}",
              "name": "Bad",
              "origin": "device",
              "template": "quake2-yquake2",
              "selection": {{
                "options.resolution": "9999x9999",
                "options.unknown": "x"
              }}
            }}"#
        ),
    )
    .expect("write bad preset");
    let repair_out = run_cli(
        &scratch,
        &fake_home,
        &runtime,
        &[
            "repair",
            "--system",
            "quake2",
            "--config",
            &bad_preset.to_string_lossy(),
        ],
        None,
    );
    assert_eq!(
        repair_out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&repair_out.stderr)
    );
    let repaired = parse(&String::from_utf8(repair_out.stdout).expect("utf8")).expect("repaired");
    assert_eq!(
        repaired.get("selection").and_then(Json::as_object),
        Some(&std::collections::BTreeMap::new())
    );
}

#[test]
fn yquake2_launch_resolves_extensions_video_cvars_home_and_ensure_dirs() {
    let scratch = TempRoot::from_fixture("yquake2-launch");
    let (fake_home, runtime) = setup_yquake2_root(&scratch, None);
    let preset_path = scratch
        .path()
        .join(format!("presets/quake2/{PRESET_ID}.json"));
    let q2_root = scratch.path().join("roms/quake2");
    let base_dir = q2_root.join("baseq2");
    let rogue_dir = q2_root.join("rogue");
    fs::create_dir_all(&base_dir).expect("create baseq2");
    fs::create_dir_all(&rogue_dir).expect("create rogue");
    fs::write(base_dir.join("pak0.pak"), b"pak").expect("write base pak");
    let rogue_pak = rogue_dir.join("pak0.pak");
    fs::write(&rogue_pak, b"pak").expect("write rogue pak");

    let xatrix_manifest = base_dir.join("xatrix.game");
    fs::write(
        &xatrix_manifest,
        r#"{"schema":"nitropod.game","version":1,"content":"pak0.pak","engines":{"yquake2":{"extension":"xatrix"}}}"#,
    )
    .expect("write xatrix manifest");
    let record_xatrix = scratch.path().join("record-xatrix");
    let out = run_cli(
        &scratch,
        &fake_home,
        &runtime,
        &[
            "run",
            "--system",
            "quake2",
            "--config",
            &preset_path.to_string_lossy(),
            "--",
            &xatrix_manifest.to_string_lossy(),
        ],
        Some(&record_xatrix),
    );
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let expected_home = fake_home.join("saves/ports/quake2");
    assert!(expected_home.is_dir());
    let (tag, home, dir_ok, args) = parse_record(&record_xatrix);
    assert_eq!(tag, "xatrix");
    assert_eq!(home, expected_home.to_string_lossy());
    assert_eq!(dir_ok, "yes");
    assert_eq!(
        args,
        vec![
            "-datadir",
            &q2_root.to_string_lossy(),
            "-cfgdir",
            "yquake2",
            "+set",
            "r_vsync",
            "1",
            "+set",
            "vid_renderer",
            "gles3",
        ]
    );

    let rogue_manifest = rogue_dir.join("rogue.game");
    fs::write(&rogue_manifest, r#"{"schema":"nitropod.game","version":1}"#)
        .expect("write rogue manifest");
    let record_omitted = scratch.path().join("record-omitted");
    let out_omitted = run_cli(
        &scratch,
        &fake_home,
        &runtime,
        &[
            "run",
            "--system",
            "quake2",
            "--config",
            &preset_path.to_string_lossy(),
            "--",
            &rogue_manifest.to_string_lossy(),
        ],
        Some(&record_omitted),
    );
    assert_eq!(out_omitted.status.code(), Some(0));
    let (tag, _, _, args) = parse_record(&record_omitted);
    assert_eq!(tag, "rogue");
    assert_eq!(args[1], q2_root.to_string_lossy().as_ref());

    let override_preset = scratch.path().join("override-preset.json");
    fs::write(
        &override_preset,
        r#"{
          "schema": "nitropod.preset",
          "version": 1,
          "uuid": "0f1e2d3c-4b5a-5c6d-8e7f-000000000091",
          "name": "Low",
          "origin": "device",
          "template": "quake2-yquake2",
          "selection": {
            "options.renderer": "soft",
            "options.vsync": "off"
          }
        }"#,
    )
    .expect("write override preset");
    let record_plain = scratch.path().join("record-plain");
    let out_plain = run_cli(
        &scratch,
        &fake_home,
        &runtime,
        &[
            "run",
            "--system",
            "quake2",
            "--config",
            &override_preset.to_string_lossy(),
            "--",
            &rogue_pak.to_string_lossy(),
        ],
        Some(&record_plain),
    );
    assert_eq!(out_plain.status.code(), Some(0));
    let (tag, _, _, args) = parse_record(&record_plain);
    assert_eq!(tag, "rogue");
    assert!(args.windows(2).any(|w| w == ["r_vsync", "0"]));
    assert!(args.windows(2).any(|w| w == ["vid_renderer", "soft"]));
}

#[test]
fn yquake2_rejects_unknown_extension_traversal_invalid_video_and_missing_exe() {
    let scratch = TempRoot::from_fixture("yquake2-neg");
    let (fake_home, runtime) = setup_yquake2_root(&scratch, None);
    let preset_path = scratch
        .path()
        .join(format!("presets/quake2/{PRESET_ID}.json"));
    let unknown_dir = scratch.path().join("roms/quake2/unknown_mod");
    fs::create_dir_all(&unknown_dir).expect("create unknown dir");
    let pak = unknown_dir.join("pak0.pak");
    fs::write(&pak, b"pak").expect("write pak");

    let cases = [
        (
            "unknown_ext",
            r#"{"schema":"nitropod.game","version":1,"content":"pak0.pak","engines":{"yquake2":{"extension":"ctf"}}}"#,
            Some("baseq2, rogue, xatrix"),
        ),
        (
            "traversal_ext",
            r#"{"schema":"nitropod.game","version":1,"content":"pak0.pak","engines":{"yquake2":{"extension":"../evil"}}}"#,
            None,
        ),
        (
            "unknown_field",
            r#"{"schema":"nitropod.game","version":1,"content":"pak0.pak","engines":{"yquake2":{"extension":"baseq2","extra":true}}}"#,
            None,
        ),
    ];
    for (label, body, expected_known) in cases {
        let manifest = unknown_dir.join(format!("{label}.game"));
        fs::write(&manifest, body).expect("write manifest");
        let record = scratch.path().join(format!("record-{label}"));
        let output = run_cli(
            &scratch,
            &fake_home,
            &runtime,
            &[
                "run",
                "--system",
                "quake2",
                "--config",
                &preset_path.to_string_lossy(),
                "--",
                &manifest.to_string_lossy(),
            ],
            Some(&record),
        );
        let message = assert_config_error_exit_78(output, &record, label);
        if let Some(known) = expected_known {
            assert!(
                message.contains(known),
                "msg {:?} missing {}",
                message,
                known
            );
        }
    }

    let record_dir = scratch.path().join("record-unknown-dir");
    let out_dir = run_cli(
        &scratch,
        &fake_home,
        &runtime,
        &[
            "run",
            "--system",
            "quake2",
            "--config",
            &preset_path.to_string_lossy(),
            "--",
            &pak.to_string_lossy(),
        ],
        Some(&record_dir),
    );
    let msg = assert_config_error_exit_78(out_dir, &record_dir, "unknown_dir_fallback");
    assert!(msg.contains("baseq2, rogue, xatrix"));

    let missing_exe_scratch = TempRoot::from_fixture("yquake2-missing-exe");
    let (m_home, m_runtime) = setup_yquake2_root(&missing_exe_scratch, None);
    missing_exe_scratch.mutate("templates/quake2/quake2-yquake2.json", |doc| {
        doc.insert(
            "executables",
            parse(r#"{"baseq2":"nonexistent@1.0"}"#).expect("missing exe map"),
        );
    });
    let m_out = run_cli(
        &missing_exe_scratch,
        &m_home,
        &m_runtime,
        &["presets", "--system", "quake2"],
        None,
    );
    assert_eq!(m_out.status.code(), Some(78));
    let m_err = parse(&String::from_utf8(m_out.stderr).expect("utf8")).expect("err json");
    assert_eq!(
        m_err.get("code").and_then(Json::as_str),
        Some("unknown_ref")
    );
}

const DISPLAY_SECTION: &str = r#"{"accept": "any", "default": "max:1280x720"}"#;

fn enable_display(scratch: &TempRoot) {
    scratch.mutate("templates/quake2/quake2-yquake2.json", |doc| {
        doc.insert("display", parse(DISPLAY_SECTION).expect("display json"));
    });
}

fn launch_args(scratch: &TempRoot, fake_home: &Path, runtime: &Path) -> Vec<String> {
    let preset = scratch
        .path()
        .join(format!("presets/quake2/{PRESET_ID}.json"));
    let dir = scratch.path().join("roms/quake2/baseq2");
    fs::create_dir_all(&dir).expect("create baseq2");
    let pak = dir.join("pak0.pak");
    fs::write(&pak, b"pak").expect("write pak");
    let record = scratch.path().join("record-display");
    let out = run_cli(
        scratch,
        fake_home,
        runtime,
        &[
            "run",
            "--system",
            "quake2",
            "--config",
            &preset.to_string_lossy(),
            "--",
            &pak.to_string_lossy(),
        ],
        Some(&record),
    );
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    parse_record(&record).3
}

fn cvar<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.windows(3)
        .find(|window| window[0] == "+set" && window[1] == name)
        .map(|window| window[2].as_str())
}

const DISPLAY_CVARS: [&str; 6] = [
    "vid_fullscreen",
    "r_mode",
    "r_customwidth",
    "r_customheight",
    "vid_rate",
    "vid_displayindex",
];

#[test]
fn yquake2_passes_the_resolved_display_as_cvars() {
    for (index, width, height, hz) in [(0, 1280, 720, 50), (1, 1920, 1080, 60)] {
        let scratch = TempRoot::from_fixture("yquake2-display");
        let (fake_home, runtime) = setup_yquake2_root(&scratch, None);
        enable_display(&scratch);
        let bin = display_tool::install(&scratch);
        display_tool::answer(
            &bin,
            "resolve.json",
            &display_tool::resolve_answer(index, width, height, hz),
        );
        let args = launch_args(&scratch, &fake_home, &runtime);
        assert_eq!(cvar(&args, "vid_fullscreen"), Some("1"));
        assert_eq!(cvar(&args, "r_mode"), Some("-1"));
        assert_eq!(
            cvar(&args, "r_customwidth"),
            Some(width.to_string().as_str())
        );
        assert_eq!(
            cvar(&args, "r_customheight"),
            Some(height.to_string().as_str())
        );
        assert_eq!(cvar(&args, "vid_rate"), Some(hz.to_string().as_str()));
        assert_eq!(
            cvar(&args, "vid_displayindex"),
            Some(index.to_string().as_str()),
            "the display index is 0-based"
        );
    }
}

#[test]
fn yquake2_without_a_resolved_display_passes_no_display_cvars() {
    let scratch = TempRoot::from_fixture("yquake2-no-display");
    let (fake_home, runtime) = setup_yquake2_root(&scratch, None);
    let args = launch_args(&scratch, &fake_home, &runtime);
    for name in DISPLAY_CVARS {
        assert_eq!(cvar(&args, name), None, "{name}");
    }

    let unavailable = TempRoot::from_fixture("yquake2-display-down");
    let (fake_home, runtime) = setup_yquake2_root(&unavailable, None);
    enable_display(&unavailable);
    let bin = display_tool::install(&unavailable);
    display_tool::answer(&bin, "resolve.fail", "no output");
    let args = launch_args(&unavailable, &fake_home, &runtime);
    for name in DISPLAY_CVARS {
        assert_eq!(cvar(&args, name), None, "{name}");
    }
}

fn repaired_selection(scratch: &TempRoot, selection: &str) -> Json {
    let (fake_home, runtime) = (
        scratch.path().join("fake-home"),
        scratch.path().join("runtime"),
    );
    let preset = scratch.path().join("candidate.json");
    fs::write(
        &preset,
        format!(
            r#"{{"schema": "nitropod.preset", "version": 1, "uuid": "{PRESET_ID}",
                "name": "Old", "origin": "device", "template": "quake2-yquake2",
                "selection": {selection}}}"#
        ),
    )
    .expect("write candidate");
    let out = run_cli(
        scratch,
        &fake_home,
        &runtime,
        &[
            "repair",
            "--system",
            "quake2",
            "--config",
            &preset.to_string_lossy(),
        ],
        None,
    );
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let repaired = parse(&String::from_utf8(out.stdout).expect("utf8")).expect("repaired");
    repaired.get("selection").expect("selection").clone()
}

fn selection_of(text: &str) -> Json {
    parse(text).expect("selection json")
}

#[test]
fn repair_turns_a_static_resolution_into_a_display_cap() {
    let scratch = TempRoot::from_fixture("yquake2-repair-resolution");
    setup_yquake2_root(&scratch, None);
    enable_display(&scratch);
    assert_eq!(
        repaired_selection(&scratch, r#"{"options.resolution": "1280x720"}"#),
        selection_of(r#"{"display": "max:1280x720"}"#)
    );
    assert_eq!(
        repaired_selection(
            &scratch,
            r#"{"options.resolution": "640x480", "options.renderer": "soft"}"#
        ),
        selection_of(r#"{"display": "max:640x480", "options.renderer": "soft"}"#)
    );
}

#[test]
fn repair_keeps_an_explicit_display_and_drops_a_malformed_resolution() {
    let scratch = TempRoot::from_fixture("yquake2-repair-keep");
    setup_yquake2_root(&scratch, None);
    enable_display(&scratch);
    assert_eq!(
        repaired_selection(
            &scratch,
            r#"{"options.resolution": "1280x720", "display": "1920x1080@60"}"#
        ),
        selection_of(r#"{"display": "1920x1080@60"}"#)
    );
    assert_eq!(
        repaired_selection(
            &scratch,
            r#"{"options.resolution": "1280x720", "display": "default"}"#
        ),
        selection_of(r#"{"display": "default"}"#)
    );
    for bad in ["fast", "0x720", "1280x720@60", "01280x720", "1280x", ""] {
        assert_eq!(
            repaired_selection(&scratch, &format!(r#"{{"options.resolution": "{bad}"}}"#)),
            selection_of("{}"),
            "{bad:?}"
        );
    }
}

#[test]
fn repair_only_drops_a_static_resolution_without_a_display_section() {
    let scratch = TempRoot::from_fixture("yquake2-repair-no-display");
    setup_yquake2_root(&scratch, None);
    assert_eq!(
        repaired_selection(&scratch, r#"{"options.resolution": "1280x720"}"#),
        selection_of("{}")
    );
}

#[test]
fn repair_leaves_a_declared_resolution_option_alone() {
    let scratch = TempRoot::from_fixture("yquake2-repair-declared");
    let options = parse(
        r#"{"resolution": {"type": {"enum": ["1280x720", "640x480"]}, "default": "1280x720",
            "metadata": {"label": "Resolution", "category": "Video"}}}"#,
    )
    .expect("options json");
    setup_yquake2_root(&scratch, Some(options));
    enable_display(&scratch);
    assert_eq!(
        repaired_selection(
            &scratch,
            r#"{"options.resolution": "640x480", "options.unknown": "x"}"#
        ),
        selection_of(r#"{"options.resolution": "640x480"}"#)
    );
}

fn wrap_options(optional: Option<bool>, default_value: &str) -> Json {
    let mut options = parse(&format!(
        r#"{{
          "renderer": {{
            "type": {{"enum": ["gles3", "soft"]}},
            "default": "gles3",
            "metadata": {{
              "label": "Renderer",
              "category": "Video",
              "valueLabels": {{"gles3": "GLES 3", "soft": "Software"}}
            }}
          }},
          "vsync": {{
            "type": {{"enum": ["on", "off"]}},
            "default": "on",
            "metadata": {{"label": "VSync", "category": "Video"}}
          }},
          "gamemode": {{
            "type": {{"enum": ["off", "on"]}},
            "default": "{default_value}",
            "metadata": {{"label": "Game mode", "category": "Game"}},
            "apply": {{
              "on": [{{"action": "wrapWith", "tool": "gamemode@latest"}}],
              "off": []
            }}
          }}
        }}"#
    ))
    .expect("wrap options json");
    if let Some(optional) = optional {
        let gamemode = support_json::field_mut(&mut options, "gamemode");
        let apply = support_json::field_mut(gamemode, "apply");
        let actions = support_json::array_mut(support_json::field_mut(apply, "on"));
        actions[0]
            .as_object_mut()
            .expect("wrapWith action object")
            .insert("optional".to_string(), Json::Bool(optional));
    }
    options
}

fn add_gamemode_rule(scratch: &TempRoot) {
    scratch.mutate("templates/quake2/quake2-yquake2.json", |document| {
        document.insert(
            "rules",
            parse(
                r#"[{
                  "id": "gamemode_required",
                  "if": {"path": "options.gamemode", "equals": "on"},
                  "requires": {"tool": "gamemode@latest"}
                }]"#,
            )
            .expect("rule json"),
        );
    });
}

fn install_gamemode_tool(scratch: &TempRoot) -> PathBuf {
    let bin = scratch.path().join("bin");
    fs::create_dir_all(&bin).expect("create bin");
    let wrapper = bin.join("gamemode-wrapper");
    let record = scratch.path().join("gamemode-record");
    fs::write(
        &wrapper,
        format!(
            "#!/bin/sh\n{{\n  for arg in \"$@\"; do printf 'ARG=%s\\n' \"$arg\"; done\n}} > \"{}\"\nexec \"$@\"\n",
            record.display()
        ),
    )
    .expect("write wrapper stub");
    fs::set_permissions(&wrapper, fs::Permissions::from_mode(0o755)).expect("chmod wrapper stub");
    scratch.mutate("catalog/tools/gamemode-1.8.2.json", |document| {
        document.insert("exec", Json::String(wrapper.to_string_lossy().into_owned()));
    });
    record
}

fn remove_gamemode_tool(scratch: &TempRoot) {
    fs::remove_file(scratch.path().join("catalog/tools/gamemode-1.8.2.json"))
        .expect("remove gamemode tool");
    scratch.mutate(support::TOOL_ALIASES_FIXTURE, |document| {
        document
            .as_object_mut()
            .expect("aliases object")
            .get_mut("tools")
            .and_then(Json::as_object_mut)
            .expect("tool aliases")
            .remove("gamemode");
    });
}

fn wrapper_args(record: &Path) -> Vec<String> {
    fs::read_to_string(record)
        .unwrap_or_else(|error| panic!("read wrapper record {}: {}", record.display(), error))
        .lines()
        .filter_map(|line| line.strip_prefix("ARG=").map(str::to_string))
        .collect()
}

fn make_yquake2_content(scratch: &TempRoot) -> (PathBuf, PathBuf) {
    let q2_root = scratch.path().join("roms/quake2");
    let base_dir = q2_root.join("baseq2");
    fs::create_dir_all(&base_dir).expect("create baseq2");
    let pak = base_dir.join("pak0.pak");
    fs::write(&pak, b"pak").expect("write pak");
    (q2_root, pak)
}

fn gamemode_row(document: &Json) -> &Json {
    document
        .get("rows")
        .and_then(Json::as_array)
        .expect("rows")
        .iter()
        .find(|row| row.get("path").and_then(Json::as_str) == Some("options.gamemode"))
        .expect("gamemode row")
}

#[test]
fn yquake2_wrap_with_rejects_other_action_kinds() {
    let scratch = TempRoot::from_fixture("yquake2-wrap-bad-action");
    setup_yquake2_root(&scratch, Some(wrap_options(None, "on")));
    for action in [
        r#"{"action": "addArgs", "args": ["--x"]}"#,
        r#"{"action": "setKey", "target": "core", "key": "k", "value": "v"}"#,
    ] {
        let replacement = parse(action).expect("action json");
        scratch.mutate("templates/quake2/quake2-yquake2.json", |document| {
            let gamemode = support_json::field_mut(document, "options");
            let gamemode = support_json::field_mut(gamemode, "gamemode");
            let apply = support_json::field_mut(gamemode, "apply");
            let actions = support_json::array_mut(support_json::field_mut(apply, "on"));
            actions[0] = replacement.clone();
        });
        let error = Root::load(scratch.path()).expect_err("non-wrapWith action must fail");
        assert_eq!(error.code(), "invalid_document");
        assert!(
            error.to_string().contains("options.gamemode.apply.on[0]"),
            "unexpected error: {}",
            error
        );
    }
}

#[test]
fn yquake2_strict_wrap_with_present_wraps_and_preserves_args_order() {
    let scratch = TempRoot::from_fixture("yquake2-wrap-strict-present");
    let (fake_home, runtime) = setup_yquake2_root(&scratch, Some(wrap_options(None, "on")));
    add_gamemode_rule(&scratch);
    enable_display(&scratch);
    let bin = display_tool::install(&scratch);
    display_tool::answer(
        &bin,
        "resolve.json",
        &display_tool::resolve_answer(0, 1280, 720, 50),
    );
    let wrapper_record = install_gamemode_tool(&scratch);
    let (q2_root, pak) = make_yquake2_content(&scratch);
    let preset_path = scratch
        .path()
        .join(format!("presets/quake2/{PRESET_ID}.json"));
    let record = scratch.path().join("record-strict-present");
    let out = run_cli(
        &scratch,
        &fake_home,
        &runtime,
        &[
            "run",
            "--system",
            "quake2",
            "--config",
            &preset_path.to_string_lossy(),
            "--",
            &pak.to_string_lossy(),
        ],
        Some(&record),
    );
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.stderr.is_empty());
    let expected_args = vec![
        "-datadir".to_string(),
        q2_root.to_string_lossy().into_owned(),
        "-cfgdir".to_string(),
        "yquake2".to_string(),
        "+set".to_string(),
        "vid_fullscreen".to_string(),
        "1".to_string(),
        "+set".to_string(),
        "r_mode".to_string(),
        "-1".to_string(),
        "+set".to_string(),
        "r_customwidth".to_string(),
        "1280".to_string(),
        "+set".to_string(),
        "r_customheight".to_string(),
        "720".to_string(),
        "+set".to_string(),
        "vid_rate".to_string(),
        "50".to_string(),
        "+set".to_string(),
        "vid_displayindex".to_string(),
        "0".to_string(),
        "+set".to_string(),
        "r_vsync".to_string(),
        "1".to_string(),
        "+set".to_string(),
        "vid_renderer".to_string(),
        "gles3".to_string(),
    ];
    let mut expected_wrapper = vec![scratch
        .path()
        .join("bin/yquake2")
        .to_string_lossy()
        .into_owned()];
    expected_wrapper.extend(expected_args.clone());
    assert_eq!(wrapper_args(&wrapper_record), expected_wrapper);
    let (tag, _, _, args) = parse_record(&record);
    assert_eq!(tag, "baseq2");
    assert_eq!(args, expected_args);
}

#[test]
fn yquake2_strict_wrap_with_without_rule_is_rejected_at_load() {
    let scratch = TempRoot::from_fixture("yquake2-wrap-strict-no-rule");
    setup_yquake2_root(&scratch, Some(wrap_options(None, "on")));
    let error = Root::load(scratch.path()).expect_err("strict wrapper without rule must fail");
    assert_eq!(error.code(), "invalid_document");
    assert_eq!(
        error.to_string(),
        "invalid \"nitropod.yquake2.template\" document at templates/quake2/quake2-yquake2.json: wrapWith tool \"gamemode@latest\" on option \"options.gamemode\" value \"on\" needs an unconditional matching requires-tool rule"
    );
}

#[test]
fn yquake2_strict_wrap_with_missing_tool_reports_required_tool_error() {
    let scratch = TempRoot::from_fixture("yquake2-wrap-strict-missing");
    let (fake_home, runtime) = setup_yquake2_root(&scratch, Some(wrap_options(None, "on")));
    add_gamemode_rule(&scratch);
    remove_gamemode_tool(&scratch);
    let (_, pak) = make_yquake2_content(&scratch);
    let preset_path = scratch
        .path()
        .join(format!("presets/quake2/{PRESET_ID}.json"));
    let preset_text = preset_path.to_string_lossy().into_owned();

    let out = run_cli(
        &scratch,
        &fake_home,
        &runtime,
        &["validate", "--system", "quake2", "--config", &preset_text],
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

    let out = run_cli(
        &scratch,
        &fake_home,
        &runtime,
        &["options", "--system", "quake2", "--config", &preset_text],
        None,
    );
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let options = parse(&String::from_utf8(out.stdout).expect("stdout utf8")).expect("json");
    assert_eq!(
        gamemode_row(&options).get("availability"),
        Some(
            &parse(r#"{"available": false, "reason": "gamemode_required"}"#).expect("availability")
        )
    );

    let record = scratch.path().join("record-strict-missing");
    let out = run_cli(
        &scratch,
        &fake_home,
        &runtime,
        &[
            "run",
            "--system",
            "quake2",
            "--config",
            &preset_text,
            "--",
            &pak.to_string_lossy(),
        ],
        Some(&record),
    );
    let message = assert_config_error_exit_78(out, &record, "strict missing");
    assert_eq!(
        message,
        "preset is incompatible: options.gamemode: rule-violated (rule gamemode_required)"
    );

    let root = Root::load(scratch.path()).expect("load strict root");
    let preset = root.presets.get(PRESET_ID).expect("preset");
    let evaluation = evaluate(&root, "quake2", preset).expect("evaluate");
    let template = root.template("quake2-yquake2").expect("template");
    let launch_dir = scratch.path().join("planned-launch");
    let error = handler_for(template)
        .compose(&root, template, &evaluation.config, &pak, &launch_dir)
        .expect_err("strict wrapper without tool must fail");
    assert_eq!(error.code(), "config_error");
    assert_eq!(
        error.to_string(),
        "required tool \"gamemode@latest\" is unavailable: unknown tool ref \"gamemode@latest\" at <resolve>"
    );
}

#[test]
fn yquake2_optional_wrap_with_present_wraps() {
    let scratch = TempRoot::from_fixture("yquake2-wrap-optional-present");
    let (fake_home, runtime) = setup_yquake2_root(&scratch, Some(wrap_options(Some(true), "on")));
    let wrapper_record = install_gamemode_tool(&scratch);
    let (q2_root, pak) = make_yquake2_content(&scratch);
    let preset_path = scratch
        .path()
        .join(format!("presets/quake2/{PRESET_ID}.json"));
    let record = scratch.path().join("record-optional-present");
    let out = run_cli(
        &scratch,
        &fake_home,
        &runtime,
        &[
            "run",
            "--system",
            "quake2",
            "--config",
            &preset_path.to_string_lossy(),
            "--",
            &pak.to_string_lossy(),
        ],
        Some(&record),
    );
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.stderr.is_empty());
    let expected_wrapper_prefix = vec![
        scratch
            .path()
            .join("bin/yquake2")
            .to_string_lossy()
            .into_owned(),
        "-datadir".to_string(),
        q2_root.to_string_lossy().into_owned(),
        "-cfgdir".to_string(),
        "yquake2".to_string(),
    ];
    assert_eq!(wrapper_args(&wrapper_record)[..5], expected_wrapper_prefix);
    let (tag, _, _, _) = parse_record(&record);
    assert_eq!(tag, "baseq2");
}

#[test]
fn yquake2_optional_wrap_with_tool_absent_is_compatible_and_runs_unwrapped() {
    let scratch = TempRoot::from_fixture("yquake2-wrap-optional-absent");
    let (fake_home, runtime) = setup_yquake2_root(&scratch, Some(wrap_options(Some(true), "on")));
    remove_gamemode_tool(&scratch);
    let (_, pak) = make_yquake2_content(&scratch);
    let preset_path = scratch
        .path()
        .join(format!("presets/quake2/{PRESET_ID}.json"));
    let preset_text = preset_path.to_string_lossy().into_owned();

    let out = run_cli(
        &scratch,
        &fake_home,
        &runtime,
        &["validate", "--system", "quake2", "--config", &preset_text],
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
        &["options", "--system", "quake2", "--config", &preset_text],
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
    let gamemode = gamemode_row(&options);
    assert_eq!(
        gamemode.get("availability"),
        Some(&parse(r#"{"available": true}"#).expect("availability"))
    );
    assert_eq!(gamemode.get("default").and_then(Json::as_str), Some("on"));
    assert_eq!(gamemode.get("value").and_then(Json::as_str), Some("on"));
    assert_eq!(gamemode.get("problems"), Some(&Json::Array(Vec::new())));

    let record = scratch.path().join("record-optional-absent");
    let out = run_cli(
        &scratch,
        &fake_home,
        &runtime,
        &[
            "run",
            "--system",
            "quake2",
            "--config",
            &preset_text,
            "--",
            &pak.to_string_lossy(),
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
    let (tag, _, _, _) = parse_record(&record);
    assert_eq!(tag, "baseq2");
}

#[test]
fn yquake2_optional_wrap_with_requires_tool_rule_is_rejected_at_load() {
    let scratch = TempRoot::from_fixture("yquake2-wrap-optional-rule");
    setup_yquake2_root(&scratch, Some(wrap_options(Some(true), "on")));
    add_gamemode_rule(&scratch);
    let error = Root::load(scratch.path()).expect_err("optional wrapper with rule must fail");
    assert_eq!(error.code(), "invalid_document");
    assert_eq!(
        error.to_string(),
        "invalid \"nitropod.yquake2.template\" document at templates/quake2/quake2-yquake2.json: optional wrapWith tool \"gamemode@latest\" on option \"options.gamemode\" value \"on\" must not have an unconditional matching requires-tool rule"
    );
}
