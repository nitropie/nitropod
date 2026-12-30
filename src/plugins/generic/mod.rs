//! Generic plugin: executable catalog and generic templates.

mod analyze;
mod catalog;
mod executable;
mod handler;
mod rows;
mod template;
mod validate;

pub(crate) use analyze::analyze_template;
pub use catalog::GenericCatalog;
pub(crate) use catalog::GenericParsed;
pub use executable::{ExecutableMetadata, GenericExecutable};
pub(crate) use handler::GenericComposer;
pub(crate) use rows::options_for_template;
pub use template::GenericTemplate;
pub(crate) use validate::validate_templates;

use crate::document::{CatalogKind, DocumentKind, PathRule, RefKind};
use crate::plugin::CatalogDocument;

pub const GENERIC_EXECUTABLE_SCHEMA_ID: &str = "nitropod.generic.executable";
pub const GENERIC_TEMPLATE_SCHEMA_ID: &str = "nitropod.generic.template";

pub const GENERIC_EXECUTABLE_SCHEMA: &str =
    include_str!("../../../schemas/plugins/generic/executable.schema.json");
pub const GENERIC_TEMPLATE_SCHEMA: &str =
    include_str!("../../../schemas/plugins/generic/template.schema.json");

pub(crate) const PATH_RULES: [PathRule; 2] = [
    PathRule {
        head: "executable",
        params: &[],
    },
    PathRule {
        head: "options",
        params: &["name"],
    },
];

pub(crate) const SELECTION_REFS: [(&str, RefKind); 1] = [("executable", RefKind::Executable)];

pub(crate) const CATALOG_KINDS: [CatalogKind; 1] = [CatalogKind {
    kind: RefKind::Executable,
    group: "executables",
    schema_id: GENERIC_EXECUTABLE_SCHEMA_ID,
}];

impl DocumentKind {
    #[allow(non_upper_case_globals)]
    pub const GenericExecutable: DocumentKind = DocumentKind::new(
        GENERIC_EXECUTABLE_SCHEMA_ID,
        "generic-executable",
        GENERIC_EXECUTABLE_SCHEMA,
    );
    #[allow(non_upper_case_globals)]
    pub const GenericTemplate: DocumentKind = DocumentKind::new(
        GENERIC_TEMPLATE_SCHEMA_ID,
        "generic-template",
        GENERIC_TEMPLATE_SCHEMA,
    );
}

impl RefKind {
    #[allow(non_upper_case_globals)]
    pub const Executable: RefKind = RefKind::new("executable");
}

impl CatalogDocument for GenericExecutable {
    const KIND: RefKind = RefKind::Executable;
}
