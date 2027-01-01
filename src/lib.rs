//! Nitropie launch option configurator framework.

pub mod cli;
mod core_schema;
pub(crate) mod display_client;
pub mod document;
pub mod evaluation;
pub mod game;
pub mod json;
pub mod launch;
pub mod plugin;
pub(crate) mod plugins;
pub mod protocol;
pub mod repair;
pub mod root;
pub(crate) mod standalone;

pub use cli::{error_json, run_cli, CliError, EXIT_CONFIG};
pub use display_client::resolve_launch_display;
pub use document::{
    Action, Aliases, CatalogRef, ChoiceSet, Condition, DisplayAccept, DisplayDecl,
    DisplayPreference, DisplayPreset, DisplaySize, DocumentError, DocumentKind, IdKind, OptionDef,
    OptionMetadata, OptionOrigin, Presentation, PresentationRow, Preset, PresetOrigin, RefKind,
    Rule, RuleConsequence, SelectionPath, SelectionValue, SetKeyTarget, StdinPolicy, SystemFile,
    SystemFileMetadata, SystemFileSlot, SystemFiles, SystemIndex, TemplateOption, Tool, ValueType,
    ALIASES_SCHEMA_ID, PRESENTATION_SCHEMA_ID, PRESET_SCHEMA_ID, SYSTEM_FILES_SCHEMA_ID,
    SYSTEM_SCHEMA_ID, TOOL_SCHEMA_ID,
};
pub use evaluation::{
    evaluate, validate_candidate, validate_preset, validate_preset_json, CandidatePreset,
    Evaluation, EvaluationError, RuleViolation, ValidationReport, ValidationStatus,
};
pub use game::{
    is_game_manifest, load_game_manifest, parse_game_manifest, GameError, GameManifest,
    GAME_SCHEMA_ID,
};
pub use json::Json;
pub use launch::{build_argv, LaunchError, LaunchRuntime};
pub use plugin::{
    CatalogView, DisplayMode, DisplayOutput, EffectiveConfig, Fix, Handler, HandlerError,
    LaunchFile, LaunchLink, LaunchPlan, Problem, ProblemKind, ResolvedDisplay, ResolvedSelection,
};
pub use plugins::generic::{
    ExecutableMetadata, GenericExecutable, GenericTemplate, GENERIC_EXECUTABLE_SCHEMA_ID,
    GENERIC_TEMPLATE_SCHEMA_ID,
};
pub use plugins::ioquake3::{Ioquake3Template, IOQUAKE3_TEMPLATE_SCHEMA_ID};
pub use plugins::re3::{Re3Template, RE3_TEMPLATE_SCHEMA_ID};
pub use plugins::retroarch::{merge_core, MergeCoreError};
pub use plugins::retroarch::{
    ConfigExposure, ConfigPlacement, CoreChoices, CoreExposure, CoreFlavor, CoreMetadata,
    DistributionMetadata, ExposedOption, ExposureKind, ResolvedCoreExposure, RetroarchCore,
    RetroarchDistribution, RetroarchTemplate, RETROARCH_CORE_SCHEMA_ID,
    RETROARCH_DISTRIBUTION_SCHEMA_ID, RETROARCH_TEMPLATE_SCHEMA_ID,
};
pub use plugins::yquake2::{Yquake2Template, YQUAKE2_TEMPLATE_SCHEMA_ID};
pub use plugins::{
    handler_for, schema, GenericHandler, Ioquake3Handler, Re3Handler, RetroarchHandler,
    StandaloneTemplate, TemplateRef, Yquake2Handler,
};
pub use protocol::{options_document, presets_document, repair_document, validate_document};
pub use repair::{repair_preset, RepairResult};
pub use root::Root;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_json_matches_schema() {
        let value = error_json("usage", "bad arguments");
        schema::validate_schema("error", &value).expect("error must match its schema");
    }
}
