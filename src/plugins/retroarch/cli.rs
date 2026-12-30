//! The `retroarch` command-line group.

use super::probe::{self, InputKind, ProbeError};
use crate::json::{self, Json};
use crate::plugin::{CliGroup, PluginCliError};

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

pub(crate) const GROUP: CliGroup = CliGroup {
    name: "retroarch",
    commands: &[("merge-core", execute_merge_core)],
};

fn usage(message: impl Into<String>) -> PluginCliError {
    PluginCliError::new("usage", message)
}

fn take_merge_value(
    args: &[String],
    index: &mut usize,
    flag: &str,
) -> Result<String, PluginCliError> {
    *index += 1;
    let value = args
        .get(*index)
        .cloned()
        .ok_or_else(|| usage(format!("{} requires a value", flag)))?;
    if value.starts_with('-') {
        return Err(usage(format!("{} requires a value", flag)));
    }
    Ok(value)
}

struct MergeCoreArgs {
    spec: PathBuf,
    probe: PathBuf,
    output: Option<PathBuf>,
}

fn parse_merge_core(args: &[String]) -> Result<MergeCoreArgs, PluginCliError> {
    let mut spec = None;
    let mut probe = None;
    let mut output = None;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--spec" => {
                let value = take_merge_value(args, &mut index, "--spec")?;
                if spec.replace(PathBuf::from(value)).is_some() {
                    return Err(usage("--spec may be given only once"));
                }
            }
            "--probe" => {
                let value = take_merge_value(args, &mut index, "--probe")?;
                if probe.replace(PathBuf::from(value)).is_some() {
                    return Err(usage("--probe may be given only once"));
                }
            }
            "--output" => {
                let value = take_merge_value(args, &mut index, "--output")?;
                if output.replace(PathBuf::from(value)).is_some() {
                    return Err(usage("--output may be given only once"));
                }
            }
            "--root" => return Err(usage("merge-core does not accept --root")),
            argument => return Err(usage(format!("unexpected argument \"{}\"", argument))),
        }
        index += 1;
    }
    let spec = spec.ok_or_else(|| usage("merge-core requires --spec <file>"))?;
    let probe = probe.ok_or_else(|| usage("merge-core requires --probe <file>"))?;
    Ok(MergeCoreArgs {
        spec,
        probe,
        output,
    })
}

fn load_merge_json(path: &Path, kind: &str) -> Result<Json, PluginCliError> {
    let text = fs::read_to_string(path).map_err(|error| {
        PluginCliError::new(
            "io_error",
            format!("cannot read {} \"{}\": {}", kind, path.display(), error),
        )
        .with_path(path)
    })?;
    json::parse(&text).map_err(|message| {
        PluginCliError::new(
            "invalid_document",
            format!("invalid {} \"{}\": {}", kind, path.display(), message),
        )
        .with_path(path)
    })
}

fn probe_error(error: ProbeError, spec: &Path, probe: &Path) -> PluginCliError {
    let path = match error.input() {
        InputKind::Probe => probe,
        InputKind::Spec => spec,
    };
    PluginCliError::new(error.code(), error.to_string()).with_path(path)
}

fn execute_merge_core(
    args: &[String],
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> Result<(), PluginCliError> {
    let args = parse_merge_core(args)?;
    let spec = load_merge_json(&args.spec, "merge spec")?;
    let probe_input = load_merge_json(&args.probe, "probe output")?;
    let document = probe::merge_core(&spec, &probe_input)
        .map_err(|error| probe_error(error, &args.spec, &args.probe))?;
    if let Some(output) = &args.output {
        let text = format!("{}\n", document.to_pretty_string());
        fs::write(output, text).map_err(|error| {
            PluginCliError::new(
                "io_error",
                format!("cannot write output \"{}\": {}", output.display(), error),
            )
            .with_path(output)
        })?;
    } else {
        write_json(stdout, &document)?;
    }
    let probe_options_empty = probe_input
        .get("options")
        .and_then(Json::as_array)
        .is_some_and(<[Json]>::is_empty);
    if probe_options_empty {
        writeln!(stderr, "note: probe reported 0 core options").map_err(|error| {
            PluginCliError::new("io_error", format!("cannot write stderr: {}", error))
        })?;
        stderr.flush().map_err(|error| {
            PluginCliError::new("io_error", format!("cannot write stderr: {}", error))
        })?;
    }
    Ok(())
}

fn write_json(writer: &mut dyn Write, value: &Json) -> Result<(), PluginCliError> {
    writeln!(writer, "{}", value.to_pretty_string()).map_err(|error| {
        PluginCliError::new("io_error", format!("cannot write stdout: {}", error))
    })?;
    writer
        .flush()
        .map_err(|error| PluginCliError::new("io_error", format!("cannot write stdout: {}", error)))
}
