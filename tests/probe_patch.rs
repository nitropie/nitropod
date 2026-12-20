//! Probe patch and add merge tests.

#[path = "support/probe.rs"]
mod probe_support;

use nitropod::merge_core;

use probe_support::{assert_merge_error, json, probe, spec};

#[test]
fn merge_core_applies_patches_and_appends_manual_adds_in_order() {
    let probe = probe(
        r#"[
          {
            "key": "first",
            "desc": "First old",
            "descCategorized": null,
            "info": "First old info",
            "infoCategorized": null,
            "categoryKey": null,
            "default": "one",
            "values": [
              {"value": "one", "label": null},
              {"value": "two", "label": null}
            ]
          },
          {
            "key": "second",
            "desc": "Second",
            "descCategorized": null,
            "info": "Second old info",
            "infoCategorized": null,
            "categoryKey": "old",
            "default": "one",
            "values": [
              {"value": "one", "label": "One"},
              {"value": "two", "label": null}
            ]
          }
        ]"#,
    );
    let add = r#"[
      {
        "key": "manual_added",
        "origin": "manual",
        "type": {"enum": ["off", "on"]},
        "default": "off",
        "metadata": {
          "label": "Manual added",
          "description": "Added manually",
          "category": "manual",
          "valueLabels": {"on": "Enabled"}
        },
        "apply": {
          "on": [
            {
              "action": "setKey",
              "target": "core",
              "key": "manual_key",
              "value": "enabled"
            }
          ]
        }
      }
    ]"#;
    let patch = r##"{
      "first": {
        "type": {"enum": ["red", "blue"]},
        "default": "blue",
        "metadata": {
          "label": "First patched",
          "description": "First new info",
          "category": "new",
          "valueLabels": {"red": "Red", "blue": "Blue"}
        },
        "apply": {
          "blue": [{"action": "addArgs", "args": ["--blue"]}]
        }
      },
      "second": {
        "addValues": ["three"],
        "default": "three",
        "metadata": {
          "label": "Second patched",
          "valueLabels": {"three": "Three"}
        },
        "apply": {
          "three": [{"action": "contentSuffix", "suffix": "#3"}]
        }
      }
    }"##;
    let document = merge_core(&spec(add, patch), &probe).expect("merge core");
    let expected = json(
        r##"{
          "schema": "nitropod.retroarch.core",
          "version": 1,
          "name": "sample",
          "release": "1.0",
          "metadata": {"displayName": "sample Core"},
          "library": "/cores/sample_libretro.so",
          "supportedExtensions": ["bin"],
          "options": [
            {
              "key": "first",
              "origin": "probe",
              "type": {"enum": ["red", "blue"]},
              "default": "blue",
              "metadata": {
                "label": "First patched",
                "description": "First new info",
                "category": "new",
                "valueLabels": {"red": "Red", "blue": "Blue"}
              },
              "apply": {
                "blue": [{"action": "addArgs", "args": ["--blue"]}]
              }
            },
            {
              "key": "second",
              "origin": "probe",
              "type": {"enum": ["one", "two", "three"]},
              "default": "three",
              "metadata": {
                "label": "Second patched",
                "description": "Second old info",
                "category": "old",
                "valueLabels": {"one": "One", "three": "Three"}
              },
              "apply": {
                "three": [{"action": "contentSuffix", "suffix": "#3"}]
              }
            },
            {
              "key": "manual_added",
              "origin": "manual",
              "type": {"enum": ["off", "on"]},
              "default": "off",
              "metadata": {
                "label": "Manual added",
                "description": "Added manually",
                "category": "manual",
                "valueLabels": {"on": "Enabled"}
              },
              "apply": {
                "on": [
                  {
                    "action": "setKey",
                    "target": "core",
                    "key": "manual_key",
                    "value": "enabled"
                  }
                ]
              }
            }
          ]
        }"##,
    );
    assert_eq!(document, expected);
}

#[test]
fn merge_core_reports_named_stale_and_redundant_override_errors() {
    let probe = probe(
        r#"[{
          "key": "present",
          "desc": null,
          "descCategorized": null,
          "info": null,
          "infoCategorized": null,
          "categoryKey": null,
          "default": "one",
          "values": [
            {"value": "one", "label": null},
            {"value": "two", "label": null}
          ]
        }]"#,
    );

    assert_merge_error(
        &spec("[]", r#"{"missing": {"default": "x"}}"#),
        &probe,
        "stale_patch",
        &["missing"],
    );
    assert_merge_error(
        &spec("[]", r#"{"missing": {}}"#),
        &probe,
        "stale_patch",
        &["missing"],
    );

    let added_present = r#"[{
      "key": "present",
      "origin": "manual",
      "type": {"enum": ["off"]},
      "default": "off",
      "metadata": {"label": "Added"}
    }]"#;
    assert_merge_error(
        &spec(added_present, "{}"),
        &probe,
        "redundant_add",
        &["present"],
    );

    assert_merge_error(
        &spec("[]", r#"{"present": {"addValues": ["two"]}}"#),
        &probe,
        "redundant_patch_value",
        &["present", "two"],
    );
}
