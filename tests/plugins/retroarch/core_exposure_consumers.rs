//! Evaluation, rows, launch writer and repair for exposeAll and template defaults.

use crate::retroarch::{configure_distribution, make_content};
use crate::support;
use crate::support_json;
use crate::template_support;

use nitropod::json::{parse, Json};
use nitropod::{
    evaluate, handler_for, options_document, repair_preset, validate_preset, Fix, Preset, Root,
    SelectionValue,
};

use support::TempRoot;
use support_json::{array_mut, field_mut, object_mut};
use template_support::{set_per_core_fceumm, set_per_core_fceumm_exposure, FCEUMM_CORE};

const PRESET_PATH: &str = "presets/nes/0f1e2d3c-4b5a-5c6d-8e7f-000000000001.json";
const PRESET_ID: &str = "0f1e2d3c-4b5a-5c6d-8e7f-000000000001";
const GENIE: &str = "fceumm_game_genie";
const OPT_A: &str = "coreOptions.fceumm.opt_a";
const OPT_B: &str = "coreOptions.fceumm.opt_b";
const OPT_C: &str = "coreOptions.fceumm.opt_c";

fn extra_options() -> Vec<Json> {
    let options = parse(
        r#"[
          {"key": "opt_a", "origin": "probe", "type": {"enum": ["off", "on"]}, "default": "off",
           "metadata": {"label": "Option A", "category": "Video", "valueLabels": {"on": "Enabled"}}},
          {"key": "opt_b", "origin": "probe", "type": {"enum": ["low", "high"]}, "default": "low",
           "metadata": {"label": "Option B"}},
          {"key": "opt_c", "origin": "probe", "type": {"enum": ["red", "green", "blue"]}, "default": "red",
           "metadata": {"label": "Option C"}},
          {"key": "pinned", "origin": "probe", "type": {"enum": ["off", "on"]}, "default": "off",
           "metadata": {"label": "Pinned"}},
          {"key": "helper", "origin": "manual", "type": {"enum": ["off", "on"]}, "default": "off",
           "metadata": {"label": "Helper"}, "apply": {}}
        ]"#,
    )
    .expect("extra options");
    match options {
        Json::Array(items) => items,
        _ => panic!("options must be an array"),
    }
}

fn exposure_root(label: &str) -> TempRoot {
    let scratch = TempRoot::from_fixture(label);
    configure_distribution(&scratch);
    scratch.mutate(FCEUMM_CORE, |document| {
        array_mut(field_mut(document, "options")).extend(extra_options());
    });
    set_per_core_fceumm(&scratch, &[GENIE], &[("pinned", "on")]);
    set_per_core_fceumm_exposure(&scratch, true, &[("opt_b", "low"), ("opt_c", "blue")]);
    scratch
}

fn set_selection(scratch: &TempRoot, entries: &[(&str, &str)]) {
    scratch.mutate(PRESET_PATH, |document| {
        let selection = field_mut(document, "selection");
        for (path, value) in entries {
            object_mut(selection).insert((*path).to_string(), Json::String((*value).to_string()));
        }
    });
}

fn core_options_text(scratch: &TempRoot) -> String {
    let (_, content) = make_content(scratch, "game.nes");
    let launch_dir = scratch.path().join("planned-launch");
    let root = Root::load(scratch.path()).expect("load root");
    let preset = root.presets.get(PRESET_ID).expect("nes preset");
    let evaluation = evaluate(&root, "nes", preset).expect("evaluate");
    let template = root.template("nes-retroarch").expect("template");
    let plan = handler_for(template)
        .compose(&root, template, &evaluation.config, &content, &launch_dir)
        .expect("compose");
    let file = plan
        .files
        .iter()
        .find(|file| file.path == launch_dir.join("core_options.cfg"))
        .expect("core_options.cfg");
    String::from_utf8(file.content.clone()).expect("utf8")
}

fn lines(text: &str) -> Vec<&str> {
    text.lines().collect()
}

fn load_preset(root: &Root) -> Preset {
    root.presets.get(PRESET_ID).expect("preset").clone()
}

#[test]
fn untouched_preset_writes_fixed_explicit_and_template_default_keys_only() {
    let scratch = exposure_root("exposure-write-untouched");

    let text = core_options_text(&scratch);

    let mut written = lines(&text);
    written.sort_unstable();
    assert_eq!(
        written,
        [
            "fceumm_game_genie = \"disabled\"",
            "opt_b = \"low\"",
            "opt_c = \"blue\"",
            "pinned = \"on\"",
        ]
    );
}

#[test]
fn changed_implicit_option_is_written_and_untouched_ones_are_not() {
    let scratch = exposure_root("exposure-write-changed");
    set_selection(&scratch, &[(OPT_A, "on")]);

    let text = core_options_text(&scratch);

    assert!(lines(&text).contains(&"opt_a = \"on\""), "{}", text);
    assert!(!text.contains("helper"), "{}", text);
}

#[test]
fn template_defaulted_implicit_option_is_written_even_at_the_catalog_default() {
    let scratch = exposure_root("exposure-write-template-default");
    set_selection(&scratch, &[(OPT_C, "red")]);

    let text = core_options_text(&scratch);

    assert!(lines(&text).contains(&"opt_c = \"red\""), "{}", text);
}

#[test]
fn implicit_option_back_at_the_catalog_default_without_template_default_is_not_written() {
    let scratch = exposure_root("exposure-write-implicit-default");
    set_selection(&scratch, &[(OPT_A, "off")]);

    let text = core_options_text(&scratch);

    assert!(!text.contains("opt_a"), "{}", text);
}

#[test]
fn evaluation_accepts_in_enum_implicit_values_and_flags_out_of_enum_ones() {
    let scratch = exposure_root("exposure-evaluation");
    set_selection(&scratch, &[(OPT_A, "on")]);
    let root = Root::load(scratch.path()).expect("load root");
    let preset = load_preset(&root);

    let report = validate_preset(&root, "nes", &preset).expect("validate");
    assert!(report.problems.is_empty(), "{:?}", report.problems);
    let evaluation = evaluate(&root, "nes", &preset).expect("evaluate");
    assert_eq!(evaluation.config.text(OPT_A), Some("on"));
    assert_eq!(evaluation.config.text(OPT_C), Some("blue"));

    set_selection(&scratch, &[(OPT_A, "bogus"), (OPT_C, "bogus")]);
    let root = Root::load(scratch.path()).expect("reload root");
    let preset = load_preset(&root);
    let report = validate_preset(&root, "nes", &preset).expect("validate invalid");
    let fix = |path: &str| {
        report
            .problems
            .iter()
            .find(|problem| problem.path == path)
            .unwrap_or_else(|| panic!("no problem for {}", path))
            .fix
            .clone()
    };
    assert_eq!(
        fix(OPT_A),
        Some(Fix::Reset {
            default: SelectionValue::Value("off".to_string())
        })
    );
    assert_eq!(
        fix(OPT_C),
        Some(Fix::Reset {
            default: SelectionValue::Value("blue".to_string())
        })
    );
}

#[test]
fn evaluation_rejects_selections_of_options_that_are_not_exposed() {
    let scratch = exposure_root("exposure-unexposed");
    set_selection(&scratch, &[("coreOptions.fceumm.helper", "on")]);
    let root = Root::load(scratch.path()).expect("load root");
    let preset = load_preset(&root);

    let report = validate_preset(&root, "nes", &preset).expect("validate");

    assert!(report
        .problems
        .iter()
        .any(|problem| problem.path == "coreOptions.fceumm.helper"));
}

#[test]
fn repair_resets_out_of_enum_implicit_values_to_the_effective_default() {
    let scratch = exposure_root("exposure-repair");
    set_selection(&scratch, &[(OPT_A, "bogus"), (OPT_C, "bogus")]);
    let root = Root::load(scratch.path()).expect("load root");
    let preset = load_preset(&root);

    let repaired = repair_preset(&root, "nes", &preset).expect("repair");

    assert!(!repaired.selection.contains_key(OPT_A));
    assert!(!repaired.selection.contains_key(OPT_C));
    assert!(repaired.validation.problems.is_empty());
    let evaluation = evaluate(&root, "nes", &repaired.preset).expect("evaluate repaired");
    assert_eq!(evaluation.config.text(OPT_A), Some("off"));
    assert_eq!(evaluation.config.text(OPT_C), Some("blue"));
}

fn row<'a>(document: &'a Json, path: &str) -> &'a Json {
    let Some(Json::Array(rows)) = document.get("rows") else {
        panic!("rows missing");
    };
    rows.iter()
        .find(|row| row.get("path").and_then(Json::as_str) == Some(path))
        .unwrap_or_else(|| panic!("no row for {}", path))
}

fn string_array(items: &[&str]) -> Json {
    Json::Array(
        items
            .iter()
            .map(|item| Json::String((*item).to_string()))
            .collect(),
    )
}

#[test]
fn rows_list_implicit_options_in_resolver_order_with_catalog_metadata_and_effective_defaults() {
    let scratch = exposure_root("exposure-rows");
    let root = Root::load(scratch.path()).expect("load root");

    let options = options_document(&root, "nes", None).expect("options");

    let Some(Json::Array(rows)) = options.get("rows") else {
        panic!("rows missing");
    };
    let core_paths: Vec<&str> = rows
        .iter()
        .filter_map(|row| row.get("path").and_then(Json::as_str))
        .filter(|path| path.starts_with("coreOptions.fceumm."))
        .collect();
    assert_eq!(
        core_paths,
        ["coreOptions.fceumm.fceumm_game_genie", OPT_A, OPT_B, OPT_C]
    );
    let a = row(&options, OPT_A);
    assert_eq!(a.get("label").and_then(Json::as_str), Some("Option A"));
    assert_eq!(
        a.get("group"),
        Some(&string_array(&["Core Options", "Video"]))
    );
    assert_eq!(a.get("default").and_then(Json::as_str), Some("off"));
    let b = row(&options, OPT_B);
    assert_eq!(b.get("group"), Some(&string_array(&["Core Options"])));
    let c = row(&options, OPT_C);
    assert_eq!(c.get("default").and_then(Json::as_str), Some("blue"));
    assert_eq!(c.get("value").and_then(Json::as_str), Some("blue"));
    assert_eq!(c.get("explicit"), Some(&Json::Bool(false)));
}

fn ordering_root(label: &str) -> TempRoot {
    let scratch = exposure_root(label);
    scratch.mutate(FCEUMM_CORE, |document| {
        let extra = parse(
            r#"{"key": "opt_d", "origin": "probe", "type": {"enum": ["off", "on"]}, "default": "off",
                "metadata": {"label": "Option D"}}"#,
        )
        .expect("opt_d");
        array_mut(field_mut(document, "options")).push(extra);
    });
    set_per_core_fceumm(&scratch, &[GENIE], &[("opt_a", "on"), ("pinned", "on")]);
    set_per_core_fceumm_exposure(
        &scratch,
        true,
        &[("opt_b", "low"), ("opt_c", "blue"), (GENIE, "enabled")],
    );
    scratch
}

#[test]
fn template_default_implicit_option_sorts_between_fixed_keys() {
    let scratch = ordering_root("exposure-order-leading");

    let text = core_options_text(&scratch);

    let written = lines(&text);
    let position = |line: &str| written.iter().position(|entry| *entry == line).expect(line);
    assert!(
        position("opt_a = \"on\"") < position("opt_b = \"low\""),
        "{}",
        text
    );
    assert!(
        position("opt_b = \"low\"") < position("opt_c = \"blue\""),
        "{}",
        text
    );
    assert!(
        position("opt_c = \"blue\"") < position("pinned = \"on\""),
        "{}",
        text
    );
}

#[test]
fn explicit_option_with_template_default_stays_after_the_leading_group() {
    let scratch = ordering_root("exposure-order-explicit");

    let text = core_options_text(&scratch);

    assert_eq!(
        lines(&text),
        [
            "opt_a = \"on\"",
            "opt_b = \"low\"",
            "opt_c = \"blue\"",
            "pinned = \"on\"",
            "fceumm_game_genie = \"enabled\"",
        ],
        "{}",
        text
    );
}

#[test]
fn changed_implicit_option_without_template_default_comes_last_in_catalog_order() {
    let scratch = ordering_root("exposure-order-trailing");
    set_selection(
        &scratch,
        &[
            ("coreOptions.fceumm.opt_d", "on"),
            ("coreOptions.fceumm.helper", "on"),
        ],
    );

    let text = core_options_text(&scratch);

    assert_eq!(
        lines(&text),
        [
            "opt_a = \"on\"",
            "opt_b = \"low\"",
            "opt_c = \"blue\"",
            "pinned = \"on\"",
            "fceumm_game_genie = \"enabled\"",
            "opt_d = \"on\"",
        ],
        "{}",
        text
    );
}
