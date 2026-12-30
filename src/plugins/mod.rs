//! Closed registry of the engine plugins compiled into nitropod.
//!
//! This is the only engine-neutral module that names engines. It supplies the selection-path
//! grammar, the catalog and document kinds and the handler dispatch the core consumes.

use self::retroarch::{RetroarchComposer, RetroarchTemplate};
use crate::document::DocumentError;
use crate::document::{
    DocumentKind, GenericExecutable, GenericTemplate, Presentation, Preset, RefKind, SeenIds,
    SelectionValue, CORE_CATALOG_KINDS, CORE_PATH_RULES, GENERIC_EXECUTABLE_SCHEMA_ID,
    GENERIC_TEMPLATE_SCHEMA_ID,
};
use crate::generic::GenericHandler;
use crate::ioquake3::{Ioquake3Handler, Ioquake3Template};
use crate::json::Json;
use std::any::Any;
use std::collections::BTreeMap;

use crate::game::GameManifest;
use crate::plugin::analysis::AnalysisError;
use crate::plugin::{
    CatalogDocument, CatalogKind, CatalogView, CliGroup, EffectiveConfig, Handler, HandlerError,
    LaunchPlan, PathGrammar, PathRule, Problem, ResolvedSelection, RowSpec,
};
use crate::root::Root;
use crate::root::TemplateRef;
use crate::yquake2::{Yquake2Handler, Yquake2Template};
use std::collections::BTreeSet;
use std::path::Path;

pub(crate) mod retroarch;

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
}

const EXECUTABLE_PATH_RULES: [PathRule; 2] = [
    PathRule {
        head: "executable",
        params: &[],
    },
    PathRule {
        head: "options",
        params: &["name"],
    },
];

const GENERIC_CATALOG_KINDS: [CatalogKind; 1] = [CatalogKind {
    kind: RefKind::Executable,
    group: "executables",
    schema_id: GENERIC_EXECUTABLE_SCHEMA_ID,
}];

impl DocumentKind {
    #[allow(non_upper_case_globals)]
    pub const GenericExecutable: DocumentKind = DocumentKind::new(
        GENERIC_EXECUTABLE_SCHEMA_ID,
        "generic-executable",
        schema::GENERIC_EXECUTABLE_SCHEMA,
    );
    #[allow(non_upper_case_globals)]
    pub const GenericTemplate: DocumentKind = DocumentKind::new(
        GENERIC_TEMPLATE_SCHEMA_ID,
        "generic-template",
        schema::GENERIC_TEMPLATE_SCHEMA,
    );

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

impl RefKind {
    #[allow(non_upper_case_globals)]
    pub const Executable: RefKind = RefKind::new("executable");
}

impl CatalogDocument for GenericExecutable {
    const KIND: RefKind = RefKind::Executable;
}

impl Plugin {
    fn path_rules(self) -> &'static [PathRule] {
        match self {
            Plugin::Retroarch => &retroarch::PATH_RULES,
            Plugin::Generic | Plugin::Ioquake3 | Plugin::Yquake2 => &EXECUTABLE_PATH_RULES,
        }
    }

    fn catalog_kinds(self) -> &'static [CatalogKind] {
        match self {
            Plugin::Retroarch => &retroarch::CATALOG_KINDS,
            Plugin::Generic => &GENERIC_CATALOG_KINDS,
            Plugin::Ioquake3 | Plugin::Yquake2 => &[],
        }
    }

    fn of(template: TemplateRef<'_>) -> Plugin {
        match template {
            TemplateRef::Retroarch(_) => Plugin::Retroarch,
            TemplateRef::Generic(_) => Plugin::Generic,
            TemplateRef::Yquake2(_) => Plugin::Yquake2,
            TemplateRef::Ioquake3(_) => Plugin::Ioquake3,
        }
    }
}

const PLUGINS: [Plugin; 4] = [
    Plugin::Retroarch,
    Plugin::Generic,
    Plugin::Ioquake3,
    Plugin::Yquake2,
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

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PluginStores {
    pub retroarch: retroarch::RetroarchCatalog,
}

#[derive(Default)]
pub(crate) struct PluginParsed {
    retroarch: retroarch::RetroarchParsed,
}

pub(crate) struct PluginLocations {
    retroarch_templates: BTreeMap<String, String>,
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
        self.retroarch.parse(kind, value, location, grammar, seen)
    }

    pub(crate) fn finish(self) -> (PluginStores, PluginLocations) {
        let (retroarch, retroarch_templates) = self.retroarch.finish();
        (
            PluginStores { retroarch },
            PluginLocations {
                retroarch_templates,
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
    )
}

pub fn handler_for(template: TemplateRef<'_>) -> &'static dyn for<'a> Handler<TemplateRef<'a>> {
    match Plugin::of(template) {
        Plugin::Retroarch => &RetroarchHandler,
        Plugin::Generic => &GenericHandler,
        Plugin::Yquake2 => &Yquake2Handler,
        Plugin::Ioquake3 => &Ioquake3Handler,
    }
}

pub struct RetroarchHandler;

impl<'a> Handler<TemplateRef<'a>> for RetroarchHandler {
    fn compose(
        &self,
        catalog: &dyn CatalogView,
        template: TemplateRef<'a>,
        effective: &EffectiveConfig,
        content: &Path,
        launch_dir: &Path,
    ) -> Result<LaunchPlan, HandlerError> {
        let TemplateRef::Retroarch(template) = template else {
            return Err(requires_retroarch_template());
        };
        RetroarchComposer.compose(catalog, template, effective, content, launch_dir)
    }

    fn compose_for_game(
        &self,
        catalog: &dyn CatalogView,
        template: TemplateRef<'a>,
        effective: &EffectiveConfig,
        game: &GameManifest,
        launch_dir: &Path,
    ) -> Result<LaunchPlan, HandlerError> {
        let TemplateRef::Retroarch(template) = template else {
            return Err(requires_retroarch_template());
        };
        RetroarchComposer.compose_for_game(catalog, template, effective, game, launch_dir)
    }
}

fn requires_retroarch_template() -> HandlerError {
    HandlerError::config("retroarch handler requires a retroarch template")
}

pub(crate) fn cli_groups() -> [&'static CliGroup; 1] {
    [&retroarch::CLI_GROUP]
}

pub(crate) fn analyze_retroarch_template(
    root: &Root,
    preset: &Preset,
    template: &RetroarchTemplate,
    values: &mut BTreeMap<String, SelectionValue>,
    selectable: &mut BTreeSet<String>,
    problems: &mut Vec<Problem>,
) -> Result<(ResolvedSelection, ResolvedSelection), AnalysisError> {
    retroarch::analyze_template(
        root,
        &path_grammar(),
        preset,
        template,
        values,
        selectable,
        problems,
    )
}

pub(crate) fn options_for_retroarch(
    root: &Root,
    template: &RetroarchTemplate,
    effective: &EffectiveConfig,
    explicit_paths: &BTreeSet<String>,
    rows: &mut BTreeMap<String, RowSpec>,
    order: &mut Vec<String>,
) {
    retroarch::options_for_template(root, template, effective, explicit_paths, rows, order);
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

pub mod schema {
    //! Schema lookup and validation across the core and every plugin.

    use crate::json::Json;

    pub use crate::core_schema::{
        validate, ALIASES_SCHEMA, ERROR_SCHEMA, GAME_SCHEMA, OPTIONS_SCHEMA, PRESENTATION_SCHEMA,
        PRESETS_SCHEMA, PRESET_SCHEMA, SYSTEM_FILES_SCHEMA, SYSTEM_SCHEMA, TOOL_SCHEMA,
        VALIDATE_RESULT_SCHEMA,
    };
    pub use crate::ioquake3::IOQUAKE3_TEMPLATE_SCHEMA;
    pub use crate::yquake2::YQUAKE2_TEMPLATE_SCHEMA;

    pub use super::retroarch::{
        PROBE_OUTPUT_SCHEMA, RETROARCH_CORE_SCHEMA, RETROARCH_DISTRIBUTION_SCHEMA,
        RETROARCH_TEMPLATE_SCHEMA,
    };
    pub const GENERIC_EXECUTABLE_SCHEMA: &str =
        include_str!("../../schemas/plugins/generic/executable.schema.json");
    pub const GENERIC_TEMPLATE_SCHEMA: &str =
        include_str!("../../schemas/plugins/generic/template.schema.json");

    fn plugin_schema_text(name: &str) -> Option<&'static str> {
        match name {
            "retroarch-distribution" | "nitropod.retroarch.distribution" => {
                Some(RETROARCH_DISTRIBUTION_SCHEMA)
            }
            "retroarch-core" | "nitropod.retroarch.core" => Some(RETROARCH_CORE_SCHEMA),
            "probe-output" | "nitropod.retroarch.core-probe" => Some(PROBE_OUTPUT_SCHEMA),
            "retroarch-template" | "nitropod.retroarch.template" => Some(RETROARCH_TEMPLATE_SCHEMA),
            "generic-executable" | "nitropod.generic.executable" => Some(GENERIC_EXECUTABLE_SCHEMA),
            "generic-template" | "nitropod.generic.template" => Some(GENERIC_TEMPLATE_SCHEMA),
            "yquake2-template" | "nitropod.yquake2.template" => Some(YQUAKE2_TEMPLATE_SCHEMA),
            "ioquake3-template" | "nitropod.ioquake3.template" => Some(IOQUAKE3_TEMPLATE_SCHEMA),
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
