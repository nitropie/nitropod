#!/usr/bin/env python3
from common import load_json, require, require_equal, run_launch, preset_path, success

SYSTEMS = ['alias-quake2']
TEMPLATE_CONSTRUCTOR = "mkYquake2Template"


def check_templates(ctx):
    root = ctx.root
    yquake2_template = load_json(
        root / "templates" / "alias-quake2" / "alias-quake2.json",
        "alias yquake2 template",
    )
    require_equal(
        yquake2_template["executables"],
        {"baseq2": "yquake2@latest"},
        "alias yquake2 executable ref",
    )


def check_selection(ctx, presets_by_system):
    return


def run(ctx, presets_by_system):
    cli, root, env, workspace, home = ctx.cli, ctx.root, ctx.env, ctx.workspace, ctx.home
    standalone_options, _ = success(
        cli,
        root,
        ["options", "--system", "alias-quake2"],
        env,
        workspace,
        "options alias-quake2",
    )
    require_equal(standalone_options.get("template"), "alias-quake2", "options template alias-quake2")
    require_equal(standalone_options.get("rows"), [], "options rows alias-quake2")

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
