//! Selection analysis helpers shared by engine plugins and the evaluator.

use crate::document::{
    CatalogRef, ChoiceSet, DisplayDecl, DisplayPreference, DocumentError, OptionDef, PathGrammar,
    Preset, RefKind, SelectionPath, SelectionValue, TemplateOption, DISPLAY_PATH,
};
use crate::plugin::{CatalogView, Fix, Problem, ProblemKind, ResolvedSelection};

use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum AnalysisError {
    Document(DocumentError),
    ResolvedCatalogMissing {
        kind: RefKind,
        name: String,
        release: String,
    },
}

impl From<DocumentError> for AnalysisError {
    fn from(error: DocumentError) -> Self {
        AnalysisError::Document(error)
    }
}

pub(crate) struct CatalogChoiceOutcome {
    pub(crate) selection: ResolvedSelection,
    pub(crate) value: SelectionValue,
    pub(crate) problem: Option<Problem>,
    pub(crate) unresolved: bool,
}

pub(crate) type CatalogResolver<'a> = &'a dyn Fn(&str) -> Result<ResolvedSelection, DocumentError>;

pub(crate) fn process_catalog_choice(
    resolve: CatalogResolver<'_>,
    path: &str,
    allowed_names: &BTreeSet<String>,
    default_ref: &CatalogRef,
    preset: &Preset,
) -> Result<CatalogChoiceOutcome, DocumentError> {
    let default_reference = default_ref.to_string();
    let resolve_default = || resolve(&default_reference);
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
            match resolve(text) {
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
                        if let Ok(resolved_target) = resolve(&latest) {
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

pub(crate) fn process_option_value(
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

/// Analyzes the display preference of a template with a `display` section. A value that is not
/// a syntactically valid preference is reported with a reset to the template default. An exact
/// mode the current display does not offer is valid: presets stay portable across displays.
pub(crate) fn analyze_display(
    decl: &DisplayDecl,
    preset: &Preset,
    values: &mut BTreeMap<String, SelectionValue>,
    selectable: &mut BTreeSet<String>,
    problems: &mut Vec<Problem>,
) {
    selectable.insert(DISPLAY_PATH.to_string());
    let (value, problem) = match preset.selection.get(DISPLAY_PATH) {
        Some(SelectionValue::Value(text)) => {
            let problem = DisplayPreference::parse(text).err().map(|_| Problem {
                path: DISPLAY_PATH.to_string(),
                kind: ProblemKind::ValueNotAllowed,
                rule: None,
                fix: Some(Fix::Reset {
                    default: SelectionValue::Value(decl.default.clone()),
                }),
                paths: Vec::new(),
            });
            (SelectionValue::Value(text.clone()), problem)
        }
        other => process_option_value(DISPLAY_PATH, &[], &decl.default, other),
    };
    problems.extend(problem);
    values.insert(DISPLAY_PATH.to_string(), value);
}

pub(crate) fn option_definitions(options: &[OptionDef]) -> BTreeMap<&str, &OptionDef> {
    options
        .iter()
        .map(|option| (option.key.as_str(), option))
        .collect()
}

pub(crate) fn unknown_selection_problems(
    grammar: &PathGrammar,
    preset: &Preset,
    selectable: &BTreeSet<String>,
    dependent_config_paths: &BTreeSet<String>,
    preserved_head: Option<&str>,
) -> Vec<Problem> {
    preset
        .selection
        .keys()
        .filter(|path| {
            if selectable.contains(*path) || dependent_config_paths.contains(*path) {
                return false;
            }
            if preserved_head.is_some()
                && SelectionPath::parse(path, grammar)
                    .is_ok_and(|parsed| Some(parsed.head()) == preserved_head)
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

pub(crate) fn analyze_template_options(
    grammar: &PathGrammar,
    preset: &Preset,
    options: &BTreeMap<String, TemplateOption>,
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
        grammar,
        preset,
        selectable,
        &BTreeSet::new(),
        None,
    ));
}

pub(crate) fn resolve_executable_selection(
    view: &dyn CatalogView,
    reference: &str,
) -> Result<ResolvedSelection, DocumentError> {
    let executable = view.executable(reference)?;
    Ok(ResolvedSelection {
        reference: reference.to_string(),
        name: executable.name,
        release: executable.release,
    })
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn analyze_executable_choice(
    view: &dyn CatalogView,
    executable: &ChoiceSet,
    preset: &Preset,
    values: &mut BTreeMap<String, SelectionValue>,
    selectable: &mut BTreeSet<String>,
    problems: &mut Vec<Problem>,
) -> Result<ResolvedSelection, AnalysisError> {
    let executable_names: BTreeSet<String> = executable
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
        &|reference| resolve_executable_selection(view, reference),
        "executable",
        &executable_names,
        &executable.default,
        preset,
    )?;
    if let Some(problem) = problem {
        problems.push(problem);
    }
    selectable.insert("executable".to_string());
    values.insert("executable".to_string(), executable_value);
    Ok(executable_selection)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn analyze_standalone_template(
    view: &dyn CatalogView,
    grammar: &PathGrammar,
    preset: &Preset,
    default_ref: &CatalogRef,
    options: &BTreeMap<String, TemplateOption>,
    values: &mut BTreeMap<String, SelectionValue>,
    selectable: &mut BTreeSet<String>,
    problems: &mut Vec<Problem>,
) -> Result<ResolvedSelection, AnalysisError> {
    let executable = resolve_executable_selection(view, &default_ref.to_string())?;
    analyze_template_options(grammar, preset, options, values, selectable, problems);
    Ok(executable)
}
