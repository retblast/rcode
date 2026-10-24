//! The application menu: primary and alternate item sets, the popover,
//! and the ALT live swap.
//!
//! While the menu is open, holding ALT replaces every item with its
//! alternate. Releasing ALT restores the primary set. Both sets come
//! from the design exports; the alternate set keeps the feature rule
//! that ALL items change.

use gtk4::glib;
use gtk4::prelude::*;

/// The right-hand text of a menu row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Right {
	/// A keyboard shortcut.
	Accel(&'static str),
	/// A status hint, rendered like a shortcut.
	Hint(&'static str),
}

/// What clicking the row does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
	/// Opens a new application window with the same usage mode.
	NewWindow,
	/// Closes the window the menu belongs to.
	CloseWindow,
	/// Opens a file through the system file dialog.
	OpenFile,
	/// Saves every open file with a real path.
	SaveAll,
	/// Saves the active file.
	Save,
	/// Opens the fuzzy file palette.
	OpenPalette,
	/// Opens the preferences dialog.
	Preferences,
	/// The milestone that owns this feature wires it up later.
	Placeholder,
}

/// One menu row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Item {
	pub label: &'static str,
	pub right: Option<Right>,
	pub action: Action,
}

/// The primary menu, per the "Application menu popover" design export.
pub const PRIMARY: [Item; 9] = [
	Item { label: "New window", right: Some(Right::Accel("Ctrl+Shift+N")), action: Action::NewWindow },
	Item { label: "Open project…", right: Some(Right::Accel("Ctrl+O")), action: Action::Placeholder },
	Item { label: "Close window", right: Some(Right::Accel("Ctrl+Shift+W")), action: Action::CloseWindow },
	Item { label: "Save all", right: Some(Right::Accel("Ctrl+S")), action: Action::SaveAll },
	Item { label: "Preferences", right: Some(Right::Accel("Ctrl+,")), action: Action::Preferences },
	Item { label: "Plugins", right: Some(Right::Hint("3 active")), action: Action::Placeholder },
	Item { label: "Keyboard shortcuts", right: Some(Right::Accel("Ctrl+K Ctrl+S")), action: Action::Placeholder },
	Item { label: "Help", right: None, action: Action::Placeholder },
	Item { label: "About rcodE", right: None, action: Action::Placeholder },
];

/// The alternate menu, shown while ALT is held. Every item differs from
/// the primary set. Accels shown here are the natural bindings of the
/// alternate actions; rows without an agreed binding stay bare until
/// their milestone wires them.
pub const ALTERNATE: [Item; 9] = [
	Item { label: "New tab", right: Some(Right::Accel("Ctrl+T")), action: Action::Placeholder },
	Item { label: "Open file…", right: None, action: Action::OpenFile },
	Item { label: "Close tab", right: Some(Right::Accel("Ctrl+W")), action: Action::Placeholder },
	Item { label: "Save", right: None, action: Action::Save },
	Item { label: "Toggle usage mode", right: None, action: Action::Placeholder },
	Item { label: "Reload plugins", right: None, action: Action::Placeholder },
	Item { label: "Command palette", right: Some(Right::Accel("Ctrl+P")), action: Action::OpenPalette },
	Item { label: "Report issue", right: None, action: Action::Placeholder },
	Item { label: "About plugins", right: None, action: Action::Placeholder },
];

/// Pick the set for the current ALT state.
pub fn set_for(alt_held: bool) -> &'static [Item] {
	if alt_held {
		&ALTERNATE
	} else {
		&PRIMARY
	}
}

/// Build the application menu popover.
///
/// The popover aligns its right edge with the menu button (NE to NE
/// anchor, per GTK's BOTTOM placement rules for halign=END). The arrow
/// is disabled; the design popover is a plain rounded rectangle.
pub fn popover() -> gtk4::Popover {
	let contents = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
	contents.set_width_request(280);
	contents.add_css_class("rcode-menu-box");

	let popover = gtk4::Popover::new();
	popover.set_has_arrow(false);
	popover.set_halign(gtk4::Align::End);
	popover.add_css_class("rcode-menu");
	popover.set_child(Some(&contents));

	{
		let contents = contents.clone();
		popover.connect_map(move |_| {
			rebuild(&contents, set_for(false));
			// Focus the first row so key events reach the popover.
			if let Some(first) = contents.first_child() {
				first.grab_focus();
			}
		});
	}

	// ALT held with the menu open swaps every item live.
	let alt_held = std::rc::Rc::new(std::cell::Cell::new(false));
	{
		let pressed_contents = contents.clone();
		let pressed_alt = alt_held.clone();
		let controller = gtk4::EventControllerKey::new();
		controller.connect_key_pressed(move |_, key, _, state| {
			let is_alt = matches!(key, gtk4::gdk::Key::Alt_L | gtk4::gdk::Key::Alt_R);
			let plain = is_alt
				&& !state.intersects(
					gtk4::gdk::ModifierType::CONTROL_MASK
						| gtk4::gdk::ModifierType::SHIFT_MASK
						| gtk4::gdk::ModifierType::SUPER_MASK,
				);
			// Key repeat fires this handler for every repeat; the flag
			// keeps the swap single-shot.
			if plain && !pressed_alt.get() {
				pressed_alt.set(true);
				rebuild(&pressed_contents, set_for(true));
			}
			glib::Propagation::Proceed
		});
		let released_contents = contents.clone();
		let released_alt = alt_held.clone();
		controller.connect_key_released(move |_, key, _, _| {
			let is_alt = matches!(key, gtk4::gdk::Key::Alt_L | gtk4::gdk::Key::Alt_R);
			if is_alt && released_alt.get() {
				released_alt.set(false);
				rebuild(&released_contents, set_for(false));
			}
		});
		popover.add_controller(controller);
	}

	popover
}

/// Replace the rows of the popover body with the given set.
fn rebuild(contents: &gtk4::Box, items: &[Item]) {
	while let Some(child) = contents.first_child() {
		contents.remove(&child);
	}
	for (index, item) in items.iter().enumerate() {
		contents.append(&row(item));
		if index + 1 < items.len() {
			contents.append(&gtk4::Separator::new(gtk4::Orientation::Horizontal));
		}
	}
}

/// Build one menu row.
fn row(item: &Item) -> gtk4::Button {
	let button = gtk4::Button::new();
	button.add_css_class("menu-row");

	let layout = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
	layout.set_hexpand(true);
	let label = gtk4::Label::new(Some(item.label));
	label.add_css_class("menu-item-label");
	layout.append(&label);
	if let Some(right) = item.right {
		let spacer = gtk4::Label::new(None);
		spacer.set_hexpand(true);
		layout.append(&spacer);
		let text = match right {
			Right::Accel(text) | Right::Hint(text) => text,
		};
		let right_label = gtk4::Label::new(Some(text));
		right_label.add_css_class("menu-item-accel");
		layout.append(&right_label);
	}
	button.set_child(Some(&layout));

	match item.action {
		Action::NewWindow => {
			button.connect_clicked(|b| {
				if let Some(root) = b.root() {
					if let Some(win) = root.downcast_ref::<gtk4::ApplicationWindow>() {
						if let Some(app) = win.application() {
							if let Some(window) = root.downcast_ref::<crate::window::RcodeWindow>() {
								crate::window::open_new(&app, window.mode());
							}
						}
					}
				}
			});
		}
		Action::CloseWindow => {
			button.connect_clicked(|b| {
				if let Some(root) = b.root() {
					if let Some(win) = root.downcast_ref::<gtk4::ApplicationWindow>() {
						win.close();
					}
				}
			});
		}
		Action::OpenFile => {
			button.connect_clicked(|b| {
				let Some(root) = b.root() else {
					return;
				};
				let Some(window) = root.downcast_ref::<crate::window::RcodeWindow>().cloned() else {
					return;
				};
				let dialog = gtk4::FileDialog::new();
				dialog.set_title("Open File");
				let window_for_dialog = window.clone();
				dialog.open(Some(&window_for_dialog), None::<&gio::Cancellable>, move |result| {
					if let Ok(file) = result {
						if let Some(path) = file.path() {
							crate::editor::open_file(&window, path);
						}
					}
				});
			});
		}
		Action::SaveAll => {
			button.connect_clicked(|b| {
				if let Some(root) = b.root() {
					if let Some(window) = root.downcast_ref::<crate::window::RcodeWindow>() {
						crate::editor::save_all(window);
					}
				}
			});
		}
		Action::Save => {
			button.connect_clicked(|b| {
				if let Some(root) = b.root() {
					if let Some(window) = root.downcast_ref::<crate::window::RcodeWindow>() {
						crate::editor::save_active(window);
					}
				}
			});
		}
		Action::OpenPalette => {
			button.connect_clicked(|b| {
				if let Some(root) = b.root() {
					if let Some(window) = root.downcast_ref::<crate::window::RcodeWindow>() {
						crate::palette::toggle(window);
					}
				}
			});
		}
		Action::Preferences => {
			button.connect_clicked(|b| {
				if let Some(root) = b.root() {
					if let Some(window) = root.downcast_ref::<crate::window::RcodeWindow>() {
						crate::preferences::open(window);
					}
				}
			});
		}
		Action::Placeholder => {
			// Wired when the owning milestone lands.
		}
	}

	button
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn primary_set_matches_the_design() {
		assert_eq!(PRIMARY.len(), 9);
		let labels: Vec<&str> = PRIMARY.iter().map(|item| item.label).collect();
		assert_eq!(
			labels,
			[
				"New window",
				"Open project…",
				"Close window",
				"Save all",
				"Preferences",
				"Plugins",
				"Keyboard shortcuts",
				"Help",
				"About rcodE",
			]
		);
		assert_eq!(PRIMARY[0].right, Some(Right::Accel("Ctrl+Shift+N")));
		assert_eq!(PRIMARY[1].right, Some(Right::Accel("Ctrl+O")));
		assert_eq!(PRIMARY[2].right, Some(Right::Accel("Ctrl+Shift+W")));
		assert_eq!(PRIMARY[3].right, Some(Right::Accel("Ctrl+S")));
		assert_eq!(PRIMARY[4].right, Some(Right::Accel("Ctrl+,")));
		assert_eq!(PRIMARY[5].right, Some(Right::Hint("3 active")));
		assert_eq!(PRIMARY[6].right, Some(Right::Accel("Ctrl+K Ctrl+S")));
		assert_eq!(PRIMARY[7].right, None);
		assert_eq!(PRIMARY[8].right, None);
	}

	#[test]
	fn alternate_set_changes_every_item() {
		assert_eq!(ALTERNATE.len(), 9);
		for (primary, alternate) in PRIMARY.iter().zip(ALTERNATE.iter()) {
			assert_ne!(
				primary.label,
				alternate.label,
				"alternate of {:?} must differ",
				primary.label
			);
		}
		let labels: Vec<&str> = ALTERNATE.iter().map(|item| item.label).collect();
		assert_eq!(
			labels,
			[
				"New tab",
				"Open file…",
				"Close tab",
				"Save",
				"Toggle usage mode",
				"Reload plugins",
				"Command palette",
				"Report issue",
				"About plugins",
			]
		);
	}

	#[test]
	fn set_for_selects_by_alt_state() {
		assert_eq!(set_for(false), PRIMARY.as_slice());
		assert_eq!(set_for(true), ALTERNATE.as_slice());
	}

	#[test]
	fn implemented_actions_live_where_expected() {
		// Primary: New window, Save all, Preferences. Alternate: Open
		// file, Save, Command palette.
		assert_eq!(PRIMARY[0].action, Action::NewWindow);
		assert_eq!(PRIMARY[2].action, Action::CloseWindow);
		assert_eq!(PRIMARY[3].action, Action::SaveAll);
		assert_eq!(PRIMARY[4].action, Action::Preferences);
		assert_eq!(ALTERNATE[1].action, Action::OpenFile);
		assert_eq!(ALTERNATE[3].action, Action::Save);
		assert_eq!(ALTERNATE[6].action, Action::OpenPalette);
		for (index, item) in ALTERNATE.iter().enumerate() {
			if index != 1 && index != 3 && index != 6 {
				assert_eq!(item.action, Action::Placeholder);
			}
		}
	}
}
