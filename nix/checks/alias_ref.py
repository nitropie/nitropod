#!/usr/bin/env python3
import json
import os
import tempfile
from pathlib import Path
import subprocess
import sys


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
            f"{label}: expected {json.dumps(expected, sort_keys=True)} "
            f"got {json.dumps(actual, sort_keys=True)}"
        )


def load_json(path, label):
    try:
        return json.loads(Path(path).read_text(encoding="utf-8"))
    except Exception as error:
        fail(f"{label}: invalid JSON: {error}")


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
    result = run_cli(cli, root, args, env, cwd)
    require(result.stderr == "", f"{label}: stderr is not empty: {result.stderr!r}")
    try:
        return json.loads(result.stdout)
    except Exception as error:
        fail(f"{label}: stdout is not JSON: {error}: {result.stdout!r}")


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


def main():
    if len(sys.argv) != 4:
        fail("usage: alias_ref.py <nitropod> <alias-root> <out>")
    cli = Path(sys.argv[1]).resolve()
    root = Path(sys.argv[2]).resolve()
    out_path = Path(sys.argv[3]).resolve()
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

        systems = sorted(path.stem for path in (root / "systems").glob("*.json"))
        require_equal(
            systems,
            ["alias-generic", "alias-quake2", "alias-quake3", "alias-retroarch"],
            "alias root systems",
        )

        retroarch_template = load_json(
            root / "templates" / "alias-retroarch" / "alias-retroarch.json",
            "alias retroarch template",
        )
        require_equal(
            retroarch_template["distribution"],
            {
                "choices": ["retroarch@latest"],
                "default": "retroarch@latest",
            },
            "alias retroarch distribution ref",
        )
        require_equal(
            retroarch_template["cores"]["choices"],
            ["fceumm@latest"],
            "alias retroarch core choices",
        )
        require_equal(
            retroarch_template["cores"]["default"],
            "fceumm@latest",
            "alias retroarch core default",
        )

        generic_template = load_json(
            root / "templates" / "alias-generic" / "alias-generic.json",
            "alias generic template",
        )
        require_equal(
            generic_template["executable"],
            {
                "choices": ["mupen64plus@latest"],
                "default": "mupen64plus@latest",
            },
            "alias generic executable ref",
        )
        require_equal(
            generic_template["options"]["gamemode"]["apply"]["on"][0]["tool"],
            "gamemode@latest",
            "alias generic wrap tool ref",
        )
        require_equal(
            generic_template["rules"][0]["requires"]["tool"],
            "gamemode@latest",
            "alias generic rule tool ref",
        )

        yquake2_template = load_json(
            root / "templates" / "alias-quake2" / "alias-quake2.json",
            "alias yquake2 template",
        )
        require_equal(
            yquake2_template["executables"],
            {"baseq2": "yquake2@latest"},
            "alias yquake2 executable ref",
        )

        ioquake3_template = load_json(
            root / "templates" / "alias-quake3" / "alias-quake3.json",
            "alias ioquake3 template",
        )
        require_equal(
            ioquake3_template["executable"],
            "ioquake3@latest",
            "alias ioquake3 executable ref",
        )

        presets_by_system = {}
        for system in systems:
            document = success(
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

        retroarch_preset = presets_by_system["alias-retroarch"]
        require_equal(
            retroarch_preset["selection"],
            {
                "distribution": "retroarch@latest",
                "core": "fceumm@latest",
                "coreOptions.fceumm.game_genie": "enabled",
            },
            "alias retroarch preset selection",
        )
        generic_preset = presets_by_system["alias-generic"]
        require_equal(
            generic_preset["selection"],
            {
                "executable": "mupen64plus@latest",
                "options.gamemode": "on",
            },
            "alias generic preset selection",
        )

        for system in systems:
            preset = presets_by_system[system]
            preset_file = preset_path(root, system, preset["uuid"])
            validate = success(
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

        retroarch_options = success(
            cli,
            root,
            [
                "options",
                "--system",
                "alias-retroarch",
                "--config",
                str(preset_path(root, "alias-retroarch", retroarch_preset["uuid"])),
            ],
            env,
            workspace,
            "options alias-retroarch",
        )
        distribution_row = row(retroarch_options, "distribution", "alias-retroarch options")
        require_equal(
            distribution_row["choices"],
            [{"label": "RetroArch", "value": "retroarch@latest"}],
            "alias retroarch distribution choices",
        )
        require_equal(distribution_row["value"], "retroarch@latest", "alias retroarch distribution value")
        require_equal(distribution_row["default"], "retroarch@latest", "alias retroarch distribution default")
        require_equal(distribution_row["explicit"], True, "alias retroarch distribution explicit")
        core_row = row(retroarch_options, "core", "alias-retroarch options")
        require_equal(
            core_row["choices"],
            [{"label": "FCEUmm", "value": "fceumm@latest"}],
            "alias retroarch core choices",
        )
        require_equal(core_row["value"], "fceumm@latest", "alias retroarch core value")
        require_equal(core_row["default"], "fceumm@latest", "alias retroarch core default")
        require_equal(core_row["explicit"], True, "alias retroarch core explicit")
        core_option_row = row(
            retroarch_options,
            "coreOptions.fceumm.game_genie",
            "alias-retroarch options",
        )
        require_equal(core_option_row["value"], "enabled", "alias retroarch core option value")
        require_equal(core_option_row["explicit"], True, "alias retroarch core option explicit")

        generic_options = success(
            cli,
            root,
            [
                "options",
                "--system",
                "alias-generic",
                "--config",
                str(preset_path(root, "alias-generic", generic_preset["uuid"])),
            ],
            env,
            workspace,
            "options alias-generic",
        )
        executable_row = row(generic_options, "executable", "alias-generic options")
        require_equal(
            executable_row["choices"],
            [{"label": "Mupen64Plus (standalone)", "value": "mupen64plus@latest"}],
            "alias generic executable choices",
        )
        require_equal(executable_row["value"], "mupen64plus@latest", "alias generic executable value")
        require_equal(executable_row["default"], "mupen64plus@latest", "alias generic executable default")
        require_equal(executable_row["explicit"], True, "alias generic executable explicit")
        gamemode_row = row(generic_options, "options.gamemode", "alias-generic options")
        require_equal(gamemode_row["value"], "on", "alias generic gamemode value")
        require_equal(gamemode_row["default"], "off", "alias generic gamemode default")
        require_equal(gamemode_row["explicit"], True, "alias generic gamemode explicit")

        for system, template in [
            ("alias-quake2", "alias-quake2"),
            ("alias-quake3", "alias-quake3"),
        ]:
            standalone_options = success(
                cli,
                root,
                ["options", "--system", system],
                env,
                workspace,
                f"options {system}",
            )
            require_equal(standalone_options.get("template"), template, f"options template {system}")
            require_equal(standalone_options.get("rows"), [], f"options rows {system}")

        retroarch_content = workspace / "alias-retroarch-content.nes"
        retroarch_content.write_bytes(b"content\n")
        run_launch(
            cli,
            root,
            "alias-retroarch",
            preset_path(root, "alias-retroarch", retroarch_preset["uuid"]),
            retroarch_content,
            env,
            workspace,
            "alias retroarch launch",
        )

        generic_content = workspace / "alias-generic-content.z64"
        generic_content.write_bytes(b"content\n")
        run_launch(
            cli,
            root,
            "alias-generic",
            preset_path(root, "alias-generic", generic_preset["uuid"]),
            generic_content,
            env,
            workspace,
            "alias generic launch",
        )

        yquake2_content = workspace / "alias-quake2" / "baseq2" / "pak0.pak"
        yquake2_content.parent.mkdir(parents=True)
        yquake2_content.write_bytes(b"content\n")
        yquake2_preset = presets_by_system["alias-quake2"]
        run_launch(
            cli,
            root,
            "alias-quake2",
            preset_path(root, "alias-quake2", yquake2_preset["uuid"]),
            yquake2_content,
            env,
            workspace,
            "alias yquake2 launch",
        )
        require(
            (home / "saves" / "alias-quake2").is_dir(),
            "alias yquake2 launch did not create save directory",
        )

        ioquake3_content = workspace / "alias-quake3" / "baseq3" / "pak0.pk3"
        ioquake3_content.parent.mkdir(parents=True)
        ioquake3_content.write_bytes(b"content\n")
        ioquake3_preset = presets_by_system["alias-quake3"]
        run_launch(
            cli,
            root,
            "alias-quake3",
            preset_path(root, "alias-quake3", ioquake3_preset["uuid"]),
            ioquake3_content,
            env,
            workspace,
            "alias ioquake3 launch",
        )
        require(
            (home / "saves" / "alias-quake3").is_dir(),
            "alias ioquake3 launch did not create save directory",
        )

        summary = {
            "schema": "nitropod-alias-ref-check",
            "passed": True,
            "systems": systems,
            "templates": [
                "mkRetroarchTemplate",
                "mkGenericTemplate",
                "mkYquake2Template",
                "mkIoquake3Template",
            ],
            "validated": len(systems),
            "launched": len(systems),
        }
        out_path.write_text(json.dumps(summary, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    finally:
        import shutil

        shutil.rmtree(workspace, ignore_errors=True)


if __name__ == "__main__":
    try:
        main()
    except Failure as error:
        sys.stderr.write(f"nitropod-alias-ref-check: failed: {error}\n")
        raise SystemExit(1)
