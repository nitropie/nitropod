use super::retroarch::cores::{
    RetroarchCoreSpecialization, RetroarchSpecializationContext, RetroarchSpecializationOutput,
    RetroarchSpecializationRegistry,
};
use super::retroarch::{compose_retroarch_with_registry, RetroarchTemplate};
use crate::evaluation::evaluate;
use crate::game::{load_game_manifest, GameManifest};
use crate::json::parse;
use crate::json::Json;
use crate::plugin::{EffectiveConfig, HandlerError, LaunchFile, LaunchLink};
use crate::plugins::TemplateRef;
use crate::root::Root;

use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

struct ScratchDir(PathBuf);

impl ScratchDir {
    fn from_fixture(label: &str) -> Self {
        let sequence = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "nitropod-spec-test-{}-{}-{}",
            label,
            std::process::id(),
            sequence
        ));
        fs::create_dir_all(&path).expect("create scratch dir");
        let fixture_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/root");
        copy_dir(&fixture_root, &path);
        let base_cfg = path.join("base-retroarch.cfg");
        fs::copy(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/retroarch/base-retroarch.cfg"),
            &base_cfg,
        )
        .expect("copy base config");
        let dist_path = path.join("catalog/retroarch/distributions/retroarch-1.21.0.json");
        let mut dist = parse(&fs::read_to_string(&dist_path).expect("read dist")).expect("json");
        dist.insert(
            "baseConfig",
            Json::String(base_cfg.to_string_lossy().into_owned()),
        );
        fs::write(&dist_path, dist.to_pretty_string()).expect("write dist");
        ScratchDir(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn copy_dir(source: &Path, target: &Path) {
    fs::create_dir_all(target).expect("create target dir");
    for entry in fs::read_dir(source).expect("read source dir") {
        let entry = entry.expect("dir entry");
        let path = entry.path();
        let dest = target.join(entry.file_name());
        if path.is_dir() {
            copy_dir(&path, &dest);
        } else {
            fs::copy(&path, &dest).expect("copy file");
        }
    }
}

struct RecordedCall {
    core_name: String,
    engine_config: Json,
    manifest_dir: PathBuf,
    launch_dir: PathBuf,
}

struct RecordingSpecialization {
    engine_id: &'static str,
    calls: RefCell<Vec<RecordedCall>>,
    output: RetroarchSpecializationOutput,
}

impl RetroarchCoreSpecialization for RecordingSpecialization {
    fn engine_id(&self) -> &'static str {
        self.engine_id
    }

    fn apply(
        &self,
        ctx: &RetroarchSpecializationContext<'_>,
        plan: &mut RetroarchSpecializationOutput,
    ) -> Result<(), HandlerError> {
        self.calls.borrow_mut().push(RecordedCall {
            core_name: ctx.core.name.clone(),
            engine_config: ctx.engine_config.clone(),
            manifest_dir: ctx.manifest_dir.to_path_buf(),
            launch_dir: ctx.launch_dir.to_path_buf(),
        });
        *plan = self.output.clone();
        Ok(())
    }
}

fn load_nes_context(scratch: &ScratchDir) -> (Root, RetroarchTemplate, EffectiveConfig) {
    let root = Root::load(scratch.path()).expect("load root");
    let preset_id = "0f1e2d3c-4b5a-5c6d-8e7f-000000000001";
    let preset = root.presets.get(preset_id).expect("nes preset");
    let evaluation = evaluate(&root, "nes", preset).expect("evaluate preset");
    let template = match root.template("nes-retroarch").expect("nes template") {
        TemplateRef::Retroarch(template) => template.clone(),
        _ => panic!("expected retroarch template"),
    };
    (root, template, evaluation.config)
}

fn set_core_engine(scratch: &ScratchDir, engine: &str) {
    let core_path = scratch
        .path()
        .join("catalog/retroarch/cores/fceumm-fb919fb.json");
    let mut core = parse(&fs::read_to_string(&core_path).expect("read core")).expect("parse core");
    core.insert("engine", Json::String(engine.to_string()));
    fs::write(&core_path, core.to_pretty_string()).expect("write core");
}

#[test]
fn specialization_invoked_without_game_manifest_receives_empty_object() {
    let scratch = ScratchDir::from_fixture("plain");
    set_core_engine(&scratch, "custom-engine");
    let (root, template, effective) = load_nes_context(&scratch);
    let content = scratch.path().join("roms/nes/game.nes");
    let launch_dir = scratch.path().join("launch");
    let game = GameManifest::plain(&content);

    let spec = RecordingSpecialization {
        engine_id: "custom-engine",
        calls: RefCell::new(Vec::new()),
        output: RetroarchSpecializationOutput {
            library_override: Some("/opt/cores/custom_flavor.so".to_string()),
            libretro_directory_override: Some("/opt/cores".to_string()),
            files: vec![LaunchFile {
                path: launch_dir.join("system/engine.cfg"),
                content: b"mode=1\n".to_vec(),
                mode: Some(0o644),
            }],
            links: vec![LaunchLink {
                path: launch_dir.join("system/extra.bin"),
                catalog_path: PathBuf::from("/opt/data/extra.bin"),
            }],
            retroarch_keys: vec![("video_smooth".to_string(), "true".to_string())],
            ensure_system_directory: true,
        },
    };
    let mut registry = RetroarchSpecializationRegistry::new();
    registry.register(&spec);

    let plan = compose_retroarch_with_registry(
        &root,
        &template,
        &effective,
        &game,
        &launch_dir,
        &registry,
    )
    .expect("compose succeeds");

    let calls = spec.calls.borrow();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].core_name, "fceumm");
    assert_eq!(calls[0].engine_config, Json::object());
    assert_eq!(calls[0].manifest_dir, scratch.path().join("roms/nes"));
    assert_eq!(calls[0].launch_dir, launch_dir);

    assert_eq!(plan.args[0], "-L");
    assert_eq!(plan.args[1], "/opt/cores/custom_flavor.so");
    let retroarch_cfg = String::from_utf8(plan.files[0].content.clone()).expect("utf8 cfg");
    assert!(retroarch_cfg.contains("video_smooth = \"true\"\n"));
    assert!(retroarch_cfg.contains("libretro_directory = \"/opt/cores\"\n"));
    assert!(retroarch_cfg.contains(&format!(
        "system_directory = \"{}/system\"\n",
        launch_dir.to_string_lossy()
    )));
    assert!(plan
        .files
        .iter()
        .any(|file| file.path == launch_dir.join("system/engine.cfg")));
    assert!(plan
        .links
        .iter()
        .any(|link| link.path == launch_dir.join("system/extra.bin")));
}

#[test]
fn specialization_uses_game_engine_config_and_falls_back_to_core_name() {
    let scratch = ScratchDir::from_fixture("game-fallback");
    let (root, template, effective) = load_nes_context(&scratch);
    let media_dir = scratch.path().join("roms/nes/game.game");
    fs::create_dir_all(&media_dir).expect("create media dir");
    let manifest_path = media_dir.join("game.game");
    let rom_path = media_dir.join("game.nes");
    fs::write(&rom_path, b"rom").expect("write rom");
    fs::write(
        &manifest_path,
        r#"{"schema":"nitropod.game","version":1,"content":"game.nes","engines":{"fceumm":{"mode":"turbo"}}}"#,
    )
    .expect("write manifest");
    let game = load_game_manifest(&manifest_path).expect("load manifest");
    let launch_dir = scratch.path().join("launch");

    let spec = RecordingSpecialization {
        engine_id: "fceumm",
        calls: RefCell::new(Vec::new()),
        output: RetroarchSpecializationOutput {
            ensure_system_directory: true,
            ..RetroarchSpecializationOutput::default()
        },
    };
    let mut registry = RetroarchSpecializationRegistry::new();
    registry.register(&spec);

    let plan = compose_retroarch_with_registry(
        &root,
        &template,
        &effective,
        &game,
        &launch_dir,
        &registry,
    )
    .expect("compose succeeds");

    let calls = spec.calls.borrow();
    assert_eq!(calls.len(), 1);
    assert_eq!(
        calls[0].engine_config,
        parse(r#"{"mode":"turbo"}"#).expect("expected engine config")
    );
    assert_eq!(calls[0].manifest_dir, media_dir);

    let retroarch_cfg = String::from_utf8(plan.files[0].content.clone()).expect("utf8 cfg");
    assert!(
        plan.links.is_empty(),
        "ensure_system_directory must work with zero links"
    );
    assert!(retroarch_cfg.contains(&format!(
        "system_directory = \"{}/system\"\n",
        launch_dir.to_string_lossy()
    )));
}

#[test]
fn specialization_not_invoked_when_engine_id_is_unregistered() {
    let scratch = ScratchDir::from_fixture("unregistered");
    set_core_engine(&scratch, "alpha-engine");
    let (root, template, effective) = load_nes_context(&scratch);
    let content = scratch.path().join("roms/nes/game.nes");
    let launch_dir = scratch.path().join("launch");
    let game = GameManifest::plain(&content);

    let other_spec = RecordingSpecialization {
        engine_id: "beta-engine",
        calls: RefCell::new(Vec::new()),
        output: RetroarchSpecializationOutput::default(),
    };
    let mut registry = RetroarchSpecializationRegistry::new();
    registry.register(&other_spec);

    let plan = compose_retroarch_with_registry(
        &root,
        &template,
        &effective,
        &game,
        &launch_dir,
        &registry,
    )
    .expect("compose succeeds");
    assert!(other_spec.calls.borrow().is_empty());
    let retroarch_cfg = String::from_utf8(plan.files[0].content.clone()).expect("utf8 cfg");
    assert!(!retroarch_cfg.contains("system_directory = "));
    assert_eq!(plan.args[1], "/opt/nitropie/cores/fceumm_libretro.so");
}

#[test]
fn specialization_core_engine_takes_precedence_over_core_name() {
    let scratch = ScratchDir::from_fixture("precedence");
    set_core_engine(&scratch, "custom-engine");
    let (root, template, effective) = load_nes_context(&scratch);
    let content = scratch.path().join("roms/nes/game.nes");
    let launch_dir = scratch.path().join("launch");
    let game = GameManifest::plain(&content);

    let by_name = RecordingSpecialization {
        engine_id: "fceumm",
        calls: RefCell::new(Vec::new()),
        output: RetroarchSpecializationOutput::default(),
    };
    let by_engine = RecordingSpecialization {
        engine_id: "custom-engine",
        calls: RefCell::new(Vec::new()),
        output: RetroarchSpecializationOutput::default(),
    };
    let mut registry = RetroarchSpecializationRegistry::new();
    registry.register(&by_name);
    registry.register(&by_engine);

    compose_retroarch_with_registry(&root, &template, &effective, &game, &launch_dir, &registry)
        .expect("compose succeeds");
    assert!(by_name.calls.borrow().is_empty());
    assert_eq!(by_engine.calls.borrow().len(), 1);
}

#[test]
fn specialization_colliding_file_is_rejected() {
    let scratch = ScratchDir::from_fixture("collision");
    let (root, template, effective) = load_nes_context(&scratch);
    let content = scratch.path().join("roms/nes/game.nes");
    let launch_dir = scratch.path().join("launch");
    let game = GameManifest::plain(&content);

    let spec = RecordingSpecialization {
        engine_id: "fceumm",
        calls: RefCell::new(Vec::new()),
        output: RetroarchSpecializationOutput {
            files: vec![LaunchFile {
                path: launch_dir.join("retroarch.cfg"),
                content: b"override=1\n".to_vec(),
                mode: Some(0o644),
            }],
            ..RetroarchSpecializationOutput::default()
        },
    };
    let mut registry = RetroarchSpecializationRegistry::new();
    registry.register(&spec);

    let error = compose_retroarch_with_registry(
        &root,
        &template,
        &effective,
        &game,
        &launch_dir,
        &registry,
    )
    .expect_err("collision must fail");
    assert_eq!(error.code(), "config_error");
    assert!(error.to_string().contains("specialization file"));
}
