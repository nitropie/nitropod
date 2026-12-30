//! Option row types that engine plugins fill and the options document renders.

use crate::document::SelectionValue;
use crate::json::Json;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RowGroupPolicy {
    Plain,
    CoreOption,
    SystemFile,
}

pub(crate) struct RowSpec {
    pub(crate) path: String,
    pub(crate) value: SelectionValue,
    pub(crate) default: SelectionValue,
    pub(crate) explicit: bool,
    pub(crate) metadata_label: Option<String>,
    pub(crate) metadata_category: Option<String>,
    pub(crate) group_policy: RowGroupPolicy,
    pub(crate) choices: Vec<(Json, String)>,
}
