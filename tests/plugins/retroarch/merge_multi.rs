//! Multi-input core-options merge tests.

use crate::core_options_support;
use crate::merge_cli_support;
use crate::support;

use nitropod::json::Json;

use core_options_support::{
    assert_merge_error_all, core_options, core_options_with, manual_add_json, merge_error_all,
    option_json, spec,
};
use merge_cli_support::{error_document, run_binary, success_document};
use support::TempRoot;

use nitropod::merge_core;

const TWO_VALUES: &str = r#"[{"value":"off","label":null},{"value":"on","label":null}]"#;
const THREE_VALUES: &str =
    r#"[{"value":"off","label":null},{"value":"on","label":null},{"value":"auto","label":null}]"#;

fn options_doc(keys: &[(&str, &str)]) -> Json {
    let items: Vec<String> = keys
        .iter()
        .map(|(key, values)| option_json(key, Some("off"), values))
        .collect();
    core_options(&format!("[{}]", items.join(",")))
}

fn merged_keys(document: &Json) -> Vec<String> {
    document
        .get("options")
        .and_then(Json::as_array)
        .expect("options")
        .iter()
        .map(|option| {
            option
                .get("key")
                .and_then(Json::as_str)
                .expect("key")
                .to_string()
        })
        .collect()
}

#[test]
fn merge_core_unions_inputs_in_order_and_accepts_identical_duplicates() {
    let first = options_doc(&[("alpha", TWO_VALUES), ("shared", TWO_VALUES)]);
    let second = options_doc(&[("shared", TWO_VALUES), ("omega", TWO_VALUES)]);

    let document = merge_core(&spec("[]", "{}"), &[first, second]).expect("merge");

    assert_eq!(merged_keys(&document), ["alpha", "shared", "omega"]);
}

#[test]
fn merge_core_rejects_options_defined_differently_and_names_key_and_inputs() {
    let first = options_doc(&[("alpha", TWO_VALUES), ("shared", TWO_VALUES)]);
    let middle = options_doc(&[("alpha", TWO_VALUES)]);
    let last = options_doc(&[("shared", THREE_VALUES)]);

    assert_merge_error_all(
        &spec("[]", "{}"),
        &[first, middle, last],
        "conflicting_option",
        &["option", "\"shared\"", "inputs 1 and 3"],
    );
}

#[test]
fn merge_core_unions_categories_and_rejects_conflicting_category_keys() {
    let video = r#"[{"key":"video","desc":"Video","info":null}]"#;
    let other_video = r#"[{"key":"video","desc":"Display","info":null}]"#;
    let audio = r#"[{"key":"audio","desc":"Audio","info":null}]"#;
    let option = format!("[{}]", option_json("alpha", Some("off"), TWO_VALUES));
    let first = core_options_with("none", "none", video, &option);
    let same = core_options_with("none", "none", video, "[]");
    let extra = core_options_with("none", "none", audio, "[]");
    let different = core_options_with("none", "none", other_video, "[]");

    merge_core(
        &spec("[]", "{}"),
        &[first.clone(), same.clone(), extra.clone()],
    )
    .expect("identical and distinct categories merge");
    assert_merge_error_all(
        &spec("[]", "{}"),
        &[first, extra, different],
        "conflicting_option",
        &["category", "\"video\"", "inputs 1 and 3"],
    );
}

#[test]
fn merge_core_resolves_option_categories_declared_by_another_input() {
    let categories = r#"[{"key":"video","desc":"Video","info":null}]"#;
    let categorized = r#"[{"key":"alpha","desc":"Alpha","descCategorized":null,"info":null,"infoCategorized":null,"categoryKey":"video","default":"off","values":[{"value":"off","label":null}]}]"#;
    let declaring = core_options_with("none", "none", categories, "[]");
    let using = core_options_with("none", "none", "[]", categorized);

    let document = merge_core(&spec("[]", "{}"), &[declaring, using]).expect("merge");

    let category = document
        .get("options")
        .and_then(Json::as_array)
        .and_then(|options| options[0].get("metadata"))
        .and_then(|metadata| metadata.get("category"))
        .and_then(Json::as_str);
    assert_eq!(category, Some("Video"));
}

#[test]
fn merge_core_evaluates_stale_patch_against_the_union() {
    let first = options_doc(&[("alpha", TWO_VALUES)]);
    let second = options_doc(&[("omega", TWO_VALUES)]);
    let patch_second = r#"{"omega": {"default": "on"}}"#;
    let patch_missing = r#"{"ghost": {"default": "on"}}"#;

    merge_core(&spec("[]", patch_second), &[first.clone(), second.clone()])
        .expect("patch of an option from the second input");
    assert_merge_error_all(
        &spec("[]", patch_missing),
        &[first, second],
        "stale_patch",
        &["ghost"],
    );
}

#[test]
fn merge_core_evaluates_redundant_add_against_the_union() {
    let first = options_doc(&[("alpha", TWO_VALUES)]);
    let second = options_doc(&[("omega", TWO_VALUES)]);
    let add = format!("[{}]", manual_add_json("omega", "off"));
    let fresh = format!("[{}]", manual_add_json("fresh", "off"));

    merge_core(&spec(&fresh, "{}"), &[first.clone(), second.clone()]).expect("fresh add");
    assert_merge_error_all(
        &spec(&add, "{}"),
        &[first, second],
        "redundant_add",
        &["omega"],
    );
}

#[test]
fn merge_core_evaluates_redundant_patch_value_against_the_union() {
    let first = options_doc(&[("alpha", TWO_VALUES)]);
    let second = options_doc(&[("omega", TWO_VALUES)]);
    let redundant = r#"{"omega": {"addValues": ["on"]}}"#;
    let novel = r#"{"omega": {"addValues": ["auto"]}}"#;

    merge_core(&spec("[]", novel), &[first.clone(), second.clone()]).expect("novel value");
    assert_merge_error_all(
        &spec("[]", redundant),
        &[first, second],
        "redundant_patch_value",
        &["omega", "on"],
    );
}

#[test]
fn merge_core_rejects_unsupported_extraction_and_malformed_metadata() {
    let good = options_doc(&[("alpha", TWO_VALUES)]);
    let mut manual = good.clone();
    let mut metadata = Json::object();
    metadata.insert("extraction", Json::String("manual".to_string()));
    manual.insert("metadata", metadata);
    let mut numeric = good.clone();
    let mut metadata = Json::object();
    metadata.insert("extraction", Json::String("probe".to_string()));
    metadata.insert("phase", Json::Number(1));
    numeric.insert("metadata", metadata);
    let mut missing = good.clone();
    missing.insert("metadata", Json::object());

    let error = merge_error_all(&spec("[]", "{}"), &[good.clone(), manual]);
    assert_eq!(error.code(), "invalid_document");
    assert!(
        error.message().contains("extraction"),
        "{}",
        error.message()
    );
    assert!(error.message().contains("manual"), "{}", error.message());
    for bad in [numeric, missing] {
        let error = merge_error_all(&spec("[]", "{}"), &[good.clone(), bad]);
        assert_eq!(error.code(), "invalid_document");
        assert!(
            error.message().contains("schema violation"),
            "{}",
            error.message()
        );
    }
}

#[test]
fn merge_core_cli_merges_several_files_and_reports_conflicts_with_the_later_path() {
    let scratch = TempRoot::from_fixture("merge-cli-multi");
    let spec_doc = spec("[]", "{}");
    let first = options_doc(&[("alpha", TWO_VALUES), ("shared", TWO_VALUES)]);
    let second = options_doc(&[("shared", TWO_VALUES), ("omega", TWO_VALUES)]);
    let conflicting = options_doc(&[("shared", THREE_VALUES)]);
    scratch.write_json("multi/spec.json", &spec_doc);
    scratch.write_json("multi/first.json", &first);
    scratch.write_json("multi/second.json", &second);
    scratch.write_json("multi/conflict.json", &conflicting);
    let path = |name: &str| scratch.path().join("multi").join(name);
    let arg = |name: &str| path(name).display().to_string();

    let args = vec![
        "retroarch".to_string(),
        "merge-core".to_string(),
        arg("spec.json"),
        arg("first.json"),
        arg("second.json"),
    ];
    let document = success_document(run_binary(&scratch, &args));
    assert_eq!(merged_keys(&document), ["alpha", "shared", "omega"]);

    let args = vec![
        "retroarch".to_string(),
        "merge-core".to_string(),
        arg("spec.json"),
        arg("first.json"),
        arg("second.json"),
        arg("conflict.json"),
    ];
    let error = error_document(run_binary(&scratch, &args));
    assert_eq!(
        error.get("code").and_then(Json::as_str),
        Some("conflicting_option")
    );
    assert_eq!(
        error.get("path").and_then(Json::as_str),
        Some(arg("conflict.json").as_str())
    );
}
