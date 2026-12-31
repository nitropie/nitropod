"""Helpers shared by the nitropod check scripts."""

import json
import os
import shutil
import subprocess
from pathlib import Path


class Failure(Exception):
    pass


def fail(message):
    raise Failure(message)


def require(condition, message):
    if not condition:
        fail(message)


def require_equal(actual, expected, label):
    if actual != expected:
        fail(
            f"{label}: expected {json.dumps(expected, sort_keys=True, default=repr)} "
            f"got {json.dumps(actual, sort_keys=True, default=repr)}"
        )


def load_json(path, label):
    try:
        return json.loads(Path(path).read_text(encoding="utf-8"))
    except Exception as error:
        fail(f"{label}: invalid JSON: {error}")


def write_json(path, document):
    path = Path(path)
    if path.is_symlink():
        path.unlink()
    path.write_bytes((json.dumps(document, indent=2, sort_keys=True) + "\n").encode("utf-8"))


def run_cli(cli, root, args, env, cwd, expect_code=0):
    try:
        result = subprocess.run(
            [cli, "--root", str(root), *args],
            capture_output=True,
            text=True,
            cwd=str(cwd),
            env=env,
            timeout=30,
        )
    except Exception as error:
        fail(f"nitropod {' '.join(args)} failed to run: {error}")
    if result.returncode != expect_code:
        fail(
            f"nitropod {' '.join(args)} exited {result.returncode}, expected {expect_code}; "
            f"stdout={result.stdout!r} stderr={result.stderr!r}"
        )
    return result


def success(cli, root, args, env, cwd, label):
    """Run a command that must succeed; return the parsed stdout and the raw stdout."""
    result = run_cli(cli, root, args, env, cwd, 0)
    require(result.stderr == "", f"{label}: stderr is not empty: {result.stderr!r}")
    try:
        return json.loads(result.stdout), result.stdout
    except Exception as error:
        fail(f"{label}: stdout is not JSON: {error}: {result.stdout!r}")


def failure(cli, root, args, env, cwd, label):
    """Run a command that must exit 78 with a JSON error on stderr; return the parsed error."""
    result = run_cli(cli, root, args, env, cwd, 78)
    require(result.stdout == "", f"{label}: failure wrote stdout: {result.stdout!r}")
    try:
        return json.loads(result.stderr)
    except Exception as error:
        fail(f"{label}: stderr is not JSON: {error}: {result.stderr!r}")


def writable_copy(source, destination):
    shutil.copytree(source, destination, symlinks=True)
    for dirpath, dirnames, filenames in os.walk(destination):
        os.chmod(dirpath, 0o755)
        for filename in filenames:
            path = Path(dirpath) / filename
            if not path.is_symlink():
                os.chmod(path, 0o644)


def replace_bytes(path, data):
    path = Path(path)
    if path.is_symlink():
        path.unlink()
    path.write_bytes(data)


def row(document, path, label):
    for entry in document.get("rows", []):
        if entry.get("path") == path:
            return entry
    fail(f"{label}: missing row {path}")


def preset_path(root, system, uuid):
    return root / "presets" / system / f"{uuid}.json"


def run_launch(cli, root, system, preset, content, env, workspace, label):
    result = run_cli(
        cli,
        root,
        ["run", "--system", system, "--config", str(preset), "--", str(content)],
        env,
        workspace,
    )
    require(result.stderr == "", f"{label}: launch stderr: {result.stderr!r}")
