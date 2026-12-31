//! Document model, published schemas and root loader tests.

mod support;

#[path = "support/json.rs"]
mod support_json;

use nitropod::json::{parse, Json};
use nitropod::schema;
use nitropod::{
    Action, CatalogRef, Condition, ConfigPlacement, CoreFlavor, DocumentError, DocumentKind,
    GenericTemplate, IdKind, OptionOrigin, Preset, PresetOrigin, RefKind, RetroarchCore,
    RetroarchDistribution, RetroarchTemplate, Root, RuleConsequence, SelectionValue, StdinPolicy,
    TemplateRef, ValueType, GENERIC_TEMPLATE_SCHEMA_ID, PRESET_SCHEMA_ID, RETROARCH_CORE_SCHEMA_ID,
    RETROARCH_DISTRIBUTION_SCHEMA_ID, RETROARCH_TEMPLATE_SCHEMA_ID,
};

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use support::{fixture_root, TempRoot};
use support_json::{array_mut, field_mut, fixture_json};

const DOCUMENT_FIXTURES: [(DocumentKind, &str); 11] = [
    (
        DocumentKind::RetroarchDistribution,
        "catalog/retroarch/distributions/retroarch-1.21.0.json",
    ),
    (
        DocumentKind::RetroarchCore,
        "catalog/retroarch/cores/fceumm-fb919fb.json",
    ),
    (DocumentKind::Aliases, "catalog/retroarch/aliases.json"),
    (DocumentKind::SystemFiles, "catalog/system-files.json"),
    (DocumentKind::Tool, "catalog/tools/gamemode-1.8.2.json"),
    (
        DocumentKind::GenericExecutable,
        "catalog/generic/executables/mupen64plus-2.6.0.json",
    ),
    (
        DocumentKind::RetroarchTemplate,
        "templates/nes/retroarch.json",
    ),
    (
        DocumentKind::GenericTemplate,
        "templates/n64/mupen64plus-standalone.json",
    ),
    (DocumentKind::System, "systems/nes.json"),
    (
        DocumentKind::Preset,
        "presets/nes/0f1e2d3c-4b5a-5c6d-8e7f-000000000002.json",
    ),
    (
        DocumentKind::Presentation,
        "presentation/nes/retroarch.json",
    ),
];

const PRESET_FCEUMM: &str = "presets/nes/0f1e2d3c-4b5a-5c6d-8e7f-000000000001.json";
const PRESET_FCEUMM_GAMEGENIE: &str = "presets/nes/0f1e2d3c-4b5a-5c6d-8e7f-000000000002.json";

fn remove_fixture_file(temp: &TempRoot, relative: &str) {
    fs::remove_file(temp.path().join(relative))
        .unwrap_or_else(|error| panic!("remove {}: {}", relative, error));
}

fn load_fixture() -> Root {
    Root::load(&fixture_root()).expect("fixture root must load")
}

fn collect_test_json_files(base: &Path, directory: &Path, files: &mut Vec<(String, PathBuf)>) {
    let mut entries: Vec<PathBuf> = fs::read_dir(directory)
        .expect("read directory")
        .map(|entry| entry.expect("entry").path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            collect_test_json_files(base, &path, files);
        } else if path.extension().and_then(|value| value.to_str()) == Some("json") {
            let relative = path
                .strip_prefix(base)
                .expect("relative path")
                .to_string_lossy()
                .replace('\\', "/");
            files.push((relative, path));
        }
    }
}

fn sibling_duplicate(relative: &str) -> String {
    let (directory, file) = relative.rsplit_once('/').expect("relative path has dir");
    format!("{}/zz-{}", directory, file)
}

fn assert_unknown_ref(error: DocumentError, location: &str, kind: RefKind, reference: &str) {
    assert_eq!(error.code(), "unknown_ref", "error: {}", error);
    assert_eq!(
        error,
        DocumentError::UnknownRef {
            location: location.to_string(),
            kind,
            reference: reference.to_string(),
        }
    );
}

#[test]
fn all_fixture_documents_validate_against_published_schemas() {
    let root = fixture_root();
    let mut files = Vec::new();
    collect_test_json_files(&root, &root, &mut files);
    files.sort();
    assert_eq!(files.len(), 19);

    let mut seen_schemas = BTreeSet::new();
    for (relative, path) in &files {
        let text = fs::read_to_string(path).expect("read fixture");
        let document = parse(&text).unwrap_or_else(|error| panic!("{}: {}", relative, error));
        let schema_id = document
            .get("schema")
            .and_then(Json::as_str)
            .unwrap_or_else(|| panic!("{}: missing schema id", relative))
            .to_string();
        let kind = DocumentKind::from_schema_id(&schema_id)
            .unwrap_or_else(|| panic!("{}: unknown schema id {}", relative, schema_id));
        assert_eq!(
            document.get("version").and_then(Json::as_i64),
            Some(1),
            "{}",
            relative
        );
        schema::validate_schema(&schema_id, &document)
            .unwrap_or_else(|error| panic!("{}: {}", relative, error));
        schema::validate_schema(kind.schema_name(), &document)
            .unwrap_or_else(|error| panic!("{}: {}", relative, error));
        let schema_value =
            parse(schema::schema_text(&schema_id).expect("schema text")).expect("schema JSON");
        let expected_id = format!(
            "urn:nitropie:nitropod:{}:1",
            schema_id
                .strip_prefix("nitropod.")
                .expect("nitropod schema")
        );
        assert_eq!(
            schema_value.get("$id").and_then(Json::as_str),
            Some(expected_id.as_str()),
            "{}",
            relative
        );
        seen_schemas.insert(schema_id);
    }
    assert_eq!(seen_schemas.len(), 11);
    for kind in DocumentKind::ALL {
        assert!(
            seen_schemas.contains(kind.schema_id()),
            "fixture root is missing {}",
            kind.schema_id()
        );
    }

    for (kind, relative) in DOCUMENT_FIXTURES {
        let document = fixture_json(relative);
        let mut newer = document.clone();
        newer.insert("version", Json::Number(2));
        assert!(
            schema::validate_schema(kind.schema_id(), &newer).is_err(),
            "{} accepted version 2",
            relative
        );
        let mut extra = document.clone();
        extra.insert("unexpected", Json::Bool(true));
        assert!(
            schema::validate_schema(kind.schema_id(), &extra).is_err(),
            "{} accepted an extra field",
            relative
        );
        let mut wrong_schema = document;
        wrong_schema.insert("schema", Json::String("nitropod.other".to_string()));
        assert!(
            schema::validate_schema(kind.schema_id(), &wrong_schema).is_err(),
            "{} accepted a wrong schema id",
            relative
        );
    }
}

#[test]
fn loads_complete_fixture_root_and_parses_all_document_types() {
    let root = load_fixture();

    assert_eq!(root.plugins.retroarch.distributions.len(), 1);
    let distribution = root
        .plugins
        .retroarch
        .distributions
        .get(&("retroarch".to_string(), "1.21.0".to_string()))
        .expect("retroarch distribution");
    assert_eq!(distribution.name, "retroarch");
    assert_eq!(distribution.release, "1.21.0");
    assert_eq!(distribution.metadata.distribution_name, "RetroArch");
    assert_eq!(distribution.metadata.semver.as_deref(), Some("1.21.0"));
    assert_eq!(
        distribution.metadata.released_at.as_deref(),
        Some("2025-04-29")
    );
    assert_eq!(
        distribution.metadata.git_repo.as_deref(),
        Some("https://github.com/libretro/RetroArch")
    );
    assert_eq!(
        distribution.metadata.git_commit_sha1.as_deref(),
        Some("...")
    );
    assert_eq!(distribution.exec, "/opt/nitropie/bin/retroarch");
    assert_eq!(distribution.base_config, "/opt/nitropie/base/retroarch.cfg");
    assert_eq!(distribution.config.len(), 1);
    let threaded = &distribution.config[0];
    assert_eq!(threaded.key, "video_threaded");
    assert_eq!(threaded.origin, OptionOrigin::Manual);
    assert_eq!(
        threaded.value_type,
        ValueType::Enum(vec!["true".to_string(), "false".to_string()])
    );
    assert_eq!(threaded.default, "false");
    assert_eq!(threaded.metadata.label, "Threaded Video");
    assert_eq!(threaded.metadata.category.as_deref(), Some("video"));
    assert!(threaded.apply.is_none());

    assert_eq!(root.plugins.retroarch.cores.len(), 4);
    let fceumm = root
        .plugins
        .retroarch
        .cores
        .get(&("fceumm".to_string(), "fb919fb".to_string()))
        .expect("fceumm core");
    assert_eq!(
        fceumm.metadata.display_name,
        "Nintendo - NES / Famicom (FCEUmm)"
    );
    assert_eq!(fceumm.metadata.corename.as_deref(), Some("FCEUmm"));
    assert_eq!(fceumm.metadata.license.as_deref(), Some("GPL-2.0-or-later"));
    assert_eq!(
        fceumm.metadata.authors,
        Some(vec!["FCEU Team".to_string(), "CaH4e3".to_string()])
    );
    assert_eq!(
        fceumm.metadata.git_repo.as_deref(),
        Some("https://github.com/libretro/libretro-fceumm")
    );
    assert_eq!(
        fceumm.metadata.git_commit_sha1.as_deref(),
        Some("fb919fb6fa881aaa6279b765d480220579e5c606")
    );
    assert_eq!(fceumm.library, "/opt/nitropie/cores/fceumm_libretro.so");
    assert_eq!(
        fceumm.supported_extensions,
        vec!["nes", "fds", "unf", "unif", "zip", "7z"]
    );
    assert_eq!(fceumm.options.len(), 1);
    let game_genie = &fceumm.options[0];
    assert_eq!(game_genie.key, "fceumm_game_genie");
    assert_eq!(
        game_genie.value_type,
        ValueType::Enum(vec!["disabled".to_string(), "enabled".to_string()])
    );
    assert_eq!(game_genie.default, "disabled");
    assert_eq!(game_genie.metadata.label, "Game Genie Add-On");
    assert_eq!(game_genie.metadata.category.as_deref(), Some("system"));

    let dosbox = root
        .plugins
        .retroarch
        .cores
        .get(&("dosbox-pure".to_string(), "0.9.9".to_string()))
        .expect("dosbox core");
    assert_eq!(dosbox.supported_extensions, Vec::<String>::new());
    assert_eq!(dosbox.options.len(), 1);
    let mount = &dosbox.options[0];
    assert_eq!(mount.key, "nitropod_mount_drive");
    assert_eq!(
        mount.value_type,
        ValueType::Enum(vec!["C:".to_string(), "A:".to_string(), "D:".to_string()])
    );
    assert_eq!(mount.default, "C:");
    let apply = mount.apply.as_ref().expect("apply map");
    assert_eq!(apply.len(), 3);
    assert_eq!(apply.get("C:"), Some(&Vec::new()));
    assert_eq!(
        apply.get("A:"),
        Some(&vec![Action::ContentSuffix {
            suffix: "#A".to_string()
        }])
    );
    assert_eq!(
        apply.get("D:"),
        Some(&vec![Action::ContentSuffix {
            suffix: "#D".to_string()
        }])
    );

    assert_eq!(root.aliases.distributions.len(), 1);
    assert_eq!(
        root.aliases
            .distributions
            .get("retroarch")
            .and_then(|table| table.get("latest")),
        Some(&"1.21.0".to_string())
    );
    assert_eq!(
        root.aliases
            .cores
            .get("fceumm")
            .and_then(|table| table.get("latest")),
        Some(&"fb919fb".to_string())
    );
    assert_eq!(
        root.aliases
            .cores
            .get("dosbox-pure")
            .and_then(|table| table.get("latest")),
        Some(&"0.9.9".to_string())
    );
    assert_eq!(
        root.aliases
            .executables
            .get("mupen64plus")
            .and_then(|table| table.get("latest")),
        Some(&"2.6.0".to_string())
    );
    assert_eq!(
        root.aliases
            .tools
            .get("gamemode")
            .and_then(|table| table.get("latest")),
        Some(&"1.8.2".to_string())
    );

    assert_eq!(root.system_files.len(), 2);
    let gamegenie = root.system_file("gamegenie-rom").expect("gamegenie file");
    assert_eq!(gamegenie.path, "/opt/nitropie/system/gamegenie.nes");
    assert_eq!(gamegenie.metadata.name, "Game Genie add-on cartridge");
    let fds = root.system_file("fds-bios").expect("fds file");
    assert_eq!(fds.path, "/opt/nitropie/system/fdsbios.nes");
    assert_eq!(fds.metadata.name, "Family Computer Disk System BIOS");

    assert_eq!(root.tools.len(), 1);
    let gamemode = root
        .tools
        .get(&("gamemode".to_string(), "1.8.2".to_string()))
        .expect("gamemode tool");
    assert_eq!(gamemode.exec, "/opt/nitropie/bin/gamemoderun");
    assert_eq!(root.plugins.generic.executables.len(), 1);
    let mupen = root
        .plugins
        .generic
        .executables
        .get(&("mupen64plus".to_string(), "2.6.0".to_string()))
        .expect("mupen64plus executable");
    assert_eq!(mupen.metadata.display_name, "Mupen64Plus (standalone)");
    assert_eq!(mupen.exec, "/opt/nitropie/bin/mupen64plus");

    assert_eq!(root.plugins.retroarch.templates.len(), 1);
    let nes_template = root
        .plugins
        .retroarch
        .templates
        .get("nes-retroarch")
        .expect("nes retroarch template");
    assert_eq!(nes_template.system, "nes");
    assert_eq!(
        nes_template.distribution.choices,
        vec![CatalogRef {
            name: "retroarch".to_string(),
            version: "latest".to_string(),
        }]
    );
    assert_eq!(
        nes_template.distribution.default,
        CatalogRef {
            name: "retroarch".to_string(),
            version: "latest".to_string(),
        }
    );
    assert_eq!(nes_template.config.exposed, vec!["video_threaded"]);
    assert_eq!(nes_template.config.fixed.len(), 5);
    assert_eq!(
        nes_template.config.fixed.get("run_ahead_enabled"),
        Some(&"true".to_string())
    );
    assert_eq!(
        nes_template.config.fixed.get("run_ahead_frames"),
        Some(&"1".to_string())
    );
    assert_eq!(
        nes_template.config.fixed.get("audio_latency"),
        Some(&"32".to_string())
    );
    assert_eq!(
        nes_template.config.fixed.get("savefile_directory"),
        Some(&"~/saves/nes".to_string())
    );
    assert_eq!(
        nes_template.config.fixed.get("savestate_directory"),
        Some(&"~/saves/nes".to_string())
    );
    assert_eq!(
        nes_template.cores.choices,
        vec![
            CatalogRef {
                name: "fceumm".to_string(),
                version: "latest".to_string(),
            },
            CatalogRef {
                name: "nestopia".to_string(),
                version: "latest".to_string(),
            },
            CatalogRef {
                name: "quicknes".to_string(),
                version: "latest".to_string(),
            },
        ]
    );
    assert_eq!(
        nes_template.cores.default,
        CatalogRef {
            name: "fceumm".to_string(),
            version: "latest".to_string(),
        }
    );
    assert_eq!(
        nes_template
            .cores
            .per_core
            .keys()
            .cloned()
            .collect::<Vec<_>>(),
        vec![
            "fceumm".to_string(),
            "nestopia".to_string(),
            "quicknes".to_string()
        ]
    );
    assert_eq!(
        nes_template
            .cores
            .per_core
            .get("fceumm")
            .expect("fceumm exposure")
            .exposed,
        vec!["fceumm_game_genie"]
    );
    assert!(nes_template
        .cores
        .per_core
        .get("nestopia")
        .expect("nestopia exposure")
        .fixed
        .is_empty());
    assert_eq!(nes_template.system_files.len(), 1);
    let slot = &nes_template.system_files[0];
    assert_eq!(slot.slot, "gamegenie");
    assert_eq!(slot.link_name, "gamegenie.nes");
    assert!(!slot.required);
    assert_eq!(slot.choices, vec!["gamegenie-rom"]);
    assert_eq!(slot.default, None);
    assert_eq!(nes_template.rules.len(), 1);
    let rule = &nes_template.rules[0];
    assert_eq!(rule.id, "game_genie_rom_required");
    assert_eq!(
        rule.trigger,
        Condition {
            path: "coreOptions.fceumm.fceumm_game_genie".to_string(),
            equals: "enabled".to_string(),
        }
    );
    assert!(rule.when.is_empty());
    assert_eq!(
        rule.consequence,
        RuleConsequence::RequiresPath("systemFiles.gamegenie".to_string())
    );

    assert_eq!(root.plugins.generic.templates.len(), 1);
    let n64_template = root
        .plugins
        .generic
        .templates
        .get("n64-mupen64plus-standalone")
        .expect("n64 generic template");
    assert_eq!(n64_template.system, "n64");
    assert_eq!(
        n64_template.executable.choices,
        vec![CatalogRef {
            name: "mupen64plus".to_string(),
            version: "latest".to_string(),
        }]
    );
    assert_eq!(
        n64_template.executable.default,
        CatalogRef {
            name: "mupen64plus".to_string(),
            version: "latest".to_string(),
        }
    );
    assert_eq!(n64_template.args, vec!["--fullscreen", "%ROM%"]);
    assert_eq!(n64_template.options.len(), 1);
    let gamemode_option = n64_template
        .options
        .get("gamemode")
        .expect("gamemode option");
    assert_eq!(
        gamemode_option.value_type,
        ValueType::Enum(vec!["off".to_string(), "on".to_string()])
    );
    assert_eq!(gamemode_option.default, "off");
    assert_eq!(gamemode_option.metadata.label, "Game mode");
    assert_eq!(n64_template.rules.len(), 1);
    assert_eq!(n64_template.rules[0].id, "gamemode_required");
    assert_eq!(
        n64_template.rules[0].consequence,
        RuleConsequence::RequiresTool(CatalogRef {
            name: "gamemode".to_string(),
            version: "latest".to_string(),
        })
    );

    assert_eq!(root.systems.len(), 2);
    let nes_index = root.systems.get("nes").expect("nes index");
    assert_eq!(nes_index.templates, vec!["nes-retroarch"]);
    assert_eq!(
        nes_index.presets,
        vec![
            "0f1e2d3c-4b5a-5c6d-8e7f-000000000001",
            "0f1e2d3c-4b5a-5c6d-8e7f-000000000002",
            "0f1e2d3c-4b5a-5c6d-8e7f-000000000003",
            "0f1e2d3c-4b5a-5c6d-8e7f-000000000004",
        ]
    );
    assert_eq!(
        nes_index.system_default,
        "0f1e2d3c-4b5a-5c6d-8e7f-000000000001"
    );
    let n64_index = root.systems.get("n64").expect("n64 index");
    assert_eq!(n64_index.templates, vec!["n64-mupen64plus-standalone"]);
    assert_eq!(
        n64_index.presets,
        vec!["0f1e2d3c-4b5a-5c6d-8e7f-000000000005"]
    );
    assert_eq!(
        n64_index.system_default,
        "0f1e2d3c-4b5a-5c6d-8e7f-000000000005"
    );

    assert_eq!(root.presets.len(), 5);
    let fceumm_preset = root
        .presets
        .get("0f1e2d3c-4b5a-5c6d-8e7f-000000000001")
        .expect("fceumm preset");
    assert_eq!(fceumm_preset.name, "fceumm");
    assert_eq!(fceumm_preset.origin, PresetOrigin::Device);
    assert_eq!(fceumm_preset.aliases, Some(vec!["lr-fceumm".to_string()]));
    assert_eq!(fceumm_preset.template, "nes-retroarch");
    assert_eq!(
        fceumm_preset.selection.get("core"),
        Some(&SelectionValue::Value("fceumm@fb919fb".to_string()))
    );
    let gamegenie_preset = root
        .presets
        .get("0f1e2d3c-4b5a-5c6d-8e7f-000000000002")
        .expect("fceumm-gamegenie preset");
    assert_eq!(gamegenie_preset.name, "fceumm-gamegenie");
    assert_eq!(
        gamegenie_preset.aliases,
        Some(vec!["lr-fceumm-gamegenie".to_string()])
    );
    assert_eq!(gamegenie_preset.selection.len(), 2);
    assert_eq!(
        gamegenie_preset
            .selection
            .get("coreOptions.fceumm.fceumm_game_genie"),
        Some(&SelectionValue::Value("enabled".to_string()))
    );
    assert_eq!(
        gamegenie_preset.selection.get("systemFiles.gamegenie"),
        Some(&SelectionValue::Value("gamegenie-rom".to_string()))
    );
    assert!(!gamegenie_preset
        .selection
        .contains_key("config.video_threaded"));
    let nestopia_preset = root
        .presets
        .get("0f1e2d3c-4b5a-5c6d-8e7f-000000000003")
        .expect("nestopia preset");
    assert_eq!(
        nestopia_preset.selection.get("core"),
        Some(&SelectionValue::Value("nestopia@latest".to_string()))
    );
    let quicknes_preset = root
        .presets
        .get("0f1e2d3c-4b5a-5c6d-8e7f-000000000004")
        .expect("quicknes preset");
    assert_eq!(
        quicknes_preset.selection.get("core"),
        Some(&SelectionValue::Value("quicknes@latest".to_string()))
    );
    let mupen_preset = root
        .presets
        .get("0f1e2d3c-4b5a-5c6d-8e7f-000000000005")
        .expect("mupen64plus preset");
    assert_eq!(mupen_preset.template, "n64-mupen64plus-standalone");
    assert_eq!(
        mupen_preset.selection.get("executable"),
        Some(&SelectionValue::Value("mupen64plus@latest".to_string()))
    );
    assert_eq!(
        mupen_preset.selection.get("options.gamemode"),
        Some(&SelectionValue::Value("off".to_string()))
    );

    assert_eq!(root.presentations.len(), 1);
    let presentation = root
        .presentations
        .get("nes-retroarch")
        .expect("nes presentation");
    assert_eq!(presentation.template, "nes-retroarch");
    assert_eq!(presentation.rows.len(), 4);
    assert_eq!(presentation.rows[0].path, "core");
    assert_eq!(presentation.rows[0].label, "Emulator core");
    assert_eq!(presentation.rows[1].path, "config.video_threaded");
    assert_eq!(presentation.rows[1].widget.as_deref(), Some("switch"));
    assert_eq!(presentation.rows[1].on.as_deref(), Some("true"));
    assert_eq!(presentation.rows[1].off.as_deref(), Some("false"));
    assert_eq!(presentation.rows[1].group.as_deref(), Some("Video"));
    assert_eq!(presentation.rows[2].group.as_deref(), Some("Cheats"));
    let values = presentation.rows[3].values.as_ref().expect("values");
    assert_eq!(
        values.get("gamegenie-rom"),
        Some(&"Game Genie (1990)".to_string())
    );
    assert_eq!(values.get("null"), Some(&"None".to_string()));
    assert_eq!(
        presentation.errors.get("game_genie_rom_required"),
        Some(&"Lock-on Game Genie needs the Game Genie ROM.".to_string())
    );
}

#[test]
fn resolves_explicit_and_moving_alias_refs_to_exact_targets() {
    let root = load_fixture();
    let explicit_distribution = root
        .resolve_distribution("retroarch@1.21.0")
        .expect("explicit distribution ref");
    let alias_distribution = root
        .resolve_distribution("retroarch@latest")
        .expect("alias distribution ref");
    assert_eq!(explicit_distribution, alias_distribution);
    assert_eq!(alias_distribution.name, "retroarch");
    assert_eq!(alias_distribution.release, "1.21.0");

    let explicit_core = root
        .resolve_core("fceumm@fb919fb")
        .expect("explicit core ref");
    let alias_core = root.resolve_core("fceumm@latest").expect("alias core ref");
    assert_eq!(explicit_core, alias_core);
    assert_eq!(alias_core.name, "fceumm");
    assert_eq!(alias_core.release, "fb919fb");
    assert_eq!(
        root.resolve_core("dosbox-pure@latest")
            .expect("dosbox alias")
            .release,
        "0.9.9"
    );
    assert_eq!(
        root.resolve_core("nestopia@latest")
            .expect("nestopia alias")
            .release,
        "1.40"
    );
    assert_eq!(
        root.resolve_core("quicknes@latest")
            .expect("quicknes alias")
            .release,
        "1.0.0"
    );

    let explicit_executable = root
        .resolve_executable("mupen64plus@2.6.0")
        .expect("explicit executable ref");
    let alias_executable = root
        .resolve_executable("mupen64plus@latest")
        .expect("alias executable ref");
    assert_eq!(explicit_executable, alias_executable);
    assert_eq!(alias_executable.release, "2.6.0");

    let explicit_tool = root
        .resolve_tool("gamemode@1.8.2")
        .expect("explicit tool ref");
    let alias_tool = root
        .resolve_tool("gamemode@latest")
        .expect("alias tool ref");
    assert_eq!(explicit_tool, alias_tool);
    assert_eq!(alias_tool.release, "1.8.2");

    let gamegenie = root.system_file("gamegenie-rom").expect("system-file ref");
    assert_eq!(gamegenie.id, "gamegenie-rom");
    assert_eq!(gamegenie.path, "/opt/nitropie/system/gamegenie.nes");
    let fds = root.system_file("fds-bios").expect("system-file ref");
    assert_eq!(fds.id, "fds-bios");
    assert_eq!(fds.path, "/opt/nitropie/system/fdsbios.nes");

    match root.template("nes-retroarch").expect("retroarch template") {
        TemplateRef::Retroarch(template) => {
            assert_eq!(template.id, "nes-retroarch");
            assert_eq!(template.system, "nes");
        }
        other => panic!("expected retroarch template, got {other:?}"),
    }
    match root
        .template("n64-mupen64plus-standalone")
        .expect("generic template")
    {
        TemplateRef::Generic(template) => {
            assert_eq!(template.id, "n64-mupen64plus-standalone");
            assert_eq!(template.system, "n64");
        }
        other => panic!("expected generic template, got {other:?}"),
    }

    assert_eq!(
        root.resolve_core("missing@latest")
            .expect_err("missing core"),
        DocumentError::UnknownRef {
            location: "<resolve>".to_string(),
            kind: RefKind::Core,
            reference: "missing@latest".to_string(),
        }
    );
    assert_eq!(
        root.resolve_core("fceumm@nightly")
            .expect_err("unknown alias"),
        DocumentError::UnknownRef {
            location: "<resolve>".to_string(),
            kind: RefKind::Core,
            reference: "fceumm@nightly".to_string(),
        }
    );
    assert_eq!(
        root.resolve_distribution("retroarch@1.20.0")
            .expect_err("missing distribution"),
        DocumentError::UnknownRef {
            location: "<resolve>".to_string(),
            kind: RefKind::Distribution,
            reference: "retroarch@1.20.0".to_string(),
        }
    );
    assert_eq!(
        root.resolve_executable("mupen64plus@2.5.0")
            .expect_err("missing executable"),
        DocumentError::UnknownRef {
            location: "<resolve>".to_string(),
            kind: RefKind::Executable,
            reference: "mupen64plus@2.5.0".to_string(),
        }
    );
    assert_eq!(
        root.resolve_tool("gamemode@1.7.0")
            .expect_err("missing tool"),
        DocumentError::UnknownRef {
            location: "<resolve>".to_string(),
            kind: RefKind::Tool,
            reference: "gamemode@1.7.0".to_string(),
        }
    );

    let temp = TempRoot::from_fixture("moving-alias");
    let mut moved_core = temp.read_json("catalog/retroarch/cores/fceumm-fb919fb.json");
    moved_core.insert("release", Json::String("newrelease".to_string()));
    moved_core.insert(
        "library",
        Json::String("/opt/nitropie/cores/fceumm-new_libretro.so".to_string()),
    );
    temp.write_json(
        "catalog/retroarch/cores/fceumm-newrelease.json",
        &moved_core,
    );
    temp.mutate("catalog/retroarch/aliases.json", |document| {
        let cores = field_mut(document, "cores");
        let fceumm = field_mut(cores, "fceumm");
        *field_mut(fceumm, "latest") = Json::String("newrelease".to_string());
    });
    let moved = Root::load(temp.path()).expect("root with moved alias");
    assert_eq!(
        moved
            .resolve_core("fceumm@latest")
            .expect("moved alias ref")
            .release,
        "newrelease"
    );
    assert_eq!(
        moved
            .resolve_core("fceumm@fb919fb")
            .expect("pinned explicit ref")
            .release,
        "fb919fb"
    );
}

#[test]
fn explicit_version_pin_wins_over_alias_key_collision() {
    let temp = TempRoot::from_fixture("explicit-version-alias-collision");
    let mut retroarch_122 = temp.read_json("catalog/retroarch/distributions/retroarch-1.21.0.json");
    retroarch_122.insert("release", Json::String("1.22.0".to_string()));
    temp.write_json(
        "catalog/retroarch/distributions/retroarch-1.22.0.json",
        &retroarch_122,
    );
    let mut fceumm_new = temp.read_json("catalog/retroarch/cores/fceumm-fb919fb.json");
    fceumm_new.insert("release", Json::String("newrelease".to_string()));
    fceumm_new.insert(
        "library",
        Json::String("/opt/nitropie/cores/fceumm-new_libretro.so".to_string()),
    );
    temp.write_json(
        "catalog/retroarch/cores/fceumm-newrelease.json",
        &fceumm_new,
    );
    temp.mutate("catalog/retroarch/aliases.json", |document| {
        let distributions = field_mut(document, "distributions");
        let retroarch = field_mut(distributions, "retroarch");
        let retroarch_aliases = retroarch.as_object_mut().expect("retroarch aliases");
        retroarch_aliases.insert("latest".to_string(), Json::String("1.22.0".to_string()));
        retroarch_aliases.insert("1.21.0".to_string(), Json::String("1.22.0".to_string()));
        let cores = field_mut(document, "cores");
        let fceumm = field_mut(cores, "fceumm");
        let fceumm_aliases = fceumm.as_object_mut().expect("fceumm aliases");
        fceumm_aliases.insert("latest".to_string(), Json::String("newrelease".to_string()));
        fceumm_aliases.insert(
            "fb919fb".to_string(),
            Json::String("newrelease".to_string()),
        );
    });

    let root = Root::load(temp.path()).expect("collision catalog must load");
    assert_eq!(
        root.resolve_distribution("retroarch@1.21.0")
            .expect("explicit distribution pin")
            .release,
        "1.21.0"
    );
    assert_eq!(
        root.resolve_distribution("retroarch@latest")
            .expect("moving distribution alias")
            .release,
        "1.22.0"
    );
    assert_eq!(
        root.resolve_core("fceumm@fb919fb")
            .expect("explicit core pin")
            .release,
        "fb919fb"
    );
    assert_eq!(
        root.resolve_core("fceumm@latest")
            .expect("moving core alias")
            .release,
        "newrelease"
    );
    let pinned_preset = root
        .presets
        .get("0f1e2d3c-4b5a-5c6d-8e7f-000000000001")
        .expect("fceumm preset");
    assert_eq!(
        pinned_preset.selection.get("core"),
        Some(&SelectionValue::Value("fceumm@fb919fb".to_string()))
    );
}

#[test]
fn rejects_alias_targets_that_name_another_alias() {
    let temp = TempRoot::from_fixture("alias-target-is-alias");
    temp.mutate("catalog/retroarch/aliases.json", |document| {
        let cores = field_mut(document, "cores");
        let fceumm = field_mut(cores, "fceumm");
        fceumm
            .as_object_mut()
            .expect("fceumm aliases")
            .insert("nightly".to_string(), Json::String("latest".to_string()));
    });
    let error = Root::load(temp.path()).expect_err("alias target must be an installed release");
    assert_unknown_ref(
        error,
        "catalog/retroarch/aliases.json",
        RefKind::Core,
        "fceumm@nightly",
    );
}

#[test]
fn rejects_broken_standalone_system_file_refs() {
    let temp = TempRoot::from_fixture("standalone-template-system-file-ref");
    temp.mutate("templates/nes/retroarch.json", |document| {
        let slots = array_mut(field_mut(document, "systemFiles"));
        let choices = array_mut(field_mut(&mut slots[0], "choices"));
        choices[0] = Json::String("missing-rom".to_string());
    });
    let error = Root::load(temp.path()).expect_err("broken template system-file ref must fail");
    assert_unknown_ref(
        error,
        "templates/nes/retroarch.json",
        RefKind::SystemFile,
        "missing-rom",
    );

    let temp = TempRoot::from_fixture("standalone-preset-system-file-ref");
    temp.mutate(PRESET_FCEUMM_GAMEGENIE, |document| {
        let selection = field_mut(document, "selection");
        *field_mut(selection, "systemFiles.gamegenie") = Json::String("missing-rom".to_string());
    });
    let error = Root::load(temp.path()).expect_err("broken preset system-file ref must fail");
    assert_unknown_ref(
        error,
        PRESET_FCEUMM_GAMEGENIE,
        RefKind::SystemFile,
        "missing-rom",
    );
}

#[test]
fn rejects_broken_system_index_refs() {
    let temp = TempRoot::from_fixture("system-index-template-ref");
    temp.mutate("systems/nes.json", |document| {
        array_mut(field_mut(document, "templates"))[0] =
            Json::String("missing-template".to_string());
    });
    let error = Root::load(temp.path()).expect_err("broken system template ref must fail");
    assert_unknown_ref(
        error,
        "systems/nes.json",
        RefKind::Template,
        "missing-template",
    );

    let temp = TempRoot::from_fixture("system-index-preset-ref");
    temp.mutate("systems/nes.json", |document| {
        array_mut(field_mut(document, "presets")).push(Json::String("missing-preset".to_string()));
    });
    let error = Root::load(temp.path()).expect_err("broken system preset ref must fail");
    assert_unknown_ref(error, "systems/nes.json", RefKind::Preset, "missing-preset");

    let temp = TempRoot::from_fixture("system-index-default-ref");
    temp.mutate("systems/nes.json", |document| {
        document.insert("systemDefault", Json::String("missing-default".to_string()));
    });
    let error = Root::load(temp.path()).expect_err("broken system default ref must fail");
    assert_unknown_ref(
        error,
        "systems/nes.json",
        RefKind::Preset,
        "missing-default",
    );
}

#[test]
fn rejects_broken_presentation_template_ref() {
    let temp = TempRoot::from_fixture("presentation-template-ref");
    temp.mutate("presentation/nes/retroarch.json", |document| {
        document.insert("template", Json::String("missing-template".to_string()));
    });
    let error = Root::load(temp.path()).expect_err("broken presentation template ref must fail");
    assert_unknown_ref(
        error,
        "presentation/nes/retroarch.json",
        RefKind::Template,
        "missing-template",
    );
}

#[test]
fn rejects_missing_root_directories() {
    for directory in ["catalog", "templates", "systems", "presets", "presentation"] {
        let temp = TempRoot::from_fixture(&format!("missing-directory-{}", directory));
        let removed = temp.path().join(directory);
        fs::remove_dir_all(&removed).expect("remove root directory");
        let error = Root::load(temp.path()).expect_err("missing root directory must fail");
        assert_eq!(error.code(), "missing_directory");
        assert_eq!(
            error,
            DocumentError::MissingDirectory {
                path: removed.display().to_string(),
            }
        );
    }
}

#[test]
fn rejects_unknown_schema_ids_across_all_document_types() {
    for (kind, relative) in DOCUMENT_FIXTURES {
        let temp = TempRoot::from_fixture(&format!("unknown-schema-{}", kind.schema_name()));
        temp.mutate(relative, |document| {
            document.insert("schema", Json::String("nitropod.unknown".to_string()));
        });
        let error = Root::load(temp.path()).expect_err("unknown schema id must fail");
        assert_eq!(error.code(), "unknown_schema_id");
        assert_eq!(
            error,
            DocumentError::UnknownSchemaId {
                location: relative.to_string(),
                schema: "nitropod.unknown".to_string(),
            }
        );
    }
}

#[test]
fn rejects_newer_schema_versions_across_all_document_types() {
    for (kind, relative) in DOCUMENT_FIXTURES {
        let temp = TempRoot::from_fixture(&format!("newer-version-{}", kind.schema_name()));
        temp.mutate(relative, |document| {
            document.insert("version", Json::Number(2));
        });
        let error = Root::load(temp.path()).expect_err("newer schema version must fail");
        assert_eq!(error.code(), "unsupported_schema_version");
        assert_eq!(
            error,
            DocumentError::UnsupportedSchemaVersion {
                location: relative.to_string(),
                schema: kind.schema_id().to_string(),
                version: 2,
            }
        );
    }
}

#[test]
fn rejects_duplicate_ids_across_all_document_types() {
    let cases = [
        (
            DocumentKind::RetroarchDistribution,
            "catalog/retroarch/distributions/retroarch-1.21.0.json",
            IdKind::Distribution,
            "retroarch@1.21.0",
        ),
        (
            DocumentKind::RetroarchCore,
            "catalog/retroarch/cores/fceumm-fb919fb.json",
            IdKind::Core,
            "fceumm@fb919fb",
        ),
        (
            DocumentKind::Aliases,
            "catalog/retroarch/aliases.json",
            IdKind::Alias,
            "distributions.retroarch.latest",
        ),
        (
            DocumentKind::SystemFiles,
            "catalog/system-files.json",
            IdKind::SystemFile,
            "gamegenie-rom",
        ),
        (
            DocumentKind::Tool,
            "catalog/tools/gamemode-1.8.2.json",
            IdKind::Tool,
            "gamemode@1.8.2",
        ),
        (
            DocumentKind::GenericExecutable,
            "catalog/generic/executables/mupen64plus-2.6.0.json",
            IdKind::Executable,
            "mupen64plus@2.6.0",
        ),
        (
            DocumentKind::RetroarchTemplate,
            "templates/nes/retroarch.json",
            IdKind::Template,
            "nes-retroarch",
        ),
        (
            DocumentKind::GenericTemplate,
            "templates/n64/mupen64plus-standalone.json",
            IdKind::Template,
            "n64-mupen64plus-standalone",
        ),
        (
            DocumentKind::System,
            "systems/nes.json",
            IdKind::System,
            "nes",
        ),
        (
            DocumentKind::Preset,
            PRESET_FCEUMM_GAMEGENIE,
            IdKind::Preset,
            "0f1e2d3c-4b5a-5c6d-8e7f-000000000002",
        ),
        (
            DocumentKind::Presentation,
            "presentation/nes/retroarch.json",
            IdKind::Presentation,
            "nes-retroarch",
        ),
    ];
    for (kind, relative, id_kind, id) in cases {
        let temp = TempRoot::from_fixture(&format!("duplicate-{}", kind.schema_name()));
        let duplicate = sibling_duplicate(relative);
        let document = temp.read_json(relative);
        temp.write_json(&duplicate, &document);
        let error = Root::load(temp.path()).expect_err("duplicate id must fail");
        assert_eq!(error.code(), "duplicate_id", "{}: {}", relative, error);
        assert_eq!(
            error,
            DocumentError::DuplicateId {
                location: duplicate,
                kind: id_kind,
                id: id.to_string(),
            }
        );
    }
}

#[test]
fn rejects_broken_distribution_and_core_refs() {
    let temp = TempRoot::from_fixture("broken-distribution-ref");
    temp.mutate("templates/nes/retroarch.json", |document| {
        let distribution = field_mut(document, "distribution");
        array_mut(field_mut(distribution, "choices"))[0] =
            Json::String("retroarch@9.9.9".to_string());
        *field_mut(distribution, "default") = Json::String("retroarch@9.9.9".to_string());
    });
    let error = Root::load(temp.path()).expect_err("broken distribution ref must fail");
    assert_unknown_ref(
        error,
        "templates/nes/retroarch.json",
        RefKind::Distribution,
        "retroarch@9.9.9",
    );

    let temp = TempRoot::from_fixture("broken-core-ref");
    temp.mutate("templates/nes/retroarch.json", |document| {
        let cores = field_mut(document, "cores");
        array_mut(field_mut(cores, "choices"))[0] = Json::String("fceumm@9.9.9".to_string());
        *field_mut(cores, "default") = Json::String("fceumm@9.9.9".to_string());
    });
    let error = Root::load(temp.path()).expect_err("broken core ref must fail");
    assert_unknown_ref(
        error,
        "templates/nes/retroarch.json",
        RefKind::Core,
        "fceumm@9.9.9",
    );

    let temp = TempRoot::from_fixture("missing-distribution-leaf");
    remove_fixture_file(
        &temp,
        "catalog/retroarch/distributions/retroarch-1.21.0.json",
    );
    let error = Root::load(temp.path()).expect_err("missing distribution leaf must fail");
    assert_unknown_ref(
        error,
        "catalog/retroarch/aliases.json",
        RefKind::Distribution,
        "retroarch@latest",
    );

    let temp = TempRoot::from_fixture("missing-core-leaf");
    remove_fixture_file(&temp, "catalog/retroarch/cores/nestopia-1.40.json");
    let error = Root::load(temp.path()).expect_err("missing core leaf must fail");
    assert_unknown_ref(
        error,
        "catalog/retroarch/aliases.json",
        RefKind::Core,
        "nestopia@latest",
    );
}

#[test]
fn rejects_broken_and_missing_alias_targets() {
    let temp = TempRoot::from_fixture("broken-alias-target");
    temp.mutate("catalog/retroarch/aliases.json", |document| {
        let cores = field_mut(document, "cores");
        let dosbox = field_mut(cores, "dosbox-pure");
        *field_mut(dosbox, "latest") = Json::String("9.9.9".to_string());
    });
    let error = Root::load(temp.path()).expect_err("broken alias target must fail");
    assert_unknown_ref(
        error,
        "catalog/retroarch/aliases.json",
        RefKind::Core,
        "dosbox-pure@latest",
    );

    let temp = TempRoot::from_fixture("unknown-alias-selector");
    temp.mutate("templates/nes/retroarch.json", |document| {
        let cores = field_mut(document, "cores");
        array_mut(field_mut(cores, "choices"))[0] = Json::String("fceumm@nightly".to_string());
        *field_mut(cores, "default") = Json::String("fceumm@nightly".to_string());
    });
    let error = Root::load(temp.path()).expect_err("unknown alias selector must fail");
    assert_unknown_ref(
        error,
        "templates/nes/retroarch.json",
        RefKind::Core,
        "fceumm@nightly",
    );

    let temp = TempRoot::from_fixture("alias-cycle");
    temp.mutate("catalog/retroarch/aliases.json", |document| {
        let cores = field_mut(document, "cores");
        let fceumm = field_mut(cores, "fceumm");
        *field_mut(fceumm, "latest") = Json::String("dev".to_string());
        fceumm
            .as_object_mut()
            .expect("fceumm alias map")
            .insert("dev".to_string(), Json::String("latest".to_string()));
    });
    let error = Root::load(temp.path()).expect_err("alias cycle must fail");
    assert_unknown_ref(
        error,
        "catalog/retroarch/aliases.json",
        RefKind::Core,
        "fceumm@dev",
    );
}

#[test]
fn validates_system_file_refs_and_soft_requires_tool_refs() {
    let temp = TempRoot::from_fixture("broken-system-file-ref");
    temp.mutate("templates/nes/retroarch.json", |document| {
        let slots = array_mut(field_mut(document, "systemFiles"));
        let choices = array_mut(field_mut(&mut slots[0], "choices"));
        choices[0] = Json::String("missing-rom".to_string());
    });
    let error = Root::load(temp.path()).expect_err("broken system-file ref must fail");
    assert_unknown_ref(
        error,
        "templates/nes/retroarch.json",
        RefKind::SystemFile,
        "missing-rom",
    );

    let temp = TempRoot::from_fixture("broken-preset-system-file-ref");
    temp.mutate(PRESET_FCEUMM_GAMEGENIE, |document| {
        let selection = field_mut(document, "selection");
        *field_mut(selection, "systemFiles.gamegenie") = Json::String("missing-rom".to_string());
    });
    let error = Root::load(temp.path()).expect_err("broken preset system-file ref must fail");
    assert_unknown_ref(
        error,
        PRESET_FCEUMM_GAMEGENIE,
        RefKind::SystemFile,
        "missing-rom",
    );

    let temp = TempRoot::from_fixture("missing-system-file-leaf");
    temp.mutate("catalog/system-files.json", |document| {
        let files = array_mut(field_mut(document, "files"));
        files.remove(0);
    });
    let error = Root::load(temp.path()).expect_err("missing system-file leaf must fail");
    assert_unknown_ref(
        error,
        "templates/nes/retroarch.json",
        RefKind::SystemFile,
        "gamegenie-rom",
    );

    let temp = TempRoot::from_fixture("broken-tool-ref");
    temp.mutate("templates/n64/mupen64plus-standalone.json", |document| {
        let rules = array_mut(field_mut(document, "rules"));
        let requires = field_mut(&mut rules[0], "requires");
        *field_mut(requires, "tool") = Json::String("gamemode@9.9.9".to_string());
        let options = field_mut(document, "options");
        let gamemode = field_mut(options, "gamemode");
        let apply = field_mut(gamemode, "apply");
        let actions = array_mut(field_mut(apply, "on"));
        *field_mut(&mut actions[0], "tool") = Json::String("gamemode@9.9.9".to_string());
    });
    let root = Root::load(temp.path()).expect("requires-tool ref is a soft reference");
    assert!(root.resolve_tool("gamemode@9.9.9").is_err());

    let temp = TempRoot::from_fixture("malformed-tool-ref-syntax");
    temp.mutate("templates/n64/mupen64plus-standalone.json", |document| {
        let rules = array_mut(field_mut(document, "rules"));
        let requires = field_mut(&mut rules[0], "requires");
        *field_mut(requires, "tool") = Json::String("gamemode".to_string());
    });
    let error = Root::load(temp.path()).expect_err("malformed requires-tool ref syntax must fail");
    assert_eq!(error.code(), "invalid_document");

    let temp = TempRoot::from_fixture("missing-tool-leaf");
    remove_fixture_file(&temp, "catalog/tools/gamemode-1.8.2.json");
    temp.mutate("catalog/retroarch/aliases.json", |document| {
        let tools = field_mut(document, "tools");
        tools
            .as_object_mut()
            .expect("tool aliases")
            .remove("gamemode");
    });
    let root = Root::load(temp.path()).expect("root without optional tool must load");
    assert!(root.tools.is_empty());
    assert!(root.resolve_tool("gamemode@latest").is_err());
}

#[test]
fn rejects_broken_and_missing_executable_refs() {
    let temp = TempRoot::from_fixture("broken-executable-ref");
    temp.mutate("templates/n64/mupen64plus-standalone.json", |document| {
        let executable = field_mut(document, "executable");
        array_mut(field_mut(executable, "choices"))[0] =
            Json::String("mupen64plus@9.9.9".to_string());
        *field_mut(executable, "default") = Json::String("mupen64plus@9.9.9".to_string());
    });
    let error = Root::load(temp.path()).expect_err("broken executable ref must fail");
    assert_unknown_ref(
        error,
        "templates/n64/mupen64plus-standalone.json",
        RefKind::Executable,
        "mupen64plus@9.9.9",
    );

    let temp = TempRoot::from_fixture("missing-executable-leaf");
    remove_fixture_file(&temp, "catalog/generic/executables/mupen64plus-2.6.0.json");
    let error = Root::load(temp.path()).expect_err("missing executable leaf must fail");
    assert_unknown_ref(
        error,
        "catalog/retroarch/aliases.json",
        RefKind::Executable,
        "mupen64plus@latest",
    );
}

#[test]
fn rejects_broken_and_missing_template_and_preset_refs() {
    let temp = TempRoot::from_fixture("broken-preset-template-ref");
    temp.mutate(PRESET_FCEUMM_GAMEGENIE, |document| {
        document.insert("template", Json::String("missing-template".to_string()));
    });
    let error = Root::load(temp.path()).expect_err("broken preset template ref must fail");
    assert_unknown_ref(
        error,
        PRESET_FCEUMM_GAMEGENIE,
        RefKind::Template,
        "missing-template",
    );

    let temp = TempRoot::from_fixture("broken-system-template-ref");
    temp.mutate("systems/nes.json", |document| {
        array_mut(field_mut(document, "templates"))[0] =
            Json::String("missing-template".to_string());
    });
    let error = Root::load(temp.path()).expect_err("broken system template ref must fail");
    assert_unknown_ref(
        error,
        "systems/nes.json",
        RefKind::Template,
        "missing-template",
    );

    let temp = TempRoot::from_fixture("broken-presentation-template-ref");
    temp.mutate("presentation/nes/retroarch.json", |document| {
        document.insert("template", Json::String("missing-template".to_string()));
    });
    let error = Root::load(temp.path()).expect_err("broken presentation template ref must fail");
    assert_unknown_ref(
        error,
        "presentation/nes/retroarch.json",
        RefKind::Template,
        "missing-template",
    );

    let temp = TempRoot::from_fixture("broken-system-preset-ref");
    temp.mutate("systems/nes.json", |document| {
        array_mut(field_mut(document, "presets"))[0] = Json::String("missing-preset".to_string());
    });
    let error = Root::load(temp.path()).expect_err("broken system preset ref must fail");
    assert_unknown_ref(error, "systems/nes.json", RefKind::Preset, "missing-preset");

    let temp = TempRoot::from_fixture("broken-system-default-ref");
    temp.mutate("systems/nes.json", |document| {
        document.insert("systemDefault", Json::String("missing-default".to_string()));
    });
    let error = Root::load(temp.path()).expect_err("broken system default ref must fail");
    assert_unknown_ref(
        error,
        "systems/nes.json",
        RefKind::Preset,
        "missing-default",
    );

    let temp = TempRoot::from_fixture("missing-template-leaf");
    remove_fixture_file(&temp, "templates/nes/retroarch.json");
    let error = Root::load(temp.path()).expect_err("missing template leaf must fail");
    assert_unknown_ref(error, PRESET_FCEUMM, RefKind::Template, "nes-retroarch");

    let temp = TempRoot::from_fixture("missing-preset-leaf");
    remove_fixture_file(&temp, PRESET_FCEUMM);
    let error = Root::load(temp.path()).expect_err("missing preset leaf must fail");
    assert_unknown_ref(
        error,
        "systems/nes.json",
        RefKind::Preset,
        "0f1e2d3c-4b5a-5c6d-8e7f-000000000001",
    );
}

#[test]
fn preset_roundtrip_keeps_sparse_path_selection_and_template_id_only() {
    let root = load_fixture();
    let preset = root
        .presets
        .get("0f1e2d3c-4b5a-5c6d-8e7f-000000000002")
        .expect("fceumm-gamegenie preset");
    assert_eq!(preset.uuid, "0f1e2d3c-4b5a-5c6d-8e7f-000000000002");
    assert_eq!(preset.name, "fceumm-gamegenie");
    assert_eq!(preset.origin, PresetOrigin::Device);
    assert_eq!(preset.template, "nes-retroarch");
    assert!(!preset.template.contains('@'));
    assert_eq!(preset.selection.len(), 2);
    assert_eq!(
        preset.selection.get("coreOptions.fceumm.fceumm_game_genie"),
        Some(&SelectionValue::Value("enabled".to_string()))
    );
    assert_eq!(
        preset.selection.get("systemFiles.gamegenie"),
        Some(&SelectionValue::Value("gamegenie-rom".to_string()))
    );
    assert!(!preset.selection.contains_key("config.video_threaded"));
    assert!(!preset.selection.contains_key("core"));

    let original = fixture_json(PRESET_FCEUMM_GAMEGENIE);
    let roundtripped = preset.to_json();
    schema::validate_schema(PRESET_SCHEMA_ID, &roundtripped)
        .expect("roundtripped preset must match schema");
    assert_eq!(roundtripped, original);
    let serialized = roundtripped.as_object().expect("preset object");
    assert_eq!(
        serialized.get("template").and_then(Json::as_str),
        Some("nes-retroarch")
    );
    assert!(!serialized.contains_key("templateVersion"));
    let selection = serialized
        .get("selection")
        .and_then(Json::as_object)
        .expect("selection object");
    assert_eq!(
        selection.keys().map(String::as_str).collect::<Vec<_>>(),
        vec![
            "coreOptions.fceumm.fceumm_game_genie",
            "systemFiles.gamegenie"
        ]
    );
    assert_eq!(
        Preset::from_json(&roundtripped).expect("parse back"),
        *preset
    );

    let user_text = r#"{
      "schema": "nitropod.preset",
      "version": 1,
      "uuid": "11111111-2222-5333-8444-555555555555",
      "name": "custom",
      "origin": "user",
      "template": "nes-retroarch",
      "selection": {
        "systemFiles.gamegenie": null,
        "config.video_threaded": "true"
      }
    }"#;
    let user_original = parse(user_text).expect("user preset JSON");
    let user_preset = Preset::from_json(&user_original).expect("user preset");
    assert_eq!(user_preset.origin, PresetOrigin::User);
    assert_eq!(user_preset.aliases, None);
    assert_eq!(
        user_preset.selection.get("systemFiles.gamegenie"),
        Some(&SelectionValue::Null)
    );
    assert_eq!(
        user_preset.selection.get("config.video_threaded"),
        Some(&SelectionValue::Value("true".to_string()))
    );
    assert!(!user_preset.selection.contains_key("core"));
    let user_roundtripped = user_preset.to_json();
    assert_eq!(user_roundtripped, user_original);
    assert!(user_roundtripped.get("aliases").is_none());
    schema::validate_schema(PRESET_SCHEMA_ID, &user_roundtripped)
        .expect("roundtripped user preset must match schema");

    let mut reference_template = user_original.clone();
    reference_template.insert("template", Json::String("nes-retroarch@1.0.0".to_string()));
    let error = Preset::from_json(&reference_template).expect_err("template must be id only");
    assert_eq!(error.code(), "invalid_document");
    assert_eq!(
        error,
        DocumentError::InvalidDocument {
            location: "<json>".to_string(),
            schema: PRESET_SCHEMA_ID.to_string(),
            message: "preset template \"nes-retroarch@1.0.0\" must be an id only, not a ref"
                .to_string(),
        }
    );

    let mut null_core = user_original;
    let selection = field_mut(&mut null_core, "selection");
    selection
        .as_object_mut()
        .expect("selection object")
        .insert("core".to_string(), Json::Null);
    let temp = TempRoot::from_fixture("null-core-selection");
    temp.write_json(PRESET_FCEUMM_GAMEGENIE, &null_core);
    let error = Root::load(temp.path()).expect_err("null non-system-file selection must fail");
    assert_eq!(error.code(), "invalid_document");
    assert_eq!(
        error,
        DocumentError::InvalidDocument {
            location: PRESET_FCEUMM_GAMEGENIE.to_string(),
            schema: PRESET_SCHEMA_ID.to_string(),
            message: "selection value null is only allowed for systemFiles paths, not \"core\""
                .to_string(),
        }
    );
}

#[test]
fn retroarch_distribution_config_placement_schema_and_parser_agree() {
    let original = fixture_json("catalog/retroarch/distributions/retroarch-1.21.0.json");
    let parsed = RetroarchDistribution::from_json(&original).expect("absent placement");
    assert_eq!(parsed.config_placement, None);

    let mut empty = original.clone();
    empty.insert(
        "configPlacement",
        parse(r#"{"postIncludeKeys":[]}"#).expect("empty placement"),
    );
    schema::validate_schema(RETROARCH_DISTRIBUTION_SCHEMA_ID, &empty)
        .expect("empty placement schema");
    assert_eq!(
        RetroarchDistribution::from_json(&empty)
            .expect("empty placement parse")
            .config_placement,
        Some(ConfigPlacement {
            post_include_keys: Vec::new(),
        })
    );

    let mut populated = original.clone();
    populated.insert(
        "configPlacement",
        parse(r#"{"postIncludeKeys":["savefile_directory","savestate_directory"]}"#)
            .expect("populated placement"),
    );
    schema::validate_schema(RETROARCH_DISTRIBUTION_SCHEMA_ID, &populated)
        .expect("populated placement schema");
    assert_eq!(
        RetroarchDistribution::from_json(&populated)
            .expect("populated placement parse")
            .config_placement,
        Some(ConfigPlacement {
            post_include_keys: vec![
                "savefile_directory".to_string(),
                "savestate_directory".to_string(),
            ],
        })
    );

    let mut missing = original.clone();
    missing.insert("configPlacement", Json::Object(Default::default()));
    assert!(schema::validate_schema(RETROARCH_DISTRIBUTION_SCHEMA_ID, &missing).is_err());
    assert!(RetroarchDistribution::from_json(&missing).is_err());

    let mut unknown = original.clone();
    unknown.insert(
        "configPlacement",
        parse(r#"{"postIncludeKeys":[],"unknown":true}"#).expect("unknown member placement"),
    );
    assert!(schema::validate_schema(RETROARCH_DISTRIBUTION_SCHEMA_ID, &unknown).is_err());
    assert!(RetroarchDistribution::from_json(&unknown).is_err());

    let mut empty_key = original.clone();
    empty_key.insert(
        "configPlacement",
        parse(r#"{"postIncludeKeys":[""]}"#).expect("empty key placement"),
    );
    assert!(schema::validate_schema(RETROARCH_DISTRIBUTION_SCHEMA_ID, &empty_key).is_err());
    assert!(RetroarchDistribution::from_json(&empty_key).is_err());

    for invalid_key in ["   ", "bad=key", "bad\nkey"] {
        let mut document = original.clone();
        let mut placement = Json::object();
        placement.insert(
            "postIncludeKeys",
            Json::Array(vec![Json::String(invalid_key.to_string())]),
        );
        document.insert("configPlacement", placement);
        let error = RetroarchDistribution::from_json(&document).expect_err("invalid config key");
        assert_eq!(error.code(), "invalid_document", "key {:?}", invalid_key);
    }

    let mut duplicate = original.clone();
    duplicate.insert(
        "configPlacement",
        parse(r#"{"postIncludeKeys":["savefile_directory","savefile_directory"]}"#)
            .expect("duplicate placement"),
    );
    schema::validate_schema(RETROARCH_DISTRIBUTION_SCHEMA_ID, &duplicate)
        .expect("schema engine has no uniqueItems");
    let error = RetroarchDistribution::from_json(&duplicate).expect_err("duplicate config key");
    assert_eq!(error.code(), "duplicate_id");
}

#[test]
fn retroarch_template_launch_stdin_schema_and_parser_agree() {
    let original = fixture_json("templates/nes/retroarch.json");
    let parsed = RetroarchTemplate::from_json(&original).expect("absent launch");
    assert_eq!(parsed.launch_stdin, StdinPolicy::Inherit);

    for (value, expected) in [
        (r#"{"stdin":"inherit"}"#, StdinPolicy::Inherit),
        (r#"{"stdin":"null"}"#, StdinPolicy::Null),
    ] {
        let mut document = original.clone();
        document.insert("launch", parse(value).expect("launch policy"));
        schema::validate_schema(RETROARCH_TEMPLATE_SCHEMA_ID, &document)
            .expect("valid launch schema");
        assert_eq!(
            RetroarchTemplate::from_json(&document)
                .expect("valid launch parse")
                .launch_stdin,
            expected
        );
    }

    for invalid in [
        Json::Object(Default::default()),
        parse(r#"{"stdin":"discard"}"#).expect("unknown stdin policy"),
        parse(r#"{"stdin":"inherit","unknown":true}"#).expect("unknown launch member"),
        parse(r#"{"stdin":null}"#).expect("null stdin value"),
        Json::Null,
    ] {
        let mut document = original.clone();
        document.insert("launch", invalid);
        assert!(
            schema::validate_schema(RETROARCH_TEMPLATE_SCHEMA_ID, &document).is_err(),
            "schema accepted malformed launch"
        );
        let error = RetroarchTemplate::from_json(&document).expect_err("malformed launch");
        assert_eq!(error.code(), "invalid_document");
    }

    let generic = fixture_json("templates/n64/mupen64plus-standalone.json");
    schema::validate_schema(GENERIC_TEMPLATE_SCHEMA_ID, &generic)
        .expect("generic template schema unaffected");
    assert_eq!(
        GenericTemplate::from_json(&generic)
            .expect("generic template parse")
            .id,
        "n64-mupen64plus-standalone"
    );
    let mut generic_with_launch = generic;
    generic_with_launch.insert(
        "launch",
        parse(r#"{"stdin":"null"}"#).expect("generic launch policy"),
    );
    assert!(schema::validate_schema(GENERIC_TEMPLATE_SCHEMA_ID, &generic_with_launch).is_err());
    assert!(GenericTemplate::from_json(&generic_with_launch).is_err());
}

#[test]
fn retroarch_core_engine_and_flavors_schema_round_trip_and_merge() {
    let original = fixture_json("catalog/retroarch/cores/fceumm-fb919fb.json");
    let base = RetroarchCore::from_json(&original).expect("existing core fixture parses");
    assert_eq!(base.engine, None);
    assert_eq!(base.flavors, None);
    assert_eq!(base.to_json().get("engine"), None);
    assert_eq!(base.to_json().get("flavors"), None);
    assert_eq!(base.to_json(), original);

    let mut engine_only = original.clone();
    engine_only.insert("engine", Json::String("prboom".to_string()));
    schema::validate_schema(RETROARCH_CORE_SCHEMA_ID, &engine_only).expect("engine only valid");
    let parsed_engine = RetroarchCore::from_json(&engine_only).expect("parse engine only");
    assert_eq!(parsed_engine.engine.as_deref(), Some("prboom"));
    assert_eq!(parsed_engine.flavors, None);
    assert_eq!(parsed_engine.to_json(), engine_only);

    let mut full = original.clone();
    full.insert("engine", Json::String("vice".to_string()));
    full.insert(
        "flavors",
        parse(
            r#"{
              "x64": {"library": "/opt/cores/vice-x64/vice_x64_libretro.so"},
              "xvic": {"library": "/opt/cores/vice-xvic/vice_xvic_libretro.so", "libretroDirectory": "/opt/cores/vice-xvic"}
            }"#,
        )
        .expect("flavors json"),
    );
    schema::validate_schema(RETROARCH_CORE_SCHEMA_ID, &full).expect("full core valid");
    let parsed_full = RetroarchCore::from_json(&full).expect("parse full core");
    assert_eq!(parsed_full.engine.as_deref(), Some("vice"));
    let flavors = parsed_full.flavors.as_ref().expect("flavors present");
    assert_eq!(flavors.len(), 2);
    assert_eq!(
        flavors.get("x64"),
        Some(&CoreFlavor {
            library: "/opt/cores/vice-x64/vice_x64_libretro.so".to_string(),
            libretro_directory: None,
        })
    );
    assert_eq!(
        flavors.get("xvic"),
        Some(&CoreFlavor {
            library: "/opt/cores/vice-xvic/vice_xvic_libretro.so".to_string(),
            libretro_directory: Some("/opt/cores/vice-xvic".to_string()),
        })
    );
    assert_eq!(parsed_full.to_json(), full);

    let mut flavors_only = original.clone();
    flavors_only.insert(
        "flavors",
        parse(r#"{"x64": {"library": "/opt/cores/vice-x64/vice_x64_libretro.so"}}"#)
            .expect("flavors json"),
    );
    schema::validate_schema(RETROARCH_CORE_SCHEMA_ID, &flavors_only).expect("flavors only valid");
    assert_eq!(
        RetroarchCore::from_json(&flavors_only)
            .expect("parse flavors only")
            .to_json(),
        flavors_only
    );

    let invalid_engine = [Json::String(String::new()), Json::Number(1), Json::Null];
    for value in invalid_engine {
        let mut doc = original.clone();
        doc.insert("engine", value);
        assert!(schema::validate_schema(RETROARCH_CORE_SCHEMA_ID, &doc).is_err());
        assert_eq!(
            RetroarchCore::from_json(&doc)
                .expect_err("bad engine")
                .code(),
            "invalid_document"
        );
    }

    let invalid_flavors = [
        r#"[]"#,
        r#""bad""#,
        r#"{"": {"library": "/opt/a.so"}}"#,
        r#"{"x64": {}}"#,
        r#"{"x64": {"library": ""}}"#,
        r#"{"x64": {"library": "/opt/a.so", "libretroDirectory": ""}}"#,
        r#"{"x64": {"library": "/opt/a.so", "extra": true}}"#,
        r#"{"x64": "not-an-object"}"#,
    ];
    for text in invalid_flavors {
        let mut doc = original.clone();
        doc.insert("flavors", parse(text).expect("json"));
        assert!(
            schema::validate_schema(RETROARCH_CORE_SCHEMA_ID, &doc).is_err(),
            "schema accepted flavors {}",
            text
        );
        assert_eq!(
            RetroarchCore::from_json(&doc)
                .expect_err("bad flavors")
                .code(),
            "invalid_document",
            "flavors: {}",
            text
        );
    }

    let spec = parse(
        r#"{
          "name": "vice",
          "release": "1.0",
          "metadata": {"displayName": "VICE"},
          "library": "/opt/cores/vice-x64/vice_x64_libretro.so",
          "engine": "vice",
          "flavors": {
            "x64": {"library": "/opt/cores/vice-x64/vice_x64_libretro.so"},
            "xvic": {"library": "/opt/cores/vice-xvic/vice_xvic_libretro.so", "libretroDirectory": "/opt/cores/vice-xvic"}
          },
          "supportedExtensions": ["pak", "game"]
        }"#,
    )
    .expect("spec json");
    let probe = parse(
        r#"{
          "schema": "nitropod.retroarch.core-options",
          "version": 1,
          "metadata": {"extraction": "probe", "callback": "none", "phase": "none"},
          "categories": [],
          "options": []
        }"#,
    )
    .expect("probe json");
    let merged = nitropod::merge_core(&spec, std::slice::from_ref(&probe))
        .expect("merge preserves engine/flavors");
    assert_eq!(
        merged.get("engine"),
        Some(&Json::String("vice".to_string()))
    );
    assert_eq!(merged.get("flavors"), spec.get("flavors"));
}

const MALFORMED_PATH_CASES: [(&str, &str); 9] = [
    (
        "config.",
        "invalid selection path \"config.\": expected config.<key>",
    ),
    (
        "config.a.b",
        "invalid selection path \"config.a.b\": expected config.<key>",
    ),
    (
        "coreOptions.fceumm",
        "invalid selection path \"coreOptions.fceumm\": expected coreOptions.<core>.<key>",
    ),
    (
        "coreOptions.a.b.c",
        "invalid selection path \"coreOptions.a.b.c\": expected coreOptions.<core>.<key>",
    ),
    (
        "coreOptions..key",
        "invalid selection path \"coreOptions..key\": expected coreOptions.<core>.<key>",
    ),
    (
        "systemFiles.",
        "invalid selection path \"systemFiles.\": expected systemFiles.<slot>",
    ),
    (
        "options.",
        "invalid selection path \"options.\": expected options.<name>",
    ),
    (
        "distribution.extra",
        "unknown selection path \"distribution.extra\"",
    ),
    ("bogus", "unknown selection path \"bogus\""),
];

#[test]
fn rejects_malformed_preset_selection_paths_with_stable_messages() {
    for (path, message) in MALFORMED_PATH_CASES {
        let mut preset = fixture_json(PRESET_FCEUMM);
        let mut selection = BTreeMap::new();
        selection.insert(path.to_string(), Json::String("value".to_string()));
        *field_mut(&mut preset, "selection") = Json::Object(selection);
        assert_eq!(
            Preset::from_json(&preset).expect_err("malformed path must fail"),
            DocumentError::InvalidDocument {
                location: "<json>".to_string(),
                schema: PRESET_SCHEMA_ID.to_string(),
                message: message.to_string(),
            },
            "path {}",
            path
        );
    }
}

#[test]
fn rejects_malformed_rule_condition_paths_with_stable_messages() {
    for (path, message) in MALFORMED_PATH_CASES {
        let mut template = fixture_json("templates/nes/retroarch.json");
        let rule = &mut array_mut(field_mut(&mut template, "rules"))[0];
        *field_mut(field_mut(rule, "if"), "path") = Json::String(path.to_string());
        assert_eq!(
            RetroarchTemplate::from_json(&template).expect_err("malformed path must fail"),
            DocumentError::InvalidDocument {
                location: "<json>".to_string(),
                schema: RETROARCH_TEMPLATE_SCHEMA_ID.to_string(),
                message: format!("invalid condition path: {}", message),
            },
            "path {}",
            path
        );
    }
}

const SCHEMA_FILES: [(&str, &str, &str); 19] = [
    ("options", "nitropod.options", "schemas/options.schema.json"),
    ("presets", "nitropod.presets", "schemas/presets.schema.json"),
    (
        "validate-result",
        "nitropod.validate-result",
        "schemas/validate-result.schema.json",
    ),
    ("error", "nitropod.error", "schemas/error.schema.json"),
    ("aliases", "nitropod.aliases", "schemas/aliases.schema.json"),
    (
        "system-files",
        "nitropod.system-files",
        "schemas/system-files.schema.json",
    ),
    ("tool", "nitropod.tool", "schemas/tool.schema.json"),
    ("system", "nitropod.system", "schemas/system.schema.json"),
    ("preset", "nitropod.preset", "schemas/preset.schema.json"),
    (
        "presentation",
        "nitropod.presentation",
        "schemas/presentation.schema.json",
    ),
    ("game", "nitropod.game", "schemas/game.schema.json"),
    (
        "retroarch-distribution",
        "nitropod.retroarch.distribution",
        "schemas/plugins/retroarch/distribution.schema.json",
    ),
    (
        "retroarch-core",
        "nitropod.retroarch.core",
        "schemas/plugins/retroarch/core.schema.json",
    ),
    (
        "retroarch-core-options",
        "nitropod.retroarch.core-options",
        "schemas/plugins/retroarch/core-options.schema.json",
    ),
    (
        "retroarch-template",
        "nitropod.retroarch.template",
        "schemas/plugins/retroarch/template.schema.json",
    ),
    (
        "generic-executable",
        "nitropod.generic.executable",
        "schemas/plugins/generic/executable.schema.json",
    ),
    (
        "generic-template",
        "nitropod.generic.template",
        "schemas/plugins/generic/template.schema.json",
    ),
    (
        "yquake2-template",
        "nitropod.yquake2.template",
        "schemas/plugins/yquake2/template.schema.json",
    ),
    (
        "ioquake3-template",
        "nitropod.ioquake3.template",
        "schemas/plugins/ioquake3/template.schema.json",
    ),
];

#[test]
fn schema_names_resolve_to_the_shipped_schema_files() {
    for (name, id, file) in SCHEMA_FILES {
        let expected = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(file))
            .unwrap_or_else(|error| panic!("read {}: {}", file, error));
        assert_eq!(schema::schema_text(name).expect(name), expected, "{}", name);
        assert_eq!(schema::schema_text(id).expect(id), expected, "{}", id);
    }
    assert_eq!(
        schema::schema_text("retroarch-nope"),
        Err("unknown schema name \"retroarch-nope\"".to_string())
    );
    assert_eq!(
        schema::validate_schema("nitropod.nope", &Json::Null),
        Err("unknown schema name \"nitropod.nope\"".to_string())
    );
}
