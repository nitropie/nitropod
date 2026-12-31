//! RetroArch template documents and their exposure and core choice sections.

use crate::document::*;
use crate::json::Json;
use std::collections::BTreeSet;

use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigExposure {
    pub exposed: Vec<String>,
    pub fixed: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoreExposure {
    pub exposed: Vec<String>,
    pub fixed: BTreeMap<String, String>,
    pub expose_all: bool,
    pub defaults: BTreeMap<String, String>,
}

fn parse_config_exposure(
    value: &Json,
    schema_id: &str,
    location: &str,
) -> Result<ConfigExposure, DocumentError> {
    let object = object_value(value, "config", schema_id, location)?;
    parse_exposure_lists(object, schema_id, location)
}

fn parse_core_exposure(
    value: &Json,
    schema_id: &str,
    location: &str,
) -> Result<CoreExposure, DocumentError> {
    let object = object_value(value, "perCore entry", schema_id, location)?;
    let ConfigExposure { exposed, fixed } = parse_exposure_lists(object, schema_id, location)?;
    let expose_all = match object.get("exposeAll") {
        None => false,
        Some(Json::Bool(flag)) => *flag,
        Some(_) => {
            return Err(invalid(
                location,
                schema_id,
                "exposeAll must be a boolean".to_string(),
            ))
        }
    };
    let mut defaults = BTreeMap::new();
    if let Some(defaults_value) = object.get("defaults") {
        for (key, item) in object_value(defaults_value, "defaults", schema_id, location)? {
            if key.contains('.') {
                return Err(invalid(
                    location,
                    schema_id,
                    format!("defaults key \"{}\" must not contain dots", key),
                ));
            }
            let text = string_value(item, "defaults value", schema_id, location)?;
            defaults.insert(key.clone(), text.to_string());
        }
    }
    Ok(CoreExposure {
        exposed,
        fixed,
        expose_all,
        defaults,
    })
}

fn parse_exposure_lists(
    object: &BTreeMap<String, Json>,
    schema_id: &str,
    location: &str,
) -> Result<ConfigExposure, DocumentError> {
    let exposed_value = object
        .get("exposed")
        .ok_or_else(|| invalid(location, schema_id, "missing field \"exposed\""))?;
    let mut exposed = Vec::new();
    let mut exposed_keys = BTreeSet::new();
    for item in array_value(exposed_value, "exposed", schema_id, location)? {
        let key = string_value(item, "exposed key", schema_id, location)?.to_string();
        if key.contains('.') {
            return Err(invalid(
                location,
                schema_id,
                format!("config key \"{}\" must not contain dots", key),
            ));
        }
        if !exposed_keys.insert(key.clone()) {
            return Err(DocumentError::DuplicateId {
                location: location.to_string(),
                kind: IdKind::Config,
                id: key,
            });
        }
        exposed.push(key);
    }
    let fixed_value = object
        .get("fixed")
        .ok_or_else(|| invalid(location, schema_id, "missing field \"fixed\""))?;
    let fixed_object = object_value(fixed_value, "fixed", schema_id, location)?;
    let mut fixed = BTreeMap::new();
    for (key, item) in fixed_object {
        if key.contains('.') {
            return Err(invalid(
                location,
                schema_id,
                format!("config key \"{}\" must not contain dots", key),
            ));
        }
        if exposed_keys.contains(key) {
            return Err(invalid(
                location,
                schema_id,
                format!("config key \"{}\" is both exposed and fixed", key),
            ));
        }
        let text = string_value(item, "fixed value", schema_id, location)?;
        fixed.insert(key.clone(), text.to_string());
    }
    Ok(ConfigExposure { exposed, fixed })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoreChoices {
    pub choices: Vec<CatalogRef>,
    pub default: CatalogRef,
    pub per_core: BTreeMap<String, CoreExposure>,
}

fn parse_core_choices(
    value: &Json,
    schema_id: &str,
    location: &str,
) -> Result<CoreChoices, DocumentError> {
    let object = object_value(value, "cores", schema_id, location)?;
    let choices_value = object
        .get("choices")
        .ok_or_else(|| invalid(location, schema_id, "missing field \"choices\""))?;
    let mut choices = Vec::new();
    let mut choice_names = BTreeSet::new();
    let mut seen = BTreeSet::new();
    for choice in array_value(choices_value, "choices", schema_id, location)? {
        let text = string_value(choice, "choice", schema_id, location)?;
        let reference = parse_catalog_ref(text, schema_id, location)?;
        if !seen.insert(reference.to_string()) {
            return Err(invalid(
                location,
                schema_id,
                format!("duplicate core choice ref \"{}\"", reference),
            ));
        }
        choice_names.insert(reference.name.clone());
        choices.push(reference);
    }
    let default_text = string_field(object, "default", schema_id, location)?;
    let default = parse_catalog_ref(default_text, schema_id, location)?;
    if !choices.iter().any(|choice| choice == &default) {
        return Err(invalid(
            location,
            schema_id,
            format!("default core ref \"{}\" is not listed in choices", default),
        ));
    }
    let per_core_value = object
        .get("perCore")
        .ok_or_else(|| invalid(location, schema_id, "missing field \"perCore\""))?;
    let per_core_object = object_value(per_core_value, "perCore", schema_id, location)?;
    let mut per_core = BTreeMap::new();
    for (name, exposure_value) in per_core_object {
        if !choice_names.contains(name) {
            return Err(invalid(
                location,
                schema_id,
                format!("perCore names core \"{}\" which is not in choices", name),
            ));
        }
        per_core.insert(
            name.clone(),
            parse_core_exposure(exposure_value, schema_id, location)?,
        );
    }
    Ok(CoreChoices {
        choices,
        default,
        per_core,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RetroarchTemplate {
    pub id: String,
    pub system: String,
    pub distribution: ChoiceSet,
    pub config: ConfigExposure,
    pub cores: CoreChoices,
    pub system_files: Vec<SystemFileSlot>,
    pub rules: Vec<Rule>,
    pub launch_stdin: StdinPolicy,
    pub display: Option<DisplayDecl>,
}

impl RetroarchTemplate {
    pub(crate) fn parse_at(
        value: &Json,
        location: &str,
        grammar: &PathGrammar,
    ) -> Result<Self, DocumentError> {
        let kind = DocumentKind::RetroarchTemplate;
        let schema_id = kind.schema_id();
        check_document_header(value, kind, location)?;
        let object = object_value(value, "document", schema_id, location)?;
        let id = string_field(object, "id", schema_id, location)?.to_string();
        if id.contains('@') {
            return Err(invalid(
                location,
                schema_id,
                format!("template id \"{}\" must not contain @", id),
            ));
        }
        let system = string_field(object, "system", schema_id, location)?.to_string();
        let distribution_value = object
            .get("distribution")
            .ok_or_else(|| invalid(location, schema_id, "missing field \"distribution\""))?;
        let distribution = parse_choice_set(distribution_value, schema_id, location)?;
        let config_value = object
            .get("config")
            .ok_or_else(|| invalid(location, schema_id, "missing field \"config\""))?;
        let config = parse_config_exposure(config_value, schema_id, location)?;
        let cores_value = object
            .get("cores")
            .ok_or_else(|| invalid(location, schema_id, "missing field \"cores\""))?;
        let cores = parse_core_choices(cores_value, schema_id, location)?;
        let system_files_value = object
            .get("systemFiles")
            .ok_or_else(|| invalid(location, schema_id, "missing field \"systemFiles\""))?;
        let mut system_files = Vec::new();
        let mut slots = BTreeSet::new();
        for slot_value in array_value(system_files_value, "systemFiles", schema_id, location)? {
            let slot = parse_system_file_slot(slot_value, schema_id, location)?;
            if !slots.insert(slot.slot.clone()) {
                return Err(DocumentError::DuplicateId {
                    location: location.to_string(),
                    kind: IdKind::SystemFileSlot,
                    id: slot.slot.clone(),
                });
            }
            system_files.push(slot);
        }
        let rules_value = object
            .get("rules")
            .ok_or_else(|| invalid(location, schema_id, "missing field \"rules\""))?;
        let rules = parse_rules(rules_value, schema_id, location, grammar)?;
        let launch_stdin = match object.get("launch") {
            None => StdinPolicy::Inherit,
            Some(value) => parse_launch_stdin(value, schema_id, location)?,
        };
        let display = parse_display_section(object, schema_id, location)?;
        Ok(RetroarchTemplate {
            id,
            system,
            distribution,
            config,
            cores,
            system_files,
            rules,
            launch_stdin,
            display,
        })
    }
}
