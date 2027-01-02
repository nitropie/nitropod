//! Probe output mapping tests for merge-core.

use crate::core_options_support;

use nitropod::schema;

use core_options_support::{core_options_with, json, merge_error, merge_one, spec};

#[test]
fn merge_core_maps_probe_metadata_labels_defaults_and_preserves_order() {
    let probe = core_options_with(
        "SET_CORE_OPTIONS_V2_INTL",
        "retro_set_environment",
        r#"[
          {"key": "video", "desc": "Video", "info": null},
          {"key": "audio", "desc": "", "info": null},
          {"key": "missing", "desc": null, "info": null}
        ]"#,
        r#"[
          {
            "key": "z_video",
            "desc": "Old video label",
            "descCategorized": "Video driver",
            "info": "Old video info",
            "infoCategorized": "Selects the video driver",
            "categoryKey": "video",
            "default": null,
            "values": [
              {"value": "vulkan", "label": "Vulkan"},
              {"value": "gl", "label": "OpenGL"},
              {"value": "auto", "label": "auto"},
              {"value": "safe", "label": ""},
              {"value": "none", "label": null}
            ]
          },
          {
            "key": "a_audio",
            "desc": "Audio output",
            "descCategorized": "",
            "info": "Audio backend info",
            "infoCategorized": "",
            "categoryKey": "audio",
            "default": "",
            "values": [
              {"value": "on", "label": "on"},
              {"value": "off", "label": null}
            ]
          },
          {
            "key": "b_missing_category",
            "desc": null,
            "descCategorized": null,
            "info": null,
            "infoCategorized": "Categorized fallback info",
            "categoryKey": "missing_category",
            "default": "first",
            "values": [{"value": "first", "label": "First"}]
          },
          {
            "key": "plain_legacy",
            "desc": "Legacy label",
            "descCategorized": "Ignored categorized label",
            "info": "Legacy info",
            "infoCategorized": "Ignored categorized info",
            "categoryKey": "",
            "default": null,
            "values": [{"value": "legacy", "label": ""}]
          },
          {
            "key": "fallback_key",
            "desc": null,
            "descCategorized": null,
            "info": null,
            "infoCategorized": null,
            "categoryKey": null,
            "default": null,
            "values": [{"value": "one", "label": null}]
          }
        ]"#,
    );
    let document = merge_one(&spec("[]", "{}"), &probe).expect("merge core");
    let expected = json(
        r#"{
          "schema": "nitropod.retroarch.core",
          "version": 1,
          "name": "sample",
          "release": "1.0",
          "metadata": {"displayName": "sample Core"},
          "library": "/cores/sample_libretro.so",
          "supportedExtensions": ["bin"],
          "options": [
            {
              "key": "z_video",
              "origin": "probe",
              "type": {"enum": ["vulkan", "gl", "auto", "safe", "none"]},
              "default": "vulkan",
              "metadata": {
                "label": "Video driver",
                "description": "Selects the video driver",
                "category": "Video",
                "valueLabels": {"vulkan": "Vulkan", "gl": "OpenGL"}
              }
            },
            {
              "key": "a_audio",
              "origin": "probe",
              "type": {"enum": ["on", "off"]},
              "default": "on",
              "metadata": {
                "label": "Audio output",
                "description": "Audio backend info",
                "category": "audio"
              }
            },
            {
              "key": "b_missing_category",
              "origin": "probe",
              "type": {"enum": ["first"]},
              "default": "first",
              "metadata": {
                "label": "b_missing_category",
                "description": "Categorized fallback info",
                "category": "missing_category",
                "valueLabels": {"first": "First"}
              }
            },
            {
              "key": "plain_legacy",
              "origin": "probe",
              "type": {"enum": ["legacy"]},
              "default": "legacy",
              "metadata": {"label": "Legacy label", "description": "Legacy info"}
            },
            {
              "key": "fallback_key",
              "origin": "probe",
              "type": {"enum": ["one"]},
              "default": "one",
              "metadata": {"label": "fallback_key"}
            }
          ]
        }"#,
    );
    assert_eq!(document, expected);
    schema::validate_schema("nitropod.retroarch.core", &document).expect("core schema");
}

#[test]
fn merge_core_accepts_every_probe_callback_shape() {
    let options = r#"[{
      "key": "choice",
      "desc": "Choice label",
      "descCategorized": null,
      "info": "Choice info",
      "infoCategorized": null,
      "categoryKey": null,
      "default": null,
      "values": [
        {"value": "on", "label": "Enabled"},
        {"value": "off", "label": "off"}
      ]
    }]"#;
    let expected = json(
        r#"{
          "schema": "nitropod.retroarch.core",
          "version": 1,
          "name": "sample",
          "release": "1.0",
          "metadata": {"displayName": "sample Core"},
          "library": "/cores/sample_libretro.so",
          "supportedExtensions": ["bin"],
          "options": [{
            "key": "choice",
            "origin": "probe",
            "type": {"enum": ["on", "off"]},
            "default": "on",
            "metadata": {
              "label": "Choice label",
              "description": "Choice info",
              "valueLabels": {"on": "Enabled"}
            }
          }]
        }"#,
    );
    for (callback, phase) in [
        ("none", "none"),
        ("SET_VARIABLES", "retro_set_environment"),
        ("SET_CORE_OPTIONS", "retro_set_environment"),
        ("SET_CORE_OPTIONS_INTL", "retro_set_environment"),
        ("SET_CORE_OPTIONS_V2", "retro_set_environment"),
        ("SET_CORE_OPTIONS_V2_INTL", "retro_set_environment"),
        ("SET_CORE_OPTIONS_V2", "retro_init"),
        ("SET_CORE_OPTIONS_V2", "retro_load_game"),
    ] {
        let probe = core_options_with(callback, phase, "[]", options);
        let document = merge_one(&spec("[]", "{}"), &probe)
            .unwrap_or_else(|error| panic!("{} / {}: {}", callback, phase, error));
        assert_eq!(document, expected, "{} / {}", callback, phase);
    }
}

#[test]
fn merge_core_rejects_invalid_probe_phase() {
    let probe = core_options_with("SET_CORE_OPTIONS_V2", "retro_deinit", "[]", "[]");
    let error = merge_error(&spec("[]", "{}"), &probe);
    assert_eq!(error.code(), "invalid_document");
    assert!(
        error.message().contains("schema violation"),
        "{}",
        error.message()
    );
    assert!(error.message().contains("phase"), "{}", error.message());
}
