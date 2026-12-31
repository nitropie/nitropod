//! Display mode preferences: the template `display` section, option rows, repair and `run`.

#[path = "support/mod.rs"]
mod support;

#[path = "support/json.rs"]
mod support_json;

use nitropod::json::{parse, Json};
use nitropod::schema;
use nitropod::{
    evaluate, resolve_launch_display, DisplayDecl, DisplayMode, DisplayOutput, DocumentError,
    GenericTemplate, Ioquake3Template, Preset, RetroarchTemplate, Root, Yquake2Template,
};

use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use support::TempRoot;

const BIN: &str = env!("CARGO_BIN_EXE_nitropod");
const TEMPLATE: &str = "templates/n64/mupen64plus-standalone.json";
const TOOL_DOCUMENT: &str = "catalog/tools/nitropiectl-1.0.json";
const STATUS: &str = r#"{"device": {"output": {"name": "HDMI-A-1", "card": "/dev/dri/card1", "index": 0},
  "mode": {"id": "1920x1080@60"},
  "validModes": [{"id": "1920x1080@60", "width": 1920, "height": 1080},
                 {"id": "1280x720@60", "width": 1280, "height": 720}]},
  "problem": null}"#;
const RESOLVE: &str = r#"{"output": {"name": "HDMI-A-1", "card": "/dev/dri/card1", "index": 0},
  "mode": {"id": "1280x720@50", "width": 1280, "height": 720,
           "refreshHz": 50, "refreshMilliHz": 49950, "interlaced": false},
  "reason": "max"}"#;

const SCRIPT: &str = r#"#!/bin/sh
dir="$(dirname "$0")"
printf '%s\n' "$*" >> "$dir/calls"
if [ -f "$dir/$2.fail" ]; then
  cat "$dir/$2.fail" >&2
  exit 2
fi
cat "$dir/$2.json"
"#;

type Breakage = fn(&Fixture);

fn write_script(path: &Path) {
    let temporary = path.with_extension("tmp");
    let mut file = fs::File::create(&temporary).expect("create script");
    file.write_all(SCRIPT.as_bytes()).expect("write script");
    file.sync_all().expect("sync script");
    drop(file);
    fs::set_permissions(&temporary, fs::Permissions::from_mode(0o755)).expect("chmod script");
    fs::rename(&temporary, path).expect("publish script");
}

struct Fixture {
    scratch: TempRoot,
    bin: PathBuf,
}

impl Fixture {
    fn calls(&self) -> Vec<String> {
        match fs::read_to_string(self.bin.join("calls")) {
            Ok(text) => text.lines().map(str::to_string).collect(),
            Err(_) => Vec::new(),
        }
    }

    fn set(&self, name: &str, text: &str) {
        fs::write(self.bin.join(name), text).expect("write canned answer");
    }

    fn fail(&self, command: &str, message: &str) {
        self.set(&format!("{command}.fail"), message);
    }

    fn remove_tool(&self) {
        fs::remove_file(self.scratch.path().join(TOOL_DOCUMENT)).expect("remove tool");
        self.scratch
            .mutate(support::TOOL_ALIASES_FIXTURE, |document| {
                document
                    .as_object_mut()
                    .and_then(|object| object.get_mut("tools"))
                    .and_then(Json::as_object_mut)
                    .expect("tool aliases")
                    .remove("nitropiectl");
            });
    }

    fn display_section(&self, section: &str) {
        let text = section.to_string();
        self.scratch.mutate(TEMPLATE, |template| {
            template.insert("display", parse(&text).expect("display json"));
        });
    }

    fn root(&self) -> Root {
        Root::load(self.scratch.path()).expect("load root")
    }
}

const DISPLAY: &str = r#"{"accept": ["1920x1080", "1280x720"], "default": "default",
  "presets": [{"value": "max:1280x720", "label": "Up to 720p"}]}"#;

fn fixture(label: &str) -> Fixture {
    let scratch = TempRoot::from_fixture(label);
    let bin = scratch.path().join("bin");
    fs::create_dir_all(&bin).expect("create bin");
    let tool = bin.join("nitropiectl");
    write_script(&tool);
    let emulator = bin.join("stub-emulator");
    fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/generic/stub-emulator.sh"),
        &emulator,
    )
    .expect("copy emulator");
    fs::set_permissions(&emulator, fs::Permissions::from_mode(0o755)).expect("chmod emulator");
    scratch.mutate(
        "catalog/generic/executables/mupen64plus-2.6.0.json",
        |document| {
            document.insert(
                "exec",
                Json::String(emulator.to_string_lossy().into_owned()),
            );
        },
    );
    scratch.write_json(
        TOOL_DOCUMENT,
        &parse(&format!(
            r#"{{"schema": "nitropod.tool", "version": 1, "name": "nitropiectl",
                "release": "1.0", "exec": "{}"}}"#,
            tool.to_string_lossy()
        ))
        .expect("tool document"),
    );
    scratch.mutate(support::TOOL_ALIASES_FIXTURE, |document| {
        document
            .as_object_mut()
            .and_then(|object| object.get_mut("tools"))
            .and_then(Json::as_object_mut)
            .expect("tool aliases")
            .insert(
                "nitropiectl".to_string(),
                parse(r#"{"latest": "1.0"}"#).unwrap(),
            );
    });
    let fixture = Fixture { scratch, bin };
    fixture.set("status.json", STATUS);
    fixture.set("resolve.json", RESOLVE);
    fixture.display_section(DISPLAY);
    fixture
}

fn command(fixture: &Fixture, args: &[&str]) -> Output {
    let base = fixture.scratch.path();
    for name in ["home", "runtime", "tmp"] {
        fs::create_dir_all(base.join(name)).expect("create directory");
    }
    Command::new(BIN)
        .arg("--root")
        .arg(base)
        .args(args)
        .env("HOME", base.join("home"))
        .env("XDG_RUNTIME_DIR", base.join("runtime"))
        .env("TMPDIR", base.join("tmp"))
        .env("EMULATOR_RECORD", base.join("emulator.record"))
        .output()
        .expect("run nitropod")
}

fn success(output: Output) -> Json {
    assert!(
        output.status.success(),
        "status {:?}, stderr: {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stderr)
    );
    parse(&String::from_utf8(output.stdout).expect("utf8")).expect("one JSON document")
}

fn write_config(fixture: &Fixture, selection: &str) -> String {
    let path = fixture.scratch.path().join("candidate.json");
    let text = format!(
        r#"{{"schema": "nitropod.preset", "version": 1,
            "uuid": "11111111-2222-5333-8444-555555555555", "name": "candidate",
            "origin": "user", "template": "n64-mupen64plus-standalone",
            "selection": {selection}}}"#
    );
    fs::write(&path, text).expect("write config");
    path.to_string_lossy().into_owned()
}

fn options_rows(fixture: &Fixture) -> Json {
    let document = success(command(fixture, &["options", "--system", "n64"]));
    schema::validate_schema("options", &document).expect("options schema");
    document
}

fn display_row(document: &Json) -> &Json {
    document
        .get("rows")
        .and_then(Json::as_array)
        .and_then(|rows| {
            rows.iter()
                .find(|row| row.get("path").and_then(Json::as_str) == Some("display"))
        })
        .expect("display row")
}

fn choices(row: &Json) -> Vec<(String, String)> {
    row.get("choices")
        .and_then(Json::as_array)
        .expect("choices")
        .iter()
        .map(|choice| {
            let text = |key: &str| {
                choice
                    .get(key)
                    .and_then(Json::as_str)
                    .expect("choice text")
                    .to_string()
            };
            (text("value"), text("label"))
        })
        .collect()
}

fn pair(value: &str, label: &str) -> (String, String) {
    (value.to_string(), label.to_string())
}

fn default_and_presets() -> Vec<(String, String)> {
    vec![
        pair("default", "Device default"),
        pair("max:1280x720", "Up to 720p"),
    ]
}

#[test]
fn options_list_the_default_the_presets_and_the_modes_the_display_offers() {
    let fixture = fixture("display-options-live");
    let document = options_rows(&fixture);
    let row = display_row(&document);
    assert_eq!(
        choices(row),
        vec![
            pair("default", "Device default"),
            pair("max:1280x720", "Up to 720p"),
            pair("1920x1080@60", "1920x1080@60"),
            pair("1280x720@60", "1280x720@60"),
        ]
    );
    assert_eq!(row.get("value").and_then(Json::as_str), Some("default"));
    assert_eq!(row.get("default").and_then(Json::as_str), Some("default"));
    assert_eq!(row.get("explicit"), Some(&Json::Bool(false)));
    assert_eq!(fixture.calls(), vec!["display status --json".to_string()]);
}

#[test]
fn a_mode_that_is_also_a_preset_is_listed_once() {
    let fixture = fixture("display-options-dedup");
    fixture.display_section(
        r#"{"accept": "any", "default": "default",
            "presets": [{"value": "1280x720@60", "label": "720p"}]}"#,
    );
    let document = options_rows(&fixture);
    assert_eq!(
        choices(display_row(&document)),
        vec![
            pair("default", "Device default"),
            pair("1280x720@60", "720p"),
            pair("1920x1080@60", "1920x1080@60"),
        ]
    );
}

#[test]
fn options_without_a_usable_daemon_list_the_default_and_the_presets() {
    let cases: [(&str, Breakage); 7] = [
        ("tool missing", |fixture| fixture.remove_tool()),
        ("command fails", |fixture| {
            fixture.fail("status", "cannot connect to nitropied")
        }),
        ("answer is not JSON", |fixture| {
            fixture.set("status.json", "not json")
        }),
        ("no connected output", |fixture| {
            fixture.set(
                "status.json",
                r#"{"device": null, "problem": "no display output is connected"}"#,
            )
        }),
        ("validModes missing", |fixture| {
            fixture.set("status.json", r#"{"device": {"output": {}}}"#)
        }),
        ("mode without id", |fixture| {
            fixture.set("status.json", r#"{"device": {"validModes": [{}]}}"#)
        }),
        ("validModes is not a list", |fixture| {
            fixture.set("status.json", r#"{"device": {"validModes": "x"}}"#)
        }),
    ];
    for (label, break_daemon) in cases {
        let fixture = fixture("display-options-down");
        break_daemon(&fixture);
        let document = options_rows(&fixture);
        assert_eq!(
            choices(display_row(&document)),
            default_and_presets(),
            "{label}"
        );
    }
}

#[test]
fn a_template_without_a_display_section_has_no_display_row_and_no_service_call() {
    let fixture = fixture("display-optout");
    fixture.scratch.mutate(TEMPLATE, |template| {
        template
            .as_object_mut()
            .expect("template")
            .remove("display");
    });
    let document = success(command(&fixture, &["options", "--system", "n64"]));
    let paths: Vec<&str> = document
        .get("rows")
        .and_then(Json::as_array)
        .expect("rows")
        .iter()
        .filter_map(|row| row.get("path").and_then(Json::as_str))
        .collect();
    assert!(!paths.contains(&"display"), "{paths:?}");
    assert!(fixture.calls().is_empty());
}

fn validation(fixture: &Fixture, selection: &str) -> Json {
    let config = write_config(fixture, selection);
    let document = success(command(
        fixture,
        &["validate", "--system", "n64", "--config", &config],
    ));
    schema::validate_schema("validate-result", &document).expect("validate schema");
    document
}

#[test]
fn syntactically_valid_preferences_are_compatible_even_when_the_display_lacks_the_mode() {
    let fixture = fixture("display-validate-ok");
    for value in [
        "default",
        "max:1280x720",
        "1280x720@60",
        "3840x2160@30",
        "1920x1080@50",
    ] {
        let document = validation(&fixture, &format!(r#"{{"display": "{value}"}}"#));
        assert_eq!(
            document.get("status").and_then(Json::as_str),
            Some("compatible"),
            "{value}: {}",
            document.to_compact_string()
        );
    }
    assert!(
        fixture.calls().is_empty(),
        "validation never asks the display service"
    );
}

#[test]
fn malformed_preferences_are_value_not_allowed_with_a_reset_to_the_default() {
    let fixture = fixture("display-validate-bad");
    for value in [
        "fast",
        "1920x1080",
        "max:0x720",
        "",
        "HDMI-A-1",
        "1920x1080@60.0",
        "1920x1080@60.00",
        "1920x1080@59.94",
        "1920x1080@50i",
        "1920x1080@50.00i",
        "1920x1080@0",
        "1920x1080@060",
    ] {
        let document = validation(&fixture, &format!(r#"{{"display": "{value}"}}"#));
        assert_eq!(
            document.get("status").and_then(Json::as_str),
            Some("incompatible"),
            "{value:?}"
        );
        let problems = document
            .get("problems")
            .and_then(Json::as_array)
            .expect("problems");
        assert_eq!(problems.len(), 1, "{value:?}");
        assert_eq!(
            problems[0].get("path").and_then(Json::as_str),
            Some("display")
        );
        assert_eq!(
            problems[0].get("kind").and_then(Json::as_str),
            Some("value-not-allowed")
        );
        assert_eq!(
            problems[0].get("fix"),
            Some(&parse(r#"{"kind": "reset", "to": "default"}"#).unwrap()),
            "{value:?}"
        );
    }
    let null = validation(&fixture, r#"{"display": null}"#);
    let problem = &null
        .get("problems")
        .and_then(Json::as_array)
        .expect("problems")[0];
    assert_eq!(
        problem.get("kind").and_then(Json::as_str),
        Some("value-not-allowed")
    );
    assert_eq!(problem.get("path").and_then(Json::as_str), Some("display"));
}

#[test]
fn repair_drops_an_invalid_preference_and_keeps_a_valid_one() {
    let fixture = fixture("display-repair");
    fixture.display_section(r#"{"accept": "any", "default": "max:1280x720"}"#);
    let config = write_config(&fixture, r#"{"display": "fast"}"#);
    let repaired = success(command(
        &fixture,
        &["repair", "--system", "n64", "--config", &config],
    ));
    assert_eq!(
        repaired
            .get("selection")
            .and_then(|selection| selection.get("display")),
        None,
        "the sparse selection falls back to the template default"
    );
    let validated = validation(&fixture, r#"{}"#);
    assert_eq!(
        validated.get("status").and_then(Json::as_str),
        Some("compatible")
    );
    let config = write_config(&fixture, r#"{"display": "3840x2160@30"}"#);
    let kept = success(command(
        &fixture,
        &["repair", "--system", "n64", "--config", &config],
    ));
    assert_eq!(
        kept.get("selection")
            .and_then(|selection| selection.get("display"))
            .and_then(Json::as_str),
        Some("3840x2160@30")
    );
}

fn load_error(fixture: &Fixture) -> String {
    match Root::load(fixture.scratch.path()) {
        Err(DocumentError::InvalidDocument { message, .. }) => message,
        Err(other) => other.to_string(),
        Ok(_) => panic!("the template must be refused"),
    }
}

#[test]
fn malformed_display_sections_are_refused_when_the_root_loads() {
    let cases = [
        (r#"{"default": "default"}"#, "accept"),
        (r#"{"accept": "any"}"#, "default"),
        (r#"{"accept": "all", "default": "default"}"#, "accept"),
        (r#"{"accept": [], "default": "default"}"#, "accept"),
        (
            r#"{"accept": ["1920"], "default": "default"}"#,
            "display.accept",
        ),
        (r#"{"accept": "any", "default": "fast"}"#, "display.default"),
        (
            r#"{"accept": "any", "default": "1920x1080@60.00"}"#,
            "display.default",
        ),
        (
            r#"{"accept": "any", "default": "default", "presets": [{"value": "1920x1080@50i", "label": "x"}]}"#,
            "display.presets",
        ),
        (
            r#"{"accept": "any", "default": "default", "extra": 1}"#,
            "extra",
        ),
        (
            r#"{"accept": "any", "default": "default", "presets": [{"value": "max:0x720", "label": "x"}]}"#,
            "display.presets",
        ),
        (
            r#"{"accept": "any", "default": "default", "presets": [{"value": "default", "label": "x"}]}"#,
            "non-default",
        ),
        (
            r#"{"accept": "any", "default": "default", "presets": [{"value": "max:1280x720"}]}"#,
            "label",
        ),
        (r#""any""#, "display"),
    ];
    for (section, needle) in cases {
        let fixture = fixture("display-schema");
        fixture.display_section(section);
        let message = load_error(&fixture);
        assert!(message.contains(needle), "{section}: {message}");
    }
}

fn preset_with(display: &str) -> Preset {
    let text = format!(
        r#"{{"schema": "nitropod.preset", "version": 1,
            "uuid": "11111111-2222-5333-8444-555555555555", "name": "candidate",
            "origin": "user", "template": "n64-mupen64plus-standalone",
            "selection": {{"display": "{display}"}}}}"#
    );
    Preset::from_json(&parse(&text).expect("preset json")).expect("preset")
}

fn launch_config(root: &Root, display: &str) -> nitropod::EffectiveConfig {
    evaluate(root, "n64", &preset_with(display))
        .expect("evaluate")
        .config
}

#[test]
fn launch_passes_the_resolved_display_to_the_handlers_through_the_effective_config() {
    let fixture = fixture("display-launch");
    let root = fixture.root();
    let template = root
        .template("n64-mupen64plus-standalone")
        .expect("template");
    let config = launch_config(&root, "max:1280x720");
    assert!(config.display.is_none());
    let (config, note) = resolve_launch_display(&root, template, config);
    assert_eq!(note, None);
    let resolved = config.display.expect("resolved display");
    assert_eq!(
        resolved.output,
        DisplayOutput {
            name: "HDMI-A-1".into(),
            card: "/dev/dri/card1".into(),
            index: 0
        }
    );
    assert_eq!(
        resolved.mode,
        DisplayMode {
            id: "1280x720@50".into(),
            width: 1280,
            height: 720,
            refresh_hz: 50,
            refresh_milli_hz: 49950,
            interlaced: false
        }
    );
    assert_eq!(resolved.reason, "max");
    assert_eq!(
        fixture.calls(),
        vec!["display resolve --prefer max:1280x720 --accept 1920x1080,1280x720 --json"]
    );
}

#[test]
fn launch_without_a_display_section_never_calls_the_service() {
    let fixture = fixture("display-launch-optout");
    fixture.scratch.mutate(TEMPLATE, |template| {
        template
            .as_object_mut()
            .expect("template")
            .remove("display");
    });
    let root = fixture.root();
    let template = root
        .template("n64-mupen64plus-standalone")
        .expect("template");
    let config = evaluate(
        &root,
        "n64",
        &Preset::from_json(
            &parse(
                &fs::read_to_string(
                    fixture
                        .scratch
                        .path()
                        .join("presets/n64/0f1e2d3c-4b5a-5c6d-8e7f-000000000005.json"),
                )
                .unwrap(),
            )
            .unwrap(),
        )
        .unwrap(),
    )
    .unwrap()
    .config;
    let (config, note) = resolve_launch_display(&root, template, config);
    assert_eq!((config.display, note), (None, None));
    assert!(fixture.calls().is_empty());
}

#[test]
fn launch_uses_the_template_default_and_accept_any() {
    let fixture = fixture("display-launch-default");
    fixture.display_section(r#"{"accept": "any", "default": "max:1920x1080"}"#);
    let root = fixture.root();
    let template = root
        .template("n64-mupen64plus-standalone")
        .expect("template");
    let config = evaluate(&root, "n64", &preset_without_display())
        .unwrap()
        .config;
    let (_, note) = resolve_launch_display(&root, template, config);
    assert_eq!(note, None);
    assert_eq!(
        fixture.calls(),
        vec!["display resolve --prefer max:1920x1080 --accept any --json"]
    );
}

fn preset_without_display() -> Preset {
    let text = r#"{"schema": "nitropod.preset", "version": 1,
        "uuid": "11111111-2222-5333-8444-555555555555", "name": "candidate",
        "origin": "user", "template": "n64-mupen64plus-standalone", "selection": {}}"#;
    Preset::from_json(&parse(text).unwrap()).unwrap()
}

#[test]
fn launch_reports_why_the_display_could_not_be_resolved() {
    let cases: [(&str, Breakage, &str); 8] = [
        (
            "tool missing",
            |fixture| fixture.remove_tool(),
            "the display tool is unavailable",
        ),
        (
            "command fails",
            |fixture| fixture.fail("resolve", "no display output is connected"),
            "no display output is connected",
        ),
        (
            "not JSON",
            |fixture| fixture.set("resolve.json", "oops"),
            "not JSON",
        ),
        (
            "no mode",
            |fixture| {
                fixture.set(
                    "resolve.json",
                    r#"{"output": {"name": "a", "card": "b", "index": 0}}"#,
                )
            },
            "has no \"mode\"",
        ),
        (
            "negative index",
            |fixture| {
                fixture.set(
                    "resolve.json",
                    &RESOLVE.replace("\"index\": 0", "\"index\": -1"),
                )
            },
            "\"index\" is not a number",
        ),
        (
            "refreshHz is missing",
            |fixture| fixture.set("resolve.json", &RESOLVE.replace("\"refreshHz\": 50, ", "")),
            "has no \"refreshHz\"",
        ),
        (
            "refreshHz is not a number",
            |fixture| {
                fixture.set(
                    "resolve.json",
                    &RESOLVE.replace("\"refreshHz\": 50", "\"refreshHz\": \"50\""),
                )
            },
            "\"refreshHz\" is not a number",
        ),
        (
            "interlaced is not a boolean",
            |fixture| {
                fixture.set(
                    "resolve.json",
                    &RESOLVE.replace("\"interlaced\": false", "\"interlaced\": \"no\""),
                )
            },
            "\"interlaced\" is not a boolean",
        ),
    ];
    for (label, break_daemon, needle) in cases {
        let fixture = fixture("display-launch-down");
        break_daemon(&fixture);
        let root = fixture.root();
        let template = root
            .template("n64-mupen64plus-standalone")
            .expect("template");
        let (config, note) =
            resolve_launch_display(&root, template, launch_config(&root, "default"));
        assert_eq!(config.display, None, "{label}");
        let note = note.unwrap_or_else(|| panic!("{label}: a note is required"));
        assert!(note.contains(needle), "{label}: {note}");
    }
}

fn run_game(fixture: &Fixture) -> Output {
    let content = fixture.scratch.path().join("game.z64");
    fs::write(&content, b"rom").expect("write content");
    let config = write_config(fixture, r#"{"display": "max:1280x720"}"#);
    command(
        fixture,
        &[
            "run",
            "--system",
            "n64",
            "--config",
            &config,
            "--",
            &content.to_string_lossy(),
        ],
    )
}

#[test]
fn run_launches_without_display_settings_and_says_so_when_the_daemon_is_down() {
    let fixture = fixture("display-run-down");
    fixture.fail("resolve", "cannot connect to nitropied");
    let output = run_game(&fixture);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        stderr.trim(),
        "nitropod: display settings are not applied: cannot connect to nitropied"
    );
    assert!(
        fixture.scratch.path().join("emulator.record").exists(),
        "the emulator must still launch"
    );
}

#[test]
fn run_is_silent_and_launches_when_the_display_resolves() {
    let fixture = fixture("display-run-up");
    let output = run_game(&fixture);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        output.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(fixture.scratch.path().join("emulator.record").exists());
    assert_eq!(
        fixture.calls(),
        vec!["display resolve --prefer max:1280x720 --accept 1920x1080,1280x720 --json"]
    );
}

const SECTION: &str = r#"{"accept": ["1280x720"], "default": "max:1280x720"}"#;

fn with_display(document: &str, section: &str) -> Json {
    let mut value = parse(document).expect("template json");
    value.insert("display", parse(section).expect("display json"));
    value
}

fn declared(decl: Option<DisplayDecl>) -> String {
    decl.expect("the section is parsed").default
}

#[test]
fn every_template_kind_parses_the_display_section_and_refuses_a_bad_one() {
    let retroarch = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/root/templates/nes/retroarch.json"),
    )
    .expect("retroarch fixture");
    let generic = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/root/templates/n64/mupen64plus-standalone.json"),
    )
    .expect("generic fixture");
    let ioquake3 = r#"{"schema": "nitropod.ioquake3.template", "version": 1, "id": "q3",
        "system": "quake3", "executable": "ioquake3@1.0", "saveDir": "~/saves/q3",
        "options": {}, "rules": []}"#;
    let yquake2 = r#"{"schema": "nitropod.yquake2.template", "version": 1, "id": "q2",
        "system": "quake2", "executables": {"baseq2": "yquake2@1.0"},
        "defaultExtension": "baseq2", "saveDir": "~/saves/q2", "options": {}, "rules": []}"#;
    let bad = r#"{"accept": "any", "default": "fast"}"#;

    assert_eq!(
        declared(
            RetroarchTemplate::from_json(&with_display(&retroarch, SECTION))
                .unwrap()
                .display
        ),
        "max:1280x720"
    );
    assert_eq!(
        declared(
            GenericTemplate::from_json(&with_display(&generic, SECTION))
                .unwrap()
                .display
        ),
        "max:1280x720"
    );
    assert_eq!(
        declared(
            Ioquake3Template::from_json(&with_display(ioquake3, SECTION))
                .unwrap()
                .display
        ),
        "max:1280x720"
    );
    assert_eq!(
        declared(
            Yquake2Template::from_json(&with_display(yquake2, SECTION))
                .unwrap()
                .display
        ),
        "max:1280x720"
    );

    let plain = |text: &str| parse(text).expect("template json");
    assert!(RetroarchTemplate::from_json(&plain(&retroarch))
        .unwrap()
        .display
        .is_none());
    assert!(Ioquake3Template::from_json(&plain(ioquake3))
        .unwrap()
        .display
        .is_none());
    assert!(Yquake2Template::from_json(&plain(yquake2))
        .unwrap()
        .display
        .is_none());

    assert!(RetroarchTemplate::from_json(&with_display(&retroarch, bad)).is_err());
    assert!(GenericTemplate::from_json(&with_display(&generic, bad)).is_err());
    assert!(Ioquake3Template::from_json(&with_display(ioquake3, bad)).is_err());
    assert!(Yquake2Template::from_json(&with_display(yquake2, bad)).is_err());
}

#[test]
fn the_template_schemas_accept_a_display_section_and_reject_unknown_keys() {
    let ioquake3 = r#"{"schema": "nitropod.ioquake3.template", "version": 1, "id": "q3",
        "system": "quake3", "executable": "ioquake3@1.0", "saveDir": "~/saves/q3",
        "options": {}, "rules": []}"#;
    schema::validate_schema("ioquake3-template", &with_display(ioquake3, SECTION))
        .expect("a display section is valid");
    for section in [
        r#"{"accept": "any", "default": "default", "extra": 1}"#,
        r#"{"accept": "any"}"#,
        r#"{"accept": [], "default": "default"}"#,
        r#"{"accept": "any", "default": "default", "presets": [{"value": "max:1x1"}]}"#,
    ] {
        assert!(
            schema::validate_schema("ioquake3-template", &with_display(ioquake3, section)).is_err(),
            "{section}"
        );
    }
}
