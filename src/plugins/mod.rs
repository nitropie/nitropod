//! Closed registry of the engine plugins compiled into nitropod.
//!
//! This is the only engine-neutral module that names engines. It supplies the selection-path
//! grammar, the catalog and document kinds and the handler dispatch the core consumes.

use crate::document::DocumentError;
use crate::document::{
    DocumentKind, GenericExecutable, GenericTemplate, Presentation, Preset, RefKind, RetroarchCore,
    RetroarchDistribution, RetroarchTemplate, CORE_CATALOG_KINDS, CORE_PATH_RULES,
    GENERIC_EXECUTABLE_SCHEMA_ID, GENERIC_TEMPLATE_SCHEMA_ID, RETROARCH_CORE_SCHEMA_ID,
    RETROARCH_DISTRIBUTION_SCHEMA_ID, RETROARCH_TEMPLATE_SCHEMA_ID,
};
use crate::generic::GenericHandler;
use crate::ioquake3::{Ioquake3Handler, Ioquake3Template};
use crate::json::Json;
use crate::plugin::{CatalogDocument, CatalogKind, Handler, PathGrammar, PathRule};
use crate::retroarch::RetroarchHandler;
use crate::root::TemplateRef;
use crate::yquake2::{Yquake2Handler, Yquake2Template};

const JSON_LOCATION: &str = "<json>";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Plugin {
    Retroarch,
    Generic,
    Ioquake3,
    Yquake2,
}

const RETROARCH_PATH_RULES: [PathRule; 4] = [
    PathRule {
        head: "distribution",
        params: &[],
    },
    PathRule {
        head: "core",
        params: &[],
    },
    PathRule {
        head: "config",
        params: &["key"],
    },
    PathRule {
        head: "coreOptions",
        params: &["core", "key"],
    },
];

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

const RETROARCH_CATALOG_KINDS: [CatalogKind; 2] = [
    CatalogKind {
        kind: RefKind::Distribution,
        group: "distributions",
        schema_id: RETROARCH_DISTRIBUTION_SCHEMA_ID,
    },
    CatalogKind {
        kind: RefKind::Core,
        group: "cores",
        schema_id: RETROARCH_CORE_SCHEMA_ID,
    },
];

const GENERIC_CATALOG_KINDS: [CatalogKind; 1] = [CatalogKind {
    kind: RefKind::Executable,
    group: "executables",
    schema_id: GENERIC_EXECUTABLE_SCHEMA_ID,
}];

impl DocumentKind {
    #[allow(non_upper_case_globals)]
    pub const RetroarchDistribution: DocumentKind =
        DocumentKind::new(RETROARCH_DISTRIBUTION_SCHEMA_ID, "retroarch-distribution");
    #[allow(non_upper_case_globals)]
    pub const RetroarchCore: DocumentKind =
        DocumentKind::new(RETROARCH_CORE_SCHEMA_ID, "retroarch-core");
    #[allow(non_upper_case_globals)]
    pub const GenericExecutable: DocumentKind =
        DocumentKind::new(GENERIC_EXECUTABLE_SCHEMA_ID, "generic-executable");
    #[allow(non_upper_case_globals)]
    pub const RetroarchTemplate: DocumentKind =
        DocumentKind::new(RETROARCH_TEMPLATE_SCHEMA_ID, "retroarch-template");
    #[allow(non_upper_case_globals)]
    pub const GenericTemplate: DocumentKind =
        DocumentKind::new(GENERIC_TEMPLATE_SCHEMA_ID, "generic-template");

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
    pub const Distribution: RefKind = RefKind::new("distribution");
    #[allow(non_upper_case_globals)]
    pub const Core: RefKind = RefKind::new("core");
    #[allow(non_upper_case_globals)]
    pub const Executable: RefKind = RefKind::new("executable");
}

impl CatalogDocument for RetroarchDistribution {
    const KIND: RefKind = RefKind::Distribution;
}

impl CatalogDocument for RetroarchCore {
    const KIND: RefKind = RefKind::Core;
}

impl CatalogDocument for GenericExecutable {
    const KIND: RefKind = RefKind::Executable;
}

impl Plugin {
    fn path_rules(self) -> &'static [PathRule] {
        match self {
            Plugin::Retroarch => &RETROARCH_PATH_RULES,
            Plugin::Generic | Plugin::Ioquake3 | Plugin::Yquake2 => &EXECUTABLE_PATH_RULES,
        }
    }

    fn catalog_kinds(self) -> &'static [CatalogKind] {
        match self {
            Plugin::Retroarch => &RETROARCH_CATALOG_KINDS,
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

pub fn handler_for(template: TemplateRef<'_>) -> &'static dyn for<'a> Handler<TemplateRef<'a>> {
    match Plugin::of(template) {
        Plugin::Retroarch => &RetroarchHandler,
        Plugin::Generic => &GenericHandler,
        Plugin::Yquake2 => &Yquake2Handler,
        Plugin::Ioquake3 => &Ioquake3Handler,
    }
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
