use gtk::prelude::*;
use gtk4 as gtk;

use crate::tabs::model::{PaneSide, TabEntry, TabModel};

pub struct TabBarCallbacks {
    pub on_select: Box<dyn Fn(usize)>,
    pub on_close: Box<dyn Fn(usize)>,
    pub on_close_both: Box<dyn Fn()>,
    pub on_new_tab: Box<dyn Fn()>,
}

pub fn rebuild_tab_bar(
    tabs_row: &gtk::Box,
    model: &TabModel,
    alt_held: bool,
    callbacks: &std::rc::Rc<TabBarCallbacks>,
) {
    while let Some(child) = tabs_row.first_child() {
        tabs_row.remove(&child);
    }

    let entries = model.entries();
    let mut split_drawn = false;

    for entry in entries {
        if model.split && model.is_split_pair(entry.id) {
            if split_drawn {
                continue;
            }
            split_drawn = true;
            let left_entry = model.left.and_then(|id| model.find(id));
            let right_entry = model.right.and_then(|id| model.find(id));
            let pill = build_split_tab_widget(
                left_entry,
                right_entry,
                model.active_side,
                alt_held,
                callbacks,
            );
            tabs_row.append(&pill);
        } else {
            let is_current = !model.split && model.left == Some(entry.id);
            let pill = build_single_tab_widget(entry, is_current, false, callbacks);
            tabs_row.append(&pill);
        }
    }

    // If split mode is on but both sides are empty, still show the split tab pill.
    if model.split && !split_drawn {
        let pill = build_split_tab_widget(None, None, model.active_side, alt_held, callbacks);
        tabs_row.append(&pill);
    }

    let new_btn = gtk::Button::builder()
        .icon_name("rcode-plus")
        .tooltip_text("New file (Ctrl+N)")
        .valign(gtk::Align::End)
        .build();
    new_btn.add_css_class("rcode-icon-btn");
    new_btn.add_css_class("rcode-new-tab-btn");
    let cb = callbacks.clone();
    new_btn.connect_clicked(move |_| (cb.on_new_tab)());
    tabs_row.append(&new_btn);
}

fn build_single_tab_widget(
    entry: &TabEntry,
    is_current: bool,
    is_peer: bool,
    callbacks: &std::rc::Rc<TabBarCallbacks>,
) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    row.add_css_class("rcode-tab");
    if is_current {
        row.add_css_class("current");
    }
    if is_peer {
        row.add_css_class("peer");
    }

    let icon = gtk::Image::from_icon_name("rcode-file");
    icon.set_pixel_size(14);
    row.append(&icon);

    let select_btn = gtk::Button::with_label(&entry.title);
    select_btn.add_css_class("rcode-tab-label-btn");
    let id = entry.id;
    let cb = callbacks.clone();
    select_btn.connect_clicked(move |_| (cb.on_select)(id));
    row.append(&select_btn);

    if entry.dirty {
        let dot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        dot.set_valign(gtk::Align::Center);
        dot.add_css_class("rcode-dirty-dot");
        dot.set_tooltip_text(Some("Unsaved changes"));
        row.append(&dot);
    }

    let close_btn = gtk::Button::builder()
        .icon_name("rcode-close")
        .tooltip_text(format!("Close {}", entry.title))
        .valign(gtk::Align::Center)
        .build();
    close_btn.add_css_class("rcode-tab-close");
    let cb = callbacks.clone();
    close_btn.connect_clicked(move |_| (cb.on_close)(id));
    row.append(&close_btn);

    row
}

fn build_split_tab_widget(
    left: Option<&TabEntry>,
    right: Option<&TabEntry>,
    active_side: PaneSide,
    alt_held: bool,
    callbacks: &std::rc::Rc<TabBarCallbacks>,
) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    row.add_css_class("rcode-tab");
    row.add_css_class("current");

    append_split_half(
        &row,
        left,
        active_side == PaneSide::Left,
        alt_held,
        callbacks,
    );

    let sep = gtk::Label::new(Some("│"));
    sep.add_css_class("rcode-tab-sep");
    row.append(&sep);

    append_split_half(
        &row,
        right,
        active_side == PaneSide::Right,
        alt_held,
        callbacks,
    );

    if alt_held {
        let close_both = gtk::Button::builder()
            .icon_name("rcode-close")
            .tooltip_text("Close both split files (Alt)")
            .valign(gtk::Align::Center)
            .build();
        close_both.add_css_class("rcode-tab-close");
        close_both.add_css_class("close-both");
        let cb = callbacks.clone();
        close_both.connect_clicked(move |_| (cb.on_close_both)());
        row.append(&close_both);
    }

    row
}

fn append_split_half(
    row: &gtk::Box,
    entry: Option<&TabEntry>,
    _focused: bool,
    alt_held: bool,
    callbacks: &std::rc::Rc<TabBarCallbacks>,
) {
    let icon = gtk::Image::from_icon_name("rcode-file");
    icon.set_pixel_size(14);
    row.append(&icon);

    match entry {
        Some(doc) => {
            let btn = gtk::Button::with_label(&doc.title);
            btn.add_css_class("rcode-tab-label-btn");
            let id = doc.id;
            let cb = callbacks.clone();
            btn.connect_clicked(move |_| (cb.on_select)(id));
            row.append(&btn);

            if doc.dirty {
                let dot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
                dot.set_valign(gtk::Align::Center);
                dot.add_css_class("rcode-dirty-dot");
                dot.set_tooltip_text(Some("Unsaved changes"));
                row.append(&dot);
            }

            if !alt_held {
                let close = gtk::Button::builder()
                    .icon_name("rcode-close")
                    .tooltip_text(format!("Close {}", doc.title))
                    .valign(gtk::Align::Center)
                    .build();
                close.add_css_class("rcode-tab-close");
                let cb = callbacks.clone();
                close.connect_clicked(move |_| (cb.on_close)(id));
                row.append(&close);
            }
        }
        None => {
            let label = gtk::Label::new(Some("No file"));
            label.add_css_class("rcode-muted");
            row.append(&label);
        }
    }
}
