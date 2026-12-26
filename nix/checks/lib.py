#!/usr/bin/env python3
import copy
import json
import os
import shutil
import subprocess
import sys
import tempfile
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
            f"{label}: expected {json.dumps(expected, sort_keys=True)} "
            f"got {json.dumps(actual, sort_keys=True)}"
        )


def load_json(path, label):
    try:
        return json.loads(Path(path).read_text(encoding="utf-8"))
    except Exception as error:
        fail(f"{label}: invalid JSON: {error}")


def run_cli(cli, root, args, env, cwd, expect_code):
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
    result = run_cli(cli, root, args, env, cwd, 0)
    require(result.stderr == "", f"{label}: stderr is not empty: {result.stderr!r}")
    try:
        return json.loads(result.stdout), result.stdout
    except Exception as error:
        fail(f"{label}: stdout is not JSON: {error}: {result.stdout!r}")


def failure(cli, root, args, env, cwd, label):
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


def write_json(path, document):
    replace_bytes(path, (json.dumps(document, indent=2, sort_keys=True) + "\n").encode("utf-8"))


EXPECTED_PRESETS = [
    {
        "schema": "nitropod.preset",
        "version": 1,
        "uuid": "6d731124-784e-5dff-bc0f-9b0325dfcd38",
        "name": "test-default",
        "origin": "device",
        "aliases": ["lr-test-default"],
        "template": "test-retroarch",
        "selection": {
            "config.video_threaded": "true",
            "config.video_hard_sync": "false",
        },
    },
    {
        "schema": "nitropod.preset",
        "version": 1,
        "uuid": "bc46b612-298e-55aa-8643-489615218d6a",
        "name": "test-gamegenie",
        "origin": "device",
        "aliases": ["lr-test-gamegenie"],
        "template": "test-retroarch",
        "selection": {
            "coreOptions.fceumm.game_genie": "enabled",
            "systemFiles.gamegenie": "gamegenie-rom",
        },
    },
    {
        "schema": "nitropod.preset",
        "version": 1,
        "uuid": "a6e88985-d0fc-539a-a861-54a74ca85bfd",
        "name": "test-generic",
        "origin": "device",
        "template": "test-generic",
        "selection": {
            "options.gamemode": "on",
        },
    },
]

EXPECTED_PRESETS_DOCUMENT = {
    "schema": "nitropod.presets",
    "version": 1,
    "system": "test",
    "presets": EXPECTED_PRESETS,
    "systemDefault": "6d731124-784e-5dff-bc0f-9b0325dfcd38",
}

EXPECTED_TEMPLATES = [
    {"id": "test-retroarch", "label": "RetroArch"},
    {"id": "test-generic", "label": "Mupen64Plus (standalone)"},
]

EXPECTED_RETROARCH_ROWS = [
    {
        "path": "distribution",
        "label": "Distribution",
        "widget": "choice",
        "choices": [{"label": "RetroArch", "value": "retroarch@1.21.0"}],
        "value": "retroarch@1.21.0",
        "default": "retroarch@1.21.0",
        "explicit": False,
        "availability": {"available": True},
        "problems": [],
    },
    {
        "path": "config.video_threaded",
        "label": "Threaded video",
        "widget": "switch",
        "on": "true",
        "off": "false",
        "group": ["Video"],
        "value": "false",
        "default": "false",
        "explicit": False,
        "availability": {"available": True},
        "problems": [],
    },
    {
        "path": "config.video_hard_sync",
        "label": "Hard sync",
        "widget": "switch",
        "on": "true",
        "off": "false",
        "group": ["Video"],
        "value": "false",
        "default": "false",
        "explicit": False,
        "availability": {"available": True},
        "problems": [],
    },
    {
        "path": "core",
        "label": "Emulator core",
        "widget": "choice",
        "choices": [
            {
                "label": "Nintendo - NES / Famicom (FCEUmm)",
                "value": "fceumm@fb919fb",
            },
            {
                "label": "Nintendo - NES / Famicom (Nestopia)",
                "value": "nestopia@1.4.0",
            },
        ],
        "value": "fceumm@fb919fb",
        "default": "fceumm@fb919fb",
        "explicit": False,
        "availability": {"available": True},
        "problems": [],
    },
    {
        "path": "coreOptions.fceumm.game_genie",
        "label": "Lock-on Game Genie",
        "widget": "switch",
        "on": "enabled",
        "off": "disabled",
        "group": ["Core Options", "Cheats"],
        "value": "disabled",
        "default": "disabled",
        "explicit": False,
        "availability": {"available": True},
        "problems": [],
    },
    {
        "path": "systemFiles.gamegenie",
        "label": "Game Genie ROM",
        "widget": "choice",
        "group": ["System Files"],
        "choices": [
            {"label": "Game Genie (1990)", "value": "gamegenie-rom"},
            {"label": "None", "value": None},
        ],
        "value": None,
        "default": None,
        "explicit": False,
        "availability": {"available": True},
        "problems": [],
    },
]

EXPECTED_GENERIC_ROWS = [
    {
        "path": "executable",
        "label": "Emulator",
        "widget": "choice",
        "choices": [
            {"label": "Mupen64Plus (standalone)", "value": "mupen64plus@2.6.0"}
        ],
        "value": "mupen64plus@2.6.0",
        "default": "mupen64plus@2.6.0",
        "explicit": False,
        "availability": {"available": True},
        "problems": [],
    },
    {
        "path": "options.gamemode",
        "label": "Game mode",
        "widget": "switch",
        "on": "on",
        "off": "off",
        "group": ["General"],
        "value": "off",
        "default": "off",
        "explicit": False,
        "availability": {"available": True},
        "problems": [],
    },
]

EXPECTED_GENERIC_ON_ROWS = copy.deepcopy(EXPECTED_GENERIC_ROWS)
EXPECTED_GENERIC_ON_ROWS[1]["value"] = "on"
EXPECTED_GENERIC_ON_ROWS[1]["explicit"] = True

EXPECTED_ALIASES_RETROARCH = {
    "schema": "nitropod.aliases",
    "version": 1,
    "distributions": {
        "retroarch": {"latest": "1.21.0"},
    },
    "cores": {
        "fceumm": {"latest": "fb919fb", "stable": "fb919fb", "dev": "fb919fb"},
        "nestopia": {"latest": "1.4.0"},
    },
}

EXPECTED_ALIASES_GENERIC = {
    "schema": "nitropod.aliases",
    "version": 1,
    "executables": {
        "mupen64plus": {"latest": "2.6.0"},
    },
    "tools": {
        "gamemode": {"latest": "1.8.2"},
    },
}

EXPECTED_UNKNOWN_CORE_ERROR = {
    "schema": "nitropod.error",
    "version": 1,
    "code": "unknown_ref",
    "message": 'unknown core ref "missing@1.0.0" at templates/test/test-retroarch.json',
}

EXPECTED_WRAP_ERROR = {
    "schema": "nitropod.error",
    "version": 1,
    "code": "invalid_document",
    "message": (
        'invalid "nitropod.generic.template" document at templates/test/test-generic.json: '
        'wrapWith tool "gamemode@1.8.2" on option "options.gamemode" value "on" '
        "needs an unconditional matching requires-tool rule"
    ),
}

EXPECTED_IMPLIES_RESULT = {
    "schema": "nitropod.validate-result",
    "version": 1,
    "system": "test",
    "template": "test-retroarch",
    "status": "incompatible",
    "problems": [
        {
            "path": "config.video_hard_sync",
            "kind": "rule-violated",
            "rule": "threaded_requires_hard_sync_off",
            "paths": ["config.video_threaded", "config.video_hard_sync"],
            "value": "true",
        }
    ],
}

EXPECTED_REQUIRES_RESULT = {
    "schema": "nitropod.validate-result",
    "version": 1,
    "system": "test",
    "template": "test-retroarch",
    "status": "incompatible",
    "problems": [
        {
            "path": "systemFiles.gamegenie",
            "kind": "rule-violated",
            "rule": "game_genie_rom_required",
            "paths": [
                "coreOptions.fceumm.game_genie",
                "systemFiles.gamegenie",
            ],
        }
    ],
}


PROBED_CORE_OPTIONS = [
    {
        "key": "video_driver",
        "origin": "probe",
        "type": {"enum": ["gl", "vk", "special"]},
        "default": "special",
        "metadata": {
            "label": "Categorized video driver ✓ café 日本語 🎮",
            "description": 'Categorized info with "quotes" and \\ backslash and \x02 control',
            "category": 'Video "display" \\ path\nline\x01',
            "valueLabels": {
                "gl": "OpenGL",
                "vk": 'Vulkan "quoted" \\path\nline',
                "special": 'quote"slash\\tab\tctrl\x01 utf8 café ✓ 日本語 🎮',
            },
        },
    },
    {
        "key": "audio_latency",
        "origin": "probe",
        "type": {"enum": ["low", "high", "medium"]},
        "default": "medium",
        "metadata": {
            "label": "Patched latency",
            "description": "Patched description",
            "category": "Patched category",
            "valueLabels": {
                "high": 'High "label"',
                "medium": "Medium Patched",
            },
        },
        "apply": {
            "medium": [
                {
                    "action": "contentSuffix",
                    "suffix": ".medium",
                }
            ]
        },
    },
    {
        "key": "no_category",
        "origin": "probe",
        "type": {"enum": ["auto", "manual"]},
        "default": "auto",
        "metadata": {
            "label": "Uncategorized label",
            "description": "Uncat info",
            "valueLabels": {
                "auto": "Auto",
                "manual": "Manual Choice",
            },
        },
    },
    {
        "key": "manual_only",
        "origin": "manual",
        "type": {"enum": ["off", "on"]},
        "default": "off",
        "metadata": {
            "label": "Manual Only",
            "description": "Manual add option",
            "valueLabels": {
                "off": "Off Manual",
                "on": "On Manual",
            },
        },
        "apply": {
            "on": [
                {
                    "action": "addArgs",
                    "args": ["--manual", "value"],
                }
            ]
        },
    },
]

EXPECTED_PROBED_PRESETS_DOCUMENT = {
    "schema": "nitropod.presets",
    "version": 1,
    "system": "test",
    "presets": [
        {
            "schema": "nitropod.preset",
            "version": 1,
            "uuid": "b07f4769-4b6d-5590-920d-1ce9059cc4d6",
            "name": "probed-default",
            "origin": "device",
            "template": "test-probed",
            "selection": {},
        }
    ],
    "systemDefault": "b07f4769-4b6d-5590-920d-1ce9059cc4d6",
}

EXPECTED_PROBED_OPTIONS_DOCUMENT = {
    "schema": "nitropod.options",
    "version": 2,
    "system": "test",
    "template": "test-probed",
    "rows": [
        {
            "path": "distribution",
            "label": "Distribution",
            "widget": "choice",
            "choices": [
                {"label": "RetroArch", "value": "retroarch@1.21.0"}
            ],
            "value": "retroarch@1.21.0",
            "default": "retroarch@1.21.0",
            "explicit": False,
            "availability": {"available": True},
            "problems": [],
        },
        {
            "path": "core",
            "label": "Emulator core",
            "widget": "choice",
            "choices": [
                {"label": "Probed Fixture Core", "value": "probed@1.0"}
            ],
            "value": "probed@1.0",
            "default": "probed@1.0",
            "explicit": False,
            "availability": {"available": True},
            "problems": [],
        },
        {
            "path": "coreOptions.probed.audio_latency",
            "label": "Audio latency",
            "widget": "choice",
            "group": ["Core Options", "Patched category"],
            "choices": [
                {"label": "low", "value": "low"},
                {"label": 'High "label"', "value": "high"},
                {"label": "Medium Patched", "value": "medium"},
            ],
            "value": "medium",
            "default": "medium",
            "explicit": False,
            "availability": {"available": True},
            "problems": [],
        },
        {
            "path": "coreOptions.probed.no_category",
            "label": "No category",
            "widget": "choice",
            "group": ["Core Options"],
            "choices": [
                {"label": "Auto", "value": "auto"},
                {"label": "Presentation Manual", "value": "manual"},
            ],
            "value": "auto",
            "default": "auto",
            "explicit": False,
            "availability": {"available": True},
            "problems": [],
        },
        {
            "path": "coreOptions.probed.manual_only",
            "label": "Manual add",
            "widget": "choice",
            "group": ["Core Options"],
            "choices": [
                {"label": "Off Manual", "value": "off"},
                {"label": "On Manual", "value": "on"},
            ],
            "value": "off",
            "default": "off",
            "explicit": False,
            "availability": {"available": True},
            "problems": [],
        },
    ],
}


def main():
    if len(sys.argv) != 7:
        fail(
            "usage: lib.py <nitropod> <root> <out> <null-template> "
            "<inherit-template> <probed-root>"
        )
    cli = Path(sys.argv[1]).resolve()
    root = Path(sys.argv[2]).resolve()
    out_path = Path(sys.argv[3]).resolve()
    null_template_path = Path(sys.argv[4]).resolve()
    inherit_template_path = Path(sys.argv[5]).resolve()
    probed_root = Path(sys.argv[6]).resolve()
    require(Path(cli).is_file(), f"nitropod binary missing: {cli}")
    require(root.is_dir(), f"root directory missing: {root}")
    require(probed_root.is_dir(), f"probed root directory missing: {probed_root}")

    env = os.environ.copy()
    env.setdefault("HOME", str(Path(tempfile.gettempdir()) / "home"))
    env.setdefault("XDG_RUNTIME_DIR", str(Path(tempfile.gettempdir()) / "runtime"))
    workspace = Path(tempfile.mkdtemp(prefix="nitropod-lib-check-"))
    try:
        system_names = sorted(path.stem for path in (root / "systems").glob("*.json"))
        require_equal(system_names, ["test"], "root systems")
        preset_files = sorted(path.stem for path in (root / "presets" / "test").glob("*.json"))
        require_equal(
            preset_files,
            sorted(preset["uuid"] for preset in EXPECTED_PRESETS),
            "root preset files",
        )

        require_equal(
            load_json(root / "catalog" / "retroarch" / "aliases.json", "retroarch aliases"),
            EXPECTED_ALIASES_RETROARCH,
            "retroarch aliases",
        )
        require_equal(
            load_json(root / "catalog" / "generic" / "aliases.json", "generic aliases"),
            EXPECTED_ALIASES_GENERIC,
            "generic aliases",
        )
        system_files = load_json(root / "catalog" / "system-files.json", "system files")
        require_equal(system_files.get("schema"), "nitropod.system-files", "system files schema")
        require_equal(
            [entry.get("id") for entry in system_files.get("files", [])],
            ["gamegenie-rom"],
            "system file ids",
        )
        fceumm_document = load_json(
            root / "catalog" / "retroarch" / "cores" / "fceumm-fb919fb.json",
            "manual fceumm core",
        )
        require_equal(
            fceumm_document,
            {
                "schema": "nitropod.retroarch.core",
                "version": 1,
                "name": "fceumm",
                "release": "fb919fb",
                "metadata": {
                    "displayName": "Nintendo - NES / Famicom (FCEUmm)",
                    "corename": "FCEUmm",
                    "license": "GPL-2.0-or-later",
                    "authors": ["FCEU Team", "CaH4e3"],
                    "gitRepo": "https://github.com/libretro/libretro-fceumm",
                    "gitCommitSha1": "fb919fb6fa881aaa6279b765d480220579e5c606",
                },
                "library": fceumm_document.get("library"),
                "supportedExtensions": ["nes", "zip"],
                "options": [
                    {
                        "key": "game_genie",
                        "origin": "manual",
                        "type": {"enum": ["disabled", "enabled"]},
                        "default": "disabled",
                        "metadata": {
                            "label": "Game Genie Add-On",
                            "category": "system",
                        },
                    }
                ],
            },
            "manual fceumm core document",
        )
        require(
            fceumm_document.get("library", "").endswith("-nitropod-lib-check-fceumm.so"),
            f"manual fceumm library: {fceumm_document.get('library')!r}",
        )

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
            require_equal(presets_doc, EXPECTED_PRESETS_DOCUMENT, f"presets document {system}")

            options_doc, _ = success(
                cli,
                root,
                ["options", "--system", system],
                env,
                workspace,
                f"options {system}",
            )
            require_equal(
                options_doc,
                {
                    "schema": "nitropod.options",
                    "version": 2,
                    "system": system,
                    "template": "test-retroarch",
                    "templates": EXPECTED_TEMPLATES,
                    "rows": EXPECTED_RETROARCH_ROWS,
                },
                f"options default template {system}",
            )

            generic_preset_path = (
                root / "presets" / system / "a6e88985-d0fc-539a-a861-54a74ca85bfd.json"
            )
            generic_options, _ = success(
                cli,
                root,
                [
                    "options",
                    "--system",
                    system,
                    "--config",
                    str(generic_preset_path),
                ],
                env,
                workspace,
                f"options generic {system}",
            )
            require_equal(
                generic_options,
                {
                    "schema": "nitropod.options",
                    "version": 2,
                    "system": system,
                    "template": "test-generic",
                    "templates": EXPECTED_TEMPLATES,
                    "rows": EXPECTED_GENERIC_ON_ROWS,
                },
                f"options generic template {system}",
            )

            for preset in EXPECTED_PRESETS:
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

        implies_config = copy.deepcopy(EXPECTED_PRESETS[0])
        implies_config["selection"]["config.video_hard_sync"] = "true"
        implies_path = workspace / "implies-bite.json"
        write_json(implies_path, implies_config)
        implies_doc, _ = success(
            cli,
            root,
            ["validate", "--system", "test", "--config", str(implies_path)],
            env,
            workspace,
            "validate implies bite",
        )
        require_equal(implies_doc, EXPECTED_IMPLIES_RESULT, "implies rule result")

        requires_config = copy.deepcopy(EXPECTED_PRESETS[1])
        del requires_config["selection"]["systemFiles.gamegenie"]
        requires_path = workspace / "requires-bite.json"
        write_json(requires_path, requires_config)
        requires_doc, _ = success(
            cli,
            root,
            ["validate", "--system", "test", "--config", str(requires_path)],
            env,
            workspace,
            "validate requires bite",
        )
        require_equal(requires_doc, EXPECTED_REQUIRES_RESULT, "requires rule result")

        bite_root = workspace / "root-bite"
        writable_copy(root, bite_root)

        core_path = bite_root / "templates" / "test" / "test-retroarch.json"
        core_original = core_path.read_bytes()
        core_doc = json.loads(core_original)
        core_doc["cores"]["choices"] = ["missing@1.0.0"]
        core_doc["cores"]["default"] = "missing@1.0.0"
        core_doc["cores"]["perCore"] = {}
        write_json(core_path, core_doc)
        core_error = failure(
            cli,
            bite_root,
            ["presets", "--system", "test"],
            env,
            workspace,
            "unknown core loader bite",
        )
        require_equal(core_error, EXPECTED_UNKNOWN_CORE_ERROR, "unknown core loader error")
        replace_bytes(core_path, core_original)
        restored, _ = success(
            cli,
            bite_root,
            ["presets", "--system", "test"],
            env,
            workspace,
            "unknown core restore",
        )
        require_equal(restored, EXPECTED_PRESETS_DOCUMENT, "unknown core restore document")

        generic_path = bite_root / "templates" / "test" / "test-generic.json"
        generic_original = generic_path.read_bytes()
        generic_doc = json.loads(generic_original)
        generic_doc["rules"][0]["when"] = [{"path": "options.gamemode", "equals": "on"}]
        write_json(generic_path, generic_doc)
        wrap_error = failure(
            cli,
            bite_root,
            ["presets", "--system", "test"],
            env,
            workspace,
            "wrapWith coverage loader bite",
        )
        require_equal(wrap_error, EXPECTED_WRAP_ERROR, "wrapWith coverage loader error")
        replace_bytes(generic_path, generic_original)
        restored, _ = success(
            cli,
            bite_root,
            ["presets", "--system", "test"],
            env,
            workspace,
            "wrapWith coverage restore",
        )
        require_equal(restored, EXPECTED_PRESETS_DOCUMENT, "wrapWith coverage restore document")

        launch_root = workspace / "launch-root"
        writable_copy(root, launch_root)
        launch_template_path = launch_root / "templates" / "test" / "test-retroarch.json"
        null_document = load_json(null_template_path, "Nix null launch template")
        inherit_document = load_json(inherit_template_path, "Nix inherit launch template")
        require_equal(
            null_document.get("launch"),
            {"stdin": "null"},
            "Nix null launch template document",
        )
        require("launch" not in inherit_document, "Nix inherit template must omit launch")
        replace_bytes(launch_template_path, null_template_path.read_bytes())
        distribution_path = next(
            (launch_root / "catalog" / "retroarch" / "distributions").glob("*.json")
        )
        distribution_document = load_json(
            distribution_path, "launch distribution document"
        )
        launch_stub = workspace / "launch-stub.py"
        launch_stub.write_text(
            f"#!{sys.executable}\n"
            "import os\n"
            "import stat\n"
            "import sys\n"
            "fd0 = os.fstat(0)\n"
            "null = os.stat('/dev/null')\n"
            "if not (stat.S_ISCHR(fd0.st_mode) and fd0.st_rdev == null.st_rdev):\n"
            "    sys.exit(11)\n"
            "if os.read(0, 1):\n"
            "    sys.exit(12)\n"
            "sys.exit(0)\n",
            encoding="utf-8",
        )
        launch_stub.chmod(0o755)
        distribution_document["exec"] = str(launch_stub)
        write_json(distribution_path, distribution_document)
        launch_content = workspace / "launch-content.bin"
        launch_content.write_bytes(b"launch-content\n")
        launch_preset = launch_root / "presets" / "test" / "6d731124-784e-5dff-bc0f-9b0325dfcd38.json"
        launch_result = subprocess.run(
            [
                cli,
                "--root",
                str(launch_root),
                "run",
                "--system",
                "test",
                "--config",
                str(launch_preset),
                "--",
                str(launch_content),
            ],
            input="launch-stdin-payload\n",
            capture_output=True,
            text=True,
            cwd=str(workspace),
            env=env,
            timeout=30,
        )
        require(
            launch_result.returncode == 0,
            "Nix null launch round trip exited "
            f"{launch_result.returncode}: {launch_result.stderr!r}",
        )
        require(
            launch_result.stderr == "",
            f"Nix null launch round trip stderr: {launch_result.stderr!r}",
        )
        replace_bytes(launch_template_path, inherit_template_path.read_bytes())
        inherit_options, _ = success(
            cli,
            launch_root,
            ["options", "--system", "test"],
            env,
            workspace,
            "Nix inherit template options",
        )
        require_equal(
            inherit_options,
            {
                "schema": "nitropod.options",
                "version": 2,
                "system": "test",
                "template": "test-retroarch",
                "templates": EXPECTED_TEMPLATES,
                "rows": EXPECTED_RETROARCH_ROWS,
            },
            "Nix inherit template options document",
        )

        probed_system_names = sorted(
            path.stem for path in (probed_root / "systems").glob("*.json")
        )
        require_equal(probed_system_names, ["test"], "probed root systems")
        probed_core_doc = load_json(
            probed_root / "catalog" / "retroarch" / "cores" / "probed-1.0.json",
            "probed core",
        )
        require_equal(probed_core_doc.get("schema"), "nitropod.retroarch.core", "probed core schema")
        require_equal(probed_core_doc.get("version"), 1, "probed core version")
        require_equal(probed_core_doc.get("name"), "probed", "probed core name")
        require_equal(probed_core_doc.get("release"), "1.0", "probed core release")
        require_equal(
            probed_core_doc.get("metadata"),
            {
                "displayName": "Probed Fixture Core",
                "corename": "ProbedCore",
                "license": "MIT",
                "authors": ["Fixture Author"],
                "description": "Probed fixture core",
            },
            "probed core metadata",
        )
        require(
            probed_core_doc.get("library", "").endswith("/v2_intl.so"),
            f"probed core library: {probed_core_doc.get('library')!r}",
        )
        require_equal(
            probed_core_doc.get("supportedExtensions"),
            ["bin", "rom"],
            "probed core supportedExtensions",
        )
        require_equal(probed_core_doc.get("options"), PROBED_CORE_OPTIONS, "probed core options")

        init_core_doc = load_json(
            probed_root / "catalog" / "retroarch" / "cores" / "init_core-1.0.json",
            "init core",
        )
        require_equal(
            init_core_doc.get("options"),
            [
                {
                    "key": "init_option",
                    "origin": "probe",
                    "type": {"enum": ["enabled", "disabled"]},
                    "default": "enabled",
                    "metadata": {
                        "label": "Init option",
                        "description": "Init info",
                        "category": "Init category",
                        "valueLabels": {
                            "enabled": "Enabled",
                            "disabled": "Disabled",
                        },
                    },
                }
            ],
            "init core options",
        )
        zero_core_doc = load_json(
            probed_root / "catalog" / "retroarch" / "cores" / "zero_core-1.0.json",
            "zero core",
        )
        require_equal(zero_core_doc.get("options"), [], "zero core options")
        noisy_core_doc = load_json(
            probed_root / "catalog" / "retroarch" / "cores" / "noisy_core-1.0.json",
            "noisy core",
        )
        require_equal(
            noisy_core_doc.get("options"),
            [
                {
                    "key": "noisy_option",
                    "origin": "probe",
                    "type": {"enum": ["clean"]},
                    "default": "clean",
                    "metadata": {
                        "label": "Noisy option",
                        "valueLabels": {"clean": "Clean"},
                    },
                }
            ],
            "noisy core options",
        )
        legacy_core_doc = load_json(
            probed_root / "catalog" / "retroarch" / "cores" / "legacy_core-1.0.json",
            "legacy core",
        )
        require_equal(
            legacy_core_doc.get("options"),
            [
                {
                    "key": "legacy_mode",
                    "origin": "probe",
                    "type": {"enum": ["fast", "accurate", "compat"]},
                    "default": "fast",
                    "metadata": {"label": "Legacy mode"},
                },
                {
                    "key": "legacy_region",
                    "origin": "probe",
                    "type": {"enum": ["NTSC", "PAL"]},
                    "default": "NTSC",
                    "metadata": {"label": "Region"},
                },
            ],
            "legacy core options",
        )

        probed_presets, _ = success(
            cli,
            probed_root,
            ["presets", "--system", "test"],
            env,
            workspace,
            "probed presets",
        )
        require_equal(
            probed_presets,
            EXPECTED_PROBED_PRESETS_DOCUMENT,
            "probed presets document",
        )
        probed_options, _ = success(
            cli,
            probed_root,
            ["options", "--system", "test"],
            env,
            workspace,
            "probed options",
        )
        require_equal(
            probed_options,
            EXPECTED_PROBED_OPTIONS_DOCUMENT,
            "probed options document",
        )
        probed_preset_path = (
            probed_root
            / "presets"
            / "test"
            / "b07f4769-4b6d-5590-920d-1ce9059cc4d6.json"
        )
        probed_validate, _ = success(
            cli,
            probed_root,
            ["validate", "--system", "test", "--config", str(probed_preset_path)],
            env,
            workspace,
            "probed validate",
        )
        require_equal(
            probed_validate,
            {
                "schema": "nitropod.validate-result",
                "version": 1,
                "system": "test",
                "template": "test-probed",
                "status": "compatible",
                "problems": [],
            },
            "probed validate document",
        )

        expected_failure_cases = sorted(
            name
            for name in os.environ.get("NITROPOD_EXPECTED_FAILURE_CASES", "").split(",")
            if name
        )
        require(expected_failure_cases != [], "expected failure cases are missing")

        summary = {
            "schema": "nitropod-lib-check",
            "passed": True,
            "systems": system_names,
            "presetCount": len(EXPECTED_PRESETS),
            "presetUuids": [preset["uuid"] for preset in EXPECTED_PRESETS],
            "validatedPresets": validated,
            "ruleBites": ["implies", "requires"],
            "loaderBites": ["unknown_core", "wrapWith_coverage"],
            "launchRoundTrip": ["null", "inherit"],
            "probedChecks": {
                "probedCore": True,
                "initCore": True,
                "zeroCore": True,
                "noisyCore": True,
                "legacyCore": True,
                "optionsDocument": True,
                "presentationOverMetadata": True,
            },
            "expectedFailureCases": expected_failure_cases,
            "aliases": {
                "retroarch": EXPECTED_ALIASES_RETROARCH,
                "generic": EXPECTED_ALIASES_GENERIC,
            },
        }
        out_path.write_text(json.dumps(summary, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    finally:
        shutil.rmtree(workspace, ignore_errors=True)


if __name__ == "__main__":
    try:
        main()
    except Failure as error:
        sys.stderr.write(f"nitropod-lib-check: failed: {error}\n")
        raise SystemExit(1)
