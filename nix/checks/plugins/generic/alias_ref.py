#!/usr/bin/env python3
from common import load_json, require_equal, row, run_launch, preset_path, success

SYSTEMS = ['alias-generic']
TEMPLATE_CONSTRUCTOR = "mkGenericTemplate"


def check_templates(ctx):
    root = ctx.root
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


def check_selection(ctx, presets_by_system):
    root = ctx.root
    generic_preset = presets_by_system["alias-generic"]
    require_equal(
        generic_preset["selection"],
        {
            "executable": "mupen64plus@latest",
            "options.gamemode": "on",
        },
        "alias generic preset selection",
    )


def run(ctx, presets_by_system):
    cli, root, env, workspace, home = ctx.cli, ctx.root, ctx.env, ctx.workspace, ctx.home
    generic_preset = presets_by_system["alias-generic"]
    generic_options, _ = success(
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
