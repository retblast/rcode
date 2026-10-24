//! The Preferences dialog: switches bound live to the dconf keys.
//!
//! Every control maps to a GSettings key, so changes apply instantly to
//! open editors and persist for the next launch (features.md item 2).

use gtk4::prelude::*;

use crate::settings::Settings;

/// Open the minimal preferences window.
pub fn open(window: &crate::window::RcodeWindow) {
	let settings = Settings::load();
	let dialog = gtk4::Window::builder()
		.title("Preferences")
		.transient_for(window)
		.modal(true)
		.default_width(380)
		.resizable(false)
		.build();

	let column = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
	column.set_margin_top(16);
	column.set_margin_bottom(16);
	column.set_margin_start(16);
	column.set_margin_end(16);
	dialog.set_child(Some(&column));

	column.append(&switch_row(
		"Show line numbers",
		"show-line-numbers",
		settings.show_line_numbers(),
	));
	column.append(&switch_row(
		"Highlight current line",
		"highlight-current-line",
		settings.highlight_current_line(),
	));
	column.append(&switch_row(
		"Insert spaces instead of tabs",
		"insert-spaces",
		settings.insert_spaces(),
	));
	column.append(&switch_row("Wrap long lines", "wrap-lines", settings.wrap_lines()));
	column.append(&spin_row("Indent width", "indent-width", settings.indent_width()));

	dialog.present();
}

/// A label plus a switch, both bound to one dconf key.
fn switch_row(label_text: &str, key: &str, value: bool) -> gtk4::Widget {
	let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 12);
	let label = gtk4::Label::new(Some(label_text));
	label.set_halign(gtk4::Align::Start);
	label.set_hexpand(true);
	label.add_css_class("pref-label");
	row.append(&label);

	let settings = Settings::load();
	let switch = gtk4::Switch::new();
	switch.set_active(value);
	row.append(&switch);

	if let Some(gsettings) = settings.inner().cloned() {
		gsettings.bind(key, &switch, "active").build();
	}
	row.upcast()
}

/// A label plus a spin button for the indent width.
fn spin_row(label_text: &str, key: &str, value: u32) -> gtk4::Widget {
	let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 12);
	let label = gtk4::Label::new(Some(label_text));
	label.set_halign(gtk4::Align::Start);
	label.set_hexpand(true);
	label.add_css_class("pref-label");
	row.append(&label);

	let adjustment = gtk4::Adjustment::new(value as f64, 1.0, 8.0, 1.0, 1.0, 0.0);
	let spin = gtk4::SpinButton::new(Some(&adjustment), 1.0, 0);
	row.append(&spin);

	let settings = Settings::load();
	let key = key.to_string();
	spin.connect_value_changed(move |spin| {
		if let Some(gsettings) = settings.inner() {
			gsettings.set_uint(&key, spin.value() as u32).ok();
		}
	});

	row.upcast()
}
