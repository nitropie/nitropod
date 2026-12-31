//! Shared template-to-core validation helpers.

#![allow(dead_code)]

use nitropod::json::Json;
use nitropod::{DocumentError, RETROARCH_TEMPLATE_SCHEMA_ID};

use crate::support::TempRoot;
use crate::support_json::{array_mut, field_mut};

pub const TEMPLATE: &str = "templates/nes/retroarch.json";
pub const FCEUMM_CORE: &str = "catalog/retroarch/cores/fceumm-fb919fb.json";
pub const FCEUMM_RELEASE: &str = "fceumm@fb919fb";

pub fn assert_invalid_template(error: &DocumentError, expected_parts: &[&str]) {
    assert_eq!(error.code(), "invalid_document");
    match error {
        DocumentError::InvalidDocument {
            location,
            schema,
            message,
        } => {
            assert_eq!(location.as_str(), TEMPLATE);
            assert_eq!(schema.as_str(), RETROARCH_TEMPLATE_SCHEMA_ID);
            for part in expected_parts {
                assert!(
                    message.contains(*part),
                    "message {:?} is missing {:?}",
                    message,
                    part
                );
            }
        }
        other => panic!("expected invalid template document, got {:?}", other),
    }
}

pub fn assert_invalid_template_excludes(error: &DocumentError, forbidden_parts: &[&str]) {
    match error {
        DocumentError::InvalidDocument { message, .. } => {
            for part in forbidden_parts {
                assert!(
                    !message.contains(*part),
                    "message {:?} unexpectedly contains {:?}",
                    message,
                    part
                );
            }
        }
        other => panic!("expected invalid template document, got {:?}", other),
    }
}

pub fn condition(path: &str, equals: &str) -> Json {
    let mut object = Json::object();
    object.insert("path", Json::String(path.to_string()));
    object.insert("equals", Json::String(equals.to_string()));
    object
}

pub fn base_rule(
    id: &str,
    trigger_path: &str,
    trigger_equals: &str,
    when: &[(&str, &str)],
) -> Json {
    let mut rule = Json::object();
    rule.insert("id", Json::String(id.to_string()));
    rule.insert("if", condition(trigger_path, trigger_equals));
    rule.insert(
        "when",
        Json::Array(
            when.iter()
                .map(|(path, equals)| condition(path, equals))
                .collect(),
        ),
    );
    rule
}

pub fn rule_requires(
    id: &str,
    trigger_path: &str,
    trigger_equals: &str,
    when: &[(&str, &str)],
    requires_path: &str,
) -> Json {
    let mut rule = base_rule(id, trigger_path, trigger_equals, when);
    let mut requires = Json::object();
    requires.insert("path", Json::String(requires_path.to_string()));
    rule.insert("requires", requires);
    rule
}

pub fn rule_implies(
    id: &str,
    trigger_path: &str,
    trigger_equals: &str,
    when: &[(&str, &str)],
    implies_path: &str,
    implies_equals: &str,
) -> Json {
    let mut rule = base_rule(id, trigger_path, trigger_equals, when);
    rule.insert("implies", condition(implies_path, implies_equals));
    rule
}

pub fn replace_rules(scratch: &TempRoot, rules: Vec<Json>) {
    scratch.mutate(TEMPLATE, |document| {
        *field_mut(document, "rules") = Json::Array(rules);
    });
}

pub fn set_core_option_origin(scratch: &TempRoot, origin: &str) {
    scratch.mutate(FCEUMM_CORE, |document| {
        let options = array_mut(field_mut(document, "options"));
        *field_mut(&mut options[0], "origin") = Json::String(origin.to_string());
    });
}

pub fn set_per_core_fceumm(scratch: &TempRoot, exposed: &[&str], fixed: &[(&str, &str)]) {
    scratch.mutate(TEMPLATE, |document| {
        let per_core = field_mut(field_mut(field_mut(document, "cores"), "perCore"), "fceumm");
        *field_mut(per_core, "exposed") = Json::Array(
            exposed
                .iter()
                .map(|key| Json::String((*key).to_string()))
                .collect(),
        );
        let mut fixed_object = Json::object();
        for (key, value) in fixed {
            fixed_object.insert(*key, Json::String((*value).to_string()));
        }
        *field_mut(per_core, "fixed") = fixed_object;
    });
}

pub fn set_per_core_fceumm_exposure(
    scratch: &TempRoot,
    expose_all: bool,
    defaults: &[(&str, &str)],
) {
    scratch.mutate(TEMPLATE, |document| {
        let per_core = field_mut(field_mut(field_mut(document, "cores"), "perCore"), "fceumm");
        if expose_all {
            per_core.insert("exposeAll", Json::Bool(true));
        }
        if !defaults.is_empty() {
            let mut defaults_object = Json::object();
            for (key, value) in defaults {
                defaults_object.insert(*key, Json::String((*value).to_string()));
            }
            per_core.insert("defaults", defaults_object);
        }
    });
}

pub fn add_second_fceumm_release(scratch: &TempRoot, drop_option: bool) {
    let mut core = scratch.read_json(FCEUMM_CORE);
    core.insert("release", Json::String("v2".to_string()));
    if drop_option {
        *field_mut(&mut core, "options") = Json::Array(Vec::new());
    }
    scratch.write_json("catalog/retroarch/cores/fceumm-v2.json", &core);
    scratch.mutate(TEMPLATE, |document| {
        let choices = array_mut(field_mut(field_mut(document, "cores"), "choices"));
        choices.push(Json::String("fceumm@v2".to_string()));
    });
}
