//! Resolved core exposure and per-core exposeAll and defaults tests.

use crate::support;

use crate::support_json;

use crate::template_support;

use nitropod::json::{parse, Json};
use nitropod::{
    CoreExposure, ExposedOption, ExposureKind, ResolvedCoreExposure, RetroarchCore,
    RetroarchTemplate, Root,
};

use std::collections::BTreeMap;

use support::TempRoot;
use support_json::{field_mut, fixture_json, object_mut};
use template_support::{
    assert_invalid_template, set_per_core_fceumm, set_per_core_fceumm_exposure, FCEUMM_CORE,
    FCEUMM_RELEASE, TEMPLATE,
};

const OPTION_KEY: &str = "fceumm_game_genie";

type Edit = fn(&mut Json);

fn core() -> RetroarchCore {
    let document = parse(
        r#"{
          "schema": "nitropod.retroarch.core",
          "version": 1,
          "name": "sample",
          "release": "1.0",
          "metadata": {"displayName": "Sample"},
          "library": "/cores/sample_libretro.so",
          "supportedExtensions": ["bin"],
          "options": [
            {"key": "alpha", "origin": "probe", "type": {"enum": ["off", "on"]}, "default": "off", "metadata": {"label": "Alpha"}},
            {"key": "helper", "origin": "manual", "type": {"enum": ["off", "on"]}, "default": "off", "metadata": {"label": "Helper"}, "apply": {}},
            {"key": "action", "origin": "manual", "type": {"enum": ["off", "on"]}, "default": "off", "metadata": {"label": "Action"}, "apply": {"on": [{"action": "addArgs", "args": ["-x"]}]}},
            {"key": "beta", "origin": "manual", "type": {"enum": ["low", "high"]}, "default": "low", "metadata": {"label": "Beta"}},
            {"key": "pinned", "origin": "probe", "type": {"enum": ["off", "on"]}, "default": "off", "metadata": {"label": "Pinned"}},
            {"key": "gamma", "origin": "probe", "type": {"enum": ["off", "on"]}, "default": "on", "metadata": {"label": "Gamma"}}
          ]
        }"#,
    )
    .expect("core json");
    RetroarchCore::from_json(&document).expect("core parses")
}

fn exposure(
    exposed: &[&str],
    fixed: &[(&str, &str)],
    expose_all: bool,
    defaults: &[(&str, &str)],
) -> CoreExposure {
    let pairs = |items: &[(&str, &str)]| -> BTreeMap<String, String> {
        items
            .iter()
            .map(|(key, value)| ((*key).to_string(), (*value).to_string()))
            .collect()
    };
    CoreExposure {
        exposed: exposed.iter().map(|key| (*key).to_string()).collect(),
        fixed: pairs(fixed),
        expose_all,
        defaults: pairs(defaults),
    }
}

fn summary<'a>(resolved: &ResolvedCoreExposure<'a>) -> Vec<(&'a str, ExposureKind)> {
    resolved
        .entries()
        .iter()
        .map(|entry| (entry.key, entry.kind))
        .collect()
}

#[test]
fn resolver_lists_explicit_entries_in_declared_order_then_implicit_in_catalog_order() {
    let core = core();
    let exposure = exposure(&["gamma", "alpha"], &[], true, &[]);

    let resolved = ResolvedCoreExposure::new(&exposure, &core);

    assert_eq!(
        summary(&resolved),
        [
            ("gamma", ExposureKind::Explicit),
            ("alpha", ExposureKind::Explicit),
            ("beta", ExposureKind::Implicit),
            ("pinned", ExposureKind::Implicit),
        ]
    );
}

#[test]
fn resolver_excludes_fixed_options_from_the_implicit_set() {
    let core = core();
    let exposure = exposure(&[], &[("pinned", "on")], true, &[]);

    let resolved = ResolvedCoreExposure::new(&exposure, &core);

    assert!(!resolved.contains("pinned"));
    assert!(resolved.contains("gamma"));
}

#[test]
fn resolver_excludes_apply_backed_options_unless_explicit_even_with_an_empty_apply_map() {
    let core = core();
    let implicit_only = exposure(&[], &[], true, &[]);
    let with_explicit = exposure(&["helper", "action"], &[], true, &[]);

    let resolved = ResolvedCoreExposure::new(&implicit_only, &core);
    assert!(!resolved.contains("helper"));
    assert!(!resolved.contains("action"));

    let resolved = ResolvedCoreExposure::new(&with_explicit, &core);
    assert_eq!(
        summary(&resolved)[..2],
        [
            ("helper", ExposureKind::Explicit),
            ("action", ExposureKind::Explicit)
        ]
    );
}

#[test]
fn resolver_treats_a_manual_origin_plain_option_as_implicit() {
    let core = core();
    let exposure = exposure(&[], &[], true, &[]);

    let resolved = ResolvedCoreExposure::new(&exposure, &core);

    assert!(summary(&resolved).contains(&("beta", ExposureKind::Implicit)));
}

#[test]
fn resolver_exposes_nothing_implicit_without_expose_all() {
    let core = core();
    let exposure = exposure(&["alpha"], &[], false, &[]);

    let resolved = ResolvedCoreExposure::new(&exposure, &core);

    assert_eq!(summary(&resolved), [("alpha", ExposureKind::Explicit)]);
}

#[test]
fn resolver_applies_template_defaults_over_catalog_defaults() {
    let core = core();
    let exposure = exposure(&["alpha"], &[], true, &[("alpha", "on"), ("beta", "high")]);

    let resolved = ResolvedCoreExposure::new(&exposure, &core);

    let entry = |key: &str| -> ExposedOption<'_> {
        *resolved
            .entries()
            .iter()
            .find(|entry| entry.key == key)
            .expect("entry")
    };
    assert_eq!(entry("alpha").effective_default, "on");
    assert!(entry("alpha").has_template_default);
    assert_eq!(entry("beta").effective_default, "high");
    assert!(entry("beta").has_template_default);
    assert_eq!(entry("gamma").effective_default, "on");
    assert!(!entry("gamma").has_template_default);
    assert_eq!(entry("pinned").effective_default, "off");
    assert!(!entry("pinned").has_template_default);
}

#[test]
fn resolver_is_a_no_op_when_the_core_has_no_implicit_candidates() {
    let core = core();
    let everything = ["alpha", "helper", "action", "beta", "pinned", "gamma"];
    let exposure = exposure(&everything, &[], true, &[]);

    let resolved = ResolvedCoreExposure::new(&exposure, &core);

    assert_eq!(resolved.entries().len(), everything.len());
    assert!(resolved
        .entries()
        .iter()
        .all(|entry| entry.kind == ExposureKind::Explicit));
}

#[test]
fn template_without_the_new_fields_parses_with_defaults() {
    let template = RetroarchTemplate::from_json(&fixture_json(TEMPLATE)).expect("template");

    let per_core = template.cores.per_core.get("fceumm").expect("fceumm entry");

    assert!(!per_core.expose_all);
    assert!(per_core.defaults.is_empty());
}

#[test]
fn template_parses_expose_all_and_defaults() {
    let mut document = fixture_json(TEMPLATE);
    let per_core = field_mut(field_mut(&mut document, "cores"), "perCore");
    let entry = field_mut(per_core, "fceumm");
    entry.insert("exposeAll", Json::Bool(true));
    let mut defaults = Json::object();
    defaults.insert(OPTION_KEY, Json::String("enabled".to_string()));
    entry.insert("defaults", defaults);

    let template = RetroarchTemplate::from_json(&document).expect("template");

    let per_core = template.cores.per_core.get("fceumm").expect("fceumm entry");
    assert!(per_core.expose_all);
    assert_eq!(
        per_core.defaults.get(OPTION_KEY).map(String::as_str),
        Some("enabled")
    );
}

#[test]
fn template_rejects_malformed_expose_all_and_defaults_and_top_level_placement() {
    let edits: [(&str, Edit); 3] = [
        ("non-boolean exposeAll", |entry: &mut Json| {
            entry.insert("exposeAll", Json::String("yes".into()))
        }),
        ("non-string default", |entry: &mut Json| {
            let mut defaults = Json::object();
            defaults.insert(OPTION_KEY, Json::Number(1));
            entry.insert("defaults", defaults);
        }),
        ("non-object defaults", |entry: &mut Json| {
            entry.insert("defaults", Json::Array(Vec::new()))
        }),
    ];
    for (label, edit) in edits {
        let mut document = fixture_json(TEMPLATE);
        edit(field_mut(
            field_mut(field_mut(&mut document, "cores"), "perCore"),
            "fceumm",
        ));
        assert!(
            RetroarchTemplate::from_json(&document).is_err(),
            "{} was accepted",
            label
        );
    }
    let mut document = fixture_json(TEMPLATE);
    field_mut(&mut document, "config").insert("exposeAll", Json::Bool(true));
    assert!(RetroarchTemplate::from_json(&document).is_err());
    let mut document = fixture_json(TEMPLATE);
    field_mut(&mut document, "config").insert("defaults", Json::object());
    assert!(RetroarchTemplate::from_json(&document).is_err());
}

#[test]
fn template_rejects_dotted_defaults_keys() {
    let mut document = fixture_json(TEMPLATE);
    let entry = field_mut(
        field_mut(field_mut(&mut document, "cores"), "perCore"),
        "fceumm",
    );
    let mut defaults = Json::object();
    defaults.insert("dotted.key", Json::String("enabled".to_string()));
    entry.insert("defaults", defaults);

    let error = RetroarchTemplate::from_json(&document).expect_err("dotted key");

    assert!(error.to_string().contains("must not contain dots"));
}

#[test]
fn root_load_accepts_defaults_for_explicit_and_implicit_options() {
    let explicit = TempRoot::from_fixture("defaults-explicit");
    set_per_core_fceumm(&explicit, &[OPTION_KEY], &[]);
    set_per_core_fceumm_exposure(&explicit, false, &[(OPTION_KEY, "enabled")]);
    Root::load(explicit.path()).expect("default for an explicit option");

    let implicit = TempRoot::from_fixture("defaults-implicit");
    set_per_core_fceumm(&implicit, &[], &[]);
    set_per_core_fceumm_exposure(&implicit, true, &[(OPTION_KEY, "enabled")]);
    Root::load(implicit.path()).expect("default for an implicit option");
}

#[test]
fn root_load_rejects_defaults_for_unknown_options() {
    let scratch = TempRoot::from_fixture("defaults-unknown");
    set_per_core_fceumm(&scratch, &[OPTION_KEY], &[]);
    set_per_core_fceumm_exposure(&scratch, true, &[("ghost_option", "enabled")]);

    let error = Root::load(scratch.path()).expect_err("unknown default key");

    assert_invalid_template(
        &error,
        &[
            FCEUMM_RELEASE,
            "sets a default for unknown option",
            "ghost_option",
        ],
    );
}

#[test]
fn root_load_rejects_defaults_for_options_that_are_not_exposed() {
    let scratch = TempRoot::from_fixture("defaults-not-exposed");
    set_per_core_fceumm(&scratch, &[], &[]);
    set_per_core_fceumm_exposure(&scratch, false, &[(OPTION_KEY, "enabled")]);

    let error = Root::load(scratch.path()).expect_err("unexposed default key");

    assert_invalid_template(&error, &[FCEUMM_RELEASE, OPTION_KEY, "that is not exposed"]);
}

#[test]
fn root_load_rejects_defaults_for_apply_backed_options_that_are_not_explicit() {
    let scratch = TempRoot::from_fixture("defaults-apply-backed");
    scratch.mutate(FCEUMM_CORE, |document| {
        let options = field_mut(document, "options");
        let Json::Array(items) = options else {
            panic!("options must be an array");
        };
        object_mut(&mut items[0]).insert("apply".to_string(), Json::object());
    });
    set_per_core_fceumm(&scratch, &[], &[]);
    set_per_core_fceumm_exposure(&scratch, true, &[(OPTION_KEY, "enabled")]);

    let error = Root::load(scratch.path()).expect_err("apply-backed implicit default");

    assert_invalid_template(&error, &[FCEUMM_RELEASE, OPTION_KEY, "that is not exposed"]);

    set_per_core_fceumm(&scratch, &[OPTION_KEY], &[]);
    Root::load(scratch.path()).expect("explicit apply-backed option accepts a default");
}

#[test]
fn root_load_rejects_defaults_for_fixed_options() {
    let scratch = TempRoot::from_fixture("defaults-fixed");
    set_per_core_fceumm(&scratch, &[], &[(OPTION_KEY, "enabled")]);
    set_per_core_fceumm_exposure(&scratch, true, &[(OPTION_KEY, "enabled")]);

    let error = Root::load(scratch.path()).expect_err("fixed default key");

    assert_invalid_template(&error, &[FCEUMM_RELEASE, "for fixed option", OPTION_KEY]);
}

#[test]
fn root_load_rejects_defaults_outside_the_option_enum() {
    let scratch = TempRoot::from_fixture("defaults-bad-value");
    set_per_core_fceumm(&scratch, &[OPTION_KEY], &[]);
    set_per_core_fceumm_exposure(&scratch, false, &[(OPTION_KEY, "bogus")]);

    let error = Root::load(scratch.path()).expect_err("bad default value");

    assert_invalid_template(
        &error,
        &[FCEUMM_RELEASE, OPTION_KEY, "with unknown value", "bogus"],
    );
}
