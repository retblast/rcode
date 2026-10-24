//! The document tab strip: one pill per open file, the active tab
//! highlighted, dirty dots, close buttons, and the new tab button.

use glib::subclass::types::ObjectSubclassIsExt;
use gtk4::prelude::*;

use crate::tabs::{self, Slot};

/// Rebuild the strip from the tab model.
pub fn rebuild(window: &crate::window::RcodeWindow) {
	let strip = window.imp().tab_strip.get();
	while let Some(child) = strip.first_child() {
		strip.remove(&child);
	}
	let tabs = window.imp().tabs.borrow();
	let active = tabs.active_slot();
	for (index, slot) in tabs.slots().iter().enumerate() {
		match slot {
			// The two-sided split tab arrives with the split milestone;
			// until then a split slot renders its left file.
			Slot::Split { .. } | Slot::Single(_) => {
				let Some(id) = slot.ids().into_iter().flatten().next() else {
					continue;
				};
				let Some(file) = tabs.file(id) else {
					continue;
				};
				let is_active = Some(index) == active;
				strip.append(&tab_button(window, id, &file.path, file.dirty, is_active));
			}
		}
	}
	strip.append(&new_tab_button(window));
}

fn tab_button(
	window: &crate::window::RcodeWindow,
	id: tabs::Id,
	path: &std::path::Path,
	dirty: bool,
	is_active: bool,
) -> gtk4::Widget {
	let path = path.to_path_buf();
	let button = gtk4::Button::new();
	button.add_css_class("tab-button");
	if is_active {
		button.add_css_class("tab-active");
	}

	let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
	let icon_name = if is_active { "tab-icon-blue" } else { "tab-icon" };
	row.append(&crate::window::design_icon(icon_name, 14));

	let label = gtk4::Label::new(Some(&crate::editor::display_name(&path)));
	label.add_css_class("tab-label");
	label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
	label.set_max_width_chars(20);
	row.append(&label);

	if dirty {
		let dot = gtk4::Image::from_paintable(Some(&crate::window::design_paintable("dirty-dot", 8)));
		dot.set_margin_start(4);
		row.append(&dot);
	}

	let close = gtk4::Button::new();
	close.add_css_class("tab-close");
	close.set_child(Some(&crate::window::design_icon("tab-close-x", 12)));
	{
		let weak = window.downgrade();
		close.connect_clicked(move |_| {
			if let Some(window) = weak.upgrade() {
				crate::editor::close_file(&window, id);
			}
		});
	}
	row.append(&close);

	button.set_child(Some(&row));

	{
		let weak = window.downgrade();
		button.connect_clicked(move |_| {
			if let Some(window) = weak.upgrade() {
				crate::editor::open_file(&window, path.to_path_buf());
			}
		});
	}
	button.upcast()
}

fn new_tab_button(window: &crate::window::RcodeWindow) -> gtk4::Widget {
	let button = gtk4::Button::new();
	button.add_css_class("new-tab-button");
	button.set_child(Some(&crate::window::design_icon("new-tab-plus", 12)));
	let weak = window.downgrade();
	button.connect_clicked(move |_| {
		if let Some(window) = weak.upgrade() {
			crate::editor::new_untitled(&window);
		}
	});
	button.upcast()
}
