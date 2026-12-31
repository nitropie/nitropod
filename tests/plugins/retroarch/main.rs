//! Strict template-to-core rule option validation tests.

mod core_exposure;
mod core_exposure_consumers;
mod core_options_mapping;
mod core_options_schema;
mod core_options_validation;
mod display;
mod engines;
mod merge_cli;
mod merge_cli_errors;
mod merge_default_resolution;
mod merge_multi;
mod merge_override_errors;
mod merge_patch;
mod retroarch;
mod template_core_options;
mod value_labels;

#[path = "../../support/mod.rs"]
mod support;

#[path = "../../support/core_options.rs"]
mod core_options_support;

#[path = "../../support/merge_cli.rs"]
mod merge_cli_support;

#[path = "../../support/json.rs"]
mod support_json;

#[path = "../../support/template.rs"]
mod template_support;

use nitropod::Root;

use support::TempRoot;
use template_support::{
    assert_invalid_template, assert_invalid_template_excludes, replace_rules, rule_implies,
    rule_requires, set_core_option_origin, FCEUMM_RELEASE,
};

const RULE_ID: &str = "bad_rule";
const OPTION_PATH: &str = "coreOptions.fceumm.fceumm_game_genie";

#[test]
fn root_load_accepts_valid_core_option_references_across_all_rule_branches() {
    for origin in ["manual", "probe"] {
        let scratch = TempRoot::from_fixture(&format!("valid-rule-branches-{}", origin));
        set_core_option_origin(&scratch, origin);
        replace_rules(
            &scratch,
            vec![
                rule_requires(
                    "core_trigger_requires",
                    OPTION_PATH,
                    "enabled",
                    &[(OPTION_PATH, "disabled")],
                    OPTION_PATH,
                ),
                rule_implies(
                    "core_when_implies",
                    "config.video_threaded",
                    "true",
                    &[(OPTION_PATH, "enabled")],
                    OPTION_PATH,
                    "disabled",
                ),
            ],
        );
        Root::load(scratch.path()).unwrap_or_else(|error| panic!("{}: {}", origin, error));
    }
}

#[test]
fn root_load_rejects_invalid_core_option_references_across_all_rule_branches() {
    let cases = vec![
        (
            "trigger unknown core",
            rule_requires(
                RULE_ID,
                "coreOptions.ghost_core.fceumm_game_genie",
                "enabled",
                &[],
                "systemFiles.gamegenie",
            ),
            vec![
                RULE_ID,
                "ghost_core",
                "coreOptions.ghost_core.fceumm_game_genie",
                "enabled",
            ],
        ),
        (
            "trigger unknown key",
            rule_requires(
                RULE_ID,
                "coreOptions.fceumm.ghost_key",
                "enabled",
                &[],
                "systemFiles.gamegenie",
            ),
            vec![RULE_ID, FCEUMM_RELEASE, "ghost_key", "enabled"],
        ),
        (
            "trigger bad equals",
            rule_requires(
                RULE_ID,
                OPTION_PATH,
                "sometimes",
                &[],
                "systemFiles.gamegenie",
            ),
            vec![RULE_ID, FCEUMM_RELEASE, "fceumm_game_genie", "sometimes"],
        ),
        (
            "when unknown core",
            rule_requires(
                RULE_ID,
                "config.video_threaded",
                "true",
                &[
                    ("config.video_threaded", "false"),
                    ("coreOptions.ghost_core.fceumm_game_genie", "enabled"),
                ],
                "systemFiles.gamegenie",
            ),
            vec![
                RULE_ID,
                "ghost_core",
                "coreOptions.ghost_core.fceumm_game_genie",
                "enabled",
            ],
        ),
        (
            "when unknown key",
            rule_requires(
                RULE_ID,
                "config.video_threaded",
                "true",
                &[
                    ("config.video_threaded", "false"),
                    ("coreOptions.fceumm.ghost_key", "enabled"),
                ],
                "systemFiles.gamegenie",
            ),
            vec![RULE_ID, FCEUMM_RELEASE, "ghost_key", "enabled"],
        ),
        (
            "when bad equals",
            rule_requires(
                RULE_ID,
                "config.video_threaded",
                "true",
                &[
                    ("config.video_threaded", "false"),
                    (OPTION_PATH, "sometimes"),
                ],
                "systemFiles.gamegenie",
            ),
            vec![RULE_ID, FCEUMM_RELEASE, "fceumm_game_genie", "sometimes"],
        ),
        (
            "requires unknown core",
            rule_requires(
                RULE_ID,
                "config.video_threaded",
                "true",
                &[],
                "coreOptions.ghost_core.fceumm_game_genie",
            ),
            vec![
                RULE_ID,
                "ghost_core",
                "coreOptions.ghost_core.fceumm_game_genie",
            ],
        ),
        (
            "requires unknown key",
            rule_requires(
                RULE_ID,
                "config.video_threaded",
                "true",
                &[],
                "coreOptions.fceumm.ghost_key",
            ),
            vec![RULE_ID, FCEUMM_RELEASE, "ghost_key"],
        ),
        (
            "implies unknown core",
            rule_implies(
                RULE_ID,
                "config.video_threaded",
                "true",
                &[],
                "coreOptions.ghost_core.fceumm_game_genie",
                "enabled",
            ),
            vec![
                RULE_ID,
                "ghost_core",
                "coreOptions.ghost_core.fceumm_game_genie",
                "enabled",
            ],
        ),
        (
            "implies unknown key",
            rule_implies(
                RULE_ID,
                "config.video_threaded",
                "true",
                &[],
                "coreOptions.fceumm.ghost_key",
                "enabled",
            ),
            vec![RULE_ID, FCEUMM_RELEASE, "ghost_key", "enabled"],
        ),
        (
            "implies bad equals",
            rule_implies(
                RULE_ID,
                "config.video_threaded",
                "true",
                &[],
                OPTION_PATH,
                "sometimes",
            ),
            vec![RULE_ID, FCEUMM_RELEASE, "fceumm_game_genie", "sometimes"],
        ),
    ];
    for (label, rule, expected_parts) in cases {
        let scratch = TempRoot::from_fixture(&format!("rule-{}", label));
        replace_rules(&scratch, vec![rule]);
        let error = Root::load(scratch.path()).expect_err("invalid rule reference must fail");
        assert_invalid_template(&error, &expected_parts);
        if label.starts_with("requires") {
            assert_invalid_template_excludes(&error, &["with value"]);
        }
    }
}
