#!/usr/bin/env python3
import copy
import json

from common import failure, load_json, replace_bytes, require_equal, success, writable_copy, write_json

SYSTEM_DEFAULT = None

PRESETS = [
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

TEMPLATES = [{"id": "test-generic", "label": "Mupen64Plus (standalone)"}]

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


OPTION_CASES = [
    {
        "name": "generic template",
        "preset": "a6e88985-d0fc-539a-a861-54a74ca85bfd",
        "template": "test-generic",
        "rows": EXPECTED_GENERIC_ON_ROWS,
    }
]


def check_catalog(ctx):
    """The static generic catalog documents shipped in the root."""
    root = ctx.root
    require_equal(
        load_json(root / "catalog" / "generic" / "aliases.json", "generic aliases"),
        EXPECTED_ALIASES_GENERIC,
        "generic aliases",
    )


def check_loader_bites(ctx):
    """A broken template makes the loader fail, and restoring it recovers."""
    cli, root, env, workspace = ctx.cli, ctx.root, ctx.env, ctx.workspace
    bite_root = workspace / "root-bite-wrap"
    writable_copy(root, bite_root)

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
    require_equal(restored, ctx.presets_document, "wrapWith coverage restore document")


def run(ctx):
    check_loader_bites(ctx)
    return {
        "loaderBites": ["wrapWith_coverage"],
        "aliases": EXPECTED_ALIASES_GENERIC,
    }
