#!/usr/bin/env python3
"""Synthetic libretro core checks for nitropod-libretro-probe."""

import json
import os
import shutil
import stat
import subprocess
import sys
import tempfile
import time
from pathlib import Path

from common import Failure, fail, require, require_equal, write_json


def parse_single_json(raw, label):
    try:
        text = raw.decode("utf-8")
    except UnicodeDecodeError as error:
        fail(f"{label}: output is not UTF-8: {error}")
    if not text.startswith("{"):
        fail(f"{label}: output is not a single JSON object: {text!r}")
    try:
        value, end = json.JSONDecoder().raw_decode(text)
    except Exception as error:
        fail(f"{label}: invalid JSON: {error}: {text!r}")
    if text[end:].strip() != "":
        fail(f"{label}: trailing data after JSON document: {text!r}")
    return value


SPEC = {
    "name": "probe-check",
    "release": "1.0",
    "metadata": {"displayName": "Probe Check Core"},
    "library": "/cores/probe-check_libretro.so",
    "supportedExtensions": ["bin"],
    "add": [],
    "patch": {},
}


def expected_value(value, label):
    return {"value": value, "label": label}


def expected_option(
    key,
    desc,
    desc_categorized,
    info,
    info_categorized,
    category_key,
    default,
    values,
):
    return {
        "key": key,
        "desc": desc,
        "descCategorized": desc_categorized,
        "info": info,
        "infoCategorized": info_categorized,
        "categoryKey": category_key,
        "default": default,
        "values": values,
    }


def expected_document(callback, phase, categories, options):
    return {
        "schema": "nitropod.retroarch.core-options",
        "version": 1,
        "metadata": {"extraction": "probe", "callback": callback, "phase": phase},
        "categories": categories,
        "options": options,
    }


ZERO_DOCUMENT = expected_document("none", "none", [], [])


V2_INTL_CATEGORY_DESC = 'Video "display" \\ path\nline\x01'
V2_INTL_CATEGORY_INFO = "Video info\ttab\x1f end café ✓"
V2_INTL_DOC = expected_document(
    "SET_CORE_OPTIONS_V2_INTL",
    "retro_set_environment",
    [
        {
            "key": "video",
            "desc": V2_INTL_CATEGORY_DESC,
            "info": V2_INTL_CATEGORY_INFO,
        },
        {"key": "audio", "desc": "", "info": None},
        {"key": "misc", "desc": None, "info": "Only info ✓"},
    ],
    [
        expected_option(
            "video_driver",
            'Video driver "quoted"\\path\nnext\ttab\rreturn\bback\fform\x01\x1f end',
            "Categorized video driver ✓ café 日本語 🎮",
            "Video info baseline",
            'Categorized info with "quotes" and \\ backslash and \x02 control',
            "video",
            "special",
            [
                expected_value("gl", "OpenGL"),
                expected_value("vk", 'Vulkan "quoted" \\path\nline'),
                expected_value(
                    "special",
                    'quote"slash\\tab\tctrl\x01 utf8 café ✓ 日本語 🎮',
                ),
            ],
        ),
        expected_option(
            "audio_latency",
            "Raw desc fallback",
            None,
            None,
            "",
            "audio",
            None,
            [
                expected_value("low", None),
                expected_value("high", 'High "label"'),
            ],
        ),
        expected_option(
            "no_category",
            "Uncategorized label",
            "Ignored categorized label",
            "Uncat info",
            "Ignored uncat info",
            None,
            "auto",
            [
                expected_value("auto", "Auto"),
                expected_value("manual", None),
            ],
        ),
    ],
)


V2_DOC = expected_document(
    "SET_CORE_OPTIONS_V2",
    "retro_set_environment",
    [{"key": "sound", "desc": "Sound description", "info": None}],
    [
        expected_option(
            "sample_rate",
            "Sample rate",
            None,
            "Sample rate info",
            "",
            "sound",
            "48000",
            [
                expected_value("44100", "44.1 kHz"),
                expected_value("48000", "48 kHz"),
            ],
        )
    ],
)


V1_INTL_DOC = expected_document(
    "SET_CORE_OPTIONS_INTL",
    "retro_set_environment",
    [],
    [
        expected_option(
            "cpu_cores",
            'CPU cores "main"\\s',
            None,
            "Core count\ninfo",
            None,
            None,
            None,
            [
                expected_value("1", None),
                expected_value("2", "Two cores ✓"),
            ],
        ),
        expected_option(
            "region",
            "Region",
            None,
            None,
            None,
            None,
            "ntsc",
            [
                expected_value("ntsc", "NTSC"),
                expected_value("pal", "PAL"),
            ],
        ),
    ],
)


def default_resolution_notes(document):
    notes = b""
    for option in document["options"]:
        values = [value["value"] for value in option["values"]]
        declared = option["default"]
        if declared is not None and declared in values:
            continue
        shown = "null" if declared is None else '"' + declared + '"'
        notes += (
            f'note: core "{SPEC["name"]}" option "{option["key"]}" declared '
            f'default {shown} is not among its values; using "{values[0]}"\n'
        ).encode("utf-8")
    return notes


PADDED_V1_DOC = expected_document(
    "SET_CORE_OPTIONS",
    "retro_set_environment",
    [],
    [
        expected_option(
            "padded_v1",
            "Padded v1",
            None,
            "Padded v1 info",
            None,
            None,
            "high",
            [expected_value("low", "Low"), expected_value("high", None)],
        )
    ],
)

PADDED_V1_STDERR = (
    b'nitropod-libretro-probe: note: core option "padded_v1" skipped 3 empty values\n'
)

EMPTY_DEFAULT_DOC = expected_document(
    "SET_CORE_OPTIONS",
    "retro_set_environment",
    [],
    [
        expected_option(
            "empty_default",
            "Empty default",
            None,
            None,
            None,
            None,
            "",
            [expected_value("a", None), expected_value("b", None)],
        )
    ],
)

DEFAULT_MISSING_DOC = expected_document(
    "SET_CORE_OPTIONS",
    "retro_set_environment",
    [],
    [
        expected_option(
            "default_missing",
            "Default missing",
            None,
            None,
            None,
            None,
            "c",
            [expected_value("a", None), expected_value("b", None)],
        )
    ],
)

DEFAULT_MISSING_STDERR = (
    b'nitropod-libretro-probe: note: core option "default_missing" skipped 1 empty values\n'
)

PADDED_V2_DOC = expected_document(
    "SET_CORE_OPTIONS_V2",
    "retro_set_environment",
    [],
    [
        expected_option(
            "padded_v2",
            "Padded v2",
            None,
            "Padded v2 info",
            None,
            None,
            "on",
            [expected_value("off", "Off"), expected_value("on", "On")],
        ),
        expected_option(
            "clean_v2",
            "Clean v2",
            None,
            None,
            None,
            None,
            "a",
            [expected_value("a", None), expected_value("b", None)],
        ),
    ],
)

PADDED_V2_STDERR = (
    b'nitropod-libretro-probe: note: core option "padded_v2" skipped 2 empty values\n'
)

LIBM_ONLY_DOC = expected_document(
    "SET_CORE_OPTIONS",
    "retro_set_environment",
    [],
    [
        expected_option(
            "libm_only",
            "Libm only",
            None,
            None,
            None,
            None,
            "off",
            [expected_value("off", None), expected_value("on", None)],
        )
    ],
)


CONTENT_BYTES = b"NES\x1a probe content fixture \x00\xfftail\n"


LOAD_OPTIONS_DOC = expected_document(
    "SET_CORE_OPTIONS_V2",
    "retro_load_game",
    [],
    [
        expected_option(
            "load_option",
            "Load option",
            None,
            "Load info",
            None,
            None,
            "on",
            [
                expected_value("off", "Off"),
                expected_value("on", "On"),
            ],
        )
    ],
)


V1_DOC = expected_document(
    "SET_CORE_OPTIONS",
    "retro_set_environment",
    [],
    [
        expected_option(
            "v1_option",
            "V1 desc",
            None,
            "",
            None,
            None,
            None,
            [
                expected_value("alpha", "Alpha"),
                expected_value("beta", None),
            ],
        ),
        expected_option(
            "v1_second",
            None,
            None,
            "Second info",
            None,
            None,
            "only",
            [expected_value("only", "Only")],
        ),
    ],
)


VARIABLES_DOC = expected_document(
    "SET_VARIABLES",
    "retro_set_environment",
    [],
    [
        expected_option(
            "legacy_mode",
            "Legacy mode",
            None,
            None,
            None,
            None,
            "fast",
            [
                expected_value("fast", None),
                expected_value("accurate", None),
                expected_value("compat", None),
            ],
        ),
        expected_option(
            "legacy_region",
            "Region",
            None,
            None,
            None,
            None,
            "NTSC",
            [
                expected_value("NTSC", None),
                expected_value("PAL", None),
            ],
        ),
    ],
)


ENV_CONTRACT_DOC = expected_document(
    "SET_CORE_OPTIONS_V2",
    "retro_set_environment",
    [],
    [
        expected_option(
            "env_contract",
            "Contract passed",
            None,
            "Environment contract info",
            None,
            None,
            "yes",
            [expected_value("yes", "Yes")],
        )
    ],
)


INIT_DOC = expected_document(
    "SET_CORE_OPTIONS_V2_INTL",
    "retro_init",
    [{"key": "init_category", "desc": "Init category", "info": None}],
    [
        expected_option(
            "init_option",
            "Init option",
            None,
            "Init info",
            None,
            "init_category",
            "enabled",
            [
                expected_value("enabled", "Enabled"),
                expected_value("disabled", "Disabled"),
            ],
        )
    ],
)


PARTIAL_INIT_DOC = expected_document(
    "SET_CORE_OPTIONS",
    "retro_init",
    [],
    [
        expected_option(
            "partial_option",
            "Partial option",
            None,
            None,
            None,
            None,
            "ok",
            [expected_value("ok", "OK")],
        )
    ],
)


SKIP_INIT_DOC = expected_document(
    "SET_CORE_OPTIONS_V2",
    "retro_set_environment",
    [],
    [
        expected_option(
            "already",
            "Already declared",
            None,
            None,
            None,
            None,
            "one",
            [expected_value("one", "One")],
        )
    ],
)


NOISY_DOC = expected_document(
    "SET_CORE_OPTIONS",
    "retro_set_environment",
    [],
    [
        expected_option(
            "noisy_option",
            "Noisy option",
            None,
            None,
            None,
            None,
            "clean",
            [expected_value("clean", "Clean")],
        )
    ],
)


STACK_LIFETIME_DOC = expected_document(
    "SET_CORE_OPTIONS_V2_INTL",
    "retro_set_environment",
    [{"key": "lifetime_cat", "desc": "Lifetime category", "info": None}],
    [
        expected_option(
            "lifetime_option",
            "Lifetime desc",
            None,
            "Lifetime info",
            None,
            "lifetime_cat",
            "first",
            [
                expected_value("first", None),
                expected_value("second", "Second label"),
            ],
        )
    ],
)


DESTRUCTOR_DOC = expected_document(
    "SET_CORE_OPTIONS",
    "retro_set_environment",
    [],
    [
        expected_option(
            "teardown_option",
            "Teardown option",
            None,
            None,
            None,
            None,
            "ok",
            [expected_value("ok", "OK")],
        )
    ],
)


class Check:
    def __init__(self, probe, nitropod, fixtures, workspace):
        self.probe = probe
        self.nitropod = nitropod
        self.fixtures = fixtures
        self.workspace = workspace
        self.spec_path = workspace / "spec.json"
        write_json(self.spec_path, SPEC)
        self.sequence = 0
        self.cases = []

    def fixture(self, name):
        path = self.fixtures / f"{name}.so"
        require(path.is_file(), f"fixture missing: {path}")
        return path

    def next_path(self, prefix, suffix=".json"):
        self.sequence += 1
        return self.workspace / f"{prefix}-{self.sequence}{suffix}"

    def run_probe(
        self,
        args,
        marker=None,
        harness_timeout=15,
        umask_value=None,
        env_extra=None,
    ):
        environment = os.environ.copy()
        if marker is not None:
            environment["PROBE_FIXTURE_MARKER"] = str(marker)
        else:
            environment.pop("PROBE_FIXTURE_MARKER", None)
        if env_extra is not None:
            environment.update(env_extra)
        options = {"umask": umask_value} if umask_value is not None else {}
        start = time.monotonic()
        try:
            result = subprocess.run(
                [str(self.probe), *[str(item) for item in args]],
                capture_output=True,
                env=environment,
                cwd=str(self.workspace),
                timeout=harness_timeout,
                **options,
            )
        except subprocess.TimeoutExpired:
            fail(f"probe did not terminate for {args}")
        elapsed = time.monotonic() - start
        return result, elapsed

    def merge_with_nitropod(self, probe_document, label, expect_zero_note=False):
        probe_path = self.next_path("probe", ".json")
        write_json(probe_path, probe_document)
        merged_path = self.next_path("merged", ".json")
        try:
            result = subprocess.run(
                [
                    str(self.nitropod),
                    "retroarch",
                    "merge-core",
                    "--output",
                    str(merged_path),
                    str(self.spec_path),
                    str(probe_path),
                ],
                capture_output=True,
                cwd=str(self.workspace),
                timeout=15,
            )
        except subprocess.TimeoutExpired:
            fail(f"{label}: merge-core did not terminate")
        if result.returncode != 0:
            fail(
                f"{label}: merge-core exited {result.returncode}; "
                f"stdout={result.stdout!r} stderr={result.stderr!r}"
            )
        if result.stdout != b"":
            fail(f"{label}: merge-core wrote unexpected stdout: {result.stdout!r}")
        expected_stderr = default_resolution_notes(probe_document)
        if expect_zero_note:
            expected_stderr += b"note: probe reported 0 core options\n"
        if result.stderr != expected_stderr:
            fail(
                f"{label}: merge-core stderr expected {expected_stderr!r} "
                f"got {result.stderr!r}"
            )
        try:
            merged = json.loads(merged_path.read_text(encoding="utf-8"))
        except Exception as error:
            fail(f"{label}: merged output is not valid JSON: {error}")
        require_equal(merged.get("schema"), "nitropod.retroarch.core", f"{label} schema")
        require_equal(merged.get("version"), 1, f"{label} version")
        require_equal(merged.get("name"), SPEC["name"], f"{label} name")
        require_equal(merged.get("release"), SPEC["release"], f"{label} release")
        options = merged.get("options")
        require(isinstance(options, list), f"{label}: merged options is not a list")
        require_equal(
            len(options),
            len(probe_document["options"]),
            f"{label} merged option count",
        )
        for option in options:
            require_equal(option.get("origin"), "probe", f"{label} origin")
        return merged

    def assert_document(self, document, expected, label):
        require_equal(document, expected, label)
        merged = self.merge_with_nitropod(
            document, f"{label} interoperability", expect_zero_note=not document["options"]
        )
        if expected is V2_INTL_DOC:
            self.assert_v2_intl_mapping(merged, f"{label} mapping")
        elif expected is VARIABLES_DOC:
            self.assert_variables_mapping(merged, f"{label} mapping")
        return merged

    def assert_v2_intl_mapping(self, merged, label):
        options = {option["key"]: option for option in merged["options"]}
        video = options["video_driver"]
        require_equal(
            video["type"], {"enum": ["gl", "vk", "special"]}, f"{label} enum"
        )
        require_equal(video["default"], "special", f"{label} default")
        require_equal(
            video["metadata"]["label"],
            "Categorized video driver ✓ café 日本語 🎮",
            f"{label} label",
        )
        require_equal(
            video["metadata"]["description"],
            'Categorized info with "quotes" and \\ backslash and \x02 control',
            f"{label} description",
        )
        require_equal(
            video["metadata"]["category"],
            V2_INTL_CATEGORY_DESC,
            f"{label} category",
        )
        require_equal(
            video["metadata"]["valueLabels"],
            {
                "gl": "OpenGL",
                "vk": 'Vulkan "quoted" \\path\nline',
                "special": 'quote"slash\\tab\tctrl\x01 utf8 café ✓ 日本語 🎮',
            },
            f"{label} valueLabels",
        )

        audio = options["audio_latency"]
        require_equal(audio["type"], {"enum": ["low", "high"]}, f"{label} audio enum")
        require_equal(audio["default"], "low", f"{label} audio default")
        require_equal(
            audio["metadata"]["label"], "Raw desc fallback", f"{label} audio label"
        )
        require_equal(audio["metadata"]["category"], "audio", f"{label} audio category")
        require_equal(
            audio["metadata"]["valueLabels"],
            {"high": 'High "label"'},
            f"{label} audio valueLabels",
        )
        require("description" not in audio["metadata"], f"{label} audio description")

        uncat = options["no_category"]
        require_equal(uncat["default"], "auto", f"{label} uncat default")
        require_equal(
            uncat["metadata"]["label"], "Uncategorized label", f"{label} uncat label"
        )
        require_equal(
            uncat["metadata"]["description"], "Uncat info", f"{label} uncat description"
        )
        require("category" not in uncat["metadata"], f"{label} uncat category")
        require_equal(
            uncat["metadata"]["valueLabels"],
            {"auto": "Auto"},
            f"{label} uncat valueLabels",
        )

    def assert_variables_mapping(self, merged, label):
        options = {option["key"]: option for option in merged["options"]}
        legacy_mode = options["legacy_mode"]
        require_equal(
            legacy_mode["type"],
            {"enum": ["fast", "accurate", "compat"]},
            f"{label} enum",
        )
        require_equal(legacy_mode["default"], "fast", f"{label} default")
        require_equal(
            legacy_mode["metadata"], {"label": "Legacy mode"}, f"{label} metadata"
        )

    def expect_success_stdout(
        self, args, expected, label, marker=None, expected_stderr=b"", env_extra=None
    ):
        result, _ = self.run_probe(args, marker=marker, env_extra=env_extra)
        if result.returncode != 0:
            fail(
                f"{label}: exit {result.returncode}; stdout={result.stdout!r} "
                f"stderr={result.stderr!r}"
            )
        require_equal(result.stderr, expected_stderr, f"{label} stderr")
        document = parse_single_json(result.stdout, label)
        self.assert_document(document, expected, label)
        self.cases.append(label)
        return document

    def expect_success_file(
        self, args, expected, label, marker=None, expected_stderr=b"", env_extra=None
    ):
        output_path = self.next_path(label.replace(" ", "-"))
        result, _ = self.run_probe(
            [*args, "--output", output_path], marker=marker, env_extra=env_extra
        )
        if result.returncode != 0:
            fail(
                f"{label}: exit {result.returncode}; stdout={result.stdout!r} "
                f"stderr={result.stderr!r}"
            )
        require(result.stdout == b"", f"{label}: stdout not empty: {result.stdout!r}")
        require_equal(result.stderr, expected_stderr, f"{label} stderr")
        try:
            raw = output_path.read_bytes()
        except OSError as error:
            fail(f"{label}: output file missing: {error}")
        document = parse_single_json(raw, label)
        self.assert_document(document, expected, label)
        self.cases.append(label)
        return document

    def expect_failure(
        self,
        args,
        label,
        expected_code=None,
        stderr_part=None,
        marker=None,
        env_extra=None,
    ):
        result, _ = self.run_probe(args, marker=marker, env_extra=env_extra)
        if expected_code is None:
            require(result.returncode != 0, f"{label}: unexpectedly succeeded")
        else:
            require_equal(result.returncode, expected_code, f"{label} exit code")
        require(result.stdout == b"", f"{label}: wrote stdout: {result.stdout!r}")
        if stderr_part is not None:
            stderr_text = result.stderr.decode("utf-8", "replace")
            require(
                stderr_part in stderr_text,
                f"{label}: stderr missing {stderr_part!r}: {stderr_text!r}",
            )
        self.cases.append(label)
        return result


def check_option_documents(check):
    """Every fixture's option document, via stdout and via file output."""
    fixtures = check.fixtures

    check.expect_success_stdout(
        [fixtures / "v2_intl.so"], V2_INTL_DOC, "V2_INTL stdout"
    )
    check.expect_success_file(
        [fixtures / "v2_intl.so"], V2_INTL_DOC, "V2_INTL file output"
    )

    check.expect_success_stdout([fixtures / "v2.so"], V2_DOC, "V2 stdout")
    check.expect_success_file([fixtures / "v2.so"], V2_DOC, "V2 file output")

    check.expect_success_stdout(
        [fixtures / "v1_intl.so"], V1_INTL_DOC, "V1_INTL stdout"
    )
    check.expect_success_file(
        [fixtures / "v1_intl.so"], V1_INTL_DOC, "V1_INTL file output"
    )

    check.expect_success_stdout([fixtures / "v1.so"], V1_DOC, "V1 stdout")
    check.expect_success_file([fixtures / "v1.so"], V1_DOC, "V1 file output")

    check.expect_success_stdout(
        [fixtures / "variables.so"], VARIABLES_DOC, "SET_VARIABLES stdout"
    )
    check.expect_success_file(
        [fixtures / "variables.so"], VARIABLES_DOC, "SET_VARIABLES file output"
    )
    check.expect_success_stdout(
        [fixtures / "stack_lifetime.so"],
        STACK_LIFETIME_DOC,
        "stack lifetime capture stdout",
    )
    check.expect_success_file(
        [fixtures / "stack_lifetime.so"],
        STACK_LIFETIME_DOC,
        "stack lifetime capture file output",
    )

    check.expect_success_stdout(
        [fixtures / "env_contract.so"], ENV_CONTRACT_DOC, "environment contract stdout"
    )
    check.expect_success_file(
        [fixtures / "env_contract.so"],
        ENV_CONTRACT_DOC,
        "environment contract file output",
    )

    check.expect_success_stdout([fixtures / "zero.so"], ZERO_DOCUMENT, "zero options")
    check.expect_success_stdout(
        [fixtures / "zero_callback.so"],
        ZERO_DOCUMENT,
        "zero options callback",
    )
    check.expect_success_stdout(
        ["--allow-init", fixtures / "zero.so"],
        ZERO_DOCUMENT,
        "allow-init without retro_init",
    )
    check.expect_success_file(
        [fixtures / "zero.so"], ZERO_DOCUMENT, "zero options file output"
    )


def check_padded_values(check):
    """Empty padding values are skipped with one note per option."""
    fixtures = check.fixtures
    for name, document, note, label in [
        ("padded_v1.so", PADDED_V1_DOC, PADDED_V1_STDERR, "padded v1 values"),
        ("padded_v2.so", PADDED_V2_DOC, PADDED_V2_STDERR, "padded v2 values"),
    ]:
        check.expect_success_stdout(
            [fixtures / name], document, f"{label} stdout", expected_stderr=note
        )
        check.expect_success_file(
            [fixtures / name], document, f"{label} file output", expected_stderr=note
        )


def check_declared_defaults(check):
    """Declared defaults are written exactly as declared, valid or not."""
    fixtures = check.fixtures
    for name, document, note, label in [
        ("empty_default.so", EMPTY_DEFAULT_DOC, b"", "empty default preserved"),
        (
            "default_missing.so",
            DEFAULT_MISSING_DOC,
            DEFAULT_MISSING_STDERR,
            "non-member default preserved",
        ),
    ]:
        check.expect_success_stdout(
            [fixtures / name], document, f"{label} stdout", expected_stderr=note
        )
        check.expect_success_file(
            [fixtures / name], document, f"{label} file output", expected_stderr=note
        )


def check_value_guards(check):
    """An option with no kept values is rejected."""
    fixtures = check.fixtures
    label = "all values empty"
    part = 'core option "all_empty" has no values'
    sentinel = check.next_path(label.replace(" ", "-"))
    sentinel.write_bytes(b"SENTINEL\n")
    check.expect_failure(
        ["--output", sentinel, fixtures / "all_empty_values.so"],
        label,
        expected_code=1,
        stderr_part=part,
    )
    require_equal(
        sentinel.read_bytes(), b"SENTINEL\n", f"{label} preserves output sentinel"
    )
    check.expect_failure(
        [fixtures / "all_empty_values.so"],
        f"{label} stdout",
        expected_code=1,
        stderr_part=part,
    )


def check_libm_host_symbols(check):
    """A core that leaves libm symbols to the host loads and probes."""
    check.expect_success_stdout(
        [check.fixtures / "libm_only.so"], LIBM_ONLY_DOC, "libm symbol from host"
    )


def check_init_opt_in(check):
    """--allow-init runs retro_init and retro_deinit only on request."""
    fixtures = check.fixtures

    init_marker = check.next_path("init-marker", ".txt")
    check.expect_success_stdout(
        [fixtures / "init_only.so"], ZERO_DOCUMENT, "init ignored without opt-in"
    )
    require(not init_marker.exists(), "init marker created without --allow-init")

    result, _ = check.run_probe(
        ["--allow-init", fixtures / "init_only.so"], marker=init_marker
    )
    if result.returncode != 0:
        fail(
            f"init opt-in: exit {result.returncode}; "
            f"stdout={result.stdout!r} stderr={result.stderr!r}"
        )
    require(result.stderr == b"", f"init opt-in: stderr not empty: {result.stderr!r}")
    init_document = parse_single_json(result.stdout, "init opt-in")
    check.assert_document(init_document, INIT_DOC, "init opt-in")
    require_equal(
        init_marker.read_bytes(), b"init\ndeinit\n", "init and deinit marker calls"
    )
    check.cases.append("init opt-in stdout")

    file_marker = check.next_path("init-file-marker", ".txt")
    check.expect_success_file(
        ["--allow-init", fixtures / "init_only.so"],
        INIT_DOC,
        "init opt-in file output",
        marker=file_marker,
    )
    require_equal(
        file_marker.read_bytes(),
        b"init\ndeinit\n",
        "init and deinit marker calls with file output",
    )

    check.expect_success_stdout(
        ["--allow-init", fixtures / "skip_init.so"],
        SKIP_INIT_DOC,
        "skip init when options already exist",
    )
    partial_marker = check.next_path("partial-marker", ".txt")
    result, _ = check.run_probe(
        ["--allow-init", fixtures / "init_partial.so"], marker=partial_marker
    )
    if result.returncode != 0:
        fail(
            f"partial init: exit {result.returncode}; "
            f"stdout={result.stdout!r} stderr={result.stderr!r}"
        )
    require(result.stderr == b"", f"partial init: stderr not empty: {result.stderr!r}")
    check.assert_document(
        parse_single_json(result.stdout, "partial init"),
        PARTIAL_INIT_DOC,
        "partial init callbacks and optional deinit",
    )
    require_equal(
        partial_marker.read_bytes(), b"partial_init\n", "partial init marker calls"
    )
    check.cases.append("partial init callbacks and optional deinit")


def check_content_load_options(check):
    """--content loads content and captures options declared in retro_load_game."""
    fixtures = check.fixtures
    content = check.next_path("content-load-options", ".bin")
    content.write_bytes(CONTENT_BYTES)

    marker = check.next_path("load-options-marker", ".txt")
    check.expect_success_stdout(
        ["--content", content, fixtures / "load_options.so"],
        LOAD_OPTIONS_DOC,
        "content load options stdout",
        marker=marker,
    )
    require_equal(
        marker.read_bytes(),
        b"init\nload\nunload\ndeinit\n",
        "content load options lifecycle markers",
    )

    file_marker = check.next_path("load-options-file-marker", ".txt")
    check.expect_success_file(
        ["--content", content, fixtures / "load_options.so"],
        LOAD_OPTIONS_DOC,
        "content load options file output",
        marker=file_marker,
    )
    require_equal(
        file_marker.read_bytes(),
        b"init\nload\nunload\ndeinit\n",
        "content load options file lifecycle markers",
    )

    no_marker = check.next_path("load-options-no-content-marker", ".txt")
    check.expect_success_stdout(
        [fixtures / "load_options.so"],
        ZERO_DOCUMENT,
        "load options ignored without content",
        marker=no_marker,
    )
    require(not no_marker.exists(), "load ran without --content")


def check_content_fullpath(check):
    """--content honours retro_system_info.need_fullpath."""
    fixtures = check.fixtures
    content = check.next_path("content-fullpath", ".bin")
    content.write_bytes(CONTENT_BYTES)
    marker = check.next_path("load-fullpath-marker", ".txt")
    check.expect_success_stdout(
        ["--content", content, fixtures / "load_fullpath.so"],
        ZERO_DOCUMENT,
        "content need_fullpath true",
        marker=marker,
        env_extra={"PROBE_FIXTURE_CONTENT": str(content)},
    )
    require_equal(
        marker.read_bytes(),
        b"init\nload\nunload\ndeinit\n",
        "content need_fullpath true lifecycle markers",
    )


def check_content_environment(check):
    """--content answers load environment calls with one temporary directory."""
    fixtures = check.fixtures
    content = check.next_path("content-environment", ".bin")
    content.write_bytes(CONTENT_BYTES)
    marker = check.next_path("load-environment-marker", ".txt")
    check.expect_success_stdout(
        ["--content", content, fixtures / "load_env.so"],
        ZERO_DOCUMENT,
        "content environment answers",
        marker=marker,
    )
    lines = marker.read_bytes().decode("utf-8").splitlines()
    require_equal(lines[0], "init", "content environment first marker")
    directories = [line[len("dir=") :] for line in lines if line.startswith("dir=")]
    require_equal(len(directories), 1, "content environment directory marker count")
    require_equal(
        lines[2:], ["load", "unload", "deinit"], "content environment lifecycle markers"
    )
    directory = Path(directories[0])
    require(
        not directory.exists(),
        f"content environment temporary directory was not removed: {directory}",
    )
    check.cases.append("content environment temporary directory removed")


def check_content_load_failure(check):
    """A failed retro_load_game fails the probe without unloading."""
    fixtures = check.fixtures
    content = check.next_path("content-load-failure", ".bin")
    content.write_bytes(CONTENT_BYTES)
    marker = check.next_path("load-failure-marker", ".txt")
    sentinel = check.next_path("load-failure-output")
    sentinel.write_bytes(b"SENTINEL\n")
    check.expect_failure(
        ["--output", sentinel, "--content", content, fixtures / "load_failure.so"],
        "content load failure",
        expected_code=1,
        stderr_part="retro_load_game failed",
        marker=marker,
    )
    require_equal(
        sentinel.read_bytes(),
        b"SENTINEL\n",
        "content load failure preserves output sentinel",
    )
    lines = marker.read_bytes().decode("utf-8").splitlines()
    require_equal(lines[0], "init", "content load failure first marker")
    directories = [line[len("dir=") :] for line in lines if line.startswith("dir=")]
    require_equal(len(directories), 1, "content load failure directory marker count")
    require_equal(
        lines[2:],
        ["load", "deinit"],
        "content load failure skips unload and runs deinit",
    )
    directory = Path(directories[0])
    require(
        not directory.exists(),
        f"content load failure temporary directory was not removed: {directory}",
    )
    check.cases.append("content load failure temporary directory removed")


def check_content_missing_load_symbol(check):
    """A core missing retro_load_game fails the probe and still deinits."""
    fixtures = check.fixtures
    content = check.next_path("content-load-missing", ".bin")
    content.write_bytes(CONTENT_BYTES)
    marker = check.next_path("load-missing-marker", ".txt")
    check.expect_failure(
        ["--content", content, fixtures / "load_missing.so"],
        "content missing retro_load_game",
        expected_code=1,
        stderr_part="missing retro_load_game",
        marker=marker,
    )
    require_equal(
        marker.read_bytes(),
        b"init\ndeinit\n",
        "content missing retro_load_game lifecycle markers",
    )


def check_content_cli_usage(check):
    """--content usage errors and unreadable content fail clearly."""
    fixtures = check.fixtures
    zero_fixture = fixtures / "zero.so"
    content = check.next_path("content-cli", ".bin")
    content.write_bytes(CONTENT_BYTES)
    other_content = check.next_path("content-cli-other", ".bin")
    other_content.write_bytes(CONTENT_BYTES)
    usage_cases = [
        (["--content"], "content missing value"),
        (["--content", "--root", zero_fixture], "content reserved value"),
        (["--content", "", zero_fixture], "content empty value"),
        (
            ["--content", content, "--content", other_content, zero_fixture],
            "duplicate content",
        ),
    ]
    for args, label in usage_cases:
        check.expect_failure(
            args, label, expected_code=2, stderr_part="nitropod-libretro-probe:"
        )

    missing = check.next_path("content-missing", ".bin")
    marker = check.next_path("content-missing-marker", ".txt")
    check.expect_failure(
        ["--content", missing, fixtures / "load_options.so"],
        "missing content file",
        expected_code=1,
        stderr_part="cannot read content",
        marker=marker,
    )
    require_equal(
        marker.read_bytes(),
        b"init\ndeinit\n",
        "missing content file lifecycle markers",
    )

    directory = check.workspace / "content-directory"
    directory.mkdir()
    check.expect_failure(
        ["--content", directory, fixtures / "load_options.so"],
        "directory content rejected",
        expected_code=1,
        stderr_part="unsupported non-regular file",
    )

    unreadable = check.next_path("content-unreadable", ".bin")
    unreadable.write_bytes(CONTENT_BYTES)
    os.chmod(unreadable, 0o000)
    try:
        check.expect_failure(
            ["--content", unreadable, fixtures / "load_options.so"],
            "unreadable content rejected",
            expected_code=1,
            stderr_part="cannot read content",
        )
    finally:
        os.chmod(unreadable, 0o600)


def check_content_timeouts(check):
    """A core that hangs in retro_load_game hits --timeout and cleans up."""
    fixtures = check.fixtures
    content = check.next_path("content-hang-load", ".bin")
    content.write_bytes(CONTENT_BYTES)
    marker = check.next_path("hang-load-marker", ".txt")
    output_path = check.next_path("hang-load-output")
    output_path.write_bytes(b"SENTINEL\n")
    result, elapsed = check.run_probe(
        [
            "--content",
            content,
            "--timeout",
            "1",
            "--output",
            output_path,
            fixtures / "hang_load.so",
        ],
        marker=marker,
    )
    require_equal(result.returncode, 124, "content load timeout exit code")
    require(
        0.75 <= elapsed <= 3.0,
        f"content load timeout elapsed {elapsed:.3f}s outside expected bound",
    )
    require(
        result.stdout == b"", f"content load timeout wrote stdout: {result.stdout!r}"
    )
    require_equal(
        result.stderr,
        b"nitropod-libretro-probe: timed out\n",
        "content load timeout stderr",
    )
    require_equal(
        output_path.read_bytes(),
        b"SENTINEL\n",
        "content load timeout output untouched",
    )
    lines = marker.read_bytes().decode("utf-8").splitlines()
    require_equal(lines[0], "init", "content load timeout first marker")
    require_equal(len(lines), 2, "content load timeout marker count")
    require(
        lines[1].startswith("dir="),
        f"content load timeout directory marker: {lines!r}",
    )
    directory = Path(lines[1][len("dir=") :])
    require(
        not directory.exists(),
        f"content load timeout left temporary directory: {directory}",
    )
    check.cases.append("content load timeout cleanup")


def check_noisy_output(check):
    """Constructor and environment stdout noise moves to stderr."""
    fixtures = check.fixtures

    noisy_stderr = (
        b'constructor stdout noise\nenvironment stdout noise {"fake":true}\n'
    )
    result, _ = check.run_probe([fixtures / "noisy.so"])
    if result.returncode != 0:
        fail(
            f"noisy stdout: exit {result.returncode}; "
            f"stdout={result.stdout!r} stderr={result.stderr!r}"
        )
    require_equal(result.stderr, noisy_stderr, "noisy stdout redirected to stderr")
    noisy_document = parse_single_json(result.stdout, "noisy stdout")
    check.assert_document(noisy_document, NOISY_DOC, "noisy stdout document")
    check.cases.append("noisy stdout document")

    noisy_output = check.next_path("noisy-output")
    result, _ = check.run_probe(["--output", noisy_output, fixtures / "noisy.so"])
    if result.returncode != 0:
        fail(
            f"noisy file: exit {result.returncode}; "
            f"stdout={result.stdout!r} stderr={result.stderr!r}"
        )
    require(result.stdout == b"", f"noisy file: stdout not empty: {result.stdout!r}")
    require_equal(result.stderr, noisy_stderr, "noisy file stderr redirection")
    check.assert_document(
        parse_single_json(noisy_output.read_bytes(), "noisy file"),
        NOISY_DOC,
        "noisy file document",
    )
    check.cases.append("noisy file document")


def check_output_modes(check):
    """Output file modes under a restrictive umask."""
    fixtures = check.fixtures

    existing_mode = check.next_path("existing-mode-output")
    existing_mode.write_bytes(b"SENTINEL\n")
    os.chmod(existing_mode, 0o600)
    result, _ = check.run_probe(
        ["--output", existing_mode, fixtures / "v1.so"], umask_value=0o022
    )
    if result.returncode != 0:
        fail(
            f"existing mode output: exit {result.returncode}; "
            f"stdout={result.stdout!r} stderr={result.stderr!r}"
        )
    require(result.stdout == b"", f"existing mode output: stdout not empty")
    require(result.stderr == b"", f"existing mode output: stderr not empty")
    check.assert_document(
        parse_single_json(existing_mode.read_bytes(), "existing mode output"),
        V1_DOC,
        "existing mode output",
    )
    require_equal(
        existing_mode.stat().st_mode & 0o777,
        0o600,
        "existing 0600 output preserves mode under umask 022",
    )
    check.cases.append("existing 0600 output preserves mode under umask 022")

    new_mode = check.next_path("new-mode-output")
    result, _ = check.run_probe(
        ["--output", new_mode, fixtures / "zero.so"], umask_value=0o027
    )
    if result.returncode != 0:
        fail(
            f"new mode output: exit {result.returncode}; "
            f"stdout={result.stdout!r} stderr={result.stderr!r}"
        )
    require(result.stdout == b"", "new mode output: stdout not empty")
    require(result.stderr == b"", "new mode output: stderr not empty")
    check.assert_document(
        parse_single_json(new_mode.read_bytes(), "new mode output"),
        ZERO_DOCUMENT,
        "new mode output",
    )
    require_equal(
        new_mode.stat().st_mode & 0o777,
        0o640,
        "new output respects umask 027",
    )
    check.cases.append("new output respects umask 027")


def check_unsupported_destinations(check):
    """Symlink and FIFO destinations are rejected untouched."""
    fixtures = check.fixtures

    symlink_target = check.next_path("symlink-target")
    symlink_target.write_bytes(b"TARGET\n")
    symlink_output = check.next_path("symlink-output")
    os.symlink(symlink_target, symlink_output)
    check.expect_failure(
        ["--output", symlink_output, fixtures / "v1.so"],
        "symlink output rejected",
        expected_code=1,
        stderr_part="unsupported non-regular destination",
    )
    require(symlink_output.is_symlink(), "symlink output must remain a symlink")
    require_equal(
        os.readlink(symlink_output), str(symlink_target), "symlink output target"
    )
    require_equal(
        symlink_target.read_bytes(), b"TARGET\n", "symlink target remains untouched"
    )
    check.cases.append("symlink output rejected and target untouched")

    fifo_output = check.next_path("fifo-output")
    os.mkfifo(fifo_output)
    check.expect_failure(
        ["--output", fifo_output, fixtures / "v1.so"],
        "fifo output rejected",
        expected_code=1,
        stderr_part="unsupported non-regular destination",
    )
    require(
        stat.S_ISFIFO(fifo_output.stat().st_mode),
        "fifo output must remain a FIFO",
    )
    check.cases.append("fifo output rejected and left in place")


def check_load_failures(check):
    """Libraries that cannot load, lack symbols or crash leave no output."""
    fixtures = check.fixtures

    check.expect_failure(
        [fixtures / "does-not-exist.so"],
        "missing library",
        stderr_part="cannot load",
    )
    invalid_library = check.workspace / "invalid-library.so"
    invalid_library.write_bytes(b"not a shared library\n")
    check.expect_failure(
        [invalid_library], "invalid library", stderr_part="cannot load"
    )

    missing_symbol_output = check.next_path("missing-symbol-output")
    missing_symbol_output.write_bytes(b"SENTINEL\n")
    check.expect_failure(
        ["--output", missing_symbol_output, fixtures / "no_symbol.so"],
        "missing retro_set_environment",
        stderr_part="missing retro_set_environment",
    )
    require_equal(
        missing_symbol_output.read_bytes(),
        b"SENTINEL\n",
        "missing symbol output file untouched",
    )

    for fixture_name, label in [
        ("crash_ctor.so", "crashing constructor"),
        ("crash_setenv.so", "segfaulting environment"),
        ("abort_setenv.so", "aborting environment"),
    ]:
        output_path = check.next_path(label.replace(" ", "-"))
        check.expect_failure(
            ["--output", output_path, fixtures / fixture_name], label
        )
        require(
            not output_path.exists(),
            f"{label}: failure created output file {output_path}",
        )


def check_timeouts(check):
    """Hanging fixtures time out with exit 124 and leave no temporary files."""
    fixtures = check.fixtures

    for fixture_name, extra, label in [
        ("hang_ctor.so", [], "hanging constructor"),
        ("hang_setenv.so", [], "hanging environment"),
        ("hang_init.so", ["--allow-init"], "hanging init"),
        ("hang_deinit.so", ["--allow-init"], "hanging deinit"),
        ("hang_destructor.so", [], "hanging destructor"),
    ]:
        output_path = check.next_path(label.replace(" ", "-"))
        output_path.write_bytes(b"SENTINEL\n")
        result, elapsed = check.run_probe(
            [*extra, "--timeout", "1", "--output", output_path, fixtures / fixture_name]
        )
        require_equal(result.returncode, 124, f"{label} timeout exit code")
        require(
            0.75 <= elapsed <= 3.0,
            f"{label}: timeout elapsed {elapsed:.3f}s outside expected bound",
        )
        require(result.stdout == b"", f"{label}: wrote stdout: {result.stdout!r}")
        require_equal(
            result.stderr,
            b"nitropod-libretro-probe: timed out\n",
            f"{label} stderr",
        )
        require_equal(
            output_path.read_bytes(),
            b"SENTINEL\n",
            f"{label} output file untouched",
        )
        check.cases.append(label)
    require_equal(
        list(check.workspace.glob(".nitropod-probe.tmp.*")),
        [],
        "timeout teardown leaves no temporary output files",
    )
    check.cases.append("timeout teardown leaves no temporary output files")

    result, elapsed = check.run_probe(["--timeout", "1", fixtures / "hang_destructor.so"])
    require_equal(result.returncode, 124, "hanging destructor stdout exit code")
    require(
        0.75 <= elapsed <= 3.0,
        f"hanging destructor stdout: elapsed {elapsed:.3f}s outside expected bound",
    )
    require_equal(
        result.stderr,
        b"nitropod-libretro-probe: timed out\n",
        "hanging destructor stdout stderr",
    )
    destructor_document = parse_single_json(result.stdout, "hanging destructor stdout")
    check.assert_document(
        destructor_document,
        DESTRUCTOR_DOC,
        "hanging destructor stdout pre-dlclose document",
    )
    require_equal(
        list(check.workspace.glob(".nitropod-probe.tmp.*")),
        [],
        "hanging destructor stdout leaves no temporary output files",
    )
    check.cases.append("hanging destructor stdout pre-dlclose document")


def check_invalid_utf8(check):
    """Invalid UTF-8 in probe output is rejected."""
    fixtures = check.fixtures

    for fixture_name, label in [
        ("invalid_utf8_v1.so", "invalid UTF-8 v1"),
        ("invalid_utf8_v2.so", "invalid UTF-8 v2"),
        ("invalid_utf8_legacy.so", "invalid UTF-8 legacy"),
    ]:
        sentinel = check.next_path(label.replace(" ", "-"))
        sentinel.write_bytes(b"SENTINEL\n")
        check.expect_failure(
            ["--output", sentinel, fixtures / fixture_name],
            label,
            expected_code=1,
            stderr_part="not valid UTF-8",
        )
        require_equal(
            sentinel.read_bytes(),
            b"SENTINEL\n",
            f"{label} preserves output sentinel",
        )
        check.cases.append(f"{label} preserves output sentinel")
        check.expect_failure(
            [fixtures / fixture_name],
            f"{label} stdout",
            expected_code=1,
            stderr_part="not valid UTF-8",
        )


def check_cli_usage(check):
    """Usage errors and unwritable output paths."""
    fixtures = check.fixtures

    zero_fixture = fixtures / "zero.so"
    sentinel = check.next_path("cli-sentinel")
    sentinel.write_bytes(b"SENTINEL\n")
    usage_cases = [
        ([], "no arguments"),
        (["--bogus", zero_fixture], "unknown option"),
        (["--timeout"], "timeout missing value"),
        (["--timeout", "0", zero_fixture], "timeout zero"),
        (["--timeout", "-1", zero_fixture], "timeout negative"),
        (["--timeout", "abc", zero_fixture], "timeout non-numeric"),
        (["--timeout", "1.5", zero_fixture], "timeout fractional"),
        (
            ["--timeout", "999999999999999999999999", zero_fixture],
            "timeout overflow",
        ),
        (
            ["--timeout", "1", "--timeout", "2", zero_fixture],
            "duplicate timeout",
        ),
        (
            ["--allow-init", "--allow-init", zero_fixture],
            "duplicate allow-init",
        ),
        (["--output"], "output missing value"),
        (["--output", "--root", zero_fixture], "output reserved value"),
        (["--output", "", zero_fixture], "output empty value"),
        (
            ["--output", sentinel, "--output", sentinel, zero_fixture],
            "duplicate output",
        ),
        (
            ["--output", sentinel, "--timeout", "0", zero_fixture],
            "output with invalid timeout",
        ),
        ([zero_fixture, "extra.so"], "extra positional"),
    ]
    for args, label in usage_cases:
        check.expect_failure(args, label, stderr_part="nitropod-libretro-probe:")
    require_equal(
        sentinel.read_bytes(), b"SENTINEL\n", "CLI failures leave output sentinel"
    )
    check.cases.append("CLI failures leave output sentinel")

    directory_output = check.workspace / "output-directory"
    directory_output.mkdir()
    check.expect_failure(
        ["--output", directory_output, zero_fixture],
        "output path is a directory",
        stderr_part="cannot open output",
    )
    missing_parent = check.workspace / "missing-parent" / "out.json"
    check.expect_failure(
        ["--output", missing_parent, zero_fixture],
        "output parent missing",
        stderr_part="cannot open output",
    )
    require(not missing_parent.exists(), "missing parent output unexpectedly exists")


def run_checks(check):
    check_option_documents(check)
    check_padded_values(check)
    check_declared_defaults(check)
    check_value_guards(check)
    check_libm_host_symbols(check)
    check_init_opt_in(check)
    check_content_load_options(check)
    check_content_fullpath(check)
    check_content_environment(check)
    check_content_load_failure(check)
    check_content_missing_load_symbol(check)
    check_content_cli_usage(check)
    check_content_timeouts(check)
    check_noisy_output(check)
    check_output_modes(check)
    check_unsupported_destinations(check)
    check_load_failures(check)
    check_timeouts(check)
    check_invalid_utf8(check)
    check_cli_usage(check)


def main():
    if len(sys.argv) != 5:
        fail("usage: probe.py <probe> <nitropod> <fixtures> <out>")
    probe = Path(sys.argv[1]).resolve()
    nitropod = Path(sys.argv[2]).resolve()
    fixtures = Path(sys.argv[3]).resolve()
    out_path = Path(sys.argv[4]).resolve()
    require(probe.is_file(), f"probe binary missing: {probe}")
    require(nitropod.is_file(), f"nitropod binary missing: {nitropod}")
    require(fixtures.is_dir(), f"fixture directory missing: {fixtures}")
    require(os.access(probe, os.X_OK), f"probe binary is not executable: {probe}")

    workspace = Path(tempfile.mkdtemp(prefix="nitropod-probe-check-"))
    try:
        check = Check(probe, nitropod, fixtures, workspace)
        run_checks(check)
        summary = {
            "schema": "nitropod-probe-check",
            "passed": True,
            "cases": check.cases,
            "caseCount": len(check.cases),
        }
        write_json(out_path, summary)
    finally:
        shutil.rmtree(workspace, ignore_errors=False)
        if workspace.exists():
            fail(f"temporary workspace was not removed: {workspace}")


if __name__ == "__main__":
    try:
        main()
    except Failure as error:
        sys.stderr.write(f"nitropod-probe-check: failed: {error}\n")
        raise SystemExit(1)
