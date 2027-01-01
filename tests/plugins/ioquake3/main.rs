//! Integration tests for the standalone ioquake3 template, protocol, validation, and handler.

#[path = "../../support/mod.rs"]
mod support;

#[path = "../../support/json.rs"]
mod support_json;

#[path = "../../support/display_tool.rs"]
mod display_tool;

use nitropod::json::{parse, Json};
use nitropod::schema;
use nitropod::{evaluate, handler_for, Ioquake3Template, Root, IOQUAKE3_TEMPLATE_SCHEMA_ID};

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use support::TempRoot;

const BIN: &str = env!("CARGO_BIN_EXE_nitropod");
const PRESET_ID: &str = "0f1e2d3c-4b5a-5c6d-8e7f-000000000095";

fn write_stub(path: &Path) {
    fs::create_dir_all(path.parent().expect("parent")).expect("create bin dir");
    fs::write(
        path,
        "#!/bin/sh\n{\n  printf 'HOME=%s\\n' \"$HOME\"\n  printf 'DIR_OK=%s\\n' \"$(test -d \"$HOME\" && echo yes || echo no)\"\n  for arg in \"$@\"; do printf 'ARG=%s\\n' \"$arg\"; done\n} > \"$STUB_RECORD\"\nexit 0\n",
    )
    .expect("write stub");
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("chmod stub");
}

fn setup_ioquake3_root(scratch: &TempRoot, options_override: Option<Json>) -> (PathBuf, PathBuf) {
    let exe = scratch.path().join("bin/ioquake3");
    write_stub(&exe);

    scratch.write_executable_catalog(&[("ioquake3", &exe)]);

    let options = options_override.unwrap_or_else(|| {
        parse(
            r#"{
              "renderer": {
                "type": {"enum": ["opengl2", "opengl1"]},
                "default": "opengl2",
                "metadata": {
                  "label": "Renderer",
                  "category": "Video",
                  "valueLabels": {"opengl2": "OpenGL 2", "opengl1": "OpenGL 1"}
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
          "schema": "nitropod.ioquake3.template",
          "version": 1,
          "id": "quake3-ioquake3",
          "system": "quake3",
          "executable": "ioquake3@1.0",
          "saveDir": "~/saves/ports/quake3",
          "options": {},
          "rules": []
        }"#,
    )
    .expect("template json");
    template.insert("options", options);
    scratch.write_json("templates/quake3/quake3-ioquake3.json", &template);

    let preset = parse(&format!(
        r#"{{
          "schema": "nitropod.preset",
          "version": 1,
          "uuid": "{PRESET_ID}",
          "name": "Default",
          "origin": "device",
          "template": "quake3-ioquake3",
          "selection": {{}}
        }}"#
    ))
    .expect("preset json");
    scratch.write_json(&format!("presets/quake3/{PRESET_ID}.json"), &preset);

    let system = parse(&format!(
        r#"{{
          "schema": "nitropod.system",
          "version": 1,
          "system": "quake3",
          "templates": ["quake3-ioquake3"],
          "presets": ["{PRESET_ID}"],
          "systemDefault": "{PRESET_ID}"
        }}"#
    ))
    .expect("system json");
    scratch.write_json("systems/quake3.json", &system);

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

fn assert_config_error_exit_78(output: Output, record: &Path, label: &str) {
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
}

fn parse_record(record: &Path) -> (String, String, Vec<String>) {
    let text = fs::read_to_string(record).expect("read record");
    let mut home = String::new();
    let mut dir_ok = String::new();
    let mut args = Vec::new();
    for line in text.lines() {
        if let Some(v) = line.strip_prefix("HOME=") {
            home = v.to_string();
        } else if let Some(v) = line.strip_prefix("DIR_OK=") {
            dir_ok = v.to_string();
        } else if let Some(v) = line.strip_prefix("ARG=") {
            args.push(v.to_string());
        }
    }
    (home, dir_ok, args)
}

#[test]
fn ioquake3_schema_and_parser_validate_positive_and_negative_cases() {
    let valid = parse(
        r#"{
          "schema": "nitropod.ioquake3.template",
          "version": 1,
          "id": "quake3-ioquake3",
          "system": "quake3",
          "executable": "ioquake3@1.0",
          "saveDir": "~/saves/quake3",
          "options": {},
          "rules": []
        }"#,
    )
    .expect("valid json");
    schema::validate_schema(IOQUAKE3_TEMPLATE_SCHEMA_ID, &valid).expect("valid schema");
    schema::validate_schema("ioquake3-template", &valid).expect("valid alias");
    let parsed = Ioquake3Template::from_json(&valid).expect("parse valid");
    assert_eq!(parsed.home_path, "ioquake3");

    let mut custom_home = valid.clone();
    custom_home.insert("homePath", Json::String("ioq3-custom".to_string()));
    assert_eq!(
        Ioquake3Template::from_json(&custom_home)
            .expect("parse custom homePath")
            .home_path,
        "ioq3-custom"
    );

    let invalid_cases = [
        (
            "relative_save_dir",
            r#"{"schema":"nitropod.ioquake3.template","version":1,"id":"q3","system":"quake3","executable":"ioquake3@1.0","saveDir":"saves/q3","options":{},"rules":[]}"#,
        ),
        (
            "traversal_save_dir",
            r#"{"schema":"nitropod.ioquake3.template","version":1,"id":"q3","system":"quake3","executable":"ioquake3@1.0","saveDir":"~/saves/../evil","options":{},"rules":[]}"#,
        ),
        (
            "traversal_home_path",
            r#"{"schema":"nitropod.ioquake3.template","version":1,"id":"q3","system":"quake3","executable":"ioquake3@1.0","saveDir":"~/saves","homePath":"../evil","options":{},"rules":[]}"#,
        ),
        (
            "slash_home_path",
            r#"{"schema":"nitropod.ioquake3.template","version":1,"id":"q3","system":"quake3","executable":"ioquake3@1.0","saveDir":"~/saves","homePath":"a/b","options":{},"rules":[]}"#,
        ),
        (
            "missing_executable",
            r#"{"schema":"nitropod.ioquake3.template","version":1,"id":"q3","system":"quake3","saveDir":"~/saves","options":{},"rules":[]}"#,
        ),
        (
            "unknown_field",
            r#"{"schema":"nitropod.ioquake3.template","version":1,"id":"q3","system":"quake3","executable":"ioquake3@1.0","saveDir":"~/saves","extra":true,"options":{},"rules":[]}"#,
        ),
    ];
    for (label, text) in invalid_cases {
        let value = parse(text).expect("json");
        assert!(
            Ioquake3Template::from_json(&value).is_err(),
            "expected error for {label}"
        );
    }
}

#[test]
fn ioquake3_options_v2_and_repair_work() {
    let scratch = TempRoot::from_fixture("ioquake3-protocol");
    let (fake_home, runtime) = setup_ioquake3_root(&scratch, None);
    let out = run_cli(
        &scratch,
        &fake_home,
        &runtime,
        &["options", "--system", "quake3"],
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
        Some("OpenGL 2")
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
              "template": "quake3-ioquake3",
              "selection": {{
                "options.renderer": "vulkan",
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
            "quake3",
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
fn ioquake3_launch_handles_baseq3_mods_video_cvars_home_and_ensure_dirs() {
    let scratch = TempRoot::from_fixture("ioquake3-launch");
    let (fake_home, runtime) = setup_ioquake3_root(&scratch, None);
    let preset_path = scratch
        .path()
        .join(format!("presets/quake3/{PRESET_ID}.json"));
    let q3_root = scratch.path().join("roms/quake3");
    let base_dir = q3_root.join("baseq3");
    let osp_dir = q3_root.join("osp");
    fs::create_dir_all(&base_dir).expect("create baseq3");
    fs::create_dir_all(&osp_dir).expect("create osp");
    let base_pk3 = base_dir.join("pak0.pk3");
    let osp_pk3 = osp_dir.join("pak0.pk3");
    fs::write(&base_pk3, b"pk3").expect("write base pk3");
    fs::write(&osp_pk3, b"pk3").expect("write osp pk3");

    let record_base = scratch.path().join("record-baseq3");
    let out_base = run_cli(
        &scratch,
        &fake_home,
        &runtime,
        &[
            "run",
            "--system",
            "quake3",
            "--config",
            &preset_path.to_string_lossy(),
            "--",
            &base_pk3.to_string_lossy(),
        ],
        Some(&record_base),
    );
    assert_eq!(
        out_base.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out_base.stderr)
    );
    let expected_home = fake_home.join("saves/ports/quake3");
    assert!(expected_home.is_dir());
    let (home, dir_ok, args) = parse_record(&record_base);
    assert_eq!(home, expected_home.to_string_lossy());
    assert_eq!(dir_ok, "yes");
    assert_eq!(
        args,
        vec![
            "+set",
            "fs_basepath",
            &q3_root.to_string_lossy(),
            "+set",
            "com_homepath",
            "ioquake3",
            "+set",
            "cl_renderer",
            "opengl2",
            "+set",
            "r_preferOpenGLES",
            "1",
            "+set",
            "r_swapInterval",
            "1",
        ]
    );

    let mod_manifest = base_dir.join("missionpack.game");
    fs::write(
        &mod_manifest,
        r#"{"schema":"nitropod.game","version":1,"content":"pak0.pk3","engines":{"ioquake3":{"extension":"missionpack"}}}"#,
    )
    .expect("write mod manifest");
    let record_mod = scratch.path().join("record-mod");
    let out_mod = run_cli(
        &scratch,
        &fake_home,
        &runtime,
        &[
            "run",
            "--system",
            "quake3",
            "--config",
            &preset_path.to_string_lossy(),
            "--",
            &mod_manifest.to_string_lossy(),
        ],
        Some(&record_mod),
    );
    assert_eq!(out_mod.status.code(), Some(0));
    let (_, _, mod_args) = parse_record(&record_mod);
    assert!(
        mod_args
            .windows(3)
            .any(|w| w == ["+set", "fs_game", "missionpack"]),
        "args: {mod_args:?}"
    );

    let override_preset = scratch.path().join("override-preset.json");
    fs::write(
        &override_preset,
        r#"{
          "schema": "nitropod.preset",
          "version": 1,
          "uuid": "0f1e2d3c-4b5a-5c6d-8e7f-000000000096",
          "name": "Alt",
          "origin": "device",
          "template": "quake3-ioquake3",
          "selection": {
            "options.renderer": "opengl1",
            "options.vsync": "off"
          }
        }"#,
    )
    .expect("write override preset");
    let record_osp = scratch.path().join("record-osp");
    let out_osp = run_cli(
        &scratch,
        &fake_home,
        &runtime,
        &[
            "run",
            "--system",
            "quake3",
            "--config",
            &override_preset.to_string_lossy(),
            "--",
            &osp_pk3.to_string_lossy(),
        ],
        Some(&record_osp),
    );
    assert_eq!(out_osp.status.code(), Some(0));
    let (_, _, osp_args) = parse_record(&record_osp);
    assert!(osp_args.windows(3).any(|w| w == ["+set", "fs_game", "osp"]));
    assert!(osp_args.windows(2).any(|w| w == ["cl_renderer", "opengl1"]));
    assert!(osp_args.windows(2).any(|w| w == ["r_swapInterval", "0"]));

    let base_omitted = base_dir.join("baseq3.game");
    fs::write(&base_omitted, r#"{"schema":"nitropod.game","version":1}"#)
        .expect("write omitted manifest");
    let record_omitted = scratch.path().join("record-omitted");
    let out_omitted = run_cli(
        &scratch,
        &fake_home,
        &runtime,
        &[
            "run",
            "--system",
            "quake3",
            "--config",
            &preset_path.to_string_lossy(),
            "--",
            &base_omitted.to_string_lossy(),
        ],
        Some(&record_omitted),
    );
    assert_eq!(out_omitted.status.code(), Some(0));
    let (_, _, omitted_args) = parse_record(&record_omitted);
    assert!(!omitted_args.iter().any(|arg| arg == "fs_game"));
    assert!(omitted_args
        .windows(3)
        .any(|w| w == ["+set", "fs_basepath", &q3_root.to_string_lossy()]));
}

#[test]
fn ioquake3_rejects_traversal_invalid_video_and_missing_exe() {
    let scratch = TempRoot::from_fixture("ioquake3-neg");
    let (fake_home, runtime) = setup_ioquake3_root(&scratch, None);
    let preset_path = scratch
        .path()
        .join(format!("presets/quake3/{PRESET_ID}.json"));
    let base_dir = scratch.path().join("roms/quake3/baseq3");
    fs::create_dir_all(&base_dir).expect("create dir");
    fs::write(base_dir.join("pak0.pk3"), b"pk3").expect("write pk3");

    for (label, body) in [
        (
            "traversal_ext",
            r#"{"schema":"nitropod.game","version":1,"content":"pak0.pk3","engines":{"ioquake3":{"extension":"../evil"}}}"#,
        ),
        (
            "unknown_field",
            r#"{"schema":"nitropod.game","version":1,"content":"pak0.pk3","engines":{"ioquake3":{"extension":"osp","extra":true}}}"#,
        ),
    ] {
        let manifest = base_dir.join(format!("{label}.game"));
        fs::write(&manifest, body).expect("write manifest");
        let record = scratch.path().join(format!("record-{label}"));
        let output = run_cli(
            &scratch,
            &fake_home,
            &runtime,
            &[
                "run",
                "--system",
                "quake3",
                "--config",
                &preset_path.to_string_lossy(),
                "--",
                &manifest.to_string_lossy(),
            ],
            Some(&record),
        );
        assert_config_error_exit_78(output, &record, label);
    }

    let missing_exe_scratch = TempRoot::from_fixture("ioquake3-missing-exe");
    let (m_home, m_runtime) = setup_ioquake3_root(&missing_exe_scratch, None);
    missing_exe_scratch.mutate("templates/quake3/quake3-ioquake3.json", |doc| {
        doc.insert("executable", Json::String("nonexistent@1.0".to_string()));
    });
    let m_out = run_cli(
        &missing_exe_scratch,
        &m_home,
        &m_runtime,
        &["presets", "--system", "quake3"],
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
    scratch.mutate("templates/quake3/quake3-ioquake3.json", |doc| {
        doc.insert("display", parse(DISPLAY_SECTION).expect("display json"));
    });
}

fn launch_args(scratch: &TempRoot, fake_home: &Path, runtime: &Path) -> Vec<String> {
    let preset = scratch
        .path()
        .join(format!("presets/quake3/{PRESET_ID}.json"));
    let dir = scratch.path().join("roms/quake3/baseq3");
    fs::create_dir_all(&dir).expect("create baseq3");
    let pk3 = dir.join("pak0.pk3");
    fs::write(&pk3, b"pk3").expect("write pk3");
    let record = scratch.path().join("record-display");
    let out = run_cli(
        scratch,
        fake_home,
        runtime,
        &[
            "run",
            "--system",
            "quake3",
            "--config",
            &preset.to_string_lossy(),
            "--",
            &pk3.to_string_lossy(),
        ],
        Some(&record),
    );
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    parse_record(&record).2
}

fn cvar<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.windows(3)
        .find(|window| window[0] == "+set" && window[1] == name)
        .map(|window| window[2].as_str())
}

const DISPLAY_CVARS: [&str; 5] = [
    "r_fullscreen",
    "r_mode",
    "r_customwidth",
    "r_customheight",
    "r_displayRefresh",
];

#[test]
fn ioquake3_passes_the_resolved_mode_as_cvars_and_never_an_output_index() {
    for (index, width, height, hz) in [(0, 1280, 720, 50), (1, 1920, 1080, 60)] {
        let scratch = TempRoot::from_fixture("ioquake3-display");
        let (fake_home, runtime) = setup_ioquake3_root(&scratch, None);
        enable_display(&scratch);
        let bin = display_tool::install(&scratch);
        display_tool::answer(
            &bin,
            "resolve.json",
            &display_tool::resolve_answer(index, width, height, hz),
        );
        let args = launch_args(&scratch, &fake_home, &runtime);
        assert_eq!(cvar(&args, "r_fullscreen"), Some("1"));
        assert_eq!(cvar(&args, "r_mode"), Some("-1"));
        assert_eq!(
            cvar(&args, "r_customwidth"),
            Some(width.to_string().as_str())
        );
        assert_eq!(
            cvar(&args, "r_customheight"),
            Some(height.to_string().as_str())
        );
        assert_eq!(
            cvar(&args, "r_displayRefresh"),
            Some(hz.to_string().as_str())
        );
        let sets = args.iter().filter(|arg| *arg == "+set").count();
        assert_eq!(args.len(), sets * 3, "only +set name value triples");
        assert!(
            !args.iter().any(|arg| arg.to_lowercase().contains("index")),
            "ioquake3 has no output index cvar: {args:?}"
        );
    }
}

#[test]
fn ioquake3_without_a_resolved_display_passes_no_display_cvars() {
    let scratch = TempRoot::from_fixture("ioquake3-no-display");
    let (fake_home, runtime) = setup_ioquake3_root(&scratch, None);
    let args = launch_args(&scratch, &fake_home, &runtime);
    for name in DISPLAY_CVARS {
        assert_eq!(cvar(&args, name), None, "{name}");
    }

    let unavailable = TempRoot::from_fixture("ioquake3-display-down");
    let (fake_home, runtime) = setup_ioquake3_root(&unavailable, None);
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
                "name": "Old", "origin": "device", "template": "quake3-ioquake3",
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
            "quake3",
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
    let scratch = TempRoot::from_fixture("ioquake3-repair-resolution");
    setup_ioquake3_root(&scratch, None);
    enable_display(&scratch);
    assert_eq!(
        repaired_selection(&scratch, r#"{"options.resolution": "800x600"}"#),
        selection_of(r#"{"display": "max:800x600"}"#)
    );
}

#[test]
fn repair_keeps_an_explicit_display_and_drops_a_malformed_resolution() {
    let scratch = TempRoot::from_fixture("ioquake3-repair-keep");
    setup_ioquake3_root(&scratch, None);
    enable_display(&scratch);
    assert_eq!(
        repaired_selection(
            &scratch,
            r#"{"options.resolution": "800x600", "display": "1280x720@60"}"#
        ),
        selection_of(r#"{"display": "1280x720@60"}"#)
    );
    for bad in ["fast", "0x600", "800x600@60", "0800x600", ""] {
        assert_eq!(
            repaired_selection(&scratch, &format!(r#"{{"options.resolution": "{bad}"}}"#)),
            selection_of("{}"),
            "{bad:?}"
        );
    }
}

#[test]
fn repair_only_drops_a_static_resolution_without_a_display_section() {
    let scratch = TempRoot::from_fixture("ioquake3-repair-no-display");
    setup_ioquake3_root(&scratch, None);
    assert_eq!(
        repaired_selection(&scratch, r#"{"options.resolution": "800x600"}"#),
        selection_of("{}")
    );
}

fn wrap_options(optional: Option<bool>, default_value: &str) -> Json {
    let mut options = parse(&format!(
        r#"{{
          "renderer": {{
            "type": {{"enum": ["opengl2", "opengl1"]}},
            "default": "opengl2",
            "metadata": {{
              "label": "Renderer",
              "category": "Video",
              "valueLabels": {{"opengl2": "OpenGL 2", "opengl1": "OpenGL 1"}}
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
    scratch.mutate("templates/quake3/quake3-ioquake3.json", |document| {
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

fn make_ioquake3_content(scratch: &TempRoot) -> (PathBuf, PathBuf) {
    let q3_root = scratch.path().join("roms/quake3");
    let base_dir = q3_root.join("baseq3");
    fs::create_dir_all(&base_dir).expect("create baseq3");
    fs::write(base_dir.join("pak0.pk3"), b"pk3").expect("write pk3");
    let manifest = base_dir.join("missionpack.game");
    fs::write(
        &manifest,
        r#"{"schema":"nitropod.game","version":1,"content":"pak0.pk3","engines":{"ioquake3":{"extension":"missionpack"}}}"#,
    )
    .expect("write manifest");
    (q3_root, manifest)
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
fn ioquake3_wrap_with_rejects_other_action_kinds() {
    let scratch = TempRoot::from_fixture("ioquake3-wrap-bad-action");
    setup_ioquake3_root(&scratch, Some(wrap_options(None, "on")));
    for action in [
        r#"{"action": "addArgs", "args": ["--x"]}"#,
        r#"{"action": "setKey", "target": "core", "key": "k", "value": "v"}"#,
    ] {
        let replacement = parse(action).expect("action json");
        scratch.mutate("templates/quake3/quake3-ioquake3.json", |document| {
            let options = support_json::field_mut(document, "options");
            let gamemode = support_json::field_mut(options, "gamemode");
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
fn ioquake3_strict_wrap_with_present_wraps_and_preserves_args_order() {
    let scratch = TempRoot::from_fixture("ioquake3-wrap-strict-present");
    let (fake_home, runtime) = setup_ioquake3_root(&scratch, Some(wrap_options(None, "on")));
    add_gamemode_rule(&scratch);
    enable_display(&scratch);
    let bin = display_tool::install(&scratch);
    display_tool::answer(
        &bin,
        "resolve.json",
        &display_tool::resolve_answer(0, 1280, 720, 50),
    );
    let wrapper_record = install_gamemode_tool(&scratch);
    let (q3_root, manifest) = make_ioquake3_content(&scratch);
    let preset_path = scratch
        .path()
        .join(format!("presets/quake3/{PRESET_ID}.json"));
    let record = scratch.path().join("record-strict-present");
    let out = run_cli(
        &scratch,
        &fake_home,
        &runtime,
        &[
            "run",
            "--system",
            "quake3",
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
    assert!(out.stderr.is_empty());
    let expected_args = vec![
        "+set".to_string(),
        "fs_basepath".to_string(),
        q3_root.to_string_lossy().into_owned(),
        "+set".to_string(),
        "com_homepath".to_string(),
        "ioquake3".to_string(),
        "+set".to_string(),
        "fs_game".to_string(),
        "missionpack".to_string(),
        "+set".to_string(),
        "cl_renderer".to_string(),
        "opengl2".to_string(),
        "+set".to_string(),
        "r_preferOpenGLES".to_string(),
        "1".to_string(),
        "+set".to_string(),
        "r_fullscreen".to_string(),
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
        "r_displayRefresh".to_string(),
        "50".to_string(),
        "+set".to_string(),
        "r_swapInterval".to_string(),
        "1".to_string(),
    ];
    let mut expected_wrapper = vec![scratch
        .path()
        .join("bin/ioquake3")
        .to_string_lossy()
        .into_owned()];
    expected_wrapper.extend(expected_args.clone());
    assert_eq!(wrapper_args(&wrapper_record), expected_wrapper);
    let (home, dir_ok, args) = parse_record(&record);
    assert_eq!(home, fake_home.join("saves/ports/quake3").to_string_lossy());
    assert_eq!(dir_ok, "yes");
    assert_eq!(args, expected_args);
}

#[test]
fn ioquake3_strict_wrap_with_without_rule_is_rejected_at_load() {
    let scratch = TempRoot::from_fixture("ioquake3-wrap-strict-no-rule");
    setup_ioquake3_root(&scratch, Some(wrap_options(None, "on")));
    let error = Root::load(scratch.path()).expect_err("strict wrapper without rule must fail");
    assert_eq!(error.code(), "invalid_document");
    assert_eq!(
        error.to_string(),
        "invalid \"nitropod.ioquake3.template\" document at templates/quake3/quake3-ioquake3.json: wrapWith tool \"gamemode@latest\" on option \"options.gamemode\" value \"on\" needs an unconditional matching requires-tool rule"
    );
}

#[test]
fn ioquake3_strict_wrap_with_missing_tool_reports_required_tool_error() {
    let scratch = TempRoot::from_fixture("ioquake3-wrap-strict-missing");
    let (fake_home, runtime) = setup_ioquake3_root(&scratch, Some(wrap_options(None, "on")));
    add_gamemode_rule(&scratch);
    remove_gamemode_tool(&scratch);
    let (_, manifest) = make_ioquake3_content(&scratch);
    let preset_path = scratch
        .path()
        .join(format!("presets/quake3/{PRESET_ID}.json"));
    let preset_text = preset_path.to_string_lossy().into_owned();

    let out = run_cli(
        &scratch,
        &fake_home,
        &runtime,
        &["validate", "--system", "quake3", "--config", &preset_text],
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
        &["options", "--system", "quake3", "--config", &preset_text],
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
            "quake3",
            "--config",
            &preset_text,
            "--",
            &manifest.to_string_lossy(),
        ],
        Some(&record),
    );
    assert_eq!(
        out.status.code(),
        Some(78),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(!record.exists());
    let error = parse(&String::from_utf8(out.stderr).expect("stderr utf8")).expect("error json");
    assert_eq!(
        error.get("code").and_then(Json::as_str),
        Some("config_error")
    );
    assert_eq!(
        error.get("message").and_then(Json::as_str),
        Some("preset is incompatible: options.gamemode: rule-violated (rule gamemode_required)")
    );

    let root = Root::load(scratch.path()).expect("load strict root");
    let preset = root.presets.get(PRESET_ID).expect("preset");
    let evaluation = evaluate(&root, "quake3", preset).expect("evaluate");
    let template = root.template("quake3-ioquake3").expect("template");
    let launch_dir = scratch.path().join("planned-launch");
    let error = handler_for(template)
        .compose(&root, template, &evaluation.config, &manifest, &launch_dir)
        .expect_err("strict wrapper without tool must fail");
    assert_eq!(error.code(), "config_error");
    assert_eq!(
        error.to_string(),
        "required tool \"gamemode@latest\" is unavailable: unknown tool ref \"gamemode@latest\" at <resolve>"
    );
}

#[test]
fn ioquake3_optional_wrap_with_present_wraps() {
    let scratch = TempRoot::from_fixture("ioquake3-wrap-optional-present");
    let (fake_home, runtime) = setup_ioquake3_root(&scratch, Some(wrap_options(Some(true), "on")));
    let wrapper_record = install_gamemode_tool(&scratch);
    let (q3_root, manifest) = make_ioquake3_content(&scratch);
    let preset_path = scratch
        .path()
        .join(format!("presets/quake3/{PRESET_ID}.json"));
    let record = scratch.path().join("record-optional-present");
    let out = run_cli(
        &scratch,
        &fake_home,
        &runtime,
        &[
            "run",
            "--system",
            "quake3",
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
    assert!(out.stderr.is_empty());
    let expected_wrapper_prefix = vec![
        scratch
            .path()
            .join("bin/ioquake3")
            .to_string_lossy()
            .into_owned(),
        "+set".to_string(),
        "fs_basepath".to_string(),
        q3_root.to_string_lossy().into_owned(),
        "+set".to_string(),
        "com_homepath".to_string(),
        "ioquake3".to_string(),
        "+set".to_string(),
        "fs_game".to_string(),
        "missionpack".to_string(),
    ];
    assert_eq!(wrapper_args(&wrapper_record)[..10], expected_wrapper_prefix);
    let (home, dir_ok, _) = parse_record(&record);
    assert_eq!(home, fake_home.join("saves/ports/quake3").to_string_lossy());
    assert_eq!(dir_ok, "yes");
}

#[test]
fn ioquake3_optional_wrap_with_tool_absent_is_compatible_and_runs_unwrapped() {
    let scratch = TempRoot::from_fixture("ioquake3-wrap-optional-absent");
    let (fake_home, runtime) = setup_ioquake3_root(&scratch, Some(wrap_options(Some(true), "on")));
    remove_gamemode_tool(&scratch);
    let (q3_root, manifest) = make_ioquake3_content(&scratch);
    let preset_path = scratch
        .path()
        .join(format!("presets/quake3/{PRESET_ID}.json"));
    let preset_text = preset_path.to_string_lossy().into_owned();

    let out = run_cli(
        &scratch,
        &fake_home,
        &runtime,
        &["validate", "--system", "quake3", "--config", &preset_text],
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
        &["options", "--system", "quake3", "--config", &preset_text],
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
            "quake3",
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
    let (home, dir_ok, args) = parse_record(&record);
    assert_eq!(home, fake_home.join("saves/ports/quake3").to_string_lossy());
    assert_eq!(dir_ok, "yes");
    assert!(args
        .windows(3)
        .any(|w| w == ["+set", "fs_basepath", &q3_root.to_string_lossy()]));
}

#[test]
fn ioquake3_optional_wrap_with_requires_tool_rule_is_rejected_at_load() {
    let scratch = TempRoot::from_fixture("ioquake3-wrap-optional-rule");
    setup_ioquake3_root(&scratch, Some(wrap_options(Some(true), "on")));
    add_gamemode_rule(&scratch);
    let error = Root::load(scratch.path()).expect_err("optional wrapper with rule must fail");
    assert_eq!(error.code(), "invalid_document");
    assert_eq!(
        error.to_string(),
        "invalid \"nitropod.ioquake3.template\" document at templates/quake3/quake3-ioquake3.json: optional wrapWith tool \"gamemode@latest\" on option \"options.gamemode\" value \"on\" must not have an unconditional matching requires-tool rule"
    );
}
