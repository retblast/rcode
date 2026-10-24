use gio::prelude::*;

pub const APP_ID: &str = "io.github.retblast.rcode";

pub const DEFAULT_WINDOW_WIDTH: i32 = 1280;
pub const DEFAULT_WINDOW_HEIGHT: i32 = 848;

/// Access to the dconf-backed settings of the app.
///
/// All app settings live in our GSettings schema. If the schema is not
/// installed, the fallback defaults keep the app usable.
pub struct Settings {
	inner: Option<gio::Settings>,
}

impl Settings {
	pub fn load() -> Self {
		// Look the schema up first. Settings::new aborts when the schema is
		// missing, so the app would crash on systems without the schema.
		let schema = gio::SettingsSchemaSource::default()
			.and_then(|source| source.lookup(APP_ID, false));
		let inner = schema
			.map(|schema| gio::Settings::new_full(&schema, None::<&gio::SettingsBackend>, None));
		Self { inner }
	}

	fn int_or(&self, key: &str, default: i32) -> i32 {
		match &self.inner {
			Some(settings) => settings.int(key),
			None => default,
		}
	}

	fn bool_or(&self, key: &str, default: bool) -> bool {
		match &self.inner {
			Some(settings) => settings.boolean(key),
			None => default,
		}
	}

	fn uint_or(&self, key: &str, default: u32) -> u32 {
		match &self.inner {
			Some(settings) => settings.uint(key),
			None => default,
		}
	}

	/// The underlying GSettings object, for property bindings.
	pub fn inner(&self) -> Option<&gio::Settings> {
		self.inner.as_ref()
	}

	pub fn window_width(&self) -> i32 {
		self.int_or("window-width", DEFAULT_WINDOW_WIDTH)
	}

	pub fn window_height(&self) -> i32 {
		self.int_or("window-height", DEFAULT_WINDOW_HEIGHT)
	}

	pub fn show_line_numbers(&self) -> bool {
		self.bool_or("show-line-numbers", true)
	}

	pub fn highlight_current_line(&self) -> bool {
		self.bool_or("highlight-current-line", true)
	}

	pub fn indent_width(&self) -> u32 {
		self.uint_or("indent-width", 4)
	}

	pub fn insert_spaces(&self) -> bool {
		self.bool_or("insert-spaces", true)
	}

	pub fn wrap_lines(&self) -> bool {
		self.bool_or("wrap-lines", false)
	}

	pub fn set_window_size(&self, width: i32, height: i32) {
		if let Some(settings) = &self.inner {
			settings.set_int("window-width", width).ok();
			settings.set_int("window-height", height).ok();
		}
	}

	/// The usage mode to fall back to when the command line does not
	/// name a file or directory (features.md item 6).
	pub fn default_usage_mode(&self) -> String {
		match &self.inner {
			Some(settings) => settings.string("usage-mode").to_string(),
			None => "complex".to_string(),
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn fallback_defaults_are_stable() {
		// These constants are the in-code fallback. The schema file is the
		// source of truth for the stored defaults; both must agree.
		assert_eq!(DEFAULT_WINDOW_WIDTH, 1280);
		assert_eq!(DEFAULT_WINDOW_HEIGHT, 848);
	}
	#[test]
	fn works_with_and_without_schema() {
		let settings = Settings::load();
		if std::env::var_os("GSETTINGS_SCHEMA_DIR").is_some() {
			// Inside the dev shell the compiled schema must load and report
			// the same defaults as the schema file.
			assert!(settings.inner.is_some(), "schema should load in the dev shell");
			assert_eq!(settings.window_width(), 1280);
			assert_eq!(settings.window_height(), 848);
			assert!(settings.show_line_numbers());
			assert!(settings.highlight_current_line());
			assert_eq!(settings.indent_width(), 4);
			assert!(settings.insert_spaces());
			assert!(!settings.wrap_lines());
		} else {
			// Without the schema the app falls back to the in-code defaults.
			assert!(settings.inner.is_none());
			assert_eq!(settings.window_width(), DEFAULT_WINDOW_WIDTH);
			assert_eq!(settings.window_height(), DEFAULT_WINDOW_HEIGHT);
			assert!(settings.show_line_numbers());
			assert!(settings.insert_spaces());
			assert!(!settings.wrap_lines());
		}
	}
}
