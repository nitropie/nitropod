//! The options a template exposes for one core, in resolver order.

use super::{CoreExposure, RetroarchCore};

use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExposureKind {
    Explicit,
    Implicit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExposedOption<'a> {
    pub key: &'a str,
    pub kind: ExposureKind,
    pub effective_default: &'a str,
    pub has_template_default: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedCoreExposure<'a> {
    entries: Vec<ExposedOption<'a>>,
}

impl<'a> ResolvedCoreExposure<'a> {
    pub fn new(exposure: &'a CoreExposure, core: &'a RetroarchCore) -> Self {
        let describe = |key: &'a str, default: &'a str, kind: ExposureKind| {
            let template_default = exposure.defaults.get(key);
            ExposedOption {
                key,
                kind,
                effective_default: template_default.map_or(default, String::as_str),
                has_template_default: template_default.is_some(),
            }
        };
        let mut entries = Vec::new();
        let mut explicit = BTreeSet::new();
        for key in &exposure.exposed {
            if let Some(option) = core.options.iter().find(|option| &option.key == key) {
                explicit.insert(key.as_str());
                entries.push(describe(
                    &option.key,
                    &option.default,
                    ExposureKind::Explicit,
                ));
            }
        }
        if exposure.expose_all {
            for option in &core.options {
                if option.apply.is_none()
                    && !exposure.fixed.contains_key(&option.key)
                    && !explicit.contains(option.key.as_str())
                {
                    entries.push(describe(
                        &option.key,
                        &option.default,
                        ExposureKind::Implicit,
                    ));
                }
            }
        }
        ResolvedCoreExposure { entries }
    }

    pub fn entries(&self) -> &[ExposedOption<'a>] {
        &self.entries
    }

    pub fn contains(&self, key: &str) -> bool {
        self.entries.iter().any(|entry| entry.key == key)
    }
}
