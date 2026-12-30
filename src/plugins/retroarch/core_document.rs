//! RetroArch core documents.

use super::RETROARCH_CORE_SCHEMA_ID;
use crate::core_schema;
use crate::document::*;
use crate::json::Json;

use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoreMetadata {
    pub display_name: String,
    pub corename: Option<String>,
    pub license: Option<String>,
    pub authors: Option<Vec<String>>,
    pub description: Option<String>,
    pub git_repo: Option<String>,
    pub git_commit_sha1: Option<String>,
}

impl CoreMetadata {
    pub(crate) fn to_json(&self) -> Json {
        let mut object = Json::object();
        object.insert("displayName", Json::String(self.display_name.clone()));
        if let Some(corename) = &self.corename {
            object.insert("corename", Json::String(corename.clone()));
        }
        if let Some(license) = &self.license {
            object.insert("license", Json::String(license.clone()));
        }
        if let Some(authors) = &self.authors {
            object.insert(
                "authors",
                Json::Array(authors.iter().cloned().map(Json::String).collect()),
            );
        }
        if let Some(description) = &self.description {
            object.insert("description", Json::String(description.clone()));
        }
        if let Some(git_repo) = &self.git_repo {
            object.insert("gitRepo", Json::String(git_repo.clone()));
        }
        if let Some(git_commit_sha1) = &self.git_commit_sha1 {
            object.insert("gitCommitSha1", Json::String(git_commit_sha1.clone()));
        }
        object
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoreFlavor {
    pub library: String,
    pub libretro_directory: Option<String>,
}

impl CoreFlavor {
    pub(crate) fn to_json(&self) -> Json {
        let mut object = Json::object();
        object.insert("library", Json::String(self.library.clone()));
        if let Some(libretro_directory) = &self.libretro_directory {
            object.insert(
                "libretroDirectory",
                Json::String(libretro_directory.clone()),
            );
        }
        object
    }
}

fn parse_core_flavors(
    value: &Json,
    schema_id: &str,
    location: &str,
) -> Result<BTreeMap<String, CoreFlavor>, DocumentError> {
    let object = object_value(value, "flavors", schema_id, location)?;
    let mut flavors = BTreeMap::new();
    for (flavor_id, flavor_value) in object {
        if flavor_id.is_empty() {
            return Err(invalid(
                location,
                schema_id,
                "flavors key must not be empty",
            ));
        }
        let flavor_object = object_value(
            flavor_value,
            &format!("flavors.{}", flavor_id),
            schema_id,
            location,
        )?;
        let library = string_field(flavor_object, "library", schema_id, location)?.to_string();
        let libretro_directory =
            optional_string_field(flavor_object, "libretroDirectory", schema_id, location)?;
        flavors.insert(
            flavor_id.clone(),
            CoreFlavor {
                library,
                libretro_directory,
            },
        );
    }
    Ok(flavors)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RetroarchCore {
    pub name: String,
    pub release: String,
    pub metadata: CoreMetadata,
    pub library: String,
    pub engine: Option<String>,
    pub flavors: Option<BTreeMap<String, CoreFlavor>>,
    pub supported_extensions: Vec<String>,
    pub options: Vec<OptionDef>,
}

impl RetroarchCore {
    pub fn from_json(value: &Json) -> Result<Self, DocumentError> {
        Self::parse_at(value, "<json>")
    }

    pub(crate) fn parse_at(value: &Json, location: &str) -> Result<Self, DocumentError> {
        let kind = DocumentKind::RetroarchCore;
        let schema_id = kind.schema_id();
        check_document_header(value, kind, location)?;
        let object = object_value(value, "document", schema_id, location)?;
        let name = string_field(object, "name", schema_id, location)?.to_string();
        let release = string_field(object, "release", schema_id, location)?.to_string();
        let metadata_value = object
            .get("metadata")
            .ok_or_else(|| invalid(location, schema_id, "missing field \"metadata\""))?;
        let metadata_object = object_value(metadata_value, "metadata", schema_id, location)?;
        let authors = match metadata_object.get("authors") {
            None => None,
            Some(value) => Some(string_array(
                value,
                "metadata.authors",
                schema_id,
                location,
            )?),
        };
        let metadata = CoreMetadata {
            display_name: string_field(metadata_object, "displayName", schema_id, location)?
                .to_string(),
            corename: optional_string_field(metadata_object, "corename", schema_id, location)?,
            license: optional_string_field(metadata_object, "license", schema_id, location)?,
            authors,
            description: optional_string_field(
                metadata_object,
                "description",
                schema_id,
                location,
            )?,
            git_repo: optional_string_field(metadata_object, "gitRepo", schema_id, location)?,
            git_commit_sha1: optional_string_field(
                metadata_object,
                "gitCommitSha1",
                schema_id,
                location,
            )?,
        };
        let library = string_field(object, "library", schema_id, location)?.to_string();
        let engine = optional_string_field(object, "engine", schema_id, location)?;
        let flavors = match object.get("flavors") {
            None => None,
            Some(value) => Some(parse_core_flavors(value, schema_id, location)?),
        };
        let supported_extensions = match object.get("supportedExtensions") {
            None => Vec::new(),
            Some(value) => string_array(value, "supportedExtensions", schema_id, location)?,
        };
        let options_value = object
            .get("options")
            .ok_or_else(|| invalid(location, schema_id, "missing field \"options\""))?;
        let options = parse_option_defs(
            options_value,
            "options",
            schema_id,
            location,
            IdKind::Option,
        )?;
        Ok(RetroarchCore {
            name,
            release,
            metadata,
            library,
            engine,
            flavors,
            supported_extensions,
            options,
        })
    }

    pub fn to_json(&self) -> Json {
        let mut object = Json::object();
        object.insert("schema", Json::String(RETROARCH_CORE_SCHEMA_ID.to_string()));
        object.insert("version", Json::Number(SUPPORTED_DOCUMENT_VERSION));
        object.insert("name", Json::String(self.name.clone()));
        object.insert("release", Json::String(self.release.clone()));
        object.insert("metadata", self.metadata.to_json());
        object.insert("library", Json::String(self.library.clone()));
        if let Some(engine) = &self.engine {
            object.insert("engine", Json::String(engine.clone()));
        }
        if let Some(flavors) = &self.flavors {
            let mut flavors_object = Json::object();
            for (flavor_id, flavor) in flavors {
                flavors_object.insert(flavor_id.clone(), flavor.to_json());
            }
            object.insert("flavors", flavors_object);
        }
        object.insert(
            "supportedExtensions",
            Json::Array(
                self.supported_extensions
                    .iter()
                    .cloned()
                    .map(Json::String)
                    .collect(),
            ),
        );
        object.insert(
            "options",
            Json::Array(self.options.iter().map(OptionDef::to_json).collect()),
        );
        object
    }
}

pub(crate) fn parse_core_option_apply(
    key: &str,
    value: &Json,
    value_type: &ValueType,
) -> Result<Option<BTreeMap<String, Vec<Action>>>, DocumentError> {
    let schema_id = RETROARCH_CORE_SCHEMA_ID;
    let location = "<json>";
    core_schema::validate_subschema(
        schema_id,
        DocumentKind::RetroarchCore.schema_text(),
        &["properties", "options", "items", "properties", "apply"],
        value,
    )
    .map_err(|error| invalid(location, schema_id, error))?;
    parse_option_apply(value, key, value_type, schema_id, location).map(Some)
}
