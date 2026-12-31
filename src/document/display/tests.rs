use super::*;
use crate::json;

const SCHEMA: &str = "nitropod.test";

fn section(text: &str) -> Result<Option<DisplayDecl>, DocumentError> {
    let value = json::parse(&format!("{{\"display\": {}}}", text)).expect("json");
    let object = value.as_object().expect("object").clone();
    parse_display_section(&object, SCHEMA, "<test>")
}

fn message(text: &str) -> String {
    section(text).expect_err("must be refused").to_string()
}

#[test]
fn preferences_accept_the_documented_grammar() {
    assert_eq!(
        DisplayPreference::parse("default"),
        Ok(DisplayPreference::Default)
    );
    assert_eq!(
        DisplayPreference::parse("max:1280x720"),
        Ok(DisplayPreference::Max(DisplaySize {
            width: 1280,
            height: 720
        }))
    );
    for exact in [
        "1920x1080@60",
        "1280x720@50",
        "720x480@1",
        "65535x65535@999",
    ] {
        assert_eq!(
            DisplayPreference::parse(exact),
            Ok(DisplayPreference::Exact(exact.to_string())),
            "{exact}"
        );
    }
}

#[test]
fn preferences_reject_malformed_text() {
    for bad in [
        "",
        "fast",
        "Default",
        "1920x1080",
        "1920x1080@",
        "1920x1080@60.0",
        "1920x1080@60.00",
        "1920x1080@59.94",
        "1920x1080@60.000",
        "1920x1080@50i",
        "1920x1080@50.00i",
        "1920x1080@0",
        "1920x1080@00",
        "1920x1080@060",
        "1920x1080@+60",
        "1920x1080@-60",
        "1920x1080@60x",
        "1920x1080@60ii",
        "1920x1080@4294967296",
        "01920x1080@60",
        "0x1080@60",
        "1920x0@60",
        "65536x1080@60",
        "1920X1080@60",
        "max:",
        "max:0x720",
        "max:1920",
        "max:1920x1080@60",
        "max: 1920x1080",
        " default",
        "1920x1080@60 ",
        "HDMI-A-1",
    ] {
        assert!(DisplayPreference::parse(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn an_exact_mode_is_valid_without_knowing_the_display() {
    assert!(DisplayPreference::parse("3840x2160@30").is_ok());
}

#[test]
fn the_accept_argument_matches_the_cli_grammar() {
    assert_eq!(DisplayAccept::Any.to_argument(), "any");
    let sizes = DisplayAccept::Sizes(vec![
        DisplaySize::parse("1920x1080").unwrap(),
        DisplaySize::parse("1280x720").unwrap(),
    ]);
    assert_eq!(sizes.to_argument(), "1920x1080,1280x720");
}

#[test]
fn a_template_without_a_display_section_opts_out() {
    let object = json::parse("{}").unwrap().as_object().unwrap().clone();
    assert_eq!(parse_display_section(&object, SCHEMA, "<t>"), Ok(None));
}

#[test]
fn a_full_section_parses() {
    let decl = section(
        r#"{"accept": ["1920x1080", "1280x720"], "default": "max:1920x1080",
            "presets": [{"value": "max:1280x720", "label": "Up to 720p"},
                        {"value": "720x480@60", "label": "480p"}]}"#,
    )
    .unwrap()
    .unwrap();
    assert_eq!(decl.default, "max:1920x1080");
    assert_eq!(decl.accept.to_argument(), "1920x1080,1280x720");
    assert_eq!(
        decl.presets,
        vec![
            DisplayPreset {
                value: "max:1280x720".into(),
                label: "Up to 720p".into()
            },
            DisplayPreset {
                value: "720x480@60".into(),
                label: "480p".into()
            }
        ]
    );
    let minimal = section(r#"{"accept": "any", "default": "default"}"#)
        .unwrap()
        .unwrap();
    assert_eq!(minimal.accept, DisplayAccept::Any);
    assert!(minimal.presets.is_empty());
}

#[test]
fn malformed_sections_are_refused_with_the_reason() {
    let cases = [
        (r#"{"default": "default"}"#, "display has no accept"),
        (r#"{"accept": "any"}"#, "default"),
        (
            r#"{"accept": "all", "default": "default"}"#,
            "\"any\" or a list",
        ),
        (r#"{"accept": [], "default": "default"}"#, "empty list"),
        (
            r#"{"accept": ["1920x1080", "1920x1080"], "default": "default"}"#,
            "duplicate size",
        ),
        (
            r#"{"accept": ["1920"], "default": "default"}"#,
            "display.accept",
        ),
        (r#"{"accept": "any", "default": "fast"}"#, "display.default"),
        (
            r#"{"accept": "any", "default": "1920x1080"}"#,
            "display.default",
        ),
        (
            r#"{"accept": "any", "default": "default", "presets": [{"value": "default", "label": "x"}]}"#,
            "non-default",
        ),
        (
            r#"{"accept": "any", "default": "default", "presets": [{"value": "max:1280x720", "label": ""}]}"#,
            "label",
        ),
        (
            r#"{"accept": "any", "default": "default", "presets": [{"value": "max:0x720", "label": "x"}]}"#,
            "display.presets",
        ),
        (
            r#"{"accept": "any", "default": "default", "presets": [{"value": "max:1280x720", "label": "a"}, {"value": "max:1280x720", "label": "b"}]}"#,
            "duplicate value",
        ),
        ("\"any\"", "display"),
    ];
    for (text, needle) in cases {
        let error = message(text);
        assert!(error.contains(needle), "{text}: {error}");
    }
}
