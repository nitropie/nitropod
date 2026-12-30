//! Generic document store and loading.

use super::{GenericExecutable, GenericTemplate};
use crate::document::{push_unique, DocumentError, DocumentKind, IdKind, PathGrammar, SeenIds};
use crate::json::Json;

use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GenericCatalog {
    pub executables: BTreeMap<(String, String), GenericExecutable>,
    pub templates: BTreeMap<String, GenericTemplate>,
}

#[derive(Default)]
pub(crate) struct GenericParsed {
    executables: Vec<(String, GenericExecutable)>,
    templates: Vec<(String, GenericTemplate)>,
}

impl GenericParsed {
    pub(crate) fn parse(
        &mut self,
        kind: DocumentKind,
        value: &Json,
        location: &str,
        grammar: &PathGrammar,
        seen: &mut SeenIds,
    ) -> Result<bool, DocumentError> {
        match kind {
            DocumentKind::GenericExecutable => {
                let document = GenericExecutable::parse_at(value, location)?;
                let id = format!("{}@{}", document.name, document.release);
                push_unique(
                    &mut self.executables,
                    seen.entry("executable").or_default(),
                    location.to_string(),
                    id,
                    document,
                    IdKind::Executable,
                )?;
            }
            DocumentKind::GenericTemplate => {
                let document = GenericTemplate::parse_at(value, location, grammar)?;
                let id = document.id.clone();
                push_unique(
                    &mut self.templates,
                    seen.entry("template").or_default(),
                    location.to_string(),
                    id,
                    document,
                    IdKind::Template,
                )?;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    pub(crate) fn finish(self) -> (GenericCatalog, BTreeMap<String, String>) {
        let template_locations = self
            .templates
            .iter()
            .map(|(location, document)| (document.id.clone(), location.clone()))
            .collect();
        let catalog = GenericCatalog {
            executables: self
                .executables
                .into_iter()
                .map(|(_, document)| ((document.name.clone(), document.release.clone()), document))
                .collect(),
            templates: self
                .templates
                .into_iter()
                .map(|(_, document)| (document.id.clone(), document))
                .collect(),
        };
        (catalog, template_locations)
    }
}
