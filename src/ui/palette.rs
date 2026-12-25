use std::path::{Path, PathBuf};
use std::rc::Rc;

use gtk::prelude::*;
use gtk4 as gtk;
use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};

pub fn rank_files(root: &Path, files: &[PathBuf], query: &str, limit: usize) -> Vec<PathBuf> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return files.iter().take(limit).cloned().collect();
    }

    let mut matcher = Matcher::new(Config::DEFAULT.match_paths());
    let pattern = Pattern::parse(trimmed, CaseMatching::Ignore, Normalization::Smart);
    let mut buf = Vec::new();
    let mut scored: Vec<(u32, PathBuf)> = files
        .iter()
        .filter_map(|path| {
            let display = path.strip_prefix(root).unwrap_or(path).to_string_lossy();
            buf.clear();
            let hay = Utf32Str::new(&display, &mut buf);
            let score = pattern.score(hay, &mut matcher)?;
            Some((score, path.clone()))
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    scored.into_iter().take(limit).map(|(_, p)| p).collect()
}

pub fn show_file_palette(
    parent: &impl IsA<gtk::Window>,
    root: PathBuf,
    files: Vec<PathBuf>,
    on_pick: Rc<dyn Fn(PathBuf)>,
) {
    let win = gtk::Window::builder()
        .title("Find a file")
        .transient_for(parent)
        .modal(true)
        .default_width(500)
        .default_height(380)
        .build();
    win.add_css_class("rcode-prefs-window");

    let body = gtk::Box::new(gtk::Orientation::Vertical, 8);
    body.set_margin_top(12);
    body.set_margin_bottom(12);
    body.set_margin_start(12);
    body.set_margin_end(12);

    let entry = gtk::SearchEntry::new();
    entry.set_placeholder_text(Some("Find a file in project…"));
    entry.add_css_class("rcode-search-entry");
    body.append(&entry);

    let list_box = gtk::Box::new(gtk::Orientation::Vertical, 2);
    let scroll = gtk::ScrolledWindow::builder()
        .child(&list_box)
        .vexpand(true)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .build();
    body.append(&scroll);

    win.set_child(Some(&body));

    let populate = {
        let list_box = list_box.clone();
        let root = root.clone();
        let files = files.clone();
        let win = win.clone();
        let on_pick = on_pick.clone();
        Rc::new(move |query: &str| {
            while let Some(child) = list_box.first_child() {
                list_box.remove(&child);
            }
            let matches = rank_files(&root, &files, query, 40);
            if matches.is_empty() {
                let empty = gtk::Label::new(Some("No matching files"));
                empty.add_css_class("rcode-muted");
                empty.set_margin_top(16);
                list_box.append(&empty);
                return;
            }
            for path in matches {
                let rel = path
                    .strip_prefix(&root)
                    .unwrap_or(&path)
                    .display()
                    .to_string();
                let btn = gtk::Button::with_label(&rel);
                btn.add_css_class("rcode-menu-item");
                btn.set_halign(gtk::Align::Fill);
                if let Some(child) = btn.child().and_then(|c| c.downcast::<gtk::Label>().ok()) {
                    child.set_halign(gtk::Align::Start);
                    child.set_ellipsize(gtk::pango::EllipsizeMode::Start);
                }
                let picked = path.clone();
                let cb = on_pick.clone();
                let win_close = win.clone();
                btn.connect_clicked(move |_| {
                    win_close.close();
                    cb(picked.clone());
                });
                list_box.append(&btn);
            }
        })
    };

    populate("");

    let pop_clone = populate.clone();
    entry.connect_search_changed(move |e| pop_clone(&e.text()));

    let win_esc = win.clone();
    let keys = gtk::EventControllerKey::new();
    keys.connect_key_pressed(move |_, key, _, _| {
        if key == gtk::gdk::Key::Escape {
            win_esc.close();
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    win.add_controller(keys);

    win.present();
    entry.grab_focus();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_palette_rank_files_prioritizes_fuzzy_match() {
        let root = Path::new("/proj");
        let files = vec![
            PathBuf::from("/proj/src/window.rs"),
            PathBuf::from("/proj/src/plugin_manager.py"),
            PathBuf::from("/proj/README.md"),
        ];
        let ranked = rank_files(root, &files, "pm", 10);
        assert_eq!(
            ranked.first(),
            Some(&PathBuf::from("/proj/src/plugin_manager.py"))
        );
    }
}
