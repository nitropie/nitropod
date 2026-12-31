#!/usr/bin/env python3
from common import load_json, require, require_equal, run_launch, preset_path, success

SYSTEMS = ['alias-quake3']
TEMPLATE_CONSTRUCTOR = "mkIoquake3Template"


def check_templates(ctx):
    root = ctx.root
    ioquake3_template = load_json(
        root / "templates" / "alias-quake3" / "alias-quake3.json",
        "alias ioquake3 template",
    )
    require_equal(
        ioquake3_template["executable"],
        "ioquake3@latest",
        "alias ioquake3 executable ref",
    )


def check_selection(ctx, presets_by_system):
    return


def run(ctx, presets_by_system):
    cli, root, env, workspace, home = ctx.cli, ctx.root, ctx.env, ctx.workspace, ctx.home
    standalone_options, _ = success(
        cli,
        root,
        ["options", "--system", "alias-quake3"],
        env,
        workspace,
        "options alias-quake3",
    )
    require_equal(standalone_options.get("template"), "alias-quake3", "options template alias-quake3")
    require_equal(standalone_options.get("rows"), [], "options rows alias-quake3")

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
