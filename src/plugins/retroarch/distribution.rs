//! RetroArch distribution documents.

use crate::document::*;
use crate::json::Json;
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DistributionMetadata {
    pub distribution_name: String,
    pub semver: Option<String>,
    pub released_at: Option<String>,
    pub git_repo: Option<String>,
    pub git_commit_sha1: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigPlacement {
    pub post_include_keys: Vec<String>,
}

fn parse_config_placement(
    value: &Json,
    schema_id: &str,
    location: &str,
) -> Result<ConfigPlacement, DocumentError> {
    let object = object_value(value, "configPlacement", schema_id, location)?;
    let keys_value = object.get("postIncludeKeys").ok_or_else(|| {
        invalid(
            location,
            schema_id,
            "missing field \"configPlacement.postIncludeKeys\"",
        )
    })?;
    let mut keys = Vec::new();
    let mut seen = BTreeSet::new();
    for item in array_value(
        keys_value,
        "configPlacement.postIncludeKeys",
        schema_id,
        location,
    )? {
        let key = string_value(item, "postIncludeKeys entry", schema_id, location)?;
        validate_config_key_text(key).map_err(|message| invalid(location, schema_id, message))?;
        if !seen.insert(key.to_string()) {
            return Err(DocumentError::DuplicateId {
                location: location.to_string(),
                kind: IdKind::Config,
                id: key.to_string(),
            });
        }
        keys.push(key.to_string());
    }
    Ok(ConfigPlacement {
        post_include_keys: keys,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RetroarchDistribution {
    pub name: String,
    pub release: String,
    pub metadata: DistributionMetadata,
    pub exec: String,
    pub base_config: String,
    pub config: Vec<OptionDef>,
    pub config_placement: Option<ConfigPlacement>,
}

impl RetroarchDistribution {
    pub fn from_json(value: &Json) -> Result<Self, DocumentError> {
        Self::parse_at(value, "<json>")
    }

    pub(crate) fn parse_at(value: &Json, location: &str) -> Result<Self, DocumentError> {
        let kind = DocumentKind::RetroarchDistribution;
        let schema_id = kind.schema_id();
        check_document_header(value, kind, location)?;
        let object = object_value(value, "document", schema_id, location)?;
        let name = string_field(object, "name", schema_id, location)?.to_string();
        let release = string_field(object, "release", schema_id, location)?.to_string();
        let metadata_value = object
            .get("metadata")
            .ok_or_else(|| invalid(location, schema_id, "missing field \"metadata\""))?;
        let metadata_object = object_value(metadata_value, "metadata", schema_id, location)?;
        let metadata = DistributionMetadata {
            distribution_name: string_field(
                metadata_object,
                "distributionName",
                schema_id,
                location,
            )?
            .to_string(),
            semver: optional_string_field(metadata_object, "semver", schema_id, location)?,
            released_at: optional_string_field(metadata_object, "releasedAt", schema_id, location)?,
            git_repo: optional_string_field(metadata_object, "gitRepo", schema_id, location)?,
            git_commit_sha1: optional_string_field(
                metadata_object,
                "gitCommitSha1",
                schema_id,
                location,
            )?,
        };
        let exec = string_field(object, "exec", schema_id, location)?.to_string();
        let base_config = string_field(object, "baseConfig", schema_id, location)?.to_string();
        let config_value = object
            .get("config")
            .ok_or_else(|| invalid(location, schema_id, "missing field \"config\""))?;
        let config =
            parse_option_defs(config_value, "config", schema_id, location, IdKind::Config)?;
        let config_placement = match object.get("configPlacement") {
            None => None,
            Some(value) => Some(parse_config_placement(value, schema_id, location)?),
        };
        Ok(RetroarchDistribution {
            name,
            release,
            metadata,
            exec,
            base_config,
            config,
            config_placement,
        })
    }
}
