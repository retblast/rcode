//! The code editor: buffers, panes, the breadcrumb and status values.
//!
//! Files load through the async runtime and install into per-pane
//! views. The tab state lives in `crate::tabs`; this module renders
//! what the model says and keeps the buffers.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use glib::subclass::types::ObjectSubclassIsExt;
use gtk4::prelude::*;
use sourceview5::prelude::*;

use crate::tabs::{self, Side};

/// Editor-owned state, always touched on the main thread.
#[derive(Default)]
pub struct Editor {
	buffers: HashMap<tabs::Id, sourceview5::Buffer>,
	views: [Option<sourceview5::View>; 2],
	stacks: [Option<gtk4::Stack>; 2],
	labels: EditorLabels,
	untitled_count: u64,
}

/// Status widgets owned by the editor.
#[derive(Default)]
struct EditorLabels {
	memory: Option<gtk4::Label>,
	language: Option<gtk4::Label>,
}

/// The monospace font from the user's preferences, with a generic
/// fallback (features.md item 7).
pub fn preferred_font_css() -> String {
	let description = interface_font().unwrap_or_else(|| "Monospace 13".to_string());
	match parse_font_description(&description) {
		Some((family, pixels)) => format!("textview {{ font-family: '{family}'; font-size: {pixels}px; }}"),
		None => "textview { font-family: monospace; font-size: 13px; }".to_string(),
	}
}

/// The interface schema's monospace font, when the schema exists.
fn interface_font() -> Option<String> {
	let schema = gio::SettingsSchemaSource::default()?
		.lookup("org.gnome.desktop.interface", false)?;
	let settings = gio::Settings::new_full(&schema, None::<&gio::SettingsBackend>, None);
	let value = settings.string("monospace-font-name");
	if value.is_empty() {
		None
	} else {
		Some(value.to_string())
	}
}

/// The RSS value of a `/proc/self/status` page, in kilobytes.
fn parse_rss_kb(status: &str) -> Option<u64> {
	for line in status.lines() {
		if let Some(rest) = line.strip_prefix("VmRSS:") {
			let kb = rest.trim().trim_end_matches("kB").trim();
			return kb.parse().ok();
		}
	}
	None
}

/// Split a font description like "JetBrains Mono 13" into family and
/// pixel size. Returns None when the description has no size.
fn parse_font_description(description: &str) -> Option<(String, i32)> {
	let parsed = gtk4::pango::FontDescription::from_string(description);
	let family = parsed.family()?;
	let size = parsed.size();
	if family.is_empty() || size <= 0 {
		return None;
	}
	// Pango sizes are points * PANGO_SCALE; CSS wants pixels.
	let points = size as f64 / gtk4::pango::SCALE as f64;
	let pixels = (points * 96.0 / 72.0).round() as i32;
	Some((family.to_string(), pixels))
}

/// The breadcrumb segments for a file relative to the project root.
pub fn breadcrumb_segments(root: &Path, path: &Path) -> Vec<String> {
	let mut segments = Vec::new();
	if let Ok(relative) = path.strip_prefix(root) {
		for component in relative.components() {
			segments.push(component.as_os_str().to_string_lossy().into_owned());
		}
	} else {
		segments.push(path.to_string_lossy().into_owned());
	}
	if segments.is_empty() {
		segments.push(display_name(path).to_string());
	}
	segments
}

/// Display name for a file: "Untitled N" for the synthetic untitled
/// paths, otherwise the file name.
pub fn display_name(path: &Path) -> String {
	let text = path.to_string_lossy();
	if let Some(rest) = text.strip_prefix("untitled-") {
		return format!("Untitled {rest}");
	}
	path.file_name()
		.map(|name| name.to_string_lossy().into_owned())
		.unwrap_or_else(|| text.into_owned())
}

/// "LF" or "CRLF" depending on the content's first line ending.
fn detect_eol(text: &str) -> &'static str {
	if text.contains("\r\n") {
		"CRLF"
	} else {
		"LF"
	}
}

/// A fresh untitled path, unique in this window.
fn fresh_untitled(editor: &mut Editor) -> PathBuf {
	editor.untitled_count += 1;
	PathBuf::from(format!("untitled-{}", editor.untitled_count))
}

/// Is this one of the synthetic untitled paths?
fn is_untitled(path: &Path) -> bool {
	path.to_string_lossy().starts_with("untitled-")
}

/// Wire the editor: views, empty states, status bar, font, scheme.
pub fn init(window: &crate::window::RcodeWindow) {
	let imp = window.imp();
	let pane = imp.left_pane.get();
	let stack = gtk4::Stack::new();
	let view = sourceview5::View::new();
	configure_view(&view);
	bind_editor_settings(&view);
	let scrolled = gtk4::ScrolledWindow::new();
	scrolled.set_child(Some(&view));
	scrolled.set_vexpand(true);
	stack.add_titled(&scrolled, Some("editor"), "Editor");
	stack.add_titled(
		&empty_state(window, &["Open an existing file or create a new one."]),
		Some("empty"),
		"Empty",
	);
	stack.set_visible_child_name("empty");
	pane.append(&stack);

	// The right pane mirrors the left, with the split-specific empty
	// copy (report §5). It stays hidden until the split is toggled on.
	let right = imp.right_pane.get();
	let right_stack = gtk4::Stack::new();
	let right_view = sourceview5::View::new();
	configure_view(&right_view);
	bind_editor_settings(&right_view);
	let right_scrolled = gtk4::ScrolledWindow::new();
	right_scrolled.set_child(Some(&right_view));
	right_scrolled.set_vexpand(true);
	right_stack.add_titled(&right_scrolled, Some("editor"), "Editor");
	right_stack.add_titled(
		&empty_state(
			window,
			&[
				"Open an existing file or create a new one to populate the",
				"right side of the split.",
			],
		),
		Some("empty"),
		"Empty",
	);
	right_stack.set_visible_child_name("empty");
	right.append(&right_stack);
	right.set_visible(false);

	{
		let mut editor = imp.editor.borrow_mut();
		editor.views[0] = Some(view);
		editor.stacks[0] = Some(stack);
		editor.views[1] = Some(right_view);
		editor.stacks[1] = Some(right_stack);
	}

	// Focus follows the clicked pane.
	for (view, side) in [
		(imp.editor.borrow().views[0].clone(), Side::Left),
		(imp.editor.borrow().views[1].clone(), Side::Right),
	] {
		let Some(view) = view else {
			continue;
		};
		let click = gtk4::GestureClick::new();
		let weak = window.downgrade();
		click.connect_pressed(move |_, _, _, _| {
			if let Some(window) = weak.upgrade() {
				set_focus(&window, side);
			}
		});
		view.add_controller(click);
	}

	// The code font follows the user's monospace preference.
	let provider = gtk4::CssProvider::new();
	provider.load_from_data(&preferred_font_css());
	gtk4::style_context_add_provider_for_display(
		&gtk4::gdk::Display::default().expect("no display"),
		&provider,
		gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
	);

	// The design color scheme.
	if let Some(manifest_dir) = option_env!("CARGO_MANIFEST_DIR") {
		let schemes = manifest_dir.to_string() + "/data/styles";
		sourceview5::StyleSchemeManager::default().append_search_path(schemes.as_str());
	}

	// Status icons and pill content.
	imp.error_icon
		.get()
		.set_paintable(Some(&crate::window::design_paintable("error", 13)));
	imp.warning_icon
		.get()
		.set_paintable(Some(&crate::window::design_paintable("warning", 13)));

	let (pill, memory_label) = status_pill_content();
	imp.memory_button.get().set_child(Some(&pill));
	let (language, language_label) = language_content("Plain Text");
	imp.language_button.get().set_child(Some(&language));
	{
		let mut editor = imp.editor.borrow_mut();
		editor.labels.memory = Some(memory_label);
		editor.labels.language = Some(language_label);
	}

	// Refresh the memory pill on a slow timer.
	let weak = window.downgrade();
	glib::timeout_add_seconds_local(2, move || {
		if let Some(window) = weak.upgrade() {
			update_memory(&window);
			glib::ControlFlow::Continue
		} else {
			glib::ControlFlow::Break
		}
	});
	update_memory(window);
}

fn status_pill_content() -> (gtk4::Widget, gtk4::Label) {
	let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
	let icon = gtk4::Image::from_paintable(Some(&crate::window::design_paintable("chip", 13)));
	row.append(&icon);
	let label = gtk4::Label::new(Some(""));
	row.append(&label);
	(row.upcast(), label)
}

fn language_content(name: &str) -> (gtk4::Widget, gtk4::Label) {
	let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 4);
	let label = gtk4::Label::new(Some(name));
	row.append(&label);
	let chevron = gtk4::Image::from_paintable(Some(&crate::window::design_paintable("status-chev", 12)));
	row.append(&chevron);
	(row.upcast(), label)
}

fn update_memory(window: &crate::window::RcodeWindow) {
	let megabytes = std::fs::read_to_string("/proc/self/status")
		.ok()
		.and_then(|status| parse_rss_kb(&status))
		.map(|kb| kb / 1024);
	if let Some(mb) = megabytes {
		if let Some(label) = window.imp().editor.borrow().labels.memory.clone() {
			label.set_text(&format!("{mb} MB"));
		}
	}
}

/// Shared view configuration.
fn configure_view(view: &sourceview5::View) {
	view.set_show_line_numbers(true);
	view.set_highlight_current_line(true);
	view.set_insert_spaces_instead_of_tabs(true);
	view.set_tab_width(4);
	view.set_auto_indent(true);
	view.add_css_class("rcode-view");
	view.set_monospace(true);
}

/// Bind the view's editor properties to dconf. Changes apply live, both
/// from the Preferences dialog and from `gsettings` on the command line.
fn bind_editor_settings(view: &sourceview5::View) {
	let Some(settings) = crate::settings::Settings::load().inner().cloned() else {
		return;
	};
	settings
		.bind("show-line-numbers", view, "show-line-numbers")
		.build();
	settings
		.bind("highlight-current-line", view, "highlight-current-line")
		.build();
	settings.bind("indent-width", view, "indent-width").build();
	settings
		.bind("insert-spaces", view, "insert-spaces-instead-of-tabs")
		.build();
	// Wrap mode is an enum property; a bool key maps through a manual
	// connection instead of gio's automatic binding.
	view.set_wrap_mode(if crate::settings::Settings::load().wrap_lines() {
		gtk4::WrapMode::Word
	} else {
		gtk4::WrapMode::None
	});
	{
		let view = view.clone();
		settings.connect_changed(Some("wrap-lines"), move |gsettings, _| {
			view.set_wrap_mode(if gsettings.boolean("wrap-lines") {
				gtk4::WrapMode::Word
			} else {
				gtk4::WrapMode::None
			});
		});
	}
}

/// The centered "no file selected" state (report §5), with the
/// Open file and New file actions.
pub fn empty_state(window: &crate::window::RcodeWindow, lines: &[&str]) -> gtk4::Widget {
	let column = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
	column.set_hexpand(true);
	column.set_vexpand(true);
	column.add_css_class("empty-state");

	let inner = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
	inner.set_halign(gtk4::Align::Center);
	inner.set_valign(gtk4::Align::Center);

	let icon_holder = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
	icon_holder.add_css_class("empty-state-icon");
	icon_holder.set_size_request(56, 56);
	icon_holder.set_halign(gtk4::Align::Center);
	icon_holder.append(&gtk4::Image::from_paintable(Some(
		&crate::window::design_paintable("file", 20),
	)));
	inner.append(&icon_holder);

	let title = gtk4::Label::new(Some("No file selected"));
	title.add_css_class("empty-state-title");
	title.set_halign(gtk4::Align::Center);
	inner.append(&title);

	for line in lines {
		let body = gtk4::Label::new(Some(line));
		body.add_css_class("empty-state-body");
		body.set_halign(gtk4::Align::Center);
		inner.append(&body);
	}

	let buttons = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
	buttons.set_halign(gtk4::Align::Center);
	buttons.set_margin_top(12);

	let open = gtk4::Button::new();
	open.add_css_class("empty-state-button");
	{
		let icon = gtk4::Image::from_paintable(Some(&crate::window::design_paintable("folder-open", 14)));
		let label = gtk4::Label::new(Some("Open file"));
		let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
		row.append(&icon);
		row.append(&label);
		open.set_child(Some(&row));
		let weak = window.downgrade();
		open.connect_clicked(move |_| {
			if let Some(window) = weak.upgrade() {
				crate::editor::pick_and_open(&window);
			}
		});
	}
	buttons.append(&open);

	let new = gtk4::Button::new();
	new.add_css_class("empty-state-button");
	{
		let icon = gtk4::Image::from_paintable(Some(&crate::window::design_paintable("file-plus", 14)));
		let label = gtk4::Label::new(Some("New file"));
		let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
		row.append(&icon);
		row.append(&label);
		new.set_child(Some(&row));
		let weak = window.downgrade();
		new.connect_clicked(move |_| {
			if let Some(window) = weak.upgrade() {
				crate::editor::new_untitled(&window);
			}
		});
	}
	buttons.append(&new);

	inner.append(&buttons);
	column.append(&inner);
	column.upcast()
}

/// Ask for a file and open it.
pub fn pick_and_open(window: &crate::window::RcodeWindow) {
	let window = window.clone();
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
}

/// Open a file into a tab, loading its content asynchronously.
pub fn open_file(window: &crate::window::RcodeWindow, path: PathBuf) {
	let id = window.imp().tabs.borrow_mut().open(&path);
	if window.imp().editor.borrow().buffers.contains_key(&id) {
		after_activation(window);
		return;
	}
	let weak = window.downgrade();
	let read_path = path.clone();
	crate::rt::offload(
		async move { tokio::fs::read(&read_path).await },
		move |bytes| {
			let Some(window) = weak.upgrade() else {
				return;
			};
			match bytes {
				Ok(bytes) => {
					let text = String::from_utf8_lossy(&bytes).into_owned();
					install_buffer(&window, id, &text);
				}
				Err(_) => {
					// Unreadable file: undo the tab again.
					window.imp().tabs.borrow_mut().close_single(id);
					crate::tabstrip::rebuild(&window);
					sync_panes(&window);
				}
			}
		},
	);
}

/// Create a new untitled document.
pub fn new_untitled(window: &crate::window::RcodeWindow) {
	let path = {
		let mut editor = window.imp().editor.borrow_mut();
		fresh_untitled(&mut editor)
	};
	let id = window.imp().tabs.borrow_mut().open(&path);
	install_buffer(window, id, "");
	window.imp().tabs.borrow_mut().set_dirty(id, true);
	defer_after_activation(window);
}

fn install_buffer(window: &crate::window::RcodeWindow, id: tabs::Id, text: &str) {
	let path = window
		.imp()
		.tabs
		.borrow()
		.file(id)
		.map(|file| file.path.clone())
		.unwrap_or_default();
	eprintln!("rcode-install: {} bytes -> {}", text.len(), path.display());

	let buffer = sourceview5::Buffer::new(None);
	if let Some(language) = sourceview5::LanguageManager::default()
		.guess_language(path.file_name().and_then(|n| n.to_str()), None)
	{
		buffer.set_language(Some(&language));
	}
	if let Some(scheme) = sourceview5::StyleSchemeManager::default().scheme("rcode") {
		buffer.set_style_scheme(Some(&scheme));
	}
	buffer.set_text(text);
	buffer.set_modified(false);

	// Track the cursor for the status bar.
	{
		let weak = window.downgrade();
		buffer.connect_cursor_position_notify(move |buffer| {
			if let Some(window) = weak.upgrade() {
				update_cursor(&window, buffer.upcast_ref::<gtk4::TextBuffer>());
			}
		});
	}
	// Track modifications for the dirty dot.
	{
		let weak = window.downgrade();
		buffer.connect_modified_changed(move |buffer| {
			if let Some(window) = weak.upgrade() {
				let dirty = buffer.is_modified();
				window.imp().tabs.borrow_mut().set_dirty(id, dirty);
				crate::tabstrip::rebuild(&window);
			}
		});
	}

	// EOL for the status bar.
	let eol = detect_eol(text);
	window.imp().eol_label.get().set_text(eol);

	window.imp().editor.borrow_mut().buffers.insert(id, buffer);
	after_activation(window);
}

/// Refresh panes, strip, breadcrumb and status after any model change.
fn after_activation(window: &crate::window::RcodeWindow) {
	sync_panes(window);
	crate::tabstrip::rebuild(window);
	update_breadcrumb(window);
	update_status(window);
	update_tree_selection(window);
}

/// Like `after_activation`, but off the current event: rebuilding the
/// strip while the clicked widget is still handling its press breaks
/// GDK crossing invariants.
fn defer_after_activation(window: &crate::window::RcodeWindow) {
	let window = window.clone();
	glib::idle_add_local_once(move || {
		after_activation(&window);
	});
}

fn sync_panes(window: &crate::window::RcodeWindow) {
	let imp = window.imp();
	let (left_id, right_id, split_on) = {
		let tabs = imp.tabs.borrow();
		(tabs.pane_file(Side::Left), tabs.pane_file(Side::Right), tabs.is_split())
	};
	imp.right_pane.get().set_visible(split_on);
	let editor = imp.editor.borrow();
	for (side, id) in [(Side::Left, left_id), (Side::Right, right_id)] {
		let index = match side {
			Side::Left => 0,
			Side::Right => 1,
		};
		let (Some(view), Some(stack)) = (editor.views[index].clone(), editor.stacks[index].clone()) else {
			continue;
		};
		match id {
			Some(id) => {
				let buffer = editor.buffers.get(&id).cloned();
				if let Some(buffer) = buffer {
					view.set_buffer(Some(&buffer));
					stack.set_visible_child_name("editor");
				}
			}
			None => stack.set_visible_child_name("empty"),
		}
	}
}

/// Toggle the split on or off (features.md item 8).
pub fn toggle_split(window: &crate::window::RcodeWindow) {
	window.imp().tabs.borrow_mut().toggle_split();
	let split_on = window.imp().tabs.borrow().is_split();
	let split_button = window.imp().split_button.get();
	if split_on {
		split_button.add_css_class("split-active");
	} else {
		split_button.remove_css_class("split-active");
	}
	defer_after_activation(window);
}

/// Focus one side of the split; the status bar and breadcrumb follow.
pub fn set_focus(window: &crate::window::RcodeWindow, side: Side) {
	window.imp().tabs.borrow_mut().set_focus(side);
	update_breadcrumb(window);
	update_status(window);
}

/// Close the file on one side of the split tab; the side becomes the
/// empty state.
pub fn close_side(window: &crate::window::RcodeWindow, side: Side) {
	let closed = {
		let tabs = window.imp().tabs.borrow();
		tabs.split_file(side)
	};
	window.imp().tabs.borrow_mut().close_side(side);
	if let Some(id) = closed {
		window.imp().editor.borrow_mut().buffers.remove(&id);
	}
	defer_after_activation(window);
}

/// The alt-hover action: close both files of the split at once.
pub fn close_both(window: &crate::window::RcodeWindow) {
	let (left, right) = {
		let tabs = window.imp().tabs.borrow();
		tabs.split_pair().unwrap_or((None, None))
	};
	window.imp().tabs.borrow_mut().close_both();
	for id in [left, right].into_iter().flatten() {
		window.imp().editor.borrow_mut().buffers.remove(&id);
	}
	defer_after_activation(window);
}

fn update_breadcrumb(window: &crate::window::RcodeWindow) {
	let imp = window.imp();
	let breadcrumb = imp.breadcrumb.get();
	while let Some(child) = breadcrumb.first_child() {
		breadcrumb.remove(&child);
	}
	let Some(id) = imp.tabs.borrow().active_file() else {
		return;
	};
	let Some(path) = imp.tabs.borrow().file(id).map(|file| file.path.clone()) else {
		return;
	};
	let root = imp.sidebar.borrow().state.root.clone();
	let segments = breadcrumb_segments(&root, &path);
	for (index, segment) in segments.iter().enumerate() {
		if index > 0 {
			breadcrumb.append(&gtk4::Image::from_paintable(Some(
				&crate::window::design_paintable("chevron-right", 12),
			)));
		}
		let label = gtk4::Label::new(Some(segment));
		label.add_css_class("breadcrumb-segment");
		label.set_margin_start(6);
		label.set_margin_end(6);
		breadcrumb.append(&label);
	}
}

fn update_status(window: &crate::window::RcodeWindow) {
	let imp = window.imp();
	// Language name.
	let language = imp
		.editor
		.borrow()
		.views[0]
		.as_ref()
		.and_then(|view| view.buffer().downcast_ref::<sourceview5::Buffer>().cloned())
		.and_then(|buffer| buffer.language().map(|l| l.name().to_string()))
		.unwrap_or_else(|| "Plain Text".to_string());
	if let Some(label) = imp.editor.borrow().labels.language.clone() {
		label.set_text(&language);
	}
	// Cursor position.
	if let Some(view) = imp.editor.borrow().views[0].clone() {
		update_cursor_from_view(window, &view);
	}
}

fn update_cursor_from_view(window: &crate::window::RcodeWindow, view: &sourceview5::View) {
	let buffer = view.buffer();
	update_cursor(window, &buffer);
}

fn update_cursor(window: &crate::window::RcodeWindow, buffer: &gtk4::TextBuffer) {
	let insert = buffer.iter_at_offset(buffer.cursor_position());
	let line = insert.line() + 1;
	let column = insert.line_offset() + 1;
	window
		.imp()
		.cursor_label
		.get()
		.set_text(&format!("Ln {line}, Col {column}"));
}

fn update_tree_selection(window: &crate::window::RcodeWindow) {
	let imp = window.imp();
	let selected = {
		let tabs = imp.tabs.borrow();
		tabs.active_file().and_then(|id| tabs.file(id).map(|file| file.path.clone()))
	};
	let differs = imp.sidebar.borrow().state.selected != selected;
	if differs {
		imp.sidebar.borrow_mut().state.selected = selected;
		crate::sidebar::rebuild(window);
	}
}

/// Close one file by id; the model decides what stays active.
pub fn close_file(window: &crate::window::RcodeWindow, id: tabs::Id) {
	window.imp().tabs.borrow_mut().close_single(id);
	window.imp().editor.borrow_mut().buffers.remove(&id);
	defer_after_activation(window);
}

/// Save the active file. Untitled files ask for a location.
pub fn save_active(window: &crate::window::RcodeWindow) {
	let imp = window.imp();
	let Some(id) = imp.tabs.borrow().active_file() else {
		return;
	};
	let Some(path) = ({
		let tabs = imp.tabs.borrow();
		tabs.file(id).map(|file| file.path.clone())
	}) else {
		return;
	};
	let Some(buffer) = imp.editor.borrow().buffers.get(&id).cloned() else {
		return;
	};
	if is_untitled(&path) {
		save_buffer_as(window, &buffer);
		return;
	}
	write_buffer(window, id, &path, &buffer);
}

/// Save every file with a real path.
pub fn save_all(window: &crate::window::RcodeWindow) {
	let imp = window.imp();
	let jobs: Vec<(tabs::Id, PathBuf, sourceview5::Buffer)> = imp
		.tabs
		.borrow()
		.slots()
		.iter()
		.flat_map(|slot| slot.ids())
		.flatten()
		.filter_map(|id| {
			let tabs = imp.tabs.borrow();
			let file = tabs.file(id)?;
			if is_untitled(&file.path) {
				return None;
			}
			let buffer = imp.editor.borrow().buffers.get(&id).cloned()?;
			Some((id, file.path.clone(), buffer))
		})
		.collect();
	for (id, path, buffer) in jobs {
		write_buffer(window, id, &path, &buffer);
	}
}

fn write_buffer(window: &crate::window::RcodeWindow, id: tabs::Id, path: &Path, buffer: &sourceview5::Buffer) {
	let text = buffer
		.text(&buffer.start_iter(), &buffer.end_iter(), false)
		.to_string();
	let write_path = path.to_path_buf();
	let weak = window.downgrade();
	crate::rt::offload(
		async move { tokio::fs::write(&write_path, text.as_bytes()).await },
		move |result| {
			if result.is_err() {
				return;
			}
			if let Some(window) = weak.upgrade() {
				if let Some(buffer) = window.imp().editor.borrow().buffers.get(&id) {
					buffer.set_modified(false);
				}
			}
		},
	);
}

fn save_buffer_as(window: &crate::window::RcodeWindow, buffer: &sourceview5::Buffer) {
	let buffer = buffer.clone();
	let dialog = gtk4::FileDialog::new();
	dialog.set_title("Save As");
	dialog.save(Some(window), None::<&gio::Cancellable>, move |result| {
		let Ok(file) = result else {
			return;
		};
		let Some(path) = file.path() else {
			return;
		};
		let text = buffer
			.text(&buffer.start_iter(), &buffer.end_iter(), false)
			.to_string();
		let write_path = path.clone();
		crate::rt::offload(
			async move { tokio::fs::write(&write_path, text.as_bytes()).await },
			move |saved| {
				if saved.is_ok() {
					buffer.set_modified(false);
				}
			},
		);
	});
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn rss_parser_reads_the_proc_format() {
		let sample = "Name:\trcode\nVmPeak:\t 1000 kB\nVmRSS:\t  254312 kB\nRSSAnon:\t1\n";
		assert_eq!(parse_rss_kb(sample), Some(254312));
		assert_eq!(parse_rss_kb("nothing here"), None);
	}

	#[test]
	fn font_parser_takes_family_and_size() {
		let (family, pixels) = parse_font_description("JetBrains Mono 13").expect("parsed");
		assert_eq!(family, "JetBrains Mono");
		assert_eq!(pixels, 17, "13pt at 96dpi is ~17px");
		assert!(parse_font_description("Monospace").is_none(), "no size");
	}

	#[test]
	fn breadcrumb_segments_walk_the_relative_path() {
		let root = Path::new("/project");
		let path = Path::new("/project/src/harbor/editor.rs");
		assert_eq!(
			breadcrumb_segments(root, path),
			["src", "harbor", "editor.rs"]
		);
	}

	#[test]
	fn untitled_files_display_nicely_and_stay_unique() {
		let mut editor = Editor::default();
		let first = fresh_untitled(&mut editor);
		let second = fresh_untitled(&mut editor);
		assert_ne!(first, second);
		assert_eq!(display_name(&first), "Untitled 1");
		assert_eq!(display_name(&second), "Untitled 2");
		assert_eq!(display_name(Path::new("/x/main.py")), "main.py");
		assert!(is_untitled(&first));
		assert!(!is_untitled(Path::new("/x/main.py")));
	}

	#[test]
	fn eol_detection() {
		assert_eq!(detect_eol("a\r\nb"), "CRLF");
		assert_eq!(detect_eol("a\nb"), "LF");
	}
}
