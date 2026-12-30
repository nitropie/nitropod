//! Real-binary merge-core CLI error contract tests.

use crate::support;

use crate::probe_support;

use crate::probe_cli_support;

use nitropod::json::Json;

use std::fs;

use probe_cli_support::{error_document, merge_args, run_binary, write_inputs};
use probe_support::{probe, spec};
use support::TempRoot;

fn simple_merge_documents() -> (Json, Json) {
    let probe_doc = probe(
        r#"[{
          "key": "video_driver",
          "desc": "Video driver",
          "descCategorized": null,
          "info": "Video info",
          "infoCategorized": null,
          "categoryKey": null,
          "default": null,
          "values": [
            {"value": "gl", "label": "OpenGL"},
            {"value": "vk", "label": null}
          ]
        }]"#,
    );
    let spec_doc = spec("[]", "{}");
    (spec_doc, probe_doc)
}

#[test]
fn merge_core_cli_reports_read_parse_and_schema_errors_with_paths() {
    let scratch = TempRoot::from_fixture("probe-cli-input-errors");
    let (spec_doc, probe_doc) = simple_merge_documents();
    let (spec_path, _probe_path) = write_inputs(&scratch, "errors", &spec_doc, &probe_doc);

    let missing_probe = scratch.path().join("missing-probe.json");
    let error = error_document(run_binary(
        &scratch,
        &merge_args(&spec_path, &missing_probe, None),
    ));
    assert_eq!(error.get("code").and_then(Json::as_str), Some("io_error"));
    assert_eq!(
        error.get("path").and_then(Json::as_str),
        Some(missing_probe.to_string_lossy().as_ref())
    );

    let malformed_probe = scratch.path().join("malformed-probe.json");
    fs::write(&malformed_probe, b"{").expect("write malformed probe");
    let error = error_document(run_binary(
        &scratch,
        &merge_args(&spec_path, &malformed_probe, None),
    ));
    assert_eq!(
        error.get("code").and_then(Json::as_str),
        Some("invalid_document")
    );
    assert_eq!(
        error.get("path").and_then(Json::as_str),
        Some(malformed_probe.to_string_lossy().as_ref())
    );
    assert!(error
        .get("message")
        .and_then(Json::as_str)
        .expect("message")
        .contains(malformed_probe.to_string_lossy().as_ref()));

    let mut bad_schema_probe = probe_doc;
    bad_schema_probe.insert("callback", Json::String("BOGUS".to_string()));
    let bad_probe_path = scratch.path().join("bad-schema-probe.json");
    scratch.write_json("bad-schema-probe.json", &bad_schema_probe);
    let error = error_document(run_binary(
        &scratch,
        &merge_args(&spec_path, &bad_probe_path, None),
    ));
    assert_eq!(
        error.get("code").and_then(Json::as_str),
        Some("invalid_document")
    );
    assert_eq!(
        error.get("path").and_then(Json::as_str),
        Some(bad_probe_path.to_string_lossy().as_ref())
    );
    let message = error
        .get("message")
        .and_then(Json::as_str)
        .expect("message");
    assert!(message.contains("schema violation"), "message: {}", message);
    assert!(message.contains("callback"), "message: {}", message);
}

#[test]
fn merge_core_cli_rejects_reserved_flag_tokens_as_missing_values() {
    let scratch = TempRoot::from_fixture("probe-cli-reserved-values");
    let (_spec_doc, probe_doc) = simple_merge_documents();
    let (spec_path, probe_path) = write_inputs(&scratch, "reserved", &_spec_doc, &probe_doc);
    let spec = spec_path.display().to_string();
    let probe = probe_path.display().to_string();
    let cases = [
        (
            vec![
                "retroarch".to_string(),
                "merge-core".to_string(),
                "--spec".to_string(),
                spec.clone(),
                "--probe".to_string(),
                probe.clone(),
                "--output".to_string(),
                "--root".to_string(),
            ],
            "--output",
        ),
        (
            vec![
                "retroarch".to_string(),
                "merge-core".to_string(),
                "--spec".to_string(),
                "--root".to_string(),
                "--probe".to_string(),
                probe,
            ],
            "--spec",
        ),
        (
            vec![
                "retroarch".to_string(),
                "merge-core".to_string(),
                "--spec".to_string(),
                spec.clone(),
                "--probe".to_string(),
                "--spec".to_string(),
                spec,
            ],
            "--probe",
        ),
    ];
    for (args, flag) in cases {
        let error = error_document(run_binary(&scratch, &args));
        assert_eq!(error.get("code").and_then(Json::as_str), Some("usage"));
        let message = error
            .get("message")
            .and_then(Json::as_str)
            .expect("message");
        assert_eq!(message, format!("{} requires a value", flag));
    }
    assert!(
        !scratch.path().join("--root").exists(),
        "reserved flag token must not be used as an output path"
    );
}

#[test]
fn merge_core_cli_rejects_probe_origin_in_add_entries() {
    let scratch = TempRoot::from_fixture("probe-cli-add-origin");
    let (_spec_doc, probe_doc) = simple_merge_documents();
    let bad_spec = spec(
        r#"[{
          "key": "added",
          "origin": "probe",
          "type": {"enum": ["off", "on"]},
          "default": "off",
          "metadata": {"label": "Added"}
        }]"#,
        "{}",
    );
    let (spec_path, probe_path) = write_inputs(&scratch, "origin", &bad_spec, &probe_doc);
    let error = error_document(run_binary(
        &scratch,
        &merge_args(&spec_path, &probe_path, None),
    ));
    assert_eq!(
        error.get("code").and_then(Json::as_str),
        Some("invalid_document")
    );
    assert_eq!(
        error.get("path").and_then(Json::as_str),
        Some(spec_path.to_string_lossy().as_ref())
    );
    let message = error
        .get("message")
        .and_then(Json::as_str)
        .expect("message");
    assert!(message.contains("added"), "message: {}", message);
    assert!(message.contains("origin"), "message: {}", message);
    assert!(message.contains("manual"), "message: {}", message);
    assert!(message.contains("probe"), "message: {}", message);
}

#[test]
fn merge_core_cli_reports_named_errors_without_touching_output_file() {
    let base_probe = probe(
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
    let added_present = r#"[{
      "key": "present",
      "origin": "manual",
      "type": {"enum": ["off"]},
      "default": "off",
      "metadata": {"label": "Added"}
    }]"#;
    let cases = [
        (
            "stale",
            spec("[]", r#"{"missing": {"default": "x"}}"#),
            base_probe.clone(),
            "stale_patch",
            "missing",
        ),
        (
            "redundant-add",
            spec(added_present, "{}"),
            base_probe.clone(),
            "redundant_add",
            "present",
        ),
        (
            "redundant-patch-value",
            spec("[]", r#"{"present": {"addValues": ["two"]}}"#),
            base_probe,
            "redundant_patch_value",
            "two",
        ),
    ];
    for (tag, spec_doc, probe_doc, expected_code, expected_part) in cases {
        let scratch = TempRoot::from_fixture(&format!("probe-cli-{}", tag));
        let (spec_path, probe_path) = write_inputs(&scratch, tag, &spec_doc, &probe_doc);
        let output_path = scratch.path().join("sentinel-output.json");
        fs::write(&output_path, b"keep").expect("write output sentinel");
        let error = error_document(run_binary(
            &scratch,
            &merge_args(&spec_path, &probe_path, Some(&output_path)),
        ));
        assert_eq!(
            error.get("code").and_then(Json::as_str),
            Some(expected_code)
        );
        assert_eq!(
            error.get("path").and_then(Json::as_str),
            Some(spec_path.to_string_lossy().as_ref())
        );
        let message = error
            .get("message")
            .and_then(Json::as_str)
            .expect("message");
        assert!(message.contains(expected_part), "message: {}", message);
        assert_eq!(
            fs::read(&output_path).expect("read output sentinel"),
            b"keep"
        );
    }
}
