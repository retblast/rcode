//! The file palette: fuzzy search over the project's files.
//!
//! Opens from the sidebar search button, the alternate menu row and
//! Ctrl+P. Matching runs on the file paths relative to the project
//! root; nucleo ranks them and the top hits open with Enter or a
//! click.

use std::path::PathBuf;

use glib::subclass::types::ObjectSubclassIsExt;
use gtk4::prelude::*;
use gtk4::{Entry, ListBox, Popover};
use nucleo_matcher::{Config, Matcher, Utf32Str};

/// Palette state, owned by the window and touched on the main thread.
#[derive(Default)]
pub struct PaletteState {
	pub popover: Option<Popover>,
	pub entry: Option<Entry>,
	pub list: Option<ListBox>,
	/// All project files, loaded lazily on first open.
	pub files: Vec<Candidate>,
	/// The rows currently shown, by row position.
	pub shown: Vec<Candidate>,
}

/// A palette candidate: the absolute path plus its project-relative
/// display form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
	pub absolute: PathBuf,
	pub relative: String,
}

/// Rank candidates against a query. Non-matches drop out; matches
/// order by score, then by path for determinism.
pub fn rank(query: &str, candidates: &[Candidate]) -> Vec<Candidate> {
	let mut matcher = Matcher::new(Config::DEFAULT);
	let mut needle_buf = Vec::new();
	let needle = Utf32Str::new(query, &mut needle_buf);
	let mut scored = Vec::new();
	for (index, candidate) in candidates.iter().enumerate() {
		let mut haystack_buf = Vec::new();
		let haystack = Utf32Str::new(&candidate.relative, &mut haystack_buf);
		if let Some(score) = matcher.fuzzy_match(haystack, needle) {
			scored.push((score, index));
		}
	}
	scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| candidates[a.1].relative.cmp(&candidates[b.1].relative)));
	scored.into_iter().map(|(_, index)| candidates[index].clone()).collect()
}

/// How many hits the palette shows at once.
const MAX_ROWS: usize = 50;

/// Build the palette popover and attach it to the sidebar search
/// button.
pub fn init(window: &crate::window::RcodeWindow) {
	let imp = window.imp();
	let popover = gtk4::Popover::new();
	popover.add_css_class("palette");
	popover.set_autohide(true);

	let column = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
	column.set_size_request(460, -1);

	let entry = gtk4::Entry::new();
	entry.set_placeholder_text(Some("Search files…"));
	entry.add_css_class("palette-entry");
	column.append(&entry);

	let list = gtk4::ListBox::new();
	list.add_css_class("palette-list");
	list.set_selection_mode(gtk4::SelectionMode::Single);
	list.set_activate_on_single_click(true);
	let scrolled = gtk4::ScrolledWindow::new();
	scrolled.set_vexpand(false);
	scrolled.set_size_request(-1, 320);
	scrolled.set_policy(gtk4::PolicyType::Never, gtk4::PolicyType::Automatic);
	scrolled.set_child(Some(&list));
	column.append(&scrolled);
	popover.set_child(Some(&column));
	popover.set_parent(imp.search_button.get().upcast_ref::<gtk4::Widget>());

	{
		let mut state = imp.palette_state.borrow_mut();
		state.entry = Some(entry.clone());
		state.list = Some(list.clone());
		state.popover = Some(popover.clone());
	}

	// The entry drives the results live.
	{
		let weak = window.downgrade();
		entry.connect_changed(move |entry| {
			if let Some(window) = weak.upgrade() {
				refresh(&window, entry.text().as_ref());
			}
		});
	}
	// Enter opens the selected hit (the first one by default).
	{
		let weak = window.downgrade();
		entry.connect_activate(move |entry| {
			if let Some(window) = weak.upgrade() {
				open_selected(&window);
				entry.set_text("");
			}
		});
	}
	// Clicking a row opens its file.
	{
		let weak = window.downgrade();
		list.connect_row_activated(move |_, row| {
			let Some(window) = weak.upgrade() else {
				return;
			};
			let position = row.index();
			if position < 0 {
				return;
			}
			let Some(path) = ({
				let state = window.imp().palette_state.borrow();
				state.shown.get(position as usize).map(|candidate| candidate.absolute.clone())
			}) else {
				return;
			};
			crate::editor::open_file(&window, path);
			let popover = window
				.imp()
				.palette_state
				.borrow()
				.popover
				.clone();
			if let Some(popover) = popover {
				popover.popdown();
			}
		});
	}
	// Focus the entry whenever the palette opens, and reset the query.
	// The grab needs an idle: the popover is not yet focusable during
	// the map signal itself.
	{
		let entry = entry.clone();
		popover.connect_map(move |_| {
			entry.set_text("");
			let entry = entry.clone();
			glib::idle_add_local_once(move || {
				entry.grab_focus();
			});
		});
	}
}

/// Show or hide the palette.
pub fn toggle(window: &crate::window::RcodeWindow) {
	let imp = window.imp();
	let popover = imp.palette_state.borrow().popover.clone();
	let Some(popover) = popover else {
		return;
	};
	if popover.is_visible() {
		popover.popdown();
		return;
	}
	// Refresh the file cache if the palette has never loaded.
	let needs_files = imp.palette_state.borrow().files.is_empty();
	if needs_files {
		let root = imp.sidebar.borrow().state.root.clone();
		let weak = window.downgrade();
		crate::rt::offload(
			async move { crate::scan::all_files(&root).await },
			move |files| {
				let Some(window) = weak.upgrade() else {
					return;
				};
				if let Ok(files) = files {
					let root = window.imp().sidebar.borrow().state.root.clone();
					let candidates = files
						.into_iter()
						.map(|absolute| Candidate {
							relative: absolute
								.strip_prefix(&root)
								.map(|p| p.display().to_string())
								.unwrap_or_else(|_| absolute.display().to_string()),
							absolute,
						})
						.collect();
					window.imp().palette_state.borrow_mut().files = candidates;
					let query = window
						.imp()
						.palette_state
						.borrow()
						.entry
						.as_ref()
						.map(|entry| entry.text().to_string())
						.unwrap_or_default();
					refresh(&window, &query);
				}
			},
		);
	}
	popover.popup();
}

/// Rebuild the result rows for a query.
fn refresh(window: &crate::window::RcodeWindow, query: &str) {
	let imp = window.imp();
	let (list, candidates) = {
		let state = imp.palette_state.borrow();
		(state.list.clone(), state.files.clone())
	};
	let Some(list) = list else {
		return;
	};
	let hits = if query.is_empty() {
		candidates.iter().take(MAX_ROWS).cloned().collect::<Vec<_>>()
	} else {
		rank(query, &candidates).into_iter().take(MAX_ROWS).collect::<Vec<_>>()
	};
	imp.palette_state.borrow_mut().shown = hits.clone();

	while let Some(child) = list.first_child() {
		list.remove(&child);
	}
	for candidate in &hits {
		let row = build_row(candidate);
		list.append(&row);
	}
	if let Some(first) = list.row_at_index(0) {
		list.select_row(Some(&first));
	}
}

fn build_row(candidate: &Candidate) -> gtk4::Widget {
	let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
	row.add_css_class("palette-row");
	row.set_margin_top(2);
	row.set_margin_bottom(2);

	let icon = crate::window::design_icon(crate::sidebar::icon_for(&candidate.relative, false), 14);
	row.append(&icon);

	let label = gtk4::Label::new(Some(&candidate.relative));
	label.add_css_class("palette-label");
	label.set_halign(gtk4::Align::Start);
	label.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);
	row.append(&label);
	row.upcast()
}

/// Open the currently selected row.
fn open_selected(window: &crate::window::RcodeWindow) {
	let imp = window.imp();
	let selected = imp
		.palette_state
		.borrow()
		.list
		.as_ref()
		.and_then(|list| list.selected_row())
		.and_then(|row| {
			let index = row.index();
			imp.palette_state
				.borrow()
				.shown
				.get(usize::try_from(index).ok()?)
				.cloned()
		});
	if let Some(candidate) = selected {
		crate::editor::open_file(window, candidate.absolute);
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn candidate(relative: &str) -> Candidate {
		Candidate {
			absolute: PathBuf::from("/project").join(relative),
			relative: relative.to_string(),
		}
	}

	#[test]
	fn non_matching_candidates_drop_out() {
		let files = [candidate("src/editor.rs"), candidate("README.md")];
		let hits = rank("zzz", &files);
		assert!(hits.is_empty());
	}

	#[test]
	fn matches_keep_their_files() {
		let files = [candidate("src/editor.rs"), candidate("README.md")];
		let hits = rank("edit", &files);
		assert_eq!(hits.len(), 1);
		assert_eq!(hits[0].relative, "src/editor.rs");
	}

	#[test]
	fn better_matches_rank_first() {
		let files = [
			candidate("docs/some-editor-notes.txt"),
			candidate("src/editor.rs"),
		];
		let hits = rank("editor", &files);
		assert!(!hits.is_empty());
		// Both match; the exact filename hit must come first.
		assert_eq!(hits[0].relative, "src/editor.rs");
	}

	#[test]
	fn ranking_is_deterministic() {
		let files = [candidate("a/x.py"), candidate("b/x.py"), candidate("c/x.py")];
		let first = rank("x", &files);
		let second = rank("x", &files);
		assert_eq!(first, second);
	}

	#[test]
	fn matching_is_case_insensitive() {
		let files = [candidate("src/Editor.rs")];
		let hits = rank("editor", &files);
		assert_eq!(hits.len(), 1);
	}

	#[test]
	fn empty_query_matches_everything_ordered_by_path() {
		// Nucleo treats an empty needle as a trivial match; the palette
		// shows an unranked listing for it (handled in refresh()).
		let files = [candidate("b/x.py"), candidate("a/x.py")];
		let hits = rank("", &files);
		assert_eq!(hits.len(), 2);
		assert_eq!(hits[0].relative, "a/x.py");
		assert_eq!(hits[1].relative, "b/x.py");
	}
}
