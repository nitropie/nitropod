//! Protocol v2 document construction from loaded root documents.

use crate::document::{
    GenericTemplate, OptionDef, Presentation, PresentationRow, Preset, RetroarchTemplate,
    RuleConsequence, SelectionValue, TemplateOption, SUPPORTED_DOCUMENT_VERSION,
};
use crate::evaluation::{
    evaluate, validate_candidate, validate_preset, CandidatePreset, EffectiveConfig,
    EvaluationError, Fix, Problem, ProblemKind, ValidationReport,
};
use crate::json::Json;
use crate::repair::repair_preset;
use crate::root::{Root, TemplateRef};

use std::collections::{BTreeMap, BTreeSet};

const OPTIONS_DOCUMENT_VERSION: i64 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RowGroupPolicy {
    Plain,
    CoreOption,
    SystemFile,
}

struct RowSpec {
    path: String,
    value: SelectionValue,
    default: SelectionValue,
    explicit: bool,
    metadata_label: Option<String>,
    metadata_category: Option<String>,
    group_policy: RowGroupPolicy,
    choices: Vec<(Json, String)>,
}

fn resolve_group_path(spec: &RowSpec, presentation_row: Option<&PresentationRow>) -> Vec<String> {
    let override_group = presentation_row.and_then(|row| row.group.as_deref());
    match spec.group_policy {
        RowGroupPolicy::Plain => override_group
            .or(spec.metadata_category.as_deref())
            .map(|group| vec![group.to_string()])
            .unwrap_or_default(),
        RowGroupPolicy::CoreOption => {
            let leaf = override_group.or(spec.metadata_category.as_deref());
            match leaf {
                Some(group) if !group.eq_ignore_ascii_case("Core Options") => {
                    vec!["Core Options".to_string(), group.to_string()]
                }
                _ => vec!["Core Options".to_string()],
            }
        }
        RowGroupPolicy::SystemFile => vec![override_group.unwrap_or("System Files").to_string()],
    }
}

fn selection_value_json(value: &SelectionValue) -> Json {
    match value {
        SelectionValue::Value(text) => Json::String(text.clone()),
        SelectionValue::Null => Json::Null,
    }
}

fn fix_json(fix: &Fix) -> Json {
    let mut object = Json::object();
    object.insert("kind", Json::String(fix.as_str().to_string()));
    match fix {
        Fix::Drop => {}
        Fix::Reset { default } => {
            object.insert("to", selection_value_json(default));
        }
        Fix::Repoint { reference } => {
            object.insert("to", Json::String(reference.clone()));
        }
    }
    object
}

fn wire_problem_kind(kind: ProblemKind) -> &'static str {
    match kind {
        ProblemKind::TypeChanged => "value-not-allowed",
        other => other.as_str(),
    }
}

fn problem_message(kind: ProblemKind) -> &'static str {
    match kind {
        ProblemKind::RemovedOption => "option is no longer available",
        ProblemKind::ValueNotAllowed | ProblemKind::TypeChanged => "value is not allowed",
        ProblemKind::MissingRef => "reference is missing",
        ProblemKind::RuleViolated => "rule requirement is not satisfied",
        ProblemKind::SchemaTooNew => "schema is newer than supported",
        ProblemKind::UnknownSchema => "schema is unknown",
        ProblemKind::UnknownTemplate => "template is unknown",
    }
}

fn common_problem_json(problem: &Problem) -> Json {
    let mut object = Json::object();
    object.insert("path", Json::String(problem.path.clone()));
    object.insert(
        "kind",
        Json::String(wire_problem_kind(problem.kind).to_string()),
    );
    if let Some(rule) = &problem.rule {
        object.insert("rule", Json::String(rule.clone()));
    }
    if !problem.paths.is_empty() {
        object.insert(
            "paths",
            Json::Array(
                problem
                    .paths
                    .iter()
                    .map(|path| Json::String(path.clone()))
                    .collect(),
            ),
        );
    }
    if let Some(fix) = &problem.fix {
        object.insert("fix", fix_json(fix));
    }
    object
}

fn row_problem_json(problem: &Problem, presentation: Option<&Presentation>) -> Json {
    let mut object = Json::object();
    object.insert(
        "kind",
        Json::String(wire_problem_kind(problem.kind).to_string()),
    );
    let message = problem
        .rule
        .as_ref()
        .and_then(|rule| presentation.and_then(|value| value.errors.get(rule)))
        .cloned()
        .unwrap_or_else(|| problem_message(problem.kind).to_string());
    object.insert("message", Json::String(message));
    if let Some(rule) = &problem.rule {
        object.insert("rule", Json::String(rule.clone()));
    }
    if !problem.paths.is_empty() {
        object.insert(
            "paths",
            Json::Array(
                problem
                    .paths
                    .iter()
                    .map(|path| Json::String(path.clone()))
                    .collect(),
            ),
        );
    }
    if let Some(fix) = &problem.fix {
        object.insert("fix", fix_json(fix));
    }
    object
}

fn string_row_value(effective: &EffectiveConfig, path: &str, default: &str) -> SelectionValue {
    match effective.values.get(path) {
        Some(SelectionValue::Value(value)) => SelectionValue::Value(value.clone()),
        _ => SelectionValue::Value(default.to_string()),
    }
}

fn validate_problem_json(
    problem: &Problem,
    selection: Option<&BTreeMap<String, SelectionValue>>,
) -> Json {
    let mut object = common_problem_json(problem);
    if let Some(value) = selection.and_then(|selection| selection.get(&problem.path)) {
        object.insert("value", selection_value_json(value));
    }
    object
}

fn row_choice(value: Json, label: String) -> (Json, String) {
    (value, label)
}

fn enum_choices(definition: &OptionDef) -> Vec<(Json, String)> {
    definition
        .value_type
        .values()
        .iter()
        .map(|value| {
            let label = definition
                .metadata
                .value_labels
                .as_ref()
                .and_then(|labels| labels.get(value))
                .cloned()
                .unwrap_or_else(|| value.clone());
            row_choice(Json::String(value.clone()), label)
        })
        .collect()
}

fn template_option_choices(option: &TemplateOption) -> Vec<(Json, String)> {
    option
        .value_type
        .values()
        .iter()
        .map(|value| {
            let label = option
                .metadata
                .value_labels
                .as_ref()
                .and_then(|labels| labels.get(value))
                .cloned()
                .unwrap_or_else(|| value.clone());
            row_choice(Json::String(value.clone()), label)
        })
        .collect()
}

fn options_for_retroarch(
    root: &Root,
    template: &RetroarchTemplate,
    effective: &EffectiveConfig,
    explicit_paths: &BTreeSet<String>,
    rows: &mut BTreeMap<String, RowSpec>,
    order: &mut Vec<String>,
) {
    let distribution_default = template.distribution.default.to_string();
    let distribution_document = effective.distribution.as_ref().and_then(|selection| {
        root.distributions
            .get(&(selection.name.clone(), selection.release.clone()))
    });
    let distribution_choices = template
        .distribution
        .choices
        .iter()
        .map(|choice| {
            let reference = choice.to_string();
            let label = root
                .resolve_distribution(&reference)
                .map(|document| document.metadata.distribution_name.clone())
                .unwrap_or_else(|_| reference.clone());
            row_choice(Json::String(reference), label)
        })
        .collect();
    let distribution_path = "distribution".to_string();
    rows.insert(
        distribution_path.clone(),
        RowSpec {
            path: distribution_path.clone(),
            value: SelectionValue::Value(
                effective
                    .text("distribution")
                    .unwrap_or(&distribution_default)
                    .to_string(),
            ),
            default: SelectionValue::Value(distribution_default),
            explicit: explicit_paths.contains(&distribution_path),
            metadata_label: distribution_document
                .map(|document| document.metadata.distribution_name.clone()),
            metadata_category: None,
            group_policy: RowGroupPolicy::Plain,
            choices: distribution_choices,
        },
    );
    order.push(distribution_path);

    let config_definitions: BTreeMap<&str, &OptionDef> = distribution_document
        .map(|document| {
            document
                .config
                .iter()
                .map(|definition| (definition.key.as_str(), definition))
                .collect()
        })
        .unwrap_or_default();
    for key in &template.config.exposed {
        let Some(definition) = config_definitions.get(key.as_str()) else {
            continue;
        };
        let path = format!("config.{}", key);
        rows.insert(
            path.clone(),
            RowSpec {
                path: path.clone(),
                value: string_row_value(effective, &path, &definition.default),
                default: SelectionValue::Value(definition.default.clone()),
                explicit: explicit_paths.contains(&path),
                metadata_label: Some(definition.metadata.label.clone()),
                metadata_category: definition.metadata.category.clone(),
                group_policy: RowGroupPolicy::Plain,
                choices: enum_choices(definition),
            },
        );
        order.push(path);
    }

    let core_default = template.cores.default.to_string();
    let core_document = effective.core.as_ref().and_then(|selection| {
        root.cores
            .get(&(selection.name.clone(), selection.release.clone()))
    });
    let core_choices = template
        .cores
        .choices
        .iter()
        .map(|choice| {
            let reference = choice.to_string();
            let label = root
                .resolve_core(&reference)
                .map(|document| document.metadata.display_name.clone())
                .unwrap_or_else(|_| reference.clone());
            row_choice(Json::String(reference), label)
        })
        .collect();
    let core_path = "core".to_string();
    rows.insert(
        core_path.clone(),
        RowSpec {
            path: core_path.clone(),
            value: SelectionValue::Value(
                effective.text("core").unwrap_or(&core_default).to_string(),
            ),
            default: SelectionValue::Value(core_default),
            explicit: explicit_paths.contains(&core_path),
            metadata_label: core_document.map(|document| document.metadata.display_name.clone()),
            metadata_category: None,
            group_policy: RowGroupPolicy::Plain,
            choices: core_choices,
        },
    );
    order.push(core_path);

    let selected_core_name = effective
        .core
        .as_ref()
        .map(|selection| selection.name.as_str())
        .unwrap_or(template.cores.default.name.as_str());
    if let Some(exposure) = template.cores.per_core.get(selected_core_name) {
        let core_definitions: BTreeMap<&str, &OptionDef> = core_document
            .map(|document| {
                document
                    .options
                    .iter()
                    .map(|definition| (definition.key.as_str(), definition))
                    .collect()
            })
            .unwrap_or_default();
        for key in &exposure.exposed {
            let Some(definition) = core_definitions.get(key.as_str()) else {
                continue;
            };
            let path = format!("coreOptions.{}.{}", selected_core_name, key);
            rows.insert(
                path.clone(),
                RowSpec {
                    path: path.clone(),
                    value: string_row_value(effective, &path, &definition.default),
                    default: SelectionValue::Value(definition.default.clone()),
                    explicit: explicit_paths.contains(&path),
                    metadata_label: Some(definition.metadata.label.clone()),
                    metadata_category: definition.metadata.category.clone(),
                    group_policy: RowGroupPolicy::CoreOption,
                    choices: enum_choices(definition),
                },
            );
            order.push(path);
        }
    }

    for slot in &template.system_files {
        let path = format!("systemFiles.{}", slot.slot);
        let default = match &slot.default {
            Some(id) => SelectionValue::Value(id.clone()),
            None => SelectionValue::Null,
        };
        let value = effective
            .values
            .get(&path)
            .cloned()
            .unwrap_or_else(|| default.clone());
        let metadata_label = value
            .as_str()
            .and_then(|id| root.system_file(id))
            .map(|file| file.metadata.name.clone());
        let mut choices: Vec<(Json, String)> = slot
            .choices
            .iter()
            .map(|id| {
                let label = root
                    .system_file(id)
                    .map(|file| file.metadata.name.clone())
                    .unwrap_or_else(|| id.clone());
                row_choice(Json::String(id.clone()), label)
            })
            .collect();
        if !slot.required {
            choices.push(row_choice(Json::Null, "null".to_string()));
        }
        rows.insert(
            path.clone(),
            RowSpec {
                path: path.clone(),
                value,
                default,
                explicit: explicit_paths.contains(&path),
                metadata_label,
                metadata_category: None,
                group_policy: RowGroupPolicy::SystemFile,
                choices,
            },
        );
        order.push(path);
    }
}

fn options_for_generic(
    root: &Root,
    template: &GenericTemplate,
    effective: &EffectiveConfig,
    explicit_paths: &BTreeSet<String>,
    rows: &mut BTreeMap<String, RowSpec>,
    order: &mut Vec<String>,
) {
    let executable_default = template.executable.default.to_string();
    let executable_document = effective.executable.as_ref().and_then(|selection| {
        root.executables
            .get(&(selection.name.clone(), selection.release.clone()))
    });
    let executable_choices = template
        .executable
        .choices
        .iter()
        .map(|choice| {
            let reference = choice.to_string();
            let label = root
                .resolve_executable(&reference)
                .map(|document| document.metadata.display_name.clone())
                .unwrap_or_else(|_| reference.clone());
            row_choice(Json::String(reference), label)
        })
        .collect();
    let executable_path = "executable".to_string();
    rows.insert(
        executable_path.clone(),
        RowSpec {
            path: executable_path.clone(),
            value: SelectionValue::Value(
                effective
                    .text("executable")
                    .unwrap_or(&executable_default)
                    .to_string(),
            ),
            default: SelectionValue::Value(executable_default),
            explicit: explicit_paths.contains(&executable_path),
            metadata_label: executable_document
                .map(|document| document.metadata.display_name.clone()),
            metadata_category: None,
            group_policy: RowGroupPolicy::Plain,
            choices: executable_choices,
        },
    );
    order.push(executable_path);

    append_template_option_rows(&template.options, effective, explicit_paths, rows, order);
}

fn append_template_option_rows(
    options: &BTreeMap<String, TemplateOption>,
    effective: &EffectiveConfig,
    explicit_paths: &BTreeSet<String>,
    rows: &mut BTreeMap<String, RowSpec>,
    order: &mut Vec<String>,
) {
    for (name, option) in options {
        let path = format!("options.{}", name);
        rows.insert(
            path.clone(),
            RowSpec {
                path: path.clone(),
                value: string_row_value(effective, &path, &option.default),
                default: SelectionValue::Value(option.default.clone()),
                explicit: explicit_paths.contains(&path),
                metadata_label: Some(option.metadata.label.clone()),
                metadata_category: option.metadata.category.clone(),
                group_policy: RowGroupPolicy::Plain,
                choices: template_option_choices(option),
            },
        );
        order.push(path);
    }
}

fn unavailable_row_reasons(
    root: &Root,
    template: TemplateRef<'_>,
    presentation: Option<&Presentation>,
) -> BTreeMap<String, String> {
    let rules = match template {
        TemplateRef::Retroarch(template) => &template.rules,
        TemplateRef::Generic(template) => &template.rules,
        TemplateRef::Yquake2(template) => &template.rules,
        TemplateRef::Ioquake3(template) => &template.rules,
    };
    let mut reasons = BTreeMap::new();
    for rule in rules {
        if let RuleConsequence::RequiresTool(tool_ref) = &rule.consequence {
            if root.resolve_tool(&tool_ref.to_string()).is_err() {
                let reason = presentation
                    .and_then(|document| document.errors.get(&rule.id))
                    .cloned()
                    .unwrap_or_else(|| rule.id.clone());
                reasons.entry(rule.trigger.path.clone()).or_insert(reason);
            }
        }
    }
    reasons
}

fn row_with_problems_json(
    spec: &RowSpec,
    presentation_row: Option<&PresentationRow>,
    presentation: Option<&Presentation>,
    report: &ValidationReport,
    unavailable_reason: Option<&str>,
) -> Json {
    let mut object = Json::object();
    object.insert("path", Json::String(spec.path.clone()));
    let switch = presentation_row.and_then(|row| row.widget.as_deref()) == Some("switch");
    object.insert(
        "widget",
        Json::String(if switch { "switch" } else { "choice" }.to_string()),
    );
    let label = presentation_row
        .map(|row| row.label.clone())
        .or_else(|| spec.metadata_label.clone())
        .unwrap_or_else(|| spec.path.clone());
    object.insert("label", Json::String(label));
    let group = resolve_group_path(spec, presentation_row);
    if !group.is_empty() {
        object.insert(
            "group",
            Json::Array(group.into_iter().map(Json::String).collect()),
        );
    }
    if switch {
        if let Some(row) = presentation_row {
            object.insert("on", Json::String(row.on.clone().unwrap_or_default()));
            object.insert("off", Json::String(row.off.clone().unwrap_or_default()));
        }
    } else {
        let choices = spec
            .choices
            .iter()
            .map(|(value, default_label)| {
                let key = match value {
                    Json::String(text) => text.clone(),
                    Json::Null => "null".to_string(),
                    other => other.to_compact_string(),
                };
                let label = presentation_row
                    .and_then(|row| row.values.as_ref())
                    .and_then(|values| values.get(&key))
                    .cloned()
                    .unwrap_or_else(|| default_label.clone());
                let mut choice = Json::object();
                choice.insert("value", value.clone());
                choice.insert("label", Json::String(label));
                choice
            })
            .collect();
        object.insert("choices", Json::Array(choices));
    }
    object.insert("value", selection_value_json(&spec.value));
    object.insert("explicit", Json::Bool(spec.explicit));
    object.insert("default", selection_value_json(&spec.default));
    let mut availability = Json::object();
    availability.insert("available", Json::Bool(unavailable_reason.is_none()));
    if let Some(reason) = unavailable_reason {
        availability.insert("reason", Json::String(reason.to_string()));
    }
    object.insert("availability", availability);
    let problems = report
        .problems
        .iter()
        .filter(|problem| problem.path == spec.path)
        .map(|problem| row_problem_json(problem, presentation))
        .collect();
    object.insert("problems", Json::Array(problems));
    object
}

fn template_label(root: &Root, template_id: &str) -> String {
    match root.template(template_id) {
        Some(TemplateRef::Retroarch(template)) => root
            .resolve_distribution(&template.distribution.default.to_string())
            .map(|document| document.metadata.distribution_name.clone())
            .unwrap_or_else(|_| template_id.to_string()),
        Some(TemplateRef::Generic(template)) => root
            .resolve_executable(&template.executable.default.to_string())
            .map(|document| document.metadata.display_name.clone())
            .unwrap_or_else(|_| template_id.to_string()),
        Some(TemplateRef::Yquake2(template)) => template
            .executables
            .get(&template.default_extension)
            .and_then(|exe| root.resolve_executable(&exe.to_string()).ok())
            .map(|document| document.metadata.display_name.clone())
            .unwrap_or_else(|| template_id.to_string()),
        Some(TemplateRef::Ioquake3(template)) => root
            .resolve_executable(&template.executable.to_string())
            .map(|document| document.metadata.display_name.clone())
            .unwrap_or_else(|_| template_id.to_string()),
        None => template_id.to_string(),
    }
}

pub fn options_document(
    root: &Root,
    system: &str,
    preset: Option<&Preset>,
) -> Result<Json, EvaluationError> {
    let index = root
        .systems
        .get(system)
        .ok_or_else(|| EvaluationError::UnknownSystem {
            system: system.to_string(),
        })?;
    let blank_default;
    let effective_preset = match preset {
        Some(preset) => preset,
        None => {
            let default_id = &index.system_default;
            let mut default_preset = root.presets.get(default_id).cloned().ok_or_else(|| {
                EvaluationError::UnknownTemplate {
                    template: default_id.clone(),
                    system: system.to_string(),
                }
            })?;
            default_preset.selection.clear();
            blank_default = default_preset;
            &blank_default
        }
    };
    let evaluation = evaluate(root, system, effective_preset)?;
    let report = validate_preset(root, system, effective_preset)?;
    let template = root.template(&effective_preset.template).ok_or_else(|| {
        EvaluationError::UnknownTemplate {
            template: effective_preset.template.clone(),
            system: system.to_string(),
        }
    })?;
    let presentation = root.presentations.get(template.id());
    let unavailable_reasons = unavailable_row_reasons(root, template, presentation);
    let explicit_paths: BTreeSet<String> = effective_preset.selection.keys().cloned().collect();
    let mut specs = BTreeMap::new();
    let mut order = Vec::new();
    match template {
        TemplateRef::Retroarch(retroarch) => options_for_retroarch(
            root,
            retroarch,
            &evaluation.config,
            &explicit_paths,
            &mut specs,
            &mut order,
        ),
        TemplateRef::Generic(generic) => options_for_generic(
            root,
            generic,
            &evaluation.config,
            &explicit_paths,
            &mut specs,
            &mut order,
        ),
        TemplateRef::Yquake2(yquake2) => append_template_option_rows(
            &yquake2.options,
            &evaluation.config,
            &explicit_paths,
            &mut specs,
            &mut order,
        ),
        TemplateRef::Ioquake3(ioquake3) => append_template_option_rows(
            &ioquake3.options,
            &evaluation.config,
            &explicit_paths,
            &mut specs,
            &mut order,
        ),
    }

    let mut rows = Vec::new();
    let mut emitted = BTreeSet::new();
    if let Some(presentation) = presentation {
        for presentation_row in &presentation.rows {
            let Some(spec) = specs.get(&presentation_row.path) else {
                continue;
            };
            if emitted.insert(presentation_row.path.clone()) {
                rows.push(row_with_problems_json(
                    spec,
                    Some(presentation_row),
                    Some(presentation),
                    &report,
                    unavailable_reasons
                        .get(&presentation_row.path)
                        .map(String::as_str),
                ));
            }
        }
    }
    for path in order {
        if emitted.contains(&path) {
            continue;
        }
        if let Some(spec) = specs.get(&path) {
            rows.push(row_with_problems_json(
                spec,
                None,
                presentation,
                &report,
                unavailable_reasons.get(&path).map(String::as_str),
            ));
        }
    }

    let mut document = Json::object();
    document.insert("schema", Json::String("nitropod.options".to_string()));
    document.insert("version", Json::Number(OPTIONS_DOCUMENT_VERSION));
    document.insert("system", Json::String(system.to_string()));
    document.insert("template", Json::String(effective_preset.template.clone()));
    if index.templates.len() > 1 {
        let templates = index
            .templates
            .iter()
            .map(|id| {
                let mut item = Json::object();
                item.insert("id", Json::String(id.clone()));
                item.insert("label", Json::String(template_label(root, id)));
                item
            })
            .collect();
        document.insert("templates", Json::Array(templates));
    }
    document.insert("rows", Json::Array(rows));
    Ok(document)
}

pub fn presets_document(root: &Root, system: &str) -> Result<Json, EvaluationError> {
    let index = root
        .systems
        .get(system)
        .ok_or_else(|| EvaluationError::UnknownSystem {
            system: system.to_string(),
        })?;
    let presets = index
        .presets
        .iter()
        .filter_map(|id| root.presets.get(id))
        .map(Preset::to_json)
        .collect();
    let mut document = Json::object();
    document.insert("schema", Json::String("nitropod.presets".to_string()));
    document.insert("version", Json::Number(SUPPORTED_DOCUMENT_VERSION));
    document.insert("system", Json::String(system.to_string()));
    document.insert("presets", Json::Array(presets));
    document.insert("systemDefault", Json::String(index.system_default.clone()));
    Ok(document)
}

pub fn validate_document(
    root: &Root,
    system: &str,
    candidate: &CandidatePreset,
) -> Result<Json, EvaluationError> {
    let report = validate_candidate(root, system, candidate)?;
    let (template, selection) = match candidate {
        CandidatePreset::V1(preset) => (
            Json::String(preset.template.clone()),
            Some(&preset.selection),
        ),
        CandidatePreset::SchemaTooNew { .. } | CandidatePreset::UnknownSchema { .. } => {
            (Json::Null, None)
        }
    };
    let problems = report
        .problems
        .iter()
        .map(|problem| validate_problem_json(problem, selection))
        .collect();
    let mut document = Json::object();
    document.insert(
        "schema",
        Json::String("nitropod.validate-result".to_string()),
    );
    document.insert("version", Json::Number(SUPPORTED_DOCUMENT_VERSION));
    document.insert("system", Json::String(system.to_string()));
    document.insert("template", template);
    document.insert("status", Json::String(report.status.as_str().to_string()));
    document.insert("problems", Json::Array(problems));
    Ok(document)
}

pub fn repair_document(
    root: &Root,
    system: &str,
    preset: &Preset,
) -> Result<Json, EvaluationError> {
    let result = repair_preset(root, system, preset)?;
    Ok(result.preset.to_json())
}
