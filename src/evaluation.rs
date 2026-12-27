//! Evaluation of sparse presets against the loaded catalog and templates.

use crate::document::{
    CatalogRef, Condition, DocumentError, GenericTemplate, OptionDef, Preset, RefKind,
    RetroarchTemplate, Rule, RuleConsequence, SelectionPath, SelectionValue, PRESET_SCHEMA_ID,
    SUPPORTED_DOCUMENT_VERSION,
};
use crate::json::{self, Json};
use crate::root::{Root, TemplateRef};

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const SCHEMA_TOO_NEW_PATH: &str = "$";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EvaluationError {
    Document(DocumentError),
    UnknownSystem {
        system: String,
    },
    UnknownTemplate {
        template: String,
        system: String,
    },
    TemplateSystemMismatch {
        template: String,
        template_system: String,
        system: String,
    },
    ResolvedCatalogMissing {
        kind: RefKind,
        name: String,
        release: String,
    },
}

impl EvaluationError {
    pub fn code(&self) -> &'static str {
        match self {
            EvaluationError::Document(error) => error.code(),
            EvaluationError::UnknownSystem { .. } => "unknown_system",
            EvaluationError::UnknownTemplate { .. } => "unknown_template",
            EvaluationError::TemplateSystemMismatch { .. } => "template_system_mismatch",
            EvaluationError::ResolvedCatalogMissing { .. } => "resolved_catalog_missing",
        }
    }
}

impl fmt::Display for EvaluationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EvaluationError::Document(error) => write!(formatter, "{}", error),
            EvaluationError::UnknownSystem { system } => {
                write!(formatter, "unknown system \"{}\"", system)
            }
            EvaluationError::UnknownTemplate { template, system } => {
                write!(
                    formatter,
                    "unknown template \"{}\" for system \"{}\"",
                    template, system
                )
            }
            EvaluationError::TemplateSystemMismatch {
                template,
                template_system,
                system,
            } => write!(
                formatter,
                "template \"{}\" belongs to system \"{}\", not \"{}\"",
                template, template_system, system
            ),
            EvaluationError::ResolvedCatalogMissing {
                kind,
                name,
                release,
            } => write!(
                formatter,
                "resolved {} \"{}@{}\" is missing from the catalog",
                kind.as_str(),
                name,
                release
            ),
        }
    }
}

impl std::error::Error for EvaluationError {}

impl From<DocumentError> for EvaluationError {
    fn from(error: DocumentError) -> Self {
        EvaluationError::Document(error)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CandidatePreset {
    V1(Preset),
    SchemaTooNew { schema: String, version: i64 },
    UnknownSchema { schema: String },
}

impl CandidatePreset {
    pub fn from_json(value: &Json) -> Result<Self, DocumentError> {
        Self::from_json_at(value, "<json>")
    }

    pub fn from_json_at(value: &Json, location: &str) -> Result<Self, DocumentError> {
        if let Some(object) = value.as_object() {
            if let Some(Json::String(schema)) = object.get("schema") {
                if schema == PRESET_SCHEMA_ID {
                    if let Some(Json::Number(version)) = object.get("version") {
                        if *version > SUPPORTED_DOCUMENT_VERSION {
                            return Ok(CandidatePreset::SchemaTooNew {
                                schema: schema.clone(),
                                version: *version,
                            });
                        }
                    }
                } else if !schema.is_empty() {
                    return Ok(CandidatePreset::UnknownSchema {
                        schema: schema.clone(),
                    });
                }
            }
        }
        Preset::parse_at(value, location).map(CandidatePreset::V1)
    }

    pub fn from_text(text: &str) -> Result<Self, DocumentError> {
        Self::from_text_at(text, "<json>")
    }

    pub fn from_text_at(text: &str, location: &str) -> Result<Self, DocumentError> {
        let value = json::parse(text).map_err(|message| DocumentError::InvalidDocument {
            location: location.to_string(),
            schema: PRESET_SCHEMA_ID.to_string(),
            message: format!("invalid JSON: {}", message),
        })?;
        Self::from_json_at(&value, location)
    }
}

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuleViolation {
    pub rule_id: String,
    pub path: String,
    pub paths: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Evaluation {
    pub config: EffectiveConfig,
    pub violations: Vec<RuleViolation>,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValidationStatus {
    Compatible,
    Incompatible,
}

impl ValidationStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            ValidationStatus::Compatible => "compatible",
            ValidationStatus::Incompatible => "incompatible",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidationReport {
    pub status: ValidationStatus,
    pub problems: Vec<Problem>,
}

impl ValidationReport {
    pub fn compatible(&self) -> bool {
        self.status == ValidationStatus::Compatible
    }
}

struct Analysis {
    evaluation: Evaluation,
    problems: Vec<Problem>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CatalogChoiceKind {
    Distribution,
    Core,
    Executable,
}

fn resolve_catalog_selection(
    root: &Root,
    kind: CatalogChoiceKind,
    reference: &str,
) -> Result<ResolvedSelection, DocumentError> {
    match kind {
        CatalogChoiceKind::Distribution => {
            let document = root.resolve_distribution(reference)?;
            Ok(ResolvedSelection {
                reference: reference.to_string(),
                name: document.name.clone(),
                release: document.release.clone(),
            })
        }
        CatalogChoiceKind::Core => {
            let document = root.resolve_core(reference)?;
            Ok(ResolvedSelection {
                reference: reference.to_string(),
                name: document.name.clone(),
                release: document.release.clone(),
            })
        }
        CatalogChoiceKind::Executable => {
            let document = root.resolve_executable(reference)?;
            Ok(ResolvedSelection {
                reference: reference.to_string(),
                name: document.name.clone(),
                release: document.release.clone(),
            })
        }
    }
}

struct CatalogChoiceOutcome {
    selection: ResolvedSelection,
    value: SelectionValue,
    problem: Option<Problem>,
    unresolved: bool,
}

fn process_catalog_choice(
    root: &Root,
    kind: CatalogChoiceKind,
    path: &str,
    allowed_names: &BTreeSet<String>,
    default_ref: &CatalogRef,
    preset: &Preset,
) -> Result<CatalogChoiceOutcome, EvaluationError> {
    let default_reference = default_ref.to_string();
    let resolve_default = || {
        resolve_catalog_selection(root, kind, &default_reference).map_err(EvaluationError::Document)
    };
    let Some(explicit) = preset.selection.get(path) else {
        let resolved = resolve_default()?;
        return Ok(CatalogChoiceOutcome {
            selection: resolved,
            value: SelectionValue::Value(default_reference),
            problem: None,
            unresolved: false,
        });
    };
    match explicit {
        SelectionValue::Null => {
            let resolved = resolve_default()?;
            let problem = Problem {
                path: path.to_string(),
                kind: ProblemKind::TypeChanged,
                rule: None,
                fix: Some(Fix::Reset {
                    default: SelectionValue::Value(default_reference.clone()),
                }),
                paths: Vec::new(),
            };
            Ok(CatalogChoiceOutcome {
                selection: resolved,
                value: SelectionValue::Value(default_reference),
                problem: Some(problem),
                unresolved: false,
            })
        }
        SelectionValue::Value(text) => {
            let Ok(parsed) = CatalogRef::parse(text) else {
                let resolved = resolve_default()?;
                let problem = Problem {
                    path: path.to_string(),
                    kind: ProblemKind::MissingRef,
                    rule: None,
                    fix: None,
                    paths: Vec::new(),
                };
                return Ok(CatalogChoiceOutcome {
                    selection: resolved,
                    value: SelectionValue::Value(default_reference),
                    problem: Some(problem),
                    unresolved: true,
                });
            };
            match resolve_catalog_selection(root, kind, text) {
                Ok(resolved) => {
                    if allowed_names.contains(&parsed.name) {
                        Ok(CatalogChoiceOutcome {
                            selection: resolved,
                            value: SelectionValue::Value(text.clone()),
                            problem: None,
                            unresolved: false,
                        })
                    } else {
                        let fallback = resolve_default()?;
                        let problem = Problem {
                            path: path.to_string(),
                            kind: ProblemKind::ValueNotAllowed,
                            rule: None,
                            fix: Some(Fix::Reset {
                                default: SelectionValue::Value(default_reference.clone()),
                            }),
                            paths: Vec::new(),
                        };
                        Ok(CatalogChoiceOutcome {
                            selection: fallback,
                            value: SelectionValue::Value(default_reference),
                            problem: Some(problem),
                            unresolved: false,
                        })
                    }
                }
                Err(_) => {
                    let latest = format!("{}@latest", parsed.name);
                    if allowed_names.contains(&parsed.name) {
                        if let Ok(resolved_target) = resolve_catalog_selection(root, kind, &latest)
                        {
                            let problem = Problem {
                                path: path.to_string(),
                                kind: ProblemKind::MissingRef,
                                rule: None,
                                fix: Some(Fix::Repoint {
                                    reference: latest.clone(),
                                }),
                                paths: Vec::new(),
                            };
                            return Ok(CatalogChoiceOutcome {
                                selection: resolved_target,
                                value: SelectionValue::Value(latest),
                                problem: Some(problem),
                                unresolved: false,
                            });
                        }
                    }
                    let fallback = resolve_default()?;
                    let problem = Problem {
                        path: path.to_string(),
                        kind: ProblemKind::MissingRef,
                        rule: None,
                        fix: None,
                        paths: Vec::new(),
                    };
                    Ok(CatalogChoiceOutcome {
                        selection: fallback,
                        value: SelectionValue::Value(default_reference),
                        problem: Some(problem),
                        unresolved: true,
                    })
                }
            }
        }
    }
}

fn process_option_value(
    path: &str,
    allowed_values: &[String],
    default: &str,
    explicit: Option<&SelectionValue>,
) -> (SelectionValue, Option<Problem>) {
    match explicit {
        None => (SelectionValue::Value(default.to_string()), None),
        Some(SelectionValue::Null) => {
            let problem = Problem {
                path: path.to_string(),
                kind: ProblemKind::TypeChanged,
                rule: None,
                fix: Some(Fix::Reset {
                    default: SelectionValue::Value(default.to_string()),
                }),
                paths: Vec::new(),
            };
            (SelectionValue::Null, Some(problem))
        }
        Some(SelectionValue::Value(text)) => {
            if allowed_values.iter().any(|value| value == text) {
                (SelectionValue::Value(text.clone()), None)
            } else {
                let problem = Problem {
                    path: path.to_string(),
                    kind: ProblemKind::ValueNotAllowed,
                    rule: None,
                    fix: Some(Fix::Reset {
                        default: SelectionValue::Value(default.to_string()),
                    }),
                    paths: Vec::new(),
                };
                (SelectionValue::Value(text.clone()), Some(problem))
            }
        }
    }
}

fn option_definitions(options: &[OptionDef]) -> BTreeMap<&str, &OptionDef> {
    options
        .iter()
        .map(|option| (option.key.as_str(), option))
        .collect()
}

fn condition_matches(values: &BTreeMap<String, SelectionValue>, condition: &Condition) -> bool {
    matches!(
        values.get(&condition.path),
        Some(SelectionValue::Value(text)) if text == &condition.equals
    )
}

fn path_is_filled(values: &BTreeMap<String, SelectionValue>, path: &str) -> bool {
    matches!(
        values.get(path),
        Some(SelectionValue::Value(text)) if !text.is_empty()
    )
}

fn evaluate_rules(
    root: &Root,
    rules: &[Rule],
    values: &BTreeMap<String, SelectionValue>,
) -> Vec<RuleViolation> {
    let mut violations = Vec::new();
    for rule in rules {
        if !condition_matches(values, &rule.trigger) {
            continue;
        }
        if !rule
            .when
            .iter()
            .all(|condition| condition_matches(values, condition))
        {
            continue;
        }
        let (violated, primary_path, target_path) = match &rule.consequence {
            RuleConsequence::RequiresPath(path) => (
                !path_is_filled(values, path),
                path.clone(),
                Some(path.clone()),
            ),
            RuleConsequence::RequiresTool(tool_ref) => (
                root.resolve_tool(&tool_ref.to_string()).is_err(),
                rule.trigger.path.clone(),
                None,
            ),
            RuleConsequence::Implies(condition) => {
                let holds = matches!(
                    values.get(&condition.path),
                    Some(SelectionValue::Value(text)) if text == &condition.equals
                );
                (!holds, condition.path.clone(), Some(condition.path.clone()))
            }
        };
        if violated {
            let mut paths = vec![rule.trigger.path.clone()];
            for condition in &rule.when {
                paths.push(condition.path.clone());
            }
            if let Some(target) = target_path {
                paths.push(target);
            }
            violations.push(RuleViolation {
                rule_id: rule.id.clone(),
                path: primary_path,
                paths,
            });
        }
    }
    violations
}

fn selected_distribution<'a>(
    root: &'a Root,
    selection: &ResolvedSelection,
) -> Result<&'a crate::document::RetroarchDistribution, EvaluationError> {
    root.distributions
        .get(&(selection.name.clone(), selection.release.clone()))
        .ok_or_else(|| EvaluationError::ResolvedCatalogMissing {
            kind: RefKind::Distribution,
            name: selection.name.clone(),
            release: selection.release.clone(),
        })
}

fn selected_core<'a>(
    root: &'a Root,
    selection: &ResolvedSelection,
) -> Result<&'a crate::document::RetroarchCore, EvaluationError> {
    root.cores
        .get(&(selection.name.clone(), selection.release.clone()))
        .ok_or_else(|| EvaluationError::ResolvedCatalogMissing {
            kind: RefKind::Core,
            name: selection.name.clone(),
            release: selection.release.clone(),
        })
}

fn unknown_selection_problems(
    preset: &Preset,
    selectable: &BTreeSet<String>,
    dependent_config_paths: &BTreeSet<String>,
    preserve_core_options: bool,
) -> Vec<Problem> {
    preset
        .selection
        .keys()
        .filter(|path| {
            if selectable.contains(*path) || dependent_config_paths.contains(*path) {
                return false;
            }
            if preserve_core_options
                && matches!(
                    SelectionPath::parse(path),
                    Ok(SelectionPath::CoreOption { .. })
                )
            {
                return false;
            }
            true
        })
        .map(|path| Problem {
            path: path.clone(),
            kind: ProblemKind::RemovedOption,
            rule: None,
            fix: Some(Fix::Drop),
            paths: Vec::new(),
        })
        .collect()
}

fn analyze(root: &Root, system: &str, preset: &Preset) -> Result<Analysis, EvaluationError> {
    if !root.systems.contains_key(system) {
        return Err(EvaluationError::UnknownSystem {
            system: system.to_string(),
        });
    }
    let Some(template) = root.template(&preset.template) else {
        return Err(EvaluationError::UnknownTemplate {
            template: preset.template.clone(),
            system: system.to_string(),
        });
    };
    if template.system() != system {
        return Err(EvaluationError::TemplateSystemMismatch {
            template: preset.template.clone(),
            template_system: template.system().to_string(),
            system: system.to_string(),
        });
    }

    let mut values = BTreeMap::new();
    let mut selectable = BTreeSet::new();
    let mut problems = Vec::new();

    let (distribution, core, executable, violations) = match template {
        TemplateRef::Retroarch(template) => {
            let (distribution, core) = analyze_retroarch_template(
                root,
                preset,
                template,
                &mut values,
                &mut selectable,
                &mut problems,
            )?;
            let violations = evaluate_rules(root, &template.rules, &values);
            (Some(distribution), Some(core), None, violations)
        }
        TemplateRef::Generic(template) => {
            let executable = analyze_generic_template(
                root,
                preset,
                template,
                &mut values,
                &mut selectable,
                &mut problems,
            )?;
            let violations = evaluate_rules(root, &template.rules, &values);
            (None, None, Some(executable), violations)
        }
        TemplateRef::Yquake2(template) => {
            let default_ref = template
                .executables
                .get(&template.default_extension)
                .ok_or_else(|| EvaluationError::ResolvedCatalogMissing {
                    kind: RefKind::Executable,
                    name: template.default_extension.clone(),
                    release: template.id.clone(),
                })?;
            analyze_standalone_template(
                root,
                preset,
                default_ref,
                &template.options,
                &template.rules,
                &mut values,
                &mut selectable,
                &mut problems,
            )?
        }
        TemplateRef::Ioquake3(template) => analyze_standalone_template(
            root,
            preset,
            &template.executable,
            &template.options,
            &template.rules,
            &mut values,
            &mut selectable,
            &mut problems,
        )?,
    };
    Ok(Analysis {
        evaluation: Evaluation {
            config: EffectiveConfig {
                system: system.to_string(),
                template: preset.template.clone(),
                distribution,
                core,
                executable,
                values,
            },
            violations,
        },
        problems,
    })
}

fn analyze_retroarch_template(
    root: &Root,
    preset: &Preset,
    template: &RetroarchTemplate,
    values: &mut BTreeMap<String, SelectionValue>,
    selectable: &mut BTreeSet<String>,
    problems: &mut Vec<Problem>,
) -> Result<(ResolvedSelection, ResolvedSelection), EvaluationError> {
    let distribution_names: BTreeSet<String> = template
        .distribution
        .choices
        .iter()
        .map(|choice| choice.name.clone())
        .collect();
    let CatalogChoiceOutcome {
        selection: distribution_selection,
        value: distribution_value,
        problem,
        unresolved: distribution_unresolved,
    } = process_catalog_choice(
        root,
        CatalogChoiceKind::Distribution,
        "distribution",
        &distribution_names,
        &template.distribution.default,
        preset,
    )?;
    if let Some(problem) = problem {
        problems.push(problem);
    }
    selectable.insert("distribution".to_string());
    values.insert("distribution".to_string(), distribution_value);
    let distribution_document = selected_distribution(root, &distribution_selection)?;
    let config_definitions = option_definitions(&distribution_document.config);
    let dependent_config_paths: BTreeSet<String> = if distribution_unresolved {
        template
            .config
            .exposed
            .iter()
            .map(|key| format!("config.{}", key))
            .collect()
    } else {
        BTreeSet::new()
    };
    for key in &template.config.exposed {
        let path = format!("config.{}", key);
        if let Some(definition) = config_definitions.get(key.as_str()) {
            selectable.insert(path.clone());
            let (value, problem) = process_option_value(
                &path,
                definition.value_type.values(),
                &definition.default,
                preset.selection.get(&path),
            );
            if let Some(problem) = problem.filter(|_| !distribution_unresolved) {
                problems.push(problem);
            }
            values.insert(path, value);
        } else if distribution_unresolved {
            if let Some(explicit) = preset.selection.get(&path) {
                values.insert(path, explicit.clone());
            }
        }
    }
    for (key, fixed) in &template.config.fixed {
        values.insert(
            format!("config.{}", key),
            SelectionValue::Value(fixed.clone()),
        );
    }

    let core_names: BTreeSet<String> = template
        .cores
        .choices
        .iter()
        .map(|choice| choice.name.clone())
        .collect();
    let CatalogChoiceOutcome {
        selection: core_selection,
        value: core_value,
        problem,
        unresolved: core_unresolved,
    } = process_catalog_choice(
        root,
        CatalogChoiceKind::Core,
        "core",
        &core_names,
        &template.cores.default,
        preset,
    )?;
    if let Some(problem) = problem {
        problems.push(problem);
    }
    selectable.insert("core".to_string());
    values.insert("core".to_string(), core_value);
    let core_document = selected_core(root, &core_selection)?;
    let core_definitions = option_definitions(&core_document.options);
    if let Some(exposure) = template.cores.per_core.get(&core_selection.name) {
        for key in &exposure.exposed {
            let path = format!("coreOptions.{}.{}", core_selection.name, key);
            if let Some(definition) = core_definitions.get(key.as_str()) {
                selectable.insert(path.clone());
                let (value, problem) = process_option_value(
                    &path,
                    definition.value_type.values(),
                    &definition.default,
                    preset.selection.get(&path),
                );
                if let Some(problem) = problem.filter(|_| !core_unresolved) {
                    problems.push(problem);
                }
                values.insert(path, value);
            }
        }
        for (key, fixed) in &exposure.fixed {
            values.insert(
                format!("coreOptions.{}.{}", core_selection.name, key),
                SelectionValue::Value(fixed.clone()),
            );
        }
    }

    for slot in &template.system_files {
        let path = format!("systemFiles.{}", slot.slot);
        selectable.insert(path.clone());
        let default_value = match &slot.default {
            Some(id) => SelectionValue::Value(id.clone()),
            None => SelectionValue::Null,
        };
        match preset.selection.get(&path) {
            None => {
                values.insert(path, default_value);
            }
            Some(SelectionValue::Null) => {
                if slot.required {
                    problems.push(Problem {
                        path: path.clone(),
                        kind: ProblemKind::ValueNotAllowed,
                        rule: None,
                        fix: Some(Fix::Reset {
                            default: default_value,
                        }),
                        paths: Vec::new(),
                    });
                }
                values.insert(path, SelectionValue::Null);
            }
            Some(SelectionValue::Value(id)) => {
                if !root.system_files.contains_key(id) {
                    let fix = match &slot.default {
                        Some(default_id) if root.system_files.contains_key(default_id) => {
                            Some(Fix::Repoint {
                                reference: default_id.clone(),
                            })
                        }
                        _ => None,
                    };
                    problems.push(Problem {
                        path: path.clone(),
                        kind: ProblemKind::MissingRef,
                        rule: None,
                        fix,
                        paths: Vec::new(),
                    });
                    values.insert(path, SelectionValue::Value(id.clone()));
                } else if !slot.choices.iter().any(|choice| choice == id) {
                    problems.push(Problem {
                        path: path.clone(),
                        kind: ProblemKind::ValueNotAllowed,
                        rule: None,
                        fix: Some(Fix::Reset {
                            default: default_value,
                        }),
                        paths: Vec::new(),
                    });
                    values.insert(path, SelectionValue::Value(id.clone()));
                } else {
                    values.insert(path, SelectionValue::Value(id.clone()));
                }
            }
        }
    }
    problems.extend(unknown_selection_problems(
        preset,
        selectable,
        &dependent_config_paths,
        core_unresolved,
    ));
    Ok((distribution_selection, core_selection))
}

fn analyze_generic_template(
    root: &Root,
    preset: &Preset,
    template: &GenericTemplate,
    values: &mut BTreeMap<String, SelectionValue>,
    selectable: &mut BTreeSet<String>,
    problems: &mut Vec<Problem>,
) -> Result<ResolvedSelection, EvaluationError> {
    let executable_names: BTreeSet<String> = template
        .executable
        .choices
        .iter()
        .map(|choice| choice.name.clone())
        .collect();
    let CatalogChoiceOutcome {
        selection: executable_selection,
        value: executable_value,
        problem,
        unresolved: _,
    } = process_catalog_choice(
        root,
        CatalogChoiceKind::Executable,
        "executable",
        &executable_names,
        &template.executable.default,
        preset,
    )?;
    if let Some(problem) = problem {
        problems.push(problem);
    }
    selectable.insert("executable".to_string());
    values.insert("executable".to_string(), executable_value);

    analyze_template_options(preset, &template.options, values, selectable, problems);
    Ok(executable_selection)
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn analyze_standalone_template(
    root: &Root,
    preset: &Preset,
    default_ref: &CatalogRef,
    options: &BTreeMap<String, crate::document::TemplateOption>,
    rules: &[Rule],
    values: &mut BTreeMap<String, SelectionValue>,
    selectable: &mut BTreeSet<String>,
    problems: &mut Vec<Problem>,
) -> Result<
    (
        Option<ResolvedSelection>,
        Option<ResolvedSelection>,
        Option<ResolvedSelection>,
        Vec<RuleViolation>,
    ),
    EvaluationError,
> {
    let resolved = root
        .resolve_executable(&default_ref.to_string())
        .map_err(EvaluationError::Document)?;
    let executable = ResolvedSelection {
        reference: default_ref.to_string(),
        name: resolved.name.clone(),
        release: resolved.release.clone(),
    };
    analyze_template_options(preset, options, values, selectable, problems);
    let violations = evaluate_rules(root, rules, values);
    Ok((None, None, Some(executable), violations))
}

fn analyze_template_options(
    preset: &Preset,
    options: &BTreeMap<String, crate::document::TemplateOption>,
    values: &mut BTreeMap<String, SelectionValue>,
    selectable: &mut BTreeSet<String>,
    problems: &mut Vec<Problem>,
) {
    for (name, option) in options {
        let path = format!("options.{}", name);
        selectable.insert(path.clone());
        let (value, problem) = process_option_value(
            &path,
            option.value_type.values(),
            &option.default,
            preset.selection.get(&path),
        );
        if let Some(problem) = problem {
            problems.push(problem);
        }
        values.insert(path, value);
    }
    problems.extend(unknown_selection_problems(
        preset,
        selectable,
        &BTreeSet::new(),
        false,
    ));
}

pub fn evaluate(root: &Root, system: &str, preset: &Preset) -> Result<Evaluation, EvaluationError> {
    let analysis = analyze(root, system, preset)?;
    Ok(analysis.evaluation)
}

pub fn validate_preset(
    root: &Root,
    system: &str,
    preset: &Preset,
) -> Result<ValidationReport, EvaluationError> {
    let mut analysis = analyze(root, system, preset)?;
    for violation in &analysis.evaluation.violations {
        analysis.problems.push(Problem {
            path: violation.path.clone(),
            kind: ProblemKind::RuleViolated,
            rule: Some(violation.rule_id.clone()),
            fix: None,
            paths: violation.paths.clone(),
        });
    }
    analysis.problems.sort_by(|left, right| {
        left.path
            .cmp(&right.path)
            .then_with(|| left.kind.as_str().cmp(right.kind.as_str()))
            .then_with(|| left.rule.cmp(&right.rule))
    });
    let status = if analysis.problems.is_empty() {
        ValidationStatus::Compatible
    } else {
        ValidationStatus::Incompatible
    };
    Ok(ValidationReport {
        status,
        problems: analysis.problems,
    })
}

pub fn validate_candidate(
    root: &Root,
    system: &str,
    candidate: &CandidatePreset,
) -> Result<ValidationReport, EvaluationError> {
    match candidate {
        CandidatePreset::V1(preset) => match validate_preset(root, system, preset) {
            Ok(report) => Ok(report),
            Err(EvaluationError::UnknownTemplate { .. }) => Ok(ValidationReport {
                status: ValidationStatus::Incompatible,
                problems: vec![Problem {
                    path: "template".to_string(),
                    kind: ProblemKind::UnknownTemplate,
                    rule: None,
                    fix: None,
                    paths: Vec::new(),
                }],
            }),
            Err(error) => Err(error),
        },
        CandidatePreset::SchemaTooNew { .. } => Ok(ValidationReport {
            status: ValidationStatus::Incompatible,
            problems: vec![Problem {
                path: SCHEMA_TOO_NEW_PATH.to_string(),
                kind: ProblemKind::SchemaTooNew,
                rule: None,
                fix: None,
                paths: Vec::new(),
            }],
        }),
        CandidatePreset::UnknownSchema { .. } => Ok(ValidationReport {
            status: ValidationStatus::Incompatible,
            problems: vec![Problem {
                path: SCHEMA_TOO_NEW_PATH.to_string(),
                kind: ProblemKind::UnknownSchema,
                rule: None,
                fix: None,
                paths: Vec::new(),
            }],
        }),
    }
}

pub fn validate_preset_json(
    root: &Root,
    system: &str,
    value: &Json,
) -> Result<ValidationReport, EvaluationError> {
    let candidate = CandidatePreset::from_json(value).map_err(EvaluationError::Document)?;
    validate_candidate(root, system, &candidate)
}
