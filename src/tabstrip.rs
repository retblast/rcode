//! The document tab strip: one pill per open file, the active tab
//! highlighted, dirty dots, close buttons, the new tab button, and
//! the two-sided split tab with its alt-hover close-both button.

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
			Slot::Split { left, right } => {
				strip.append(&split_tab(window, *left, *right, Some(index) == active));
			}
			Slot::Single(id) => {
				let Some(file) = tabs.file(*id) else {
					continue;
				};
				strip.append(&tab_button(window, *id, &file.path, file.dirty, Some(index) == active));
			}
		}
	}
	strip.append(&new_tab_button(window));
}

/// Rebuild the strip off the current event. Rebuilding while a
/// pointer crossing is being processed (alt press with the pointer on
/// the tab, hover enter) trips GDK crossing invariants.
pub fn rebuild_later(window: &crate::window::RcodeWindow) {
	let window = window.clone();
	glib::idle_add_local_once(move || {
		rebuild(&window);
	});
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
	button.set_valign(gtk4::Align::Center);
	button.set_size_request(-1, 40);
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
				crate::editor::open_file(&window, path.clone());
			}
		});
	}
	button.upcast()
}

/// The two-sided split tab (report §4.3-4.4): fixed 464px, two 232px
/// halves with a 1px divider; an empty half renders as a reserved,
/// header-colored slot. While ALT is held on hover, a red button that
/// closes both files appears at its right edge.
fn split_tab(
	window: &crate::window::RcodeWindow,
	left: Option<tabs::Id>,
	right: Option<tabs::Id>,
	_active: bool,
) -> gtk4::Widget {
	let tabs = window.imp().tabs.borrow();
	let pill = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
	pill.set_valign(gtk4::Align::Center);
	pill.set_size_request(-1, 40);
	pill.add_css_class("split-tab");

	pill.append(&half(window, left, tabs::Side::Left));
	let divider = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
	divider.set_size_request(1, 40);
	divider.add_css_class("split-divider");
	pill.append(&divider);
	pill.append(&half(window, right, tabs::Side::Right));
	drop(tabs);

	// The alt-hover close-both button.
	let imp = window.imp();
	let show_red = imp.alt_held.get() && imp.hovering_split.get();
	if show_red {
		let red = gtk4::Button::new();
		red.add_css_class("split-close-both");
		red.set_size_request(28, 28);
		red.set_child(Some(&crate::window::design_icon("close-app-x", 14)));
		let weak = window.downgrade();
		red.connect_clicked(move |_| {
			if let Some(window) = weak.upgrade() {
				crate::editor::close_both(&window);
			}
		});
		pill.append(&red);
	}

	pill.upcast()
}

/// Attach the strip-level hover tracking, once. The strip survives
/// rebuilds; a rebuilt pill would miss enter events from a stationary
/// pointer, so the controller watches the whole strip and uses pick()
/// to decide whether the pointer is over the split tab.
pub fn init_strip_hover(window: &crate::window::RcodeWindow) {
	let strip = window.imp().tab_strip.get();
	let weak = window.downgrade();
	let motion = gtk4::EventControllerMotion::new();
	motion.connect_enter(move |_, x, y| {
		if let Some(window) = weak.upgrade() {
			let strip = window.imp().tab_strip.get();
			sync_hover(&window, &strip, x, y);
		}
	});
	let weak = window.downgrade();
	motion.connect_motion(move |_, x, y| {
		if let Some(window) = weak.upgrade() {
			let strip = window.imp().tab_strip.get();
			sync_hover(&window, &strip, x, y);
		}
	});
	let weak = window.downgrade();
	motion.connect_leave(move |_| {
		if let Some(window) = weak.upgrade() {
			if window.imp().hovering_split.replace(false) && window.imp().alt_held.get() {
				rebuild_later(&window);
			}
		}
	});
	strip.add_controller(motion);
}

/// Track whether the strip position (x, y) sits on the split tab and
/// rebuild on hover transitions while ALT is held.
fn sync_hover(window: &crate::window::RcodeWindow, strip: &gtk4::Box, x: f64, y: f64) {
	let over_split = strip
		.pick(x, y, gtk4::PickFlags::DEFAULT)
		.is_some_and(|picked| {
			picked.has_css_class("split-tab") || has_ancestor_class(&picked, "split-tab")
		});
	let was = window.imp().hovering_split.replace(over_split);
	if was != over_split && window.imp().alt_held.get() {
		rebuild_later(window);
	}
}

fn has_ancestor_class(widget: &gtk4::Widget, class: &str) -> bool {
	let mut parent = widget.parent();
	while let Some(current) = parent {
		if current.has_css_class(class) {
			return true;
		}
		parent = current.parent();
	}
	false
}

/// One half of the split tab: file content, or the reserved empty
/// slot in the header color.
fn half(window: &crate::window::RcodeWindow, id: Option<tabs::Id>, side: tabs::Side) -> gtk4::Widget {
	let holder = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
	holder.add_css_class("split-half");
	holder.set_size_request(232, 40);
	let Some(id) = id else {
		holder.add_css_class("empty-half");
		return holder.upcast();
	};
	let display = {
		let tabs = window.imp().tabs.borrow();
		tabs.file(id).map(|file| crate::editor::display_name(&file.path))
	};
	let dirty = window.imp().tabs.borrow().file(id).map(|file| file.dirty).unwrap_or(false);
	let Some(display) = display else {
		holder.add_css_class("empty-half");
		return holder.upcast();
	};

	let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
	row.set_margin_start(12);
	row.set_margin_end(8);
	row.append(&crate::window::design_icon("tab-icon-blue", 14));

	let label = gtk4::Label::new(Some(&display));
	label.add_css_class("tab-label");
	label.add_css_class("tab-active");
	label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
	label.set_width_chars(12);
	label.set_halign(gtk4::Align::Start);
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
				crate::editor::close_side(&window, side);
			}
		});
	}
	row.append(&close);

	// Clicking the half focuses its pane.
	{
		let weak = window.downgrade();
		let click = gtk4::GestureClick::new();
		click.connect_pressed(move |_, _, _, _| {
			if let Some(window) = weak.upgrade() {
				crate::editor::set_focus(&window, side);
			}
		});
		row.add_controller(click);
	}

	holder.append(&row);
	holder.upcast()
}

fn new_tab_button(window: &crate::window::RcodeWindow) -> gtk4::Widget {
	let button = gtk4::Button::new();
	button.set_valign(gtk4::Align::Center);
	button.set_size_request(-1, 40);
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
