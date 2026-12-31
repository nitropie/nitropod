//! Client for the display service of the device.
//!
//! The service is the `nitropiectl` tool of the catalog. `display status --json` lists the modes
//! the connected output offers and `display resolve --json` answers which output and mode a
//! launch should use. Every failure is reported as a note: a missing tool, a failing command or
//! an unreadable answer must never stop `options` or `run`.

use crate::document::{DisplayAccept, Tool, DISPLAY_PATH};
use crate::json::{self, Json};
use crate::plugin::{CatalogView, DisplayMode, DisplayOutput, EffectiveConfig, ResolvedDisplay};
use crate::plugins::TemplateRef;

use std::process::{Command, Stdio};

/// The catalog tool that provides the display service.
pub(crate) const DISPLAY_TOOL: &str = "nitropiectl@latest";

fn run_tool(catalog: &dyn CatalogView, args: &[&str]) -> Result<Json, String> {
    let tool = catalog
        .resolve::<Tool>(DISPLAY_TOOL)
        .map_err(|error| format!("the display tool is unavailable: {}", error))?;
    let output = Command::new(&tool.exec)
        .args(args)
        .arg("--json")
        .stdin(Stdio::null())
        .output()
        .map_err(|error| format!("cannot run {}: {}", tool.exec, error))?;
    if !output.status.success() {
        let detail = String::from_utf8_lossy(&output.stderr);
        let detail = detail.trim();
        return Err(if detail.is_empty() {
            format!("{} failed with {}", tool.exec, output.status)
        } else {
            detail.to_string()
        });
    }
    let text = String::from_utf8(output.stdout)
        .map_err(|_| "the display service answered with invalid UTF-8".to_string())?;
    json::parse(&text).map_err(|error| format!("the display service answer is not JSON: {}", error))
}

fn field<'a>(value: &'a Json, name: &str, context: &str) -> Result<&'a Json, String> {
    value
        .get(name)
        .ok_or_else(|| format!("the display {} has no \"{}\"", context, name))
}

fn text(value: &Json, name: &str, context: &str) -> Result<String, String> {
    field(value, name, context)?
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| format!("the display {} \"{}\" is not a string", context, name))
}

fn number(value: &Json, name: &str, context: &str) -> Result<u32, String> {
    field(value, name, context)?
        .as_i64()
        .and_then(|number| u32::try_from(number).ok())
        .ok_or_else(|| format!("the display {} \"{}\" is not a number", context, name))
}

/// The ids of the modes the connected output offers within the device cap.
pub(crate) fn offered_modes(catalog: &dyn CatalogView) -> Result<Vec<String>, String> {
    let status = run_tool(catalog, &["display", "status"])?;
    let device = field(&status, "device", "status")?;
    let modes = field(device, "validModes", "status")?
        .as_array()
        .ok_or_else(|| "the display status \"validModes\" is not a list".to_string())?;
    modes
        .iter()
        .map(|mode| text(mode, "id", "mode"))
        .collect::<Result<Vec<_>, _>>()
}

/// Resolves `preference` to the output and mode a launch should use.
pub(crate) fn resolve(
    catalog: &dyn CatalogView,
    preference: &str,
    accept: &DisplayAccept,
) -> Result<ResolvedDisplay, String> {
    let accept = accept.to_argument();
    let answer = run_tool(
        catalog,
        &[
            "display", "resolve", "--prefer", preference, "--accept", &accept,
        ],
    )?;
    let output = field(&answer, "output", "answer")?;
    let mode = field(&answer, "mode", "answer")?;
    Ok(ResolvedDisplay {
        output: DisplayOutput {
            name: text(output, "name", "output")?,
            card: text(output, "card", "output")?,
            index: number(output, "index", "output")?,
        },
        mode: DisplayMode {
            id: text(mode, "id", "mode")?,
            width: number(mode, "width", "mode")?,
            height: number(mode, "height", "mode")?,
            refresh_hz: number(mode, "refreshHz", "mode")?,
            refresh_milli_hz: number(mode, "refreshMilliHz", "mode")?,
            interlaced: field(mode, "interlaced", "mode")?
                .as_bool()
                .ok_or_else(|| "the display mode \"interlaced\" is not a boolean".to_string())?,
        },
        reason: text(&answer, "reason", "answer")?,
    })
}

/// Resolves the display preference of `template` for a launch and records the answer in
/// `config.display`, which the engine handlers read. A template without a `display` section is
/// returned unchanged. When the display service cannot answer, the launch goes ahead without
/// display settings and the returned note says why.
pub fn resolve_launch_display(
    catalog: &dyn CatalogView,
    template: TemplateRef<'_>,
    mut config: EffectiveConfig,
) -> (EffectiveConfig, Option<String>) {
    let Some(decl) = template.display() else {
        return (config, None);
    };
    let preference = config
        .text(DISPLAY_PATH)
        .unwrap_or(&decl.default)
        .to_string();
    let note = match resolve(catalog, &preference, &decl.accept) {
        Ok(resolved) => {
            config.display = Some(resolved);
            None
        }
        Err(note) => Some(note),
    };
    (config, note)
}
