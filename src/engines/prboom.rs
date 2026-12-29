//! prboom RetroArch core specialization (`system/prboom.cfg` staging).

use crate::engines::{
    RetroarchCoreSpecialization, RetroarchSpecializationContext, RetroarchSpecializationOutput,
};
use crate::game::{check_existing_confinement, confined_path};
use crate::handler::{HandlerError, LaunchFile};

pub(crate) struct PrboomSpecialization;

impl RetroarchCoreSpecialization for PrboomSpecialization {
    fn engine_id(&self) -> &'static str {
        "prboom"
    }

    fn apply(
        &self,
        ctx: &RetroarchSpecializationContext<'_>,
        plan: &mut RetroarchSpecializationOutput,
    ) -> Result<(), HandlerError> {
        let engine_object = ctx
            .engine_config
            .as_object()
            .ok_or_else(|| HandlerError::config("engines.prboom must be a JSON object"))?;
        for key in engine_object.keys() {
            if key != "config" {
                return Err(HandlerError::config(format!(
                    "engines.prboom has unknown field \"{}\"",
                    key
                )));
            }
        }
        let mut rendered = String::new();
        if let Some(config_value) = engine_object.get("config") {
            let config_object = config_value.as_object().ok_or_else(|| {
                HandlerError::config("engines.prboom.config must be a JSON object")
            })?;
            for (key, value) in config_object {
                validate_prboom_key(key)?;
                let text = value.as_str().ok_or_else(|| {
                    HandlerError::config(format!("prboom config key \"{}\" must be a string", key))
                })?;
                validate_prboom_value(key, text)?;
                if is_prboom_path_key(key) {
                    let action = format!("prboom config key \"{}\"", key);
                    let resolved = confined_path(ctx.manifest_dir, text, &action)
                        .map_err(HandlerError::config)?;
                    check_existing_confinement(ctx.manifest_dir, &resolved, &action)
                        .map_err(HandlerError::config)?;
                }
                rendered.push_str(key);
                rendered.push('\t');
                rendered.push('"');
                rendered.push_str(text);
                rendered.push('"');
                rendered.push('\n');
            }
        }
        plan.files.push(LaunchFile {
            path: ctx.launch_dir.join("system/prboom.cfg"),
            content: rendered.into_bytes(),
            mode: Some(0o644),
        });
        plan.ensure_system_directory = true;
        Ok(())
    }
}

fn is_prboom_path_key(key: &str) -> bool {
    key.starts_with("wadfile_")
        || key.starts_with("dehfile_")
        || (key.starts_with("mus_")
            && !matches!(key, "mus_pause_opt" | "mus_load_external" | "mus_opl_gain"))
        || matches!(key, "snd_soundfont" | "timidity_cfg" | "screenshot_dir")
}

fn validate_prboom_key(key: &str) -> Result<(), HandlerError> {
    if key.is_empty()
        || !key
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    {
        return Err(HandlerError::config(format!(
            "prboom config key \"{}\" must contain only ASCII letters, digits, or underscores",
            key
        )));
    }
    Ok(())
}

fn validate_prboom_value(key: &str, value: &str) -> Result<(), HandlerError> {
    if value.contains(['\n', '\r', '"', '\0']) {
        return Err(HandlerError::config(format!(
            "prboom config key \"{}\" contains a forbidden character",
            key
        )));
    }
    Ok(())
}
