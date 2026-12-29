use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabEntry {
    pub id: usize,
    pub path: Option<PathBuf>,
    pub title: String,
    pub dirty: bool,
    pub line_ending: LineEnding,
}

impl TabEntry {
    pub fn new(id: usize, path: Option<PathBuf>, line_ending: LineEnding) -> Self {
        let title = path
            .as_deref()
            .and_then(Path::file_name)
            .and_then(|s| s.to_str())
            .map_or_else(|| format!("Untitled {id}"), ToOwned::to_owned);
        Self {
            id,
            path,
            title,
            dirty: false,
            line_ending,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LineEnding {
    #[default]
    Lf,
    Crlf,
    Cr,
}

impl LineEnding {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Lf => "LF",
            Self::Crlf => "CRLF",
            Self::Cr => "CR",
        }
    }

    pub fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_uppercase().as_str() {
            "CRLF" => Self::Crlf,
            "CR" => Self::Cr,
            _ => Self::Lf,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PaneSide {
    #[default]
    Left,
    Right,
}

#[derive(Debug, Clone, Default)]
pub struct TabModel {
    next_id: usize,
    entries: Vec<TabEntry>,
    pub split: bool,
    pub left: Option<usize>,
    pub right: Option<usize>,
    pub active_side: PaneSide,
}

impl TabModel {
    pub fn entries(&self) -> &[TabEntry] {
        &self.entries
    }

    pub fn find(&self, id: usize) -> Option<&TabEntry> {
        self.entries.iter().find(|entry| entry.id == id)
    }

    pub fn find_mut(&mut self, id: usize) -> Option<&mut TabEntry> {
        self.entries.iter_mut().find(|entry| entry.id == id)
    }

    pub fn find_by_path(&self, path: &Path) -> Option<usize> {
        self.entries
            .iter()
            .find(|entry| entry.path.as_deref() == Some(path))
            .map(|entry| entry.id)
    }

    pub fn active_id(&self) -> Option<usize> {
        match self.active_side {
            PaneSide::Left => self.left,
            PaneSide::Right => self.right,
        }
    }

    pub fn open_file(&mut self, path: PathBuf, line_ending: LineEnding) -> usize {
        if let Some(existing) = self.find_by_path(&path) {
            self.focus_entry(existing);
            return existing;
        }
        self.next_id += 1;
        let id = self.next_id;
        self.entries
            .push(TabEntry::new(id, Some(path), line_ending));
        self.assign_to_active_side(id);
        id
    }

    pub fn new_untitled(&mut self, line_ending: LineEnding) -> usize {
        self.next_id += 1;
        let id = self.next_id;
        self.entries.push(TabEntry::new(id, None, line_ending));
        self.assign_to_active_side(id);
        id
    }

    pub fn focus_entry(&mut self, id: usize) {
        if self.find(id).is_none() {
            return;
        }
        if self.split {
            if self.left == Some(id) {
                self.active_side = PaneSide::Left;
            } else if self.right == Some(id) {
                self.active_side = PaneSide::Right;
            } else {
                self.assign_to_active_side(id);
            }
        } else {
            self.left = Some(id);
            self.active_side = PaneSide::Left;
        }
    }

    pub fn set_dirty(&mut self, id: usize, dirty: bool) {
        if let Some(entry) = self.find_mut(id) {
            entry.dirty = dirty;
        }
    }

    pub fn set_line_ending(&mut self, id: usize, ending: LineEnding) {
        if let Some(entry) = self.find_mut(id) {
            entry.line_ending = ending;
        }
    }

    pub fn toggle_split(&mut self) {
        if !self.split {
            self.split = true;
            if self.left.is_none() {
                self.active_side = PaneSide::Left;
            } else {
                // Pick empty right pane ("No file selected") per features.md #8.
                self.right = None;
                self.active_side = PaneSide::Right;
            }
        } else {
            // Turning split off lets the right file keep its own standalone tab if present.
            // If right is None ("No file selected"), no ghost tab is left behind.
            self.split = false;
            if self.left.is_none() {
                self.left = self.right;
            }
            self.right = None;
            self.active_side = PaneSide::Left;
        }
    }

    pub fn close_entry(&mut self, id: usize) {
        self.entries.retain(|entry| entry.id != id);
        if self.split {
            if self.left == Some(id) {
                self.left = None;
                self.active_side = PaneSide::Left;
            }
            if self.right == Some(id) {
                self.right = None;
                self.active_side = PaneSide::Right;
            }
        } else if self.left == Some(id) {
            self.left = self.entries.first().map(|entry| entry.id);
        }
    }

    pub fn close_both_split(&mut self) {
        if !self.split {
            if let Some(id) = self.left {
                self.close_entry(id);
            }
            return;
        }
        let left = self.left;
        let right = self.right;
        self.entries
            .retain(|entry| Some(entry.id) != left && Some(entry.id) != right);
        self.split = false;
        self.right = None;
        self.left = self.entries.first().map(|entry| entry.id);
        self.active_side = PaneSide::Left;
    }

    pub fn is_split_pair(&self, id: usize) -> bool {
        self.split && (self.left == Some(id) || self.right == Some(id))
    }

    /// Move `dragged` to just before `target` in display order.
    /// No-op when either id is unknown or both are the same.
    pub fn move_before(&mut self, dragged: usize, target: usize) {
        if dragged == target || self.find(dragged).is_none() || self.find(target).is_none() {
            return;
        }
        let Some(pos) = self.entries.iter().position(|entry| entry.id == dragged) else {
            return;
        };
        let entry = self.entries.remove(pos);
        let target_pos = self
            .entries
            .iter()
            .position(|entry| entry.id == target)
            .unwrap_or(self.entries.len());
        self.entries.insert(target_pos, entry);
    }

    /// Focus the next (`forward`) or previous tab, wrapping at the ends.
    /// No-op when there are fewer than two tabs.
    pub fn cycle(&mut self, forward: bool) {
        if self.entries.len() < 2 {
            return;
        }
        let Some(current) = self.active_id() else {
            return;
        };
        let Some(pos) = self.entries.iter().position(|entry| entry.id == current) else {
            return;
        };
        let next = if forward {
            (pos + 1) % self.entries.len()
        } else if pos == 0 {
            self.entries.len() - 1
        } else {
            pos - 1
        };
        self.focus_entry(self.entries[next].id);
    }

    fn assign_to_active_side(&mut self, id: usize) {
        if self.split {
            match self.active_side {
                PaneSide::Left => {
                    if self.right == Some(id) {
                        self.right = None;
                    }
                    self.left = Some(id);
                }
                PaneSide::Right => {
                    if self.left == Some(id) {
                        self.left = None;
                    }
                    self.right = Some(id);
                }
            }
        } else {
            self.left = Some(id);
            self.active_side = PaneSide::Left;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tabs_split_opens_empty_right_and_assigns_new_file() {
        let mut model = TabModel::default();
        let a = model.open_file(PathBuf::from("a.rs"), LineEnding::Lf);
        assert_eq!(model.left, Some(a));
        assert!(!model.split);

        model.toggle_split();
        assert!(model.split);
        assert_eq!(model.left, Some(a));
        assert_eq!(model.right, None);
        assert_eq!(model.active_side, PaneSide::Right);

        let b = model.open_file(PathBuf::from("b.rs"), LineEnding::Lf);
        assert_eq!(model.right, Some(b));
        assert_eq!(model.left, Some(a));
    }

    #[test]
    fn test_tabs_close_side_leaves_empty_pane_and_unsplit_has_no_ghost() {
        let mut model = TabModel::default();
        let a = model.open_file(PathBuf::from("a.rs"), LineEnding::Lf);
        model.toggle_split();
        let b = model.open_file(PathBuf::from("b.rs"), LineEnding::Lf);

        model.close_entry(b);
        assert!(model.split);
        assert_eq!(model.left, Some(a));
        assert_eq!(model.right, None);

        model.toggle_split();
        assert!(!model.split);
        assert_eq!(model.entries().len(), 1);
        assert_eq!(model.left, Some(a));
    }

    #[test]
    fn test_tabs_close_both_removes_both_split_files() {
        let mut model = TabModel::default();
        let a = model.open_file(PathBuf::from("a.rs"), LineEnding::Lf);
        let c = model.open_file(PathBuf::from("c.rs"), LineEnding::Lf);
        model.focus_entry(a);
        model.toggle_split();
        let b = model.open_file(PathBuf::from("b.rs"), LineEnding::Lf);
        assert!(model.is_split_pair(a));
        assert!(model.is_split_pair(b));

        model.close_both_split();
        assert!(!model.split);
        assert_eq!(model.entries().len(), 1);
        assert_eq!(model.left, Some(c));
    }

    #[test]
    fn test_tabs_move_before_reorders_and_ignores_unknown_ids() {
        let mut model = TabModel::default();
        let a = model.open_file(PathBuf::from("a.rs"), LineEnding::Lf);
        let b = model.open_file(PathBuf::from("b.rs"), LineEnding::Lf);
        let c = model.open_file(PathBuf::from("c.rs"), LineEnding::Lf);
        model.move_before(c, a);
        assert_eq!(
            model.entries().iter().map(|e| e.id).collect::<Vec<_>>(),
            vec![c, a, b]
        );
        model.move_before(a, a);
        model.move_before(999, a);
        assert_eq!(
            model.entries().iter().map(|e| e.id).collect::<Vec<_>>(),
            vec![c, a, b]
        );
    }

    #[test]
    fn test_tabs_cycle_wraps_forward_and_backward() {
        let mut model = TabModel::default();
        let a = model.open_file(PathBuf::from("a.rs"), LineEnding::Lf);
        let b = model.open_file(PathBuf::from("b.rs"), LineEnding::Lf);
        let c = model.open_file(PathBuf::from("c.rs"), LineEnding::Lf);
        assert_eq!(model.active_id(), Some(c));
        model.cycle(true);
        assert_eq!(model.active_id(), Some(a));
        model.cycle(false);
        assert_eq!(model.active_id(), Some(c));
        model.cycle(false);
        assert_eq!(model.active_id(), Some(b));
        let _ = (a, b);
    }

    #[test]
    fn test_tabs_unsplit_preserves_right_file_as_standalone_tab() {
        let mut model = TabModel::default();
        let a = model.open_file(PathBuf::from("a.rs"), LineEnding::Lf);
        model.toggle_split();
        let b = model.open_file(PathBuf::from("b.rs"), LineEnding::Lf);

        model.toggle_split();
        assert!(!model.split);
        assert_eq!(model.left, Some(a));
        assert_eq!(model.right, None);
        assert!(model.find(b).is_some());
    }
}
