//! Loader and reference resolver for a nitropod root directory.

use crate::document::{
    self, Action, Aliases, CatalogRef, Condition, ConfigExposure, DocumentError, DocumentKind,
    GenericExecutable, GenericTemplate, IdKind, OptionDef, PathGrammar, Presentation, Preset,
    RefKind, RetroarchCore, RetroarchDistribution, RetroarchTemplate, Rule, RuleConsequence,
    SelectionPath, SelectionValue, SystemFile, SystemIndex, Tool, GENERIC_TEMPLATE_SCHEMA_ID,
    PRESET_SCHEMA_ID, RETROARCH_TEMPLATE_SCHEMA_ID, SYSTEM_SCHEMA_ID,
};
use crate::ioquake3::{Ioquake3Template, IOQUAKE3_TEMPLATE_SCHEMA_ID};
use crate::json::{self, Json};
use crate::plugin::CatalogView;
use crate::plugins;
use crate::yquake2::{Yquake2Template, YQUAKE2_TEMPLATE_SCHEMA_ID};

use std::any::Any;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

const ROOT_DIRECTORIES: [&str; 5] = ["catalog", "templates", "systems", "presets", "presentation"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StandaloneTemplate {
    Yquake2(Yquake2Template),
    Ioquake3(Ioquake3Template),
}

impl StandaloneTemplate {
    fn id(&self) -> &str {
        match self {
            StandaloneTemplate::Yquake2(template) => &template.id,
            StandaloneTemplate::Ioquake3(template) => &template.id,
        }
    }

    fn as_template_ref(&self) -> TemplateRef<'_> {
        match self {
            StandaloneTemplate::Yquake2(template) => TemplateRef::Yquake2(template),
            StandaloneTemplate::Ioquake3(template) => TemplateRef::Ioquake3(template),
        }
    }

    fn parse_if_standalone(
        schema_id: &str,
        value: &Json,
        location: &str,
        grammar: &PathGrammar,
    ) -> Result<Option<Self>, DocumentError> {
        match schema_id {
            YQUAKE2_TEMPLATE_SCHEMA_ID => Yquake2Template::parse_at(value, location, grammar)
                .map(StandaloneTemplate::Yquake2)
                .map(Some),
            IOQUAKE3_TEMPLATE_SCHEMA_ID => Ioquake3Template::parse_at(value, location, grammar)
                .map(StandaloneTemplate::Ioquake3)
                .map(Some),
            _ => Ok(None),
        }
    }

    fn executable_refs(&self) -> Vec<&CatalogRef> {
        match self {
            StandaloneTemplate::Yquake2(template) => template.executables.values().collect(),
            StandaloneTemplate::Ioquake3(template) => vec![&template.executable],
        }
    }

    fn rules(&self) -> &[Rule] {
        match self {
            StandaloneTemplate::Yquake2(template) => &template.rules,
            StandaloneTemplate::Ioquake3(template) => &template.rules,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Root {
    pub distributions: BTreeMap<(String, String), RetroarchDistribution>,
    pub cores: BTreeMap<(String, String), RetroarchCore>,
    pub aliases: Aliases,
    pub system_files: BTreeMap<String, SystemFile>,
    pub tools: BTreeMap<(String, String), Tool>,
    pub executables: BTreeMap<(String, String), GenericExecutable>,
    pub retroarch_templates: BTreeMap<String, RetroarchTemplate>,
    pub generic_templates: BTreeMap<String, GenericTemplate>,
    pub standalone_templates: BTreeMap<String, StandaloneTemplate>,
    pub systems: BTreeMap<String, SystemIndex>,
    pub presets: BTreeMap<String, Preset>,
    pub presentations: BTreeMap<String, Presentation>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TemplateRef<'a> {
    Retroarch(&'a RetroarchTemplate),
    Generic(&'a GenericTemplate),
    Yquake2(&'a Yquake2Template),
    Ioquake3(&'a Ioquake3Template),
}

impl<'a> TemplateRef<'a> {
    pub fn id(self) -> &'a str {
        match self {
            TemplateRef::Retroarch(template) => &template.id,
            TemplateRef::Generic(template) => &template.id,
            TemplateRef::Yquake2(template) => &template.id,
            TemplateRef::Ioquake3(template) => &template.id,
        }
    }

    pub fn system(self) -> &'a str {
        match self {
            TemplateRef::Retroarch(template) => &template.system,
            TemplateRef::Generic(template) => &template.system,
            TemplateRef::Yquake2(template) => &template.system,
            TemplateRef::Ioquake3(template) => &template.system,
        }
    }
}

struct SourceLocations {
    retroarch_templates: BTreeMap<String, String>,
    generic_templates: BTreeMap<String, String>,
    standalone_templates: BTreeMap<String, String>,
    systems: BTreeMap<String, String>,
    presets: BTreeMap<String, String>,
    presentations: BTreeMap<String, String>,
    alias_docs: Vec<(String, Aliases)>,
}

struct ParsedDocuments {
    distributions: Vec<(String, RetroarchDistribution)>,
    cores: Vec<(String, RetroarchCore)>,
    system_files: Vec<(String, SystemFile)>,
    tools: Vec<(String, Tool)>,
    executables: Vec<(String, GenericExecutable)>,
    retroarch_templates: Vec<(String, RetroarchTemplate)>,
    generic_templates: Vec<(String, GenericTemplate)>,
    standalone_templates: Vec<(String, StandaloneTemplate)>,
    systems: Vec<(String, SystemIndex)>,
    presets: Vec<(String, Preset)>,
    presentations: Vec<(String, Presentation)>,
    merged_aliases: Aliases,
    alias_docs: Vec<(String, Aliases)>,
}

fn push_document<T>(
    documents: &mut Vec<(String, T)>,
    seen: &mut BTreeMap<String, String>,
    location: String,
    id: String,
    document: T,
    kind: IdKind,
) -> Result<(), DocumentError> {
    if seen.contains_key(&id) {
        return Err(DocumentError::DuplicateId { location, kind, id });
    }
    seen.insert(id, location.clone());
    documents.push((location, document));
    Ok(())
}

fn merge_alias_section(
    family: &str,
    target: &mut BTreeMap<String, BTreeMap<String, String>>,
    source: &BTreeMap<String, BTreeMap<String, String>>,
    location: &str,
) -> Result<(), DocumentError> {
    for (name, table) in source {
        let entry = target.entry(name.clone()).or_default();
        for (alias, release) in table {
            if entry.contains_key(alias) {
                return Err(DocumentError::DuplicateId {
                    location: location.to_string(),
                    kind: IdKind::Alias,
                    id: format!("{}.{}.{}", family, name, alias),
                });
            }
            entry.insert(alias.clone(), release.clone());
        }
    }
    Ok(())
}

fn merge_aliases(
    target: &mut Aliases,
    source: &Aliases,
    location: &str,
) -> Result<(), DocumentError> {
    merge_alias_section(
        "distributions",
        &mut target.distributions,
        &source.distributions,
        location,
    )?;
    merge_alias_section("cores", &mut target.cores, &source.cores, location)?;
    merge_alias_section(
        "executables",
        &mut target.executables,
        &source.executables,
        location,
    )?;
    merge_alias_section("tools", &mut target.tools, &source.tools, location)?;
    Ok(())
}

fn collect_json_files(
    directory: &Path,
    base: &Path,
    files: &mut Vec<(String, PathBuf)>,
) -> Result<(), DocumentError> {
    let entries = fs::read_dir(directory).map_err(|error| DocumentError::Io {
        path: directory.display().to_string(),
        message: error.to_string(),
    })?;
    let mut paths = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| DocumentError::Io {
            path: directory.display().to_string(),
            message: error.to_string(),
        })?;
        paths.push(entry.path());
    }
    paths.sort();
    for path in paths {
        let metadata = fs::metadata(&path).map_err(|error| DocumentError::Io {
            path: path.display().to_string(),
            message: error.to_string(),
        })?;
        if metadata.is_dir() {
            collect_json_files(&path, base, files)?;
        } else if metadata.is_file()
            && path.extension().and_then(|value| value.to_str()) == Some("json")
        {
            let relative = path
                .strip_prefix(base)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            files.push((relative, path));
        }
    }
    Ok(())
}

fn parse_root_document(
    relative: &str,
    value: &Json,
    parsed: &mut ParsedDocuments,
    seen: &mut BTreeMap<&'static str, BTreeMap<String, String>>,
    grammar: &PathGrammar,
) -> Result<(), DocumentError> {
    let object = value
        .as_object()
        .ok_or_else(|| DocumentError::InvalidDocument {
            location: relative.to_string(),
            schema: "<unknown>".to_string(),
            message: "document must be an object".to_string(),
        })?;
    let schema_id = match object.get("schema").and_then(Json::as_str) {
        Some(schema_id) if !schema_id.is_empty() => schema_id.to_string(),
        _ => {
            return Err(DocumentError::InvalidDocument {
                location: relative.to_string(),
                schema: "<unknown>".to_string(),
                message: "field \"schema\" must be a non-empty string".to_string(),
            })
        }
    };
    if let Some(document) =
        StandaloneTemplate::parse_if_standalone(&schema_id, value, relative, grammar)?
    {
        let id = document.id().to_string();
        return push_document(
            &mut parsed.standalone_templates,
            seen.entry("template").or_default(),
            relative.to_string(),
            id,
            document,
            IdKind::Template,
        );
    }
    let Some(kind) = DocumentKind::from_schema_id(&schema_id) else {
        return Err(DocumentError::UnknownSchemaId {
            location: relative.to_string(),
            schema: schema_id,
        });
    };
    let version = match object.get("version") {
        Some(Json::Number(number)) => *number,
        _ => {
            return Err(DocumentError::InvalidDocument {
                location: relative.to_string(),
                schema: schema_id,
                message: "field \"version\" must be an integer".to_string(),
            })
        }
    };
    if version != document::SUPPORTED_DOCUMENT_VERSION {
        return Err(DocumentError::UnsupportedSchemaVersion {
            location: relative.to_string(),
            schema: schema_id,
            version,
        });
    }
    let location = relative.to_string();
    match kind {
        DocumentKind::RetroarchDistribution => {
            let document = RetroarchDistribution::parse_at(value, &location)?;
            let id = format!("{}@{}", document.name, document.release);
            push_document(
                &mut parsed.distributions,
                seen.entry("distribution").or_default(),
                location,
                id,
                document,
                IdKind::Distribution,
            )
        }
        DocumentKind::RetroarchCore => {
            let document = RetroarchCore::parse_at(value, &location)?;
            let id = format!("{}@{}", document.name, document.release);
            push_document(
                &mut parsed.cores,
                seen.entry("core").or_default(),
                location,
                id,
                document,
                IdKind::Core,
            )
        }
        DocumentKind::Aliases => {
            let document = Aliases::parse_at(value, &location)?;
            merge_aliases(&mut parsed.merged_aliases, &document, &location)?;
            parsed.alias_docs.push((location, document));
            Ok(())
        }
        DocumentKind::SystemFiles => {
            let document = document::SystemFiles::parse_at(value, &location)?;
            for file in document.files {
                let seen_files = seen.entry("system_file").or_default();
                if seen_files.contains_key(&file.id) {
                    return Err(DocumentError::DuplicateId {
                        location,
                        kind: IdKind::SystemFile,
                        id: file.id,
                    });
                }
                seen_files.insert(file.id.clone(), location.clone());
                parsed.system_files.push((location.clone(), file));
            }
            Ok(())
        }
        DocumentKind::Tool => {
            let document = Tool::parse_at(value, &location)?;
            let id = format!("{}@{}", document.name, document.release);
            push_document(
                &mut parsed.tools,
                seen.entry("tool").or_default(),
                location,
                id,
                document,
                IdKind::Tool,
            )
        }
        DocumentKind::GenericExecutable => {
            let document = GenericExecutable::parse_at(value, &location)?;
            let id = format!("{}@{}", document.name, document.release);
            push_document(
                &mut parsed.executables,
                seen.entry("executable").or_default(),
                location,
                id,
                document,
                IdKind::Executable,
            )
        }
        DocumentKind::RetroarchTemplate => {
            let document = RetroarchTemplate::parse_at(value, &location, grammar)?;
            let id = document.id.clone();
            push_document(
                &mut parsed.retroarch_templates,
                seen.entry("template").or_default(),
                location,
                id,
                document,
                IdKind::Template,
            )
        }
        DocumentKind::GenericTemplate => {
            let document = GenericTemplate::parse_at(value, &location, grammar)?;
            let id = document.id.clone();
            push_document(
                &mut parsed.generic_templates,
                seen.entry("template").or_default(),
                location,
                id,
                document,
                IdKind::Template,
            )
        }
        DocumentKind::System => {
            let document = SystemIndex::parse_at(value, &location)?;
            let id = document.system.clone();
            push_document(
                &mut parsed.systems,
                seen.entry("system").or_default(),
                location,
                id,
                document,
                IdKind::System,
            )
        }
        DocumentKind::Preset => {
            let document = Preset::parse_at(value, &location, grammar)?;
            let id = document.uuid.clone();
            push_document(
                &mut parsed.presets,
                seen.entry("preset").or_default(),
                location,
                id,
                document,
                IdKind::Preset,
            )
        }
        DocumentKind::Presentation => {
            let document = Presentation::parse_at(value, &location, grammar)?;
            let id = document.template.clone();
            push_document(
                &mut parsed.presentations,
                seen.entry("presentation").or_default(),
                location,
                id,
                document,
                IdKind::Presentation,
            )
        }
        _ => Err(DocumentError::UnknownSchemaId {
            location: relative.to_string(),
            schema: schema_id,
        }),
    }
}

type ResolvedCores<'a> = BTreeMap<String, Vec<&'a RetroarchCore>>;

fn invalid_retroarch_template(location: &str, message: String) -> DocumentError {
    DocumentError::InvalidDocument {
        location: location.to_string(),
        schema: RETROARCH_TEMPLATE_SCHEMA_ID.to_string(),
        message,
    }
}

fn core_option<'a>(core: &'a RetroarchCore, key: &str) -> Option<&'a OptionDef> {
    core.options.iter().find(|option| option.key == key)
}

fn validate_per_core_exposure(
    cores: &[&RetroarchCore],
    location: &str,
    exposure: &ConfigExposure,
) -> Result<(), DocumentError> {
    for key in &exposure.exposed {
        for core in cores {
            if core_option(core, key).is_none() {
                return Err(invalid_retroarch_template(
                    location,
                    format!(
                        "core \"{}@{}\" exposes unknown option \"{}\"",
                        core.name, core.release, key
                    ),
                ));
            }
        }
    }
    for (key, value) in &exposure.fixed {
        for core in cores {
            let Some(option) = core_option(core, key) else {
                return Err(invalid_retroarch_template(
                    location,
                    format!(
                        "core \"{}@{}\" fixes unknown option \"{}\" to value \"{}\"",
                        core.name, core.release, key, value
                    ),
                ));
            };
            if !option
                .value_type
                .values()
                .iter()
                .any(|allowed| allowed == value)
            {
                return Err(invalid_retroarch_template(
                    location,
                    format!(
                        "core \"{}@{}\" fixes option \"{}\" to unknown value \"{}\"",
                        core.name, core.release, key, value
                    ),
                ));
            }
        }
    }
    Ok(())
}

fn validate_rule_core_option(
    resolved_cores: &ResolvedCores<'_>,
    location: &str,
    rule_id: &str,
    path: &str,
    equals: Option<&str>,
) -> Result<(), DocumentError> {
    let parsed = SelectionPath::parse(path, &plugins::path_grammar()).map_err(|error| {
        invalid_retroarch_template(
            location,
            format!(
                "rule \"{}\" has invalid path \"{}\": {}",
                rule_id, path, error
            ),
        )
    })?;
    if parsed.head() != "coreOptions" {
        return Ok(());
    }
    let [core, key] = parsed.args() else {
        return Ok(());
    };
    let comparison = equals
        .map(|value| format!(" with value \"{}\"", value))
        .unwrap_or_default();
    let Some(cores) = resolved_cores.get(core) else {
        return Err(invalid_retroarch_template(
            location,
            format!(
                "rule \"{}\" references unknown core \"{}\" in path \"{}\"{}",
                rule_id, core, path, comparison
            ),
        ));
    };
    for resolved_core in cores {
        let Some(option) = core_option(resolved_core, key) else {
            return Err(invalid_retroarch_template(
                location,
                format!(
                    "rule \"{}\" references unknown option \"{}\" on core \"{}@{}\"{}",
                    rule_id, key, resolved_core.name, resolved_core.release, comparison
                ),
            ));
        };
        if let Some(value) = equals {
            if !option
                .value_type
                .values()
                .iter()
                .any(|allowed| allowed == value)
            {
                return Err(invalid_retroarch_template(
                    location,
                    format!(
                        "rule \"{}\" compares option \"{}\" on core \"{}@{}\" to unknown value \"{}\"",
                        rule_id, key, resolved_core.name, resolved_core.release, value
                    ),
                ));
            }
        }
    }
    Ok(())
}

fn validate_rule_condition_core_option(
    resolved_cores: &ResolvedCores<'_>,
    location: &str,
    rule_id: &str,
    condition: &Condition,
) -> Result<(), DocumentError> {
    validate_rule_core_option(
        resolved_cores,
        location,
        rule_id,
        &condition.path,
        Some(&condition.equals),
    )
}

fn validate_rule_core_options(
    resolved_cores: &ResolvedCores<'_>,
    location: &str,
    rule: &Rule,
) -> Result<(), DocumentError> {
    validate_rule_condition_core_option(resolved_cores, location, &rule.id, &rule.trigger)?;
    for condition in &rule.when {
        validate_rule_condition_core_option(resolved_cores, location, &rule.id, condition)?;
    }
    match &rule.consequence {
        RuleConsequence::RequiresPath(path) => {
            validate_rule_core_option(resolved_cores, location, &rule.id, path, None)
        }
        RuleConsequence::Implies(condition) => {
            validate_rule_condition_core_option(resolved_cores, location, &rule.id, condition)
        }
        RuleConsequence::RequiresTool(_) => Ok(()),
    }
}

impl Root {
    pub fn load(directory: &Path) -> Result<Self, DocumentError> {
        let mut files = Vec::new();
        for directory_name in ROOT_DIRECTORIES {
            let subdirectory = directory.join(directory_name);
            if !subdirectory.is_dir() {
                return Err(DocumentError::MissingDirectory {
                    path: subdirectory.display().to_string(),
                });
            }
            collect_json_files(&subdirectory, directory, &mut files)?;
        }
        files.sort_by(|left, right| left.0.cmp(&right.0));

        let mut parsed = ParsedDocuments {
            distributions: Vec::new(),
            cores: Vec::new(),
            system_files: Vec::new(),
            tools: Vec::new(),
            executables: Vec::new(),
            retroarch_templates: Vec::new(),
            generic_templates: Vec::new(),
            standalone_templates: Vec::new(),
            systems: Vec::new(),
            presets: Vec::new(),
            presentations: Vec::new(),
            merged_aliases: Aliases::default(),
            alias_docs: Vec::new(),
        };
        let mut seen: BTreeMap<&'static str, BTreeMap<String, String>> = BTreeMap::new();
        let grammar = plugins::path_grammar();
        for (relative, path) in files {
            let text = fs::read_to_string(&path).map_err(|error| DocumentError::Io {
                path: path.display().to_string(),
                message: error.to_string(),
            })?;
            let value = json::parse(&text).map_err(|message| DocumentError::InvalidDocument {
                location: relative.clone(),
                schema: "<unknown>".to_string(),
                message: format!("invalid JSON: {}", message),
            })?;
            parse_root_document(&relative, &value, &mut parsed, &mut seen, &grammar)?;
        }

        let locations = SourceLocations {
            retroarch_templates: parsed
                .retroarch_templates
                .iter()
                .map(|(location, document)| (document.id.clone(), location.clone()))
                .collect(),
            generic_templates: parsed
                .generic_templates
                .iter()
                .map(|(location, document)| (document.id.clone(), location.clone()))
                .collect(),
            standalone_templates: parsed
                .standalone_templates
                .iter()
                .map(|(location, document)| (document.id().to_string(), location.clone()))
                .collect(),
            systems: parsed
                .systems
                .iter()
                .map(|(location, document)| (document.system.clone(), location.clone()))
                .collect(),
            presets: parsed
                .presets
                .iter()
                .map(|(location, document)| (document.uuid.clone(), location.clone()))
                .collect(),
            presentations: parsed
                .presentations
                .iter()
                .map(|(location, document)| (document.template.clone(), location.clone()))
                .collect(),
            alias_docs: parsed.alias_docs,
        };

        let distributions = parsed
            .distributions
            .into_iter()
            .map(|(_, document)| {
                let key = (document.name.clone(), document.release.clone());
                (key, document)
            })
            .collect();
        let cores = parsed
            .cores
            .into_iter()
            .map(|(_, document)| {
                let key = (document.name.clone(), document.release.clone());
                (key, document)
            })
            .collect();
        let system_files = parsed
            .system_files
            .into_iter()
            .map(|(_, document)| (document.id.clone(), document))
            .collect();
        let tools = parsed
            .tools
            .into_iter()
            .map(|(_, document)| {
                let key = (document.name.clone(), document.release.clone());
                (key, document)
            })
            .collect();
        let executables = parsed
            .executables
            .into_iter()
            .map(|(_, document)| {
                let key = (document.name.clone(), document.release.clone());
                (key, document)
            })
            .collect();
        let retroarch_templates = parsed
            .retroarch_templates
            .into_iter()
            .map(|(_, document)| (document.id.clone(), document))
            .collect();
        let generic_templates = parsed
            .generic_templates
            .into_iter()
            .map(|(_, document)| (document.id.clone(), document))
            .collect();
        let standalone_templates = parsed
            .standalone_templates
            .into_iter()
            .map(|(_, document)| (document.id().to_string(), document))
            .collect();
        let systems = parsed
            .systems
            .into_iter()
            .map(|(_, document)| (document.system.clone(), document))
            .collect();
        let presets = parsed
            .presets
            .into_iter()
            .map(|(_, document)| (document.uuid.clone(), document))
            .collect();
        let presentations = parsed
            .presentations
            .into_iter()
            .map(|(_, document)| (document.template.clone(), document))
            .collect();

        let root = Root {
            distributions,
            cores,
            aliases: parsed.merged_aliases,
            system_files,
            tools,
            executables,
            retroarch_templates,
            generic_templates,
            standalone_templates,
            systems,
            presets,
            presentations,
        };
        root.validate_loaded(&locations)?;
        Ok(root)
    }

    fn alias_table(&self, kind: RefKind) -> Option<&BTreeMap<String, BTreeMap<String, String>>> {
        match kind {
            RefKind::Distribution => Some(&self.aliases.distributions),
            RefKind::Core => Some(&self.aliases.cores),
            RefKind::Executable => Some(&self.aliases.executables),
            RefKind::Tool => Some(&self.aliases.tools),
            _ => None,
        }
    }

    fn resolve_release_at(
        &self,
        kind: RefKind,
        name: &str,
        selector: &str,
        location: &str,
    ) -> Result<String, DocumentError> {
        let reference = format!("{}@{}", name, selector);
        if self.catalog_contains(kind, name, selector) {
            return Ok(selector.to_string());
        }
        let Some(table) = self.alias_table(kind) else {
            return Err(DocumentError::UnknownRef {
                location: location.to_string(),
                kind,
                reference,
            });
        };
        let Some(target) = table.get(name).and_then(|aliases| aliases.get(selector)) else {
            return Err(DocumentError::UnknownRef {
                location: location.to_string(),
                kind,
                reference,
            });
        };
        if self.catalog_contains(kind, name, target) {
            Ok(target.clone())
        } else {
            Err(DocumentError::UnknownRef {
                location: location.to_string(),
                kind,
                reference,
            })
        }
    }

    fn catalog_contains(&self, kind: RefKind, name: &str, release: &str) -> bool {
        let key = (name.to_string(), release.to_string());
        match kind {
            RefKind::Distribution => self.distributions.contains_key(&key),
            RefKind::Core => self.cores.contains_key(&key),
            RefKind::Executable => self.executables.contains_key(&key),
            RefKind::Tool => self.tools.contains_key(&key),
            _ => false,
        }
    }

    fn resolve_name_at(
        &self,
        kind: RefKind,
        name: &str,
        selector: &str,
        location: &str,
    ) -> Result<String, DocumentError> {
        let release = self.resolve_release_at(kind, name, selector, location)?;
        if self.catalog_contains(kind, name, &release) {
            Ok(release)
        } else {
            Err(DocumentError::UnknownRef {
                location: location.to_string(),
                kind,
                reference: format!("{}@{}", name, selector),
            })
        }
    }

    fn require_catalog_ref(
        &self,
        kind: RefKind,
        reference: &CatalogRef,
        location: &str,
    ) -> Result<(), DocumentError> {
        self.resolve_name_at(kind, &reference.name, &reference.version, location)
            .map(|_| ())
    }

    /// Requires-tool references are soft: syntax is checked during parsing,
    /// while tool presence is resolved during evaluation.
    fn validate_rules(&self, rules: &[Rule], location: &str) -> Result<(), DocumentError> {
        let _ = (rules, location);
        Ok(())
    }

    fn validate_loaded(&self, locations: &SourceLocations) -> Result<(), DocumentError> {
        self.validate_aliases(locations)?;
        self.validate_retroarch_templates(locations)?;
        self.validate_generic_templates(locations)?;
        self.validate_standalone_templates(locations)?;
        self.validate_presets(locations)?;
        self.validate_systems(locations)?;
        self.validate_presentations(locations)?;
        Ok(())
    }

    fn validate_aliases(&self, locations: &SourceLocations) -> Result<(), DocumentError> {
        for (location, aliases) in &locations.alias_docs {
            let sections = [
                (RefKind::Distribution, &aliases.distributions),
                (RefKind::Core, &aliases.cores),
                (RefKind::Executable, &aliases.executables),
                (RefKind::Tool, &aliases.tools),
            ];
            for (kind, section) in sections {
                for (name, table) in section {
                    for (alias, target) in table {
                        if !self.catalog_contains(kind, name, target) {
                            return Err(DocumentError::UnknownRef {
                                location: location.clone(),
                                kind,
                                reference: format!("{}@{}", name, alias),
                            });
                        }
                    }
                }
            }
        }
        Ok(())
    }

    fn validate_retroarch_templates(
        &self,
        locations: &SourceLocations,
    ) -> Result<(), DocumentError> {
        for (id, template) in &self.retroarch_templates {
            let location = locations
                .retroarch_templates
                .get(id)
                .cloned()
                .unwrap_or_default();
            for choice in &template.distribution.choices {
                self.require_catalog_ref(RefKind::Distribution, choice, &location)?;
            }
            self.require_catalog_ref(
                RefKind::Distribution,
                &template.distribution.default,
                &location,
            )?;
            let mut resolved_cores: ResolvedCores<'_> = BTreeMap::new();
            for choice in &template.cores.choices {
                let core = self.resolve_core_ref_at(choice, &location)?;
                resolved_cores
                    .entry(core.name.clone())
                    .or_default()
                    .push(core);
            }
            self.require_catalog_ref(RefKind::Core, &template.cores.default, &location)?;
            for (core_name, exposure) in &template.cores.per_core {
                if let Some(cores) = resolved_cores.get(core_name) {
                    validate_per_core_exposure(cores, &location, exposure)?;
                }
            }
            for slot in &template.system_files {
                for choice in &slot.choices {
                    if !self.system_files.contains_key(choice) {
                        return Err(DocumentError::UnknownRef {
                            location,
                            kind: RefKind::SystemFile,
                            reference: choice.clone(),
                        });
                    }
                }
                if let Some(default) = &slot.default {
                    if !self.system_files.contains_key(default) {
                        return Err(DocumentError::UnknownRef {
                            location,
                            kind: RefKind::SystemFile,
                            reference: default.clone(),
                        });
                    }
                }
            }
            self.validate_rules(&template.rules, &location)?;
            for rule in &template.rules {
                validate_rule_core_options(&resolved_cores, &location, rule)?;
            }
        }
        Ok(())
    }

    fn validate_generic_templates(&self, locations: &SourceLocations) -> Result<(), DocumentError> {
        for (id, template) in &self.generic_templates {
            let location = locations
                .generic_templates
                .get(id)
                .cloned()
                .unwrap_or_default();
            for choice in &template.executable.choices {
                self.require_catalog_ref(RefKind::Executable, choice, &location)?;
            }
            self.require_catalog_ref(RefKind::Executable, &template.executable.default, &location)?;
            self.validate_rules(&template.rules, &location)?;
            for (name, option) in &template.options {
                let Some(apply) = &option.apply else {
                    continue;
                };
                for (value, actions) in apply {
                    for action in actions {
                        let Action::WrapWith { tool } = action else {
                            continue;
                        };
                        let path = format!("options.{}", name);
                        let covered = template.rules.iter().any(|rule| {
                            rule.when.is_empty()
                                && rule.trigger.path.as_str() == path.as_str()
                                && rule.trigger.equals.as_str() == value.as_str()
                                && matches!(
                                    &rule.consequence,
                                    RuleConsequence::RequiresTool(rule_tool) if rule_tool == tool
                                )
                        });
                        if !covered {
                            return Err(DocumentError::InvalidDocument {
                                location: location.clone(),
                                schema: GENERIC_TEMPLATE_SCHEMA_ID.to_string(),
                                message: format!(
                                    "wrapWith tool \"{}\" on option \"{}\" value \"{}\" needs an unconditional matching requires-tool rule",
                                    tool, path, value
                                ),
                            });
                        }
                    }
                }
            }
        }
        Ok(())
    }

    fn validate_standalone_templates(
        &self,
        locations: &SourceLocations,
    ) -> Result<(), DocumentError> {
        for (id, template) in &self.standalone_templates {
            let location = locations
                .standalone_templates
                .get(id)
                .cloned()
                .unwrap_or_default();
            for exe_ref in template.executable_refs() {
                self.require_catalog_ref(RefKind::Executable, exe_ref, &location)?;
            }
            self.validate_rules(template.rules(), &location)?;
        }
        Ok(())
    }

    fn validate_presets(&self, locations: &SourceLocations) -> Result<(), DocumentError> {
        let grammar = plugins::path_grammar();
        for (uuid, preset) in &self.presets {
            let location = locations.presets.get(uuid).cloned().unwrap_or_default();
            if self.template(&preset.template).is_none() {
                return Err(DocumentError::UnknownRef {
                    location,
                    kind: RefKind::Template,
                    reference: preset.template.clone(),
                });
            }
            for (path, value) in &preset.selection {
                let parsed = SelectionPath::parse(path, &grammar).map_err(|error| {
                    DocumentError::InvalidDocument {
                        location: location.clone(),
                        schema: PRESET_SCHEMA_ID.to_string(),
                        message: error,
                    }
                })?;
                match (parsed.head(), value) {
                    ("distribution", SelectionValue::Value(text)) => {
                        let reference = CatalogRef::parse(text).map_err(|error| {
                            DocumentError::InvalidDocument {
                                location: location.clone(),
                                schema: PRESET_SCHEMA_ID.to_string(),
                                message: error,
                            }
                        })?;
                        self.require_catalog_ref(RefKind::Distribution, &reference, &location)?;
                    }
                    ("core", SelectionValue::Value(text)) => {
                        let reference = CatalogRef::parse(text).map_err(|error| {
                            DocumentError::InvalidDocument {
                                location: location.clone(),
                                schema: PRESET_SCHEMA_ID.to_string(),
                                message: error,
                            }
                        })?;
                        self.require_catalog_ref(RefKind::Core, &reference, &location)?;
                    }
                    ("executable", SelectionValue::Value(text)) => {
                        let reference = CatalogRef::parse(text).map_err(|error| {
                            DocumentError::InvalidDocument {
                                location: location.clone(),
                                schema: PRESET_SCHEMA_ID.to_string(),
                                message: error,
                            }
                        })?;
                        self.require_catalog_ref(RefKind::Executable, &reference, &location)?;
                    }
                    (_, SelectionValue::Value(id)) if parsed.is_system_file() => {
                        if !self.system_files.contains_key(id) {
                            return Err(DocumentError::UnknownRef {
                                location,
                                kind: RefKind::SystemFile,
                                reference: id.clone(),
                            });
                        }
                    }
                    (_, SelectionValue::Null) if parsed.is_system_file() => {}
                    (_, SelectionValue::Null) => {
                        return Err(DocumentError::InvalidDocument {
                            location,
                            schema: PRESET_SCHEMA_ID.to_string(),
                            message: format!(
                                "selection value null is only allowed for systemFiles paths, not \"{}\"",
                                path
                            ),
                        });
                    }
                    (_, SelectionValue::Value(_)) => {}
                }
            }
        }
        Ok(())
    }

    fn validate_systems(&self, locations: &SourceLocations) -> Result<(), DocumentError> {
        for (system, index) in &self.systems {
            let location = locations.systems.get(system).cloned().unwrap_or_default();
            for template_id in &index.templates {
                let Some(template) = self.template(template_id) else {
                    return Err(DocumentError::UnknownRef {
                        location,
                        kind: RefKind::Template,
                        reference: template_id.clone(),
                    });
                };
                if template.system() != system {
                    return Err(DocumentError::InvalidDocument {
                        location,
                        schema: SYSTEM_SCHEMA_ID.to_string(),
                        message: format!(
                            "template \"{}\" belongs to system \"{}\", not \"{}\"",
                            template_id,
                            template.system(),
                            system
                        ),
                    });
                }
            }
            for preset_id in &index.presets {
                let Some(preset) = self.presets.get(preset_id) else {
                    return Err(DocumentError::UnknownRef {
                        location,
                        kind: RefKind::Preset,
                        reference: preset_id.clone(),
                    });
                };
                if let Some(template) = self.template(&preset.template) {
                    if template.system() != system {
                        return Err(DocumentError::InvalidDocument {
                            location,
                            schema: SYSTEM_SCHEMA_ID.to_string(),
                            message: format!(
                                "preset \"{}\" uses template \"{}\" for system \"{}\", not \"{}\"",
                                preset_id,
                                preset.template,
                                template.system(),
                                system
                            ),
                        });
                    }
                }
            }
            if !self.presets.contains_key(&index.system_default) {
                return Err(DocumentError::UnknownRef {
                    location,
                    kind: RefKind::Preset,
                    reference: index.system_default.clone(),
                });
            }
            if !index.presets.contains(&index.system_default) {
                return Err(DocumentError::InvalidDocument {
                    location,
                    schema: SYSTEM_SCHEMA_ID.to_string(),
                    message: format!(
                        "systemDefault \"{}\" is not listed in presets",
                        index.system_default
                    ),
                });
            }
        }
        Ok(())
    }

    fn validate_presentations(&self, locations: &SourceLocations) -> Result<(), DocumentError> {
        for (template_id, presentation) in &self.presentations {
            let location = locations
                .presentations
                .get(template_id)
                .cloned()
                .unwrap_or_default();
            if self.template(&presentation.template).is_none() {
                return Err(DocumentError::UnknownRef {
                    location,
                    kind: RefKind::Template,
                    reference: presentation.template.clone(),
                });
            }
        }
        Ok(())
    }

    pub fn system_file(&self, id: &str) -> Option<&SystemFile> {
        self.system_files.get(id)
    }

    pub fn template(&self, id: &str) -> Option<TemplateRef<'_>> {
        if let Some(template) = self.retroarch_templates.get(id) {
            Some(TemplateRef::Retroarch(template))
        } else if let Some(template) = self.generic_templates.get(id) {
            Some(TemplateRef::Generic(template))
        } else {
            self.standalone_templates
                .get(id)
                .map(StandaloneTemplate::as_template_ref)
        }
    }

    fn parse_request_ref(reference: &str, kind: RefKind) -> Result<CatalogRef, DocumentError> {
        let schema = plugins::catalog_kinds()
            .iter()
            .find(|declared| declared.kind == kind)
            .map_or(GENERIC_TEMPLATE_SCHEMA_ID, |declared| declared.schema_id);
        CatalogRef::parse(reference).map_err(|message| DocumentError::InvalidDocument {
            location: "<resolve>".to_string(),
            schema: schema.to_string(),
            message,
        })
    }

    pub fn resolve_distribution(
        &self,
        reference: &str,
    ) -> Result<&RetroarchDistribution, DocumentError> {
        let parsed = Self::parse_request_ref(reference, RefKind::Distribution)?;
        let release = self.resolve_name_at(
            RefKind::Distribution,
            &parsed.name,
            &parsed.version,
            "<resolve>",
        )?;
        self.distributions
            .get(&(parsed.name, release))
            .ok_or_else(|| DocumentError::UnknownRef {
                location: "<resolve>".to_string(),
                kind: RefKind::Distribution,
                reference: reference.to_string(),
            })
    }

    fn resolve_core_ref_at(
        &self,
        reference: &CatalogRef,
        location: &str,
    ) -> Result<&RetroarchCore, DocumentError> {
        let release =
            self.resolve_name_at(RefKind::Core, &reference.name, &reference.version, location)?;
        self.cores
            .get(&(reference.name.clone(), release))
            .ok_or_else(|| DocumentError::UnknownRef {
                location: location.to_string(),
                kind: RefKind::Core,
                reference: reference.to_string(),
            })
    }

    pub fn resolve_core(&self, reference: &str) -> Result<&RetroarchCore, DocumentError> {
        let parsed = Self::parse_request_ref(reference, RefKind::Core)?;
        self.resolve_core_ref_at(&parsed, "<resolve>")
    }

    pub fn resolve_executable(&self, reference: &str) -> Result<&GenericExecutable, DocumentError> {
        let parsed = Self::parse_request_ref(reference, RefKind::Executable)?;
        let release = self.resolve_name_at(
            RefKind::Executable,
            &parsed.name,
            &parsed.version,
            "<resolve>",
        )?;
        self.executables
            .get(&(parsed.name, release))
            .ok_or_else(|| DocumentError::UnknownRef {
                location: "<resolve>".to_string(),
                kind: RefKind::Executable,
                reference: reference.to_string(),
            })
    }

    pub fn resolve_tool(&self, reference: &str) -> Result<&Tool, DocumentError> {
        let parsed = Self::parse_request_ref(reference, RefKind::Tool)?;
        let release =
            self.resolve_name_at(RefKind::Tool, &parsed.name, &parsed.version, "<resolve>")?;
        self.tools
            .get(&(parsed.name, release))
            .ok_or_else(|| DocumentError::UnknownRef {
                location: "<resolve>".to_string(),
                kind: RefKind::Tool,
                reference: reference.to_string(),
            })
    }
}

impl CatalogView for Root {
    fn system_file(&self, id: &str) -> Option<&SystemFile> {
        Root::system_file(self, id)
    }

    fn catalog_entry(&self, kind: RefKind, name: &str, release: &str) -> Option<&dyn Any> {
        let key = (name.to_string(), release.to_string());
        match kind {
            RefKind::Distribution => self
                .distributions
                .get(&key)
                .map(|document| document as &dyn Any),
            RefKind::Core => self.cores.get(&key).map(|document| document as &dyn Any),
            RefKind::Executable => self
                .executables
                .get(&key)
                .map(|document| document as &dyn Any),
            RefKind::Tool => self.tools.get(&key).map(|document| document as &dyn Any),
            _ => None,
        }
    }

    fn catalog_document(&self, kind: RefKind, reference: &str) -> Result<&dyn Any, DocumentError> {
        match kind {
            RefKind::Distribution => self
                .resolve_distribution(reference)
                .map(|document| document as &dyn Any),
            RefKind::Core => self
                .resolve_core(reference)
                .map(|document| document as &dyn Any),
            RefKind::Executable => self
                .resolve_executable(reference)
                .map(|document| document as &dyn Any),
            RefKind::Tool => self
                .resolve_tool(reference)
                .map(|document| document as &dyn Any),
            _ => Err(DocumentError::UnknownRef {
                location: "<resolve>".to_string(),
                kind,
                reference: reference.to_string(),
            }),
        }
    }

    fn resolve_release(
        &self,
        kind: RefKind,
        name: &str,
        selector: &str,
        location: &str,
    ) -> Result<String, DocumentError> {
        self.resolve_name_at(kind, name, selector, location)
    }
}
