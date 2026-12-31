#!/usr/bin/env python3
import importlib
import json
import os
import shutil
import sys
import tempfile
from collections import namedtuple
from pathlib import Path

from common import Failure, fail, preset_path, require, require_equal, success

Context = namedtuple("Context", "cli root env workspace home")


def main():
    if len(sys.argv) < 5:
        fail("usage: alias_ref.py <nitropod> <alias-root> <out> <plugin>...")
    cli = Path(sys.argv[1]).resolve()
    root = Path(sys.argv[2]).resolve()
    out_path = Path(sys.argv[3]).resolve()
    plugins = [importlib.import_module(f"plugins.{name}.alias_ref") for name in sys.argv[4:]]
    require(cli.is_file(), f"nitropod binary missing: {cli}")
    require(root.is_dir(), f"alias root missing: {root}")

    workspace = Path(tempfile.mkdtemp(prefix="nitropod-alias-ref-check-"))
    try:
        home = workspace / "home"
        runtime = workspace / "runtime"
        home.mkdir()
        runtime.mkdir()
        runtime.chmod(0o700)
        env = os.environ.copy()
        env["HOME"] = str(home)
        env["XDG_RUNTIME_DIR"] = str(runtime)
        ctx = Context(cli, root, env, workspace, home)

        systems = sorted(path.stem for path in (root / "systems").glob("*.json"))
        require_equal(
            systems,
            sorted(system for plugin in plugins for system in plugin.SYSTEMS),
            "alias root systems",
        )

        for plugin in plugins:
            plugin.check_templates(ctx)

        presets_by_system = {}
        for system in systems:
            document, _ = success(
                cli,
                root,
                ["presets", "--system", system],
                env,
                workspace,
                f"presets {system}",
            )
            require_equal(document.get("system"), system, f"presets system {system}")
            require_equal(len(document.get("presets", [])), 1, f"presets count {system}")
            preset = document["presets"][0]
            require_equal(preset.get("template"), f"alias-{system.removeprefix('alias-')}", f"preset template {system}")
            presets_by_system[system] = preset

        for plugin in plugins:
            plugin.check_selection(ctx, presets_by_system)

        for system in systems:
            preset = presets_by_system[system]
            preset_file = preset_path(root, system, preset["uuid"])
            validate, _ = success(
                cli,
                root,
                ["validate", "--system", system, "--config", str(preset_file)],
                env,
                workspace,
                f"validate {system}",
            )
            require_equal(
                validate,
                {
                    "schema": "nitropod.validate-result",
                    "version": 1,
                    "system": system,
                    "template": preset["template"],
                    "status": "compatible",
                    "problems": [],
                },
                f"validate result {system}",
            )


        for plugin in plugins:
            plugin.run(ctx, presets_by_system)

        summary = {
            "schema": "nitropod-alias-ref-check",
            "passed": True,
            "systems": systems,
            "templates": [plugin.TEMPLATE_CONSTRUCTOR for plugin in plugins],
            "validated": len(systems),
            "launched": len(systems),
        }
        out_path.write_text(json.dumps(summary, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    finally:
        shutil.rmtree(workspace, ignore_errors=True)


if __name__ == "__main__":
    try:
        main()
    except Failure as error:
        sys.stderr.write(f"nitropod-alias-ref-check: failed: {error}\n")
        raise SystemExit(1)
