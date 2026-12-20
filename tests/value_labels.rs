//! Catalog value label schemas, serialization and parser validation.

#[allow(dead_code)]
mod support;

#[path = "support/json.rs"]
#[allow(dead_code)]
mod support_json;

use nitropod::json::{parse, Json};
use nitropod::schema;
use nitropod::{DocumentError, RetroarchCore, RetroarchDistribution, RETROARCH_CORE_SCHEMA_ID};

use std::collections::BTreeMap;

use support_json::{array_mut, field_mut, fixture_json};

const CORE_FIXTURE: &str = "catalog/retroarch/cores/fceumm-fb919fb.json";
const DISTRIBUTION_FIXTURE: &str = "catalog/retroarch/distributions/retroarch-1.21.0.json";

fn set_value_labels(document: &mut Json, container: &str, labels: &[(&str, &str)]) {
    let options = array_mut(field_mut(document, container));
    let metadata = field_mut(&mut options[0], "metadata");
    let mut map = Json::object();
    for (value, label) in labels {
        map.insert(*value, Json::String((*label).to_string()));
    }
    metadata.insert("valueLabels", map);
}

fn label_map(labels: &[(&str, &str)]) -> BTreeMap<String, String> {
    labels
        .iter()
        .map(|(value, label)| ((*value).to_string(), (*label).to_string()))
        .collect()
}

#[test]
fn catalog_schemas_accept_value_labels_and_reject_malformed_metadata() {
    let mut core = fixture_json(CORE_FIXTURE);
    set_value_labels(
        &mut core,
        "options",
        &[("disabled", "Off"), ("enabled", "On")],
    );
    for name in ["retroarch-core", "nitropod.retroarch.core"] {
        schema::validate_schema(name, &core).unwrap_or_else(|error| panic!("{}: {}", name, error));
    }
    let parsed_core = RetroarchCore::from_json(&core).expect("parse core");
    assert_eq!(
        parsed_core.options[0].metadata.value_labels,
        Some(label_map(&[("disabled", "Off"), ("enabled", "On")]))
    );

    let mut distribution = fixture_json(DISTRIBUTION_FIXTURE);
    set_value_labels(
        &mut distribution,
        "config",
        &[("true", "On"), ("false", "Off")],
    );
    for name in ["retroarch-distribution", "nitropod.retroarch.distribution"] {
        schema::validate_schema(name, &distribution)
            .unwrap_or_else(|error| panic!("{}: {}", name, error));
    }
    let parsed_distribution =
        RetroarchDistribution::from_json(&distribution).expect("parse distribution");
    assert_eq!(
        parsed_distribution.config[0].metadata.value_labels,
        Some(label_map(&[("true", "On"), ("false", "Off")]))
    );

    let mut core_empty_label = core.clone();
    {
        let options = array_mut(field_mut(&mut core_empty_label, "options"));
        let labels = field_mut(field_mut(&mut options[0], "metadata"), "valueLabels");
        *field_mut(labels, "enabled") = Json::String(String::new());
    }
    assert!(
        schema::validate_schema("retroarch-core", &core_empty_label).is_err(),
        "core schema accepted an empty value label"
    );

    let mut distribution_empty_label = distribution.clone();
    {
        let config = array_mut(field_mut(&mut distribution_empty_label, "config"));
        let labels = field_mut(field_mut(&mut config[0], "metadata"), "valueLabels");
        *field_mut(labels, "true") = Json::String(String::new());
    }
    assert!(
        schema::validate_schema("retroarch-distribution", &distribution_empty_label).is_err(),
        "distribution schema accepted an empty value label"
    );

    let mut core_unknown_property = core;
    {
        let options = array_mut(field_mut(&mut core_unknown_property, "options"));
        field_mut(&mut options[0], "metadata").insert("unexpected", Json::Bool(true));
    }
    assert!(
        schema::validate_schema("retroarch-core", &core_unknown_property).is_err(),
        "core schema accepted an unknown metadata property"
    );

    let mut distribution_unknown_property = distribution;
    {
        let config = array_mut(field_mut(&mut distribution_unknown_property, "config"));
        field_mut(&mut config[0], "metadata").insert("unexpected", Json::Bool(true));
    }
    assert!(
        schema::validate_schema("retroarch-distribution", &distribution_unknown_property).is_err(),
        "distribution schema accepted an unknown metadata property"
    );
}

#[test]
fn core_serializer_roundtrips_manual_and_probe_options_through_schema() {
    let original = parse(
        r##"{
          "schema": "nitropod.retroarch.core",
          "version": 1,
          "name": "sample",
          "release": "1.0",
          "metadata": {
            "displayName": "Sample Core",
            "corename": "sample",
            "license": "MIT",
            "authors": ["A", "B"],
            "description": "Sample core",
            "gitRepo": "https://example.invalid/sample",
            "gitCommitSha1": "abc123"
          },
          "library": "/cores/sample_libretro.so",
          "supportedExtensions": ["bin", "cue"],
          "options": [
            {
              "key": "manual_choice",
              "origin": "manual",
              "type": {"enum": ["alpha", "beta", "gamma"]},
              "default": "alpha",
              "metadata": {
                "label": "Manual choice",
                "description": "A manual option",
                "category": "system",
                "valueLabels": {"alpha": "Alpha label", "gamma": "Gamma label"}
              },
              "apply": {
                "alpha": [],
                "beta": [
                  {"action": "contentSuffix", "suffix": "#B"},
                  {"action": "addArgs", "args": ["--flag", "value"]},
                  {"action": "linkContent", "name": "linked.bin"},
                  {"action": "writeFile", "name": "config.cfg", "template": "mode=beta"},
                  {"action": "setKey", "target": "core", "key": "some_key", "value": "some_value"}
                ]
              }
            },
            {
              "key": "probe_switch",
              "origin": "probe",
              "type": {"enum": ["disabled", "enabled"]},
              "default": "enabled",
              "metadata": {
                "label": "Probe switch",
                "valueLabels": {"enabled": "Enabled"}
              }
            },
            {
              "key": "probe_plain",
              "origin": "probe",
              "type": {"enum": ["one", "two"]},
              "default": "one",
              "metadata": {"label": "Probe plain"}
            }
          ]
        }"##,
    )
    .expect("core JSON");
    let core = RetroarchCore::from_json(&original).expect("parse original core");
    let roundtripped = core.to_json();
    assert_eq!(roundtripped, original);
    for name in ["retroarch-core", "nitropod.retroarch.core"] {
        schema::validate_schema(name, &roundtripped)
            .unwrap_or_else(|error| panic!("{}: {}", name, error));
    }
    let reparsed = RetroarchCore::from_json(
        &parse(&roundtripped.to_pretty_string()).expect("parse serialized core text"),
    )
    .expect("parse serialized core");
    assert_eq!(reparsed, core);
    assert_eq!(
        roundtripped.get("schema").and_then(Json::as_str),
        Some("nitropod.retroarch.core")
    );
    assert_eq!(roundtripped.get("version").and_then(Json::as_i64), Some(1));
    let plain = core.options.last().expect("probe plain option");
    assert!(plain.metadata.value_labels.is_none());
    assert!(plain.apply.is_none());

    let fixture_core = fixture_json("catalog/retroarch/cores/quicknes-1.0.0.json");
    let parsed = RetroarchCore::from_json(&fixture_core).expect("parse fixture core");
    let serialized = parsed.to_json();
    schema::validate_schema(RETROARCH_CORE_SCHEMA_ID, &serialized)
        .expect("serialized fixture core must match schema");
    assert_eq!(
        serialized.get("supportedExtensions"),
        Some(&Json::Array(Vec::new()))
    );
    assert_eq!(
        RetroarchCore::from_json(&serialized).expect("parse serialized fixture core"),
        parsed
    );
}

#[test]
fn parse_option_def_rejects_value_label_key_outside_enum() {
    let mut document = fixture_json(CORE_FIXTURE);
    set_value_labels(&mut document, "options", &[("unknown", "Unknown")]);
    schema::validate_schema(RETROARCH_CORE_SCHEMA_ID, &document)
        .expect("schema cannot enforce valueLabels key membership");
    let error = RetroarchCore::from_json(&document).expect_err("unknown valueLabels key must fail");
    assert_eq!(error.code(), "invalid_document");
    assert_eq!(
        error,
        DocumentError::InvalidDocument {
            location: "<json>".to_string(),
            schema: RETROARCH_CORE_SCHEMA_ID.to_string(),
            message:
                "option \"fceumm_game_genie\" valueLabels key \"unknown\" is not one of its values"
                    .to_string(),
        }
    );
}
