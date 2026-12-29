use std::fs;
use std::path::PathBuf;

use crate::config::snippets::{SnippetReport, default_snippet_dirs, load_snippets};
use crate::tabs::model::LineEnding;

#[derive(Debug, Clone)]
pub struct AppSettings {
    pub tab_width: u32,
    pub insert_spaces: bool,
    pub show_line_numbers: bool,
    pub line_ending: LineEnding,
    pub accent_mode: String,
    pub accent_color: String,
    pub sidebar_visible: bool,
    pub sidebar_section: usize,
    pub terminal_visible: bool,
    pub reduced_motion: bool,
    pub reduced_transparency: bool,
    pub high_contrast: bool,
    pub power_saver: bool,
    pub snippets: SnippetReport,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            tab_width: 4,
            insert_spaces: true,
            show_line_numbers: true,
            line_ending: LineEnding::Lf,
            accent_mode: "theme".to_string(),
            accent_color: "#357bd4".to_string(),
            sidebar_visible: true,
            sidebar_section: 0,
            terminal_visible: false,
            reduced_motion: false,
            reduced_transparency: false,
            high_contrast: false,
            power_saver: false,
            snippets: SnippetReport::default(),
        }
    }
}

impl AppSettings {
    pub fn load() -> Self {
        let mut settings = Self::default();
        if let Some(path) = default_settings_path()
            && let Ok(content) = fs::read_to_string(&path)
        {
            settings.apply_toml(&content);
        }
        settings.snippets = load_snippets(&default_snippet_dirs());
        settings.apply_snippets();
        settings
    }

    pub fn save(&self) {
        let Some(path) = default_settings_path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let content = format!(
            "\
tab_width = {}
insert_spaces = {}
show_line_numbers = {}
line_ending = \"{}\"
accent_mode = \"{}\"
accent_color = \"{}\"
sidebar_visible = {}
sidebar_section = {}
terminal_visible = {}
reduced_motion = {}
reduced_transparency = {}
high_contrast = {}
power_saver = {}
",
            self.tab_width,
            self.insert_spaces,
            self.show_line_numbers,
            self.line_ending.as_str(),
            self.accent_mode,
            self.accent_color,
            self.sidebar_visible,
            self.sidebar_section,
            self.terminal_visible,
            self.reduced_motion,
            self.reduced_transparency,
            self.high_contrast,
            self.power_saver,
        );
        let _ = fs::write(path, content);
    }

    #[allow(dead_code)]
    pub fn is_solid_surface(&self) -> bool {
        self.reduced_transparency || self.high_contrast || self.power_saver
    }

    fn apply_toml(&mut self, content: &str) {
        let Ok(table) = toml::from_str::<toml::Table>(content) else {
            return;
        };
        if let Some(v) = table.get("tab_width").and_then(toml::Value::as_integer) {
            self.tab_width = v.clamp(1, 16) as u32;
        }
        if let Some(v) = table.get("insert_spaces").and_then(toml::Value::as_bool) {
            self.insert_spaces = v;
        }
        if let Some(v) = table
            .get("show_line_numbers")
            .and_then(toml::Value::as_bool)
        {
            self.show_line_numbers = v;
        }
        if let Some(v) = table.get("line_ending").and_then(toml::Value::as_str) {
            self.line_ending = LineEnding::parse(v);
        }
        if let Some(v) = table.get("accent_mode").and_then(toml::Value::as_str) {
            self.accent_mode = v.to_string();
        }
        if let Some(v) = table.get("accent_color").and_then(toml::Value::as_str) {
            self.accent_color = v.to_string();
        }
        if let Some(v) = table.get("sidebar_visible").and_then(toml::Value::as_bool) {
            self.sidebar_visible = v;
        }
        if let Some(v) = table
            .get("sidebar_section")
            .and_then(toml::Value::as_integer)
        {
            self.sidebar_section = v.clamp(0, 2) as usize;
        }
        if let Some(v) = table.get("terminal_visible").and_then(toml::Value::as_bool) {
            self.terminal_visible = v;
        }
        if let Some(v) = table.get("reduced_motion").and_then(toml::Value::as_bool) {
            self.reduced_motion = v;
        }
        if let Some(v) = table
            .get("reduced_transparency")
            .and_then(toml::Value::as_bool)
        {
            self.reduced_transparency = v;
        }
        if let Some(v) = table.get("high_contrast").and_then(toml::Value::as_bool) {
            self.high_contrast = v;
        }
        if let Some(v) = table.get("power_saver").and_then(toml::Value::as_bool) {
            self.power_saver = v;
        }
    }

    fn apply_snippets(&mut self) {
        if let Some(v) = self
            .snippets
            .get("tab-width")
            .and_then(|s| s.value.parse::<u32>().ok())
        {
            self.tab_width = v.clamp(1, 16);
        }
        if let Some(v) = self
            .snippets
            .get("insert-spaces")
            .and_then(|s| s.value.parse::<bool>().ok())
        {
            self.insert_spaces = v;
        }
        if let Some(v) = self
            .snippets
            .get("show-line-numbers")
            .and_then(|s| s.value.parse::<bool>().ok())
        {
            self.show_line_numbers = v;
        }
        if let Some(v) = self.snippets.get("line-ending") {
            self.line_ending = LineEnding::parse(&v.value);
        }
        if let Some(v) = self.snippets.get("accent-mode") {
            self.accent_mode = v.value.clone();
        }
        if let Some(v) = self.snippets.get("accent-color") {
            self.accent_color = v.value.clone();
        }
    }
}

pub fn default_settings_path() -> Option<PathBuf> {
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
        return Some(PathBuf::from(xdg).join("rcode").join("settings.toml"));
    }
    std::env::var_os("HOME").map(|home| {
        PathBuf::from(home)
            .join(".config")
            .join("rcode")
            .join("settings.toml")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_settings_applies_toml_and_clamps_ranges() {
        let mut s = AppSettings::default();
        s.apply_toml("tab_width = 99\naccent_mode = \"manual\"\npower_saver = true\n");
        assert_eq!(s.tab_width, 16);
        assert_eq!(s.accent_mode, "manual");
        assert!(s.power_saver);
        assert!(s.is_solid_surface());
    }
}
