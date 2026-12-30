//! Command-line group seam that engine plugins implement.

use std::io::Write;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PluginCliError {
    pub(crate) code: &'static str,
    pub(crate) message: String,
    pub(crate) path: Option<String>,
}

impl PluginCliError {
    pub(crate) fn new(code: &'static str, message: impl Into<String>) -> Self {
        PluginCliError {
            code,
            message: message.into(),
            path: None,
        }
    }

    pub(crate) fn with_path(mut self, path: &std::path::Path) -> Self {
        self.path = Some(path.display().to_string());
        self
    }
}

pub(crate) type CliCommand =
    fn(&[String], &mut dyn Write, &mut dyn Write) -> Result<(), PluginCliError>;

pub(crate) struct CliGroup {
    pub(crate) name: &'static str,
    pub(crate) commands: &'static [(&'static str, CliCommand)],
}
