#!/usr/bin/env python3
from common import load_json, require_equal, row, run_launch, preset_path, success

SYSTEMS = ['alias-retroarch']
TEMPLATE_CONSTRUCTOR = "mkRetroarchTemplate"


def check_templates(ctx):
    root = ctx.root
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


def check_selection(ctx, presets_by_system):
    root = ctx.root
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


def run(ctx, presets_by_system):
    cli, root, env, workspace, home = ctx.cli, ctx.root, ctx.env, ctx.workspace, ctx.home
    retroarch_preset = presets_by_system["alias-retroarch"]
    retroarch_options, _ = success(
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
