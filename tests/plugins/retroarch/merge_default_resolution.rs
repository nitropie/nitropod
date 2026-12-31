//! Default resolution tests for merge-core.

use crate::core_options_support::{
    assert_merge_error, core_options, merge_one, option_json, spec_for,
};
use crate::merge_cli_support::{merge_args, run_binary, write_inputs};
use crate::support::TempRoot;

use nitropod::json::{parse, Json};

const VALUES: &str = r#"[{"value":"first","label":null},{"value":"second","label":null}]"#;

fn probe_with_defaults() -> Json {
    let options = [
        option_json("declared_null", None, VALUES),
        option_json("declared_empty", Some(""), VALUES),
        option_json("declared_missing", Some("disabled"), VALUES),
        option_json("declared_member", Some("second"), VALUES),
    ];
    core_options(&format!("[{}]", options.join(",")))
}

fn defaults_of(document: &Json) -> Vec<(String, String)> {
    document
        .get("options")
        .and_then(Json::as_array)
        .expect("options")
        .iter()
        .map(|option| {
            (
                option
                    .get("key")
                    .and_then(Json::as_str)
                    .expect("key")
                    .to_string(),
                option
                    .get("default")
                    .and_then(Json::as_str)
                    .expect("default")
                    .to_string(),
            )
        })
        .collect()
}

fn pairs(items: &[(&str, &str)]) -> Vec<(String, String)> {
    items
        .iter()
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect()
}

#[test]
fn merge_core_resolves_null_empty_and_non_member_defaults_to_the_first_value() {
    let spec_doc = spec_for("resolver", "1.0", "[]", "{}");
    let document = merge_one(&spec_doc, &probe_with_defaults()).expect("merge");
    assert_eq!(
        defaults_of(&document),
        pairs(&[
            ("declared_null", "first"),
            ("declared_empty", "first"),
            ("declared_missing", "first"),
            ("declared_member", "second"),
        ])
    );
}

#[test]
fn merge_core_cli_notes_each_resolved_default_naming_core_key_declared_and_chosen_value() {
    let scratch = TempRoot::from_fixture("merge-default-notes");
    let spec_doc = spec_for("resolver", "1.0", "[]", "{}");
    let (spec_path, probe_path) =
        write_inputs(&scratch, "notes", &spec_doc, &probe_with_defaults());
    let output = run_binary(&scratch, &merge_args(&spec_path, &probe_path, None));
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stderr).expect("stderr utf8"),
        concat!(
            "note: core \"resolver\" option \"declared_null\" declared default null is not among its values; using \"first\"\n",
            "note: core \"resolver\" option \"declared_empty\" declared default \"\" is not among its values; using \"first\"\n",
            "note: core \"resolver\" option \"declared_missing\" declared default \"disabled\" is not among its values; using \"first\"\n",
        )
    );
    let stdout = String::from_utf8(output.stdout).expect("stdout utf8");
    let document = parse(&stdout).expect("stdout JSON");
    assert_eq!(
        defaults_of(&document),
        pairs(&[
            ("declared_null", "first"),
            ("declared_empty", "first"),
            ("declared_missing", "first"),
            ("declared_member", "second"),
        ])
    );
}

#[test]
fn merge_core_cli_stays_silent_when_every_declared_default_is_a_member() {
    let scratch = TempRoot::from_fixture("merge-default-silent");
    let spec_doc = spec_for("resolver", "1.0", "[]", "{}");
    let probe_doc = core_options(&format!(
        "[{}]",
        option_json("declared_member", Some("second"), VALUES)
    ));
    let (spec_path, probe_path) = write_inputs(&scratch, "silent", &spec_doc, &probe_doc);
    let output = run_binary(&scratch, &merge_args(&spec_path, &probe_path, None));
    assert!(output.status.success());
    assert!(
        output.stderr.is_empty(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn merge_core_still_rejects_options_without_values() {
    let probe_doc = core_options(&format!("[{}]", option_json("empty", Some("a"), "[]")));
    assert_merge_error(
        &spec_for("resolver", "1.0", "[]", "{}"),
        &probe_doc,
        "invalid_document",
        &["$.options[0].values: array has fewer than 1 items"],
    );
}
