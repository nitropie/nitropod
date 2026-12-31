//! The `retroarch` command-line group.

use super::merge_core;
use super::merge_error::{InputKind, MergeCoreError};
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
    core_options: Vec<PathBuf>,
    output: Option<PathBuf>,
}

fn parse_merge_core(args: &[String]) -> Result<MergeCoreArgs, PluginCliError> {
    let mut positional = Vec::new();
    let mut output = None;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--output" => {
                let value = take_merge_value(args, &mut index, "--output")?;
                if output.replace(PathBuf::from(value)).is_some() {
                    return Err(usage("--output may be given only once"));
                }
            }
            "--root" => return Err(usage("merge-core does not accept --root")),
            argument if argument.starts_with('-') => {
                return Err(usage(format!("unexpected argument \"{}\"", argument)))
            }
            argument => positional.push(PathBuf::from(argument)),
        }
        index += 1;
    }
    let mut positional = positional.into_iter();
    let spec = positional
        .next()
        .ok_or_else(|| usage("merge-core requires <spec.json> and <core-options.json>..."))?;
    let core_options: Vec<PathBuf> = positional.collect();
    if core_options.is_empty() {
        return Err(usage(
            "merge-core requires at least one <core-options.json>",
        ));
    }
    Ok(MergeCoreArgs {
        spec,
        core_options,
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

fn merge_error(error: MergeCoreError, spec: &Path, core_options: &[PathBuf]) -> PluginCliError {
    let path = match error.input() {
        InputKind::CoreOptions(index) => core_options[index].as_path(),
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
    let inputs = args
        .core_options
        .iter()
        .map(|path| load_merge_json(path, "core options"))
        .collect::<Result<Vec<_>, _>>()?;
    let (document, notes) = merge_core::merge_core_with_notes(&spec, &inputs)
        .map_err(|error| merge_error(error, &args.spec, &args.core_options))?;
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
    let options_empty = inputs.iter().all(|input| {
        input
            .get("options")
            .and_then(Json::as_array)
            .is_some_and(<[Json]>::is_empty)
    });
    let mut lines = notes;
    if options_empty {
        lines.push("note: probe reported 0 core options".to_string());
    }
    if !lines.is_empty() {
        for line in &lines {
            writeln!(stderr, "{}", line).map_err(|error| {
                PluginCliError::new("io_error", format!("cannot write stderr: {}", error))
            })?;
        }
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
