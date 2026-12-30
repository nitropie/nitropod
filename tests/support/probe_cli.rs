//! Shared merge-core CLI test helpers.

#![allow(dead_code)]

use nitropod::json::{parse, Json};
use nitropod::schema;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use crate::support::TempRoot;

pub const BIN: &str = env!("CARGO_BIN_EXE_nitropod");

pub fn run_binary(scratch: &TempRoot, args: &[String]) -> Output {
    let home = scratch.path().join("home");
    let runtime = scratch.path().join("runtime");
    let tmp = scratch.path().join("tmp");
    fs::create_dir_all(&home).expect("create HOME");
    fs::create_dir_all(&runtime).expect("create XDG_RUNTIME_DIR");
    fs::create_dir_all(&tmp).expect("create TMPDIR");
    Command::new(BIN)
        .args(args)
        .current_dir(scratch.path())
        .env("HOME", &home)
        .env("XDG_RUNTIME_DIR", &runtime)
        .env("TMPDIR", &tmp)
        .output()
        .expect("run nitropod binary")
}

pub fn success_document(output: Output) -> Json {
    assert!(
        output.status.success(),
        "status {:?}, stderr: {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        output.stderr.is_empty(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).expect("stdout utf8");
    parse(&stdout).unwrap_or_else(|error| panic!("stdout is not one JSON document: {}", error))
}

pub fn error_document(output: Output) -> Json {
    assert_eq!(
        output.status.code(),
        Some(78),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        output.stdout.is_empty(),
        "stdout must be empty on error: {}",
        String::from_utf8_lossy(&output.stdout)
    );
    let stderr = String::from_utf8(output.stderr).expect("stderr utf8");
    let value = parse(stderr.trim()).unwrap_or_else(|error| {
        panic!("stderr is not one JSON document ({}): {:?}", error, stderr)
    });
    schema::validate_schema("error", &value).expect("error matches schema");
    value
}

pub fn write_inputs(
    scratch: &TempRoot,
    tag: &str,
    spec_doc: &Json,
    probe_doc: &Json,
) -> (PathBuf, PathBuf) {
    let spec_relative = format!("merge/{}-spec.json", tag);
    let probe_relative = format!("merge/{}-probe.json", tag);
    scratch.write_json(&spec_relative, spec_doc);
    scratch.write_json(&probe_relative, probe_doc);
    (
        scratch.path().join(spec_relative),
        scratch.path().join(probe_relative),
    )
}

pub fn merge_args(spec_path: &Path, probe_path: &Path, output: Option<&Path>) -> Vec<String> {
    let mut args = vec![
        "retroarch".to_string(),
        "merge-core".to_string(),
        "--spec".to_string(),
        spec_path.display().to_string(),
        "--probe".to_string(),
        probe_path.display().to_string(),
    ];
    if let Some(output) = output {
        args.push("--output".to_string());
        args.push(output.display().to_string());
    }
    args
}
