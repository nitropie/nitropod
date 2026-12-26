//! Options v2 group path resolution, schema validation, and document version contracts.

#[allow(dead_code)]
mod support;

#[path = "support/json.rs"]
#[allow(dead_code)]
mod support_json;

use nitropod::json::Json;
use nitropod::schema;
use nitropod::{options_document, presets_document, validate_document, CandidatePreset, Root};

use std::fs;

use support::TempRoot;
use support_json::{array_mut, field_mut, object_mut};

const DISTRIBUTION: &str = "catalog/retroarch/distributions/retroarch-1.21.0.json";
const FCEUMM_CORE: &str = "catalog/retroarch/cores/fceumm-fb919fb.json";
const RETROARCH_PRESENTATION: &str = "presentation/nes/retroarch.json";
const GENERIC_TEMPLATE: &str = "templates/n64/mupen64plus-standalone.json";
const GENERIC_PRESENTATION: &str = "presentation/n64/mupen64plus-standalone.json";

fn row<'a>(document: &'a Json, path: &str) -> &'a Json {
    document
        .get("rows")
        .and_then(Json::as_array)
        .expect("rows")
        .iter()
        .find(|row| row.get("path").and_then(Json::as_str) == Some(path))
        .unwrap_or_else(|| panic!("missing row {}", path))
}

fn string_array(items: &[&str]) -> Json {
    Json::Array(
        items
            .iter()
            .map(|item| Json::String((*item).to_string()))
            .collect(),
    )
}

fn set_presentation_row_group(scratch: &TempRoot, file: &str, path: &str, group: Option<&str>) {
    scratch.mutate(file, |document| {
        let rows = array_mut(field_mut(document, "rows"));
        let entry = rows
            .iter_mut()
            .find(|row| row.get("path").and_then(Json::as_str) == Some(path))
            .unwrap_or_else(|| panic!("missing presentation row {}", path));
        match group {
            Some(value) => {
                entry.insert("group", Json::String(value.to_string()));
            }
            None => {
                object_mut(entry).remove("group");
            }
        }
    });
}

fn set_option_category(scratch: &TempRoot, file: &str, container: &str, category: Option<&str>) {
    scratch.mutate(file, |document| {
        let options = array_mut(field_mut(document, container));
        let metadata = field_mut(&mut options[0], "metadata");
        match category {
            Some(value) => {
                metadata.insert("category", Json::String(value.to_string()));
            }
            None => {
                object_mut(metadata).remove("category");
            }
        }
    });
}

fn set_generic_option_category(scratch: &TempRoot, category: Option<&str>) {
    scratch.mutate(GENERIC_TEMPLATE, |document| {
        let options = field_mut(document, "options");
        let gamemode = field_mut(options, "gamemode");
        let metadata = field_mut(gamemode, "metadata");
        match category {
            Some(value) => {
                metadata.insert("category", Json::String(value.to_string()));
            }
            None => {
                object_mut(metadata).remove("category");
            }
        }
    });
}

fn write_generic_presentation(scratch: &TempRoot, rows: &[(&str, &str, Option<&str>)]) {
    let entries = rows
        .iter()
        .map(|(path, label, group)| {
            let mut row = Json::object();
            row.insert("path", Json::String((*path).to_string()));
            row.insert("label", Json::String((*label).to_string()));
            if let Some(group) = group {
                row.insert("group", Json::String((*group).to_string()));
            }
            row
        })
        .collect();
    let mut document = Json::object();
    document.insert("schema", Json::String("nitropod.presentation".to_string()));
    document.insert("version", Json::Number(1));
    document.insert(
        "template",
        Json::String("n64-mupen64plus-standalone".to_string()),
    );
    document.insert("rows", Json::Array(entries));
    document.insert("errors", Json::object());
    scratch.write_json(GENERIC_PRESENTATION, &document);
}

#[test]
fn presentation_group_overrides_category_and_system_files_default() {
    let scratch = TempRoot::from_fixture("options-groups-override");
    set_option_category(&scratch, DISTRIBUTION, "config", Some("video"));
    set_option_category(&scratch, FCEUMM_CORE, "options", Some("Core Category"));
    set_presentation_row_group(
        &scratch,
        RETROARCH_PRESENTATION,
        "config.video_threaded",
        Some("Display"),
    );
    set_presentation_row_group(
        &scratch,
        RETROARCH_PRESENTATION,
        "coreOptions.fceumm.fceumm_game_genie",
        Some("Cheats"),
    );
    set_presentation_row_group(
        &scratch,
        RETROARCH_PRESENTATION,
        "systemFiles.gamegenie",
        Some("Add-ons"),
    );
    let root = Root::load(scratch.path()).expect("load overridden retroarch root");
    let options = options_document(&root, "nes", None).expect("options document");
    schema::validate_schema("options", &options).expect("valid options v2");
    assert_eq!(options.get("version").and_then(Json::as_i64), Some(2));
    assert_eq!(
        row(&options, "config.video_threaded").get("group"),
        Some(&string_array(&["Display"]))
    );
    assert_eq!(
        row(&options, "coreOptions.fceumm.fceumm_game_genie").get("group"),
        Some(&string_array(&["Core Options", "Cheats"]))
    );
    assert_eq!(
        row(&options, "systemFiles.gamegenie").get("group"),
        Some(&string_array(&["Add-ons"]))
    );

    set_generic_option_category(&scratch, Some("Performance"));
    write_generic_presentation(
        &scratch,
        &[("options.gamemode", "Game mode", Some("Runtime"))],
    );
    let root = Root::load(scratch.path()).expect("load overridden generic root");
    let generic = options_document(&root, "n64", None).expect("generic options document");
    schema::validate_schema("options", &generic).expect("valid generic options v2");
    assert_eq!(
        row(&generic, "options.gamemode").get("group"),
        Some(&string_array(&["Runtime"]))
    );
}

#[test]
fn metadata_category_fallback_covers_config_core_with_slash_and_generic_options() {
    let scratch = TempRoot::from_fixture("options-groups-fallback");
    fs::remove_file(scratch.path().join(RETROARCH_PRESENTATION)).expect("remove presentation");
    set_option_category(&scratch, DISTRIBUTION, "config", Some("video"));
    set_option_category(
        &scratch,
        FCEUMM_CORE,
        "options",
        Some("Pak/Controller Options"),
    );
    set_generic_option_category(&scratch, Some("Performance"));

    let root = Root::load(scratch.path()).expect("load fallback root");
    let retroarch = options_document(&root, "nes", None).expect("retroarch options");
    schema::validate_schema("options", &retroarch).expect("valid retroarch options v2");
    assert_eq!(
        row(&retroarch, "config.video_threaded").get("group"),
        Some(&string_array(&["video"]))
    );
    assert_eq!(
        row(&retroarch, "coreOptions.fceumm.fceumm_game_genie").get("group"),
        Some(&string_array(&["Core Options", "Pak/Controller Options"]))
    );
    assert_eq!(
        row(&retroarch, "systemFiles.gamegenie").get("group"),
        Some(&string_array(&["System Files"]))
    );

    let generic = options_document(&root, "n64", None).expect("generic options");
    schema::validate_schema("options", &generic).expect("valid generic options v2");
    assert_eq!(
        row(&generic, "options.gamemode").get("group"),
        Some(&string_array(&["Performance"]))
    );
    assert!(row(&generic, "executable").get("group").is_none());

    set_option_category(&scratch, DISTRIBUTION, "config", None);
    set_generic_option_category(&scratch, None);
    let root = Root::load(scratch.path()).expect("load uncategorized root");
    let retroarch = options_document(&root, "nes", None).expect("uncategorized retroarch");
    let generic = options_document(&root, "n64", None).expect("uncategorized generic");
    assert!(row(&retroarch, "config.video_threaded")
        .get("group")
        .is_none());
    assert!(row(&generic, "options.gamemode").get("group").is_none());
}

#[test]
fn uncategorized_core_options_and_core_options_case_variants_collapse() {
    let scratch = TempRoot::from_fixture("options-groups-core-options");
    fs::remove_file(scratch.path().join(RETROARCH_PRESENTATION)).expect("remove presentation");
    set_option_category(&scratch, FCEUMM_CORE, "options", None);

    let root = Root::load(scratch.path()).expect("load uncategorized core");
    let options = options_document(&root, "nes", None).expect("options document");
    schema::validate_schema("options", &options).expect("valid options v2");
    assert_eq!(
        row(&options, "coreOptions.fceumm.fceumm_game_genie").get("group"),
        Some(&string_array(&["Core Options"]))
    );

    for variant in ["Core Options", "core options", "CORE OPTIONS"] {
        set_option_category(&scratch, FCEUMM_CORE, "options", Some(variant));
        let root = Root::load(scratch.path()).expect("load core options category variant");
        let options = options_document(&root, "nes", None).expect("options document");
        schema::validate_schema("options", &options).expect("valid options v2");
        assert_eq!(
            row(&options, "coreOptions.fceumm.fceumm_game_genie").get("group"),
            Some(&string_array(&["Core Options"])),
            "category variant {:?}",
            variant
        );
    }

    let scratch = TempRoot::from_fixture("options-groups-core-options-presentation");
    set_option_category(&scratch, FCEUMM_CORE, "options", None);
    set_presentation_row_group(
        &scratch,
        RETROARCH_PRESENTATION,
        "coreOptions.fceumm.fceumm_game_genie",
        Some("core options"),
    );
    let root = Root::load(scratch.path()).expect("load presentation core options variant");
    let options = options_document(&root, "nes", None).expect("options document");
    assert_eq!(
        row(&options, "coreOptions.fceumm.fceumm_game_genie").get("group"),
        Some(&string_array(&["Core Options"]))
    );
}

#[test]
fn root_selector_rows_omit_group_when_ungrouped() {
    let scratch = TempRoot::from_fixture("options-groups-selectors");
    let root = Root::load(scratch.path()).expect("load root");
    let retroarch = options_document(&root, "nes", None).expect("retroarch options");
    let generic = options_document(&root, "n64", None).expect("generic options");
    assert!(row(&retroarch, "distribution").get("group").is_none());
    assert!(row(&retroarch, "core").get("group").is_none());
    assert!(row(&generic, "executable").get("group").is_none());
}

#[test]
fn selector_rows_use_presentation_group_when_set() {
    let scratch = TempRoot::from_fixture("options-groups-selectors-grouped");
    scratch.mutate(RETROARCH_PRESENTATION, |document| {
        let mut distribution_row = Json::object();
        distribution_row.insert("path", Json::String("distribution".to_string()));
        distribution_row.insert("label", Json::String("RetroArch".to_string()));
        distribution_row.insert("group", Json::String("Frontend".to_string()));
        array_mut(field_mut(document, "rows")).push(distribution_row);
    });
    set_presentation_row_group(&scratch, RETROARCH_PRESENTATION, "core", Some("Launch"));
    write_generic_presentation(&scratch, &[("executable", "Emulator", Some("Launch"))]);

    let root = Root::load(scratch.path()).expect("load grouped selectors root");
    let retroarch = options_document(&root, "nes", None).expect("retroarch options");
    schema::validate_schema("options", &retroarch).expect("valid retroarch options v2");
    assert_eq!(
        row(&retroarch, "distribution").get("group"),
        Some(&string_array(&["Frontend"]))
    );
    assert_eq!(
        row(&retroarch, "core").get("group"),
        Some(&string_array(&["Launch"]))
    );

    let generic = options_document(&root, "n64", None).expect("generic options");
    schema::validate_schema("options", &generic).expect("valid generic options v2");
    assert_eq!(
        row(&generic, "executable").get("group"),
        Some(&string_array(&["Launch"]))
    );
}

#[test]
fn options_schema_rejects_v1_and_invalid_group_values_on_switch_and_choice_rows() {
    let scratch = TempRoot::from_fixture("options-groups-schema");
    let root = Root::load(scratch.path()).expect("load root");
    let valid = options_document(&root, "nes", None).expect("options document");
    schema::validate_schema("options", &valid).expect("valid v2 document passes");
    assert_eq!(
        row(&valid, "config.video_threaded")
            .get("widget")
            .and_then(Json::as_str),
        Some("switch")
    );
    assert_eq!(
        row(&valid, "systemFiles.gamegenie")
            .get("widget")
            .and_then(Json::as_str),
        Some("choice")
    );

    let mut version_one = valid.clone();
    version_one.insert("version", Json::Number(1));
    assert!(
        schema::validate_schema("options", &version_one).is_err(),
        "options schema accepted version 1"
    );

    for (label, invalid_group) in [
        ("string", Json::String("Video".to_string())),
        ("empty array", Json::Array(Vec::new())),
        ("empty segment", string_array(&[""])),
    ] {
        for path in ["config.video_threaded", "systemFiles.gamegenie"] {
            let mut candidate = valid.clone();
            let rows = array_mut(field_mut(&mut candidate, "rows"));
            let target = rows
                .iter_mut()
                .find(|entry| entry.get("path").and_then(Json::as_str) == Some(path))
                .unwrap_or_else(|| panic!("missing row {}", path));
            target.insert("group", invalid_group.clone());
            assert!(
                schema::validate_schema("options", &candidate).is_err(),
                "options schema accepted {} group on {}",
                label,
                path
            );
        }
    }
}

#[test]
fn presets_and_validate_documents_remain_version_one() {
    let scratch = TempRoot::from_fixture("options-groups-other-versions");
    let root = Root::load(scratch.path()).expect("load root");
    let presets = presets_document(&root, "nes").expect("presets document");
    assert_eq!(presets.get("version").and_then(Json::as_i64), Some(1));
    schema::validate_schema("presets", &presets).expect("valid presets v1");

    let preset = root
        .presets
        .get("0f1e2d3c-4b5a-5c6d-8e7f-000000000001")
        .expect("default preset")
        .clone();
    let validate =
        validate_document(&root, "nes", &CandidatePreset::V1(preset)).expect("validate document");
    assert_eq!(validate.get("version").and_then(Json::as_i64), Some(1));
    schema::validate_schema("validate-result", &validate).expect("valid validate-result v1");
}

#[test]
fn empty_group_and_category_strings_are_rejected_at_load() {
    let scratch = TempRoot::from_fixture("options-groups-empty-strings");
    set_presentation_row_group(
        &scratch,
        RETROARCH_PRESENTATION,
        "config.video_threaded",
        Some(""),
    );
    assert!(
        Root::load(scratch.path()).is_err(),
        "empty presentation group must be rejected"
    );

    let scratch = TempRoot::from_fixture("options-groups-empty-config-category");
    set_option_category(&scratch, DISTRIBUTION, "config", Some(""));
    assert!(
        Root::load(scratch.path()).is_err(),
        "empty distribution category must be rejected"
    );

    let scratch = TempRoot::from_fixture("options-groups-empty-core-category");
    set_option_category(&scratch, FCEUMM_CORE, "options", Some(""));
    assert!(
        Root::load(scratch.path()).is_err(),
        "empty core option category must be rejected"
    );

    let scratch = TempRoot::from_fixture("options-groups-empty-generic-category");
    set_generic_option_category(&scratch, Some(""));
    assert!(
        Root::load(scratch.path()).is_err(),
        "empty generic option category must be rejected"
    );
}
