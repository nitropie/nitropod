//! LaunchPlan env and ensure_dirs expansion and execve tests.

use nitropod::launch::{LaunchError, LaunchRuntime};
use nitropod::{evaluate, handler_for, Root, StdinPolicy};

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        let sequence = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "nitropod-launch-env-{}-{}-{}",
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
fn prepare_env_and_dirs_expands_tilde_and_creates_dirs() {
    let dir = TempDir::new("expand");
    let fake_home = dir.path().join("home");
    let abs_dir = dir.path().join("absolute-save");
    let mut env = BTreeMap::new();
    env.insert("HOME".to_string(), "~/saves/quake2".to_string());
    env.insert("EXACT".to_string(), "~".to_string());
    env.insert("OTHER".to_string(), "~other/keep".to_string());
    env.insert("ABS".to_string(), "/opt/data".to_string());
    let ensure_dirs = vec![
        PathBuf::from("~/saves/quake2"),
        PathBuf::from("~"),
        abs_dir.clone(),
    ];

    let resolved = LaunchRuntime::prepare_env_and_dirs_with_home(
        &env,
        &ensure_dirs,
        Some(fake_home.as_os_str()),
    )
    .expect("prepare succeeds");

    let expected_save = fake_home.join("saves/quake2");
    assert!(fake_home.is_dir());
    assert!(expected_save.is_dir());
    assert!(abs_dir.is_dir());
    assert_eq!(
        resolved.get("HOME").map(String::as_str),
        Some(expected_save.to_string_lossy().as_ref())
    );
    assert_eq!(
        resolved.get("EXACT").map(String::as_str),
        Some(fake_home.to_string_lossy().as_ref())
    );
    assert_eq!(
        resolved.get("OTHER").map(String::as_str),
        Some("~other/keep")
    );
    assert_eq!(resolved.get("ABS").map(String::as_str), Some("/opt/data"));
}

#[test]
fn prepare_env_and_dirs_rejects_bad_home_and_invalid_entries() {
    let dir = TempDir::new("reject");
    let abs_dir = dir.path().join("abs");
    let empty_env = BTreeMap::new();
    let tilde_dir = vec![PathBuf::from("~/saves/q2")];

    for (label, home) in [
        ("unset", None),
        ("empty", Some(OsStr::new(""))),
        ("relative", Some(OsStr::new("relative/home"))),
    ] {
        let error = LaunchRuntime::prepare_env_and_dirs_with_home(&empty_env, &tilde_dir, home)
            .expect_err(&format!("expected failure for HOME={label}"));
        assert_eq!(error.code(), "config_error", "case {label}");
        assert!(
            matches!(error, LaunchError::EnvSetup { .. }),
            "case {label}"
        );
    }

    let mut tilde_env = BTreeMap::new();
    tilde_env.insert("SAVE".to_string(), "~/saves/q2".to_string());
    let error = LaunchRuntime::prepare_env_and_dirs_with_home(&tilde_env, &[], None)
        .expect_err("unset HOME with ~/ env value");
    assert_eq!(error.code(), "config_error");

    LaunchRuntime::prepare_env_and_dirs_with_home(&empty_env, std::slice::from_ref(&abs_dir), None)
        .expect("no tilde must not require HOME");
    assert!(abs_dir.is_dir());

    let error = LaunchRuntime::prepare_env_and_dirs_with_home(
        &empty_env,
        &[PathBuf::from("")],
        Some(dir.path().as_os_str()),
    )
    .expect_err("empty ensure_dirs entry");
    assert_eq!(error.code(), "config_error");

    #[cfg(unix)]
    {
        use std::ffi::OsString;
        use std::os::unix::ffi::OsStringExt;
        let nul_path = PathBuf::from(OsString::from_vec(b"/tmp/a\0b".to_vec()));
        let error = LaunchRuntime::prepare_env_and_dirs_with_home(
            &empty_env,
            &[nul_path],
            Some(dir.path().as_os_str()),
        )
        .expect_err("NUL ensure_dirs entry");
        assert_eq!(error.code(), "config_error");
    }

    for (key, value) in [
        ("", "value"),
        ("BAD=KEY", "value"),
        ("BAD\0KEY", "value"),
        ("GOOD", "bad\0value"),
    ] {
        let mut bad_env = BTreeMap::new();
        bad_env.insert(key.to_string(), value.to_string());
        let error = LaunchRuntime::prepare_env_and_dirs_with_home(
            &bad_env,
            &[],
            Some(dir.path().as_os_str()),
        )
        .expect_err(&format!("expected failure for env {key:?}={value:?}"));
        assert_eq!(error.code(), "config_error");
    }
}

#[cfg(unix)]
#[test]
fn exec_with_env_applies_expanded_env_and_creates_dirs_in_child() {
    let dir = TempDir::new("exec");
    let fake_home = dir.path().join("home");
    let runtime_base = dir.path().join("runtime");
    fs::create_dir_all(&runtime_base).expect("create runtime base");
    fs::set_permissions(&runtime_base, fs::Permissions::from_mode(0o700)).expect("chmod runtime");
    let record = dir.path().join("record.txt");
    let stub = dir.path().join("stub.sh");
    fs::write(
        &stub,
        concat!(
            "#!/bin/sh\n",
            "printf 'HOME=%s\\n' \"$HOME\" > \"$STUB_RECORD\"\n",
            "printf 'SAVE=%s\\n' \"$SAVE_DIR\" >> \"$STUB_RECORD\"\n",
            "printf 'KEEP=%s\\n' \"$KEEP_VAR\" >> \"$STUB_RECORD\"\n",
            "printf 'OVER=%s\\n' \"$OVERRIDE_VAR\" >> \"$STUB_RECORD\"\n",
            "if [ -d \"$HOME\" ]; then printf 'DIR=yes\\n' >> \"$STUB_RECORD\"; else printf 'DIR=no\\n' >> \"$STUB_RECORD\"; fi\n",
            "exit 0\n",
        ),
    )
    .expect("write stub");
    fs::set_permissions(&stub, fs::Permissions::from_mode(0o755)).expect("chmod stub");

    let exe = std::env::current_exe().expect("current exe");
    let output = Command::new(exe)
        .args([
            "--ignored",
            "--exact",
            "launch_env_exec_child",
            "--nocapture",
        ])
        .env("TEST_MODE", "ok")
        .env("TEST_RUNTIME", &runtime_base)
        .env("TEST_STUB", &stub)
        .env("STUB_RECORD", &record)
        .env("HOME", &fake_home)
        .env("KEEP_VAR", "inherited")
        .env("OVERRIDE_VAR", "before")
        .output()
        .expect("spawn child");
    assert!(
        output.status.success(),
        "child stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let expected_home = fake_home.join("saves/quake2");
    assert!(expected_home.is_dir());
    let recorded = fs::read_to_string(&record).expect("read record");
    assert_eq!(
        recorded,
        format!(
            "HOME={}\nSAVE={}\nKEEP=inherited\nOVER=after\nDIR=yes\n",
            expected_home.display(),
            expected_home.display()
        )
    );
}

#[cfg(unix)]
#[test]
fn exec_with_env_failure_does_not_mutate_parent_env_or_run_stub() {
    let dir = TempDir::new("exec-fail");
    let runtime_base = dir.path().join("runtime");
    fs::create_dir_all(&runtime_base).expect("create runtime base");
    fs::set_permissions(&runtime_base, fs::Permissions::from_mode(0o700)).expect("chmod runtime");
    let record = dir.path().join("record.txt");
    let stub = dir.path().join("stub.sh");
    fs::write(&stub, "#!/bin/sh\necho ran > \"$STUB_RECORD\"\n").expect("write stub");
    fs::set_permissions(&stub, fs::Permissions::from_mode(0o755)).expect("chmod stub");

    let exe = std::env::current_exe().expect("current exe");
    let unset_output = Command::new(&exe)
        .args([
            "--ignored",
            "--exact",
            "launch_env_exec_child",
            "--nocapture",
        ])
        .env("TEST_MODE", "unset_home")
        .env("TEST_RUNTIME", &runtime_base)
        .env("TEST_STUB", &stub)
        .env("STUB_RECORD", &record)
        .env_remove("HOME")
        .output()
        .expect("spawn unset_home child");
    assert!(
        unset_output.status.success(),
        "child stderr: {}",
        String::from_utf8_lossy(&unset_output.stderr)
    );
    assert!(!record.exists(), "stub must not run when HOME is unset");

    let missing_output = Command::new(&exe)
        .args([
            "--ignored",
            "--exact",
            "launch_env_exec_child",
            "--nocapture",
        ])
        .env("TEST_MODE", "missing_exec")
        .env("TEST_RUNTIME", &runtime_base)
        .env("TEST_STUB", dir.path().join("does-not-exist"))
        .env("HOME", dir.path().join("home"))
        .env("OVERRIDE_VAR", "before")
        .output()
        .expect("spawn missing_exec child");
    assert!(
        missing_output.status.success(),
        "child stderr: {}",
        String::from_utf8_lossy(&missing_output.stderr)
    );
}

#[cfg(unix)]
#[test]
#[ignore]
fn launch_env_exec_child() {
    let mode = std::env::var("TEST_MODE").expect("TEST_MODE");
    let runtime_base = PathBuf::from(std::env::var("TEST_RUNTIME").expect("TEST_RUNTIME"));
    let stub = std::env::var("TEST_STUB").expect("TEST_STUB");
    let runtime = LaunchRuntime::create_under(&runtime_base).expect("create runtime");
    let mut env = BTreeMap::new();
    match mode.as_str() {
        "ok" => {
            env.insert("HOME".to_string(), "~/saves/quake2".to_string());
            env.insert("SAVE_DIR".to_string(), "~/saves/quake2".to_string());
            env.insert("OVERRIDE_VAR".to_string(), "after".to_string());
            let ensure_dirs = vec![PathBuf::from("~/saves/quake2")];
            let err = runtime.exec_with_env(
                &stub,
                &[],
                &[],
                None,
                StdinPolicy::Inherit,
                &env,
                &ensure_dirs,
            );
            panic!("exec unexpectedly returned: {}", err);
        }
        "unset_home" => {
            let ensure_dirs = vec![PathBuf::from("~/saves/quake2")];
            let err = runtime.exec_with_env(
                &stub,
                &[],
                &[],
                None,
                StdinPolicy::Inherit,
                &env,
                &ensure_dirs,
            );
            assert!(matches!(err, LaunchError::EnvSetup { .. }), "got {err:?}");
        }
        "missing_exec" => {
            env.insert("OVERRIDE_VAR".to_string(), "after".to_string());
            let err = runtime.exec_with_env(&stub, &[], &[], None, StdinPolicy::Inherit, &env, &[]);
            assert!(
                matches!(err, LaunchError::MissingExecutable { .. }),
                "got {err:?}"
            );
            assert_eq!(
                std::env::var("OVERRIDE_VAR").ok().as_deref(),
                Some("before"),
                "failed execve must not mutate parent process environment"
            );
        }
        "path_override" => {
            let override_dir = std::env::var("TEST_PATH_DIR").expect("TEST_PATH_DIR");
            env.insert("PATH".to_string(), override_dir);
            let err = runtime.exec_with_env(&stub, &[], &[], None, StdinPolicy::Inherit, &env, &[]);
            panic!("exec via overridden PATH unexpectedly returned: {}", err);
        }
        other => panic!("unknown TEST_MODE {other}"),
    }
}

#[cfg(unix)]
#[test]
fn exec_with_env_resolves_program_via_overridden_path() {
    let dir = TempDir::new("path-override");
    let runtime_base = dir.path().join("runtime");
    let override_bin = dir.path().join("override-bin");
    fs::create_dir_all(&runtime_base).expect("create runtime base");
    fs::create_dir_all(&override_bin).expect("create override bin");
    fs::set_permissions(&runtime_base, fs::Permissions::from_mode(0o700)).expect("chmod runtime");
    let record = dir.path().join("record.txt");
    let stub = override_bin.join("custom-emu-stub");
    fs::write(
        &stub,
        "#!/bin/sh\necho path-override-ok > \"$STUB_RECORD\"\n",
    )
    .expect("write stub");
    fs::set_permissions(&stub, fs::Permissions::from_mode(0o755)).expect("chmod stub");

    let exe = std::env::current_exe().expect("current exe");
    let output = Command::new(exe)
        .args([
            "--ignored",
            "--exact",
            "launch_env_exec_child",
            "--nocapture",
        ])
        .env("TEST_MODE", "path_override")
        .env("TEST_RUNTIME", &runtime_base)
        .env("TEST_STUB", "custom-emu-stub")
        .env("TEST_PATH_DIR", &override_bin)
        .env("STUB_RECORD", &record)
        .env("PATH", "/usr/bin:/bin")
        .output()
        .expect("spawn path_override child");
    assert!(
        output.status.success(),
        "child stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        fs::read_to_string(&record).expect("read record"),
        "path-override-ok\n"
    );
}

#[test]
fn existing_handlers_leave_env_and_ensure_dirs_empty() {
    let fixture_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/root");
    let root = Root::load(&fixture_root).expect("load fixture root");
    let dir = TempDir::new("handlers");
    let launch_dir = dir.path().join("launch");

    let n64_preset = root
        .presets
        .get("0f1e2d3c-4b5a-5c6d-8e7f-000000000005")
        .expect("n64 preset");
    let n64_eval = evaluate(&root, "n64", n64_preset).expect("eval n64");
    let n64_template = root.template(&n64_preset.template).expect("n64 template");
    let n64_plan = handler_for(n64_template)
        .compose(
            &root,
            n64_template,
            &n64_eval.config,
            Path::new("/roms/n64/game.z64"),
            &launch_dir,
        )
        .expect("compose generic");
    assert!(n64_plan.env.is_empty());
    assert!(n64_plan.ensure_dirs.is_empty());

    let mut retro_root = root;
    let base_cfg =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/retroarch/base-retroarch.cfg");
    if let Some(dist) = retro_root
        .plugins
        .retroarch
        .distributions
        .get_mut(&("retroarch".to_string(), "1.21.0".to_string()))
    {
        dist.base_config = base_cfg.to_string_lossy().into_owned();
    }
    let nes_preset = retro_root
        .presets
        .get("0f1e2d3c-4b5a-5c6d-8e7f-000000000001")
        .expect("nes preset");
    let nes_eval = evaluate(&retro_root, "nes", nes_preset).expect("eval nes");
    let nes_template = retro_root
        .template(&nes_preset.template)
        .expect("nes template");
    let nes_plan = handler_for(nes_template)
        .compose(
            &retro_root,
            nes_template,
            &nes_eval.config,
            Path::new("/roms/nes/game.nes"),
            &launch_dir,
        )
        .expect("compose retroarch");
    assert!(nes_plan.env.is_empty());
    assert!(nes_plan.ensure_dirs.is_empty());
}
