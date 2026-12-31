//! Repair of a candidate sparse preset selection.

use crate::document::{Preset, SelectionValue, DISPLAY_PATH};
use crate::evaluation::{validate_preset, EvaluationError, ValidationReport};
use crate::plugin::{Fix, ProblemKind};
use crate::root::Root;

use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RepairResult {
    pub preset: Preset,
    pub selection: BTreeMap<String, SelectionValue>,
    pub validation: ValidationReport,
}

/// The selection path of the static resolution option that the display mode replaced.
const LEGACY_RESOLUTION_PATH: &str = "options.resolution";

/// The display preference that replaces a static resolution selection: `max:` followed by the old
/// value, kept only when the preset selects no display yet. The next validation pass drops it again
/// when the old value is not a `WxH` size or the template has no `display` section.
fn display_from_legacy_resolution(preset: &Preset, problem_path: &str) -> Option<SelectionValue> {
    if problem_path != LEGACY_RESOLUTION_PATH || preset.selection.contains_key(DISPLAY_PATH) {
        return None;
    }
    let Some(SelectionValue::Value(text)) = preset.selection.get(LEGACY_RESOLUTION_PATH) else {
        return None;
    };
    Some(SelectionValue::Value(format!("max:{}", text)))
}

pub fn repair_preset(
    root: &Root,
    system: &str,
    preset: &Preset,
) -> Result<RepairResult, EvaluationError> {
    let mut repaired = preset.clone();
    loop {
        let report = validate_preset(root, system, &repaired)?;
        let mut changed = false;
        for problem in &report.problems {
            let applied = match &problem.fix {
                Some(Fix::Drop) | Some(Fix::Reset { .. }) => {
                    let removed_option = problem.kind == ProblemKind::RemovedOption;
                    if let Some(display) = removed_option
                        .then(|| display_from_legacy_resolution(&repaired, &problem.path))
                        .flatten()
                    {
                        repaired.selection.insert(DISPLAY_PATH.to_string(), display);
                    }
                    repaired.selection.remove(&problem.path).is_some()
                }
                Some(Fix::Repoint { reference }) => {
                    let replacement = SelectionValue::Value(reference.clone());
                    let differs = repaired.selection.get(&problem.path) != Some(&replacement);
                    if differs {
                        repaired.selection.insert(problem.path.clone(), replacement);
                    }
                    differs
                }
                None => false,
            };
            if applied {
                changed = true;
            }
        }
        if !changed {
            let selection = repaired.selection.clone();
            return Ok(RepairResult {
                selection,
                preset: repaired,
                validation: report,
            });
        }
    }
}
