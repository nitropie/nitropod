//! Command-line protocol v2 implementation.

use crate::evaluation::{
    evaluate, validate_candidate, CandidatePreset, EvaluationError, ValidationStatus,
};
use crate::game;
use crate::json::Json;
use crate::launch::{LaunchError, LaunchRuntime};
use crate::plugin::{HandlerError, Problem};
use crate::plugins::handler_for;
use crate::probe::{self, InputKind, ProbeError};
use crate::protocol;
use crate::root::Root;
use crate::schema;

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

pub const EXIT_CONFIG: i32 = 78;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CliError {
    pub code: &'static str,
    pub message: String,
    pub path: Option<String>,
}

impl CliError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        CliError {
            code,
            message: message.into(),
            path: None,
        }
    }

    pub fn with_path(mut self, path: &Path) -> Self {
        self.path = Some(path.display().to_string());
        self
    }

    pub fn exit_code(&self) -> i32 {
        EXIT_CONFIG
    }
}

pub fn error_json(code: &str, message: &str) -> Json {
    let mut document = Json::object();
    document.insert("schema", Json::String("nitropod.error".to_string()));
    document.insert("version", Json::Number(1));
    document.insert("code", Json::String(code.to_string()));
    document.insert("message", Json::String(message.to_string()));
    document
}

fn error_document(error: &CliError) -> Json {
    let mut document = error_json(error.code, &error.message);
    if let Some(path) = &error.path {
        document.insert("path", Json::String(path.clone()));
    }
    document
}

struct GlobalArgs {
    root: PathBuf,
    command: String,
    rest: Vec<String>,
}

fn usage(message: impl Into<String>) -> CliError {
    CliError::new("usage", message)
}

fn take_value(args: &[String], index: &mut usize, flag: &str) -> Result<String, CliError> {
    *index += 1;
    args.get(*index)
        .cloned()
        .ok_or_else(|| usage(format!("{} requires a value", flag)))
}

fn take_merge_value(args: &[String], index: &mut usize, flag: &str) -> Result<String, CliError> {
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

fn parse_global(args: &[String]) -> Result<GlobalArgs, CliError> {
    let mut root = None;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--root" => {
                let value = take_value(args, &mut index, "--root")?;
                if root.replace(PathBuf::from(value)).is_some() {
                    return Err(usage("--root may be given only once"));
                }
            }
            argument if argument.starts_with('-') => {
                return Err(usage(format!("unknown option \"{}\"", argument)));
            }
            _ => break,
        }
        index += 1;
    }
    let root = root.ok_or_else(|| usage("missing global --root <dir>"))?;
    if index >= args.len() {
        return Err(usage("missing subcommand"));
    }
    Ok(GlobalArgs {
        root,
        command: args[index].clone(),
        rest: args[index + 1..].to_vec(),
    })
}

fn parse_system_only(args: &[String], command: &str) -> Result<String, CliError> {
    let mut system = None;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--system" => {
                let value = take_value(args, &mut index, "--system")?;
                if system.replace(value).is_some() {
                    return Err(usage("--system may be given only once"));
                }
            }
            argument => return Err(usage(format!("unexpected argument \"{}\"", argument))),
        }
        index += 1;
    }
    system.ok_or_else(|| usage(format!("{} requires --system <s>", command)))
}

fn parse_system_and_optional_config(
    args: &[String],
    command: &str,
) -> Result<(String, Option<PathBuf>), CliError> {
    let mut system = None;
    let mut config = None;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--system" => {
                let value = take_value(args, &mut index, "--system")?;
                if system.replace(value).is_some() {
                    return Err(usage("--system may be given only once"));
                }
            }
            "--config" => {
                let value = take_value(args, &mut index, "--config")?;
                if config.replace(PathBuf::from(value)).is_some() {
                    return Err(usage("--config may be given only once"));
                }
            }
            argument => return Err(usage(format!("unexpected argument \"{}\"", argument))),
        }
        index += 1;
    }
    let system = system.ok_or_else(|| usage(format!("{} requires --system <s>", command)))?;
    Ok((system, config))
}

fn parse_system_and_config(args: &[String], command: &str) -> Result<(String, PathBuf), CliError> {
    let (system, config) = parse_system_and_optional_config(args, command)?;
    let config = config.ok_or_else(|| usage(format!("{} requires --config <file>", command)))?;
    Ok((system, config))
}

struct RunArgs {
    system: String,
    config: PathBuf,
    rom: PathBuf,
}

fn parse_run(args: &[String]) -> Result<RunArgs, CliError> {
    let mut system = None;
    let mut config = None;
    let mut index = 0usize;
    let separator = args.iter().position(|argument| argument == "--");
    let Some(separator) = separator else {
        return Err(usage("run requires -- <rom>"));
    };
    while index < separator {
        match args[index].as_str() {
            "--system" => {
                let value = take_value(args, &mut index, "--system")?;
                if system.replace(value).is_some() {
                    return Err(usage("--system may be given only once"));
                }
            }
            "--config" => {
                let value = take_value(args, &mut index, "--config")?;
                if config.replace(PathBuf::from(value)).is_some() {
                    return Err(usage("--config may be given only once"));
                }
            }
            argument => return Err(usage(format!("unexpected argument \"{}\"", argument))),
        }
        index += 1;
    }
    let trailing = &args[separator + 1..];
    if trailing.len() != 1 {
        return Err(usage("run requires exactly one rom after --"));
    }
    let system = system.ok_or_else(|| usage("run requires --system <s>"))?;
    let config = config.ok_or_else(|| usage("run requires --config <file>"))?;
    Ok(RunArgs {
        system,
        config,
        rom: PathBuf::from(&trailing[0]),
    })
}

struct MergeCoreArgs {
    spec: PathBuf,
    probe: PathBuf,
    output: Option<PathBuf>,
}

fn parse_merge_core(args: &[String]) -> Result<MergeCoreArgs, CliError> {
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

fn load_merge_json(path: &Path, kind: &str) -> Result<Json, CliError> {
    let text = fs::read_to_string(path).map_err(|error| {
        CliError::new(
            "io_error",
            format!("cannot read {} \"{}\": {}", kind, path.display(), error),
        )
        .with_path(path)
    })?;
    crate::json::parse(&text).map_err(|message| {
        CliError::new(
            "invalid_document",
            format!("invalid {} \"{}\": {}", kind, path.display(), message),
        )
        .with_path(path)
    })
}

fn probe_error(error: ProbeError, spec: &Path, probe: &Path) -> CliError {
    let path = match error.input() {
        InputKind::Probe => probe,
        InputKind::Spec => spec,
    };
    CliError::new(error.code(), error.to_string()).with_path(path)
}

fn execute_merge_core<W: Write, E: Write>(
    args: &[String],
    stdout: &mut W,
    stderr: &mut E,
) -> Result<(), CliError> {
    let args = parse_merge_core(args)?;
    let spec = load_merge_json(&args.spec, "merge spec")?;
    let probe_input = load_merge_json(&args.probe, "probe output")?;
    let document = probe::merge_core(&spec, &probe_input)
        .map_err(|error| probe_error(error, &args.spec, &args.probe))?;
    if let Some(output) = &args.output {
        let text = format!("{}\n", document.to_pretty_string());
        fs::write(output, text).map_err(|error| {
            CliError::new(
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
            CliError::new("io_error", format!("cannot write stderr: {}", error))
        })?;
        stderr.flush().map_err(|error| {
            CliError::new("io_error", format!("cannot write stderr: {}", error))
        })?;
    }
    Ok(())
}

fn load_root(path: &Path) -> Result<Root, CliError> {
    Root::load(path).map_err(|error| {
        let mut mapped = CliError::new(error.code(), error.to_string());
        if matches!(
            error,
            crate::document::DocumentError::Io { .. }
                | crate::document::DocumentError::MissingDirectory { .. }
        ) {
            mapped = mapped.with_path(path);
        }
        mapped
    })
}

fn load_candidate(path: &Path) -> Result<CandidatePreset, CliError> {
    let text = fs::read_to_string(path).map_err(|error| {
        CliError::new(
            "io_error",
            format!("cannot read config \"{}\": {}", path.display(), error),
        )
        .with_path(path)
    })?;
    let location = path.display().to_string();
    CandidatePreset::from_text_at(&text, &location)
        .map_err(|error| CliError::new(error.code(), error.to_string()).with_path(path))
}

fn require_preset(candidate: CandidatePreset) -> Result<crate::document::Preset, CliError> {
    match candidate {
        CandidatePreset::V1(preset) => Ok(preset),
        CandidatePreset::SchemaTooNew { schema, version } => Err(CliError::new(
            "unsupported_schema_version",
            format!("unsupported schema version {} for \"{}\"", version, schema),
        )),
        CandidatePreset::UnknownSchema { schema } => Err(CliError::new(
            "unknown_schema_id",
            format!("unknown schema id \"{}\"", schema),
        )),
    }
}

fn evaluation_error(error: EvaluationError) -> CliError {
    CliError::new(error.code(), error.to_string())
}

fn handler_error(error: HandlerError) -> CliError {
    CliError::new(error.code(), error.to_string())
}

fn launch_error(error: LaunchError) -> CliError {
    CliError::new(error.code(), error.to_string())
}

fn incompatible_error(problems: &[Problem]) -> CliError {
    let summary = problems
        .iter()
        .map(|problem| {
            let mut item = format!("{}: {}", problem.path, problem.kind.as_str());
            if let Some(rule) = &problem.rule {
                item.push_str(&format!(" (rule {})", rule));
            }
            item
        })
        .collect::<Vec<_>>()
        .join("; ");
    let mut error = CliError::new(
        "config_error",
        format!("preset is incompatible: {}", summary),
    );
    if let Some(first) = problems.first() {
        error = error.with_path(Path::new(&first.path));
    }
    error
}

fn validate_output(schema_name: &str, document: &Json) -> Result<(), CliError> {
    schema::validate_schema(schema_name, document).map_err(|error| {
        CliError::new(
            "invalid_document",
            format!("invalid output document: {}", error),
        )
    })
}

fn write_json<W: Write>(writer: &mut W, value: &Json) -> Result<(), CliError> {
    writeln!(writer, "{}", value.to_pretty_string())
        .map_err(|error| CliError::new("io_error", format!("cannot write stdout: {}", error)))?;
    writer
        .flush()
        .map_err(|error| CliError::new("io_error", format!("cannot write stdout: {}", error)))
}

fn execute<W: Write, E: Write>(
    args: &[String],
    stdout: &mut W,
    stderr: &mut E,
) -> Result<(), CliError> {
    if args.first().map(String::as_str) == Some("merge-core") {
        return execute_merge_core(&args[1..], stdout, stderr);
    }
    let global = parse_global(args)?;
    match global.command.as_str() {
        "merge-core" => Err(usage("merge-core does not accept --root")),
        "options" => {
            let (system, config) = parse_system_and_optional_config(&global.rest, "options")?;
            let root = load_root(&global.root)?;
            let preset = match config {
                Some(path) => {
                    let candidate = load_candidate(&path)?;
                    Some(require_preset(candidate)?)
                }
                None => None,
            };
            let document = protocol::options_document(&root, &system, preset.as_ref())
                .map_err(evaluation_error)?;
            validate_output("nitropod.options", &document)?;
            write_json(stdout, &document)
        }
        "presets" => {
            let system = parse_system_only(&global.rest, "presets")?;
            let root = load_root(&global.root)?;
            let document = protocol::presets_document(&root, &system).map_err(evaluation_error)?;
            validate_output("nitropod.presets", &document)?;
            write_json(stdout, &document)
        }
        "validate" => {
            let (system, config) = parse_system_and_config(&global.rest, "validate")?;
            let root = load_root(&global.root)?;
            let candidate = load_candidate(&config)?;
            let document = protocol::validate_document(&root, &system, &candidate)
                .map_err(evaluation_error)?;
            validate_output("nitropod.validate-result", &document)?;
            write_json(stdout, &document)
        }
        "repair" => {
            let (system, config) = parse_system_and_config(&global.rest, "repair")?;
            let root = load_root(&global.root)?;
            let candidate = load_candidate(&config)?;
            let preset = require_preset(candidate)?;
            let document =
                protocol::repair_document(&root, &system, &preset).map_err(evaluation_error)?;
            validate_output("nitropod.preset", &document)?;
            write_json(stdout, &document)
        }
        "run" => {
            let run = parse_run(&global.rest)?;
            let root = load_root(&global.root)?;
            let candidate = load_candidate(&run.config)?;
            let report =
                validate_candidate(&root, &run.system, &candidate).map_err(evaluation_error)?;
            if report.status != ValidationStatus::Compatible {
                return Err(incompatible_error(&report.problems));
            }
            let preset = require_preset(candidate)?;
            let evaluation = evaluate(&root, &run.system, &preset).map_err(evaluation_error)?;
            let template = root.template(&preset.template).ok_or_else(|| {
                CliError::new(
                    "unknown_template",
                    format!(
                        "unknown template \"{}\" for system \"{}\"",
                        preset.template, run.system
                    ),
                )
            })?;
            let game = game::load_game_manifest(&run.rom).map_err(|error| {
                CliError::new(error.code(), error.to_string()).with_path(error.path())
            })?;
            let handler = handler_for(template);
            let runtime = LaunchRuntime::create().map_err(launch_error)?;
            let plan = handler
                .compose_for_game(&root, template, &evaluation.config, &game, runtime.path())
                .map_err(handler_error)?;
            for file in &plan.files {
                runtime
                    .write_file(&file.path, &file.content, file.mode)
                    .map_err(launch_error)?;
            }
            for link in &plan.links {
                runtime
                    .link_catalog(&link.path, &link.catalog_path)
                    .map_err(launch_error)?;
            }
            Err(launch_error(runtime.exec_with_env(
                &plan.program,
                &plan.prefix_args,
                &plan.args,
                plan.rom.as_deref(),
                plan.stdin,
                &plan.env,
                &plan.ensure_dirs,
            )))
        }
        other => Err(usage(format!("unknown subcommand \"{}\"", other))),
    }
}

pub fn run_cli<W: Write, E: Write>(
    args: &[String],
    stdout: &mut W,
    stderr: &mut E,
) -> Result<(), CliError> {
    let result = execute(args, stdout, stderr);
    if let Err(error) = &result {
        let document = error_document(error);
        let _ = writeln!(stderr, "{}", document.to_pretty_string());
        let _ = stderr.flush();
    }
    result
}
