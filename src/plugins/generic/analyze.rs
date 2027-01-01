//! Analysis of a generic template selection against a preset.

use super::GenericTemplate;
use crate::document::{PathGrammar, Preset, SelectionValue};
use crate::plugin::analysis::{analyze_executable_choice, analyze_template_options, AnalysisError};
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
    let executable_selection = analyze_executable_choice(
        view,
        &template.executable,
        preset,
        values,
        selectable,
        problems,
    )?;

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
