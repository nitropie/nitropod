//! Repair of a candidate sparse preset selection.

use crate::document::{Preset, SelectionValue};
use crate::evaluation::{validate_preset, EvaluationError, ValidationReport};
use crate::plugin::Fix;
use crate::root::Root;

use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RepairResult {
    pub preset: Preset,
    pub selection: BTreeMap<String, SelectionValue>,
    pub validation: ValidationReport,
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
