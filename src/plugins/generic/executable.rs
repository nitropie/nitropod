//! Generic executable catalog documents.

use crate::document::{
    check_document_header, invalid, object_value, optional_string_field, string_field,
    DocumentError, DocumentKind,
};
use crate::json::Json;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExecutableMetadata {
    pub display_name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GenericExecutable {
    pub name: String,
    pub release: String,
    pub metadata: ExecutableMetadata,
    pub exec: String,
    pub data_dir: Option<String>,
}

impl GenericExecutable {
    pub fn from_json(value: &Json) -> Result<Self, DocumentError> {
        Self::parse_at(value, "<json>")
    }

    pub(crate) fn parse_at(value: &Json, location: &str) -> Result<Self, DocumentError> {
        let kind = DocumentKind::GenericExecutable;
        let schema_id = kind.schema_id();
        check_document_header(value, kind, location)?;
        let object = object_value(value, "document", schema_id, location)?;
        let metadata_value = object
            .get("metadata")
            .ok_or_else(|| invalid(location, schema_id, "missing field \"metadata\""))?;
        let metadata_object = object_value(metadata_value, "metadata", schema_id, location)?;
        let data_dir = optional_string_field(object, "dataDir", schema_id, location)?;
        if let Some(ref dir) = data_dir {
            if !dir.starts_with('/') || dir == "/" || dir.contains('\0') || dir.contains('\\') {
                return Err(invalid(
                    location,
                    schema_id,
                    "field \"dataDir\" must be an absolute directory other than \"/\"",
                ));
            }
        }
        Ok(GenericExecutable {
            name: string_field(object, "name", schema_id, location)?.to_string(),
            release: string_field(object, "release", schema_id, location)?.to_string(),
            metadata: ExecutableMetadata {
                display_name: string_field(metadata_object, "displayName", schema_id, location)?
                    .to_string(),
            },
            exec: string_field(object, "exec", schema_id, location)?.to_string(),
            data_dir,
        })
    }
}
