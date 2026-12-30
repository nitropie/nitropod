//! RetroArch document store and loading.

use super::{RetroarchCore, RetroarchDistribution, RetroarchTemplate};
use crate::document::{push_unique, DocumentError, DocumentKind, IdKind, PathGrammar, SeenIds};
use crate::json::Json;

use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RetroarchCatalog {
    pub distributions: BTreeMap<(String, String), RetroarchDistribution>,
    pub cores: BTreeMap<(String, String), RetroarchCore>,
    pub templates: BTreeMap<String, RetroarchTemplate>,
}

#[derive(Default)]
pub(crate) struct RetroarchParsed {
    distributions: Vec<(String, RetroarchDistribution)>,
    cores: Vec<(String, RetroarchCore)>,
    templates: Vec<(String, RetroarchTemplate)>,
}

impl RetroarchParsed {
    pub(crate) fn parse(
        &mut self,
        kind: DocumentKind,
        value: &Json,
        location: &str,
        grammar: &PathGrammar,
        seen: &mut SeenIds,
    ) -> Result<bool, DocumentError> {
        match kind {
            DocumentKind::RetroarchDistribution => {
                let document = RetroarchDistribution::parse_at(value, location)?;
                let id = format!("{}@{}", document.name, document.release);
                push_unique(
                    &mut self.distributions,
                    seen.entry("distribution").or_default(),
                    location.to_string(),
                    id,
                    document,
                    IdKind::Distribution,
                )?;
            }
            DocumentKind::RetroarchCore => {
                let document = RetroarchCore::parse_at(value, location)?;
                let id = format!("{}@{}", document.name, document.release);
                push_unique(
                    &mut self.cores,
                    seen.entry("core").or_default(),
                    location.to_string(),
                    id,
                    document,
                    IdKind::Core,
                )?;
            }
            DocumentKind::RetroarchTemplate => {
                let document = RetroarchTemplate::parse_at(value, location, grammar)?;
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

    pub(crate) fn finish(self) -> (RetroarchCatalog, BTreeMap<String, String>) {
        let template_locations = self
            .templates
            .iter()
            .map(|(location, document)| (document.id.clone(), location.clone()))
            .collect();
        let catalog = RetroarchCatalog {
            distributions: self
                .distributions
                .into_iter()
                .map(|(_, document)| ((document.name.clone(), document.release.clone()), document))
                .collect(),
            cores: self
                .cores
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
