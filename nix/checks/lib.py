#!/usr/bin/env python3
import importlib
import json
import os
import shutil
import sys
import tempfile
from collections import namedtuple
from pathlib import Path

from common import Failure, fail, load_json, require, require_equal, success


def check_root_layout(ctx):
    """Return the system names, after checking the root's systems and preset files."""
    root = ctx.root
    system_names = sorted(path.stem for path in (root / "systems").glob("*.json"))
    require_equal(system_names, ["test"], "root systems")
    preset_files = sorted(path.stem for path in (root / "presets" / "test").glob("*.json"))
    require_equal(
        preset_files,
        sorted(preset["uuid"] for preset in ctx.presets),
        "root preset files",
    )
    return system_names


def check_system_documents(ctx, system_names, option_cases):
    """Presets, options and validate output for every system and preset."""
    cli, root, env, workspace = ctx.cli, ctx.root, ctx.env, ctx.workspace
    validated = 0
    for system in system_names:
        require_equal(system, "test", "system name")
        presets_doc, _ = success(
            cli,
            root,
            ["presets", "--system", system],
            env,
            workspace,
            f"presets {system}",
        )
        require_equal(presets_doc, ctx.presets_document, f"presets document {system}")

        for case in option_cases:
            config_args = []
            if case["preset"] is not None:
                preset_path = root / "presets" / system / f"{case['preset']}.json"
                config_args = ["--config", str(preset_path)]
            options_doc, _ = success(
                cli,
                root,
                ["options", "--system", system, *config_args],
                env,
                workspace,
                f"options {case['name']} {system}",
            )
            require_equal(
                options_doc,
                {
                    "schema": "nitropod.options",
                    "version": 2,
                    "system": system,
                    "template": case["template"],
                    "templates": ctx.templates,
                    "rows": case["rows"],
                },
                f"options {case['name']} {system}",
            )

        for preset in ctx.presets:
            preset_path = root / "presets" / system / f"{preset['uuid']}.json"
            validate_doc, _ = success(
                cli,
                root,
                [
                    "validate",
                    "--system",
                    system,
                    "--config",
                    str(preset_path),
                ],
                env,
                workspace,
                f"validate {system}/{preset['name']}",
            )
            require_equal(
                validate_doc,
                {
                    "schema": "nitropod.validate-result",
                    "version": 1,
                    "system": system,
                    "template": preset["template"],
                    "status": "compatible",
                    "problems": [],
                },
                f"validate compatible {system}/{preset['name']}",
            )
            validated += 1
    return validated


def expected_failure_case_names():
    names = sorted(
        name
        for name in os.environ.get("NITROPOD_EXPECTED_FAILURE_CASES", "").split(",")
        if name
    )
    require(names != [], "expected failure cases are missing")
    return names


Context = namedtuple(
    "Context",
    "cli root env workspace templates presets presets_document plugin "
    "probed_root null_template_path inherit_template_path",
)


def run_checks(ctx, plugins, plugin_contexts):
    option_cases = [case for plugin in plugins.values() for case in plugin.OPTION_CASES]
    system_names = check_root_layout(ctx)
    for plugin_name, plugin in plugins.items():
        plugin.check_catalog(ctx._replace(plugin=plugin_contexts[plugin_name]))
    validated = check_system_documents(ctx, system_names, option_cases)
    plugin_summaries = {
        plugin_name: plugin.run(ctx._replace(plugin=plugin_contexts[plugin_name]))
        for plugin_name, plugin in plugins.items()
    }
    return {
        "schema": "nitropod-lib-check",
        "passed": True,
        "systems": system_names,
        "presetCount": len(ctx.presets),
        "presetUuids": [preset["uuid"] for preset in ctx.presets],
        "validatedPresets": validated,
        "expectedFailureCases": expected_failure_case_names(),
        "plugins": plugin_summaries,
    }


def load_plugins(names):
    return {name: importlib.import_module(f"plugins.{name}.lib") for name in names}


def main():
    if len(sys.argv) != 5:
        fail("usage: lib.py <nitropod> <root> <out> <plugin-context>")
    cli = Path(sys.argv[1]).resolve()
    root = Path(sys.argv[2]).resolve()
    out_path = Path(sys.argv[3]).resolve()
    plugin_contexts = {
        entry["name"]: entry["context"]
        for entry in load_json(Path(sys.argv[4]), "plugin context")
    }
    require(Path(cli).is_file(), f"nitropod binary missing: {cli}")
    require(root.is_dir(), f"root directory missing: {root}")

    plugins = load_plugins(list(plugin_contexts))
    presets = [preset for plugin in plugins.values() for preset in plugin.PRESETS]
    templates = [template for plugin in plugins.values() for template in plugin.TEMPLATES]
    defaults = [plugin.SYSTEM_DEFAULT for plugin in plugins.values() if plugin.SYSTEM_DEFAULT]
    require(len(defaults) == 1, f"expected exactly one system default, got {defaults!r}")
    presets_document = {
        "schema": "nitropod.presets",
        "version": 1,
        "system": "test",
        "presets": presets,
        "systemDefault": defaults[0],
    }

    env = os.environ.copy()
    env.setdefault("HOME", str(Path(tempfile.gettempdir()) / "home"))
    env.setdefault("XDG_RUNTIME_DIR", str(Path(tempfile.gettempdir()) / "runtime"))
    workspace = Path(tempfile.mkdtemp(prefix="nitropod-lib-check-"))
    try:
        ctx = Context(
            cli, root, env, workspace, templates, presets, presets_document, None, None, None, None
        )
        summary = run_checks(ctx, plugins, plugin_contexts)
        out_path.write_text(json.dumps(summary, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    finally:
        shutil.rmtree(workspace, ignore_errors=True)


if __name__ == "__main__":
    try:
        main()
    except Failure as error:
        sys.stderr.write(f"nitropod-lib-check: failed: {error}\n")
        raise SystemExit(1)
