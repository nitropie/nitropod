//! Analysis of a RetroArch template selection against a preset.

use super::{ResolvedCoreExposure, RetroarchCore, RetroarchDistribution, RetroarchTemplate};
use crate::document::{PathGrammar, Preset, RefKind, SelectionValue};
use crate::plugin::analysis::{
    option_definitions, process_catalog_choice, process_option_value, unknown_selection_problems,
    AnalysisError, CatalogChoiceOutcome,
};
use crate::plugin::{CatalogDocument, CatalogView, Fix, Problem, ProblemKind, ResolvedSelection};

use std::collections::{BTreeMap, BTreeSet};

trait Named {
    fn name(&self) -> &str;
    fn release(&self) -> &str;
}

impl Named for RetroarchDistribution {
    fn name(&self) -> &str {
        &self.name
    }

    fn release(&self) -> &str {
        &self.release
    }
}

impl Named for RetroarchCore {
    fn name(&self) -> &str {
        &self.name
    }

    fn release(&self) -> &str {
        &self.release
    }
}

fn resolve_selection<T: CatalogDocument + Named>(
    view: &dyn CatalogView,
    reference: &str,
) -> Result<ResolvedSelection, crate::document::DocumentError> {
    let document = view.resolve::<T>(reference)?;
    Ok(ResolvedSelection {
        reference: reference.to_string(),
        name: document.name().to_string(),
        release: document.release().to_string(),
    })
}

fn selected<'a, T: CatalogDocument>(
    view: &'a dyn CatalogView,
    selection: &ResolvedSelection,
    kind: RefKind,
) -> Result<&'a T, AnalysisError> {
    view.entry::<T>(&selection.name, &selection.release)
        .ok_or_else(|| AnalysisError::ResolvedCatalogMissing {
            kind,
            name: selection.name.clone(),
            release: selection.release.clone(),
        })
}

pub(crate) fn analyze_template(
    view: &dyn CatalogView,
    grammar: &PathGrammar,
    preset: &Preset,
    template: &RetroarchTemplate,
    values: &mut BTreeMap<String, SelectionValue>,
    selectable: &mut BTreeSet<String>,
    problems: &mut Vec<Problem>,
) -> Result<(ResolvedSelection, ResolvedSelection), AnalysisError> {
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
        &|reference| resolve_selection::<RetroarchDistribution>(view, reference),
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
    let distribution_document =
        selected::<RetroarchDistribution>(view, &distribution_selection, RefKind::Distribution)?;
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
        &|reference| resolve_selection::<RetroarchCore>(view, reference),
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
    let core_document = selected::<RetroarchCore>(view, &core_selection, RefKind::Core)?;
    let core_definitions = option_definitions(&core_document.options);
    if let Some(exposure) = template.cores.per_core.get(&core_selection.name) {
        for entry in ResolvedCoreExposure::new(exposure, core_document).entries() {
            let path = format!("coreOptions.{}.{}", core_selection.name, entry.key);
            if let Some(definition) = core_definitions.get(entry.key) {
                selectable.insert(path.clone());
                let (value, problem) = process_option_value(
                    &path,
                    definition.value_type.values(),
                    entry.effective_default,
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
                if view.system_file(id).is_none() {
                    let fix = match &slot.default {
                        Some(default_id) if view.system_file(default_id).is_some() => {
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
        grammar,
        preset,
        selectable,
        &dependent_config_paths,
        core_unresolved.then_some("coreOptions"),
    ));
    Ok((distribution_selection, core_selection))
}
