//! The RetroArch keys that put a launch on the resolved display.

use super::config_layout::set_config_key;
use crate::plugin::{HandlerError, ResolvedDisplay};

/// Writes the resolved output and mode as explicit values. The keys are the same for every video
/// driver, and `video_windowed_fullscreen` is left alone. `video_monitor_index` is 1-based where
/// the display service's output index is 0-based. Without a resolved display nothing is written.
pub(super) fn apply_display_keys(
    retroarch_config: &mut String,
    display: Option<&ResolvedDisplay>,
    post_include_keys: Option<&[String]>,
) -> Result<(), HandlerError> {
    let Some(resolved) = display else {
        return Ok(());
    };
    let mode = &resolved.mode;
    let keys = [
        ("video_fullscreen", "true".to_string()),
        ("video_fullscreen_x", mode.width.to_string()),
        ("video_fullscreen_y", mode.height.to_string()),
        ("video_refresh_rate", mode.refresh_hz.to_string()),
        (
            "video_monitor_index",
            (resolved.output.index + 1).to_string(),
        ),
    ];
    for (key, value) in keys {
        set_config_key(retroarch_config, key, &value, post_include_keys)?;
    }
    Ok(())
}
