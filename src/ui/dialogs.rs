use std::path::PathBuf;
use std::rc::Rc;

use gtk::prelude::*;
use gtk4 as gtk;

pub fn show_shortcuts_dialog(parent: &impl IsA<gtk::Window>) {
    let win = gtk::Window::builder()
        .title("Keyboard shortcuts")
        .transient_for(parent)
        .modal(true)
        .default_width(400)
        .build();
    win.add_css_class("rcode-prefs-window");

    let body = gtk::Box::new(gtk::Orientation::Vertical, 8);
    body.set_margin_top(16);
    body.set_margin_bottom(16);
    body.set_margin_start(18);
    body.set_margin_end(18);

    let rows = [
        ("Ctrl + N", "New file"),
        ("Ctrl + O", "Open file"),
        ("Ctrl + S", "Save active file"),
        ("Ctrl + P", "Find file in project"),
        ("Ctrl + W", "Close active tab"),
        ("Ctrl + `", "Toggle embedded terminal"),
        ("Ctrl + B", "Toggle project sidebar"),
        ("Alt (menu open)", "Swap all menu items"),
        ("Alt + tab close", "Close both split files"),
        ("Escape", "Dismiss popup or dialog"),
    ];

    for (key, desc) in rows {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        let k = gtk::Label::new(Some(key));
        k.set_halign(gtk::Align::Start);
        k.set_width_request(140);
        k.add_css_class("rcode-section-title");
        row.append(&k);

        let d = gtk::Label::new(Some(desc));
        d.set_halign(gtk::Align::Start);
        d.set_hexpand(true);
        row.append(&d);
        body.append(&row);
    }

    win.set_child(Some(&body));
    win.present();
}

pub fn show_about_dialog(parent: &impl IsA<gtk::Window>) {
    let dialog = gtk::AboutDialog::builder()
        .transient_for(parent)
        .modal(true)
        .program_name("rcodE")
        .version(env!("CARGO_PKG_VERSION"))
        .comments("A GTK4 + Rust code editor styled with the Meniscus design language.")
        .website("https://github.com/retblast/rcode")
        .build();
    dialog.present();
}

pub fn open_file_dialog(parent: &impl IsA<gtk::Window>, on_pick: Rc<dyn Fn(PathBuf)>) {
    let dialog = gtk::FileDialog::builder().title("Open file").build();
    dialog.open(Some(parent), gio::Cancellable::NONE, move |res| {
        if let Ok(file) = res {
            if let Some(path) = file.path() {
                on_pick(path);
            }
        }
    });
}

pub fn open_folder_dialog(parent: &impl IsA<gtk::Window>, on_pick: Rc<dyn Fn(PathBuf)>) {
    let dialog = gtk::FileDialog::builder().title("Open project").build();
    dialog.select_folder(Some(parent), gio::Cancellable::NONE, move |res| {
        if let Ok(file) = res {
            if let Some(path) = file.path() {
                on_pick(path);
            }
        }
    });
}

pub fn save_file_dialog(parent: &impl IsA<gtk::Window>, on_pick: Rc<dyn Fn(PathBuf)>) {
    let dialog = gtk::FileDialog::builder().title("Save file").build();
    dialog.save(Some(parent), gio::Cancellable::NONE, move |res| {
        if let Ok(file) = res {
            if let Some(path) = file.path() {
                on_pick(path);
            }
        }
    });
}
