//! A fake `nitropiectl` that answers `display status` and `display resolve` from canned files.

use crate::support::TempRoot;

use nitropod::json::parse;

use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

pub const TOOL_DOCUMENT: &str = "catalog/tools/nitropiectl-1.0.json";

const SCRIPT: &str = r#"#!/bin/sh
dir="$(dirname "$0")"
printf '%s\n' "$*" >> "$dir/calls"
if [ -f "$dir/$2.fail" ]; then
  cat "$dir/$2.fail" >&2
  exit 2
fi
cat "$dir/$2.json"
"#;

fn write_script(path: &Path) {
    let temporary = path.with_extension("tmp");
    let mut file = fs::File::create(&temporary).expect("create script");
    file.write_all(SCRIPT.as_bytes()).expect("write script");
    file.sync_all().expect("sync script");
    drop(file);
    fs::set_permissions(&temporary, fs::Permissions::from_mode(0o755)).expect("chmod script");
    fs::rename(&temporary, path).expect("publish script");
}

/// Installs the fake tool under `<root>/bin` and registers it as the `nitropiectl` tool.
/// Returns the directory that holds the canned answers (`status.json`, `resolve.json`).
pub fn install(scratch: &TempRoot) -> PathBuf {
    let bin = scratch.path().join("bin");
    fs::create_dir_all(&bin).expect("create bin");
    let tool = bin.join("nitropiectl");
    write_script(&tool);
    scratch.write_json(
        TOOL_DOCUMENT,
        &parse(&format!(
            r#"{{"schema": "nitropod.tool", "version": 1, "name": "nitropiectl",
                "release": "1.0", "exec": "{}"}}"#,
            tool.to_string_lossy()
        ))
        .expect("tool document"),
    );
    scratch.mutate(crate::support::TOOL_ALIASES_FIXTURE, |document| {
        document
            .as_object_mut()
            .and_then(|object| object.get_mut("tools"))
            .and_then(nitropod::json::Json::as_object_mut)
            .expect("tool aliases")
            .insert(
                "nitropiectl".to_string(),
                parse(r#"{"latest": "1.0"}"#).unwrap(),
            );
    });
    bin
}

/// Writes one canned answer next to the fake tool.
#[allow(dead_code)]
pub fn answer(bin: &Path, name: &str, text: &str) {
    fs::write(bin.join(name), text).expect("write canned answer");
}

/// A `display resolve` answer for the given output index and mode.
#[allow(dead_code)]
pub fn resolve_answer(index: u32, width: u32, height: u32, hz: u32) -> String {
    format!(
        r#"{{"output": {{"name": "HDMI-A-{}", "card": "/dev/dri/card1", "index": {index}}},
  "mode": {{"id": "{width}x{height}@{hz}", "width": {width}, "height": {height},
           "refreshHz": {hz}, "refreshMilliHz": {}, "interlaced": false}},
  "reason": "max"}}"#,
        index + 1,
        hz * 1000
    )
}
