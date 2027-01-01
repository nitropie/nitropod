//! Closed registry of the engine plugins compiled into nitropod.
//!
//! This is the only engine-neutral module that names engines. It supplies the selection-path
//! grammar, the catalog and document kinds, the template dispatch and the handler dispatch the
//! core consumes.

use self::generic::{
    GenericCatalog, GenericComposer, GenericExecutable, GenericParsed, GenericTemplate,
};
use self::ioquake3::{Ioquake3Composer, Ioquake3Template, IOQUAKE3_TEMPLATE_SCHEMA_ID};
use self::re3::{Re3Composer, Re3Template, RE3_TEMPLATE_SCHEMA_ID};
use self::retroarch::{RetroarchComposer, RetroarchTemplate};
use self::yquake2::{Yquake2Composer, Yquake2Template, YQUAKE2_TEMPLATE_SCHEMA_ID};
use crate::document::{
    CatalogRef, DisplayDecl, DocumentError, DocumentKind, IdKind, Presentation, Preset, RefKind,
    Rule, SeenIds, SelectionValue, CORE_CATALOG_KINDS, CORE_PATH_RULES,
};
use crate::game::GameManifest;
use crate::json::Json;
use crate::plugin::analysis::{analyze_display, AnalysisError};
use crate::plugin::{
    append_display_row, CatalogKind, CatalogView, CliGroup, EffectiveConfig, Handler, HandlerError,
    LaunchPlan, PathGrammar, PathRule, Problem, ResolvedExecutable, ResolvedSelection, RowSpec,
};
use crate::root::Root;

use std::any::Any;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(crate) mod generic;
pub(crate) mod ioquake3;
pub(crate) mod re3;
pub(crate) mod retroarch;
pub(crate) mod yquake2;

#[cfg(test)]
#[path = "retroarch/specialization_tests.rs"]
mod retroarch_specialization_tests;

const JSON_LOCATION: &str = "<json>";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Plugin {
    Retroarch,
    Generic,
    Ioquake3,
    Yquake2,
    Re3,
}

impl DocumentKind {
    pub const ALL: [DocumentKind; 11] = [
        DocumentKind::RetroarchDistribution,
        DocumentKind::RetroarchCore,
        DocumentKind::Aliases,
        DocumentKind::SystemFiles,
        DocumentKind::Tool,
        DocumentKind::GenericExecutable,
        DocumentKind::RetroarchTemplate,
        DocumentKind::GenericTemplate,
        DocumentKind::System,
        DocumentKind::Preset,
        DocumentKind::Presentation,
    ];

    pub fn from_schema_id(schema_id: &str) -> Option<Self> {
        DocumentKind::ALL
            .into_iter()
            .find(|kind| kind.schema_id() == schema_id)
    }
}

impl Plugin {
    fn path_rules(self) -> &'static [PathRule] {
        match self {
            Plugin::Retroarch => &retroarch::PATH_RULES,
            Plugin::Generic => &generic::PATH_RULES,
            Plugin::Ioquake3 => &ioquake3::PATH_RULES,
            Plugin::Yquake2 => &yquake2::PATH_RULES,
            Plugin::Re3 => &re3::PATH_RULES,
        }
    }

    fn catalog_kinds(self) -> &'static [CatalogKind] {
        match self {
            Plugin::Retroarch => &retroarch::CATALOG_KINDS,
            Plugin::Generic => &generic::CATALOG_KINDS,
            Plugin::Ioquake3 | Plugin::Yquake2 | Plugin::Re3 => &[],
        }
    }

    fn selection_refs(self) -> &'static [(&'static str, RefKind)] {
        match self {
            Plugin::Retroarch => &retroarch::SELECTION_REFS,
            Plugin::Generic => &generic::SELECTION_REFS,
            Plugin::Re3 => &re3::SELECTION_REFS,
            Plugin::Ioquake3 | Plugin::Yquake2 => &[],
        }
    }
}

const PLUGINS: [Plugin; 5] = [
    Plugin::Retroarch,
    Plugin::Generic,
    Plugin::Ioquake3,
    Plugin::Yquake2,
    Plugin::Re3,
];

pub(crate) fn path_grammar() -> PathGrammar {
    let mut rules = CORE_PATH_RULES.to_vec();
    for plugin in PLUGINS {
        for rule in plugin.path_rules() {
            if !rules.contains(rule) {
                rules.push(*rule);
            }
        }
    }
    PathGrammar::new(rules)
}

pub(crate) fn catalog_kinds() -> Vec<CatalogKind> {
    let mut kinds = CORE_CATALOG_KINDS.to_vec();
    for plugin in PLUGINS {
        kinds.extend_from_slice(plugin.catalog_kinds());
    }
    kinds
}

pub(crate) fn selection_ref_kind(head: &str) -> Option<RefKind> {
    PLUGINS
        .iter()
        .flat_map(|plugin| plugin.selection_refs())
        .find(|(declared, _)| *declared == head)
        .map(|(_, kind)| *kind)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StandaloneTemplate {
    Yquake2(Yquake2Template),
    Ioquake3(Ioquake3Template),
    Re3(Re3Template),
}

impl StandaloneTemplate {
    fn id(&self) -> &str {
        match self {
            StandaloneTemplate::Yquake2(template) => &template.id,
            StandaloneTemplate::Ioquake3(template) => &template.id,
            StandaloneTemplate::Re3(template) => &template.id,
        }
    }

    fn as_template_ref(&self) -> TemplateRef<'_> {
        match self {
            StandaloneTemplate::Yquake2(template) => TemplateRef::Yquake2(template),
            StandaloneTemplate::Ioquake3(template) => TemplateRef::Ioquake3(template),
            StandaloneTemplate::Re3(template) => TemplateRef::Re3(template),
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
            RE3_TEMPLATE_SCHEMA_ID => Re3Template::parse_at(value, location, grammar)
                .map(StandaloneTemplate::Re3)
                .map(Some),
            _ => Ok(None),
        }
    }

    fn executable_refs(&self) -> Vec<&CatalogRef> {
        match self {
            StandaloneTemplate::Yquake2(template) => template.executables.values().collect(),
            StandaloneTemplate::Ioquake3(template) => vec![&template.executable],
            StandaloneTemplate::Re3(template) => template
                .executable
                .choices
                .iter()
                .chain(std::iter::once(&template.executable.default))
                .collect(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TemplateRef<'a> {
    Retroarch(&'a RetroarchTemplate),
    Generic(&'a GenericTemplate),
    Yquake2(&'a Yquake2Template),
    Ioquake3(&'a Ioquake3Template),
    Re3(&'a Re3Template),
}

impl<'a> TemplateRef<'a> {
    pub fn id(self) -> &'a str {
        match self {
            TemplateRef::Retroarch(template) => &template.id,
            TemplateRef::Generic(template) => &template.id,
            TemplateRef::Yquake2(template) => &template.id,
            TemplateRef::Ioquake3(template) => &template.id,
            TemplateRef::Re3(template) => &template.id,
        }
    }

    pub fn system(self) -> &'a str {
        match self {
            TemplateRef::Retroarch(template) => &template.system,
            TemplateRef::Generic(template) => &template.system,
            TemplateRef::Yquake2(template) => &template.system,
            TemplateRef::Ioquake3(template) => &template.system,
            TemplateRef::Re3(template) => &template.system,
        }
    }

    pub(crate) fn display(self) -> Option<&'a DisplayDecl> {
        match self {
            TemplateRef::Retroarch(template) => template.display.as_ref(),
            TemplateRef::Generic(template) => template.display.as_ref(),
            TemplateRef::Yquake2(template) => template.display.as_ref(),
            TemplateRef::Ioquake3(template) => template.display.as_ref(),
            TemplateRef::Re3(template) => template.display.as_ref(),
        }
    }

    pub(crate) fn rules(self) -> &'a [Rule] {
        match self {
            TemplateRef::Retroarch(template) => &template.rules,
            TemplateRef::Generic(template) => &template.rules,
            TemplateRef::Yquake2(template) => &template.rules,
            TemplateRef::Ioquake3(template) => &template.rules,
            TemplateRef::Re3(template) => &template.rules,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PluginStores {
    pub retroarch: retroarch::RetroarchCatalog,
    pub generic: GenericCatalog,
    pub standalone: BTreeMap<String, StandaloneTemplate>,
}

#[derive(Default)]
pub(crate) struct PluginParsed {
    retroarch: retroarch::RetroarchParsed,
    generic: GenericParsed,
    standalone: Vec<(String, StandaloneTemplate)>,
}

pub(crate) struct PluginLocations {
    retroarch_templates: BTreeMap<String, String>,
    generic_templates: BTreeMap<String, String>,
    standalone_templates: BTreeMap<String, String>,
}

impl PluginParsed {
    pub(crate) fn parse(
        &mut self,
        kind: DocumentKind,
        value: &Json,
        location: &str,
        grammar: &PathGrammar,
        seen: &mut SeenIds,
    ) -> Result<bool, DocumentError> {
        if self.retroarch.parse(kind, value, location, grammar, seen)? {
            return Ok(true);
        }
        self.generic.parse(kind, value, location, grammar, seen)
    }

    pub(crate) fn parse_schema(
        &mut self,
        schema_id: &str,
        value: &Json,
        location: &str,
        grammar: &PathGrammar,
        seen: &mut SeenIds,
    ) -> Result<bool, DocumentError> {
        let Some(document) =
            StandaloneTemplate::parse_if_standalone(schema_id, value, location, grammar)?
        else {
            return Ok(false);
        };
        let id = document.id().to_string();
        crate::document::push_unique(
            &mut self.standalone,
            seen.entry("template").or_default(),
            location.to_string(),
            id,
            document,
            IdKind::Template,
        )?;
        Ok(true)
    }

    pub(crate) fn finish(self) -> (PluginStores, PluginLocations) {
        let (retroarch, retroarch_templates) = self.retroarch.finish();
        let (generic, generic_templates) = self.generic.finish();
        let standalone_templates = self
            .standalone
            .iter()
            .map(|(location, document)| (document.id().to_string(), location.clone()))
            .collect();
        let standalone = self
            .standalone
            .into_iter()
            .map(|(_, document)| (document.id().to_string(), document))
            .collect();
        (
            PluginStores {
                retroarch,
                generic,
                standalone,
            },
            PluginLocations {
                retroarch_templates,
                generic_templates,
                standalone_templates,
            },
        )
    }
}

impl PluginStores {
    pub(crate) fn entry(&self, kind: RefKind, name: &str, release: &str) -> Option<&dyn Any> {
        let key = (name.to_string(), release.to_string());
        match kind {
            RefKind::Distribution => self
                .retroarch
                .distributions
                .get(&key)
                .map(|document| document as &dyn Any),
            RefKind::Core => self
                .retroarch
                .cores
                .get(&key)
                .map(|document| document as &dyn Any),
            RefKind::Executable => self
                .generic
                .executables
                .get(&key)
                .map(|document| document as &dyn Any),
            _ => None,
        }
    }
}

pub(crate) fn validate_stores(
    stores: &PluginStores,
    view: &dyn CatalogView,
    grammar: &PathGrammar,
    locations: &PluginLocations,
) -> Result<(), DocumentError> {
    retroarch::validate_templates(
        &stores.retroarch,
        view,
        grammar,
        &locations.retroarch_templates,
    )?;
    generic::validate_templates(&stores.generic, view, &locations.generic_templates)?;
    for (id, template) in &stores.standalone {
        let location = locations
            .standalone_templates
            .get(id)
            .cloned()
            .unwrap_or_default();
        for reference in template.executable_refs() {
            view.resolve_release(
                RefKind::Executable,
                &reference.name,
                &reference.version,
                &location,
            )?;
        }
        if let StandaloneTemplate::Re3(re3_template) = template {
            re3::validate_template(re3_template, view, &location)?;
        }
    }
    Ok(())
}

impl Root {
    pub fn template(&self, id: &str) -> Option<TemplateRef<'_>> {
        if let Some(template) = self.plugins.retroarch.templates.get(id) {
            Some(TemplateRef::Retroarch(template))
        } else if let Some(template) = self.plugins.generic.templates.get(id) {
            Some(TemplateRef::Generic(template))
        } else {
            self.plugins
                .standalone
                .get(id)
                .map(StandaloneTemplate::as_template_ref)
        }
    }

    pub fn resolve_distribution(
        &self,
        reference: &str,
    ) -> Result<&retroarch::RetroarchDistribution, DocumentError> {
        let parsed = Self::parse_request_ref(reference, RefKind::Distribution)?;
        let release = self.resolve_name_at(
            RefKind::Distribution,
            &parsed.name,
            &parsed.version,
            "<resolve>",
        )?;
        self.plugins
            .retroarch
            .distributions
            .get(&(parsed.name, release))
            .ok_or_else(|| DocumentError::UnknownRef {
                location: "<resolve>".to_string(),
                kind: RefKind::Distribution,
                reference: reference.to_string(),
            })
    }

    pub fn resolve_core(
        &self,
        reference: &str,
    ) -> Result<&retroarch::RetroarchCore, DocumentError> {
        let parsed = Self::parse_request_ref(reference, RefKind::Core)?;
        self.resolve_core_ref_at(&parsed, "<resolve>")
    }

    fn resolve_core_ref_at(
        &self,
        reference: &CatalogRef,
        location: &str,
    ) -> Result<&retroarch::RetroarchCore, DocumentError> {
        let release =
            self.resolve_name_at(RefKind::Core, &reference.name, &reference.version, location)?;
        self.plugins
            .retroarch
            .cores
            .get(&(reference.name.clone(), release))
            .ok_or_else(|| DocumentError::UnknownRef {
                location: location.to_string(),
                kind: RefKind::Core,
                reference: reference.to_string(),
            })
    }

    pub fn resolve_executable(&self, reference: &str) -> Result<&GenericExecutable, DocumentError> {
        let parsed = Self::parse_request_ref(reference, RefKind::Executable)?;
        let release = self.resolve_name_at(
            RefKind::Executable,
            &parsed.name,
            &parsed.version,
            "<resolve>",
        )?;
        self.plugins
            .generic
            .executables
            .get(&(parsed.name, release))
            .ok_or_else(|| DocumentError::UnknownRef {
                location: "<resolve>".to_string(),
                kind: RefKind::Executable,
                reference: reference.to_string(),
            })
    }
}

pub(crate) fn catalog_document<'a>(
    root: &'a Root,
    kind: RefKind,
    reference: &str,
) -> Result<&'a dyn Any, DocumentError> {
    match kind {
        RefKind::Distribution => root
            .resolve_distribution(reference)
            .map(|document| document as &dyn Any),
        RefKind::Core => root
            .resolve_core(reference)
            .map(|document| document as &dyn Any),
        RefKind::Executable => root
            .resolve_executable(reference)
            .map(|document| document as &dyn Any),
        _ => Err(DocumentError::UnknownRef {
            location: "<resolve>".to_string(),
            kind,
            reference: reference.to_string(),
        }),
    }
}

pub(crate) fn resolve_executable(
    root: &Root,
    reference: &str,
) -> Result<ResolvedExecutable, DocumentError> {
    let document = root.resolve_executable(reference)?;
    Ok(ResolvedExecutable {
        name: document.name.clone(),
        release: document.release.clone(),
        exec: document.exec.clone(),
        display_name: document.metadata.display_name.clone(),
        data_dir: document.data_dir.clone(),
    })
}

pub(crate) struct TemplateAnalysis<'a> {
    pub(crate) distribution: Option<ResolvedSelection>,
    pub(crate) core: Option<ResolvedSelection>,
    pub(crate) executable: Option<ResolvedSelection>,
    pub(crate) rules: &'a [Rule],
}

pub(crate) fn analyze_template<'a>(
    root: &Root,
    preset: &Preset,
    template: TemplateRef<'a>,
    values: &mut BTreeMap<String, SelectionValue>,
    selectable: &mut BTreeSet<String>,
    problems: &mut Vec<Problem>,
) -> Result<TemplateAnalysis<'a>, AnalysisError> {
    let grammar = path_grammar();
    if let Some(decl) = template.display() {
        analyze_display(decl, preset, values, selectable, problems);
    }
    let (distribution, core, executable) = match template {
        TemplateRef::Retroarch(template) => {
            let (distribution, core) = retroarch::analyze_template(
                root, &grammar, preset, template, values, selectable, problems,
            )?;
            (Some(distribution), Some(core), None)
        }
        TemplateRef::Generic(template) => {
            let executable = generic::analyze_template(
                root, &grammar, preset, template, values, selectable, problems,
            )?;
            (None, None, Some(executable))
        }
        TemplateRef::Yquake2(template) => {
            let executable = yquake2::analyze_template(
                root, &grammar, preset, template, values, selectable, problems,
            )?;
            (None, None, Some(executable))
        }
        TemplateRef::Ioquake3(template) => {
            let executable = ioquake3::analyze_template(
                root, &grammar, preset, template, values, selectable, problems,
            )?;
            (None, None, Some(executable))
        }
        TemplateRef::Re3(template) => {
            let executable = re3::analyze_template(
                root, &grammar, preset, template, values, selectable, problems,
            )?;
            (None, None, Some(executable))
        }
    };
    Ok(TemplateAnalysis {
        distribution,
        core,
        executable,
        rules: template.rules(),
    })
}

pub(crate) fn options_rows(
    root: &Root,
    template: TemplateRef<'_>,
    effective: &EffectiveConfig,
    explicit_paths: &BTreeSet<String>,
    rows: &mut BTreeMap<String, RowSpec>,
    order: &mut Vec<String>,
) {
    match template {
        TemplateRef::Retroarch(template) => {
            retroarch::options_for_template(root, template, effective, explicit_paths, rows, order)
        }
        TemplateRef::Generic(template) => {
            generic::options_for_template(root, template, effective, explicit_paths, rows, order)
        }
        TemplateRef::Yquake2(template) => {
            yquake2::options_for_template(template, effective, explicit_paths, rows, order)
        }
        TemplateRef::Ioquake3(template) => {
            ioquake3::options_for_template(template, effective, explicit_paths, rows, order)
        }
        TemplateRef::Re3(template) => {
            re3::options_for_template(root, template, effective, explicit_paths, rows, order)
        }
    }
    if let Some(decl) = template.display() {
        append_display_row(decl, effective, explicit_paths, rows, order);
    }
}

pub(crate) fn template_label(root: &Root, template_id: &str) -> String {
    let fallback = || template_id.to_string();
    let executable_label = |reference: &CatalogRef| {
        root.resolve_executable(&reference.to_string())
            .map(|document| document.metadata.display_name.clone())
    };
    match root.template(template_id) {
        Some(TemplateRef::Retroarch(template)) => root
            .resolve_distribution(&template.distribution.default.to_string())
            .map(|document| document.metadata.distribution_name.clone())
            .unwrap_or_else(|_| fallback()),
        Some(TemplateRef::Generic(template)) => {
            executable_label(&template.executable.default).unwrap_or_else(|_| fallback())
        }
        Some(TemplateRef::Yquake2(template)) => template
            .executables
            .get(&template.default_extension)
            .and_then(|reference| executable_label(reference).ok())
            .unwrap_or_else(fallback),
        Some(TemplateRef::Ioquake3(template)) => {
            executable_label(&template.executable).unwrap_or_else(|_| fallback())
        }
        Some(TemplateRef::Re3(template)) => {
            executable_label(&template.executable.default).unwrap_or_else(|_| fallback())
        }
        None => fallback(),
    }
}

pub fn handler_for(template: TemplateRef<'_>) -> &'static dyn for<'a> Handler<TemplateRef<'a>> {
    match template {
        TemplateRef::Retroarch(_) => &RetroarchHandler,
        TemplateRef::Generic(_) => &GenericHandler,
        TemplateRef::Yquake2(_) => &Yquake2Handler,
        TemplateRef::Ioquake3(_) => &Ioquake3Handler,
        TemplateRef::Re3(_) => &Re3Handler,
    }
}

macro_rules! template_handler {
    ($handler:ident, $composer:expr, $variant:ident, $message:literal) => {
        pub struct $handler;

        impl<'a> Handler<TemplateRef<'a>> for $handler {
            fn compose(
                &self,
                catalog: &dyn CatalogView,
                template: TemplateRef<'a>,
                effective: &EffectiveConfig,
                content: &Path,
                launch_dir: &Path,
            ) -> Result<LaunchPlan, HandlerError> {
                let TemplateRef::$variant(template) = template else {
                    return Err(HandlerError::config($message));
                };
                $composer.compose(catalog, template, effective, content, launch_dir)
            }

            fn compose_for_game(
                &self,
                catalog: &dyn CatalogView,
                template: TemplateRef<'a>,
                effective: &EffectiveConfig,
                game: &GameManifest,
                launch_dir: &Path,
            ) -> Result<LaunchPlan, HandlerError> {
                let TemplateRef::$variant(template) = template else {
                    return Err(HandlerError::config($message));
                };
                $composer.compose_for_game(catalog, template, effective, game, launch_dir)
            }
        }
    };
}

template_handler!(
    RetroarchHandler,
    RetroarchComposer,
    Retroarch,
    "retroarch handler requires a retroarch template"
);
template_handler!(
    GenericHandler,
    GenericComposer,
    Generic,
    "generic handler requires a generic template"
);
template_handler!(
    Ioquake3Handler,
    Ioquake3Composer,
    Ioquake3,
    "ioquake3 handler requires an ioquake3 template"
);
template_handler!(
    Yquake2Handler,
    Yquake2Composer,
    Yquake2,
    "yquake2 handler requires a yquake2 template"
);
template_handler!(
    Re3Handler,
    Re3Composer,
    Re3,
    "re3 handler requires an re3 template"
);

pub(crate) fn cli_groups() -> [&'static CliGroup; 1] {
    [&retroarch::CLI_GROUP]
}

impl RetroarchTemplate {
    pub fn from_json(value: &Json) -> Result<Self, DocumentError> {
        Self::parse_at(value, JSON_LOCATION, &path_grammar())
    }
}

impl GenericTemplate {
    pub fn from_json(value: &Json) -> Result<Self, DocumentError> {
        Self::parse_at(value, JSON_LOCATION, &path_grammar())
    }
}

impl Preset {
    pub fn from_json(value: &Json) -> Result<Self, DocumentError> {
        Self::parse_at(value, JSON_LOCATION, &path_grammar())
    }
}

impl Presentation {
    pub fn from_json(value: &Json) -> Result<Self, DocumentError> {
        Self::parse_at(value, JSON_LOCATION, &path_grammar())
    }
}

impl Ioquake3Template {
    pub fn from_json(value: &Json) -> Result<Self, DocumentError> {
        Self::parse_at(value, JSON_LOCATION, &path_grammar())
    }
}

impl Yquake2Template {
    pub fn from_json(value: &Json) -> Result<Self, DocumentError> {
        Self::parse_at(value, JSON_LOCATION, &path_grammar())
    }
}

impl Re3Template {
    pub fn from_json(value: &Json) -> Result<Self, DocumentError> {
        Self::parse_at(value, JSON_LOCATION, &path_grammar())
    }
}

pub mod schema {
    //! Schema lookup and validation across the core and every plugin.

    use crate::json::Json;

    pub use super::generic::{GENERIC_EXECUTABLE_SCHEMA, GENERIC_TEMPLATE_SCHEMA};
    pub use super::ioquake3::IOQUAKE3_TEMPLATE_SCHEMA;
    pub use super::re3::RE3_TEMPLATE_SCHEMA;
    pub use super::yquake2::YQUAKE2_TEMPLATE_SCHEMA;
    pub use crate::core_schema::{
        validate, ALIASES_SCHEMA, ERROR_SCHEMA, GAME_SCHEMA, OPTIONS_SCHEMA, PRESENTATION_SCHEMA,
        PRESETS_SCHEMA, PRESET_SCHEMA, SYSTEM_FILES_SCHEMA, SYSTEM_SCHEMA, TOOL_SCHEMA,
        VALIDATE_RESULT_SCHEMA,
    };

    pub use super::retroarch::{
        RETROARCH_CORE_OPTIONS_SCHEMA, RETROARCH_CORE_SCHEMA, RETROARCH_DISTRIBUTION_SCHEMA,
        RETROARCH_TEMPLATE_SCHEMA,
    };
    fn plugin_schema_text(name: &str) -> Option<&'static str> {
        match name {
            "retroarch-distribution" | "nitropod.retroarch.distribution" => {
                Some(RETROARCH_DISTRIBUTION_SCHEMA)
            }
            "retroarch-core" | "nitropod.retroarch.core" => Some(RETROARCH_CORE_SCHEMA),
            "retroarch-core-options" | "nitropod.retroarch.core-options" => {
                Some(RETROARCH_CORE_OPTIONS_SCHEMA)
            }
            "retroarch-template" | "nitropod.retroarch.template" => Some(RETROARCH_TEMPLATE_SCHEMA),
            "generic-executable" | "nitropod.generic.executable" => Some(GENERIC_EXECUTABLE_SCHEMA),
            "generic-template" | "nitropod.generic.template" => Some(GENERIC_TEMPLATE_SCHEMA),
            "yquake2-template" | "nitropod.yquake2.template" => Some(YQUAKE2_TEMPLATE_SCHEMA),
            "ioquake3-template" | "nitropod.ioquake3.template" => Some(IOQUAKE3_TEMPLATE_SCHEMA),
            "re3-template" | "nitropod.re3.template" => Some(RE3_TEMPLATE_SCHEMA),
            _ => None,
        }
    }

    pub fn schema_text(name: &str) -> Result<&'static str, String> {
        plugin_schema_text(name)
            .or_else(|| crate::core_schema::core_schema_text(name))
            .ok_or_else(|| format!("unknown schema name \"{}\"", name))
    }

    pub fn validate_schema(name: &str, instance: &Json) -> Result<(), String> {
        crate::core_schema::validate_text(name, schema_text(name)?, instance)
    }
}
