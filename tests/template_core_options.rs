//! Strict template-to-core per-core option validation tests.

mod support;

#[path = "support/json.rs"]
mod support_json;

#[path = "support/template.rs"]
mod template_support;

use nitropod::json::Json;
use nitropod::{DocumentError, RetroarchTemplate, Root, RETROARCH_TEMPLATE_SCHEMA_ID};

use support::TempRoot;
use support_json::{field_mut, fixture_json, object_mut};
use template_support::{
    add_second_fceumm_release, assert_invalid_template, set_core_option_origin,
    set_per_core_fceumm, FCEUMM_RELEASE, TEMPLATE,
};

fn insert_orphaned_per_core(document: &mut Json) {
    let per_core = field_mut(field_mut(document, "cores"), "perCore");
    let mut entry = Json::object();
    entry.insert("exposed", Json::Array(Vec::new()));
    entry.insert("fixed", Json::object());
    object_mut(per_core).insert("orphan-core".to_string(), entry);
}

#[test]
fn root_load_accepts_valid_manual_and_probe_option_references() {
    for origin in ["manual", "probe"] {
        let scratch = TempRoot::from_fixture(&format!("valid-core-options-{}", origin));
        set_core_option_origin(&scratch, origin);
        Root::load(scratch.path()).unwrap_or_else(|error| panic!("{}: {}", origin, error));
        set_per_core_fceumm(&scratch, &[], &[("fceumm_game_genie", "enabled")]);
        Root::load(scratch.path()).unwrap_or_else(|error| panic!("{} fixed: {}", origin, error));
    }
}

#[test]
fn root_load_rejects_missing_exposed_option_for_manual_and_probe_origins() {
    for origin in ["manual", "probe"] {
        let scratch = TempRoot::from_fixture(&format!("missing-exposed-{}", origin));
        set_core_option_origin(&scratch, origin);
        set_per_core_fceumm(&scratch, &["missing_exposed"], &[]);
        let error = Root::load(scratch.path()).expect_err("missing exposed option must fail");
        assert_invalid_template(
            &error,
            &[FCEUMM_RELEASE, "missing_exposed", "exposes unknown option"],
        );
    }
}

#[test]
fn root_load_rejects_missing_fixed_option_and_bad_fixed_value_for_manual_and_probe_origins() {
    for origin in ["manual", "probe"] {
        let scratch = TempRoot::from_fixture(&format!("missing-fixed-{}", origin));
        set_core_option_origin(&scratch, origin);
        set_per_core_fceumm(&scratch, &[], &[("missing_fixed", "enabled")]);
        let error = Root::load(scratch.path()).expect_err("missing fixed option must fail");
        assert_invalid_template(
            &error,
            &[
                FCEUMM_RELEASE,
                "missing_fixed",
                "fixes unknown option",
                "enabled",
            ],
        );

        let scratch = TempRoot::from_fixture(&format!("bad-fixed-value-{}", origin));
        set_core_option_origin(&scratch, origin);
        set_per_core_fceumm(&scratch, &[], &[("fceumm_game_genie", "bogus")]);
        let error = Root::load(scratch.path()).expect_err("invalid fixed value must fail");
        assert_invalid_template(
            &error,
            &[FCEUMM_RELEASE, "fceumm_game_genie", "bogus", "fixes option"],
        );
    }
}

#[test]
fn root_load_rejects_orphaned_per_core_name() {
    let scratch = TempRoot::from_fixture("orphan-per-core");
    scratch.mutate(TEMPLATE, insert_orphaned_per_core);
    let error = Root::load(scratch.path()).expect_err("orphaned perCore name must fail");
    assert_invalid_template(&error, &["orphan-core", "perCore"]);
}

#[test]
fn retroarch_template_parser_rejects_orphaned_per_core_name() {
    let mut document = fixture_json(TEMPLATE);
    insert_orphaned_per_core(&mut document);
    let error = RetroarchTemplate::from_json(&document)
        .expect_err("orphaned perCore name must fail to parse");
    assert_eq!(error.code(), "invalid_document");
    assert_eq!(
        error,
        DocumentError::InvalidDocument {
            location: "<json>".to_string(),
            schema: RETROARCH_TEMPLATE_SCHEMA_ID.to_string(),
            message: "perCore names core \"orphan-core\" which is not in choices".to_string(),
        }
    );
}

#[test]
fn root_load_checks_every_resolved_release_of_multi_version_core_choices() {
    let valid = TempRoot::from_fixture("multiversion-valid");
    add_second_fceumm_release(&valid, false);
    Root::load(valid.path()).expect("both releases define the referenced option");

    let exposed = TempRoot::from_fixture("multiversion-dropped-exposed");
    add_second_fceumm_release(&exposed, true);
    let error = Root::load(exposed.path()).expect_err("dropped exposed option in v2 must fail");
    assert_invalid_template(
        &error,
        &["fceumm@v2", "fceumm_game_genie", "exposes unknown option"],
    );

    let fixed = TempRoot::from_fixture("multiversion-dropped-fixed");
    add_second_fceumm_release(&fixed, true);
    set_per_core_fceumm(&fixed, &[], &[("fceumm_game_genie", "enabled")]);
    let error = Root::load(fixed.path()).expect_err("dropped fixed option in v2 must fail");
    assert_invalid_template(
        &error,
        &["fceumm@v2", "fceumm_game_genie", "fixes unknown option"],
    );

    let rule = TempRoot::from_fixture("multiversion-dropped-rule");
    add_second_fceumm_release(&rule, true);
    set_per_core_fceumm(&rule, &[], &[]);
    let error = Root::load(rule.path()).expect_err("dropped rule option in v2 must fail");
    assert_invalid_template(
        &error,
        &["game_genie_rom_required", "fceumm@v2", "fceumm_game_genie"],
    );
}
