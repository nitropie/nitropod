//! Core-options schema validation tests.

use crate::support_json;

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
fn core_options_schema_validates_good_documents_and_rejects_malformed_ones() {
    let good = parse(
        r#"{
          "schema": "nitropod.retroarch.core-options",
          "version": 1,
          "metadata": {
            "extraction": "probe",
            "callback": "SET_CORE_OPTIONS_V2_INTL",
            "phase": "retro_set_environment"
          },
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
    .expect("core-options JSON");
    for name in ["retroarch-core-options", "nitropod.retroarch.core-options"] {
        schema::validate_schema(name, &good).unwrap_or_else(|error| panic!("{}: {}", name, error));
    }
    let schema_text =
        schema::schema_text("retroarch-core-options").expect("core-options schema text");
    assert_eq!(
        schema::schema_text("nitropod.retroarch.core-options").expect("core-options schema alias"),
        schema_text
    );
    let schema_value = parse(schema_text).expect("core-options schema JSON");
    assert_eq!(
        schema_value.get("$id").and_then(Json::as_str),
        Some("urn:nitropie:nitropod:retroarch.core-options:1")
    );
    assert_eq!(
        schema_value
            .get("properties")
            .and_then(|properties| properties.get("schema"))
            .and_then(|schema| schema.get("const"))
            .and_then(Json::as_str),
        Some("nitropod.retroarch.core-options")
    );
    assert_eq!(
        schema_value
            .get("properties")
            .and_then(|properties| properties.get("version"))
            .and_then(|version| version.get("const"))
            .and_then(Json::as_i64),
        Some(1)
    );

    let empty_document = parse(
        r#"{
          "schema": "nitropod.retroarch.core-options",
          "version": 1,
          "metadata": {"extraction": "probe"},
          "categories": [],
          "options": []
        }"#,
    )
    .expect("empty core-options JSON");
    schema::validate_schema("retroarch-core-options", &empty_document)
        .expect("empty core-options document must validate");

    let free_form = mutated(&good, |document| {
        let mut metadata = Json::object();
        metadata.insert("extraction", Json::String("other".to_string()));
        metadata.insert("anything", Json::String("goes".to_string()));
        document.insert("metadata", metadata);
    });
    schema::validate_schema("retroarch-core-options", &free_form)
        .expect("free-form string metadata must validate");

    let malformed = vec![
        (
            "wrong schema discriminator",
            mutated(&good, |document| {
                document.insert(
                    "schema",
                    Json::String("nitropod.retroarch.core-options-v2".to_string()),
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
            "missing metadata",
            mutated(&good, |document| {
                object_mut(document).remove("metadata");
            }),
        ),
        (
            "metadata without extraction",
            mutated(&good, |document| {
                object_mut(field_mut(document, "metadata")).remove("extraction");
            }),
        ),
        (
            "empty extraction",
            mutated(&good, |document| {
                field_mut(document, "metadata").insert("extraction", Json::String(String::new()));
            }),
        ),
        (
            "non-string metadata value",
            mutated(&good, |document| {
                field_mut(document, "metadata").insert("phase", Json::Number(1));
            }),
        ),
        (
            "top-level callback",
            mutated(&good, |document| {
                document.insert("callback", Json::String("none".to_string()));
            }),
        ),
        (
            "top-level phase",
            mutated(&good, |document| {
                document.insert("phase", Json::String("none".to_string()));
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
            schema::validate_schema("retroarch-core-options", &document).is_err(),
            "core-options schema accepted malformed document: {}",
            label
        );
    }
}

#[test]
fn core_options_schema_accepts_known_phases_and_rejects_invalid_phase() {
    let base = parse(
        r#"{
          "schema": "nitropod.retroarch.core-options",
          "version": 1,
          "metadata": {"extraction": "probe"},
          "categories": [],
          "options": []
        }"#,
    )
    .expect("phase base core-options JSON");
    schema::validate_schema("retroarch-core-options", &base)
        .expect("core-options document without phase must validate");
    for phase in [
        "retro_set_environment",
        "retro_init",
        "retro_load_game",
        "none",
    ] {
        let document = mutated(&base, |document| {
            field_mut(document, "metadata").insert("phase", Json::String(phase.to_string()));
        });
        schema::validate_schema("retroarch-core-options", &document)
            .unwrap_or_else(|error| panic!("phase {}: {}", phase, error));
    }
    let invalid = mutated(&base, |document| {
        field_mut(document, "metadata").insert("phase", Json::String("retro_deinit".to_string()));
    });
    assert!(
        schema::validate_schema("retroarch-core-options", &invalid).is_err(),
        "core-options schema accepted unknown phase"
    );
}

#[test]
fn retired_probe_schema_names_do_not_resolve() {
    for name in ["probe-output", "nitropod.retroarch.core-probe"] {
        assert!(schema::schema_text(name).is_err(), "{}", name);
    }
}
