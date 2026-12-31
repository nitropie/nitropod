//! Real-binary merge-core CLI success and argument tests.

use crate::support;

use crate::core_options_support;

use crate::merge_cli_support;

use nitropod::json::{parse, Json};

use std::fs;
use std::path::PathBuf;

use core_options_support::{core_options, merge_one, spec};
use merge_cli_support::{error_document, merge_args, run_binary, success_document, write_inputs};
use support::TempRoot;

fn simple_merge_documents() -> (Json, Json) {
    let probe_doc = core_options(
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
fn merge_core_cli_writes_stdout_or_output_file_without_root() {
    let scratch = TempRoot::from_fixture("merge-cli-output");
    let (spec_doc, probe_doc) = simple_merge_documents();
    let (spec_path, probe_path) = write_inputs(&scratch, "output", &spec_doc, &probe_doc);
    let expected = merge_one(&spec_doc, &probe_doc).expect("library merge");
    let expected_text = format!("{}\n", expected.to_pretty_string());

    let output = run_binary(&scratch, &merge_args(&spec_path, &probe_path, None));
    let stdout = output.stdout.clone();
    let document = success_document(output);
    assert_eq!(document, expected);
    assert_eq!(
        String::from_utf8(stdout).expect("stdout utf8"),
        expected_text
    );

    let output_dir = scratch.path().join("out");
    fs::create_dir_all(&output_dir).expect("create output directory");
    let output_path = output_dir.join("core.json");
    let args = vec![
        "retroarch".to_string(),
        "merge-core".to_string(),
        "--output".to_string(),
        output_path.display().to_string(),
        spec_path.display().to_string(),
        probe_path.display().to_string(),
    ];
    let output = run_binary(&scratch, &args);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        output.stdout.is_empty(),
        "stdout must be empty with --output"
    );
    assert!(output.stderr.is_empty());
    let written = fs::read_to_string(&output_path).expect("read output file");
    assert_eq!(written, expected_text);
    assert_eq!(parse(&written).expect("output JSON"), expected);
}

#[test]
fn merge_core_cli_zero_options_emits_single_stderr_note_and_succeeds() {
    let scratch = TempRoot::from_fixture("merge-cli-zero-options");
    let probe_doc = core_options("[]");
    let add = r#"[{
      "key": "manual_only",
      "origin": "manual",
      "type": {"enum": ["off", "on"]},
      "default": "off",
      "metadata": {"label": "Manual only"}
    }]"#;
    let spec_doc = spec(add, "{}");
    let (spec_path, probe_path) = write_inputs(&scratch, "zero", &spec_doc, &probe_doc);
    let expected = merge_one(&spec_doc, &probe_doc).expect("library merge");

    let output = run_binary(&scratch, &merge_args(&spec_path, &probe_path, None));
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stderr).expect("stderr utf8"),
        "note: probe reported 0 core options\n"
    );
    let stdout = String::from_utf8(output.stdout).expect("stdout utf8");
    assert_eq!(parse(&stdout).expect("stdout JSON"), expected);

    let output_path: PathBuf = scratch.path().join("zero-output.json");
    let args = merge_args(&spec_path, &probe_path, Some(&output_path));
    let output = run_binary(&scratch, &args);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stdout.is_empty());
    assert_eq!(
        String::from_utf8(output.stderr).expect("stderr utf8"),
        "note: probe reported 0 core options\n"
    );
    assert_eq!(
        parse(&fs::read_to_string(&output_path).expect("read output")).expect("file JSON"),
        expected
    );
}

#[test]
fn merge_core_cli_rejects_root_with_merge_core_and_usage_errors() {
    let scratch = TempRoot::from_fixture("merge-cli-root-rejection");
    let (spec_doc, probe_doc) = simple_merge_documents();
    let (spec_path, probe_path) = write_inputs(&scratch, "root", &spec_doc, &probe_doc);
    let root = scratch.path().display().to_string();
    let spec = spec_path.display().to_string();
    let probe = probe_path.display().to_string();

    for (after_command, args) in [
        (
            false,
            vec![
                "--root".to_string(),
                root.clone(),
                "retroarch".to_string(),
                "merge-core".to_string(),
                spec.clone(),
                probe.clone(),
            ],
        ),
        (
            true,
            vec![
                "retroarch".to_string(),
                "merge-core".to_string(),
                "--root".to_string(),
                root,
                spec.clone(),
                probe.clone(),
            ],
        ),
    ] {
        let error = error_document(run_binary(&scratch, &args));
        assert_eq!(error.get("code").and_then(Json::as_str), Some("usage"));
        let message = error
            .get("message")
            .and_then(Json::as_str)
            .expect("message");
        assert!(message.ends_with("does not accept --root"), "{}", message);
        assert_eq!(message.contains("merge-core"), after_command);
    }

    let error = error_document(run_binary(
        &scratch,
        &["retroarch".to_string(), "merge-core".to_string()],
    ));
    assert_eq!(error.get("code").and_then(Json::as_str), Some("usage"));
    assert!(error
        .get("message")
        .and_then(Json::as_str)
        .expect("message")
        .contains("<spec.json>"));

    let spec_only = vec![
        "retroarch".to_string(),
        "merge-core".to_string(),
        spec.clone(),
    ];
    let error = error_document(run_binary(&scratch, &spec_only));
    assert_eq!(error.get("code").and_then(Json::as_str), Some("usage"));
    assert!(error
        .get("message")
        .and_then(Json::as_str)
        .expect("message")
        .contains("at least one <core-options.json>"));

    let duplicate = vec![
        "retroarch".to_string(),
        "merge-core".to_string(),
        "--output".to_string(),
        "first.json".to_string(),
        "--output".to_string(),
        "second.json".to_string(),
        spec,
        probe,
    ];
    let error = error_document(run_binary(&scratch, &duplicate));
    assert_eq!(error.get("code").and_then(Json::as_str), Some("usage"));
    assert!(error
        .get("message")
        .and_then(Json::as_str)
        .expect("message")
        .contains("--output may be given only once"));
    assert!(!scratch.path().join("first.json").exists());
}

#[test]
fn merge_core_cli_rejects_the_retired_spec_and_probe_flags() {
    let scratch = TempRoot::from_fixture("merge-cli-retired-flags");
    let (spec_doc, probe_doc) = simple_merge_documents();
    let (spec_path, probe_path) = write_inputs(&scratch, "retired", &spec_doc, &probe_doc);
    for flag in ["--spec", "--probe"] {
        let args = vec![
            "retroarch".to_string(),
            "merge-core".to_string(),
            flag.to_string(),
            spec_path.display().to_string(),
            probe_path.display().to_string(),
        ];
        let error = error_document(run_binary(&scratch, &args));
        assert_eq!(error.get("code").and_then(Json::as_str), Some("usage"));
        assert_eq!(
            error.get("message").and_then(Json::as_str),
            Some(format!("unexpected argument \"{}\"", flag).as_str())
        );
    }
}

#[test]
fn top_level_merge_core_is_rejected() {
    let scratch = TempRoot::from_fixture("merge-cli-top-level");
    let (spec_doc, probe_doc) = simple_merge_documents();
    let (spec_path, probe_path) = write_inputs(&scratch, "top-level", &spec_doc, &probe_doc);
    let args = vec![
        "merge-core".to_string(),
        spec_path.display().to_string(),
        probe_path.display().to_string(),
    ];
    let output = run_binary(&scratch, &args);
    let error = error_document(output);
    assert_eq!(error.get("code").and_then(Json::as_str), Some("usage"));

    let rooted = vec![
        "--root".to_string(),
        scratch.path().display().to_string(),
        "merge-core".to_string(),
    ];
    let error = error_document(run_binary(&scratch, &rooted));
    assert_eq!(error.get("code").and_then(Json::as_str), Some("usage"));
}
