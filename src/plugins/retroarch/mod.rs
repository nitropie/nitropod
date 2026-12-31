//! RetroArch plugin: distribution, core and template documents.

mod analyze;
mod catalog;
mod cli;
mod config_layout;
mod core_document;
mod core_options;
pub(crate) mod cores;
mod display;
mod distribution;
mod exposure;
mod handler;
mod merge_core;
mod merge_error;
mod rows;
mod template;
mod validate;

pub(crate) use analyze::analyze_template;
pub use catalog::RetroarchCatalog;
pub(crate) use catalog::RetroarchParsed;
pub(crate) use cli::GROUP as CLI_GROUP;
pub(crate) use core_document::parse_core_option_apply;
pub use core_document::{CoreFlavor, CoreMetadata, RetroarchCore};
pub use distribution::{ConfigPlacement, DistributionMetadata, RetroarchDistribution};
pub use exposure::{ExposedOption, ExposureKind, ResolvedCoreExposure};
#[cfg(test)]
pub(crate) use handler::compose_retroarch_with_registry;
pub(crate) use handler::RetroarchComposer;
pub use merge_core::merge_core;
pub use merge_error::MergeCoreError;
pub(crate) use rows::options_for_template;
pub use template::{ConfigExposure, CoreChoices, CoreExposure, RetroarchTemplate};
pub(crate) use validate::validate_templates;

use crate::document::{CatalogKind, DocumentKind, PathRule, RefKind};
use crate::plugin::CatalogDocument;

pub const RETROARCH_DISTRIBUTION_SCHEMA_ID: &str = "nitropod.retroarch.distribution";
pub const RETROARCH_CORE_SCHEMA_ID: &str = "nitropod.retroarch.core";
pub const RETROARCH_TEMPLATE_SCHEMA_ID: &str = "nitropod.retroarch.template";

pub const RETROARCH_DISTRIBUTION_SCHEMA: &str =
    include_str!("../../../schemas/plugins/retroarch/distribution.schema.json");
pub const RETROARCH_CORE_SCHEMA: &str =
    include_str!("../../../schemas/plugins/retroarch/core.schema.json");
pub const RETROARCH_TEMPLATE_SCHEMA: &str =
    include_str!("../../../schemas/plugins/retroarch/template.schema.json");
pub const RETROARCH_CORE_OPTIONS_SCHEMA: &str =
    include_str!("../../../schemas/plugins/retroarch/core-options.schema.json");

pub(crate) const PATH_RULES: [PathRule; 4] = [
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

pub(crate) const SELECTION_REFS: [(&str, RefKind); 2] = [
    ("distribution", RefKind::Distribution),
    ("core", RefKind::Core),
];

pub(crate) const CATALOG_KINDS: [CatalogKind; 2] = [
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

impl DocumentKind {
    #[allow(non_upper_case_globals)]
    pub const RetroarchDistribution: DocumentKind = DocumentKind::new(
        RETROARCH_DISTRIBUTION_SCHEMA_ID,
        "retroarch-distribution",
        RETROARCH_DISTRIBUTION_SCHEMA,
    );
    #[allow(non_upper_case_globals)]
    pub const RetroarchCore: DocumentKind = DocumentKind::new(
        RETROARCH_CORE_SCHEMA_ID,
        "retroarch-core",
        RETROARCH_CORE_SCHEMA,
    );
    #[allow(non_upper_case_globals)]
    pub const RetroarchTemplate: DocumentKind = DocumentKind::new(
        RETROARCH_TEMPLATE_SCHEMA_ID,
        "retroarch-template",
        RETROARCH_TEMPLATE_SCHEMA,
    );
}

impl RefKind {
    #[allow(non_upper_case_globals)]
    pub const Distribution: RefKind = RefKind::new("distribution");
    #[allow(non_upper_case_globals)]
    pub const Core: RefKind = RefKind::new("core");
}

impl CatalogDocument for RetroarchDistribution {
    const KIND: RefKind = RefKind::Distribution;
}

impl CatalogDocument for RetroarchCore {
    const KIND: RefKind = RefKind::Core;
}
