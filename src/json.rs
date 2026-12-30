//! Minimal deterministic JSON parser and serializer.
//!
//! The crate keeps its own JSON value representation so outputs are
//! deterministic and the binary has no third-party runtime dependencies.

use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Json {
    Null,
    Bool(bool),
    Number(i64),
    String(String),
    Array(Vec<Json>),
    Object(BTreeMap<String, Json>),
}

impl Json {
    pub fn object() -> Self {
        Json::Object(BTreeMap::new())
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::String(value) => Some(value),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Json::Bool(value) => Some(*value),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Json::Number(value) => Some(*value),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&[Json]> {
        match self {
            Json::Array(values) => Some(values),
            _ => None,
        }
    }

    pub fn as_object(&self) -> Option<&BTreeMap<String, Json>> {
        match self {
            Json::Object(values) => Some(values),
            _ => None,
        }
    }

    pub fn as_object_mut(&mut self) -> Option<&mut BTreeMap<String, Json>> {
        match self {
            Json::Object(values) => Some(values),
            _ => None,
        }
    }

    pub fn get(&self, key: &str) -> Option<&Json> {
        self.as_object().and_then(|object| object.get(key))
    }

    pub fn insert(&mut self, key: impl Into<String>, value: Json) {
        if let Json::Object(object) = self {
            object.insert(key.into(), value);
        }
    }

    pub fn to_compact_string(&self) -> String {
        let mut output = String::new();
        write_compact(self, &mut output);
        output
    }

    pub fn to_pretty_string(&self) -> String {
        let mut output = String::new();
        write_pretty(self, 0, &mut output);
        output
    }
}

/// The object behind the value, or the message that names what was expected.
///
/// Callers map the message into their own error type.
pub(crate) fn require_object<'a>(
    value: &'a Json,
    what: &str,
) -> Result<&'a BTreeMap<String, Json>, String> {
    value
        .as_object()
        .ok_or_else(|| format!("{} must be an object", what))
}

pub(crate) fn require_array<'a>(value: &'a Json, what: &str) -> Result<&'a [Json], String> {
    value
        .as_array()
        .ok_or_else(|| format!("{} must be an array", what))
}

pub(crate) fn require_string<'a>(value: &'a Json, what: &str) -> Result<&'a str, String> {
    value
        .as_str()
        .ok_or_else(|| format!("{} must be a string", what))
}

/// Fails with the first key (in key order) that is not in `allowed`.
pub(crate) fn reject_unknown_fields(
    object: &BTreeMap<String, Json>,
    allowed: &[&str],
    what: &str,
) -> Result<(), String> {
    match object.keys().find(|key| !allowed.contains(&key.as_str())) {
        Some(key) => Err(format!("{} has unknown field \"{}\"", what, key)),
        None => Ok(()),
    }
}

fn write_string(value: &str, output: &mut String) {
    output.push('"');
    for character in value.chars() {
        match character {
            '"' => output.push_str("\\\""),
            '\\' => output.push_str("\\\\"),
            '\u{08}' => output.push_str("\\b"),
            '\u{0c}' => output.push_str("\\f"),
            '\n' => output.push_str("\\n"),
            '\r' => output.push_str("\\r"),
            '\t' => output.push_str("\\t"),
            character if character < '\u{20}' => {
                output.push_str(&format!("\\u{:04x}", character as u32));
            }
            character => output.push(character),
        }
    }
    output.push('"');
}

fn write_compact(value: &Json, output: &mut String) {
    match value {
        Json::Null => output.push_str("null"),
        Json::Bool(true) => output.push_str("true"),
        Json::Bool(false) => output.push_str("false"),
        Json::Number(number) => output.push_str(&number.to_string()),
        Json::String(text) => write_string(text, output),
        Json::Array(values) => {
            output.push('[');
            for (index, item) in values.iter().enumerate() {
                if index > 0 {
                    output.push(',');
                }
                write_compact(item, output);
            }
            output.push(']');
        }
        Json::Object(values) => {
            output.push('{');
            for (index, (key, item)) in values.iter().enumerate() {
                if index > 0 {
                    output.push(',');
                }
                write_string(key, output);
                output.push(':');
                write_compact(item, output);
            }
            output.push('}');
        }
    }
}

fn write_pretty(value: &Json, depth: usize, output: &mut String) {
    let indent = "  ".repeat(depth);
    let child_indent = "  ".repeat(depth + 1);
    match value {
        Json::Null => output.push_str("null"),
        Json::Bool(true) => output.push_str("true"),
        Json::Bool(false) => output.push_str("false"),
        Json::Number(number) => output.push_str(&number.to_string()),
        Json::String(text) => write_string(text, output),
        Json::Array(values) if values.is_empty() => output.push_str("[]"),
        Json::Array(values) => {
            output.push_str("[\n");
            for (index, item) in values.iter().enumerate() {
                output.push_str(&child_indent);
                write_pretty(item, depth + 1, output);
                if index + 1 < values.len() {
                    output.push(',');
                }
                output.push('\n');
            }
            output.push_str(&indent);
            output.push(']');
        }
        Json::Object(values) if values.is_empty() => output.push_str("{}"),
        Json::Object(values) => {
            output.push_str("{\n");
            for (index, (key, item)) in values.iter().enumerate() {
                output.push_str(&child_indent);
                write_string(key, output);
                output.push_str(": ");
                write_pretty(item, depth + 1, output);
                if index + 1 < values.len() {
                    output.push(',');
                }
                output.push('\n');
            }
            output.push_str(&indent);
            output.push('}');
        }
    }
}

pub fn parse(input: &str) -> Result<Json, String> {
    let mut parser = Parser {
        bytes: input.as_bytes(),
        position: 0,
    };
    parser.skip_whitespace();
    let value = parser.parse_value()?;
    parser.skip_whitespace();
    if parser.position != parser.bytes.len() {
        return Err(format!(
            "unexpected trailing data at byte {}",
            parser.position
        ));
    }
    Ok(value)
}

struct Parser<'a> {
    bytes: &'a [u8],
    position: usize,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.position).copied()
    }

    fn skip_whitespace(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\n' | b'\r' | b'\t')) {
            self.position += 1;
        }
    }

    fn expect(&mut self, expected: u8) -> Result<(), String> {
        if self.peek() == Some(expected) {
            self.position += 1;
            Ok(())
        } else {
            Err(format!(
                "expected '{}' at byte {}",
                expected as char, self.position
            ))
        }
    }

    fn parse_value(&mut self) -> Result<Json, String> {
        self.skip_whitespace();
        match self.peek() {
            Some(b'n') => self.parse_literal(b"null", Json::Null),
            Some(b't') => self.parse_literal(b"true", Json::Bool(true)),
            Some(b'f') => self.parse_literal(b"false", Json::Bool(false)),
            Some(b'"') => self.parse_string().map(Json::String),
            Some(b'[') => self.parse_array(),
            Some(b'{') => self.parse_object(),
            Some(b'-' | b'0'..=b'9') => self.parse_number(),
            Some(_) => Err(format!("invalid JSON value at byte {}", self.position)),
            None => Err("unexpected end of JSON input".to_string()),
        }
    }

    fn parse_literal(&mut self, literal: &[u8], value: Json) -> Result<Json, String> {
        if self.bytes[self.position..].starts_with(literal) {
            self.position += literal.len();
            Ok(value)
        } else {
            Err(format!("invalid literal at byte {}", self.position))
        }
    }

    fn parse_number(&mut self) -> Result<Json, String> {
        let start = self.position;
        if self.peek() == Some(b'-') {
            self.position += 1;
        }
        let digit_start = self.position;
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.position += 1;
        }
        if self.position == digit_start {
            return Err(format!("invalid number at byte {}", start));
        }
        if matches!(self.peek(), Some(b'.' | b'e' | b'E')) {
            return Err(format!(
                "non-integer numbers are not supported (byte {})",
                start
            ));
        }
        let text = std::str::from_utf8(&self.bytes[start..self.position])
            .map_err(|_| "number is not valid UTF-8".to_string())?;
        let number = text
            .parse::<i64>()
            .map_err(|_| format!("number out of range at byte {}", start))?;
        Ok(Json::Number(number))
    }

    fn parse_string(&mut self) -> Result<String, String> {
        self.expect(b'"')?;
        let mut output = String::new();
        loop {
            let byte = self
                .peek()
                .ok_or_else(|| "unterminated string".to_string())?;
            self.position += 1;
            match byte {
                b'"' => return Ok(output),
                b'\\' => {
                    let escape = self
                        .peek()
                        .ok_or_else(|| "unterminated escape".to_string())?;
                    self.position += 1;
                    match escape {
                        b'"' => output.push('"'),
                        b'\\' => output.push('\\'),
                        b'/' => output.push('/'),
                        b'b' => output.push('\u{08}'),
                        b'f' => output.push('\u{0c}'),
                        b'n' => output.push('\n'),
                        b'r' => output.push('\r'),
                        b't' => output.push('\t'),
                        b'u' => {
                            let code = self.parse_hex4()?;
                            if (0xd800..=0xdbff).contains(&code) {
                                if self.peek() == Some(b'\\') {
                                    self.position += 1;
                                    self.expect(b'u')?;
                                    let low = self.parse_hex4()?;
                                    if !(0xdc00..=0xdfff).contains(&low) {
                                        return Err("invalid low surrogate".to_string());
                                    }
                                    let combined =
                                        0x10000 + ((code - 0xd800) << 10) + (low - 0xdc00);
                                    output.push(
                                        char::from_u32(combined)
                                            .ok_or_else(|| "invalid unicode escape".to_string())?,
                                    );
                                } else {
                                    return Err("missing low surrogate".to_string());
                                }
                            } else if (0xdc00..=0xdfff).contains(&code) {
                                return Err("unexpected low surrogate".to_string());
                            } else {
                                output.push(
                                    char::from_u32(code)
                                        .ok_or_else(|| "invalid unicode escape".to_string())?,
                                );
                            }
                        }
                        _ => return Err("invalid escape sequence".to_string()),
                    }
                }
                byte if byte < 0x20 => {
                    return Err("control character in string".to_string());
                }
                byte => {
                    if byte < 0x80 {
                        output.push(byte as char);
                    } else {
                        self.position -= 1;
                        let remaining = &self.bytes[self.position..];
                        let text = std::str::from_utf8(remaining)
                            .map_err(|_| "invalid UTF-8 in string".to_string())?;
                        let character = text
                            .chars()
                            .next()
                            .ok_or_else(|| "invalid UTF-8 in string".to_string())?;
                        output.push(character);
                        self.position += character.len_utf8();
                    }
                }
            }
        }
    }

    fn parse_hex4(&mut self) -> Result<u32, String> {
        if self.position + 4 > self.bytes.len() {
            return Err("short unicode escape".to_string());
        }
        let text = std::str::from_utf8(&self.bytes[self.position..self.position + 4])
            .map_err(|_| "invalid unicode escape".to_string())?;
        self.position += 4;
        u32::from_str_radix(text, 16).map_err(|_| "invalid unicode escape".to_string())
    }

    fn parse_array(&mut self) -> Result<Json, String> {
        self.expect(b'[')?;
        let mut values = Vec::new();
        self.skip_whitespace();
        if self.peek() == Some(b']') {
            self.position += 1;
            return Ok(Json::Array(values));
        }
        loop {
            values.push(self.parse_value()?);
            self.skip_whitespace();
            match self.peek() {
                Some(b',') => {
                    self.position += 1;
                }
                Some(b']') => {
                    self.position += 1;
                    return Ok(Json::Array(values));
                }
                _ => return Err(format!("expected ',' or ']' at byte {}", self.position)),
            }
        }
    }

    fn parse_object(&mut self) -> Result<Json, String> {
        self.expect(b'{')?;
        let mut object = BTreeMap::new();
        self.skip_whitespace();
        if self.peek() == Some(b'}') {
            self.position += 1;
            return Ok(Json::Object(object));
        }
        loop {
            self.skip_whitespace();
            let key = self.parse_string()?;
            self.skip_whitespace();
            self.expect(b':')?;
            let value = self.parse_value()?;
            if object.insert(key.clone(), value).is_some() {
                return Err(format!("duplicate object key \"{}\"", key));
            }
            self.skip_whitespace();
            match self.peek() {
                Some(b',') => {
                    self.position += 1;
                }
                Some(b'}') => {
                    self.position += 1;
                    return Ok(Json::Object(object));
                }
                _ => return Err(format!("expected ',' or '}}' at byte {}", self.position)),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn object_of(keys: &[&str]) -> BTreeMap<String, Json> {
        keys.iter()
            .map(|key| (key.to_string(), Json::Null))
            .collect()
    }

    #[test]
    fn accessors_return_the_value_or_name_the_expected_type() {
        let object = Json::object();
        let array = Json::Array(vec![Json::Null]);
        let string = Json::String("text".to_string());

        assert!(require_object(&object, "thing").is_ok());
        assert_eq!(require_array(&array, "thing").map(<[Json]>::len), Ok(1));
        assert_eq!(require_string(&string, "thing"), Ok("text"));

        assert_eq!(
            require_object(&string, "option definition"),
            Err("option definition must be an object".to_string())
        );
        assert_eq!(
            require_array(&object, "field \"values\""),
            Err("field \"values\" must be an array".to_string())
        );
        assert_eq!(
            require_string(&array, "key"),
            Err("key must be a string".to_string())
        );
    }

    #[test]
    fn unknown_fields_are_rejected_in_key_order() {
        let allowed = ["a", "b"];

        assert_eq!(
            reject_unknown_fields(&object_of(&["a", "b"]), &allowed, "spec"),
            Ok(())
        );
        assert_eq!(
            reject_unknown_fields(&object_of(&[]), &allowed, "spec"),
            Ok(())
        );
        assert_eq!(
            reject_unknown_fields(&object_of(&["a", "z", "c"]), &allowed, "spec"),
            Err("spec has unknown field \"c\"".to_string())
        );
    }
}
