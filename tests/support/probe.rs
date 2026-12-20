//! Shared merge-core test document helpers.

#![allow(dead_code)]

use nitropod::json::{parse, Json};
use nitropod::{merge_core, ProbeError};

pub fn json(text: &str) -> Json {
    parse(text).unwrap_or_else(|error| panic!("invalid test JSON: {}", error))
}

pub fn probe(options_json: &str) -> Json {
    probe_with(
        "SET_CORE_OPTIONS_V2_INTL",
        "retro_set_environment",
        "[]",
        options_json,
    )
}

pub fn probe_with(callback: &str, phase: &str, categories_json: &str, options_json: &str) -> Json {
    let mut document = Json::object();
    document.insert(
        "schema",
        Json::String("nitropod.retroarch.core-probe".to_string()),
    );
    document.insert("version", Json::Number(1));
    document.insert("callback", Json::String(callback.to_string()));
    document.insert("phase", Json::String(phase.to_string()));
    document.insert("categories", json(categories_json));
    document.insert("options", json(options_json));
    document
}

pub fn spec(add_json: &str, patch_json: &str) -> Json {
    spec_for("sample", "1.0", add_json, patch_json)
}

pub fn spec_for(name: &str, release: &str, add_json: &str, patch_json: &str) -> Json {
    let mut metadata = Json::object();
    metadata.insert("displayName", Json::String(format!("{} Core", name)));
    let mut document = Json::object();
    document.insert("name", Json::String(name.to_string()));
    document.insert("release", Json::String(release.to_string()));
    document.insert("metadata", metadata);
    document.insert(
        "library",
        Json::String(format!("/cores/{}_libretro.so", name)),
    );
    document.insert("supportedExtensions", json(r#"["bin"]"#));
    document.insert("add", json(add_json));
    document.insert("patch", json(patch_json));
    document
}

pub fn quoted(text: &str) -> String {
    Json::String(text.to_string()).to_compact_string()
}

pub fn option_json(key: &str, default: Option<&str>, values_json: &str) -> String {
    let default_json = default
        .map(quoted)
        .unwrap_or_else(|| Json::Null.to_compact_string());
    format!(
        r#"{{"key":{},"desc":null,"descCategorized":null,"info":null,"infoCategorized":null,"categoryKey":null,"default":{},"values":{}}}"#,
        quoted(key),
        default_json,
        values_json
    )
}

pub fn manual_add_json(key: &str, default: &str) -> String {
    format!(
        r#"{{"key":{},"origin":"manual","type":{{"enum":["off","on"]}},"default":{},"metadata":{{"label":"Added"}}}}"#,
        quoted(key),
        quoted(default)
    )
}

pub fn merge_error(spec: &Json, probe: &Json) -> ProbeError {
    match merge_core(spec, probe) {
        Ok(document) => panic!("expected merge error, got {}", document.to_compact_string()),
        Err(error) => error,
    }
}

pub fn assert_merge_error(spec: &Json, probe: &Json, expected_code: &str, expected_parts: &[&str]) {
    let error = merge_error(spec, probe);
    assert_eq!(
        error.code(),
        expected_code,
        "unexpected error code with message: {}",
        error.message()
    );
    for part in expected_parts {
        assert!(
            error.message().contains(*part),
            "message {:?} is missing {:?}",
            error.message(),
            part
        );
    }
}
