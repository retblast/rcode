use gio::prelude::*;
use gio::Settings;

use crate::config::snippets::{default_snippet_dirs, load_snippets, SnippetReport};
use crate::tabs::model::LineEnding;

pub const SCHEMA_ID: &str = "io.github.retblast.rcode";

#[derive(Clone)]
pub struct AppSettings {
    pub gsettings: Option<Settings>,
    pub snippets: SnippetReport,
}

impl AppSettings {
    pub fn load() -> Self {
        let snippets = load_snippets(&default_snippet_dirs());
        let gsettings = gio::SettingsSchemaSource::default()
            .and_then(|source| source.lookup(SCHEMA_ID, true))
            .map(|_| Settings::new(SCHEMA_ID));
        Self {
            gsettings,
            snippets,
        }
    }

    pub fn tab_width(&self) -> u32 {
        if let Some(snippet) = self.snippets.get("tab-width") {
            if let Ok(val) = snippet.value.parse::<u32>() {
                return val.clamp(1, 16);
            }
        }
        self.gsettings
            .as_ref()
            .map_or(4, |s| s.int("tab-width").clamp(1, 16) as u32)
    }

    pub fn set_tab_width(&self, width: u32) {
        if self.snippets.is_locked("tab-width") {
            return;
        }
        if let Some(s) = &self.gsettings {
            let _ = s.set_int("tab-width", width.clamp(1, 16) as i32);
        }
    }

    pub fn insert_spaces(&self) -> bool {
        if let Some(snippet) = self.snippets.get("insert-spaces") {
            if let Ok(val) = snippet.value.parse::<bool>() {
                return val;
            }
        }
        self.gsettings
            .as_ref()
            .is_none_or(|s| s.boolean("insert-spaces"))
    }

    pub fn set_insert_spaces(&self, val: bool) {
        if let Some(s) = &self.gsettings {
            let _ = s.set_boolean("insert-spaces", val);
        }
    }

    pub fn show_line_numbers(&self) -> bool {
        if let Some(snippet) = self.snippets.get("show-line-numbers") {
            if let Ok(val) = snippet.value.parse::<bool>() {
                return val;
            }
        }
        self.gsettings
            .as_ref()
            .is_none_or(|s| s.boolean("show-line-numbers"))
    }

    pub fn set_show_line_numbers(&self, val: bool) {
        if let Some(s) = &self.gsettings {
            let _ = s.set_boolean("show-line-numbers", val);
        }
    }

    pub fn line_ending(&self) -> LineEnding {
        if let Some(snippet) = self.snippets.get("line-ending") {
            return LineEnding::parse(&snippet.value);
        }
        self.gsettings.as_ref().map_or(LineEnding::Lf, |s| {
            LineEnding::parse(&s.string("line-ending"))
        })
    }

    pub fn set_line_ending(&self, ending: LineEnding) {
        if let Some(s) = &self.gsettings {
            let _ = s.set_string("line-ending", ending.as_str());
        }
    }

    pub fn accent_mode(&self) -> String {
        if let Some(snippet) = self.snippets.get("accent-mode") {
            return snippet.value.clone();
        }
        self.gsettings.as_ref().map_or_else(
            || "theme".to_string(),
            |s| s.string("accent-mode").to_string(),
        )
    }

    pub fn set_accent_mode(&self, mode: &str) {
        if let Some(s) = &self.gsettings {
            let _ = s.set_string("accent-mode", mode);
        }
    }

    pub fn accent_color(&self) -> String {
        if let Some(snippet) = self.snippets.get("accent-color") {
            return snippet.value.clone();
        }
        self.gsettings.as_ref().map_or_else(
            || "#357bd4".to_string(),
            |s| s.string("accent-color").to_string(),
        )
    }

    pub fn set_accent_color(&self, hex: &str) {
        if let Some(s) = &self.gsettings {
            let _ = s.set_string("accent-color", hex);
        }
    }

    pub fn ui_font(&self) -> String {
        self.snippets
            .get("ui-font")
            .map(|v| v.value.clone())
            .or_else(|| {
                self.gsettings
                    .as_ref()
                    .map(|s| s.string("ui-font").to_string())
            })
            .unwrap_or_default()
    }

    pub fn mono_font(&self) -> String {
        self.snippets
            .get("mono-font")
            .map(|v| v.value.clone())
            .or_else(|| {
                self.gsettings
                    .as_ref()
                    .map(|s| s.string("mono-font").to_string())
            })
            .unwrap_or_default()
    }

    pub fn serif_font(&self) -> String {
        self.snippets
            .get("serif-font")
            .map(|v| v.value.clone())
            .or_else(|| {
                self.gsettings
                    .as_ref()
                    .map(|s| s.string("serif-font").to_string())
            })
            .unwrap_or_default()
    }

    pub fn sidebar_visible(&self) -> bool {
        self.gsettings
            .as_ref()
            .is_none_or(|s| s.boolean("sidebar-visible"))
    }

    pub fn set_sidebar_visible(&self, val: bool) {
        if let Some(s) = &self.gsettings {
            let _ = s.set_boolean("sidebar-visible", val);
        }
    }

    pub fn sidebar_section(&self) -> i32 {
        self.gsettings
            .as_ref()
            .map_or(0, |s| s.int("sidebar-section").clamp(0, 2))
    }

    pub fn set_sidebar_section(&self, section: i32) {
        if let Some(s) = &self.gsettings {
            let _ = s.set_int("sidebar-section", section.clamp(0, 2));
        }
    }

    pub fn terminal_visible(&self) -> bool {
        self.gsettings
            .as_ref()
            .is_some_and(|s| s.boolean("terminal-visible"))
    }

    pub fn set_terminal_visible(&self, val: bool) {
        if let Some(s) = &self.gsettings {
            let _ = s.set_boolean("terminal-visible", val);
        }
    }

    pub fn reduced_motion(&self) -> bool {
        self.gsettings
            .as_ref()
            .is_some_and(|s| s.boolean("reduced-motion"))
    }

    pub fn set_reduced_motion(&self, val: bool) {
        if let Some(s) = &self.gsettings {
            let _ = s.set_boolean("reduced-motion", val);
        }
    }

    pub fn reduced_transparency(&self) -> bool {
        self.gsettings
            .as_ref()
            .is_some_and(|s| s.boolean("reduced-transparency"))
    }

    pub fn set_reduced_transparency(&self, val: bool) {
        if let Some(s) = &self.gsettings {
            let _ = s.set_boolean("reduced-transparency", val);
        }
    }

    pub fn high_contrast(&self) -> bool {
        self.gsettings
            .as_ref()
            .is_some_and(|s| s.boolean("high-contrast"))
    }

    pub fn set_high_contrast(&self, val: bool) {
        if let Some(s) = &self.gsettings {
            let _ = s.set_boolean("high-contrast", val);
        }
    }

    pub fn power_saver(&self) -> bool {
        self.gsettings
            .as_ref()
            .is_some_and(|s| s.boolean("power-saver"))
    }

    pub fn set_power_saver(&self, val: bool) {
        if let Some(s) = &self.gsettings {
            let _ = s.set_boolean("power-saver", val);
        }
    }

    pub fn window_size(&self) -> (i32, i32) {
        let Some(s) = &self.gsettings else {
            return (1360, 860);
        };
        (
            s.int("window-width").clamp(480, 7680),
            s.int("window-height").clamp(360, 4320),
        )
    }

    pub fn set_window_size(&self, width: i32, height: i32) {
        if let Some(s) = &self.gsettings {
            let _ = s.set_int("window-width", width.clamp(480, 7680));
            let _ = s.set_int("window-height", height.clamp(360, 4320));
        }
    }

    pub fn is_solid_surface(&self) -> bool {
        self.reduced_transparency() || self.high_contrast() || self.power_saver()
    }
}
