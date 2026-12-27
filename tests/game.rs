//! Game manifest (`.game`) schema, loader, and confinement tests.

use nitropod::json::parse;
use nitropod::schema;
use nitropod::{is_game_manifest, load_game_manifest, parse_game_manifest, GAME_SCHEMA_ID};

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        let sequence = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "nitropod-game-test-{}-{}-{}",
            label,
            std::process::id(),
            sequence
        ));
        fs::create_dir_all(&path).expect("create temp dir");
        TempDir(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn game_schema_accepts_valid_documents_and_rejects_malformed() {
    let valid_cases = [
        r#"{"schema":"nitropod.game","version":1}"#,
        r#"{"schema":"nitropod.game","version":1,"content":"doom1.wad"}"#,
        r#"{"schema":"nitropod.game","version":1,"content":"sub/game.pak","engines":{}}"#,
        r#"{"schema":"nitropod.game","version":1,"engines":{"retroarch":{"config":{"sort_savefiles_by_content_enable":"true"}},"prboom":{"config":{"wadfile_1":"sigil.wad"}}}}"#,
    ];
    for text in valid_cases {
        let value = parse(text).expect("valid json");
        schema::validate_schema(GAME_SCHEMA_ID, &value)
            .unwrap_or_else(|error| panic!("expected valid schema for {}: {}", text, error));
        schema::validate_schema("game", &value)
            .unwrap_or_else(|error| panic!("expected valid alias for {}: {}", text, error));
    }

    let invalid_cases = [
        r#"{"version":1}"#,
        r#"{"schema":"nitropod.other","version":1}"#,
        r#"{"schema":"nitropod.game","version":2}"#,
        r#"{"schema":"nitropod.game"}"#,
        r#"{"schema":"nitropod.game","version":1,"unknown":true}"#,
        r#"{"schema":"nitropod.game","version":1,"content":""}"#,
        r#"{"schema":"nitropod.game","version":1,"content":42}"#,
        r#"{"schema":"nitropod.game","version":1,"engines":[]}"#,
        r#"{"schema":"nitropod.game","version":1,"engines":"retroarch"}"#,
        r#"{"schema":"nitropod.game","version":1,"engines":{"":{}}}"#,
        r#"{"schema":"nitropod.game","version":1,"engines":{"retroarch":"bad"}}"#,
        r#"{"schema":"nitropod.game","version":1,"engines":{"retroarch":[]}}"#,
        r#"{"schema":"nitropod.game","version":1,"engines":{"retroarch":null}}"#,
    ];
    for text in invalid_cases {
        let value = parse(text).expect("valid json");
        assert!(
            schema::validate_schema(GAME_SCHEMA_ID, &value).is_err(),
            "schema unexpectedly accepted {}",
            text
        );
    }
}

#[test]
fn plain_rom_returns_empty_manifest_and_unchanged_path() {
    let dir = TempDir::new("plain");
    let rom = dir.path().join("Super Mario Bros.nes");
    assert!(!is_game_manifest(&rom));
    assert!(is_game_manifest(Path::new("SIGIL.GAME")));
    assert!(is_game_manifest(Path::new("sigil.GaMe")));
    assert!(!is_game_manifest(Path::new(".game")));

    let manifest = load_game_manifest(&rom).expect("plain rom loads");
    assert!(!manifest.is_manifest);
    assert_eq!(manifest.content, rom);
    assert_eq!(manifest.manifest_dir, dir.path());
    assert!(manifest.engines.is_empty());
}

#[test]
fn load_game_manifest_resolves_content_and_omitted_content() {
    let dir = TempDir::new("load");
    let game_dir = dir.path().join("SIGIL.game");
    fs::create_dir_all(game_dir.join("sub")).expect("create game dir");
    let manifest_path = game_dir.join("SIGIL.GAME");
    let content_path = game_dir.join("sub/doom1.wad");
    fs::write(&content_path, b"wad").expect("write wad");
    fs::write(
        &manifest_path,
        r#"{"schema":"nitropod.game","version":1,"content":"sub/doom1.wad","engines":{"retroarch":{"config":{"sort_savefiles_by_content_enable":"true"}}}}"#,
    )
    .expect("write manifest");

    let manifest = load_game_manifest(&manifest_path).expect("load manifest");
    assert!(manifest.is_manifest);
    assert_eq!(manifest.manifest_dir, game_dir);
    assert_eq!(manifest.content, content_path);
    assert_eq!(
        manifest.engine_config("retroarch"),
        Some(&parse(r#"{"config":{"sort_savefiles_by_content_enable":"true"}}"#).expect("json"))
    );
    assert_eq!(manifest.engine_config("missing"), None);

    let omitted_path = game_dir.join("dir.game");
    fs::write(&omitted_path, r#"{"schema":"nitropod.game","version":1}"#).expect("write omitted");
    let omitted = load_game_manifest(&omitted_path).expect("load omitted");
    assert!(omitted.is_manifest);
    assert_eq!(omitted.manifest_dir, game_dir);
    assert_eq!(omitted.content, game_dir);
    assert!(omitted.engines.is_empty());

    let bare = parse_game_manifest(
        Path::new("bare.game"),
        r#"{"schema":"nitropod.game","version":1}"#,
    )
    .expect("bare manifest");
    assert_eq!(bare.manifest_dir, Path::new("."));
    assert_eq!(bare.content, Path::new("."));
}

#[test]
fn parse_game_manifest_rejects_invalid_and_escaping_content() {
    let manifest_path = Path::new("/virtual/games/SIGIL.game");
    let invalid_cases = [
        r#"{"schema":"nitropod.game","version":1,"content":"/etc/passwd"}"#,
        r#"{"schema":"nitropod.game","version":1,"content":"../escape.wad"}"#,
        r#"{"schema":"nitropod.game","version":1,"content":"sub/../../escape.wad"}"#,
        r#"{"schema":"nitropod.game","version":1,"content":"./doom1.wad"}"#,
        r#"{"schema":"nitropod.game","version":1,"content":"sub/"}"#,
        r#"{"schema":"nitropod.game","version":1,"content":"sub\\"}"#,
        r#"{"schema":"nitropod.game","version":1,"content":"..\\escape.wad"}"#,
        r#"{"schema":"nitropod.game","version":1,"content":"doom\u0000.wad"}"#,
        r#"{"schema":"nitropod.game","version":1,"content":""}"#,
        r#"{"schema":"nitropod.game","version":2}"#,
        r#"{"schema":"nitropod.game","version":1,"extra":true}"#,
        r#"{"schema":"nitropod.game","version":1,"engines":{"":{}}}"#,
        r#"{"schema":"nitropod.game","version":1,"engines":{"prboom":123}}"#,
        r#"{"schema":"nitropod.game","version":1,"schema":"nitropod.game"}"#,
        r#"{not json"#,
    ];
    for text in invalid_cases {
        let error = parse_game_manifest(manifest_path, text)
            .expect_err(&format!("expected error for {}", text));
        assert_eq!(error.code(), "config_error", "input: {}", text);
    }
}

#[cfg(unix)]
#[test]
fn load_game_manifest_rejects_symlink_escapes_and_missing_file() {
    use std::os::unix::fs::symlink;

    let dir = TempDir::new("symlink");
    let outside = dir.path().join("outside");
    let game_dir = dir.path().join("game");
    fs::create_dir_all(&outside).expect("create outside");
    fs::create_dir_all(&game_dir).expect("create game");
    let secret = outside.join("secret.wad");
    fs::write(&secret, b"secret").expect("write secret");
    symlink(&secret, game_dir.join("escape.wad")).expect("symlink file");
    symlink(&outside, game_dir.join("linked-dir")).expect("symlink dir");
    symlink(outside.join("missing.wad"), game_dir.join("dangling.wad")).expect("dangling symlink");

    for content in ["escape.wad", "linked-dir/new.wad", "dangling.wad"] {
        let manifest_path = game_dir.join("test.game");
        fs::write(
            &manifest_path,
            format!(
                r#"{{"schema":"nitropod.game","version":1,"content":"{}"}}"#,
                content
            ),
        )
        .expect("write manifest");
        let error = load_game_manifest(&manifest_path)
            .expect_err(&format!("expected symlink escape error for {}", content));
        assert_eq!(error.code(), "config_error", "content: {}", content);
    }

    let inside_target = game_dir.join("real.wad");
    fs::write(&inside_target, b"ok").expect("write real wad");
    symlink(&inside_target, game_dir.join("alias.wad")).expect("inside symlink");
    let ok_manifest = game_dir.join("ok.game");
    fs::write(
        &ok_manifest,
        r#"{"schema":"nitropod.game","version":1,"content":"alias.wad"}"#,
    )
    .expect("write ok manifest");
    assert!(load_game_manifest(&ok_manifest).is_ok());

    let missing = game_dir.join("does-not-exist.game");
    let error = load_game_manifest(&missing).expect_err("missing manifest");
    assert_eq!(error.code(), "io_error");
}
