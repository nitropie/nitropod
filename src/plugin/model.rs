//! Evaluation model types shared between the core and engine plugins.

use crate::document::SelectionValue;

use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedSelection {
    pub reference: String,
    pub name: String,
    pub release: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EffectiveConfig {
    pub system: String,
    pub template: String,
    pub distribution: Option<ResolvedSelection>,
    pub core: Option<ResolvedSelection>,
    pub executable: Option<ResolvedSelection>,
    pub values: BTreeMap<String, SelectionValue>,
}

impl EffectiveConfig {
    pub fn value(&self, path: &str) -> Option<&SelectionValue> {
        self.values.get(path)
    }

    pub fn text(&self, path: &str) -> Option<&str> {
        self.values.get(path).and_then(SelectionValue::as_str)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProblemKind {
    RemovedOption,
    ValueNotAllowed,
    TypeChanged,
    MissingRef,
    RuleViolated,
    SchemaTooNew,
    UnknownSchema,
    UnknownTemplate,
}

impl ProblemKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ProblemKind::RemovedOption => "removed-option",
            ProblemKind::ValueNotAllowed => "value-not-allowed",
            ProblemKind::TypeChanged => "type-changed",
            ProblemKind::MissingRef => "missing-ref",
            ProblemKind::RuleViolated => "rule-violated",
            ProblemKind::SchemaTooNew => "schema-too-new",
            ProblemKind::UnknownSchema => "unknown-schema",
            ProblemKind::UnknownTemplate => "unknown-template",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fix {
    Drop,
    Reset { default: SelectionValue },
    Repoint { reference: String },
}

impl Fix {
    pub fn as_str(&self) -> &'static str {
        match self {
            Fix::Drop => "drop",
            Fix::Reset { .. } => "reset",
            Fix::Repoint { .. } => "repoint",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub path: String,
    pub kind: ProblemKind,
    pub rule: Option<String>,
    pub fix: Option<Fix>,
    pub paths: Vec<String>,
}
