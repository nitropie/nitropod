//! Engine-neutral contract that engine plugins implement and the core consumes.
//!
//! Plugins see the catalog only through [`CatalogView`], parse selection paths against a grammar
//! the registry supplies and declare their own catalog and document kinds.

pub(crate) mod analysis;
mod catalog;
mod cli;
mod handler;
mod model;
mod rows;

pub(crate) use crate::document::{CatalogKind, PathGrammar, PathRule};
pub use crate::document::{DocumentKind, RefKind, SelectionPath};
pub use catalog::{CatalogDocument, CatalogView, ResolvedExecutable};
pub(crate) use cli::{CliGroup, PluginCliError};
pub use handler::{Handler, HandlerError, LaunchFile, LaunchLink, LaunchPlan};
pub use model::{
    DisplayMode, DisplayOutput, EffectiveConfig, Fix, Problem, ProblemKind, ResolvedDisplay,
    ResolvedSelection,
};
pub(crate) use rows::{
    append_display_row, append_executable_choice_row, append_template_option_rows, enum_choices,
    row_choice, string_row_value, RowGroupPolicy, RowSpec,
};
