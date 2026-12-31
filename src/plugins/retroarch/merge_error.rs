//! The merge-core error type and the accessors shared by the merge modules.

use crate::document::{option_key_has_dots, option_key_is_path_safe};
use crate::json::{self, Json};

use std::collections::BTreeMap;
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InputKind {
    CoreOptions(usize),
    Spec,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MergeCoreError {
    code: &'static str,
    message: String,
    input: InputKind,
}

impl MergeCoreError {
    pub fn code(&self) -> &'static str {
        self.code
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    pub(crate) fn input(&self) -> InputKind {
        self.input
    }

    pub(super) fn invalid(input: InputKind, message: impl Into<String>) -> Self {
        MergeCoreError {
            code: "invalid_document",
            message: message.into(),
            input,
        }
    }

    pub(super) fn named(code: &'static str, input: InputKind, message: impl Into<String>) -> Self {
        MergeCoreError {
            code,
            message: message.into(),
            input,
        }
    }
}

impl fmt::Display for MergeCoreError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for MergeCoreError {}

pub(super) fn as_object<'a>(
    value: &'a Json,
    what: &str,
    input: InputKind,
) -> Result<&'a BTreeMap<String, Json>, MergeCoreError> {
    json::require_object(value, what).map_err(|message| MergeCoreError::invalid(input, message))
}

pub(super) fn as_array<'a>(
    value: &'a Json,
    what: &str,
    input: InputKind,
) -> Result<&'a [Json], MergeCoreError> {
    json::require_array(value, what).map_err(|message| MergeCoreError::invalid(input, message))
}

pub(super) fn as_string<'a>(
    value: &'a Json,
    what: &str,
    input: InputKind,
) -> Result<&'a str, MergeCoreError> {
    json::require_string(value, what).map_err(|message| MergeCoreError::invalid(input, message))
}

pub(super) fn optional_nullable_string(
    value: Option<&Json>,
    what: &str,
    input: InputKind,
) -> Result<Option<String>, MergeCoreError> {
    match value {
        None | Some(Json::Null) => Ok(None),
        Some(Json::String(text)) => Ok(Some(text.clone())),
        Some(_) => Err(MergeCoreError::invalid(
            input,
            format!("{} must be a string or null", what),
        )),
    }
}

pub(super) fn reject_unknown_fields(
    object: &BTreeMap<String, Json>,
    allowed: &[&str],
    what: &str,
    input: InputKind,
) -> Result<(), MergeCoreError> {
    json::reject_unknown_fields(object, allowed, what)
        .map_err(|message| MergeCoreError::invalid(input, message))
}

pub(super) fn validate_option_key(
    key: &str,
    context: &str,
    input: InputKind,
) -> Result<(), MergeCoreError> {
    if key.is_empty() {
        return Err(MergeCoreError::invalid(
            input,
            format!("{} key must not be empty", context),
        ));
    }
    if option_key_has_dots(key) {
        return Err(MergeCoreError::invalid(
            input,
            format!("{} key \"{}\" must not contain dots", context, key),
        ));
    }
    if !option_key_is_path_safe(key) {
        return Err(MergeCoreError::invalid(
            input,
            format!("{} key \"{}\" must be a path-safe name", context, key),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rejection(key: &str) -> String {
        validate_option_key(key, "option", InputKind::CoreOptions(0))
            .expect_err("the key must be rejected")
            .message()
            .to_string()
    }

    #[test]
    fn option_keys_pass_the_option_rule_when_plain() {
        for key in ["plain", "with-dash_and_underscore", "UPPER 9", "é"] {
            assert_eq!(
                validate_option_key(key, "option", InputKind::CoreOptions(0)),
                Ok(())
            );
        }
    }

    #[test]
    fn option_keys_are_rejected_with_the_rule_that_applies_first() {
        assert_eq!(rejection(""), "option key must not be empty");
        assert_eq!(rejection("a.b"), "option key \"a.b\" must not contain dots");
        for key in ["a/b", "a\\b", "a\0b"] {
            assert_eq!(
                rejection(key),
                format!("option key \"{}\" must be a path-safe name", key)
            );
        }
        assert_eq!(
            rejection("a.b/c"),
            "option key \"a.b/c\" must not contain dots"
        );
    }

    #[test]
    fn rejections_carry_the_input_kind_and_the_invalid_document_code() {
        let error = validate_option_key("a.b", "patch", InputKind::Spec).unwrap_err();

        assert_eq!(error.code(), "invalid_document");
        assert_eq!(error.input(), InputKind::Spec);
        assert_eq!(error.message(), "patch key \"a.b\" must not contain dots");
    }

    #[test]
    fn accessors_map_the_shared_message_into_a_merge_error() {
        let string = Json::String("text".to_string());

        let error = as_object(&string, "document", InputKind::CoreOptions(0)).unwrap_err();
        assert_eq!(error.message(), "document must be an object");
        let error = as_array(&string, "document", InputKind::Spec).unwrap_err();
        assert_eq!(error.message(), "document must be an array");
        assert_eq!(error.input(), InputKind::Spec);
        let error = as_string(&Json::Null, "document", InputKind::CoreOptions(0)).unwrap_err();
        assert_eq!(error.message(), "document must be a string");
    }

    #[test]
    fn unknown_fields_map_into_a_merge_error() {
        let mut object = BTreeMap::new();
        object.insert("extra".to_string(), Json::Null);

        let error =
            reject_unknown_fields(&object, &["known"], "document", InputKind::CoreOptions(0))
                .unwrap_err();

        assert_eq!(error.message(), "document has unknown field \"extra\"");
    }
}
