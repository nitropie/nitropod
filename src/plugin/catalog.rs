//! Read-only catalog access that engine plugins use instead of the loaded root.

use crate::document::{DocumentError, RefKind, SystemFile, Tool};

use std::any::Any;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedExecutable {
    pub name: String,
    pub release: String,
    pub exec: String,
    pub display_name: String,
    pub data_dir: Option<String>,
}

pub trait CatalogView {
    fn system_file(&self, id: &str) -> Option<&SystemFile>;

    fn catalog_entry(&self, kind: RefKind, name: &str, release: &str) -> Option<&dyn Any>;

    fn resolve_release(
        &self,
        kind: RefKind,
        name: &str,
        selector: &str,
        location: &str,
    ) -> Result<String, DocumentError>;

    fn catalog_document(&self, kind: RefKind, reference: &str) -> Result<&dyn Any, DocumentError>;

    fn executable(&self, reference: &str) -> Result<ResolvedExecutable, DocumentError>;
}

pub trait CatalogDocument: Any {
    const KIND: RefKind;
}

impl CatalogDocument for Tool {
    const KIND: RefKind = RefKind::Tool;
}

impl<'a> dyn CatalogView + 'a {
    pub fn entry<T: CatalogDocument>(&self, name: &str, release: &str) -> Option<&T> {
        self.catalog_entry(T::KIND, name, release)?
            .downcast_ref::<T>()
    }

    pub fn resolve<T: CatalogDocument>(&self, reference: &str) -> Result<&T, DocumentError> {
        self.catalog_document(T::KIND, reference)?
            .downcast_ref::<T>()
            .ok_or_else(|| DocumentError::UnknownRef {
                location: "<resolve>".to_string(),
                kind: T::KIND,
                reference: reference.to_string(),
            })
    }
}
