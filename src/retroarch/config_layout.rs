use crate::document::validate_config_key_text;
use crate::handler::HandlerError;

fn validate_config_key(key: &str) -> Result<(), HandlerError> {
    validate_config_key_text(key).map_err(HandlerError::config)
}

fn validate_config_value(value: &str) -> Result<(), HandlerError> {
    if value.contains(['\0', '\n', '\r']) {
        return Err(HandlerError::config(
            "config value contains an invalid control character",
        ));
    }
    Ok(())
}

fn split_lines(content: &str) -> Vec<String> {
    if content.is_empty() {
        Vec::new()
    } else if let Some(stripped) = content.strip_suffix('\n') {
        stripped.split('\n').map(str::to_string).collect()
    } else {
        content.split('\n').map(str::to_string).collect()
    }
}

fn join_lines(lines: Vec<String>) -> String {
    let mut updated = lines.join("\n");
    updated.push('\n');
    updated
}

fn active_key_line(line: &str, key: &str) -> bool {
    let trimmed = line.trim();
    if trimmed.starts_with('#') || trimmed.starts_with(';') {
        return false;
    }
    line.split_once('=')
        .is_some_and(|(left, _)| left.trim() == key)
}

fn write_legacy(lines: &mut Vec<String>, key: &str, replacement: String) {
    let mut replaced = false;
    for line in lines.iter_mut() {
        let trimmed = line.trim();
        if trimmed.starts_with('#') || trimmed.starts_with(';') {
            continue;
        }
        if let Some((left, _)) = line.split_once('=') {
            if left.trim() == key {
                *line = replacement.clone();
                replaced = true;
                break;
            }
        }
    }
    if !replaced {
        lines.push(replacement);
    }
}

fn literal_end(text: &str) -> (Option<usize>, bool) {
    let bytes = text.as_bytes();
    let mut first: Option<usize> = None;
    let mut start = 0usize;
    while let Some(relative) = text[start..].find('"') {
        let quote = start + relative;
        let mut backslashes = 0usize;
        let mut index = quote;
        while index > 0 && bytes[index - 1] == b'\\' {
            backslashes += 1;
            index -= 1;
        }
        if backslashes.is_multiple_of(2) {
            return (Some(quote), first.is_some() || backslashes > 0);
        }
        if first.is_none() {
            first = Some(quote);
        }
        start = quote + 1;
    }
    (first, false)
}

fn unescape_literal(text: &str, length: usize) -> String {
    let bytes = &text.as_bytes()[..length];
    let mut output = Vec::with_capacity(length);
    let mut index = 0usize;
    while index < length {
        let mut backslashes = 0usize;
        while index + backslashes < length && bytes[index + backslashes] == b'\\' {
            backslashes += 1;
        }
        if backslashes == 0 {
            output.push(bytes[index]);
            index += 1;
            continue;
        }
        let before_quote_or_end =
            index + backslashes == length || bytes[index + backslashes] == b'"';
        let keep = if before_quote_or_end {
            backslashes / 2
        } else {
            backslashes
        };
        index += backslashes;
        output.extend(std::iter::repeat_n(b'\\', keep));
    }
    String::from_utf8(output).unwrap_or_default()
}

fn literal_escaped(text: &str) -> String {
    let (end, escaped) = literal_end(text);
    let length = end.unwrap_or(text.len());
    if escaped {
        unescape_literal(text, length)
    } else {
        text[..length].to_string()
    }
}

fn extract_value(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut index = 0usize;
    while index < bytes.len() && matches!(bytes[index], b' ' | b'\t' | b'\r' | b'\n') {
        index += 1;
    }
    if index >= bytes.len() {
        return String::new();
    }
    if bytes[index] == b'"' {
        let rest = &text[index + 1..];
        if rest.as_bytes().first() == Some(&b'"') {
            return String::new();
        }
        let first_quote = rest.find('"');
        if let Some(end) = first_quote {
            if end > 0 && rest.as_bytes()[end - 1] == b'\\' {
                return literal_escaped(rest);
            }
            return rest[..end].to_string();
        }
        return rest.to_string();
    }
    let start = index;
    while index < bytes.len() && (0x21..=0x7E).contains(&bytes[index]) {
        index += 1;
    }
    text[start..index].to_string()
}

fn include_directive_path(line: &str) -> Option<String> {
    let comment = line.strip_prefix('#')?;
    let rest = comment.strip_prefix("include ")?;
    let path = extract_value(rest);
    if path.is_empty() {
        None
    } else {
        Some(path)
    }
}

fn active_include_line(line: &str) -> bool {
    include_directive_path(line).is_some()
}

fn active_include_indices(lines: &[String]) -> Vec<usize> {
    lines
        .iter()
        .enumerate()
        .filter_map(|(index, line)| active_include_line(line).then_some(index))
        .collect()
}

fn write_before_first_include(
    lines: &mut Vec<String>,
    key: &str,
    replacement: String,
    first_include: usize,
) {
    let first_pre = (0..first_include).find(|index| active_key_line(&lines[*index], key));
    let mut updated = Vec::with_capacity(lines.len() + 1);
    for (index, line) in lines.drain(..).enumerate() {
        if first_pre == Some(index) {
            updated.push(replacement.clone());
            continue;
        }
        if first_pre.is_none() && index == first_include {
            updated.push(replacement.clone());
        }
        if active_key_line(&line, key) {
            continue;
        }
        updated.push(line);
    }
    *lines = updated;
}

fn write_after_last_include(
    lines: &mut Vec<String>,
    key: &str,
    replacement: String,
    last_include: usize,
) {
    let first_post =
        ((last_include + 1)..lines.len()).find(|index| active_key_line(&lines[*index], key));
    let mut updated = Vec::with_capacity(lines.len() + 1);
    for (index, line) in lines.drain(..).enumerate() {
        if first_post == Some(index) {
            updated.push(replacement.clone());
            continue;
        }
        if active_key_line(&line, key) {
            continue;
        }
        updated.push(line);
    }
    if first_post.is_none() {
        updated.push(replacement);
    }
    *lines = updated;
}

pub(crate) fn set_config_key(
    content: &mut String,
    key: &str,
    value: &str,
    post_include_keys: Option<&[String]>,
) -> Result<(), HandlerError> {
    validate_config_key(key)?;
    validate_config_value(value)?;
    let replacement = format!("{key} = \"{value}\"");
    let mut lines = split_lines(content);
    let Some(post_keys) = post_include_keys else {
        write_legacy(&mut lines, key, replacement);
        *content = join_lines(lines);
        return Ok(());
    };
    let includes = active_include_indices(&lines);
    if includes.is_empty() {
        write_legacy(&mut lines, key, replacement);
    } else if post_keys.iter().any(|post_key| post_key == key) {
        write_after_last_include(&mut lines, key, replacement, *includes.last().unwrap_or(&0));
    } else {
        write_before_first_include(&mut lines, key, replacement, includes[0]);
    }
    *content = join_lines(lines);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(content: &str, key: &str, value: &str, post: Option<&[&str]>) -> String {
        let post_keys = post.map(|keys| {
            keys.iter()
                .map(|key| (*key).to_string())
                .collect::<Vec<_>>()
        });
        let mut content = content.to_string();
        set_config_key(&mut content, key, value, post_keys.as_deref()).expect("set key");
        content
    }

    #[test]
    fn absent_field_preserves_legacy_append_after_include() {
        let content = "key = \"before\"\n#include \"~/base.cfg\"\n";
        assert_eq!(
            set(content, "audio_latency", "32", None),
            "key = \"before\"\n#include \"~/base.cfg\"\naudio_latency = \"32\"\n"
        );
    }

    #[test]
    fn present_empty_opts_in_and_moves_before_include() {
        let content = "base = \"one\"\n#include \"~/base.cfg\"\n";
        assert_eq!(
            set(content, "audio_latency", "32", Some(&[])),
            "base = \"one\"\naudio_latency = \"32\"\n#include \"~/base.cfg\"\n"
        );
    }

    #[test]
    fn pre_and_post_keys_use_first_and_last_include() {
        let content = concat!(
            "before = \"keep\"\n",
            "#include \"~/first.cfg\"\n",
            "between = \"keep\"\n",
            "#include \"~/second.cfg\"\n",
            "after = \"keep\"\n",
        );
        let with_pre = set(
            content,
            "audio_latency",
            "32",
            Some(&["savefile_directory"]),
        );
        let with_post = set(
            &with_pre,
            "savefile_directory",
            "~/saves/nes",
            Some(&["savefile_directory"]),
        );
        assert_eq!(
            with_post,
            concat!(
                "before = \"keep\"\n",
                "audio_latency = \"32\"\n",
                "#include \"~/first.cfg\"\n",
                "between = \"keep\"\n",
                "#include \"~/second.cfg\"\n",
                "after = \"keep\"\n",
                "savefile_directory = \"~/saves/nes\"\n",
            )
        );
    }

    #[test]
    fn wrong_side_existing_parent_keys_are_relocated() {
        let content = concat!(
            "audio_latency = \"48\"\n",
            "savefile_directory = \"~/old\"\n",
            "#include \"~/base.cfg\"\n",
            "audio_latency = \"64\"\n",
        );
        let with_pre = set(
            content,
            "audio_latency",
            "32",
            Some(&["savefile_directory"]),
        );
        let with_post = set(
            &with_pre,
            "savefile_directory",
            "~/saves/nes",
            Some(&["savefile_directory"]),
        );
        assert_eq!(
            with_post,
            concat!(
                "audio_latency = \"32\"\n",
                "#include \"~/base.cfg\"\n",
                "savefile_directory = \"~/saves/nes\"\n",
            )
        );
    }

    #[test]
    fn duplicates_collapse_and_repeated_writes_keep_last_value() {
        let content = concat!(
            "#include \"~/base.cfg\"\n",
            "audio_latency = \"one\"\n",
            "audio_latency = \"two\"\n",
            "savefile_directory = \"~/one\"\n",
            "savefile_directory = \"~/two\"\n",
        );
        let with_pre = set(
            content,
            "audio_latency",
            "32",
            Some(&["savefile_directory"]),
        );
        let with_pre_again = set(
            &with_pre,
            "audio_latency",
            "33",
            Some(&["savefile_directory"]),
        );
        let with_post = set(
            &with_pre_again,
            "savefile_directory",
            "~/three",
            Some(&["savefile_directory"]),
        );
        assert_eq!(
            with_post,
            concat!(
                "audio_latency = \"33\"\n",
                "#include \"~/base.cfg\"\n",
                "savefile_directory = \"~/three\"\n",
            )
        );
    }

    #[test]
    fn unrelated_duplicates_and_comments_stay_untouched() {
        let content = concat!(
            "; header\n",
            "# comment include-looking suffix\n",
            "unrelated = \"one\"\n",
            "#include \"relative.cfg\"\n",
            "unrelated = \"two\"\n",
            " #include \"indented.cfg\"\n",
            "#includex \"bad.cfg\"\n",
            "#include\n",
            "#include \n",
            "#include \"\"\n",
            "key = \"value\" #include \"suffix.cfg\"\n",
        );
        let result = set(content, "audio_latency", "32", Some(&[]));
        assert_eq!(
            result,
            concat!(
                "; header\n",
                "# comment include-looking suffix\n",
                "unrelated = \"one\"\n",
                "audio_latency = \"32\"\n",
                "#include \"relative.cfg\"\n",
                "unrelated = \"two\"\n",
                " #include \"indented.cfg\"\n",
                "#includex \"bad.cfg\"\n",
                "#include\n",
                "#include \n",
                "#include \"\"\n",
                "key = \"value\" #include \"suffix.cfg\"\n",
            )
        );
    }

    #[test]
    fn no_active_include_matches_absent_output_for_both_classes() {
        let content = "alpha = \"one\"\n#include\"void\"\n# include \"void\"\n";
        assert_eq!(
            set(
                content,
                "savefile_directory",
                "~/saves/nes",
                Some(&["savefile_directory"])
            ),
            set(content, "savefile_directory", "~/saves/nes", None)
        );
        assert_eq!(
            set(content, "audio_latency", "32", Some(&[])),
            set(content, "audio_latency", "32", None)
        );
    }

    #[test]
    fn include_directive_table_matches_pinned_parser() {
        let cases: [(&str, Option<&str>); 28] = [
            (r#"#include "path.cfg""#, Some("path.cfg")),
            (r#"#include      "path.cfg""#, Some("path.cfg")),
            ("#include \t \"path.cfg\"", Some("path.cfg")),
            ("#include path.cfg", Some("path.cfg")),
            (r#"#include "unterminated.cfg"#, Some("unterminated.cfg")),
            (
                r#"#include "unterminated path.cfg"#,
                Some("unterminated path.cfg"),
            ),
            (r#"#include "with#hash.cfg""#, Some("with#hash.cfg")),
            (r#"#include "with # space.cfg""#, Some("with # space.cfg")),
            (r#"#include "path.cfg" # suffix"#, Some("path.cfg")),
            (r#"#include "a\"b.cfg""#, Some("a\"b.cfg")),
            ("#include café.cfg", Some("caf")),
            (r#"#include "café.cfg""#, Some("café.cfg")),
            (r#"#include "café unterminated"#, Some("café unterminated")),
            (r#" #include "indented.cfg""#, None),
            (r#"	#include "tabbed.cfg""#, None),
            (r#"# include "space.cfg""#, None),
            (r#"#Include "case.cfg""#, None),
            (r#"#includex "x.cfg""#, None),
            ("#include", None),
            ("#include ", None),
            ("#include    ", None),
            ("#include\t\"tab.cfg\"", None),
            (r#"#include """#, None),
            (r#"#include "" "trailing.cfg""#, None),
            (r#"#include ""#, None),
            ("#include é", None),
            (r#"key = "value" #include "suffix.cfg""#, None),
            (r##"#include "a\b.cfg""##, Some("a\\b.cfg")),
        ];
        for (line, expected) in cases {
            assert_eq!(
                include_directive_path(line).as_deref(),
                expected,
                "line {:?}",
                line
            );
            assert_eq!(
                active_include_line(line),
                expected.is_some(),
                "line {:?}",
                line
            );
        }
    }

    #[test]
    fn lookalikes_before_first_genuine_include_do_not_capture_pre_keys() {
        let content = concat!(
            "# header comment\n",
            " #include \"indented.cfg\"\n",
            "# include \"space.cfg\"\n",
            "#Include \"case.cfg\"\n",
            "#includex \"x.cfg\"\n",
            "#include\n",
            "#include   \n",
            "#include \"\"\n",
            "#include é\n",
            "#include \"real.cfg\"\n",
            "after = \"keep\"\n",
        );
        let result = set(content, "audio_latency", "32", Some(&[]));
        assert_eq!(
            result,
            concat!(
                "# header comment\n",
                " #include \"indented.cfg\"\n",
                "# include \"space.cfg\"\n",
                "#Include \"case.cfg\"\n",
                "#includex \"x.cfg\"\n",
                "#include\n",
                "#include   \n",
                "#include \"\"\n",
                "#include é\n",
                "audio_latency = \"32\"\n",
                "#include \"real.cfg\"\n",
                "after = \"keep\"\n",
            )
        );
    }

    #[test]
    fn unterminated_quoted_include_is_a_placement_boundary() {
        let content = "#include \"unterminated.cfg\n";
        let with_pre = set(
            content,
            "audio_latency",
            "32",
            Some(&["savefile_directory"]),
        );
        let with_both = set(
            &with_pre,
            "savefile_directory",
            "~/saves/nes",
            Some(&["savefile_directory"]),
        );
        assert_eq!(
            with_both,
            concat!(
                "audio_latency = \"32\"\n",
                "#include \"unterminated.cfg\n",
                "savefile_directory = \"~/saves/nes\"\n",
            )
        );
    }

    #[test]
    fn include_paths_are_preserved_without_file_access() {
        let content = concat!(
            "#include \"relative/base.cfg\"\n",
            "#include \"~/missing.cfg\"\n",
            "#include \"/absolute/base.cfg\"\n",
        );
        let result = set(
            content,
            "savefile_directory",
            "~/saves/pc",
            Some(&["savefile_directory"]),
        );
        assert_eq!(
            result,
            concat!(
                "#include \"relative/base.cfg\"\n",
                "#include \"~/missing.cfg\"\n",
                "#include \"/absolute/base.cfg\"\n",
                "savefile_directory = \"~/saves/pc\"\n",
            )
        );
    }
}
