//! Display mode preferences and the template `display` section.
//!
//! A preference is `default`, an exact canonical mode id (`WxH@R` with two decimals and an
//! optional `i` suffix) or `max:WxH`. The grammar is syntactic only: an exact mode that the
//! current display does not offer is still a valid preference, because presets are portable
//! across displays and resolve at launch. Output names never appear in a preference.

use super::{array_value, invalid, object_value, string_field, string_value, DocumentError};
use crate::json::Json;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// The selection path that holds the display preference of a template with a `display` section.
pub const DISPLAY_PATH: &str = "display";

const MAX_DIMENSION: u32 = u16::MAX as u32;

/// A width and a height in pixels, each within 1..=65535.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct DisplaySize {
    pub width: u32,
    pub height: u32,
}

fn canonical_number(text: &str) -> Option<u32> {
    let digits = !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    if !digits || (text.len() > 1 && text.starts_with('0')) {
        return None;
    }
    text.parse().ok()
}

impl DisplaySize {
    pub fn parse(text: &str) -> Result<Self, String> {
        let bad = || format!("\"{}\" is not a canonical WxH size", text);
        let (width, height) = text.split_once('x').ok_or_else(bad)?;
        let width = canonical_number(width).ok_or_else(bad)?;
        let height = canonical_number(height).ok_or_else(bad)?;
        for (label, value) in [("width", width), ("height", height)] {
            if value == 0 || value > MAX_DIMENSION {
                return Err(format!(
                    "display {} must be 1..={}, got {}",
                    label, MAX_DIMENSION, value
                ));
            }
        }
        Ok(DisplaySize { width, height })
    }
}

impl fmt::Display for DisplaySize {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}x{}", self.width, self.height)
    }
}

/// A syntactically valid display mode preference.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DisplayPreference {
    Default,
    Exact(String),
    Max(DisplaySize),
}

fn validate_mode_id(text: &str) -> Result<(), String> {
    let bad = || {
        format!(
            "\"{}\" is not a canonical mode id (WxH@R with two decimals, an i suffix for interlaced)",
            text
        )
    };
    let (size, rate) = text.split_once('@').ok_or_else(bad)?;
    let rate = rate.strip_suffix('i').unwrap_or(rate);
    let (whole, fraction) = rate.split_once('.').ok_or_else(bad)?;
    let fraction_ok = fraction.len() == 2 && fraction.bytes().all(|byte| byte.is_ascii_digit());
    let hundredths = canonical_number(whole)
        .and_then(|whole| whole.checked_mul(100))
        .zip(fraction_ok.then(|| fraction.parse::<u32>().ok()).flatten())
        .and_then(|(whole, fraction)| whole.checked_add(fraction))
        .ok_or_else(bad)?;
    if hundredths == 0 {
        return Err(bad());
    }
    DisplaySize::parse(size).map_err(|_| bad())?;
    Ok(())
}

impl DisplayPreference {
    pub fn parse(text: &str) -> Result<Self, String> {
        if text == "default" {
            return Ok(DisplayPreference::Default);
        }
        if let Some(limit) = text.strip_prefix("max:") {
            return DisplaySize::parse(limit)
                .map(DisplayPreference::Max)
                .map_err(|error| format!("\"{}\" is not a display preference: {}", text, error));
        }
        validate_mode_id(text)
            .map(|()| DisplayPreference::Exact(text.to_string()))
            .map_err(|error| {
                format!(
                    "\"{}\" is not a display preference (default, WxH@R[i] or max:WxH): {}",
                    text, error
                )
            })
    }
}

/// The sizes a launch can use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DisplayAccept {
    Any,
    Sizes(Vec<DisplaySize>),
}

impl DisplayAccept {
    /// The `--accept` argument of `nitropiectl display resolve`.
    pub fn to_argument(&self) -> String {
        match self {
            DisplayAccept::Any => "any".to_string(),
            DisplayAccept::Sizes(sizes) => sizes
                .iter()
                .map(DisplaySize::to_string)
                .collect::<Vec<_>>()
                .join(","),
        }
    }
}

/// A template-declared choice such as `max:1280x720` labelled "Up to 720p".
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DisplayPreset {
    pub value: String,
    pub label: String,
}

/// The `display` section of a template: the template opts in to a display mode selection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DisplayDecl {
    pub accept: DisplayAccept,
    pub default: String,
    pub presets: Vec<DisplayPreset>,
}

fn parse_accept(
    value: &Json,
    schema_id: &str,
    location: &str,
) -> Result<DisplayAccept, DocumentError> {
    if let Json::String(text) = value {
        return if text == "any" {
            Ok(DisplayAccept::Any)
        } else {
            Err(invalid(
                location,
                schema_id,
                "display.accept must be \"any\" or a list of WxH sizes",
            ))
        };
    }
    let items = array_value(value, "display.accept", schema_id, location)?;
    if items.is_empty() {
        return Err(invalid(
            location,
            schema_id,
            "display.accept must not be an empty list",
        ));
    }
    let mut seen = BTreeSet::new();
    let mut sizes = Vec::new();
    for item in items {
        let text = string_value(item, "display.accept size", schema_id, location)?;
        let size = DisplaySize::parse(text)
            .map_err(|error| invalid(location, schema_id, format!("display.accept: {}", error)))?;
        if !seen.insert(size) {
            return Err(invalid(
                location,
                schema_id,
                format!("display.accept has duplicate size \"{}\"", size),
            ));
        }
        sizes.push(size);
    }
    Ok(DisplayAccept::Sizes(sizes))
}

fn parse_presets(
    value: &Json,
    schema_id: &str,
    location: &str,
) -> Result<Vec<DisplayPreset>, DocumentError> {
    let mut seen = BTreeSet::new();
    let mut presets = Vec::new();
    for item in array_value(value, "display.presets", schema_id, location)? {
        let object = object_value(item, "display preset", schema_id, location)?;
        let value = string_field(object, "value", schema_id, location)?.to_string();
        let label = string_field(object, "label", schema_id, location)?.to_string();
        let preference = DisplayPreference::parse(&value)
            .map_err(|error| invalid(location, schema_id, format!("display.presets: {}", error)))?;
        if preference == DisplayPreference::Default || label.is_empty() {
            return Err(invalid(
                location,
                schema_id,
                format!(
                    "display preset \"{}\" must be a non-default preference with a label",
                    value
                ),
            ));
        }
        if !seen.insert(value.clone()) {
            return Err(invalid(
                location,
                schema_id,
                format!("display.presets has duplicate value \"{}\"", value),
            ));
        }
        presets.push(DisplayPreset { value, label });
    }
    Ok(presets)
}

/// Parses the optional `display` section of a template object.
pub(crate) fn parse_display_section(
    object: &BTreeMap<String, Json>,
    schema_id: &str,
    location: &str,
) -> Result<Option<DisplayDecl>, DocumentError> {
    let Some(value) = object.get("display") else {
        return Ok(None);
    };
    let section = object_value(value, "display", schema_id, location)?;
    let accept_value = section
        .get("accept")
        .ok_or_else(|| invalid(location, schema_id, "display has no accept"))?;
    let accept = parse_accept(accept_value, schema_id, location)?;
    let default = string_field(section, "default", schema_id, location)?.to_string();
    DisplayPreference::parse(&default)
        .map_err(|error| invalid(location, schema_id, format!("display.default: {}", error)))?;
    let presets = match section.get("presets") {
        Some(presets) => parse_presets(presets, schema_id, location)?,
        None => Vec::new(),
    };
    Ok(Some(DisplayDecl {
        accept,
        default,
        presets,
    }))
}

#[cfg(test)]
mod tests;
