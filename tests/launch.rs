//! Shared launch runtime tests.

mod support;

#[path = "support/json.rs"]
mod support_json;

use nitropod::json::{parse, Json};
use nitropod::launch::{build_argv, LaunchError, LaunchRuntime, OWNER_RECORD_FILE};
use nitropod::StdinPolicy;

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::RwLock;

use support::TempRoot;

#[cfg(unix)]
use std::io::{Read, Write};
#[cfg(unix)]
use std::os::unix::ffi::{OsStrExt, OsStringExt};
#[cfg(unix)]
use std::os::unix::fs::symlink;
#[cfg(unix)]
use std::os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt};
#[cfg(unix)]
use std::os::unix::io::FromRawFd;
#[cfg(unix)]
use std::os::unix::process::CommandExt;
#[cfg(unix)]
use std::process::Stdio;

#[cfg(unix)]
unsafe extern "C" {
    fn close(fd: i32) -> i32;
    fn dup(fd: i32) -> i32;
    fn fcntl(fd: i32, cmd: i32, ...) -> i32;
    fn pipe(fds: *mut i32) -> i32;
}

#[cfg(unix)]
const F_GETFD: i32 = 1;
#[cfg(unix)]
const FD_CLOEXEC: i32 = 1;
#[cfg(unix)]
const EBADF: i32 = 9;
#[cfg(target_os = "linux")]
use std::os::unix::process::ExitStatusExt;
#[cfg(target_os = "linux")]
use std::process::Child;
#[cfg(unix)]
use std::time::{Duration, SystemTime};

static COMMAND_LOCK: RwLock<()> = RwLock::new(());

fn write_executable(path: &Path, contents: impl AsRef<[u8]>) {
    let _guard = COMMAND_LOCK.write().expect("lock executable write");
    fs::write(path, contents).expect("write executable stub");
    #[cfg(unix)]
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("chmod executable stub");
}

fn with_command_lock<T>(run: impl FnOnce() -> T) -> T {
    let _guard = COMMAND_LOCK.read().expect("lock command spawns");
    run()
}

fn runtime_base(scratch: &TempRoot, name: &str) -> PathBuf {
    let base = scratch.path().join(name);
    fs::create_dir(&base).expect("create runtime base");
    base
}

fn spawn_runtime_child(
    mode: &str,
    expected_base: &Path,
    scratch: &TempRoot,
) -> std::process::Output {
    let executable = std::env::current_exe().expect("current test executable");
    with_command_lock(|| {
        Command::new(executable)
            .args([
                "--ignored",
                "--exact",
                "launch_runtime_child",
                "--nocapture",
            ])
            .env("LAUNCH_CHILD_MODE", mode)
            .env("LAUNCH_CHILD_EXPECT_BASE", expected_base)
            .env("XDG_RUNTIME_DIR", expected_base)
            .env("HOME", scratch.path())
            .output()
    })
    .expect("run launch runtime child")
}

#[test]
fn launch_runtime_creates_private_directory_in_xdg_runtime_dir() {
    let scratch = TempRoot::from_fixture("launch-xdg");
    let xdg = runtime_base(&scratch, "xdg");
    let output = spawn_runtime_child("configured", &xdg, &scratch);
    assert!(
        output.status.success(),
        "child failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let nitropod = xdg.join("nitropod");
    assert!(nitropod.is_dir());
    assert_eq!(fs::read_dir(&nitropod).expect("read nitropod").count(), 0);
}

#[test]
fn launch_runtime_creates_private_temp_fallback_when_xdg_unset() {
    let scratch = TempRoot::from_fixture("launch-fallback");
    let fallback = runtime_base(&scratch, "tmp");
    let shared_nitropod = fallback.join("nitropod");
    fs::create_dir(&shared_nitropod).expect("create pre-existing shared dir");
    fs::write(shared_nitropod.join("sentinel.txt"), b"keep").expect("write sentinel");
    #[cfg(unix)]
    fs::set_permissions(&shared_nitropod, fs::Permissions::from_mode(0o755))
        .expect("set sentinel dir mode");
    let executable = std::env::current_exe().expect("current test executable");
    let output = with_command_lock(|| {
        Command::new(executable)
            .args([
                "--ignored",
                "--exact",
                "launch_runtime_child",
                "--nocapture",
            ])
            .env("LAUNCH_CHILD_MODE", "fallback")
            .env("LAUNCH_CHILD_EXPECT_BASE", &fallback)
            .env("HOME", scratch.path())
            .env("TMPDIR", &fallback)
            .env_remove("XDG_RUNTIME_DIR")
            .output()
    })
    .expect("run launch runtime fallback child");
    assert!(
        output.status.success(),
        "child failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        fs::read(shared_nitropod.join("sentinel.txt")).expect("read sentinel"),
        b"keep"
    );
    #[cfg(unix)]
    assert_eq!(
        fs::metadata(&shared_nitropod)
            .expect("shared dir metadata")
            .permissions()
            .mode()
            & 0o777,
        0o755
    );
    assert_eq!(
        fs::read_dir(&fallback).expect("read fallback base").count(),
        1
    );
}

#[test]
fn launch_runtime_does_not_modify_existing_runtime_parent() {
    let scratch = TempRoot::from_fixture("launch-existing-parent");
    let base = runtime_base(&scratch, "runtime");
    let nitropod = base.join("nitropod");
    fs::create_dir(&nitropod).expect("create pre-existing parent");
    fs::write(nitropod.join("sentinel.txt"), b"keep").expect("write sentinel");
    #[cfg(unix)]
    fs::set_permissions(&nitropod, fs::Permissions::from_mode(0o755))
        .expect("set non-private mode");

    let error = LaunchRuntime::create_under(&base).expect_err("unverified parent must fail");
    assert_eq!(
        error,
        LaunchError::RuntimeBase {
            path: base.clone(),
            message: format!("\"{}\" is not a private directory", nitropod.display()),
        }
    );
    assert_eq!(
        fs::read(nitropod.join("sentinel.txt")).expect("read sentinel"),
        b"keep"
    );
    #[cfg(unix)]
    assert_eq!(
        fs::metadata(&nitropod)
            .expect("parent metadata")
            .permissions()
            .mode()
            & 0o777,
        0o755
    );
    assert_eq!(fs::read_dir(&base).expect("read base").count(), 1);

    #[cfg(unix)]
    fs::set_permissions(&nitropod, fs::Permissions::from_mode(0o700)).expect("make parent private");
    let runtime = LaunchRuntime::create_under(&base).expect("private parent must be reusable");
    let runtime_root = runtime.path().to_path_buf();
    assert!(runtime_root.starts_with(&nitropod));
    assert_eq!(
        fs::read(nitropod.join("sentinel.txt")).expect("read sentinel"),
        b"keep"
    );
    drop(runtime);
    assert!(!runtime_root.exists());
    assert!(nitropod.join("sentinel.txt").is_file());
}

#[test]
#[ignore]
fn launch_runtime_child() {
    let Some(mode) = std::env::var_os("LAUNCH_CHILD_MODE") else {
        return;
    };
    let mode = mode.to_string_lossy();
    assert!(mode == "configured" || mode == "fallback");
    let expected_base =
        PathBuf::from(std::env::var_os("LAUNCH_CHILD_EXPECT_BASE").expect("expected base"));
    let runtime = LaunchRuntime::create().expect("create launch runtime");
    let path = runtime.path().to_path_buf();
    assert!(path.starts_with(&expected_base));
    match mode.as_ref() {
        "configured" => {
            assert_eq!(
                path.parent(),
                Some(expected_base.join("nitropod").as_path())
            );
            assert!(path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("run-")));
        }
        "fallback" => {
            assert_eq!(path.parent(), Some(expected_base.as_path()));
            assert!(path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("nitropod-run-")));
        }
        _ => unreachable!(),
    }
    assert!(path.is_dir());
    #[cfg(unix)]
    {
        let mode = fs::metadata(&path)
            .expect("runtime metadata")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o700);
    }
    runtime
        .write_file(Path::new("probe.txt"), b"ok", Some(0o644))
        .expect("write inside runtime");
    assert_eq!(fs::read(path.join("probe.txt")).expect("read probe"), b"ok");
    drop(runtime);
    assert!(!path.exists());
}

#[test]
fn launch_runtime_collision_preserves_existing_directory_and_file() {
    let scratch = TempRoot::from_fixture("launch-collision");
    let parent = scratch.path().join("nitropod");
    fs::create_dir(&parent).expect("create nitropod parent");
    let existing = parent.join("run-collision");
    fs::create_dir(&existing).expect("create existing directory");
    fs::write(existing.join("sentinel.txt"), b"keep").expect("write sentinel");
    let error = LaunchRuntime::create_at(&existing).expect_err("collision must fail");
    assert_eq!(
        error,
        LaunchError::DirectoryExists {
            path: existing.clone()
        }
    );
    assert_eq!(
        fs::read(existing.join("sentinel.txt")).expect("read sentinel"),
        b"keep"
    );
    assert!(existing.is_dir());

    let existing_file = parent.join("run-file");
    fs::write(&existing_file, b"file-sentinel").expect("write existing file");
    let error = LaunchRuntime::create_at(&existing_file).expect_err("file collision must fail");
    assert_eq!(
        error,
        LaunchError::DirectoryExists {
            path: existing_file.clone()
        }
    );
    assert_eq!(
        fs::read(&existing_file).expect("read existing file"),
        b"file-sentinel"
    );
}

#[test]
fn launch_runtime_rejects_bad_and_unwritable_base() {
    let scratch = TempRoot::from_fixture("launch-bad-base");
    let file_base = scratch.path().join("base-file");
    fs::write(&file_base, b"not a directory").expect("write base file");
    let error = LaunchRuntime::create_under(&file_base).expect_err("file base must fail");
    assert_eq!(
        error,
        LaunchError::RuntimeBase {
            path: file_base.clone(),
            message: "is not a directory".to_string(),
        }
    );

    let file_parent = runtime_base(&scratch, "base-with-file");
    let nitropod_file = file_parent.join("nitropod");
    fs::write(&nitropod_file, b"not a directory").expect("write nitropod file");
    let error = LaunchRuntime::create_under(&file_parent).expect_err("nitropod file must fail");
    assert_eq!(
        error,
        LaunchError::RuntimeBase {
            path: file_parent.clone(),
            message: format!("\"{}\" is not a directory", nitropod_file.display()),
        }
    );

    #[cfg(unix)]
    {
        let unwritable = runtime_base(&scratch, "unwritable");
        fs::set_permissions(&unwritable, fs::Permissions::from_mode(0o500))
            .expect("make base read-only");
        let probe = unwritable.join("probe");
        let permissions_enforced = match fs::create_dir(&probe) {
            Ok(()) => {
                fs::remove_dir(&probe).expect("remove probe");
                false
            }
            Err(error) => {
                assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
                true
            }
        };
        if permissions_enforced {
            let error =
                LaunchRuntime::create_under(&unwritable).expect_err("unwritable base must fail");
            assert_eq!(
                error,
                LaunchError::RuntimeBase {
                    path: unwritable.clone(),
                    message: "is not writable".to_string(),
                }
            );
        }
        fs::set_permissions(&unwritable, fs::Permissions::from_mode(0o700))
            .expect("restore base permissions");
        assert_eq!(fs::read_dir(&unwritable).expect("read base").count(), 0);
    }
}

#[test]
fn launch_runtime_rejects_escapes_and_preserves_sentinels() {
    let scratch = TempRoot::from_fixture("launch-escapes");
    let base = runtime_base(&scratch, "runtime");
    let runtime = LaunchRuntime::create_under(&base).expect("create runtime");
    let root = runtime.path().to_path_buf();

    let external = scratch.path().join("external");
    fs::create_dir(&external).expect("create external dir");
    let sentinel = external.join("sentinel.txt");
    fs::write(&sentinel, b"outside").expect("write external sentinel");
    let absolute_escape = scratch.path().join("absolute-escape.txt");
    fs::write(&absolute_escape, b"absolute").expect("write absolute sentinel");

    let traversal = Path::new("../traversal-escape.txt");
    assert_eq!(
        runtime
            .write_file(traversal, b"bad", None)
            .expect_err("traversal write must fail"),
        LaunchError::PathEscapes {
            path: traversal.to_path_buf()
        }
    );
    assert!(!base.join("traversal-escape.txt").exists());

    assert_eq!(
        runtime
            .write_file(&absolute_escape, b"bad", None)
            .expect_err("absolute write must fail"),
        LaunchError::PathEscapes {
            path: absolute_escape.clone()
        }
    );
    assert_eq!(
        fs::read(&absolute_escape).expect("read absolute sentinel"),
        b"absolute"
    );

    let root_traversal = root.join("../root-traversal.txt");
    assert_eq!(
        runtime
            .write_file(&root_traversal, b"bad", None)
            .expect_err("root traversal write must fail"),
        LaunchError::PathEscapes {
            path: root_traversal.clone()
        }
    );
    assert!(!base.join("root-traversal.txt").exists());

    let catalog_dir_link = runtime
        .link_catalog(Path::new("catalog-dir"), &external)
        .expect("allowed catalog dir link");
    assert_eq!(catalog_dir_link, root.join("catalog-dir"));

    let via_link = Path::new("catalog-dir/escaped.txt");
    assert_eq!(
        runtime
            .write_file(via_link, b"bad", None)
            .expect_err("symlink ancestor write must fail"),
        LaunchError::PathEscapes {
            path: via_link.to_path_buf()
        }
    );
    assert!(!external.join("escaped.txt").exists());
    assert_eq!(fs::read(&sentinel).expect("read sentinel"), b"outside");

    let link_via = Path::new("catalog-dir/evil-link");
    assert_eq!(
        runtime
            .link_catalog(link_via, &absolute_escape)
            .expect_err("symlink ancestor link must fail"),
        LaunchError::PathEscapes {
            path: link_via.to_path_buf()
        }
    );
    assert!(!external.join("evil-link").exists());

    runtime
        .link_catalog(Path::new("escape-file"), &sentinel)
        .expect("allowed catalog file link");
    assert_eq!(
        runtime
            .write_file(Path::new("escape-file"), b"overwrite", None)
            .expect_err("final symlink write must fail"),
        LaunchError::PathEscapes {
            path: PathBuf::from("escape-file")
        }
    );
    assert_eq!(fs::read(&sentinel).expect("read sentinel"), b"outside");

    let link_traversal = Path::new("../evil-link");
    assert_eq!(
        runtime
            .link_catalog(link_traversal, &absolute_escape)
            .expect_err("traversal link must fail"),
        LaunchError::PathEscapes {
            path: link_traversal.to_path_buf()
        }
    );
    assert!(!base.join("evil-link").exists());
    assert_eq!(
        runtime
            .link_catalog(&absolute_escape, &absolute_escape)
            .expect_err("absolute link must fail"),
        LaunchError::PathEscapes {
            path: absolute_escape.clone()
        }
    );
    assert_eq!(
        runtime
            .write_file(Path::new(""), b"bad", None)
            .expect_err("empty destination must fail"),
        LaunchError::InvalidPath {
            path: PathBuf::new()
        }
    );

    drop(runtime);
    assert!(!root.exists());
    assert_eq!(fs::read(&sentinel).expect("read sentinel"), b"outside");
    assert_eq!(
        fs::read(&absolute_escape).expect("read absolute sentinel"),
        b"absolute"
    );
}

#[test]
fn launch_runtime_writes_owner_record_immediately_after_creation() {
    let scratch = TempRoot::from_fixture("launch-owner-record");
    let base = runtime_base(&scratch, "runtime");
    let runtime = LaunchRuntime::create_under(&base).expect("create runtime");
    let root = runtime.path().to_path_buf();
    let mut names: Vec<String> = fs::read_dir(&root)
        .expect("read runtime root")
        .map(|entry| {
            entry
                .expect("runtime entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    names.sort();
    assert_eq!(names, vec![OWNER_RECORD_FILE.to_string()]);
    let record_path = root.join(OWNER_RECORD_FILE);
    let record = fs::read_to_string(&record_path).expect("read owner record");
    let fields: Vec<&str> = record.split_whitespace().collect();
    assert_eq!(fields.len(), 2);
    assert_eq!(
        fields[0].parse::<u32>().expect("owner pid"),
        std::process::id()
    );
    #[cfg(target_os = "linux")]
    assert_eq!(
        fields[1].parse::<u64>().expect("owner start time"),
        process_start_time(std::process::id()).expect("self start time")
    );
    #[cfg(not(target_os = "linux"))]
    assert_eq!(fields[1], "0");
    #[cfg(unix)]
    assert_eq!(
        fs::metadata(&record_path)
            .expect("owner record metadata")
            .permissions()
            .mode()
            & 0o777,
        0o600
    );
    drop(runtime);
    assert!(!root.exists());
}

#[test]
fn launch_runtime_writes_files_atomically_and_links_catalog_path() {
    let scratch = TempRoot::from_fixture("launch-write");
    let base = runtime_base(&scratch, "runtime");
    let runtime = LaunchRuntime::create_under(&base).expect("create runtime");
    let root = runtime.path().to_path_buf();

    let config = runtime
        .write_file(
            Path::new("retroarch.cfg"),
            b"video_threaded = \"true\"\n",
            Some(0o644),
        )
        .expect("write config");
    assert_eq!(config, root.join("retroarch.cfg"));
    assert_eq!(
        fs::read(&config).expect("read config"),
        b"video_threaded = \"true\"\n"
    );
    #[cfg(unix)]
    {
        let mode = fs::metadata(&config)
            .expect("config metadata")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o644);
    }

    #[cfg(unix)]
    let original_inode = {
        use std::os::unix::fs::MetadataExt;
        fs::metadata(&config).expect("original metadata").ino()
    };
    let replaced = runtime
        .write_file(Path::new("retroarch.cfg"), b"replaced\n", Some(0o640))
        .expect("replace config");
    assert_eq!(replaced, config);
    assert_eq!(
        fs::read(&config).expect("read replaced config"),
        b"replaced\n"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let metadata = fs::metadata(&config).expect("replaced metadata");
        let mode = metadata.permissions().mode() & 0o777;
        assert_eq!(mode, 0o640);
        assert_ne!(original_inode, metadata.ino());
    }

    let nested = runtime
        .write_file(Path::new("sub/extra.txt"), b"nested", None)
        .expect("write nested");
    assert_eq!(nested, root.join("sub/extra.txt"));
    assert_eq!(fs::read(&nested).expect("read nested"), b"nested");

    let legacy = runtime
        .write_file(&root.join("legacy.txt"), b"legacy", Some(0o644))
        .expect("write legacy absolute path");
    assert_eq!(legacy, root.join("legacy.txt"));
    assert_eq!(fs::read(&legacy).expect("read legacy"), b"legacy");

    let mut names: Vec<String> = fs::read_dir(&root)
        .expect("read runtime root")
        .map(|entry| {
            entry
                .expect("runtime entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    names.sort();
    assert_eq!(
        names,
        vec![OWNER_RECORD_FILE, "legacy.txt", "retroarch.cfg", "sub"]
    );

    let catalog = scratch.path().join("catalog-file.bin");
    fs::write(&catalog, b"catalog-data").expect("write catalog file");
    let linked = runtime
        .link_catalog(Path::new("game.bin"), &catalog)
        .expect("link catalog file");
    assert_eq!(linked, root.join("game.bin"));
    let metadata = fs::symlink_metadata(&linked).expect("link metadata");
    assert!(metadata.file_type().is_symlink());
    assert_eq!(fs::read_link(&linked).expect("read link"), catalog);
    assert_eq!(
        fs::read(&linked).expect("read through link"),
        b"catalog-data"
    );
    assert_eq!(fs::read(&catalog).expect("read catalog"), b"catalog-data");

    drop(runtime);
    assert!(!root.exists());
}

#[test]
fn launch_runtime_cleans_partial_work_when_operation_fails() {
    let scratch = TempRoot::from_fixture("launch-partial-failure");
    let base = runtime_base(&scratch, "runtime");
    let runtime = LaunchRuntime::create_under(&base).expect("create runtime");
    let root = runtime.path().to_path_buf();
    runtime
        .write_file(Path::new("first.cfg"), b"first", Some(0o644))
        .expect("write first file");

    let outside = scratch.path().join("outside.txt");
    fs::write(&outside, b"outside").expect("write outside sentinel");
    assert_eq!(
        runtime
            .write_file(&outside, b"bad", None)
            .expect_err("escape must fail"),
        LaunchError::PathEscapes {
            path: outside.clone()
        }
    );
    drop(runtime);
    assert!(!root.exists());
    assert_eq!(
        fs::read(&outside).expect("read outside sentinel"),
        b"outside"
    );
    let nitropod = base.join("nitropod");
    assert!(nitropod.is_dir());
    assert_eq!(fs::read_dir(&nitropod).expect("read nitropod").count(), 0);
}

#[test]
fn launch_runtime_exec_reports_missing_executable_and_cleans_up() {
    let scratch = TempRoot::from_fixture("launch-missing-exec");
    let base = runtime_base(&scratch, "runtime");
    let runtime = LaunchRuntime::create_under(&base).expect("create runtime");
    let root = runtime.path().to_path_buf();
    runtime
        .write_file(Path::new("config.cfg"), b"x", Some(0o644))
        .expect("write config");

    let missing = scratch.path().join("missing-emulator");
    let program = missing.to_string_lossy().into_owned();
    let error = runtime.exec(
        &program,
        &["%ROM%".to_string()],
        Some(Path::new("/rom.nes")),
    );
    assert_eq!(
        error,
        LaunchError::MissingExecutable {
            program: program.clone()
        }
    );
    assert!(!root.exists());

    #[cfg(unix)]
    {
        let runtime = LaunchRuntime::create_under(&base).expect("second runtime");
        let root = runtime.path().to_path_buf();
        let nonexistent = scratch.path().join("not-executable");
        fs::write(&nonexistent, b"not a script").expect("write non-executable file");
        fs::set_permissions(&nonexistent, fs::Permissions::from_mode(0o644))
            .expect("chmod non-executable");
        let program = nonexistent.to_string_lossy().into_owned();
        let error = runtime.exec(&program, &[], None);
        assert_eq!(error, LaunchError::NotExecutable { program });
        assert!(!root.exists());
    }
}

#[test]
fn launch_build_argv_substitutes_rom_literally_without_shell() {
    let rom = Path::new("/games/My Game (USA;1).nes");
    let args = vec![
        "--fullscreen".to_string(),
        "%ROM%".to_string(),
        "--label=%ROM% $HOME $(echo nope)".to_string(),
    ];
    assert_eq!(
        build_argv(&args, Some(rom)),
        vec![
            OsString::from("--fullscreen"),
            OsString::from("/games/My Game (USA;1).nes"),
            OsString::from("--label=/games/My Game (USA;1).nes $HOME $(echo nope)"),
        ]
    );
    let expected_without_rom: Vec<OsString> = args.iter().map(OsString::from).collect();
    assert_eq!(build_argv(&args, None), expected_without_rom);
    #[cfg(unix)]
    {
        let raw = OsString::from_vec(b"/games/\xff.nes".to_vec());
        let argv = build_argv(&["%ROM%".to_string()], Some(Path::new(&raw)));
        assert_eq!(argv.len(), 1);
        assert_eq!(argv[0].as_os_str().as_bytes(), b"/games/\xff.nes");
    }
}

#[test]
fn launch_exec_passes_literal_argv_and_exit_status() {
    let scratch = TempRoot::from_fixture("launch-exec");
    let runtime_base = runtime_base(&scratch, "runtime");
    let script = scratch.path().join("record-emulator");
    let record = scratch.path().join("recorded-argv");
    write_executable(
        &script,
        format!(
            "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"{}\"\nexit 7\n",
            record.display()
        ),
    );
    let executable = std::env::current_exe().expect("current test executable");
    let output = with_command_lock(|| {
        Command::new(executable)
            .args(["--ignored", "--exact", "launch_exec_child", "--nocapture"])
            .env("LAUNCH_CHILD_PROGRAM", &script)
            .env("LAUNCH_CHILD_ROM", "/games/My Game (USA;1).nes")
            .env("XDG_RUNTIME_DIR", &runtime_base)
            .env("HOME", scratch.path())
            .output()
    })
    .expect("run launch exec child");
    assert_eq!(
        output.status.code(),
        Some(7),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let recorded = fs::read_to_string(&record).expect("read recorded argv");
    let recorded: Vec<&str> = recorded.lines().collect();
    assert_eq!(
        recorded,
        vec![
            "--label=/games/My Game (USA;1).nes $HOME $(echo nope)",
            "/games/My Game (USA;1).nes",
        ]
    );
    let nitropod = runtime_base.join("nitropod");
    let entries: Vec<PathBuf> = fs::read_dir(&nitropod)
        .expect("read launch root")
        .map(|entry| entry.expect("launch entry").path())
        .collect();
    assert_eq!(entries.len(), 1);
    assert!(entries[0].is_dir());
    assert_eq!(
        entries[0]
            .file_name()
            .and_then(|name| name.to_str())
            .map(|name| name.starts_with("run-")),
        Some(true)
    );
}

#[test]
#[cfg(unix)]
fn launch_exec_rejects_malformed_executable_without_shell() {
    let scratch = TempRoot::from_fixture("launch-malformed-exec");
    let runtime_base = runtime_base(&scratch, "runtime");
    let fixture =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/launch/malformed-executable");
    let malformed = scratch.path().join("malformed-emulator");
    symlink(&fixture, &malformed).expect("symlink malformed fixture");
    let marker = scratch.path().join("malformed-marker");
    let executable = std::env::current_exe().expect("current test executable");
    let cases = [
        (malformed.to_string_lossy().into_owned(), None),
        (
            "malformed-emulator".to_string(),
            Some(scratch.path().to_path_buf()),
        ),
    ];
    for (program, path) in cases {
        let mut command = Command::new(&executable);
        command
            .args([
                "--ignored",
                "--exact",
                "launch_malformed_child",
                "--nocapture",
            ])
            .env("LAUNCH_CHILD_PROGRAM", &program)
            .env("LAUNCH_MALFORMED_MARKER", &marker)
            .env("XDG_RUNTIME_DIR", &runtime_base)
            .env("HOME", scratch.path());
        if let Some(path) = path {
            command.env("PATH", path);
        }
        let output = with_command_lock(|| command.output()).expect("run malformed child");
        assert!(
            output.status.success(),
            "program {:?} status {:?}, stderr: {}",
            program,
            output.status.code(),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            !marker.exists(),
            "malformed executable body ran for {:?}",
            program
        );
        assert_eq!(
            fs::read_dir(runtime_base.join("nitropod"))
                .expect("read launch root")
                .count(),
            0
        );
    }
}

#[test]
#[ignore]
#[cfg(unix)]
fn launch_malformed_child() {
    let Some(program) = std::env::var_os("LAUNCH_CHILD_PROGRAM") else {
        return;
    };
    let program = program.to_string_lossy().into_owned();
    let runtime = LaunchRuntime::create().expect("create launch runtime");
    let root = runtime.path().to_path_buf();
    let error = runtime.exec(&program, &["probe".to_string()], None);
    assert_eq!(
        error,
        LaunchError::ExecFormat {
            program: program.clone()
        }
    );
    assert_eq!(error.code(), "exec_failed");
    assert_eq!(
        error.to_string(),
        format!("emulator executable \"{}\" has an invalid format", program)
    );
    assert!(!root.exists());
}

#[test]
#[ignore]
fn launch_exec_child() {
    let Some(program) = std::env::var_os("LAUNCH_CHILD_PROGRAM") else {
        return;
    };
    let program = PathBuf::from(program);
    let rom = PathBuf::from(std::env::var_os("LAUNCH_CHILD_ROM").expect("rom path"));
    let runtime = LaunchRuntime::create().expect("create launch runtime");
    let program = program.to_string_lossy().into_owned();
    let error = runtime.exec(
        &program,
        &[
            "--label=%ROM% $HOME $(echo nope)".to_string(),
            "%ROM%".to_string(),
        ],
        Some(&rom),
    );
    panic!("exec unexpectedly returned: {}", error);
}

#[cfg(unix)]
const STDIN_PAYLOAD: &str = "nitropod-stdin-payload\n";

#[cfg(unix)]
fn hex_bytes(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut output = String::new();
    for byte in bytes {
        write!(output, "{:02x}", byte).expect("write hex");
    }
    output
}

#[cfg(unix)]
fn parse_probe_record(path: &Path) -> (u32, String, bool, Vec<u8>) {
    let text =
        fs::read_to_string(path).unwrap_or_else(|error| panic!("read {:?}: {}", path, error));
    let mut pid = None;
    let mut kind = None;
    let mut devnull = None;
    let mut data_hex = None;
    for line in text.lines() {
        let (key, value) = line.split_once('=').expect("probe record key=value");
        match key {
            "pid" => pid = Some(value.parse::<u32>().expect("probe pid")),
            "kind" => kind = Some(value.to_string()),
            "devnull" => devnull = Some(value.parse::<bool>().expect("probe devnull")),
            "data_hex" => data_hex = Some(value.to_string()),
            other => panic!("unexpected probe record key {:?}", other),
        }
    }
    let data_hex = data_hex.expect("probe data_hex");
    let mut data = Vec::new();
    for index in (0..data_hex.len()).step_by(2) {
        data.push(
            u8::from_str_radix(&data_hex[index..index + 2], 16).expect("probe data hex byte"),
        );
    }
    (
        pid.expect("probe pid"),
        kind.expect("probe kind"),
        devnull.expect("probe devnull"),
        data,
    )
}

#[cfg(unix)]
fn prepare_retroarch_launch_root(
    scratch: &TempRoot,
    null_policy: bool,
) -> (PathBuf, PathBuf, PathBuf) {
    let wrapper = scratch.path().join("emulator-wrapper.sh");
    write_executable(
        &wrapper,
        "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"$LAUNCH_STDIN_ARGV_RECORD\"\nexec \"$LAUNCH_STDIN_TEST_BIN\" --ignored --exact launch_stdin_probe_child --nocapture\n",
    );
    let base_dir = scratch.path().join("base");
    fs::create_dir_all(&base_dir).expect("create base dir");
    let base_config = base_dir.join("retroarch.cfg");
    let fixture_base =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/retroarch/base-retroarch.cfg");
    fs::copy(&fixture_base, &base_config).expect("copy base config");
    scratch.mutate(
        "catalog/retroarch/distributions/retroarch-1.21.0.json",
        |document| {
            document.insert("exec", Json::String(wrapper.to_string_lossy().into_owned()));
            document.insert(
                "baseConfig",
                Json::String(base_config.to_string_lossy().into_owned()),
            );
        },
    );
    if null_policy {
        scratch.mutate("templates/nes/retroarch.json", |document| {
            document.insert(
                "launch",
                parse(r#"{"stdin":"null"}"#).expect("launch policy"),
            );
        });
    }
    let content = scratch.path().join("game.nes");
    fs::write(&content, b"rom-bytes").expect("write content");
    let preset = scratch
        .path()
        .join("presets/nes/0f1e2d3c-4b5a-5c6d-8e7f-000000000001.json");
    (scratch.path().to_path_buf(), preset, content)
}

#[cfg(unix)]
fn stdin_pipe(payload: &[u8]) -> (Stdio, fs::File) {
    let mut fds = [0i32; 2];
    assert_eq!(unsafe { pipe(fds.as_mut_ptr()) }, 0, "pipe failed");
    let read_end = unsafe { fs::File::from_raw_fd(fds[0]) };
    let mut write_end = unsafe { fs::File::from_raw_fd(fds[1]) };
    let parent_read_fd = unsafe { dup(fds[0]) };
    assert!(parent_read_fd >= 0, "dup pipe read end failed");
    let parent_read = unsafe { fs::File::from_raw_fd(parent_read_fd) };
    write_end
        .write_all(payload)
        .expect("write stdin pipe payload");
    drop(write_end);
    (Stdio::from(read_end), parent_read)
}

#[cfg(unix)]
fn run_stdin_cli_case(label: &str, null_policy: bool) {
    let scratch = TempRoot::from_fixture(&format!("launch-cli-stdin-{}", label));
    let (root, preset, content) = prepare_retroarch_launch_root(&scratch, null_policy);
    let home = scratch.path().join("home");
    let runtime = scratch.path().join("runtime");
    let tmp = scratch.path().join("tmp");
    fs::create_dir_all(&home).expect("create HOME");
    fs::create_dir_all(&runtime).expect("create runtime");
    fs::create_dir_all(&tmp).expect("create tmp");
    let argv_record = scratch.path().join("argv-record.txt");
    let probe_record = scratch.path().join("probe-record.txt");
    let test_bin = std::env::current_exe().expect("current test executable");
    let (child_stdin, mut parent_read) = stdin_pipe(STDIN_PAYLOAD.as_bytes());
    let mut command = Command::new(env!("CARGO_BIN_EXE_nitropod"));
    command
        .arg("--root")
        .arg(&root)
        .args(["run", "--system", "nes", "--config"])
        .arg(&preset)
        .arg("--")
        .arg(&content)
        .stdin(child_stdin)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env("HOME", &home)
        .env("XDG_RUNTIME_DIR", &runtime)
        .env("TMPDIR", &tmp)
        .env("LAUNCH_STDIN_TEST_BIN", &test_bin)
        .env("LAUNCH_STDIN_ARGV_RECORD", &argv_record)
        .env("LAUNCH_STDIN_PROBE_RECORD", &probe_record);
    let child = with_command_lock(|| command.spawn()).expect("spawn nitropod run");
    let spawned_pid = child.id();
    let output = child.wait_with_output().expect("wait nitropod run");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "nitropod run failed status {:?} stdout={} stderr={}",
        output.status.code(),
        stdout,
        stderr
    );
    assert!(
        stdout.contains("STUB-OUT-SENTINEL"),
        "stdout missing sentinel: {}",
        stdout
    );
    assert!(
        stderr.contains("STUB-ERR-SENTINEL"),
        "stderr missing sentinel: {}",
        stderr
    );
    let (pid, kind, devnull, data) = parse_probe_record(&probe_record);
    assert_eq!(pid, spawned_pid, "emulator PID");
    if null_policy {
        assert_eq!(kind, "char");
        assert!(devnull, "fd 0 must be /dev/null");
        assert!(data.is_empty(), "null stdin must read EOF");
    } else {
        assert_eq!(kind, "fifo");
        assert!(!devnull, "inherited stdin must not be /dev/null");
        assert_eq!(data, STDIN_PAYLOAD.as_bytes());
    }
    let mut remaining = Vec::new();
    parent_read
        .read_to_end(&mut remaining)
        .expect("read parent pipe");
    if null_policy {
        assert_eq!(
            remaining,
            STDIN_PAYLOAD.as_bytes(),
            "null stdin must leave payload unconsumed"
        );
    } else {
        assert!(
            remaining.is_empty(),
            "inherit stdin must consume the payload"
        );
    }
    let argv_text = fs::read_to_string(&argv_record).expect("read argv record");
    assert!(
        argv_text
            .lines()
            .any(|line| line == content.to_string_lossy()),
        "emulator argv record missing content path: {}",
        argv_text
    );
}

#[test]
#[cfg(unix)]
fn launch_cli_null_stdin_policy_uses_devnull_and_preserves_payload() {
    run_stdin_cli_case("null", true);
}

#[test]
#[cfg(unix)]
fn launch_cli_inherit_stdin_policy_delivers_payload() {
    run_stdin_cli_case("inherit", false);
}

#[test]
#[ignore]
#[cfg(unix)]
fn launch_stdin_probe_child() {
    let Some(record_path) = std::env::var_os("LAUNCH_STDIN_PROBE_RECORD") else {
        return;
    };
    let stdin = std::mem::ManuallyDrop::new(unsafe { fs::File::from_raw_fd(0) });
    let metadata = stdin.metadata().expect("fstat stdin");
    let kind = if metadata.file_type().is_char_device() {
        "char"
    } else if metadata.file_type().is_fifo() {
        "fifo"
    } else {
        "other"
    };
    let null_metadata = fs::metadata("/dev/null").expect("metadata /dev/null");
    let devnull = metadata.file_type().is_char_device() && metadata.rdev() == null_metadata.rdev();
    let mut data = Vec::new();
    let mut reader: &fs::File = &stdin;
    reader.read_to_end(&mut data).expect("read stdin");
    let record = format!(
        "pid={}\nkind={}\ndevnull={}\ndata_hex={}\n",
        std::process::id(),
        kind,
        devnull,
        hex_bytes(&data)
    );
    fs::write(record_path, record).expect("write probe record");
    let mut stdout = std::io::stdout();
    let _ = stdout.write_all(b"STUB-OUT-SENTINEL");
    let _ = stdout.flush();
    let mut stderr = std::io::stderr();
    let _ = stderr.write_all(b"STUB-ERR-SENTINEL");
    let _ = stderr.flush();
}

#[test]
#[cfg(unix)]
fn launch_stdin_closed_fd_branch_reaches_devnull_without_cloexec() {
    let scratch = TempRoot::from_fixture("launch-stdin-closed-branch");
    let test_bin = std::env::current_exe().expect("current test executable");
    let output = with_command_lock(|| {
        Command::new(test_bin)
            .args([
                "--ignored",
                "--exact",
                "launch_stdin_closed_branch_child",
                "--nocapture",
            ])
            .env("LAUNCH_STDIN_CLOSED_BRANCH", "1")
            .env("HOME", scratch.path())
            .output()
    })
    .expect("run closed branch child");
    assert!(
        output.status.success(),
        "closed branch child failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
#[ignore]
#[cfg(unix)]
fn launch_stdin_closed_branch_child() {
    if std::env::var_os("LAUNCH_STDIN_CLOSED_BRANCH").is_none() {
        return;
    }
    unsafe {
        close(0);
    }
    let flags = unsafe { fcntl(0, F_GETFD) };
    assert!(flags < 0, "fd 0 must be closed before setup");
    assert_eq!(
        std::io::Error::last_os_error().raw_os_error(),
        Some(EBADF),
        "closed fd 0 must report EBADF"
    );
    nitropod::launch::setup_null_stdin().expect("setup null stdin");
    let stdin = std::mem::ManuallyDrop::new(unsafe { fs::File::from_raw_fd(0) });
    let metadata = stdin.metadata().expect("fstat fd 0 after setup");
    assert!(
        metadata.file_type().is_char_device(),
        "fd 0 must be a character device"
    );
    assert_eq!(
        metadata.rdev(),
        fs::metadata("/dev/null")
            .expect("metadata /dev/null")
            .rdev(),
        "fd 0 must be /dev/null"
    );
    let flags = unsafe { fcntl(0, F_GETFD) };
    assert!(flags >= 0, "fd 0 flags must be readable");
    assert_eq!(flags & FD_CLOEXEC, 0, "FD_CLOEXEC must be clear on fd 0");
}

#[test]
#[cfg(unix)]
fn launch_stdin_closed_fd_exec_reaches_devnull() {
    let scratch = TempRoot::from_fixture("launch-stdin-closed-exec");
    let runtime_base = runtime_base(&scratch, "runtime");
    let record = scratch.path().join("probe-record.txt");
    let test_bin = std::env::current_exe().expect("current test executable");
    let child = with_command_lock(|| {
        Command::new(test_bin)
            .args([
                "--ignored",
                "--exact",
                "launch_stdin_closed_exec_child",
                "--nocapture",
            ])
            .env("LAUNCH_STDIN_CLOSED_EXEC", "1")
            .env("LAUNCH_STDIN_PROBE_RECORD", &record)
            .env("XDG_RUNTIME_DIR", &runtime_base)
            .env("HOME", scratch.path())
            .spawn()
    })
    .expect("spawn closed exec child");
    let spawned_pid = child.id();
    let output = child.wait_with_output().expect("wait closed exec child");
    assert!(
        output.status.success(),
        "closed exec child failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let (pid, kind, devnull, data) = parse_probe_record(&record);
    assert_eq!(pid, spawned_pid, "exec must keep PID");
    assert_eq!(kind, "char");
    assert!(devnull, "fd 0 must be /dev/null");
    assert!(data.is_empty(), "fd 0 must read EOF");
}

#[test]
#[ignore]
#[cfg(unix)]
fn launch_stdin_closed_exec_child() {
    if std::env::var_os("LAUNCH_STDIN_CLOSED_EXEC").is_none() {
        return;
    }
    unsafe {
        close(0);
    }
    let runtime = LaunchRuntime::create().expect("create launch runtime");
    let test_bin = std::env::current_exe()
        .expect("current test executable")
        .to_string_lossy()
        .into_owned();
    let args = vec![
        "--ignored".to_string(),
        "--exact".to_string(),
        "launch_stdin_probe_child".to_string(),
        "--nocapture".to_string(),
    ];
    let error = runtime.exec_with_prefix(&test_bin, &[], &args, None, StdinPolicy::Null);
    panic!("exec unexpectedly returned: {}", error);
}

#[test]
#[cfg(unix)]
fn launch_stdin_null_missing_executable_preserves_classification() {
    let scratch = TempRoot::from_fixture("launch-stdin-null-missing");
    let runtime_base = runtime_base(&scratch, "runtime");
    let missing = scratch.path().join("missing-emulator");
    let test_bin = std::env::current_exe().expect("current test executable");
    let output = with_command_lock(|| {
        Command::new(test_bin)
            .args([
                "--ignored",
                "--exact",
                "launch_stdin_null_missing_child",
                "--nocapture",
            ])
            .env("LAUNCH_STDIN_NULL_MISSING", "1")
            .env("LAUNCH_STDIN_NULL_MISSING_PROGRAM", &missing)
            .env("XDG_RUNTIME_DIR", &runtime_base)
            .env("HOME", scratch.path())
            .output()
    })
    .expect("run null missing child");
    assert!(
        output.status.success(),
        "null missing child failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
#[ignore]
#[cfg(unix)]
fn launch_stdin_null_missing_child() {
    if std::env::var_os("LAUNCH_STDIN_NULL_MISSING").is_none() {
        return;
    }
    let program = std::env::var("LAUNCH_STDIN_NULL_MISSING_PROGRAM").expect("missing program");
    let runtime = LaunchRuntime::create().expect("create launch runtime");
    let root = runtime.path().to_path_buf();
    let error = runtime.exec_with_prefix(&program, &[], &[], None, StdinPolicy::Null);
    assert_eq!(
        error,
        LaunchError::MissingExecutable {
            program: program.clone(),
        }
    );
    assert_eq!(error.code(), "exec_failed");
    assert_eq!(
        error.to_string(),
        format!("emulator executable \"{}\" does not exist", program)
    );
    assert!(!root.exists());
}

#[test]
#[cfg(unix)]
fn launch_stdin_null_path_search_skips_non_executable_entry() {
    let scratch = TempRoot::from_fixture("launch-stdin-null-path");
    let runtime_base = runtime_base(&scratch, "runtime");
    let first = scratch.path().join("first");
    fs::create_dir(&first).expect("create first PATH dir");
    fs::write(first.join("emulator"), b"#!/bin/sh\nexit 99\n").expect("write non-executable");
    fs::set_permissions(first.join("emulator"), fs::Permissions::from_mode(0o644))
        .expect("chmod non-executable");
    let second = scratch.path().join("second");
    fs::create_dir(&second).expect("create second PATH dir");
    let record = scratch.path().join("recorded");
    write_executable(
        &second.join("emulator"),
        format!(
            "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"{}\"\nexit 5\n",
            record.display()
        ),
    );
    let path_value = format!("{}:{}", first.display(), second.display());
    let test_bin = std::env::current_exe().expect("current test executable");
    let output = with_command_lock(|| {
        Command::new(test_bin)
            .args([
                "--ignored",
                "--exact",
                "launch_path_search_child",
                "--nocapture",
            ])
            .env("LAUNCH_PATH_CHILD_MODE", "null-two-entry")
            .env("PATH", &path_value)
            .env("XDG_RUNTIME_DIR", &runtime_base)
            .env("HOME", scratch.path())
            .output()
    })
    .expect("run null PATH child");
    assert_eq!(
        output.status.code(),
        Some(5),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(fs::read_to_string(&record).expect("read record"), "probe\n");
}

#[test]
fn launch_exec_searches_path_past_non_executable_entry() {
    let scratch = TempRoot::from_fixture("launch-path-two-entry");
    let runtime_base = runtime_base(&scratch, "runtime");
    let first = scratch.path().join("first");
    fs::create_dir(&first).expect("create first PATH dir");
    fs::write(first.join("emulator"), b"#!/bin/sh\nexit 99\n").expect("write non-executable");
    #[cfg(unix)]
    fs::set_permissions(first.join("emulator"), fs::Permissions::from_mode(0o644))
        .expect("chmod non-executable");
    let second = scratch.path().join("second");
    fs::create_dir(&second).expect("create second PATH dir");
    let record = scratch.path().join("recorded");
    write_executable(
        &second.join("emulator"),
        format!(
            "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"{}\"\nexit 5\n",
            record.display()
        ),
    );
    let path_value = format!("{}:{}", first.display(), second.display());
    let executable = std::env::current_exe().expect("current test executable");
    let output = with_command_lock(|| {
        Command::new(executable)
            .args([
                "--ignored",
                "--exact",
                "launch_path_search_child",
                "--nocapture",
            ])
            .env("LAUNCH_PATH_CHILD_MODE", "two-entry")
            .env("PATH", &path_value)
            .env("XDG_RUNTIME_DIR", &runtime_base)
            .env("HOME", scratch.path())
            .output()
    })
    .expect("run path search child");
    assert_eq!(
        output.status.code(),
        Some(5),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(fs::read_to_string(&record).expect("read record"), "probe\n");
}

#[test]
fn launch_exec_skips_inaccessible_path_directory() {
    let scratch = TempRoot::from_fixture("launch-path-denied-dir");
    let runtime_base = runtime_base(&scratch, "runtime");
    let blocked = scratch.path().join("blocked");
    fs::create_dir(&blocked).expect("create blocked PATH dir");
    #[cfg(unix)]
    fs::set_permissions(&blocked, fs::Permissions::from_mode(0o600))
        .expect("remove search permission from blocked dir");
    let second = scratch.path().join("second");
    fs::create_dir(&second).expect("create valid PATH dir");
    let record = scratch.path().join("recorded");
    write_executable(
        &second.join("emulator"),
        format!(
            "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"{}\"\nexit 3\n",
            record.display()
        ),
    );
    let path_value = format!("{}:{}", blocked.display(), second.display());
    let executable = std::env::current_exe().expect("current test executable");
    let mut command = Command::new(executable);
    command
        .args([
            "--ignored",
            "--exact",
            "launch_path_search_child",
            "--nocapture",
        ])
        .env("LAUNCH_PATH_CHILD_MODE", "permission-denied-entry")
        .env("PATH", &path_value)
        .env("XDG_RUNTIME_DIR", &runtime_base)
        .env("HOME", scratch.path());
    #[cfg(unix)]
    if fs::metadata(scratch.path())
        .expect("scratch metadata")
        .uid()
        == 0
    {
        fs::set_permissions(&runtime_base, fs::Permissions::from_mode(0o777))
            .expect("make runtime base accessible");
        fs::set_permissions(scratch.path(), fs::Permissions::from_mode(0o777))
            .expect("make scratch accessible");
        command.uid(65534).gid(65534);
    }
    let output = with_command_lock(|| command.output()).expect("run denied PATH child");
    assert_eq!(
        output.status.code(),
        Some(3),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(fs::read_to_string(&record).expect("read record"), "probe\n");
}

#[test]
fn launch_exec_handles_empty_path_component() {
    let scratch = TempRoot::from_fixture("launch-path-empty-component");
    let runtime_base = runtime_base(&scratch, "runtime");
    let work = scratch.path().join("work");
    fs::create_dir(&work).expect("create work dir");
    let record = scratch.path().join("recorded");
    write_executable(
        &work.join("emulator"),
        format!(
            "#!/bin/sh\nprintf 'ran\\n' > \"{}\"\nexit 4\n",
            record.display()
        ),
    );
    let path_value = format!(":{}", scratch.path().join("missing").display());
    let executable = std::env::current_exe().expect("current test executable");
    let output = with_command_lock(|| {
        Command::new(executable)
            .args([
                "--ignored",
                "--exact",
                "launch_path_search_child",
                "--nocapture",
            ])
            .current_dir(&work)
            .env("LAUNCH_PATH_CHILD_MODE", "empty-component")
            .env("PATH", &path_value)
            .env("XDG_RUNTIME_DIR", &runtime_base)
            .env("HOME", scratch.path())
            .output()
    })
    .expect("run empty PATH child");
    assert_eq!(
        output.status.code(),
        Some(4),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(fs::read_to_string(&record).expect("read record"), "ran\n");
}

#[test]
fn launch_exec_uses_default_path_when_path_unset() {
    let scratch = TempRoot::from_fixture("launch-path-default");
    let runtime_base = runtime_base(&scratch, "runtime");
    let executable = std::env::current_exe().expect("current test executable");
    let output = with_command_lock(|| {
        Command::new(executable)
            .args([
                "--ignored",
                "--exact",
                "launch_path_search_child",
                "--nocapture",
            ])
            .env("LAUNCH_PATH_CHILD_MODE", "default")
            .env("XDG_RUNTIME_DIR", &runtime_base)
            .env("HOME", scratch.path())
            .env_remove("PATH")
            .output()
    })
    .expect("run default PATH child");
    assert_eq!(
        output.status.code(),
        Some(6),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
#[ignore]
fn launch_path_search_child() {
    let Some(mode) = std::env::var_os("LAUNCH_PATH_CHILD_MODE") else {
        return;
    };
    let mode = mode.to_string_lossy();
    let runtime = LaunchRuntime::create().expect("create launch runtime");
    let error = match mode.as_ref() {
        "two-entry" | "permission-denied-entry" => {
            runtime.exec("emulator", &["probe".to_string()], None)
        }
        "null-two-entry" => runtime.exec_with_prefix(
            "emulator",
            &[],
            &["probe".to_string()],
            None,
            StdinPolicy::Null,
        ),
        "empty-component" => runtime.exec("emulator", &[], None),
        "default" => runtime.exec("sh", &["-c".to_string(), "exit 6".to_string()], None),
        other => panic!("unknown path child mode {:?}", other),
    };
    panic!("exec unexpectedly returned: {}", error);
}

#[test]
#[cfg(unix)]
fn launch_exec_substitutes_non_utf8_rom_bytes() {
    let scratch = TempRoot::from_fixture("launch-non-utf8-rom");
    let runtime_base = runtime_base(&scratch, "runtime");
    let script = scratch.path().join("record-emulator");
    let record = scratch.path().join("recorded");
    write_executable(
        &script,
        format!(
            "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"{}\"\nexit 9\n",
            record.display()
        ),
    );
    let rom = scratch
        .path()
        .join(OsString::from_vec(b"rom-\xff.nes".to_vec()));
    let executable = std::env::current_exe().expect("current test executable");
    let output = with_command_lock(|| {
        Command::new(executable)
            .args([
                "--ignored",
                "--exact",
                "launch_non_utf8_child",
                "--nocapture",
            ])
            .env("LAUNCH_CHILD_PROGRAM", &script)
            .env("LAUNCH_CHILD_ROM", &rom)
            .env("XDG_RUNTIME_DIR", &runtime_base)
            .env("HOME", scratch.path())
            .output()
    })
    .expect("run non-utf8 child");
    assert_eq!(
        output.status.code(),
        Some(9),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let recorded = fs::read(&record).expect("read record");
    let mut expected = b"--rom=".to_vec();
    expected.extend_from_slice(rom.as_os_str().as_bytes());
    expected.push(b'\n');
    expected.extend_from_slice(rom.as_os_str().as_bytes());
    expected.push(b'\n');
    assert_eq!(recorded, expected);
}

#[test]
#[ignore]
fn launch_non_utf8_child() {
    let Some(program) = std::env::var_os("LAUNCH_CHILD_PROGRAM") else {
        return;
    };
    let program = PathBuf::from(program).to_string_lossy().into_owned();
    let rom = PathBuf::from(std::env::var_os("LAUNCH_CHILD_ROM").expect("rom path"));
    let runtime = LaunchRuntime::create().expect("create launch runtime");
    let error = runtime.exec(
        &program,
        &["--rom=%ROM%".to_string(), "%ROM%".to_string()],
        Some(&rom),
    );
    panic!("exec unexpectedly returned: {}", error);
}

#[cfg(target_os = "linux")]
fn sweep_parent(scratch: &TempRoot, name: &str) -> (PathBuf, PathBuf) {
    let base = runtime_base(scratch, name);
    let nitropod = base.join("nitropod");
    fs::create_dir(&nitropod).expect("create nitropod parent");
    fs::set_permissions(&nitropod, fs::Permissions::from_mode(0o700))
        .expect("set nitropod parent permissions");
    (base, nitropod)
}

#[cfg(target_os = "linux")]
fn process_start_time(pid: u32) -> Option<u64> {
    let stat = fs::read_to_string(format!("/proc/{}/stat", pid)).ok()?;
    let closing = stat.rfind(')')?;
    stat.get(closing + 1..)?
        .split_whitespace()
        .nth(19)?
        .parse()
        .ok()
}

#[cfg(target_os = "linux")]
fn write_owner_record(directory: &Path, pid: u32, start_time: u64) {
    fs::write(
        directory.join(OWNER_RECORD_FILE),
        format!("{} {}\n", pid, start_time),
    )
    .expect("write owner record");
}

#[cfg(unix)]
fn set_mtime_minutes_ago(path: &Path, minutes: u64) {
    let file = fs::File::open(path).expect("open directory for mtime");
    let modified = SystemTime::now() - Duration::from_secs(minutes * 60);
    file.set_modified(modified).expect("set modification time");
}

#[cfg(target_os = "linux")]
struct ChildGuard(Child);

#[cfg(target_os = "linux")]
impl ChildGuard {
    fn start() -> Self {
        let executable = std::env::current_exe().expect("current test executable");
        let child = with_command_lock(|| {
            Command::new(executable)
                .args([
                    "--ignored",
                    "--exact",
                    "launch_sweep_sleep_child",
                    "--nocapture",
                ])
                .env("LAUNCH_SWEEP_SLEEP_CHILD", "1")
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
        })
        .expect("spawn sleeping child");
        Self(child)
    }

    fn pid(&self) -> u32 {
        self.0.id()
    }

    fn kill_and_wait(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[cfg(target_os = "linux")]
impl Drop for ChildGuard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[cfg(unix)]
fn assert_sweep_child_success(output: &std::process::Output) {
    assert!(
        output.status.success(),
        "sweep child failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        output.stderr.is_empty(),
        "unexpected sweep child stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
#[cfg(target_os = "linux")]
fn launch_sweep_removes_directory_owned_by_exited_child() {
    let scratch = TempRoot::from_fixture("launch-sweep-exited");
    let (xdg, nitropod) = sweep_parent(&scratch, "xdg");
    let mut child = ChildGuard::start();
    let pid = child.pid();
    let start_time = process_start_time(pid).expect("child start time");
    child.kill_and_wait();

    let stale = nitropod.join("run-exited-child");
    fs::create_dir(&stale).expect("create stale directory");
    fs::write(stale.join("sentinel.txt"), b"stale").expect("write stale sentinel");
    write_owner_record(&stale, pid, start_time);

    let output = spawn_runtime_child("configured", &xdg, &scratch);
    assert_sweep_child_success(&output);
    assert!(!stale.exists());
}

#[test]
#[cfg(target_os = "linux")]
fn launch_sweep_keeps_directory_owned_by_live_child_until_it_exits() {
    let scratch = TempRoot::from_fixture("launch-sweep-live");
    let (xdg, nitropod) = sweep_parent(&scratch, "xdg");
    let mut child = ChildGuard::start();
    let pid = child.pid();
    let start_time = process_start_time(pid).expect("child start time");

    let live = nitropod.join("run-live-child");
    fs::create_dir(&live).expect("create live-owned directory");
    write_owner_record(&live, pid, start_time);

    let output = spawn_runtime_child("configured", &xdg, &scratch);
    assert_sweep_child_success(&output);
    assert!(live.exists());

    child.kill_and_wait();
    let output = spawn_runtime_child("configured", &xdg, &scratch);
    assert_sweep_child_success(&output);
    assert!(!live.exists());
}

#[test]
#[cfg(target_os = "linux")]
fn launch_sweep_treats_mismatched_start_time_as_gone() {
    let scratch = TempRoot::from_fixture("launch-sweep-reused-pid");
    let (xdg, nitropod) = sweep_parent(&scratch, "xdg");
    let pid = std::process::id();
    let start_time = process_start_time(pid).expect("self start time");

    let reused = nitropod.join("run-reused-pid");
    fs::create_dir(&reused).expect("create reused-pid directory");
    write_owner_record(&reused, pid, start_time.wrapping_add(1));

    let live = nitropod.join("run-current-owner");
    fs::create_dir(&live).expect("create current-owner directory");
    write_owner_record(&live, pid, start_time);

    let output = spawn_runtime_child("configured", &xdg, &scratch);
    assert_sweep_child_success(&output);
    assert!(!reused.exists());
    assert!(live.exists());
}

#[test]
#[cfg(target_os = "linux")]
fn launch_sweep_keeps_recent_ownerless_directory_and_removes_expired_one() {
    let scratch = TempRoot::from_fixture("launch-sweep-ownerless");
    let (xdg, nitropod) = sweep_parent(&scratch, "xdg");
    let directory = nitropod.join("run-ownerless");
    fs::create_dir(&directory).expect("create ownerless directory");

    let output = spawn_runtime_child("configured", &xdg, &scratch);
    assert_sweep_child_success(&output);
    assert!(directory.exists());

    set_mtime_minutes_ago(&directory, 11);
    let output = spawn_runtime_child("configured", &xdg, &scratch);
    assert_sweep_child_success(&output);
    assert!(!directory.exists());
}

#[test]
#[cfg(target_os = "linux")]
fn launch_sweep_removes_directory_without_touching_symlink_target() {
    let scratch = TempRoot::from_fixture("launch-sweep-symlink-target");
    let (xdg, nitropod) = sweep_parent(&scratch, "xdg");
    let mut child = ChildGuard::start();
    let pid = child.pid();
    let start_time = process_start_time(pid).expect("child start time");
    child.kill_and_wait();

    let target = scratch.path().join("outside-target.txt");
    fs::write(&target, b"outside-bytes").expect("write outside target");
    let stale = nitropod.join("run-containing-link");
    fs::create_dir(&stale).expect("create stale directory");
    write_owner_record(&stale, pid, start_time);
    symlink(&target, stale.join("inside-link")).expect("symlink outside target");

    let output = spawn_runtime_child("configured", &xdg, &scratch);
    assert_sweep_child_success(&output);
    assert!(!stale.exists());
    assert_eq!(
        fs::read(&target).expect("read outside target"),
        b"outside-bytes"
    );
}

#[test]
#[cfg(target_os = "linux")]
fn launch_sweep_skips_run_symlink_and_non_directory_entries() {
    let scratch = TempRoot::from_fixture("launch-sweep-symlink-entry");
    let (xdg, nitropod) = sweep_parent(&scratch, "xdg");
    let target = scratch.path().join("symlink-target-dir");
    fs::create_dir(&target).expect("create symlink target directory");
    fs::write(target.join("sentinel.txt"), b"keep").expect("write target sentinel");
    set_mtime_minutes_ago(&target, 11);

    let link = nitropod.join("run-symlink-entry");
    symlink(&target, &link).expect("create run symlink");
    let regular_file = nitropod.join("run-regular-file");
    fs::write(&regular_file, b"file-sentinel").expect("write run regular file");

    let output = spawn_runtime_child("configured", &xdg, &scratch);
    assert_sweep_child_success(&output);
    let link_metadata = fs::symlink_metadata(&link).expect("run symlink metadata");
    assert!(link_metadata.file_type().is_symlink());
    assert_eq!(fs::read_link(&link).expect("read run symlink"), target);
    assert_eq!(
        fs::read(target.join("sentinel.txt")).expect("read target sentinel"),
        b"keep"
    );
    assert_eq!(
        fs::read(&regular_file).expect("read run regular file"),
        b"file-sentinel"
    );
}

#[test]
#[cfg(target_os = "linux")]
fn launch_sweep_keeps_expired_directory_with_unreadable_owner_record() {
    let scratch = TempRoot::from_fixture("launch-sweep-unreadable-old");
    let (xdg, nitropod) = sweep_parent(&scratch, "xdg");

    let record_directory_owner = nitropod.join("run-old-owner-record-directory");
    fs::create_dir(&record_directory_owner).expect("create old owner-record-directory launch");
    let record_directory = record_directory_owner.join(OWNER_RECORD_FILE);
    fs::create_dir(&record_directory).expect("create owner record as directory");
    set_mtime_minutes_ago(&record_directory_owner, 11);

    let permission_denied_owner = if fs::metadata(scratch.path())
        .expect("scratch metadata")
        .uid()
        == 0
    {
        None
    } else {
        let directory = nitropod.join("run-old-owner-record-denied");
        fs::create_dir(&directory).expect("create old permission-denied launch");
        let record = directory.join(OWNER_RECORD_FILE);
        fs::write(&record, b"live-owner").expect("write unreadable owner record");
        fs::set_permissions(&record, fs::Permissions::from_mode(0o000))
            .expect("remove owner record read permissions");
        set_mtime_minutes_ago(&directory, 11);
        Some((directory, record))
    };

    let output = spawn_runtime_child("configured", &xdg, &scratch);
    assert!(
        output.status.success(),
        "sweep child failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains(&record_directory.to_string_lossy().to_string()),
        "stderr missing unreadable owner-record path: {}",
        stderr
    );
    assert!(
        stderr.contains("Is a directory"),
        "stderr missing unreadable owner-record reason: {}",
        stderr
    );
    assert!(record_directory_owner.exists());
    if let Some((directory, record)) = permission_denied_owner {
        assert!(
            stderr.contains(&record.to_string_lossy().to_string()),
            "stderr missing permission-denied owner-record path: {}",
            stderr
        );
        assert!(
            stderr.contains("Permission denied"),
            "stderr missing permission-denied owner-record reason: {}",
            stderr
        );
        assert!(directory.exists());
        fs::set_permissions(&record, fs::Permissions::from_mode(0o600))
            .expect("restore owner record permissions");
    }
}

#[test]
#[cfg(target_os = "linux")]
fn launch_sweep_processes_at_most_64_directories_per_run() {
    let scratch = TempRoot::from_fixture("launch-sweep-cap");
    let (xdg, nitropod) = sweep_parent(&scratch, "xdg");
    let mut child = ChildGuard::start();
    let pid = child.pid();
    let start_time = process_start_time(pid).expect("child start time");
    child.kill_and_wait();

    for index in 0..70 {
        let directory = nitropod.join(format!("run-cap-{:02}", index));
        fs::create_dir(&directory).expect("create cap directory");
        write_owner_record(&directory, pid, start_time);
    }

    let output = spawn_runtime_child("configured", &xdg, &scratch);
    assert_sweep_child_success(&output);
    let remaining = fs::read_dir(&nitropod)
        .expect("read nitropod parent")
        .filter_map(|entry| entry.ok())
        .filter(|entry| {
            entry
                .file_name()
                .to_str()
                .is_some_and(|name| name.starts_with("run-cap-"))
        })
        .count();
    assert_eq!(remaining, 6);
}

#[test]
#[cfg(target_os = "linux")]
fn launch_sweep_reports_unreadable_entry_and_preserves_exec_exit_and_signal_status() {
    let scratch = TempRoot::from_fixture("launch-sweep-unreadable-exit");
    let (xdg, nitropod) = sweep_parent(&scratch, "xdg");
    let unreadable = nitropod.join("run-unreadable");
    fs::create_dir(&unreadable).expect("create unreadable directory");
    let unreadable_record = unreadable.join(OWNER_RECORD_FILE);
    fs::create_dir(&unreadable_record).expect("create unreadable owner record entry");
    let permission_denied = if fs::metadata(scratch.path())
        .expect("scratch metadata")
        .uid()
        == 0
    {
        None
    } else {
        let directory = nitropod.join("run-unreadable-permissions");
        fs::create_dir(&directory).expect("create permission-denied directory");
        fs::set_permissions(&directory, fs::Permissions::from_mode(0o000))
            .expect("remove directory permissions");
        Some(directory)
    };

    let stub = scratch.path().join("stub-emulator.sh");
    write_executable(
        &stub,
        "#!/bin/sh\ncase \"$1\" in\n0) exit 0 ;;\n3) exit 3 ;;\nsignal) kill -TERM $$ ;;\n*) exit 99 ;;\nesac\n",
    );

    let executable = std::env::current_exe().expect("current test executable");
    let mut previous_launch: Option<PathBuf> = None;
    for (mode, expected_code, expected_signal) in [
        ("0", Some(0), None),
        ("3", Some(3), None),
        ("signal", None, Some(15)),
    ] {
        let launch_record = scratch.path().join(format!("launch-dir-{mode}"));
        let output = with_command_lock(|| {
            Command::new(&executable)
                .args([
                    "--ignored",
                    "--exact",
                    "launch_sweep_exec_child",
                    "--nocapture",
                ])
                .env("LAUNCH_CHILD_PROGRAM", &stub)
                .env("LAUNCH_CHILD_EXIT_MODE", mode)
                .env("LAUNCH_CHILD_LAUNCH_DIR_RECORD", &launch_record)
                .env("XDG_RUNTIME_DIR", &xdg)
                .env("HOME", scratch.path())
                .output()
        })
        .expect("run sweep exec child");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains("nitropod launch sweep failed"),
            "stderr missing sweep error for mode {}: {}",
            mode,
            stderr
        );
        assert!(
            stderr.contains(&unreadable_record.to_string_lossy().to_string()),
            "stderr missing error path for mode {}: {}",
            mode,
            stderr
        );
        assert!(
            stderr.contains("Is a directory"),
            "stderr missing error reason for mode {}: {}",
            mode,
            stderr
        );
        if let Some(directory) = &permission_denied {
            let denied_record = directory.join(OWNER_RECORD_FILE);
            assert!(
                stderr.contains(&denied_record.to_string_lossy().to_string()),
                "stderr missing permission-denied path for mode {}: {}",
                mode,
                stderr
            );
            assert!(
                stderr.contains("Permission denied"),
                "stderr missing permission-denied reason for mode {}: {}",
                mode,
                stderr
            );
        }
        if let Some(code) = expected_code {
            assert_eq!(
                output.status.code(),
                Some(code),
                "mode {} stderr: {}",
                mode,
                stderr
            );
        }
        if let Some(signal) = expected_signal {
            assert_eq!(
                output.status.code(),
                None,
                "mode {} stderr: {}",
                mode,
                stderr
            );
            assert_eq!(
                output.status.signal(),
                Some(signal),
                "mode {} stderr: {}",
                mode,
                stderr
            );
        }
        let launch_dir =
            PathBuf::from(fs::read_to_string(&launch_record).expect("read launch dir record"));
        if let Some(previous) = previous_launch.replace(launch_dir) {
            assert!(
                !previous.exists(),
                "previous launch directory was not swept: {}",
                previous.display()
            );
        }
        assert!(unreadable.exists());
    }
    if let Some(directory) = permission_denied {
        assert!(directory.exists());
        fs::set_permissions(&directory, fs::Permissions::from_mode(0o700))
            .expect("restore permission-denied directory permissions");
    }
}

#[test]
#[cfg(all(unix, not(target_os = "linux")))]
fn launch_sweep_is_noop_on_non_linux_targets() {
    let scratch = TempRoot::from_fixture("launch-sweep-noop");
    let xdg = runtime_base(&scratch, "xdg");
    let nitropod = xdg.join("nitropod");
    fs::create_dir(&nitropod).expect("create nitropod parent");
    fs::set_permissions(&nitropod, fs::Permissions::from_mode(0o700))
        .expect("set nitropod parent permissions");
    let stale = nitropod.join("run-ownerless-old");
    fs::create_dir(&stale).expect("create stale directory");
    set_mtime_minutes_ago(&stale, 11);

    let output = spawn_runtime_child("configured", &xdg, &scratch);
    assert_sweep_child_success(&output);
    assert!(stale.exists());
}

#[test]
#[ignore]
#[cfg(target_os = "linux")]
fn launch_sweep_sleep_child() {
    if std::env::var_os("LAUNCH_SWEEP_SLEEP_CHILD").is_none() {
        return;
    }
    std::thread::sleep(Duration::from_secs(60));
}

#[test]
#[ignore]
fn launch_sweep_exec_child() {
    let Some(program) = std::env::var_os("LAUNCH_CHILD_PROGRAM") else {
        return;
    };
    let mode = std::env::var("LAUNCH_CHILD_EXIT_MODE").expect("exit mode");
    let runtime = LaunchRuntime::create().expect("create launch runtime");
    if let Some(record) = std::env::var_os("LAUNCH_CHILD_LAUNCH_DIR_RECORD") {
        fs::write(record, runtime.path().to_string_lossy().as_bytes())
            .expect("record launch directory");
    }
    let program = PathBuf::from(program).to_string_lossy().into_owned();
    let error = runtime.exec(&program, &[mode], None);
    panic!("exec unexpectedly returned: {}", error);
}
