//! Engine-neutral contract that engine plugins implement and the core consumes.
//!
//! Plugins see the catalog only through [`CatalogView`], parse selection paths against a grammar
//! the registry supplies and declare their own catalog and document kinds.

mod catalog;
mod handler;
mod model;
mod rows;

pub(crate) use crate::document::{CatalogKind, PathGrammar, PathRule};
pub use crate::document::{DocumentKind, RefKind, SelectionPath};
pub use catalog::{CatalogDocument, CatalogView};
pub use handler::{Handler, HandlerError, LaunchFile, LaunchLink, LaunchPlan};
pub use model::{EffectiveConfig, Fix, Problem, ProblemKind, ResolvedSelection};
pub(crate) use rows::{RowGroupPolicy, RowSpec};
