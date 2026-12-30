//! Engine-neutral document and catalog reference kinds. Plugins supply the engine values.

use super::{
    ALIASES_SCHEMA_ID, PRESENTATION_SCHEMA_ID, PRESET_SCHEMA_ID, SYSTEM_FILES_SCHEMA_ID,
    SYSTEM_SCHEMA_ID, TOOL_SCHEMA_ID,
};
use crate::core_schema::{
    ALIASES_SCHEMA, PRESENTATION_SCHEMA, PRESET_SCHEMA, SYSTEM_FILES_SCHEMA, SYSTEM_SCHEMA,
    TOOL_SCHEMA,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DocumentKind {
    schema_id: &'static str,
    schema_name: &'static str,
    schema_text: &'static str,
}

impl DocumentKind {
    pub(crate) const fn new(
        schema_id: &'static str,
        schema_name: &'static str,
        schema_text: &'static str,
    ) -> Self {
        DocumentKind {
            schema_id,
            schema_name,
            schema_text,
        }
    }

    pub(crate) fn schema_text(self) -> &'static str {
        self.schema_text
    }

    pub fn schema_id(self) -> &'static str {
        self.schema_id
    }

    pub fn schema_name(self) -> &'static str {
        self.schema_name
    }

    #[allow(non_upper_case_globals)]
    pub const Aliases: DocumentKind =
        DocumentKind::new(ALIASES_SCHEMA_ID, "aliases", ALIASES_SCHEMA);
    #[allow(non_upper_case_globals)]
    pub const SystemFiles: DocumentKind =
        DocumentKind::new(SYSTEM_FILES_SCHEMA_ID, "system-files", SYSTEM_FILES_SCHEMA);
    #[allow(non_upper_case_globals)]
    pub const Tool: DocumentKind = DocumentKind::new(TOOL_SCHEMA_ID, "tool", TOOL_SCHEMA);
    #[allow(non_upper_case_globals)]
    pub const System: DocumentKind = DocumentKind::new(SYSTEM_SCHEMA_ID, "system", SYSTEM_SCHEMA);
    #[allow(non_upper_case_globals)]
    pub const Preset: DocumentKind = DocumentKind::new(PRESET_SCHEMA_ID, "preset", PRESET_SCHEMA);
    #[allow(non_upper_case_globals)]
    pub const Presentation: DocumentKind =
        DocumentKind::new(PRESENTATION_SCHEMA_ID, "presentation", PRESENTATION_SCHEMA);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct RefKind {
    name: &'static str,
}

impl RefKind {
    pub(crate) const fn new(name: &'static str) -> Self {
        RefKind { name }
    }

    pub fn as_str(self) -> &'static str {
        self.name
    }

    #[allow(non_upper_case_globals)]
    pub const Tool: RefKind = RefKind::new("tool");
    #[allow(non_upper_case_globals)]
    pub const SystemFile: RefKind = RefKind::new("system_file");
    #[allow(non_upper_case_globals)]
    pub const Template: RefKind = RefKind::new("template");
    #[allow(non_upper_case_globals)]
    pub const Preset: RefKind = RefKind::new("preset");
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CatalogKind {
    pub(crate) kind: RefKind,
    pub(crate) group: &'static str,
    pub(crate) schema_id: &'static str,
}

pub(crate) const CORE_CATALOG_KINDS: [CatalogKind; 2] = [
    CatalogKind {
        kind: RefKind::Tool,
        group: "tools",
        schema_id: TOOL_SCHEMA_ID,
    },
    CatalogKind {
        kind: RefKind::SystemFile,
        group: "system files",
        schema_id: SYSTEM_FILES_SCHEMA_ID,
    },
];
