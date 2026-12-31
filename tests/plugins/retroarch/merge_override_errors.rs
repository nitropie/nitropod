//! Malformed add override and final merged option validation tests.

use crate::core_options_support;

use core_options_support::{assert_merge_error, core_options, manual_add_json, option_json, spec};

#[test]
fn merge_core_rejects_malformed_add_entries_and_overlaps() {
    let probe = core_options(&format!(
        "[{}]",
        option_json(
            "present",
            Some("one"),
            r#"[{"value":"one","label":null},{"value":"two","label":null}]"#
        )
    ));
    let duplicate_add = format!(
        "[{},{}]",
        manual_add_json("added", "off"),
        manual_add_json("added", "on")
    );
    assert_merge_error(
        &spec(&duplicate_add, "{}"),
        &probe,
        "invalid_document",
        &["duplicate", "added"],
    );

    let dotted_add = format!("[{}]", manual_add_json("bad.key", "off"));
    assert_merge_error(
        &spec(&dotted_add, "{}"),
        &probe,
        "invalid_document",
        &["bad.key", "dots"],
    );

    let unsafe_add = format!("[{}]", manual_add_json("bad/key", "off"));
    assert_merge_error(
        &spec(&unsafe_add, "{}"),
        &probe,
        "invalid_document",
        &["bad/key", "path-safe"],
    );

    let invalid_default_add = format!("[{}]", manual_add_json("added", "bad"));
    assert_merge_error(
        &spec(&invalid_default_add, "{}"),
        &probe,
        "invalid_document",
        &["added", "default", "bad", "not one of its values"],
    );

    let overlap_add = format!("[{}]", manual_add_json("present", "off"));
    assert_merge_error(
        &spec(&overlap_add, r#"{"present": {"default": "two"}}"#),
        &probe,
        "invalid_document",
        &["present", "both add and patch"],
    );

    let probe_origin_add = r#"[{
      "key": "added",
      "origin": "probe",
      "type": {"enum": ["off", "on"]},
      "default": "off",
      "metadata": {"label": "Added"}
    }]"#;
    assert_merge_error(
        &spec(probe_origin_add, "{}"),
        &probe,
        "invalid_document",
        &["added", "origin", "manual", "probe"],
    );
}

#[test]
fn merge_core_rejects_invalid_patch_apply_action_shapes() {
    let probe = core_options(&format!(
        "[{}]",
        option_json("present", Some("one"), r#"[{"value":"one","label":null}]"#)
    ));
    for patch_json in [
        r#"{"present": {"apply": {"one": [{"action": "addArgs", "args": [], "unexpected": true}]}}}"#,
        r#"{"present": {"apply": {"one": [{"action": "wrapWith", "tool": "gamemode@latest"}]}}}"#,
    ] {
        assert_merge_error(
            &spec("[]", patch_json),
            &probe,
            "invalid_document",
            &["apply for patched option \"present\"", "oneOf"],
        );
    }
}

#[test]
fn merge_core_rejects_invalid_defaults_apply_and_value_labels_after_patch() {
    let plain_probe = core_options(&format!(
        "[{}]",
        option_json(
            "present",
            Some("one"),
            r#"[{"value":"one","label":null},{"value":"two","label":null}]"#
        )
    ));
    assert_merge_error(
        &spec("[]", r#"{"present": {"type": {"enum": ["two", "three"]}}}"#),
        &plain_probe,
        "invalid_document",
        &["present", "default", "one", "not one of its values"],
    );
    assert_merge_error(
        &spec(
            "[]",
            r#"{"present": {"apply": {"ghost": [{"action": "addArgs", "args": []}]}}}"#,
        ),
        &plain_probe,
        "invalid_document",
        &["present", "ghost", "apply value", "not one of its values"],
    );
    assert_merge_error(
        &spec(
            "[]",
            r#"{"present": {"metadata": {"valueLabels": {"ghost": "Ghost"}}}}"#,
        ),
        &plain_probe,
        "invalid_document",
        &["present", "valueLabels", "ghost", "not one of its values"],
    );

    let labeled_probe = core_options(&format!(
        "[{}]",
        option_json(
            "present",
            Some("one"),
            r#"[{"value":"one","label":"One"},{"value":"two","label":null}]"#
        )
    ));
    assert_merge_error(
        &spec(
            "[]",
            r#"{"present": {"type": {"enum": ["two"]}, "default": "two"}}"#,
        ),
        &labeled_probe,
        "invalid_document",
        &["present", "valueLabels", "one", "not one of its values"],
    );
}
