//! Integration tests for the standalone yquake2 template, protocol, validation, and handler.

#[path = "../../support/mod.rs"]
mod support;

#[path = "../../support/json.rs"]
mod support_json;

use nitropod::json::{parse, Json};
use nitropod::schema;
use nitropod::{Yquake2Template, YQUAKE2_TEMPLATE_SCHEMA_ID};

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

    for (name, exec) in [
        ("yquake2", &exe_base),
        ("yquake2-the-reckoning", &exe_xatrix),
        ("yquake2-ground-zero", &exe_rogue),
    ] {
        let doc = parse(&format!(
            r#"{{
              "schema": "nitropod.generic.executable",
              "version": 1,
              "name": "{name}",
              "release": "1.0",
              "metadata": {{"displayName": "{name}"}},
              "exec": "{}"
            }}"#,
            exec.to_string_lossy()
        ))
        .expect("exe doc");
        scratch.write_json(
            &format!("catalog/generic/executables/{name}-1.0.json"),
            &doc,
        );
    }

    let aliases = parse(
        r#"{
          "schema": "nitropod.aliases",
          "version": 1,
          "executables": {
            "yquake2": {"latest": "1.0"},
            "yquake2-the-reckoning": {"latest": "1.0"},
            "yquake2-ground-zero": {"latest": "1.0"}
          }
        }"#,
    )
    .expect("aliases json");
    scratch.write_json("catalog/generic/aliases.json", &aliases);

    let options = options_override.unwrap_or_else(|| {
        parse(
            r#"{
              "resolution": {
                "type": {"enum": ["1280x720", "640x480"]},
                "default": "1280x720",
                "metadata": {"label": "Resolution", "category": "Video"}
              },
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
    assert_eq!(rows.len(), 3);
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
            "r_mode",
            "-1",
            "+set",
            "r_customwidth",
            "1280",
            "+set",
            "r_customheight",
            "720",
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
            "options.resolution": "640x480",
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
    assert!(args.windows(2).any(|w| w == ["r_customwidth", "640"]));
    assert!(args.windows(2).any(|w| w == ["r_customheight", "480"]));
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

    let bad_res_scratch = TempRoot::from_fixture("yquake2-bad-res");
    let (bad_home, bad_runtime) = setup_yquake2_root(
        &bad_res_scratch,
        Some(
            parse(
                r#"{
                  "resolution": {
                    "type": {"enum": ["0x720"]},
                    "default": "0x720",
                    "metadata": {"label": "Resolution", "category": "Video"}
                  }
                }"#,
            )
            .expect("bad res opts"),
        ),
    );
    let bad_dir = bad_res_scratch.path().join("roms/quake2/baseq2");
    fs::create_dir_all(&bad_dir).expect("create dir");
    let bad_pak = bad_dir.join("pak0.pak");
    fs::write(&bad_pak, b"pak").expect("write pak");
    let bad_record = bad_res_scratch.path().join("record-bad-res");
    let bad_preset = bad_res_scratch
        .path()
        .join(format!("presets/quake2/{PRESET_ID}.json"));
    let bad_out = run_cli(
        &bad_res_scratch,
        &bad_home,
        &bad_runtime,
        &[
            "run",
            "--system",
            "quake2",
            "--config",
            &bad_preset.to_string_lossy(),
            "--",
            &bad_pak.to_string_lossy(),
        ],
        Some(&bad_record),
    );
    assert_config_error_exit_78(bad_out, &bad_record, "invalid_resolution");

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
