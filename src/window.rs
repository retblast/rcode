use gtk4::{prelude::*, Application, ApplicationWindow};

use crate::app::UsageMode;
use crate::settings::Settings;

/// Build the main window for the given usage mode.
///
/// The real layout lands with the design shell milestone. Until then the
/// window carries its mode as a CSS class so style rules can target it.
pub fn build(app: &Application, mode: UsageMode) -> ApplicationWindow {
	let settings = Settings::load();
	let window = ApplicationWindow::builder()
		.application(app)
		.title("rcodE")
		.default_width(settings.window_width())
		.default_height(settings.window_height())
		.build();
	window.add_css_class(match mode {
		UsageMode::Simple => "simple-mode",
		UsageMode::Complex => "complex-mode",
	});
	window
}
