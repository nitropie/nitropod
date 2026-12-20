//! Probe output schema validation tests.

#[allow(dead_code)]
mod support;

#[path = "support/json.rs"]
#[allow(dead_code)]
mod support_json;

use nitropod::json::{parse, Json};
use nitropod::schema;

use support_json::{array_mut, field_mut, object_mut};

fn mutated(base: &Json, edit: impl FnOnce(&mut Json)) -> Json {
    let mut document = base.clone();
    edit(&mut document);
    document
}

fn first_option_mut(document: &mut Json) -> &mut Json {
    &mut array_mut(field_mut(document, "options"))[0]
}

#[test]
fn probe_output_schema_validates_good_documents_and_rejects_malformed_ones() {
    let good = parse(
        r#"{
          "schema": "nitropod.retroarch.core-probe",
          "version": 1,
          "callback": "SET_CORE_OPTIONS_V2_INTL",
          "phase": "retro_set_environment",
          "categories": [
            {"key": "video", "desc": "Video", "info": null}
          ],
          "options": [
            {
              "key": "video_driver",
              "desc": "Video driver",
              "descCategorized": null,
              "info": "Selects the video driver",
              "infoCategorized": "Selects the active video driver",
              "categoryKey": "video",
              "default": "gl",
              "values": [
                {"value": "gl", "label": "OpenGL"},
                {"value": "vulkan", "label": null}
              ]
            },
            {
              "key": "legacy",
              "desc": null,
              "descCategorized": null,
              "info": null,
              "infoCategorized": null,
              "categoryKey": null,
              "default": null,
              "values": [{"value": "auto", "label": null}]
            }
          ]
        }"#,
    )
    .expect("probe output JSON");
    for name in ["probe-output", "nitropod.retroarch.core-probe"] {
        schema::validate_schema(name, &good).unwrap_or_else(|error| panic!("{}: {}", name, error));
    }
    let schema_text = schema::schema_text("probe-output").expect("probe schema text");
    assert_eq!(
        schema::schema_text("nitropod.retroarch.core-probe").expect("probe schema alias"),
        schema_text
    );
    let schema_value = parse(schema_text).expect("probe schema JSON");
    assert_eq!(
        schema_value.get("$id").and_then(Json::as_str),
        Some("urn:nitropie:nitropod:retroarch.core-probe:1")
    );
    assert_eq!(
        schema_value
            .get("properties")
            .and_then(|properties| properties.get("schema"))
            .and_then(|schema| schema.get("const"))
            .and_then(Json::as_str),
        Some("nitropod.retroarch.core-probe")
    );
    assert_eq!(
        schema_value
            .get("properties")
            .and_then(|properties| properties.get("version"))
            .and_then(|version| version.get("const"))
            .and_then(Json::as_i64),
        Some(1)
    );

    let empty_probe = parse(
        r#"{
          "schema": "nitropod.retroarch.core-probe",
          "version": 1,
          "callback": "none",
          "phase": "none",
          "categories": [],
          "options": []
        }"#,
    )
    .expect("empty probe JSON");
    schema::validate_schema("probe-output", &empty_probe)
        .expect("empty probe document must validate");

    for callback in [
        "none",
        "SET_VARIABLES",
        "SET_CORE_OPTIONS",
        "SET_CORE_OPTIONS_INTL",
        "SET_CORE_OPTIONS_V2",
        "SET_CORE_OPTIONS_V2_INTL",
    ] {
        let document = mutated(&good, |document| {
            document.insert("callback", Json::String(callback.to_string()));
        });
        schema::validate_schema("probe-output", &document)
            .unwrap_or_else(|error| panic!("callback {}: {}", callback, error));
    }
    for phase in ["none", "retro_set_environment", "retro_init"] {
        let document = mutated(&good, |document| {
            document.insert("phase", Json::String(phase.to_string()));
        });
        schema::validate_schema("probe-output", &document)
            .unwrap_or_else(|error| panic!("phase {}: {}", phase, error));
    }

    let malformed = vec![
        (
            "wrong schema discriminator",
            mutated(&good, |document| {
                document.insert(
                    "schema",
                    Json::String("nitropod.retroarch.core-probe-v2".to_string()),
                );
            }),
        ),
        (
            "unsupported version",
            mutated(&good, |document| {
                document.insert("version", Json::Number(2));
            }),
        ),
        (
            "unknown callback",
            mutated(&good, |document| {
                document.insert("callback", Json::String("SET_CORE_OPTIONS_V3".to_string()));
            }),
        ),
        (
            "unknown phase",
            mutated(&good, |document| {
                document.insert("phase", Json::String("retro_load_game".to_string()));
            }),
        ),
        (
            "missing options",
            mutated(&good, |document| {
                object_mut(document).remove("options");
            }),
        ),
        (
            "unknown top-level property",
            mutated(&good, |document| {
                document.insert("unexpected", Json::Bool(true));
            }),
        ),
        (
            "invalid category desc type",
            mutated(&good, |document| {
                *field_mut(&mut array_mut(field_mut(document, "categories"))[0], "desc") =
                    Json::Number(1);
            }),
        ),
        (
            "missing option field",
            mutated(&good, |document| {
                object_mut(first_option_mut(document)).remove("descCategorized");
            }),
        ),
        (
            "invalid nullable default",
            mutated(&good, |document| {
                *field_mut(first_option_mut(document), "default") = Json::Number(7);
            }),
        ),
        (
            "empty values",
            mutated(&good, |document| {
                *array_mut(field_mut(first_option_mut(document), "values")) = Vec::new();
            }),
        ),
        (
            "missing value label field",
            mutated(&good, |document| {
                let values = array_mut(field_mut(first_option_mut(document), "values"));
                object_mut(&mut values[0]).remove("label");
            }),
        ),
        (
            "invalid nullable value label",
            mutated(&good, |document| {
                let values = array_mut(field_mut(first_option_mut(document), "values"));
                *field_mut(&mut values[0], "label") = Json::Bool(false);
            }),
        ),
    ];
    for (label, document) in malformed {
        assert!(
            schema::validate_schema("probe-output", &document).is_err(),
            "probe schema accepted malformed document: {}",
            label
        );
    }
}
