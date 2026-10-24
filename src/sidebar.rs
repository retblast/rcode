//! The project sidebar: file tree, footer, and the page switcher.
//!
//! The tree loads lazily: each directory's children are scanned on
//! first expansion (features.md item 5, instant open). Rows rebuild
//! from state on every change, which keeps the data model plain.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use glib::subclass::types::ObjectSubclassIsExt;
use gtk4::prelude::*;

use crate::scan::{self, Entry};

/// Sidebar state. Owned by the window, always touched on the main
/// thread.
pub struct Sidebar {
	pub state: State,
}

impl Default for Sidebar {
	fn default() -> Self {
		Self {
			state: State::default_root(),
		}
	}
}

pub struct State {
	pub root: PathBuf,
	pub entries: HashMap<PathBuf, Vec<Entry>>,
	pub selected: Option<PathBuf>,
	pub git: HashMap<PathBuf, char>,
}

impl State {
	/// The project root defaults to the working directory until opening
	/// a project is wired.
	pub fn default_root() -> Self {
		Self {
			root: std::env::current_dir().unwrap_or_default(),
			entries: HashMap::new(),
			selected: None,
			git: HashMap::new(),
		}
	}
}

/// One visible tree row.
#[derive(Debug, Clone)]
struct RowData {
	path: PathBuf,
	name: String,
	is_dir: bool,
	depth: usize,
	expanded: bool,
	selected: bool,
	badge: Option<char>,
}

/// Wire the whole sidebar: header icons, the switcher, the footer and
/// the first scan of the project root.
pub fn init(window: &crate::window::RcodeWindow) {
	let imp = window.imp();
	imp.close_button.get().set_child(Some(&crate::window::design_icon("close-app-x", 14)));
	imp.title_chevron
		.get()
		.set_paintable(Some(&crate::window::design_paintable("title-chevron", 12)));
	imp.search_button.get().set_child(Some(&crate::window::design_icon("search", 14)));
	{
		let weak = window.downgrade();
		imp.search_button.get().connect_clicked(move |_| {
			if let Some(window) = weak.upgrade() {
				crate::palette::toggle(&window);
			}
		});
	}
	imp.new_file_button.get().set_child(Some(&crate::window::design_icon("file-plus", 14)));
	imp.options_button.get().set_child(Some(&crate::window::design_icon("ellipsis", 14)));
	imp.plugins_dot
		.get()
		.set_paintable(Some(&crate::window::design_paintable("plugins-dot", 8)));
	imp.sidebar_list.get().set_selection_mode(gtk4::SelectionMode::None);
	imp.sidebar_stack.get().set_visible_child_name("files");

	let root = imp.sidebar.borrow().state.root.clone();
	set_path_label(window, &root);

	let weak = window.downgrade();
	imp.close_button.get().connect_clicked(move |_| {
		if let Some(window) = weak.upgrade() {
			window.close();
		}
	});

	init_nav(window);

	let weak = window.downgrade();
	let root_for_then = root.clone();
	crate::rt::offload(
		async move { scan::scan_dir(&root).await },
		move |entries| {
			if let Some(window) = weak.upgrade() {
				if let Ok(entries) = entries {
					window
						.imp()
						.sidebar
						.borrow_mut()
						.state
						.entries
						.insert(root_for_then, entries);
					rebuild(&window);
				}
			}
		},
	);
}

/// The icon name for a file or folder.
pub(crate) fn icon_for(name: &str, is_dir: bool) -> &'static str {
	if is_dir {
		return "folder";
	}
	let lower = name.to_lowercase();
	match lower.as_str() {
		"meson.build" | "pyproject.toml" => return "sliders",
		_ => {}
	}
	if lower.starts_with("readme") {
		return "file-text";
	}
	let code = [
		"py", "rs", "c", "h", "cpp", "hpp", "js", "ts", "go", "rb", "sh", "css", "html", "json", "xml",
		"yaml", "yml", "toml", "nix",
	];
	let extension = Path::new(&lower)
		.extension()
		.map(|e| e.to_string_lossy().into_owned())
		.unwrap_or_default();
	if code.contains(&extension.as_str()) {
		return "file-code";
	}
	"file"
}

/// Show the project path, with the home directory shortened to `~`.
fn set_path_label(window: &crate::window::RcodeWindow, root: &Path) {
	let text = root.display().to_string();
	let shortened = std::env::var("HOME")
		.ok()
		.filter(|home| root.starts_with(home))
		.and_then(|home| root.strip_prefix(&home).ok().map(|rest| format!("~{}", rest.display())));
	let label = window.imp().project_path_label.get();
	label.set_text(shortened.as_deref().unwrap_or(&text));
	label.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);
}

/// Rebuild the visible rows from state.
pub fn rebuild(window: &crate::window::RcodeWindow) {
	let rows = {
		let sidebar = window.imp().sidebar.borrow();
		visible_rows(&sidebar.state)
	};
	let list = window.imp().sidebar_list.get();
	while let Some(child) = list.first_child() {
		list.remove(&child);
	}
	let weak = window.downgrade();
	for row in rows {
		list.append(&build_row(&weak, row));
	}
}

/// Depth-first walk of the expanded directories.
fn visible_rows(state: &State) -> Vec<RowData> {
	let mut rows = Vec::new();
	walk(state, &state.root.clone(), 0, &mut rows);
	rows
}

fn walk(state: &State, dir: &Path, depth: usize, rows: &mut Vec<RowData>) {
	let Some(entries) = state.entries.get(dir) else {
		return;
	};
	for entry in entries {
		let expanded = state.entries.contains_key(&entry.path);
		rows.push(RowData {
			badge: state
				.git
				.get(&relative(state, &entry.path))
				.copied(),
			depth,
			expanded,
			is_dir: entry.is_dir,
			name: entry.name.clone(),
			path: entry.path.clone(),
			selected: state.selected.as_deref() == Some(entry.path.as_path()),
		});
		if entry.is_dir && expanded {
			walk(state, &entry.path, depth + 1, rows);
		}
	}
}

fn relative(state: &State, path: &Path) -> PathBuf {
	path.strip_prefix(&state.root)
		.map(|p| p.to_path_buf())
		.unwrap_or_else(|_| path.to_path_buf())
}

/// Build one tree row.
fn build_row(weak: &glib::WeakRef<crate::window::RcodeWindow>, data: RowData) -> gtk4::Button {
	let button = gtk4::Button::new();
	button.add_css_class("tree-row");
	if data.selected {
		button.add_css_class("tree-selected");
	}

	let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
	row.set_margin_start(14 + data.depth as i32 * 14);

	if data.is_dir {
		let chevron = if data.expanded { "chevron-down" } else { "chevron-right" };
		row.append(&crate::window::design_icon(chevron, 12));
	} else {
		let spacer = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
		spacer.set_size_request(12, -1);
		row.append(&spacer);
	}

	let base = icon_for(&data.name, data.is_dir);
	let icon_name = if data.is_dir && data.expanded {
		"folder-open"
	} else {
		base
	};
	let variant = if data.selected {
		format!("{icon_name}-blue")
	} else {
		icon_name.to_string()
	};
	let icon = crate::window::design_icon(&variant, 14);
	icon.set_margin_start(16);
	row.append(&icon);

	let label = gtk4::Label::new(Some(&data.name));
	label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
	label.set_hexpand(true);
	label.set_halign(gtk4::Align::Start);
	label.set_margin_start(10);
	label.add_css_class("tree-label");
	if data.selected {
		label.add_css_class("tree-selected");
	}
	row.append(&label);

	if let Some(letter) = data.badge {
		let badge = gtk4::Label::new(Some(&letter.to_string()));
		badge.add_css_class("tree-badge");
		if data.selected {
			badge.add_css_class("tree-selected");
		}
		badge.set_margin_end(10);
		row.append(&badge);
	}

	button.set_child(Some(&row));

	let weak = weak.clone();
	let data_for_click = data.clone();
	button.connect_clicked(move |_| {
		let Some(window) = weak.upgrade() else {
			return;
		};
		if data_for_click.is_dir {
			toggle_dir(&window, data_for_click.path.clone());
		} else {
			select_file(&window, data_for_click.path.clone());
		}
	});

	button
}

/// Expand or collapse a directory. Expanding scans it asynchronously.
pub fn toggle_dir(window: &crate::window::RcodeWindow, path: PathBuf) {
	let collapsed = window.imp().sidebar.borrow_mut().state.entries.remove(&path).is_some();
	if collapsed {
		rebuild(window);
		return;
	}
	let weak = window.downgrade();
	let scan_path = path.clone();
	crate::rt::offload(
		async move { scan::scan_dir(&scan_path).await },
		move |entries| {
			let Some(window) = weak.upgrade() else {
				return;
			};
			if let Ok(entries) = entries {
				window.imp().sidebar.borrow_mut().state.entries.insert(path, entries);
				rebuild(&window);
			}
		},
	);
}

/// Open a file row. Opening the file in the editor is the tree's
/// click behavior; the tree selection follows the active tab.
pub fn select_file(window: &crate::window::RcodeWindow, path: PathBuf) {
	crate::editor::open_file(window, path);
}

/// Replace the git change letters and refresh the badges.
pub fn set_git(window: &crate::window::RcodeWindow, files: HashMap<PathBuf, char>) {
	window.imp().sidebar.borrow_mut().state.git = files;
	rebuild(window);
}

/// Wire the three switcher buttons.
const NAV: [(&str, &str, &str); 3] = [
	("files", "files-nav", "Files"),
	("outline", "outline-nav", "Outline"),
	("plugins", "puzzle-nav", "Plugins"),
];

fn init_nav(window: &crate::window::RcodeWindow) {
	let imp = window.imp();
	let stack = imp.sidebar_stack.get();
	let toggles: Vec<gtk4::ToggleButton> = [
		imp.nav_files.get(),
		imp.nav_outline.get(),
		imp.nav_plugins.get(),
	]
	.iter()
	.map(|button| (*button).clone())
	.collect();
	for (index, button) in toggles.iter().enumerate() {
		let (page, icon, label) = NAV[index];
		button.set_child(Some(&nav_content(icon, label, false)));
		let stack = stack.clone();
		let toggles = toggles.clone();
		button.connect_toggled(move |active_button| {
			if !active_button.is_active() {
				return;
			}
			stack.set_visible_child_name(page);
			active_button.set_child(Some(&nav_content(icon, label, true)));
			for (other_index, other) in toggles.iter().enumerate() {
				if other_index != index {
					other.set_active(false);
					let (_, other_icon, other_label) = NAV[other_index];
					other.set_child(Some(&nav_content(other_icon, other_label, false)));
				}
			}
		});
	}
	imp.nav_files.get().set_active(true);
}

/// The icon+label content of a switcher button.
fn nav_content(icon: &str, label: &str, active: bool) -> gtk4::Widget {
	let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
	row.set_halign(gtk4::Align::Center);
	let variant = if active {
		format!("{icon}-blue")
	} else {
		icon.to_string()
	};
	row.append(&crate::window::design_icon(&variant, 13));
	let text = gtk4::Label::new(Some(label));
	text.add_css_class("nav-label");
	row.append(&text);
	row.upcast()
}
