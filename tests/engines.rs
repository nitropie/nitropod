//! Integration tests for prboom and vice RetroArch core specializations.

mod support;
mod vice;

#[path = "support/json.rs"]
mod support_json;

use nitropod::json::{parse, Json};
use nitropod::schema;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use support::TempRoot;

const BIN: &str = env!("CARGO_BIN_EXE_nitropod");

fn fixture(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(relative)
}

fn configure_distribution(scratch: &TempRoot, base_config_text: &str) {
    let bin = scratch.path().join("bin");
    fs::create_dir_all(&bin).expect("create bin dir");
    let stub = bin.join("stub-retroarch");
    fs::copy(fixture("retroarch/stub-retroarch.sh"), &stub).expect("copy stub");
    fs::set_permissions(&stub, fs::Permissions::from_mode(0o755)).expect("chmod stub");
    let base_dir = scratch.path().join("base");
    fs::create_dir_all(&base_dir).expect("create base dir");
    let base_config = base_dir.join("retroarch.cfg");
    fs::write(&base_config, base_config_text).expect("write base config");
    scratch.mutate(
        "catalog/retroarch/distributions/retroarch-1.21.0.json",
        |document| {
            document.insert("exec", Json::String(stub.to_string_lossy().into_owned()));
            document.insert(
                "baseConfig",
                Json::String(base_config.to_string_lossy().into_owned()),
            );
        },
    );
}

fn configure_core(
    scratch: &TempRoot,
    name: &str,
    release: &str,
    library: &str,
    engine: Option<&str>,
    flavors: Option<Json>,
) {
    let mut core = parse(&format!(
        r#"{{
          "schema": "nitropod.retroarch.core",
          "version": 1,
          "name": "{name}",
          "release": "{release}",
          "metadata": {{"displayName": "{name}"}},
          "library": "{library}",
          "supportedExtensions": ["wad", "pak", "game"],
          "options": []
        }}"#
    ))
    .expect("core json");
    if let Some(engine) = engine {
        core.insert("engine", Json::String(engine.to_string()));
    }
    if let Some(flavors) = flavors {
        core.insert("flavors", flavors);
    }
    scratch.write_json(
        &format!("catalog/retroarch/cores/{name}-{release}.json"),
        &core,
    );
    scratch.mutate("catalog/retroarch/aliases.json", |aliases| {
        let mut table = Json::object();
        table.insert("latest", Json::String(release.to_string()));
        aliases
            .as_object_mut()
            .expect("aliases obj")
            .get_mut("cores")
            .expect("cores section")
            .insert(name, table);
    });
    scratch.mutate("templates/nes/retroarch.json", |template| {
        let cores = template
            .as_object_mut()
            .expect("template obj")
            .get_mut("cores")
            .expect("cores obj");
        cores.insert(
            "choices",
            Json::Array(vec![Json::String(format!("{name}@{release}"))]),
        );
        cores.insert("default", Json::String(format!("{name}@{release}")));
        cores.insert("perCore", Json::object());
        template.insert("rules", Json::Array(Vec::new()));
        template.insert("systemFiles", Json::Array(Vec::new()));
    });
    scratch.mutate(
        "presets/nes/0f1e2d3c-4b5a-5c6d-8e7f-000000000001.json",
        |preset| {
            let mut selection = Json::object();
            selection.insert("distribution", Json::String("retroarch@latest".to_string()));
            selection.insert("core", Json::String(format!("{name}@latest")));
            preset.insert("selection", selection);
        },
    );
}

fn configure_prboom_wad_slot(scratch: &TempRoot) -> PathBuf {
    let wad_path = scratch.path().join("catalog-data/prboom.wad");
    fs::create_dir_all(wad_path.parent().expect("parent")).expect("create catalog-data");
    fs::write(&wad_path, b"prboom-iwad").expect("write prboom.wad");
    scratch.mutate("catalog/system-files.json", |document| {
        let files = document
            .as_object_mut()
            .expect("doc obj")
            .get_mut("files")
            .expect("files")
            .as_array()
            .expect("files arr")
            .to_vec();
        let mut updated = files;
        updated.push(
            parse(&format!(
                r#"{{
                  "id": "prboom-wad",
                  "path": "{}",
                  "metadata": {{"name": "PrBoom WAD"}}
                }}"#,
                wad_path.to_string_lossy()
            ))
            .expect("system file entry"),
        );
        document.insert("files", Json::Array(updated));
    });
    scratch.mutate("templates/nes/retroarch.json", |template| {
        template.insert(
            "systemFiles",
            parse(
                r#"[{
                  "slot": "prboom_wad",
                  "linkName": "prboom.wad",
                  "required": true,
                  "choices": ["prboom-wad"],
                  "default": "prboom-wad"
                }]"#,
            )
            .expect("systemFiles json"),
        );
    });
    wad_path
}

fn run_cli(scratch: &TempRoot, content: &Path, record: &Path) -> Output {
    let runtime = scratch.path().join("runtime");
    fs::create_dir_all(&runtime).expect("create runtime");
    fs::set_permissions(&runtime, fs::Permissions::from_mode(0o700)).expect("chmod runtime");
    let config = scratch
        .path()
        .join("presets/nes/0f1e2d3c-4b5a-5c6d-8e7f-000000000001.json");
    Command::new(BIN)
        .args(["--root"])
        .arg(scratch.path())
        .args(["run", "--system", "nes", "--config"])
        .arg(&config)
        .arg("--")
        .arg(content)
        .env("XDG_RUNTIME_DIR", &runtime)
        .env("STUB_RECORD", record)
        .env("STUB_EXIT", "0")
        .output()
        .expect("run nitropod")
}

fn recorded_arguments(record: &Path) -> Vec<String> {
    fs::read_to_string(record)
        .expect("read record")
        .lines()
        .map(str::to_string)
        .collect()
}

fn launch_dir_from_arguments(arguments: &[String]) -> PathBuf {
    let index = arguments
        .iter()
        .position(|argument| argument == "--config")
        .expect("--config flag");
    Path::new(&arguments[index + 1])
        .parent()
        .expect("launch dir")
        .to_path_buf()
}

fn assert_config_error_exit_78(output: Output, record: &Path, label: &str) -> String {
    assert_eq!(
        output.status.code(),
        Some(78),
        "case {} stderr: {}",
        label,
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!record.exists(), "stub must not run for {}", label);
    let stderr = String::from_utf8(output.stderr).expect("utf8 stderr");
    let error = parse(&stderr).expect("error json");
    schema::validate_schema("nitropod.error", &error).expect("error schema");
    assert_eq!(
        error.get("code").and_then(Json::as_str),
        Some("config_error"),
        "case {}",
        label
    );
    error
        .get("message")
        .and_then(Json::as_str)
        .expect("error message")
        .to_string()
}

#[test]
fn prboom_game_manifest_stages_sorted_cfg_alongside_prboom_wad() {
    let scratch = TempRoot::from_fixture("engines-prboom-game");
    configure_distribution(&scratch, "video_vsync = \"true\"\n");
    configure_core(
        &scratch,
        "prboom",
        "1.0",
        "/opt/cores/prboom_libretro.so",
        Some("prboom"),
        None,
    );
    let wad_source = configure_prboom_wad_slot(&scratch);
    let game_dir = scratch.path().join("roms/doom/SIGIL.game");
    fs::create_dir_all(&game_dir).expect("create game dir");
    let iwad = game_dir.join("doom1.wad");
    fs::write(&iwad, b"iwad").expect("write iwad");
    fs::write(game_dir.join("SIGIL_COMPAT_v1_21.wad"), b"pwad1").expect("write pwad1");
    fs::write(game_dir.join("JPTR_FIX.WAD"), b"pwad2").expect("write pwad2");
    fs::write(game_dir.join("SIGIL.deh"), b"deh").expect("write deh");
    fs::create_dir_all(game_dir.join("music")).expect("create music dir");
    fs::write(game_dir.join("music/e1m1.ogg"), b"ogg").expect("write music");
    let manifest = game_dir.join("SIGIL.game");
    fs::write(
        &manifest,
        r#"{
          "schema": "nitropod.game",
          "version": 1,
          "content": "doom1.wad",
          "engines": {
            "prboom": {
              "config": {
                "wadfile_2": "JPTR_FIX.WAD",
                "default_compatibility_level": "3",
                "wadfile_1": "SIGIL_COMPAT_v1_21.wad",
                "screen_multiply": "2",
                "dehfile_1": "SIGIL.deh",
                "mus_e1m1": "music/e1m1.ogg",
                "mouse_sensitivity": "7",
                "mus_load_external": "../external",
                "mus_pause_opt": "2",
                "mus_opl_gain": "3",
                "chatmacro0": "hello",
                "demo_smoothturns": "1"
              }
            }
          }
        }"#,
    )
    .expect("write manifest");

    let record = scratch.path().join("record-prboom-game");
    let output = run_cli(&scratch, &manifest, &record);
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let arguments = recorded_arguments(&record);
    assert_eq!(
        arguments.last().map(String::as_str),
        Some(iwad.to_string_lossy().as_ref())
    );
    let launch_dir = launch_dir_from_arguments(&arguments);
    let cfg_bytes = fs::read(launch_dir.join("system/prboom.cfg")).expect("prboom.cfg");
    let expected = concat!(
        "chatmacro0\t\"hello\"\n",
        "default_compatibility_level\t\"3\"\n",
        "dehfile_1\t\"SIGIL.deh\"\n",
        "demo_smoothturns\t\"1\"\n",
        "mouse_sensitivity\t\"7\"\n",
        "mus_e1m1\t\"music/e1m1.ogg\"\n",
        "mus_load_external\t\"../external\"\n",
        "mus_opl_gain\t\"3\"\n",
        "mus_pause_opt\t\"2\"\n",
        "screen_multiply\t\"2\"\n",
        "wadfile_1\t\"SIGIL_COMPAT_v1_21.wad\"\n",
        "wadfile_2\t\"JPTR_FIX.WAD\"\n",
    );
    assert_eq!(cfg_bytes, expected.as_bytes());
    let link = launch_dir.join("system/prboom.wad");
    assert_eq!(
        fs::read_link(&link).expect("prboom.wad symlink"),
        wad_source
    );
    let retroarch_cfg = fs::read_to_string(launch_dir.join("retroarch.cfg")).expect("ra cfg");
    assert!(retroarch_cfg.contains(&format!(
        "system_directory = \"{}/system\"\n",
        launch_dir.to_string_lossy()
    )));
}

#[test]
fn prboom_plain_wad_still_stages_empty_cfg_and_sets_system_directory() {
    let scratch = TempRoot::from_fixture("engines-prboom-plain");
    configure_distribution(&scratch, "video_vsync = \"true\"\n");
    configure_core(
        &scratch,
        "prboom",
        "1.0",
        "/opt/cores/prboom_libretro.so",
        Some("prboom"),
        None,
    );
    let game_dir = scratch.path().join("roms/doom");
    fs::create_dir_all(&game_dir).expect("create game dir");
    let wad = game_dir.join("doom2.wad");
    fs::write(&wad, b"wad").expect("write wad");

    let record = scratch.path().join("record-prboom-plain");
    let output = run_cli(&scratch, &wad, &record);
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let arguments = recorded_arguments(&record);
    let launch_dir = launch_dir_from_arguments(&arguments);
    let cfg_bytes = fs::read(launch_dir.join("system/prboom.cfg")).expect("empty prboom.cfg");
    assert_eq!(cfg_bytes, b"");
    let retroarch_cfg = fs::read_to_string(launch_dir.join("retroarch.cfg")).expect("ra cfg");
    assert!(retroarch_cfg.contains(&format!(
        "system_directory = \"{}/system\"\n",
        launch_dir.to_string_lossy()
    )));
}

fn manifest_with_prboom_config(key: &str, value: &str) -> String {
    let escaped = value.replace('\\', "\\\\").replace('"', "\\\"");
    format!(
        r#"{{"schema":"nitropod.game","version":1,"content":"doom1.wad","engines":{{"prboom":{{"config":{{"{key}":"{escaped}"}}}}}}}}"#
    )
}

fn contains_prboom_cfg(path: &Path) -> bool {
    if !path.exists() {
        return false;
    }
    let mut pending = vec![path.to_path_buf()];
    while let Some(directory) = pending.pop() {
        for entry in fs::read_dir(&directory).expect("read directory") {
            let entry = entry.expect("read entry");
            let entry_path = entry.path();
            if entry_path.file_name().and_then(|name| name.to_str()) == Some("prboom.cfg") {
                return true;
            }
            if entry.file_type().expect("entry type").is_dir() {
                pending.push(entry_path);
            }
        }
    }
    false
}

#[test]
fn prboom_rejects_injection_traversal_and_malformed_config() {
    let scratch = TempRoot::from_fixture("engines-prboom-neg");
    configure_distribution(&scratch, "video_vsync = \"true\"\n");
    configure_core(
        &scratch,
        "prboom",
        "1.0",
        "/opt/cores/prboom_libretro.so",
        Some("prboom"),
        None,
    );
    let game_dir = scratch.path().join("roms/doom");
    fs::create_dir_all(&game_dir).expect("create game dir");
    fs::write(game_dir.join("doom1.wad"), b"wad").expect("write wad");

    let cases = [
        (
            "newline_value",
            r#"{"schema":"nitropod.game","version":1,"content":"doom1.wad","engines":{"prboom":{"config":{"wadfile_1":"a\nb.wad"}}}}"#,
        ),
        (
            "quote_value",
            r#"{"schema":"nitropod.game","version":1,"content":"doom1.wad","engines":{"prboom":{"config":{"title":"a\"b"}}}}"#,
        ),
        (
            "cr_value",
            r#"{"schema":"nitropod.game","version":1,"content":"doom1.wad","engines":{"prboom":{"config":{"title":"a\rb"}}}}"#,
        ),
        (
            "nul_value",
            r#"{"schema":"nitropod.game","version":1,"content":"doom1.wad","engines":{"prboom":{"config":{"title":"a\u0000b"}}}}"#,
        ),
        (
            "invalid_key_chars",
            r#"{"schema":"nitropod.game","version":1,"content":"doom1.wad","engines":{"prboom":{"config":{"bad-key":"1"}}}}"#,
        ),
        (
            "empty_key",
            r#"{"schema":"nitropod.game","version":1,"content":"doom1.wad","engines":{"prboom":{"config":{"":"1"}}}}"#,
        ),
        (
            "non_string_value",
            r#"{"schema":"nitropod.game","version":1,"content":"doom1.wad","engines":{"prboom":{"config":{"screen_multiply":2}}}}"#,
        ),
        (
            "unknown_field",
            r#"{"schema":"nitropod.game","version":1,"content":"doom1.wad","engines":{"prboom":{"config":{},"extra":true}}}"#,
        ),
        (
            "non_object_config",
            r#"{"schema":"nitropod.game","version":1,"content":"doom1.wad","engines":{"prboom":{"config":[]}}}"#,
        ),
    ];

    for (label, body) in cases {
        let manifest = game_dir.join(format!("{label}.game"));
        fs::write(&manifest, body).expect("write manifest");
        let record = scratch.path().join(format!("record-{label}"));
        let output = run_cli(&scratch, &manifest, &record);
        assert_config_error_exit_78(output, &record, label);
    }

    let path_keys = [
        "wadfile_1",
        "dehfile_1",
        "mus_e1m1",
        "snd_soundfont",
        "timidity_cfg",
        "screenshot_dir",
    ];
    let mut bad_values = vec![
        ("traversal", "../x"),
        ("absolute", "/etc/passwd"),
        ("backslash", r"sub\evil"),
    ];
    #[cfg(unix)]
    {
        let outside = scratch.path().join("outside-manifest");
        fs::create_dir_all(&outside).expect("create outside dir");
        fs::write(outside.join("escape.dat"), b"outside").expect("write outside");
        std::os::unix::fs::symlink(outside.join("escape.dat"), game_dir.join("escape_link"))
            .expect("symlink escape");
        bad_values.push(("symlink", "escape_link"));
    }
    let mut path_cases = Vec::new();
    for &key in &path_keys {
        for (kind, value) in &bad_values {
            path_cases.push((
                format!("{key}_{kind}"),
                key,
                manifest_with_prboom_config(key, value),
            ));
        }
    }
    for (label, key, body) in path_cases {
        let manifest = game_dir.join(format!("{label}.game"));
        fs::write(&manifest, body).expect("write manifest");
        let record = scratch.path().join(format!("record-{label}"));
        let output = run_cli(&scratch, &manifest, &record);
        let error = assert_config_error_exit_78(output, &record, &label);
        assert!(
            error.contains(key),
            "case {label}: error message must name the key: {error}"
        );
        assert!(
            !contains_prboom_cfg(&scratch.path().join("runtime")),
            "case {label}: prboom.cfg must not be staged on failure"
        );
    }

    for &key in &path_keys {
        let file_name = format!("local-{key}.dat");
        fs::write(game_dir.join(&file_name), b"local").expect("write local file");
        let label = format!("valid_{key}");
        let manifest = game_dir.join(format!("{label}.game"));
        fs::write(&manifest, manifest_with_prboom_config(key, &file_name)).expect("write manifest");
        let record = scratch.path().join(format!("record-{label}"));
        let output = run_cli(&scratch, &manifest, &record);
        assert_eq!(
            output.status.code(),
            Some(0),
            "case {label} stderr: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let launch_dir = launch_dir_from_arguments(&recorded_arguments(&record));
        let cfg = fs::read_to_string(launch_dir.join("system/prboom.cfg")).expect("prboom.cfg");
        assert_eq!(cfg, format!("{key}\t\"{file_name}\"\n"), "case {label}");
    }
}

fn assert_plain_retroarch_launch(
    scratch: &TempRoot,
    source: &Path,
    expected_content: &Path,
    record: &Path,
    label: &str,
    expected_library: &str,
) {
    let output = run_cli(scratch, source, record);
    assert_eq!(
        output.status.code(),
        Some(0),
        "case {} stderr: {}",
        label,
        String::from_utf8_lossy(&output.stderr)
    );
    let arguments = recorded_arguments(record);
    let launch_dir = launch_dir_from_arguments(&arguments);
    let expected_arguments = vec![
        "-L".to_string(),
        expected_library.to_string(),
        "--config".to_string(),
        launch_dir
            .join("retroarch.cfg")
            .to_string_lossy()
            .into_owned(),
        expected_content.to_string_lossy().into_owned(),
    ];
    assert_eq!(arguments, expected_arguments, "case {}", label);
    let retroarch_cfg =
        fs::read_to_string(launch_dir.join("retroarch.cfg")).expect("retroarch.cfg");
    let libretro_lines = retroarch_cfg
        .lines()
        .filter(|line| line.starts_with("libretro_directory = "))
        .collect::<Vec<_>>();
    assert_eq!(
        libretro_lines,
        vec!["libretro_directory = \"/opt/old/cores\""],
        "case {}",
        label
    );
}

#[test]
fn unused_vitaquake2_block_launches_without_specialization() {
    let scratch = TempRoot::from_fixture("engines-unused-vitaquake2");
    configure_distribution(
        &scratch,
        "video_vsync = \"true\"\nlibretro_directory = \"/opt/old/cores\"\n",
    );
    configure_core(
        &scratch,
        "vitaquake2",
        "1.0",
        "/opt/cores/base/vitaquake2_libretro.so",
        None,
        None,
    );
    let dir = scratch.path().join("roms/quake2/baseq2");
    fs::create_dir_all(&dir).expect("create dir");
    let pak = dir.join("pak0.pak");
    fs::write(&pak, b"pak").expect("write pak");
    let manifest = dir.join("unused.game");
    fs::write(
        &manifest,
        r#"{"schema":"nitropod.game","version":1,"content":"pak0.pak","engines":{"vitaquake2":{"extension":"xatrix"}}}"#,
    )
    .expect("write manifest");

    assert_plain_retroarch_launch(
        &scratch,
        &pak,
        &pak,
        &scratch.path().join("record-vitaquake2-plain"),
        "plain",
        "/opt/cores/base/vitaquake2_libretro.so",
    );
    assert_plain_retroarch_launch(
        &scratch,
        &manifest,
        &pak,
        &scratch.path().join("record-vitaquake2-unused"),
        "unused-engine-block",
        "/opt/cores/base/vitaquake2_libretro.so",
    );
}

#[test]
fn legacy_vitaquake2_engine_and_flavors_launch_without_specialization() {
    let scratch = TempRoot::from_fixture("engines-legacy-vitaquake2");
    configure_distribution(
        &scratch,
        "video_vsync = \"true\"\nlibretro_directory = \"/opt/old/cores\"\n",
    );
    configure_core(
        &scratch,
        "vitaquake2",
        "1.0",
        "/opt/cores/base/vitaquake2_libretro.so",
        Some("vitaquake2"),
        Some(
            parse(
                r#"{
                  "baseq2": {"library": "/opt/cores/base/vitaquake2_libretro.so"},
                  "xatrix": {"library": "/opt/cores/xatrix/vitaquake2-xatrix_libretro.so", "libretroDirectory": "/opt/custom/xatrix"},
                  "rogue": {"library": "/opt/cores/rogue/vitaquake2-rogue_libretro.so"}
                }"#,
            )
            .expect("legacy flavors json"),
        ),
    );
    let dir = scratch.path().join("roms/quake2/baseq2");
    fs::create_dir_all(&dir).expect("create dir");
    let pak = dir.join("pak0.pak");
    fs::write(&pak, b"pak").expect("write pak");
    let manifest = dir.join("legacy.game");
    fs::write(
        &manifest,
        r#"{"schema":"nitropod.game","version":1,"content":"pak0.pak","engines":{"vitaquake2":{"extension":"xatrix"}}}"#,
    )
    .expect("write manifest");

    assert_plain_retroarch_launch(
        &scratch,
        &pak,
        &pak,
        &scratch.path().join("record-vitaquake2-legacy-plain"),
        "legacy-plain",
        "/opt/cores/base/vitaquake2_libretro.so",
    );
    assert_plain_retroarch_launch(
        &scratch,
        &manifest,
        &pak,
        &scratch.path().join("record-vitaquake2-legacy"),
        "legacy-engine-flavors",
        "/opt/cores/base/vitaquake2_libretro.so",
    );
}

#[test]
fn plain_core_without_engine_is_unaffected() {
    let scratch = TempRoot::from_fixture("engines-plain-core");
    configure_distribution(&scratch, "video_vsync = \"true\"\n");
    configure_core(
        &scratch,
        "tyrquake",
        "1.0",
        "/opt/cores/tyrquake_libretro.so",
        None,
        None,
    );
    let dir = scratch.path().join("roms/quake/id1");
    fs::create_dir_all(&dir).expect("create dir");
    let pak = dir.join("pak0.pak");
    fs::write(&pak, b"pak").expect("write pak");

    let record = scratch.path().join("record-tyrquake");
    let output = run_cli(&scratch, &pak, &record);
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let arguments = recorded_arguments(&record);
    assert_eq!(arguments[0], "-L");
    assert_eq!(arguments[1], "/opt/cores/tyrquake_libretro.so");
    let launch_dir = launch_dir_from_arguments(&arguments);
    assert!(!launch_dir.join("system/prboom.cfg").exists());
    let cfg = fs::read_to_string(launch_dir.join("retroarch.cfg")).expect("ra cfg");
    assert!(!cfg.contains("system_directory = "));
    assert!(!cfg.contains("libretro_directory = "));
}
