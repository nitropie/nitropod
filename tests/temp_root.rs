//! Shared fixture-root lifecycle tests.

mod support;

use std::any::Any;
use std::fs;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::process::Command;

use support::{TempRoot, TempRootHooks};

fn panic_message(payload: Box<dyn Any + Send>) -> String {
    match payload.downcast::<String>() {
        Ok(message) => *message,
        Err(payload) => match payload.downcast::<&'static str>() {
            Ok(message) => (*message).to_string(),
            Err(_) => panic!("non-string panic payload"),
        },
    }
}

#[test]
fn temp_root_creates_unique_exclusive_0700_roots_and_cleans_up() {
    let first = TempRoot::from_fixture("unique");
    let second = TempRoot::from_fixture("unique");
    assert_ne!(first.path(), second.path());
    assert!(first.path().is_dir());
    assert!(second.path().is_dir());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for root in [&first, &second] {
            let mode = fs::metadata(root.path())
                .expect("temp root metadata")
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(mode, 0o700);
        }
    }
    assert!(first.path().join("catalog").is_dir());
    assert!(second.path().join("catalog").is_dir());

    let first_path = first.path().to_path_buf();
    drop(first);
    assert!(!first_path.exists());
    assert!(second.path().is_dir());
    let second_path = second.path().to_path_buf();
    drop(second);
    assert!(!second_path.exists());
}

#[test]
fn temp_root_does_not_reuse_existing_directory() {
    let scratch = TempRoot::from_fixture("existing-parent");
    let existing = scratch.path().join("existing-root");
    fs::create_dir(&existing).expect("create pre-existing directory");
    fs::write(existing.join("keep.txt"), b"keep").expect("write sentinel");

    let result = catch_unwind(AssertUnwindSafe(|| {
        let _ = TempRoot::from_fixture_with_hooks(
            "existing",
            TempRootHooks {
                path: Some(existing.clone()),
                ..TempRootHooks::default()
            },
        );
    }));
    let payload = panic_message(result.expect_err("existing directory must not be reused"));
    assert_eq!(
        payload,
        format!("temporary root already exists: {}", existing.display())
    );
    assert_eq!(
        fs::read(existing.join("keep.txt")).expect("read sentinel"),
        b"keep"
    );
    assert!(existing.is_dir());

    let scratch_path = scratch.path().to_path_buf();
    drop(scratch);
    assert!(!scratch_path.exists());
}

#[test]
fn temp_root_copy_failure_vacates_only_partial_root() {
    let scratch = TempRoot::from_fixture("copy-failure-parent");
    let target = scratch.path().join("partial-root");
    let sibling = scratch.path().join("sibling");
    fs::create_dir(&sibling).expect("create sibling");
    fs::write(sibling.join("keep.txt"), b"keep").expect("write sibling sentinel");

    let result = catch_unwind(AssertUnwindSafe(|| {
        let _ = TempRoot::from_fixture_with_hooks(
            "copy-failure",
            TempRootHooks {
                path: Some(target.clone()),
                fail_copy_after: Some(1),
                ..TempRootHooks::default()
            },
        );
    }));
    let payload = panic_message(result.expect_err("copy failure must panic"));
    assert_eq!(
        payload,
        format!(
            "failed to populate temporary root \"{}\": injected copy failure",
            target.display()
        )
    );
    assert!(!target.exists(), "partial root must be removed on unwind");
    assert_eq!(
        fs::read(sibling.join("keep.txt")).expect("read sibling sentinel"),
        b"keep"
    );
    assert!(sibling.is_dir());
}

#[test]
fn temp_root_cleanup_failure_panics_outside_unwinding() {
    let scratch = TempRoot::from_fixture("cleanup-panic-parent");
    let target = scratch.path().join("cleanup-panic-root");

    let result = catch_unwind(AssertUnwindSafe(|| {
        let _root = TempRoot::from_fixture_with_hooks(
            "cleanup-panic",
            TempRootHooks {
                path: Some(target.clone()),
                fail_cleanup: true,
                ..TempRootHooks::default()
            },
        );
    }));
    let payload = panic_message(result.expect_err("cleanup failure must panic"));
    assert_eq!(
        payload,
        format!(
            "failed to remove temporary root \"{}\": injected cleanup failure",
            target.display()
        )
    );
    assert!(target.is_dir());
    assert!(target.join("catalog").is_dir());
    fs::remove_dir_all(&target).expect("manual cleanup after injected failure");
    assert!(!target.exists());
}

#[test]
fn temp_root_cleanup_failure_logs_during_unwinding() {
    let scratch = TempRoot::from_fixture("unwind-parent");
    let target = scratch.path().join("unwind-child-root");
    let executable = std::env::current_exe().expect("current test executable");
    let output = Command::new(executable)
        .args([
            "--ignored",
            "--exact",
            "temp_root_unwind_child",
            "--nocapture",
        ])
        .env("NITROPOD_TEMP_ROOT_CHILD_PATH", &target)
        .output()
        .expect("run unwind child");
    assert!(
        output.status.success(),
        "child failed with {:?}: {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    let stderr = String::from_utf8(output.stderr).expect("child stderr UTF-8");
    let expected = format!(
        "nitropod test temporary root cleanup failed at {}: injected cleanup failure",
        target.display()
    );
    assert!(
        stderr.lines().any(|line| line == expected),
        "stderr did not contain {expected:?}: {stderr}"
    );
    assert!(!target.exists(), "child manual cleanup must remove target");
}

#[test]
#[ignore]
fn temp_root_unwind_child() {
    let Some(path) = std::env::var_os("NITROPOD_TEMP_ROOT_CHILD_PATH") else {
        return;
    };
    let target = PathBuf::from(path);
    let result = catch_unwind(AssertUnwindSafe(|| {
        let _root = TempRoot::from_fixture_with_hooks(
            "unwind-child",
            TempRootHooks {
                path: Some(target.clone()),
                fail_cleanup: true,
                ..TempRootHooks::default()
            },
        );
        panic!("trigger unwind");
    }));
    let payload = panic_message(result.expect_err("unwind must be caught"));
    assert_eq!(payload, "trigger unwind");
    assert!(
        target.is_dir(),
        "cleanup failure during unwind must leave root for manual cleanup"
    );
    fs::remove_dir_all(&target).expect("child cleanup after injected failure");
}
