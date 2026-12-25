use meniscus_core::theme::{BlurCapability, Color, Meniscus, Preferences, Tokens};

use crate::accent::palette::{DEFAULT_ACCENT, Rgb};
use crate::accent::watcher::{read_rshell_accent, rshell_config_dir};
use crate::config::settings::AppSettings;

pub fn resolve_accent_rgb(settings: &AppSettings) -> Rgb {
    if settings.accent_mode == "manual" {
        return Rgb::from_hex(&settings.accent_color).unwrap_or(DEFAULT_ACCENT);
    }
    if let Some(dir) = rshell_config_dir() {
        return read_rshell_accent(&dir).color;
    }
    DEFAULT_ACCENT
}

pub fn build_tokens(settings: &AppSettings, compositor_blur: bool) -> Tokens {
    let rgb = resolve_accent_rgb(settings);
    let color = Color::from_rgb(rgb.r, rgb.g, rgb.b);
    let force_solid =
        settings.reduced_transparency || settings.high_contrast || settings.power_saver;
    let prefs = Preferences {
        accent: Some(color),
        reduced_motion: settings.reduced_motion,
        high_contrast: settings.high_contrast,
        reduced_transparency: settings.reduced_transparency || settings.power_saver,
        compositor_blur: if compositor_blur && !force_solid {
            BlurCapability::Supported
        } else {
            BlurCapability::Unsupported
        },
        ..Default::default()
    };
    Tokens::new(Meniscus::default(), prefs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tokens_power_saver_forces_unsupported_blur() {
        let settings = AppSettings {
            power_saver: true,
            ..Default::default()
        };
        let tokens = build_tokens(&settings, true);
        assert_eq!(tokens.compositor_blur(), BlurCapability::Unsupported);
    }
}
