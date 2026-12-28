//! Integration tests for prboom, vice and vitaquake2 RetroArch core specializations.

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
                "screen_multiply": "2"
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
        "default_compatibility_level\t\"3\"\n",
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
            "wadfile_traversal",
            r#"{"schema":"nitropod.game","version":1,"content":"doom1.wad","engines":{"prboom":{"config":{"wadfile_1":"../evil.wad"}}}}"#,
        ),
        (
            "wadfile_absolute",
            r#"{"schema":"nitropod.game","version":1,"content":"doom1.wad","engines":{"prboom":{"config":{"wadfile_1":"/etc/passwd"}}}}"#,
        ),
        (
            "wadfile_backslash",
            r#"{"schema":"nitropod.game","version":1,"content":"doom1.wad","engines":{"prboom":{"config":{"wadfile_1":"sub\\evil.wad"}}}}"#,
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
}

fn vitaquake2_flavors() -> Json {
    parse(
        r#"{
          "baseq2": {"library": "/opt/cores/base/vitaquake2_libretro.so"},
          "xatrix": {"library": "/opt/cores/xatrix/vitaquake2-xatrix_libretro.so", "libretroDirectory": "/opt/custom/xatrix"},
          "rogue": {"library": "/opt/cores/rogue/vitaquake2-rogue_libretro.so"}
        }"#,
    )
    .expect("flavors json")
}

#[test]
fn vitaquake2_selects_explicit_and_fallback_flavors_and_replaces_libretro_directory() {
    let scratch = TempRoot::from_fixture("engines-vq2-pos");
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
        Some(vitaquake2_flavors()),
    );

    let base_dir = scratch.path().join("roms/quake2/baseq2");
    fs::create_dir_all(&base_dir).expect("create baseq2 dir");
    fs::write(base_dir.join("pak0.pak"), b"pak").expect("write base pak");
    let explicit_override = base_dir.join("xatrix.game");
    fs::write(
        &explicit_override,
        r#"{"schema":"nitropod.game","version":1,"content":"pak0.pak","engines":{"vitaquake2":{"extension":"xatrix"}}}"#,
    )
    .expect("write xatrix manifest");
    let record_xatrix = scratch.path().join("record-vq2-xatrix");
    let out_xatrix = run_cli(&scratch, &explicit_override, &record_xatrix);
    assert_eq!(
        out_xatrix.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out_xatrix.stderr)
    );
    let args_xatrix = recorded_arguments(&record_xatrix);
    assert_eq!(args_xatrix[0], "-L");
    assert_eq!(
        args_xatrix[1],
        "/opt/cores/xatrix/vitaquake2-xatrix_libretro.so"
    );
    let cfg_xatrix =
        fs::read_to_string(launch_dir_from_arguments(&args_xatrix).join("retroarch.cfg"))
            .expect("xatrix cfg");
    assert_eq!(
        cfg_xatrix
            .lines()
            .filter(|line| line.starts_with("libretro_directory = "))
            .collect::<Vec<_>>(),
        vec!["libretro_directory = \"/opt/custom/xatrix\""]
    );

    let rogue_dir = scratch.path().join("roms/quake2/rogue");
    fs::create_dir_all(&rogue_dir).expect("create rogue dir");
    let rogue_pak = rogue_dir.join("pak0.pak");
    fs::write(&rogue_pak, b"pak").expect("write rogue pak");
    let record_plain = scratch.path().join("record-vq2-plain");
    let out_plain = run_cli(&scratch, &rogue_pak, &record_plain);
    assert_eq!(
        out_plain.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out_plain.stderr)
    );
    let args_plain = recorded_arguments(&record_plain);
    assert_eq!(
        args_plain[1],
        "/opt/cores/rogue/vitaquake2-rogue_libretro.so"
    );
    let cfg_plain =
        fs::read_to_string(launch_dir_from_arguments(&args_plain).join("retroarch.cfg"))
            .expect("plain cfg");
    assert_eq!(
        cfg_plain
            .lines()
            .filter(|line| line.starts_with("libretro_directory = "))
            .collect::<Vec<_>>(),
        vec!["libretro_directory = \"/opt/cores/rogue\""]
    );

    let rogue_omitted = rogue_dir.join("rogue.game");
    fs::write(&rogue_omitted, r#"{"schema":"nitropod.game","version":1}"#)
        .expect("write rogue omitted");
    let record_omitted = scratch.path().join("record-vq2-omitted");
    let out_omitted = run_cli(&scratch, &rogue_omitted, &record_omitted);
    assert_eq!(
        out_omitted.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out_omitted.stderr)
    );
    let args_omitted = recorded_arguments(&record_omitted);
    assert_eq!(
        args_omitted[1],
        "/opt/cores/rogue/vitaquake2-rogue_libretro.so"
    );
    assert_eq!(
        args_omitted.last().map(String::as_str),
        Some(rogue_dir.to_string_lossy().as_ref())
    );
}

#[test]
fn vitaquake2_rejects_unknown_extension_missing_flavors_and_bad_config() {
    let scratch = TempRoot::from_fixture("engines-vq2-neg");
    configure_distribution(&scratch, "video_vsync = \"true\"\n");
    configure_core(
        &scratch,
        "vitaquake2",
        "1.0",
        "/opt/cores/base/vitaquake2_libretro.so",
        Some("vitaquake2"),
        Some(vitaquake2_flavors()),
    );
    let dir = scratch.path().join("roms/quake2/unknown_mod");
    fs::create_dir_all(&dir).expect("create dir");
    let pak = dir.join("pak0.pak");
    fs::write(&pak, b"pak").expect("write pak");

    let cases = [
        (
            "unknown_extension",
            r#"{"schema":"nitropod.game","version":1,"content":"pak0.pak","engines":{"vitaquake2":{"extension":"ctf"}}}"#,
            Some("baseq2, rogue, xatrix"),
        ),
        (
            "empty_extension",
            r#"{"schema":"nitropod.game","version":1,"content":"pak0.pak","engines":{"vitaquake2":{"extension":""}}}"#,
            None,
        ),
        (
            "non_string_extension",
            r#"{"schema":"nitropod.game","version":1,"content":"pak0.pak","engines":{"vitaquake2":{"extension":12}}}"#,
            None,
        ),
        (
            "unknown_field",
            r#"{"schema":"nitropod.game","version":1,"content":"pak0.pak","engines":{"vitaquake2":{"extension":"baseq2","extra":true}}}"#,
            None,
        ),
    ];
    for (label, body, expected_known) in cases {
        let manifest = dir.join(format!("{label}.game"));
        fs::write(&manifest, body).expect("write manifest");
        let record = scratch.path().join(format!("record-{label}"));
        let output = run_cli(&scratch, &manifest, &record);
        let message = assert_config_error_exit_78(output, &record, label);
        if let Some(known) = expected_known {
            assert!(
                message.contains(known),
                "case {} message {:?} missing known flavors {:?}",
                label,
                message,
                known
            );
        }
    }

    let record_dir = scratch.path().join("record-unknown-dir");
    let out_dir = run_cli(&scratch, &pak, &record_dir);
    let dir_msg = assert_config_error_exit_78(out_dir, &record_dir, "unknown_dir_fallback");
    assert!(
        dir_msg.contains("baseq2, rogue, xatrix"),
        "message {:?} missing known flavors",
        dir_msg
    );

    configure_core(
        &scratch,
        "vitaquake2",
        "1.0",
        "/opt/cores/base/vitaquake2_libretro.so",
        Some("vitaquake2"),
        None,
    );
    let manifest_no_flavors = dir.join("missing_flavors.game");
    fs::write(
        &manifest_no_flavors,
        r#"{"schema":"nitropod.game","version":1,"content":"pak0.pak","engines":{"vitaquake2":{"extension":"baseq2"}}}"#,
    )
    .expect("write missing flavors manifest");
    let record_no_flavors = scratch.path().join("record-missing-flavors");
    let out_no_flavors = run_cli(&scratch, &manifest_no_flavors, &record_no_flavors);
    assert_config_error_exit_78(out_no_flavors, &record_no_flavors, "missing_flavors");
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
