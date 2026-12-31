//! Evaluation model types shared between the core and engine plugins.

use crate::document::SelectionValue;

use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedSelection {
    pub reference: String,
    pub name: String,
    pub release: String,
}

/// The output a launch should use, as resolved by the display service.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DisplayOutput {
    pub name: String,
    pub card: String,
    pub index: u32,
}

/// A display mode as the display service reports it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DisplayMode {
    pub id: String,
    pub width: u32,
    pub height: u32,
    /// The refresh rate in whole hertz, the number in `id`.
    pub refresh_hz: u32,
    pub refresh_milli_hz: u32,
    pub interlaced: bool,
}

/// The display service's answer for a launch: where and at which mode to run, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedDisplay {
    pub output: DisplayOutput,
    pub mode: DisplayMode,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EffectiveConfig {
    pub system: String,
    pub template: String,
    pub distribution: Option<ResolvedSelection>,
    pub core: Option<ResolvedSelection>,
    pub executable: Option<ResolvedSelection>,
    pub values: BTreeMap<String, SelectionValue>,
    /// Set by `run` after the display service resolved the template's display preference.
    pub display: Option<ResolvedDisplay>,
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
