#!/usr/bin/env python3
from common import load_json, require, require_equal, run_launch, preset_path, success

SYSTEMS = ['alias-gta3']
TEMPLATE_CONSTRUCTOR = "mkRe3Template"


def check_templates(ctx):
    root = ctx.root
    re3_template = load_json(
        root / "templates" / "alias-gta3" / "alias-gta3.json",
        "alias re3 template",
    )
    require_equal(
        re3_template["executable"],
        {"choices": ["re3@latest"], "default": "re3@latest"},
        "alias re3 executable choice set",
    )


def check_selection(ctx, presets_by_system):
    return


def run(ctx, presets_by_system):
    cli, root, env, workspace, home = ctx.cli, ctx.root, ctx.env, ctx.workspace, ctx.home
    standalone_options, _ = success(
        cli,
        root,
        ["options", "--system", "alias-gta3"],
        env,
        workspace,
        "options alias-gta3",
    )
    require_equal(standalone_options.get("template"), "alias-gta3", "options template alias-gta3")
    rows = standalone_options.get("rows")
    require_equal(
        [row.get("path") for row in rows],
        ["executable"],
        "options rows alias-gta3",
    )
    require_equal(
        rows[0].get("default"),
        "re3@latest",
        "options executable default alias-gta3",
    )

    re3_content = workspace / "alias-gta3" / "My Game" / "gta3.exe"
    re3_content.parent.mkdir(parents=True)
    re3_content.write_bytes(b"content\n")
    re3_preset = presets_by_system["alias-gta3"]
    run_launch(
        cli,
        root,
        "alias-gta3",
        preset_path(root, "alias-gta3", re3_preset["uuid"]),
        re3_content,
        env,
        workspace,
        "alias re3 launch",
    )
    require(
        (home / "saves" / "alias-gta3" / "My Game").is_dir(),
        "alias re3 launch did not create save directory",
    )
    require(
        (home / "config" / "alias-gta3" / "My Game").is_dir(),
        "alias re3 launch did not create config directory",
    )
    require(
        (home / "cache" / "alias-gta3" / "My Game").is_dir(),
        "alias re3 launch did not create cache directory",
    )
