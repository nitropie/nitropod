//! Analysis of a generic template selection against a preset.

use super::GenericTemplate;
use crate::document::{PathGrammar, Preset, SelectionValue};
use crate::plugin::analysis::{
    analyze_template_options, process_catalog_choice, resolve_executable_selection, AnalysisError,
    CatalogChoiceOutcome,
};
use crate::plugin::{CatalogView, Problem, ResolvedSelection};

use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn analyze_template(
    view: &dyn CatalogView,
    grammar: &PathGrammar,
    preset: &Preset,
    template: &GenericTemplate,
    values: &mut BTreeMap<String, SelectionValue>,
    selectable: &mut BTreeSet<String>,
    problems: &mut Vec<Problem>,
) -> Result<ResolvedSelection, AnalysisError> {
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
        &|reference| resolve_executable_selection(view, reference),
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

    analyze_template_options(
        grammar,
        preset,
        &template.options,
        values,
        selectable,
        problems,
    );
    Ok(executable_selection)
}
