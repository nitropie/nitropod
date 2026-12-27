//! RetroArch composer and real-binary stub golden tests.
//!
//! The historical DOSBox Pure headless proof observed real `probe.pure.zip`
//! overlays for the `#A` and `#D` content argv forms; the `C:` form passes the
//! unsuffixed content path unchanged and had no separate overlay observation
//! in that proof.

mod support;

#[path = "support/json.rs"]
mod support_json;

use nitropod::json::{parse, Json};
use nitropod::launch::OWNER_RECORD_FILE;
use nitropod::schema;
use nitropod::{evaluate, handler_for, HandlerError, LaunchPlan, Root, StdinPolicy};

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use support::TempRoot;

const BIN: &str = env!("CARGO_BIN_EXE_nitropod");
const ACTION_PRESET_ID: &str = "0f1e2d3c-4b5a-5c6d-8e7f-000000000020";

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

fn configure_distribution(scratch: &TempRoot) -> (PathBuf, PathBuf) {
    let bin = scratch.path().join("bin");
    fs::create_dir_all(&bin).expect("create bin dir");
    let stub = bin.join("stub-retroarch");
    fs::copy(fixture("retroarch/stub-retroarch.sh"), &stub).expect("copy stub");
    fs::set_permissions(&stub, fs::Permissions::from_mode(0o755)).expect("chmod stub");
    let base_dir = scratch.path().join("base");
    fs::create_dir_all(&base_dir).expect("create base dir");
    let base_config = base_dir.join("retroarch.cfg");
    fs::copy(fixture("retroarch/base-retroarch.cfg"), &base_config).expect("copy base config");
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
    (stub, base_config)
}

#[test]
fn compose_retroarch_plan_carries_template_launch_stdin_policy() {
    let scratch = TempRoot::from_fixture("retroarch-launch-stdin-policy");
    configure_distribution(&scratch);
    let (_, content) = make_content(&scratch, "game.nes");
    let launch_dir = scratch.path().join("planned-launch");
    let preset_id = "0f1e2d3c-4b5a-5c6d-8e7f-000000000001";

    let root = Root::load(scratch.path()).expect("load root");
    let preset = root.presets.get(preset_id).expect("nes preset");
    let evaluation = evaluate(&root, "nes", preset).expect("evaluate default template");
    let template = root.template("nes-retroarch").expect("nes template");
    let inherit = handler_for(template)
        .compose(&root, template, &evaluation.config, &content, &launch_dir)
        .expect("compose inherit plan");
    assert_eq!(inherit.stdin, StdinPolicy::Inherit);

    scratch.mutate("templates/nes/retroarch.json", |document| {
        document.insert(
            "launch",
            parse(r#"{"stdin":"null"}"#).expect("launch policy"),
        );
    });
    let null_root = Root::load(scratch.path()).expect("load null-policy root");
    let preset = null_root.presets.get(preset_id).expect("nes preset");
    let evaluation = evaluate(&null_root, "nes", preset).expect("evaluate null template");
    let template = null_root.template("nes-retroarch").expect("nes template");
    let null_plan = handler_for(template)
        .compose(
            &null_root,
            template,
            &evaluation.config,
            &content,
            &launch_dir,
        )
        .expect("compose null plan");
    assert_eq!(null_plan.stdin, StdinPolicy::Null);
}

fn add_core_alias(scratch: &TempRoot, name: &str, release: &str) {
    scratch.mutate("catalog/retroarch/aliases.json", |document| {
        let cores = json_object_mut(document, "cores")
            .as_object_mut()
            .expect("cores aliases");
        let mut table = Json::object();
        table.insert("latest", Json::String(release.to_string()));
        cores.insert(name.to_string(), table);
    });
}

fn base_preset(uuid: &str, name: &str, template: &str, selection: Json) -> Json {
    let mut document = Json::object();
    document.insert("schema", Json::String("nitropod.preset".to_string()));
    document.insert("version", Json::Number(1));
    document.insert("uuid", Json::String(uuid.to_string()));
    document.insert("name", Json::String(name.to_string()));
    document.insert("origin", Json::String("device".to_string()));
    document.insert("template", Json::String(template.to_string()));
    document.insert("selection", selection);
    document
}

fn write_root_preset(
    scratch: &TempRoot,
    system: &str,
    uuid: &str,
    name: &str,
    template: &str,
    selection: Json,
) {
    let document = base_preset(uuid, name, template, selection);
    scratch.write_json(&format!("presets/{}/{}.json", system, uuid), &document);
}

fn write_system(scratch: &TempRoot, system: &str, templates: &[&str], presets: &[&str]) {
    let mut document = Json::object();
    document.insert("schema", Json::String("nitropod.system".to_string()));
    document.insert("version", Json::Number(1));
    document.insert("system", Json::String(system.to_string()));
    document.insert(
        "templates",
        Json::Array(
            templates
                .iter()
                .map(|value| Json::String((*value).to_string()))
                .collect(),
        ),
    );
    document.insert(
        "presets",
        Json::Array(
            presets
                .iter()
                .map(|value| Json::String((*value).to_string()))
                .collect(),
        ),
    );
    document.insert("systemDefault", Json::String(presets[0].to_string()));
    scratch.write_json(&format!("systems/{}.json", system), &document);
}

fn setup_n64_retroarch(scratch: &TempRoot) {
    scratch.mutate(
        "catalog/retroarch/distributions/retroarch-1.21.0.json",
        |document| {
            let config = json_array_mut(json_object_mut(document, "config"));
            config.push(
                parse(
                    r#"{
                      "key": "video_driver",
                      "origin": "manual",
                      "type": {"enum": ["gl", "vulkan"]},
                      "default": "gl",
                      "metadata": {"label": "Video driver"}
                    }"#,
                )
                .expect("video_driver definition"),
            );
            config.push(
                parse(
                    r#"{
                      "key": "video_hard_sync",
                      "origin": "manual",
                      "type": {"enum": ["true", "false"]},
                      "default": "true",
                      "metadata": {"label": "Hard sync"}
                    }"#,
                )
                .expect("video_hard_sync definition"),
            );
        },
    );
    let mut mupen = scratch.read_json("catalog/retroarch/cores/nestopia-1.40.json");
    mupen.insert("name", Json::String("mupen64plus-next".to_string()));
    mupen.insert("release", Json::String("2.0.0".to_string()));
    mupen.insert(
        "library",
        Json::String("/opt/nitropie/cores/mupen64plus_next_libretro.so".to_string()),
    );
    json_object_mut(&mut mupen, "metadata").insert(
        "displayName",
        Json::String("Nintendo - N64 (Mupen64Plus-Next)".to_string()),
    );
    mupen.insert(
        "options",
        parse(
            r#"[{
              "key": "mupen64plus_fbemu",
              "origin": "manual",
              "type": {"enum": ["False", "True"]},
              "default": "False",
              "metadata": {"label": "Framebuffer emulation"}
            }, {
              "key": "mupen64plus_rsp",
              "origin": "manual",
              "type": {"enum": ["cxd4", "hle"]},
              "default": "cxd4",
              "metadata": {"label": "RSP plugin"}
            }]"#,
        )
        .expect("mupen options"),
    );
    scratch.write_json(
        "catalog/retroarch/cores/mupen64plus-next-2.0.0.json",
        &mupen,
    );
    let mut parallel = scratch.read_json("catalog/retroarch/cores/nestopia-1.40.json");
    parallel.insert("name", Json::String("parallel-n64".to_string()));
    parallel.insert("release", Json::String("1.0.0".to_string()));
    parallel.insert(
        "library",
        Json::String("/opt/nitropie/cores/parallel_n64_libretro.so".to_string()),
    );
    json_object_mut(&mut parallel, "metadata").insert(
        "displayName",
        Json::String("Nintendo - N64 (ParaLLEl N64)".to_string()),
    );
    parallel.insert("options", Json::Array(Vec::new()));
    scratch.write_json("catalog/retroarch/cores/parallel-n64-1.0.0.json", &parallel);
    add_core_alias(scratch, "mupen64plus-next", "2.0.0");
    add_core_alias(scratch, "parallel-n64", "1.0.0");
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
            "fixed": {"video_vsync": "false"}
          },
          "cores": {
            "choices": ["mupen64plus-next@latest", "parallel-n64@latest"],
            "default": "mupen64plus-next@latest",
            "perCore": {
              "mupen64plus-next": {
                "exposed": ["mupen64plus_fbemu"],
                "fixed": {"mupen64plus_rsp": "cxd4"}
              },
              "parallel-n64": {"exposed": [], "fixed": {}}
            }
          },
          "systemFiles": [],
          "rules": [
            {
              "id": "n64_threaded_hard_sync",
              "if": {"path": "config.video_threaded", "equals": "true"},
              "when": [
                {"path": "config.video_driver", "equals": "gl"},
                {"path": "core", "equals": "mupen64plus-next@latest"}
              ],
              "implies": {"path": "config.video_hard_sync", "equals": "false"}
            }
          ]
        }"#,
    )
    .expect("n64 template");
    scratch.write_json("templates/n64/retroarch.json", &template);
    scratch.mutate("systems/n64.json", |document| {
        json_array_mut(json_object_mut(document, "templates"))
            .push(Json::String("n64-retroarch".to_string()));
    });
}

fn setup_pc(scratch: &TempRoot) {
    let template = parse(
        r#"{
          "schema": "nitropod.retroarch.template",
          "version": 1,
          "id": "pc-retroarch",
          "system": "pc",
          "distribution": {
            "choices": ["retroarch@latest"],
            "default": "retroarch@latest"
          },
          "config": {
            "exposed": ["video_threaded"],
            "fixed": {
              "savefile_directory": "~/saves/pc",
              "savestate_directory": "~/saves/pc"
            }
          },
          "cores": {
            "choices": ["dosbox-pure@latest"],
            "default": "dosbox-pure@latest",
            "perCore": {
              "dosbox-pure": {
                "exposed": ["nitropod_mount_drive"],
                "fixed": {}
              }
            }
          },
          "systemFiles": [
            {
              "slot": "bios",
              "linkName": "bios.nes",
              "required": true,
              "choices": ["fds-bios"],
              "default": "fds-bios"
            }
          ],
          "rules": []
        }"#,
    )
    .expect("pc template");
    scratch.write_json("templates/pc/retroarch.json", &template);
    let preset_id = "0f1e2d3c-4b5a-5c6d-8e7f-000000000010";
    let mut selection = Json::object();
    selection.insert(
        "coreOptions.dosbox-pure.nitropod_mount_drive",
        Json::String("C:".to_string()),
    );
    write_root_preset(
        scratch,
        "pc",
        preset_id,
        "dosbox-pure",
        "pc-retroarch",
        selection,
    );
    write_system(scratch, "pc", &["pc-retroarch"], &[preset_id]);
}

fn setup_fbneo(scratch: &TempRoot) {
    let core = parse(
        r#"{
          "schema": "nitropod.retroarch.core",
          "version": 1,
          "name": "fbneo",
          "release": "1.0.0",
          "metadata": {"displayName": "FinalBurn Neo"},
          "library": "/opt/nitropie/cores/fbneo_libretro.so",
          "options": [
            {
              "key": "subsystem",
              "origin": "manual",
              "type": {"enum": ["none", "neocd"]},
              "default": "none",
              "metadata": {"label": "Subsystem"},
              "apply": {
                "neocd": [
                  {"action": "addArgs", "args": ["--subsystem", "neocd"]}
                ]
              }
            }
          ]
        }"#,
    )
    .expect("fbneo core");
    scratch.write_json("catalog/retroarch/cores/fbneo-1.0.0.json", &core);
    add_core_alias(scratch, "fbneo", "1.0.0");
    let template = parse(
        r#"{
          "schema": "nitropod.retroarch.template",
          "version": 1,
          "id": "neogeo-retroarch",
          "system": "neogeo",
          "distribution": {
            "choices": ["retroarch@latest"],
            "default": "retroarch@latest"
          },
          "config": {
            "exposed": ["video_threaded"],
            "fixed": {}
          },
          "cores": {
            "choices": ["fbneo@latest"],
            "default": "fbneo@latest",
            "perCore": {
              "fbneo": {"exposed": ["subsystem"], "fixed": {}}
            }
          },
          "systemFiles": [],
          "rules": []
        }"#,
    )
    .expect("fbneo template");
    scratch.write_json("templates/neogeo/retroarch.json", &template);
    let preset_id = "0f1e2d3c-4b5a-5c6d-8e7f-000000000011";
    let mut selection = Json::object();
    selection.insert(
        "coreOptions.fbneo.subsystem",
        Json::String("none".to_string()),
    );
    write_root_preset(
        scratch,
        "neogeo",
        preset_id,
        "fbneo",
        "neogeo-retroarch",
        selection,
    );
    write_system(scratch, "neogeo", &["neogeo-retroarch"], &[preset_id]);
}

fn setup_action_root(scratch: &TempRoot) {
    scratch.mutate(
        "catalog/retroarch/distributions/retroarch-1.21.0.json",
        |document| {
            let config = json_array_mut(json_object_mut(document, "config"));
            config.push(
                parse(
                    r#"{
                      "key": "rkmode",
                      "origin": "manual",
                      "type": {"enum": ["off", "on"]},
                      "default": "off",
                      "metadata": {"label": "RetroArch action mode"},
                      "apply": {
                        "on": [
                          {
                            "action": "setKey",
                            "target": "retroarch",
                            "key": "video_vsync",
                            "value": "false"
                          }
                        ]
                      }
                    }"#,
                )
                .expect("rkmode definition"),
            );
        },
    );
    let core = parse(
        r##"{
          "schema": "nitropod.retroarch.core",
          "version": 1,
          "name": "actioncore",
          "release": "1.0.0",
          "metadata": {"displayName": "Action Core"},
          "library": "/opt/nitropie/cores/actioncore_libretro.so",
          "options": [
            {
              "key": "suffix",
              "origin": "manual",
              "type": {"enum": ["off", "on"]},
              "default": "off",
              "metadata": {"label": "Content suffix"},
              "apply": {
                "on": [{"action": "contentSuffix", "suffix": "#SUF"}]
              }
            },
            {
              "key": "extra",
              "origin": "manual",
              "type": {"enum": ["off", "on"]},
              "default": "off",
              "metadata": {"label": "Extra args"},
              "apply": {
                "on": [
                  {"action": "addArgs", "args": ["--alpha", "beta"]}
                ]
              }
            },
            {
              "key": "link",
              "origin": "manual",
              "type": {"enum": ["off", "on"]},
              "default": "off",
              "metadata": {"label": "Link content"},
              "apply": {
                "on": [
                  {"action": "linkContent", "name": "linked-content.rom"}
                ]
              }
            },
            {
              "key": "write",
              "origin": "manual",
              "type": {"enum": ["off", "on"]},
              "default": "off",
              "metadata": {"label": "Write file"},
              "apply": {
                "on": [
                  {
                    "action": "writeFile",
                    "name": "config/game.conf",
                    "template": "[s]\nkey=value\n"
                  }
                ]
              }
            },
            {
              "key": "coreset",
              "origin": "manual",
              "type": {"enum": ["off", "on"]},
              "default": "off",
              "metadata": {"label": "Core action key"},
              "apply": {
                "on": [
                  {"action": "addArgs", "args": ["--core-extra"]},
                  {
                    "action": "setKey",
                    "target": "core",
                    "key": "unrelated",
                    "value": "changed"
                  }
                ]
              }
            },
            {
              "key": "fixed_core",
              "origin": "manual",
              "type": {"enum": ["fixedval", "otherval"]},
              "default": "fixedval",
              "metadata": {"label": "Fixed core option"}
            }
          ]
        }"##,
    )
    .expect("action core");
    scratch.write_json("catalog/retroarch/cores/actioncore-1.0.0.json", &core);
    add_core_alias(scratch, "actioncore", "1.0.0");
    let template = parse(
        r#"{
          "schema": "nitropod.retroarch.template",
          "version": 1,
          "id": "action-retroarch",
          "system": "action",
          "distribution": {
            "choices": ["retroarch@latest"],
            "default": "retroarch@latest"
          },
          "config": {
            "exposed": ["video_threaded", "rkmode"],
            "fixed": {"savefile_directory": "~/saves/test"}
          },
          "cores": {
            "choices": ["actioncore@latest"],
            "default": "actioncore@latest",
            "perCore": {
              "actioncore": {
                "exposed": ["suffix", "extra", "link", "write", "coreset"],
                "fixed": {"fixed_core": "fixedval"}
              }
            }
          },
          "systemFiles": [],
          "rules": []
        }"#,
    )
    .expect("action template");
    scratch.write_json("templates/action/retroarch.json", &template);
    let selection = parse(
        r#"{
          "config.video_threaded": "true",
          "config.rkmode": "on",
          "coreOptions.actioncore.suffix": "on",
          "coreOptions.actioncore.extra": "on",
          "coreOptions.actioncore.link": "on",
          "coreOptions.actioncore.write": "on",
          "coreOptions.actioncore.coreset": "on"
        }"#,
    )
    .expect("action selection");
    write_root_preset(
        scratch,
        "action",
        ACTION_PRESET_ID,
        "actions",
        "action-retroarch",
        selection,
    );
    write_system(
        scratch,
        "action",
        &["action-retroarch"],
        &[ACTION_PRESET_ID],
    );
}

fn write_config_preset(scratch: &TempRoot, name: &str, template: &str, selection: Json) -> PathBuf {
    let directory = scratch.path().join("configs");
    fs::create_dir_all(&directory).expect("create config dir");
    let path = directory.join(name);
    let mut document = base_preset(
        "11111111-2222-5333-8444-555555555555",
        name,
        template,
        selection,
    );
    document.insert("origin", Json::String("user".to_string()));
    fs::write(&path, format!("{}\n", document.to_pretty_string())).expect("write config preset");
    path
}

fn make_content(scratch: &TempRoot, name: &str) -> (PathBuf, PathBuf) {
    let media = scratch.path().join("media");
    fs::create_dir_all(&media).expect("create media dir");
    let content = media.join(name);
    fs::write(&content, b"content-bytes").expect("write content");
    (media, content)
}

#[allow(clippy::too_many_arguments)]
fn run_binary_with_system_check(
    scratch: &TempRoot,
    root: &Path,
    system: &str,
    config: &Path,
    content: &Path,
    record: &Path,
    stub_exit: &str,
    system_check: Option<(&str, &Path)>,
) -> Output {
    let home = scratch.path().join("home");
    let runtime = scratch.path().join("runtime");
    let tmp = scratch.path().join("tmp");
    fs::create_dir_all(&home).expect("create HOME");
    fs::create_dir_all(&runtime).expect("create XDG_RUNTIME_DIR");
    fs::create_dir_all(&tmp).expect("create TMPDIR");
    let mut command = Command::new(BIN);
    command
        .arg("--root")
        .arg(root)
        .args(["run", "--system", system, "--config"])
        .arg(config)
        .arg("--")
        .arg(content)
        .env("HOME", &home)
        .env("XDG_RUNTIME_DIR", &runtime)
        .env("TMPDIR", &tmp)
        .env("STUB_RECORD", record)
        .env("STUB_EXIT", stub_exit);
    if let Some((system_file, system_record)) = system_check {
        command
            .env("STUB_SYSTEM_FILE", system_file)
            .env("STUB_SYSTEM_RECORD", system_record);
    }
    command.output().expect("run nitropod binary")
}

fn run_binary(
    scratch: &TempRoot,
    root: &Path,
    system: &str,
    config: &Path,
    content: &Path,
    record: &Path,
    stub_exit: &str,
) -> Output {
    run_binary_with_system_check(
        scratch, root, system, config, content, record, stub_exit, None,
    )
}

#[allow(clippy::too_many_arguments)]
fn run_binary_relative_with_link(
    scratch: &TempRoot,
    cwd: &Path,
    root: &Path,
    system: &str,
    config: &Path,
    content: &Path,
    record: &Path,
    stub_exit: &str,
    link_file: &str,
    link_record: &Path,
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
        .current_dir(cwd)
        .env("HOME", &home)
        .env("XDG_RUNTIME_DIR", &runtime)
        .env("TMPDIR", &tmp)
        .env("STUB_RECORD", record)
        .env("STUB_EXIT", stub_exit)
        .env("STUB_LINK_FILE", link_file)
        .env("STUB_LINK_RECORD", link_record)
        .output()
        .expect("run nitropod binary")
}

fn read_evidence(path: &Path) -> Vec<(String, String)> {
    fs::read_to_string(path)
        .unwrap_or_else(|error| panic!("read evidence {:?}: {}", path, error))
        .lines()
        .map(|line| {
            let (key, value) = line.split_once('=').expect("evidence key=value");
            (key.to_string(), value.to_string())
        })
        .collect()
}

fn assert_system_resolution(
    evidence_record: &Path,
    launch_dir: &Path,
    link_name: &str,
    target: &str,
) {
    let evidence = read_evidence(evidence_record);
    let value = |key: &str| {
        evidence
            .iter()
            .find(|(entry, _)| entry == key)
            .map(|(_, value)| value.as_str())
            .unwrap_or_else(|| panic!("missing evidence {}", key))
    };
    let config = launch_dir.join("retroarch.cfg");
    let system_dir = launch_dir.join("system");
    let system_file = system_dir.join(link_name);
    assert_eq!(value("CONFIG"), config.to_string_lossy());
    assert_eq!(value("SYSTEM_DIR"), system_dir.to_string_lossy());
    assert_eq!(value("SYSTEM_FILE"), system_file.to_string_lossy());
    assert_eq!(value("LINK"), "yes");
    assert_eq!(value("TARGET"), target);
}

fn assert_link_bytes(evidence_record: &Path, launch_dir: &Path, link_name: &str, bytes: &str) {
    let evidence = read_evidence(evidence_record);
    let value = |key: &str| {
        evidence
            .iter()
            .find(|(entry, _)| entry == key)
            .map(|(_, value)| value.as_str())
            .unwrap_or_else(|| panic!("missing evidence {}", key))
    };
    let expected_path = launch_dir.join(link_name).to_string_lossy().into_owned();
    assert_eq!(value("LINK_PATH"), expected_path);
    assert_eq!(value("LINK"), "yes");
    assert_eq!(value("BYTES"), bytes);
}

fn recorded_arguments(record: &Path) -> Vec<String> {
    fs::read_to_string(record)
        .expect("read stub record")
        .lines()
        .map(str::to_string)
        .collect()
}

fn launch_dir_from_arguments(arguments: &[String]) -> PathBuf {
    let index = arguments
        .iter()
        .position(|value| value == "--config")
        .expect("--config argument");
    PathBuf::from(&arguments[index + 1])
        .parent()
        .expect("config parent")
        .to_path_buf()
}

fn expected_argv(
    core_library: &str,
    launch_dir: &Path,
    extra: &[&str],
    content: &str,
) -> Vec<String> {
    let mut arguments = vec![
        "-L".to_string(),
        core_library.to_string(),
        "--config".to_string(),
        launch_dir
            .join("retroarch.cfg")
            .to_string_lossy()
            .into_owned(),
    ];
    arguments.extend(extra.iter().map(|value| (*value).to_string()));
    arguments.push(content.to_string());
    arguments
}

fn golden_config(relative: &str, launch_dir: &Path) -> String {
    fixture_text(relative).replace("@LAUNCH@", &launch_dir.to_string_lossy())
}

fn assert_golden(actual: &Path, relative: &str, launch_dir: &Path) {
    let actual_bytes =
        fs::read(actual).unwrap_or_else(|error| panic!("read {:?}: {}", actual, error));
    let expected = golden_config(relative, launch_dir);
    assert_eq!(
        String::from_utf8(actual_bytes).expect("utf8 config"),
        expected,
        "golden mismatch for {}",
        actual.display()
    );
}

fn dir_entries(path: &Path) -> Vec<String> {
    let mut entries: Vec<String> = fs::read_dir(path)
        .unwrap_or_else(|error| panic!("read dir {:?}: {}", path, error))
        .map(|entry| {
            entry
                .expect("entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    entries.sort();
    entries
}

fn assert_error_document(output: Output) -> Json {
    assert_eq!(
        output.status.code(),
        Some(78),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8(output.stderr).expect("stderr utf8");
    let document = parse(stderr.trim()).expect("stderr JSON error");
    schema::validate_schema("error", &document).expect("error schema");
    document
}

fn set_action_field(
    scratch: &TempRoot,
    option_key: &str,
    action_index: usize,
    field: &str,
    value: Json,
) {
    scratch.mutate(
        "catalog/retroarch/cores/actioncore-1.0.0.json",
        |document| {
            let options = json_array_mut(json_object_mut(document, "options"));
            let option = options
                .iter_mut()
                .find(|option| option.get("key").and_then(Json::as_str) == Some(option_key))
                .expect("option");
            let apply = json_object_mut(option, "apply");
            let actions = json_array_mut(json_object_mut(apply, "on"));
            actions[action_index].insert(field, value);
        },
    );
}

fn compose_action_plan(
    root: &Root,
    content: &Path,
    launch_dir: &Path,
) -> Result<LaunchPlan, HandlerError> {
    let preset = root.presets.get(ACTION_PRESET_ID).expect("action preset");
    let evaluation = evaluate(root, "action", preset).expect("evaluate action preset");
    let template = root.template("action-retroarch").expect("action template");
    handler_for(template).compose(root, template, &evaluation.config, content, launch_dir)
}

fn assert_launch_entries(launch_dir: &Path, expected: &[&str]) {
    let entries = dir_entries(launch_dir);
    let expected: Vec<String> = expected.iter().map(|value| (*value).to_string()).collect();
    assert_eq!(entries, expected);
}

fn file_mode(path: &Path) -> u32 {
    fs::metadata(path)
        .unwrap_or_else(|error| panic!("metadata {:?}: {}", path, error))
        .permissions()
        .mode()
        & 0o777
}

#[test]
fn compose_action_plan_covers_all_actions_and_confined_data() {
    let scratch = TempRoot::from_fixture("retroarch-action-plan");
    let (stub, _base) = configure_distribution(&scratch);
    setup_action_root(&scratch);
    let (media, content) = make_content(&scratch, "game.rom");
    let sentinel = media.join("sentinel.txt");
    fs::write(&sentinel, b"outside-sentinel").expect("write sentinel");
    let launch_dir = scratch.path().join("planned-launch");
    let root = Root::load(scratch.path()).expect("load action root");
    let plan = compose_action_plan(&root, &content, &launch_dir).expect("compose action plan");

    assert_eq!(plan.program, stub.to_string_lossy());
    assert_eq!(plan.rom, None);
    let expected_content = format!("{}#SUF", content.to_string_lossy());
    assert_eq!(
        plan.args,
        expected_argv(
            "/opt/nitropie/cores/actioncore_libretro.so",
            &launch_dir,
            &["--alpha", "beta", "--core-extra"],
            &expected_content,
        )
    );

    assert_eq!(plan.files.len(), 3);
    let expected_retroarch = format!(
        "# base retroarch configuration\nvideo_threaded = \"true\"\nvideo_vsync = \"false\"\ncore_options_path = \"{}/core_options.cfg\"\nsavefile_directory = \"~/saves/test\"\n",
        launch_dir.to_string_lossy()
    );
    assert!(!expected_retroarch.contains("rkmode"));
    assert_eq!(plan.files[0].path, launch_dir.join("retroarch.cfg"));
    assert_eq!(
        String::from_utf8(plan.files[0].content.clone()).expect("utf8"),
        expected_retroarch
    );
    assert_eq!(plan.files[0].mode, Some(0o644));
    let expected_core_options = "fixed_core = \"fixedval\"\nunrelated = \"changed\"\n";
    for synthetic in ["suffix", "extra", "link", "write", "coreset"] {
        assert!(!expected_core_options.contains(synthetic));
    }
    assert_eq!(plan.files[1].path, launch_dir.join("core_options.cfg"));
    assert_eq!(
        String::from_utf8(plan.files[1].content.clone()).expect("utf8"),
        expected_core_options
    );
    assert_eq!(plan.files[1].mode, Some(0o644));
    assert_eq!(
        plan.files[2].path,
        launch_dir.join("config").join("game.conf")
    );
    assert_eq!(plan.files[2].content, b"[s]\nkey=value\n");
    assert_eq!(plan.files[2].mode, Some(0o644));

    assert_eq!(plan.links.len(), 1);
    assert_eq!(plan.links[0].path, launch_dir.join("linked-content.rom"));
    assert_eq!(plan.links[0].catalog_path, content);
    assert!(!launch_dir.exists());
    assert_eq!(fs::read(&sentinel).expect("sentinel"), b"outside-sentinel");
    assert_eq!(fs::read(&content).expect("content"), b"content-bytes");
}

#[test]
fn run_actions_materialize_data_and_links_and_preserve_external_sentinels() {
    let scratch = TempRoot::from_fixture("retroarch-action-run");
    configure_distribution(&scratch);
    setup_action_root(&scratch);
    let (media, content) = make_content(&scratch, "game.rom");
    fs::set_permissions(&content, fs::Permissions::from_mode(0o444)).expect("readonly content");
    let sentinel = media.join("sentinel.txt");
    fs::write(&sentinel, b"outside-sentinel").expect("write sentinel");
    let media_entries_before = dir_entries(&media);
    let config = scratch
        .path()
        .join(format!("presets/action/{}.json", ACTION_PRESET_ID));
    let record = scratch.path().join("recorded-actions");
    let output = run_binary(
        &scratch,
        scratch.path(),
        "action",
        &config,
        &content,
        &record,
        "0",
    );
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
    let arguments = recorded_arguments(&record);
    let launch_dir = launch_dir_from_arguments(&arguments);
    let expected_content = format!("{}#SUF", content.to_string_lossy());
    assert_eq!(
        arguments,
        expected_argv(
            "/opt/nitropie/cores/actioncore_libretro.so",
            &launch_dir,
            &["--alpha", "beta", "--core-extra"],
            &expected_content,
        )
    );
    assert_launch_entries(
        &launch_dir,
        &[
            OWNER_RECORD_FILE,
            "config",
            "core_options.cfg",
            "linked-content.rom",
            "retroarch.cfg",
        ],
    );
    let expected_retroarch = format!(
        "# base retroarch configuration\nvideo_threaded = \"true\"\nvideo_vsync = \"false\"\ncore_options_path = \"{}/core_options.cfg\"\nsavefile_directory = \"~/saves/test\"\n",
        launch_dir.to_string_lossy()
    );
    let actual_retroarch =
        fs::read_to_string(launch_dir.join("retroarch.cfg")).expect("retroarch cfg");
    assert!(!actual_retroarch.contains("rkmode"));
    assert_eq!(actual_retroarch, expected_retroarch);
    let actual_core_options =
        fs::read_to_string(launch_dir.join("core_options.cfg")).expect("core options");
    assert_eq!(
        actual_core_options,
        "fixed_core = \"fixedval\"\nunrelated = \"changed\"\n"
    );
    for synthetic in ["suffix", "extra", "link", "write", "coreset"] {
        assert!(!actual_core_options.contains(synthetic));
    }
    assert_eq!(
        fs::read(launch_dir.join("config").join("game.conf")).expect("written file"),
        b"[s]\nkey=value\n"
    );
    assert_eq!(
        fs::read_link(launch_dir.join("linked-content.rom")).expect("content link"),
        content
    );
    for name in ["retroarch.cfg", "core_options.cfg"] {
        assert_eq!(file_mode(&launch_dir.join(name)), 0o644);
    }
    assert_eq!(
        file_mode(&launch_dir.join("config").join("game.conf")),
        0o644
    );
    assert_eq!(dir_entries(&media), media_entries_before);
    assert_eq!(fs::read(&content).expect("content"), b"content-bytes");
    assert_eq!(file_mode(&content), 0o444);
    assert_eq!(fs::read(&sentinel).expect("sentinel"), b"outside-sentinel");
}

#[test]
fn run_link_content_with_relative_rom_resolves_against_invocation_cwd() {
    let scratch = TempRoot::from_fixture("retroarch-relative-link");
    configure_distribution(&scratch);
    setup_action_root(&scratch);
    let cwd = scratch.path().join("invocation-cwd");
    let media = cwd.join("media");
    fs::create_dir_all(&media).expect("create isolated cwd media");
    let content = media.join("game.rom");
    fs::write(&content, b"relative-link-bytes").expect("write relative content");
    let sentinel = media.join("sentinel.txt");
    fs::write(&sentinel, b"outside-sentinel").expect("write sentinel");
    let config = scratch
        .path()
        .join(format!("presets/action/{}.json", ACTION_PRESET_ID));
    let record = scratch.path().join("recorded-relative");
    let link_record = scratch.path().join("link-record");
    let output = run_binary_relative_with_link(
        &scratch,
        &cwd,
        scratch.path(),
        "action",
        &config,
        Path::new("media/game.rom"),
        &record,
        "0",
        "linked-content.rom",
        &link_record,
    );
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
    let arguments = recorded_arguments(&record);
    let launch_dir = launch_dir_from_arguments(&arguments);
    assert_eq!(
        arguments,
        expected_argv(
            "/opt/nitropie/cores/actioncore_libretro.so",
            &launch_dir,
            &["--alpha", "beta", "--core-extra"],
            "media/game.rom#SUF",
        )
    );
    assert_eq!(
        arguments.last().map(String::as_str),
        Some("media/game.rom#SUF")
    );
    let link_path = launch_dir.join("linked-content.rom");
    let expected_target =
        fs::canonicalize(cwd.join("media/game.rom")).expect("canonicalize relative content");
    assert_eq!(
        fs::read_link(&link_path).expect("relative content link target"),
        expected_target
    );
    assert_eq!(
        fs::read(&link_path).expect("stub-readable symlink bytes"),
        b"relative-link-bytes"
    );
    assert_link_bytes(
        &link_record,
        &launch_dir,
        "linked-content.rom",
        "relative-link-bytes",
    );
    assert_eq!(fs::read(&content).expect("content"), b"relative-link-bytes");
    assert_eq!(fs::read(&sentinel).expect("sentinel"), b"outside-sentinel");
}

#[test]
fn compose_rejects_malformed_action_paths_and_inputs() {
    let cases = [
        ("linkContent traversal", "linkContent"),
        ("writeFile traversal", "writeFile"),
        ("writeFile absolute", "writeFile"),
        ("setKey bad key", "config key"),
        ("setKey bad value", "control character"),
        ("addArgs NUL", "addArgs"),
        ("contentSuffix newline", "contentSuffix"),
    ];
    for (index, (case, expected_message)) in cases.into_iter().enumerate() {
        let scratch = TempRoot::from_fixture(&format!("retroarch-action-bad-{}", index));
        configure_distribution(&scratch);
        setup_action_root(&scratch);
        match case {
            "linkContent traversal" => set_action_field(
                &scratch,
                "link",
                0,
                "name",
                Json::String("../escape".to_string()),
            ),
            "writeFile traversal" => set_action_field(
                &scratch,
                "write",
                0,
                "name",
                Json::String("../escape".to_string()),
            ),
            "writeFile absolute" => set_action_field(
                &scratch,
                "write",
                0,
                "name",
                Json::String(
                    scratch
                        .path()
                        .join("absolute-escape")
                        .to_string_lossy()
                        .into_owned(),
                ),
            ),
            "setKey bad key" => set_action_field(
                &scratch,
                "coreset",
                1,
                "key",
                Json::String("bad\nkey".to_string()),
            ),
            "setKey bad value" => set_action_field(
                &scratch,
                "coreset",
                1,
                "value",
                Json::String("bad\nvalue".to_string()),
            ),
            "addArgs NUL" => set_action_field(
                &scratch,
                "extra",
                0,
                "args",
                Json::Array(vec![Json::String("bad\0arg".to_string())]),
            ),
            "contentSuffix newline" => set_action_field(
                &scratch,
                "suffix",
                0,
                "suffix",
                Json::String("bad\nsuffix".to_string()),
            ),
            _ => panic!("unknown case"),
        }
        let (media, content) = make_content(&scratch, "game.rom");
        let sentinel = media.join("sentinel.txt");
        fs::write(&sentinel, b"outside-sentinel").expect("write sentinel");
        let root = Root::load(scratch.path()).expect("load malformed action root");
        let launch_dir = scratch.path().join("launch");
        let error = compose_action_plan(&root, &content, &launch_dir)
            .expect_err("malformed action must be refused");
        assert_eq!(error.code(), "config_error", "case {}", case);
        assert!(
            error.to_string().contains(expected_message),
            "case {}: {}",
            case,
            error
        );
        assert!(!launch_dir.exists(), "case {}", case);
        assert!(!scratch.path().join("escape").exists(), "case {}", case);
        assert!(
            !scratch.path().join("absolute-escape").exists(),
            "case {}",
            case
        );
        assert_eq!(
            fs::read(&sentinel).expect("sentinel"),
            b"outside-sentinel",
            "case {}",
            case
        );
    }
}

#[test]
fn run_malformed_action_returns_named_error_without_residual_launch() {
    let scratch = TempRoot::from_fixture("retroarch-action-binary-failure");
    configure_distribution(&scratch);
    setup_action_root(&scratch);
    set_action_field(
        &scratch,
        "write",
        0,
        "name",
        Json::String("../escape".to_string()),
    );
    let (media, content) = make_content(&scratch, "game.rom");
    let sentinel = media.join("sentinel.txt");
    fs::write(&sentinel, b"outside-sentinel").expect("write sentinel");
    let config = scratch
        .path()
        .join(format!("presets/action/{}.json", ACTION_PRESET_ID));
    let record = scratch.path().join("recorded-failure");
    let output = run_binary(
        &scratch,
        scratch.path(),
        "action",
        &config,
        &content,
        &record,
        "0",
    );
    let error = assert_error_document(output);
    assert_eq!(
        error.get("code").and_then(Json::as_str),
        Some("config_error")
    );
    assert!(error
        .get("message")
        .and_then(Json::as_str)
        .is_some_and(|message| message.contains("writeFile")));
    assert!(!record.exists());
    assert!(!scratch.path().join("escape").exists());
    assert_eq!(fs::read(&sentinel).expect("sentinel"), b"outside-sentinel");
    assert_eq!(fs::read(&content).expect("content"), b"content-bytes");
    let runtime = scratch.path().join("runtime");
    assert_eq!(dir_entries(&runtime), vec!["nitropod"]);
    assert!(dir_entries(&runtime.join("nitropod")).is_empty());
}

#[test]
fn run_golden_nes_fceumm_game_genie() {
    let scratch = TempRoot::from_fixture("retroarch-golden-fceumm");
    configure_distribution(&scratch);
    let (_media, content) = make_content(&scratch, "test.nes");
    let config = scratch
        .path()
        .join("presets/nes/0f1e2d3c-4b5a-5c6d-8e7f-000000000002.json");
    let record = scratch.path().join("recorded-fceumm");
    let system_record = scratch.path().join("system-fceumm");
    let output = run_binary_with_system_check(
        &scratch,
        scratch.path(),
        "nes",
        &config,
        &content,
        &record,
        "0",
        Some(("gamegenie.nes", &system_record)),
    );
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
    let arguments = recorded_arguments(&record);
    let launch_dir = launch_dir_from_arguments(&arguments);
    assert_eq!(
        arguments,
        expected_argv(
            "/opt/nitropie/cores/fceumm_libretro.so",
            &launch_dir,
            &[],
            &content.to_string_lossy(),
        )
    );
    assert_golden(
        &launch_dir.join("retroarch.cfg"),
        "retroarch/golden-nes-retroarch.cfg",
        &launch_dir,
    );
    assert_golden(
        &launch_dir.join("core_options.cfg"),
        "retroarch/golden-nes-fceumm-core_options.cfg",
        &launch_dir,
    );
    assert_launch_entries(
        &launch_dir,
        &[
            OWNER_RECORD_FILE,
            "core_options.cfg",
            "retroarch.cfg",
            "system",
        ],
    );
    let system = launch_dir.join("system");
    assert_eq!(dir_entries(&system), vec!["gamegenie.nes"]);
    assert_eq!(
        fs::read_link(system.join("gamegenie.nes")).expect("game genie link"),
        PathBuf::from("/opt/nitropie/system/gamegenie.nes")
    );
    assert_system_resolution(
        &system_record,
        &launch_dir,
        "gamegenie.nes",
        "/opt/nitropie/system/gamegenie.nes",
    );
    assert_eq!(file_mode(&launch_dir.join("retroarch.cfg")), 0o644);
    assert_eq!(file_mode(&launch_dir.join("core_options.cfg")), 0o644);
}

#[test]
fn run_golden_nes_nestopia() {
    let scratch = TempRoot::from_fixture("retroarch-golden-nestopia");
    configure_distribution(&scratch);
    let (_media, content) = make_content(&scratch, "test.nes");
    let config = scratch
        .path()
        .join("presets/nes/0f1e2d3c-4b5a-5c6d-8e7f-000000000003.json");
    let record = scratch.path().join("recorded-nestopia");
    let output = run_binary(
        &scratch,
        scratch.path(),
        "nes",
        &config,
        &content,
        &record,
        "0",
    );
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
    let arguments = recorded_arguments(&record);
    let launch_dir = launch_dir_from_arguments(&arguments);
    assert_eq!(
        arguments,
        expected_argv(
            "/opt/nitropie/cores/nestopia_libretro.so",
            &launch_dir,
            &[],
            &content.to_string_lossy(),
        )
    );
    assert_golden(
        &launch_dir.join("retroarch.cfg"),
        "retroarch/golden-nes-nestopia-retroarch.cfg",
        &launch_dir,
    );
    assert_eq!(
        fs::read(launch_dir.join("core_options.cfg")).expect("nestopia core options"),
        b""
    );
    assert_launch_entries(
        &launch_dir,
        &[OWNER_RECORD_FILE, "core_options.cfg", "retroarch.cfg"],
    );
}

#[test]
fn run_golden_n64_threaded_video_hard_sync() {
    let scratch = TempRoot::from_fixture("retroarch-golden-n64");
    configure_distribution(&scratch);
    setup_n64_retroarch(&scratch);
    let (_media, content) = make_content(&scratch, "test.z64");
    let selection = parse(
        r#"{
          "core": "mupen64plus-next@latest",
          "config.video_threaded": "true",
          "config.video_hard_sync": "false",
          "coreOptions.mupen64plus-next.mupen64plus_fbemu": "True"
        }"#,
    )
    .expect("n64 selection");
    let config = write_config_preset(&scratch, "n64-threaded.json", "n64-retroarch", selection);
    let record = scratch.path().join("recorded-n64");
    let output = run_binary(
        &scratch,
        scratch.path(),
        "n64",
        &config,
        &content,
        &record,
        "0",
    );
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
    let arguments = recorded_arguments(&record);
    let launch_dir = launch_dir_from_arguments(&arguments);
    assert_eq!(
        arguments,
        expected_argv(
            "/opt/nitropie/cores/mupen64plus_next_libretro.so",
            &launch_dir,
            &[],
            &content.to_string_lossy(),
        )
    );
    assert_golden(
        &launch_dir.join("retroarch.cfg"),
        "retroarch/golden-n64-retroarch.cfg",
        &launch_dir,
    );
    assert_golden(
        &launch_dir.join("core_options.cfg"),
        "retroarch/golden-n64-core_options.cfg",
        &launch_dir,
    );
    assert_launch_entries(
        &launch_dir,
        &[OWNER_RECORD_FILE, "core_options.cfg", "retroarch.cfg"],
    );
}

#[test]
fn run_golden_pc_dosbox_mount_d() {
    let scratch = TempRoot::from_fixture("retroarch-golden-pc-d");
    configure_distribution(&scratch);
    setup_pc(&scratch);
    let (_media, content) = make_content(&scratch, "probe.zip");
    let mut selection = Json::object();
    selection.insert(
        "coreOptions.dosbox-pure.nitropod_mount_drive",
        Json::String("D:".to_string()),
    );
    let config = write_config_preset(&scratch, "pc-d.json", "pc-retroarch", selection);
    let record = scratch.path().join("recorded-pc-d");
    let system_record = scratch.path().join("system-pc-d");
    let output = run_binary_with_system_check(
        &scratch,
        scratch.path(),
        "pc",
        &config,
        &content,
        &record,
        "0",
        Some(("bios.nes", &system_record)),
    );
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
    let arguments = recorded_arguments(&record);
    let launch_dir = launch_dir_from_arguments(&arguments);
    assert_eq!(
        arguments,
        expected_argv(
            "/opt/nitropie/cores/dosbox_pure_libretro.so",
            &launch_dir,
            &[],
            &format!("{}#D", content.to_string_lossy()),
        )
    );
    assert_golden(
        &launch_dir.join("retroarch.cfg"),
        "retroarch/golden-pc-retroarch.cfg",
        &launch_dir,
    );
    let core_options =
        fs::read_to_string(launch_dir.join("core_options.cfg")).expect("pc core options");
    assert_eq!(core_options, "");
    assert!(!core_options.contains("nitropod_mount_drive"));
    assert_launch_entries(
        &launch_dir,
        &[
            OWNER_RECORD_FILE,
            "core_options.cfg",
            "retroarch.cfg",
            "system",
        ],
    );
    let system = launch_dir.join("system");
    assert_eq!(dir_entries(&system), vec!["bios.nes"]);
    assert_eq!(
        fs::read_link(system.join("bios.nes")).expect("required slot link"),
        PathBuf::from("/opt/nitropie/system/fdsbios.nes")
    );
    assert_system_resolution(
        &system_record,
        &launch_dir,
        "bios.nes",
        "/opt/nitropie/system/fdsbios.nes",
    );
}

#[test]
fn dosbox_mount_modes_keep_6ho14_overlay_name_and_exact_suffix() {
    let scratch = TempRoot::from_fixture("retroarch-pc-modes");
    configure_distribution(&scratch);
    setup_pc(&scratch);
    let (media, content) = make_content(&scratch, "probe.zip");
    fs::set_permissions(&content, fs::Permissions::from_mode(0o444)).expect("readonly content");
    let sentinel = media.join("sentinel.txt");
    fs::write(&sentinel, b"outside-sentinel").expect("write sentinel");
    let media_entries_before = dir_entries(&media);
    for (mode, suffix, prior_overlay_observation) in [
        ("A:", "#A", Some("probe.pure.zip")),
        ("C:", "", None),
        ("D:", "#D", Some("probe.pure.zip")),
    ] {
        let mut selection = Json::object();
        selection.insert(
            "coreOptions.dosbox-pure.nitropod_mount_drive",
            Json::String(mode.to_string()),
        );
        let config = write_config_preset(
            &scratch,
            &format!("pc-{}.json", mode.trim_end_matches(':')),
            "pc-retroarch",
            selection,
        );
        let record = scratch
            .path()
            .join(format!("recorded-pc-{}", mode.trim_end_matches(':')));
        let output = run_binary(
            &scratch,
            scratch.path(),
            "pc",
            &config,
            &content,
            &record,
            "0",
        );
        assert_eq!(
            output.status.code(),
            Some(0),
            "mode {} stderr: {}",
            mode,
            String::from_utf8_lossy(&output.stderr)
        );
        let arguments = recorded_arguments(&record);
        let launch_dir = launch_dir_from_arguments(&arguments);
        let expected_content = format!("{}{}", content.to_string_lossy(), suffix);
        assert_eq!(
            arguments,
            expected_argv(
                "/opt/nitropie/cores/dosbox_pure_libretro.so",
                &launch_dir,
                &[],
                &expected_content,
            ),
            "mode {}",
            mode
        );
        if let Some(observed_overlay) = prior_overlay_observation {
            let produced = &arguments[4];
            assert!(produced.ends_with(suffix), "mode {}", mode);
            let base = &produced[..produced.len() - suffix.len()];
            let derived_overlay = format!(
                "{}.pure.zip",
                Path::new(base)
                    .file_stem()
                    .expect("content stem")
                    .to_string_lossy()
            );
            assert_eq!(
                derived_overlay, observed_overlay,
                "6ho.14 observed overlay for {}",
                mode
            );
        } else {
            assert_eq!(
                arguments[4],
                content.to_string_lossy(),
                "C: must pass the unsuffixed content path unchanged"
            );
            assert!(!arguments[4].contains('#'));
        }
        let core_options =
            fs::read_to_string(launch_dir.join("core_options.cfg")).expect("core options");
        assert_eq!(core_options, "", "mode {}", mode);
        assert!(!core_options.contains("nitropod_mount_drive"));
        assert_golden(
            &launch_dir.join("retroarch.cfg"),
            "retroarch/golden-pc-retroarch.cfg",
            &launch_dir,
        );
    }
    assert_eq!(dir_entries(&media), media_entries_before);
    assert_eq!(fs::read(&content).expect("content"), b"content-bytes");
    assert_eq!(file_mode(&content), 0o444);
    assert_eq!(fs::read(&sentinel).expect("sentinel"), b"outside-sentinel");
}

#[test]
fn run_golden_fbneo_subsystem() {
    let scratch = TempRoot::from_fixture("retroarch-golden-fbneo");
    configure_distribution(&scratch);
    setup_fbneo(&scratch);
    let (_media, content) = make_content(&scratch, "game.zip");
    let mut selection = Json::object();
    selection.insert(
        "coreOptions.fbneo.subsystem",
        Json::String("neocd".to_string()),
    );
    let config = write_config_preset(&scratch, "fbneo-neocd.json", "neogeo-retroarch", selection);
    let record = scratch.path().join("recorded-fbneo");
    let output = run_binary(
        &scratch,
        scratch.path(),
        "neogeo",
        &config,
        &content,
        &record,
        "0",
    );
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
    let arguments = recorded_arguments(&record);
    let launch_dir = launch_dir_from_arguments(&arguments);
    assert_eq!(
        arguments,
        expected_argv(
            "/opt/nitropie/cores/fbneo_libretro.so",
            &launch_dir,
            &["--subsystem", "neocd"],
            &content.to_string_lossy(),
        )
    );
    assert_golden(
        &launch_dir.join("retroarch.cfg"),
        "retroarch/golden-fbneo-retroarch.cfg",
        &launch_dir,
    );
    let core_options =
        fs::read_to_string(launch_dir.join("core_options.cfg")).expect("fbneo core options");
    assert_eq!(core_options, "");
    assert!(!core_options.contains("subsystem"));
    assert_launch_entries(
        &launch_dir,
        &[OWNER_RECORD_FILE, "core_options.cfg", "retroarch.cfg"],
    );
}

#[test]
fn run_passes_stub_exit_status_through() {
    let scratch = TempRoot::from_fixture("retroarch-exit-status");
    configure_distribution(&scratch);
    let (_media, content) = make_content(&scratch, "test.nes");
    let config = scratch
        .path()
        .join("presets/nes/0f1e2d3c-4b5a-5c6d-8e7f-000000000002.json");
    let record = scratch.path().join("recorded-exit");
    let output = run_binary(
        &scratch,
        scratch.path(),
        "nes",
        &config,
        &content,
        &record,
        "17",
    );
    assert_eq!(output.status.code(), Some(17));
    assert!(output.stderr.is_empty());
    let arguments = recorded_arguments(&record);
    assert_eq!(arguments[0], "-L");
    assert!(launch_dir_from_arguments(&arguments).exists());
}

fn configure_placement(scratch: &TempRoot, base_content: &str, post_include_keys: Option<&[&str]>) {
    let base_dir = scratch.path().join("base");
    fs::create_dir_all(&base_dir).expect("create base dir");
    let base_path = base_dir.join("retroarch.cfg");
    fs::write(&base_path, base_content).expect("write base config");
    scratch.mutate(
        "catalog/retroarch/distributions/retroarch-1.21.0.json",
        |document| {
            document.insert(
                "baseConfig",
                Json::String(base_path.to_string_lossy().into_owned()),
            );
            if let Some(keys) = post_include_keys {
                let mut placement = Json::object();
                placement.insert(
                    "postIncludeKeys",
                    Json::Array(
                        keys.iter()
                            .map(|key| Json::String((*key).to_string()))
                            .collect(),
                    ),
                );
                document.insert("configPlacement", placement);
            }
        },
    );
}

#[test]
fn compose_placement_orders_actions_and_preserves_core_options() {
    let scratch = TempRoot::from_fixture("retroarch-placement-actions");
    configure_distribution(&scratch);
    setup_action_root(&scratch);
    configure_placement(
        &scratch,
        concat!(
            "# base retroarch configuration\n",
            "video_threaded = \"false\"\n",
            "video_vsync = \"true\"\n",
            "core_options_path = \"/stale/core_options.cfg\"\n",
            "#include \"relative.cfg\"\n",
            "audio_latency = \"48\"\n",
            "#include \"~/missing.cfg\"\n",
        ),
        Some(&["savefile_directory", "savestate_directory"]),
    );
    let (media, content) = make_content(&scratch, "game.rom");
    let root = Root::load(scratch.path()).expect("load action root");
    let launch_dir = scratch.path().join("planned-launch");
    let plan = compose_action_plan(&root, &content, &launch_dir).expect("compose action plan");
    let expected_retroarch = format!(
        concat!(
            "# base retroarch configuration\n",
            "video_threaded = \"true\"\n",
            "video_vsync = \"false\"\n",
            "core_options_path = \"{}/core_options.cfg\"\n",
            "#include \"relative.cfg\"\n",
            "audio_latency = \"48\"\n",
            "#include \"~/missing.cfg\"\n",
            "savefile_directory = \"~/saves/test\"\n",
        ),
        launch_dir.to_string_lossy()
    );
    assert_eq!(
        String::from_utf8(plan.files[0].content.clone()).expect("utf8"),
        expected_retroarch
    );
    assert_eq!(
        String::from_utf8(plan.files[1].content.clone()).expect("utf8"),
        "fixed_core = \"fixedval\"\nunrelated = \"changed\"\n"
    );
    assert!(!launch_dir.exists());
    assert!(!scratch.path().join("relative.cfg").exists());
    assert!(!media.join("relative.cfg").exists());
}

#[test]
fn compose_placement_keeps_pre_keys_before_include_for_nes() {
    let scratch = TempRoot::from_fixture("retroarch-placement-nes");
    configure_distribution(&scratch);
    configure_placement(
        &scratch,
        concat!(
            "# base retroarch configuration\n",
            "video_threaded = \"false\"\n",
            "video_vsync = \"true\"\n",
            "core_options_path = \"/stale/core_options.cfg\"\n",
            "#include \"~/config/retroarch/retroarch.cfg\"\n",
        ),
        Some(&["savefile_directory", "savestate_directory"]),
    );
    let (_media, content) = make_content(&scratch, "test.nes");
    let config = scratch
        .path()
        .join("presets/nes/0f1e2d3c-4b5a-5c6d-8e7f-000000000002.json");
    let record = scratch.path().join("recorded-placement-nes");
    let output = run_binary(
        &scratch,
        scratch.path(),
        "nes",
        &config,
        &content,
        &record,
        "0",
    );
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let arguments = recorded_arguments(&record);
    let launch_dir = launch_dir_from_arguments(&arguments);
    let actual = fs::read_to_string(launch_dir.join("retroarch.cfg")).expect("retroarch config");
    let expected = format!(
        concat!(
            "# base retroarch configuration\n",
            "video_threaded = \"false\"\n",
            "video_vsync = \"true\"\n",
            "core_options_path = \"{}/core_options.cfg\"\n",
            "audio_latency = \"32\"\n",
            "run_ahead_enabled = \"true\"\n",
            "run_ahead_frames = \"1\"\n",
            "system_directory = \"{}/system\"\n",
            "#include \"~/config/retroarch/retroarch.cfg\"\n",
            "savefile_directory = \"~/saves/nes\"\n",
            "savestate_directory = \"~/saves/nes\"\n",
        ),
        launch_dir.to_string_lossy(),
        launch_dir.to_string_lossy()
    );
    assert_eq!(actual, expected);
    assert_eq!(
        fs::read_to_string(launch_dir.join("core_options.cfg")).expect("core options"),
        "fceumm_game_genie = \"enabled\"\n"
    );
}

#[test]
fn compose_absent_placement_appends_after_include() {
    let scratch = TempRoot::from_fixture("retroarch-placement-absent");
    configure_distribution(&scratch);
    setup_action_root(&scratch);
    configure_placement(
        &scratch,
        concat!(
            "# base retroarch configuration\n",
            "video_threaded = \"false\"\n",
            "video_vsync = \"true\"\n",
            "core_options_path = \"/stale/core_options.cfg\"\n",
            "#include \"~/missing.cfg\"\n",
        ),
        None,
    );
    let (_media, content) = make_content(&scratch, "game.rom");
    let root = Root::load(scratch.path()).expect("load action root");
    let launch_dir = scratch.path().join("planned-launch");
    let plan = compose_action_plan(&root, &content, &launch_dir).expect("compose action plan");
    let actual = String::from_utf8(plan.files[0].content.clone()).expect("utf8");
    let expected = format!(
        concat!(
            "# base retroarch configuration\n",
            "video_threaded = \"true\"\n",
            "video_vsync = \"false\"\n",
            "core_options_path = \"{}/core_options.cfg\"\n",
            "#include \"~/missing.cfg\"\n",
            "savefile_directory = \"~/saves/test\"\n",
        ),
        launch_dir.to_string_lossy()
    );
    assert_eq!(actual, expected);
}

#[test]
fn run_game_manifest_applies_allowlisted_retroarch_config_and_resolves_content() {
    let scratch = TempRoot::from_fixture("retroarch-game-allowlist");
    configure_distribution(&scratch);
    configure_placement(
        &scratch,
        concat!(
            "# base retroarch configuration\n",
            "video_threaded = \"false\"\n",
            "video_vsync = \"true\"\n",
            "core_options_path = \"/stale/core_options.cfg\"\n",
            "sort_savefiles_by_content_enable = \"false\"\n",
            "#include \"~/config/retroarch/retroarch.cfg\"\n",
        ),
        Some(&["sort_savefiles_by_content_enable"]),
    );
    let game_dir = scratch.path().join("media/SIGIL.game");
    fs::create_dir_all(&game_dir).expect("create game dir");
    let rom = game_dir.join("doom1.wad");
    fs::write(&rom, b"wad-bytes").expect("write rom");
    let manifest = game_dir.join("SIGIL.GAME");
    fs::write(
        &manifest,
        r#"{
          "schema": "nitropod.game",
          "version": 1,
          "content": "doom1.wad",
          "engines": {
            "retroarch": {
              "config": {
                "sort_savefiles_enable": "false",
                "sort_savestates_enable": "true",
                "sort_savefiles_by_content_enable": "true",
                "sort_savestates_by_content_enable": "false"
              }
            }
          }
        }"#,
    )
    .expect("write manifest");

    let config = scratch
        .path()
        .join("presets/nes/0f1e2d3c-4b5a-5c6d-8e7f-000000000001.json");
    let record = scratch.path().join("recorded-game-allowlist");
    let output = run_binary(
        &scratch,
        scratch.path(),
        "nes",
        &config,
        &manifest,
        &record,
        "0",
    );
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let arguments = recorded_arguments(&record);
    assert_eq!(
        arguments.last().map(String::as_str),
        Some(rom.to_string_lossy().as_ref())
    );
    let launch_dir = launch_dir_from_arguments(&arguments);
    let rendered = fs::read_to_string(launch_dir.join("retroarch.cfg")).expect("retroarch cfg");
    let include_pos = rendered
        .find("#include \"~/config/retroarch/retroarch.cfg\"")
        .expect("include line");
    let post_pos = rendered
        .find("sort_savefiles_by_content_enable = \"true\"")
        .expect("post-include allowlisted key");
    assert!(
        post_pos > include_pos,
        "postIncludeKeys entry must stay after #include:\n{}",
        rendered
    );
    assert!(
        !rendered.contains("sort_savefiles_by_content_enable = \"false\""),
        "old base value should be replaced:\n{}",
        rendered
    );
    for (key, value) in [
        ("sort_savefiles_enable", "false"),
        ("sort_savestates_enable", "true"),
        ("sort_savestates_by_content_enable", "false"),
    ] {
        let needle = format!("{key} = \"{value}\"");
        let pos = rendered
            .find(&needle)
            .unwrap_or_else(|| panic!("missing {} in:\n{}", needle, rendered));
        assert!(
            pos < include_pos,
            "non-postIncludeKeys entry {} must stay before #include:\n{}",
            needle,
            rendered
        );
    }

    let omitted_manifest = game_dir.join("dir.game");
    fs::write(
        &omitted_manifest,
        r#"{"schema":"nitropod.game","version":1}"#,
    )
    .expect("write omitted manifest");
    let omitted_record = scratch.path().join("recorded-game-omitted");
    let omitted_output = run_binary(
        &scratch,
        scratch.path(),
        "nes",
        &config,
        &omitted_manifest,
        &omitted_record,
        "0",
    );
    assert_eq!(
        omitted_output.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&omitted_output.stderr)
    );
    let omitted_args = recorded_arguments(&omitted_record);
    assert_eq!(
        omitted_args.last().map(String::as_str),
        Some(game_dir.to_string_lossy().as_ref())
    );
}

#[test]
fn run_game_manifest_rejects_unsafe_or_invalid_retroarch_config_with_exit_78() {
    let scratch = TempRoot::from_fixture("retroarch-game-reject");
    configure_distribution(&scratch);
    let game_dir = scratch.path().join("media/bad.game");
    fs::create_dir_all(&game_dir).expect("create game dir");
    fs::write(game_dir.join("game.nes"), b"rom").expect("write rom");
    let config = scratch
        .path()
        .join("presets/nes/0f1e2d3c-4b5a-5c6d-8e7f-000000000001.json");

    let cases = [
        (
            "libretro_directory",
            r#"{"schema":"nitropod.game","version":1,"content":"game.nes","engines":{"retroarch":{"config":{"libretro_directory":"/tmp/evil"}}}}"#,
        ),
        (
            "unsafe_key_with_bool_string",
            r#"{"schema":"nitropod.game","version":1,"content":"game.nes","engines":{"retroarch":{"config":{"libretro_directory":"true"}}}}"#,
        ),
        (
            "system_directory",
            r#"{"schema":"nitropod.game","version":1,"content":"game.nes","engines":{"retroarch":{"config":{"system_directory":"/tmp/evil"}}}}"#,
        ),
        (
            "arbitrary_key",
            r#"{"schema":"nitropod.game","version":1,"content":"game.nes","engines":{"retroarch":{"config":{"video_driver":"null"}}}}"#,
        ),
        (
            "bool_value",
            r#"{"schema":"nitropod.game","version":1,"content":"game.nes","engines":{"retroarch":{"config":{"sort_savefiles_enable":true}}}}"#,
        ),
        (
            "invalid_string_value",
            r#"{"schema":"nitropod.game","version":1,"content":"game.nes","engines":{"retroarch":{"config":{"sort_savefiles_enable":"yes"}}}}"#,
        ),
        (
            "uppercase_value",
            r#"{"schema":"nitropod.game","version":1,"content":"game.nes","engines":{"retroarch":{"config":{"sort_savestates_enable":"TRUE"}}}}"#,
        ),
        (
            "unknown_retroarch_field",
            r#"{"schema":"nitropod.game","version":1,"content":"game.nes","engines":{"retroarch":{"extra":{}}}}"#,
        ),
        (
            "non_object_config",
            r#"{"schema":"nitropod.game","version":1,"content":"game.nes","engines":{"retroarch":{"config":[]}}}"#,
        ),
        (
            "traversal_content",
            r#"{"schema":"nitropod.game","version":1,"content":"../escape.nes"}"#,
        ),
    ];

    for (label, body) in cases {
        let manifest = game_dir.join(format!("{label}.game"));
        fs::write(&manifest, body).expect("write bad manifest");
        let record = scratch.path().join(format!("recorded-{label}"));
        let output = run_binary(
            &scratch,
            scratch.path(),
            "nes",
            &config,
            &manifest,
            &record,
            "0",
        );
        assert_eq!(
            output.status.code(),
            Some(78),
            "case {} stderr: {}",
            label,
            String::from_utf8_lossy(&output.stderr)
        );
        let error = assert_error_document(output);
        assert_eq!(
            error.get("code").and_then(Json::as_str),
            Some("config_error"),
            "case {}",
            label
        );
        assert!(!record.exists(), "stub must not run for {}", label);
    }
}
