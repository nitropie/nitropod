//! Probe merge validation and malformed override tests.

use crate::support_json;

use crate::core_options_support;

use nitropod::json::Json;

use core_options_support::{assert_merge_error, core_options, option_json, spec};
use support_json::{array_mut, field_mut, object_mut};

#[test]
fn merge_core_rejects_invalid_probe_schema_keys_and_values() {
    let spec = spec("[]", "{}");
    let valid_values = r#"[{"value":"one","label":null}]"#;
    let valid_probe = core_options(&format!("[{}]", option_json("opt", None, valid_values)));

    let mut wrong_callback = valid_probe.clone();
    wrong_callback.insert("callback", Json::String("BOGUS".to_string()));
    assert_merge_error(
        &spec,
        &wrong_callback,
        "invalid_document",
        &["schema violation", "callback"],
    );

    let mut missing_field = valid_probe.clone();
    let options = array_mut(field_mut(&mut missing_field, "options"));
    object_mut(&mut options[0]).remove("descCategorized");
    assert_merge_error(
        &spec,
        &missing_field,
        "invalid_document",
        &["schema violation", "descCategorized"],
    );

    let empty_key = core_options(&format!("[{}]", option_json("", None, valid_values)));
    assert_merge_error(
        &spec,
        &empty_key,
        "invalid_document",
        &["schema violation", "shorter than 1"],
    );

    let empty_values = core_options(&format!("[{}]", option_json("opt", None, "[]")));
    assert_merge_error(
        &spec,
        &empty_values,
        "invalid_document",
        &["schema violation", "fewer than 1 items"],
    );

    let empty_value = core_options(&format!(
        "[{}]",
        option_json("opt", None, r#"[{"value":"","label":null}]"#)
    ));
    assert_merge_error(
        &spec,
        &empty_value,
        "invalid_document",
        &["schema violation", "shorter than 1"],
    );

    let dotted_key = core_options(&format!("[{}]", option_json("bad.key", None, valid_values)));
    assert_merge_error(&spec, &dotted_key, "invalid_document", &["bad.key", "dots"]);

    let unsafe_key = core_options(&format!("[{}]", option_json("bad/key", None, valid_values)));
    assert_merge_error(
        &spec,
        &unsafe_key,
        "invalid_document",
        &["bad/key", "path-safe"],
    );

    let duplicate_key = core_options(&format!(
        "[{},{}]",
        option_json("dup", None, valid_values),
        option_json("dup", None, valid_values)
    ));
    assert_merge_error(
        &spec,
        &duplicate_key,
        "invalid_document",
        &["duplicate probed option key", "dup"],
    );

    let duplicate_value = core_options(&format!(
        "[{}]",
        option_json(
            "dup_value",
            None,
            r#"[{"value":"one","label":null},{"value":"one","label":null}]"#
        )
    ));
    assert_merge_error(
        &spec,
        &duplicate_value,
        "invalid_document",
        &["duplicate value", "one"],
    );
}

#[test]
fn merge_core_rejects_malformed_patch_entries_and_patch_keys() {
    let probe = core_options(&format!(
        "[{}]",
        option_json(
            "present",
            Some("one"),
            r#"[{"value":"one","label":null},{"value":"two","label":null}]"#
        )
    ));
    let cases = [
        (
            "empty patch entry",
            r#"{"present": {}}"#,
            vec!["must not be empty"],
        ),
        (
            "type and addValues",
            r#"{"present": {"type": {"enum": ["one"]}, "addValues": ["two"]}}"#,
            vec!["both type and addValues"],
        ),
        (
            "empty addValues",
            r#"{"present": {"addValues": []}}"#,
            vec!["addValues must not be empty"],
        ),
        (
            "duplicate addValues",
            r#"{"present": {"addValues": ["three", "three"]}}"#,
            vec!["addValues has duplicate value", "three"],
        ),
        (
            "empty addValues entry",
            r#"{"present": {"addValues": [""]}}"#,
            vec!["addValues entries must not be empty"],
        ),
        (
            "empty type enum",
            r#"{"present": {"type": {"enum": []}}}"#,
            vec!["enum must not be empty"],
        ),
        (
            "duplicate type enum",
            r#"{"present": {"type": {"enum": ["one", "one"]}}}"#,
            vec!["enum has duplicate value", "one"],
        ),
        (
            "unknown patch field",
            r#"{"present": {"unexpected": "x"}}"#,
            vec!["unknown field", "unexpected"],
        ),
        (
            "non-string default",
            r#"{"present": {"default": null}}"#,
            vec!["default must be a string"],
        ),
        (
            "empty metadata label",
            r#"{"present": {"metadata": {"label": ""}}}"#,
            vec!["label must not be empty"],
        ),
        (
            "empty valueLabels label",
            r#"{"present": {"metadata": {"valueLabels": {"one": ""}}}}"#,
            vec!["valueLabels label for \"one\"", "must not be empty"],
        ),
        (
            "dotted patch key",
            r#"{"bad.key": {"default": "one"}}"#,
            vec!["bad.key", "dots"],
        ),
        (
            "path-unsafe patch key",
            r#"{"bad/key": {"default": "one"}}"#,
            vec!["bad/key", "path-safe"],
        ),
    ];
    for (_label, patch_json, expected_parts) in cases {
        assert_merge_error(
            &spec("[]", patch_json),
            &probe,
            "invalid_document",
            &expected_parts,
        );
    }
}
