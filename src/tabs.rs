//! Tab and split-view state, as pure logic.
//!
//! The strip is a list of slots. A slot is either a single file tab or
//! the one two-sided split tab (features.md item 8):
//!
//! - Turning split on grows the active tab into a two-sided tab. The
//!   file stays on the left half, the right half starts empty.
//! - Opening a file while the split tab has an empty half fills the
//!   right half first, then the left.
//! - Closing a half on either side leaves that half empty; the pane
//!   shows the empty state.
//! - The alt-hover action closes both files of the split at once and
//!   removes the slot.
//! - Turning split off "lets go" of the right file as its own tab. An
//!   empty half leaves no tab behind.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub type Id = u64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
	pub id: Id,
	pub path: PathBuf,
	pub dirty: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Side {
	#[default]
	Left,
	Right,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Slot {
	Single(Id),
	Split { left: Option<Id>, right: Option<Id> },
}

#[derive(Debug, Default)]
pub struct Tabs {
	files: HashMap<Id, File>,
	slots: Vec<Slot>,
	active_slot: Option<usize>,
	focus: Side,
	next_id: Id,
}

impl Tabs {
	pub fn new() -> Self {
		Self::default()
	}

	fn fresh_id(&mut self) -> Id {
		self.next_id += 1;
		self.next_id
	}

	fn insert_file(&mut self, path: PathBuf) -> Id {
		let id = self.fresh_id();
		self.files.insert(id, File { id, path, dirty: false });
		id
	}

	fn find_slot(&self, id: Id) -> Option<(usize, Side)> {
		for (index, slot) in self.slots.iter().enumerate() {
			match slot {
				Slot::Single(single) if *single == id => return Some((index, Side::Left)),
				Slot::Split { left, right } => {
					if *left == Some(id) {
						return Some((index, Side::Left));
					}
					if *right == Some(id) {
						return Some((index, Side::Right));
					}
				}
				_ => {}
			}
		}
		None
	}

	/// Open a file, or focus the tab of an already open one.
	pub fn open(&mut self, path: &Path) -> Id {
		for (id, file) in &self.files {
			if file.path == path {
				let (index, side) = self.find_slot(*id).expect("open file must have a slot");
				self.active_slot = Some(index);
				self.focus = side;
				return *id;
			}
		}
		let id = self.insert_file(path.to_path_buf());
		// A split tab with an empty half takes the next file.
		if let Some(index) = self.split_slot() {
			let Slot::Split { left, right } = &mut self.slots[index] else {
				unreachable!("split_slot guarantees a Split slot");
			};
			if right.is_none() {
				*right = Some(id);
				self.active_slot = Some(index);
				self.focus = Side::Right;
				return id;
			}
			if left.is_none() {
				*left = Some(id);
				self.active_slot = Some(index);
				self.focus = Side::Left;
				return id;
			}
		}
		self.slots.push(Slot::Single(id));
		self.active_slot = Some(self.slots.len() - 1);
		self.focus = Side::Left;
		id
	}

	fn split_slot(&self) -> Option<usize> {
		self.slots.iter().position(|slot| matches!(slot, Slot::Split { .. }))
	}

	/// Whether the split tab exists.
	pub fn is_split(&self) -> bool {
		self.split_slot().is_some()
	}

	/// The files of the split slot, left then right.
	pub fn split_pair(&self) -> Option<(Option<Id>, Option<Id>)> {
		match self.slots.iter().find(|s| matches!(s, Slot::Split { .. })) {
			Some(Slot::Split { left, right }) => Some((*left, *right)),
			_ => None,
		}
	}

	/// Turn the split on for the active tab, or off when it is already
	/// on. Returns the split state after the call.
	pub fn toggle_split(&mut self) -> bool {
		let Some(index) = self.active_slot else {
			return false;
		};
		match self.slots[index].clone() {
			Slot::Single(id) => {
				self.slots[index] = Slot::Split { left: Some(id), right: None };
				self.focus = Side::Left;
				true
			}
			Slot::Split { left, right } => {
				// Let the right file go as its own tab, right after
				// the left one. An empty half leaves nothing behind.
				match (left, right) {
					(Some(left_id), Some(right_id)) => {
						self.slots[index] = Slot::Single(left_id);
						self.slots.insert(index + 1, Slot::Single(right_id));
						self.active_slot = Some(index);
					}
					(Some(left_id), None) => {
						self.slots[index] = Slot::Single(left_id);
						self.active_slot = Some(index);
					}
					(None, Some(right_id)) => {
						self.slots[index] = Slot::Single(right_id);
						self.active_slot = Some(index);
					}
					(None, None) => {
						self.remove_slot(index);
					}
				}
				self.focus = Side::Left;
				false
			}
		}
	}

	/// Close the file on one side of the split tab. The side becomes
	/// empty; with both sides empty the slot disappears.
	pub fn close_side(&mut self, side: Side) {
		let Some(index) = self.split_slot() else {
			return;
		};
		let Slot::Split { left, right } = &mut self.slots[index] else {
			unreachable!();
		};
		let closed = match side {
			Side::Left => left.take(),
			Side::Right => right.take(),
		};
		if let Some(id) = closed {
			self.files.remove(&id);
		}
		if left.is_none() && right.is_none() {
			self.remove_slot(index);
		} else {
			self.active_slot = Some(index);
			self.focus = match side {
				Side::Left => Side::Right,
				Side::Right => Side::Left,
			};
		}
	}

	/// The alt-hover action: close both files of the split at once.
	pub fn close_both(&mut self) {
		let Some(index) = self.split_slot() else {
			return;
		};
		let Slot::Split { left, right } = &mut self.slots[index] else {
			unreachable!();
		};
		for id in [left.take(), right.take()].into_iter().flatten() {
			self.files.remove(&id);
		}
		self.remove_slot(index);
	}

	/// Close a single (non-split) tab.
	pub fn close_single(&mut self, id: Id) {
		let Some((index, _)) = self.find_slot(id) else {
			return;
		};
		if !matches!(self.slots[index], Slot::Single(_)) {
			return;
		}
		self.files.remove(&id);
		self.remove_slot(index);
	}

	fn remove_slot(&mut self, index: usize) {
		self.slots.remove(index);
		self.active_slot = if self.slots.is_empty() {
			None
		} else if index < self.slots.len() {
			Some(index)
		} else {
			Some(self.slots.len() - 1)
		};
	}

	/// The slot list, in strip order.
	pub fn slots(&self) -> &[Slot] {
		&self.slots
	}

	/// The active slot index.
	pub fn active_slot(&self) -> Option<usize> {
		self.active_slot
	}

	/// The file on one side of the split slot.
	pub fn split_file(&self, side: Side) -> Option<Id> {
		let (left, right) = self.split_pair()?;
		match side {
			Side::Left => left,
			Side::Right => right,
		}
	}

	/// The file the editor shows in a pane. Without a split the left
	/// pane shows the active single tab and there is no right pane.
	pub fn pane_file(&self, side: Side) -> Option<Id> {
		if let Some((left, right)) = self.split_pair() {
			return match side {
				Side::Left => left,
				Side::Right => right,
			};
		}
		match (side, self.active_slot) {
		(Side::Left, Some(index)) => match self.slots.get(index) {
			Some(Slot::Single(id)) => Some(*id),
			_ => None,
		},
		_ => None,
		}
	}

	/// The focused pane side.
	pub fn focus(&self) -> Side {
		self.focus
	}

	/// Focus one side of the split; only meaningful while split.
	pub fn set_focus(&mut self, side: Side) {
		self.focus = side;
	}

	/// The file owning the status bar: the focused side of the split,
	/// falling back to the other side, else the active tab.
	pub fn active_file(&self) -> Option<Id> {
		if self.is_split() {
			return self
				.split_file(self.focus)
				.or_else(|| self.split_file(match self.focus {
					Side::Left => Side::Right,
					Side::Right => Side::Left,
				}));
		}
		match self.active_slot {
			Some(index) => match self.slots.get(index) {
				Some(Slot::Single(id)) => Some(*id),
				_ => None,
			},
			None => None,
		}
	}

	/// Look up a file by id.
	pub fn file(&self, id: Id) -> Option<&File> {
		self.files.get(&id)
	}

	/// Mark a file dirty or clean.
	pub fn set_dirty(&mut self, id: Id, dirty: bool) {
		if let Some(file) = self.files.get_mut(&id) {
			file.dirty = dirty;
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use std::path::Path;

	fn path(name: &str) -> PathBuf {
		Path::new("/project").join(name)
	}

	fn split_of(tabs: &Tabs) -> (Option<Id>, Option<Id>) {
		tabs.split_pair().expect("expected a split slot")
	}

	#[test]
	fn split_on_grows_the_active_tab() {
		let mut tabs = Tabs::new();
		let a = tabs.open(&path("a.py"));
		assert!(tabs.toggle_split());
		assert_eq!(split_of(&tabs), (Some(a), None));
		assert_eq!(tabs.focus(), Side::Left);
	}

	#[test]
	fn opening_file_fills_the_empty_right_half() {
		let mut tabs = Tabs::new();
		tabs.open(&path("a.py"));
		tabs.toggle_split();
		let b = tabs.open(&path("b.py"));
		assert_eq!(split_of(&tabs).1, Some(b));
		assert_eq!(tabs.focus(), Side::Right);
		assert_eq!(tabs.slots().len(), 1, "no extra tab appears");
	}

	#[test]
	fn opening_the_same_file_again_focuses_it() {
		let mut tabs = Tabs::new();
		tabs.open(&path("a.py"));
		tabs.open(&path("b.py"));
		let a_again = tabs.open(&path("a.py"));
		assert_eq!(tabs.slots().len(), 2, "no duplicate tab");
		assert_eq!(tabs.active_slot(), Some(0));
		let _ = a_again;
	}

	#[test]
	fn split_dedupe_focuses_the_matching_side() {
		let mut tabs = Tabs::new();
		let a = tabs.open(&path("a.py"));
		tabs.toggle_split();
		let b = tabs.open(&path("b.py"));
		let _ = tabs.open(&path("a.py"));
		assert_eq!(tabs.focus(), Side::Left);
		let _ = tabs.open(&path("b.py"));
		assert_eq!(tabs.focus(), Side::Right);
		assert_eq!(tabs.slots().len(), 1);
		let _ = (a, b);
	}

	#[test]
	fn split_full_opens_a_new_tab() {
		let mut tabs = Tabs::new();
		tabs.open(&path("a.py"));
		tabs.toggle_split();
		tabs.open(&path("b.py"));
		tabs.open(&path("c.py"));
		assert_eq!(tabs.slots().len(), 2, "c goes to its own tab");
		assert!(!matches!(tabs.slots()[1], Slot::Split { .. }));
	}

	#[test]
	fn closing_either_side_leaves_it_empty() {
		let mut tabs = Tabs::new();
		let a = tabs.open(&path("a.py"));
		tabs.toggle_split();
		let b = tabs.open(&path("b.py"));
		tabs.close_side(Side::Left);
		assert_eq!(split_of(&tabs), (None, Some(b)), "left half is empty");
		let mut other = Tabs::new();
		let c = other.open(&path("x.py"));
		other.toggle_split();
		let d = other.open(&path("y.py"));
		other.close_side(Side::Right);
		assert_eq!(split_of(&other), (Some(c), None), "right half is empty");
		let _ = (a, d);
	}

	#[test]
	fn closing_both_sides_removes_the_slot() {
		let mut tabs = Tabs::new();
		tabs.open(&path("a.py"));
		tabs.toggle_split();
		tabs.open(&path("b.py"));
		tabs.close_side(Side::Left);
		tabs.close_side(Side::Right);
		assert!(!tabs.is_split());
		assert!(tabs.slots().is_empty());
	}

	#[test]
	fn alt_close_both_closes_both_files_and_the_slot() {
		let mut tabs = Tabs::new();
		let a = tabs.open(&path("a.py"));
		let z = tabs.open(&path("z.py"));
		tabs.toggle_split();
		let b = tabs.open(&path("b.py"));
		tabs.close_both();
		// The other tab survives; the split pair is gone entirely.
		assert_eq!(tabs.slots(), &[Slot::Single(a)]);
		assert!(tabs.file(z).is_none());
		assert!(tabs.file(b).is_none());
	}

	#[test]
	fn unsplit_with_two_files_makes_two_ordered_tabs() {
		let mut tabs = Tabs::new();
		let a = tabs.open(&path("a.py"));
		let b = tabs.open(&path("b.py"));
		let c = tabs.open(&path("c.py"));
		// Split the middle tab, fill the right half.
		tabs.active_slot = Some(1);
		tabs.toggle_split();
		let d = tabs.open(&path("d.py"));
		// Unsplit: b keeps its place, d goes right after it.
		assert!(!tabs.toggle_split());
		assert_eq!(
			tabs.slots(),
			&[Slot::Single(a), Slot::Single(b), Slot::Single(d), Slot::Single(c)]
		);
		assert_eq!(tabs.active_slot(), Some(1));
	}

	#[test]
	fn unsplit_with_empty_right_leaves_no_ghost() {
		let mut tabs = Tabs::new();
		let a = tabs.open(&path("a.py"));
		tabs.toggle_split();
		assert!(!tabs.toggle_split());
		assert_eq!(tabs.slots(), &[Slot::Single(a)]);
	}

	#[test]
	fn unsplit_with_empty_left_lets_the_right_file_go() {
		let mut tabs = Tabs::new();
		tabs.open(&path("a.py"));
		tabs.toggle_split();
		let b = tabs.open(&path("b.py"));
		tabs.close_side(Side::Left);
		assert!(!tabs.toggle_split());
		assert_eq!(tabs.slots(), &[Slot::Single(b)]);
	}

	#[test]
	fn closing_a_single_tab_activates_the_neighbor() {
		let mut tabs = Tabs::new();
		tabs.open(&path("a.py"));
		let b = tabs.open(&path("b.py"));
		tabs.open(&path("c.py"));
		tabs.close_single(b);
		assert_eq!(tabs.slots().len(), 2);
		assert_eq!(tabs.active_slot(), Some(1), "c moves into b's place");
		let first = single_id(&tabs.slots()[0]).expect("single tab");
		tabs.close_single(first);
		assert_eq!(tabs.active_slot(), Some(0));
	}

	#[test]
	fn dirty_survives_merge_and_unmerge() {
		let mut tabs = Tabs::new();
		let a = tabs.open(&path("a.py"));
		tabs.toggle_split();
		tabs.set_dirty(a, true);
		assert!(!tabs.toggle_split());
		assert!(tabs.file(a).expect("file kept").dirty);
	}

	#[test]
	fn active_file_follows_focus_in_split() {
		let mut tabs = Tabs::new();
		let a = tabs.open(&path("a.py"));
		tabs.toggle_split();
		let b = tabs.open(&path("b.py"));
		assert_eq!(tabs.active_file(), Some(b));
		tabs.set_focus(Side::Left);
		assert_eq!(tabs.active_file(), Some(a));
	}

	#[test]
	fn active_file_falls_back_when_focused_side_is_empty() {
		let mut tabs = Tabs::new();
		let a = tabs.open(&path("a.py"));
		tabs.toggle_split();
		tabs.open(&path("b.py"));
		tabs.close_side(Side::Right);
		// Right is closed and empty, focus flipped to the left, so the
		// active file is the surviving left one.
		assert_eq!(tabs.focus(), Side::Left);
		assert_eq!(tabs.active_file(), Some(a));
	}

	fn single_id(slot: &Slot) -> Option<Id> {
		match slot {
			Slot::Single(id) => Some(*id),
			_ => None,
		}
	}
}

impl Slot {
	/// The file ids a slot displays, left to right.
	pub fn ids(&self) -> Vec<Option<Id>> {
		match self {
			Slot::Single(id) => vec![Some(*id)],
			Slot::Split { left, right } => vec![*left, *right],
		}
	}
}
