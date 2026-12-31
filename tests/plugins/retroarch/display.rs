//! The RetroArch keys that put a launch on the resolved display.

use super::retroarch::{configure_distribution, make_content, setup_n64_retroarch};
use crate::support::TempRoot;

use nitropod::json::parse;
use nitropod::{
    evaluate, handler_for, DisplayMode, DisplayOutput, EffectiveConfig, Preset, ResolvedDisplay,
    Root,
};

use std::collections::BTreeMap;
use std::fs;

const DISPLAY_KEYS: [&str; 5] = [
    "video_fullscreen",
    "video_fullscreen_x",
    "video_fullscreen_y",
    "video_refresh_rate",
    "video_monitor_index",
];

fn resolved(index: u32, width: u32, height: u32, hz: u32) -> ResolvedDisplay {
    ResolvedDisplay {
        output: DisplayOutput {
            name: format!("HDMI-A-{}", index + 1),
            card: "/dev/dri/card1".into(),
            index,
        },
        mode: DisplayMode {
            id: format!("{width}x{height}@{hz}"),
            width,
            height,
            refresh_hz: hz,
            refresh_milli_hz: hz * 1000 - 50,
            interlaced: false,
        },
        reason: "max".into(),
    }
}

fn config_for(root: &Root, driver: &str, display: Option<ResolvedDisplay>) -> EffectiveConfig {
    let text = format!(
        r#"{{"schema": "nitropod.preset", "version": 1,
            "uuid": "11111111-2222-5333-8444-555555555555", "name": "candidate",
            "origin": "user", "template": "n64-retroarch",
            "selection": {{"core": "mupen64plus-next@latest",
                           "config.video_driver": "{driver}"}}}}"#
    );
    let preset = Preset::from_json(&parse(&text).expect("preset json")).expect("preset");
    let mut config = evaluate(root, "n64", &preset).expect("evaluate").config;
    config.display = display;
    config
}

/// The `retroarch.cfg` of a composed launch, as key/value lines in file order.
fn compose_lines(
    scratch: &TempRoot,
    driver: &str,
    display: Option<ResolvedDisplay>,
) -> Vec<(String, String)> {
    let root = Root::load(scratch.path()).expect("load root");
    let config = config_for(&root, driver, display);
    let (_, content) = make_content(scratch, "test.z64");
    let launch_dir = scratch.path().join("planned-launch");
    let template = root.template("n64-retroarch").expect("template");
    let plan = handler_for(template)
        .compose(&root, template, &config, &content, &launch_dir)
        .expect("compose");
    let file = plan
        .files
        .iter()
        .find(|file| file.path == launch_dir.join("retroarch.cfg"))
        .expect("retroarch.cfg");
    String::from_utf8(file.content.clone())
        .expect("utf8")
        .lines()
        .filter_map(|line| line.split_once(" = "))
        .map(|(key, value)| (key.to_string(), value.trim_matches('"').to_string()))
        .collect()
}

fn values(lines: &[(String, String)], key: &str) -> Vec<String> {
    lines
        .iter()
        .filter(|(name, _)| name == key)
        .map(|(_, value)| value.clone())
        .collect()
}

fn scratch(label: &str) -> TempRoot {
    let scratch = TempRoot::from_fixture(label);
    let (_, base_config) = configure_distribution(&scratch);
    let mut base = fs::read_to_string(&base_config).expect("read base config");
    base.push_str("video_windowed_fullscreen = \"true\"\n");
    fs::write(&base_config, base).expect("write base config");
    setup_n64_retroarch(&scratch);
    scratch
}

#[test]
fn the_resolved_display_is_written_as_explicit_keys_for_both_video_drivers() {
    for driver in ["vulkan", "gl"] {
        let scratch = scratch(&format!("retroarch-display-{driver}"));
        let lines = compose_lines(&scratch, driver, Some(resolved(0, 1280, 720, 50)));
        assert_eq!(values(&lines, "video_driver"), [driver]);
        let expected = [
            ("video_fullscreen", "true"),
            ("video_fullscreen_x", "1280"),
            ("video_fullscreen_y", "720"),
            ("video_refresh_rate", "50"),
            ("video_monitor_index", "1"),
        ];
        for (key, value) in expected {
            assert_eq!(values(&lines, key), [value], "{driver} {key}");
        }
    }
}

#[test]
fn the_monitor_index_is_one_based() {
    let scratch = scratch("retroarch-display-index");
    for (index, expected) in [(0, "1"), (1, "2"), (2, "3")] {
        let lines = compose_lines(&scratch, "gl", Some(resolved(index, 1920, 1080, 60)));
        assert_eq!(values(&lines, "video_monitor_index"), [expected], "{index}");
    }
}

#[test]
fn windowed_fullscreen_is_left_as_the_base_config_has_it() {
    let scratch = scratch("retroarch-display-windowed");
    let with = compose_lines(&scratch, "gl", Some(resolved(0, 1280, 720, 50)));
    let without = compose_lines(&scratch, "gl", None);
    assert_eq!(values(&with, "video_windowed_fullscreen"), ["true"]);
    assert_eq!(values(&without, "video_windowed_fullscreen"), ["true"]);
}

#[test]
fn without_a_resolved_display_no_display_key_is_written() {
    let scratch = scratch("retroarch-display-none");
    let lines = compose_lines(&scratch, "vulkan", None);
    for key in DISPLAY_KEYS {
        assert!(values(&lines, key).is_empty(), "{key}");
    }
    let with = compose_lines(&scratch, "vulkan", Some(resolved(0, 1280, 720, 50)));
    let strip = |lines: &[(String, String)]| -> BTreeMap<String, Vec<String>> {
        let mut map: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (key, value) in lines
            .iter()
            .filter(|(key, _)| !DISPLAY_KEYS.contains(&key.as_str()))
        {
            map.entry(key.clone()).or_default().push(value.clone());
        }
        map
    };
    assert_eq!(strip(&with), strip(&lines), "only the display keys differ");
}
