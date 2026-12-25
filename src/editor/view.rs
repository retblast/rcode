use std::path::Path;

use gtk::prelude::*;
use gtk4 as gtk;
use sourceview5 as sv;
use sv::prelude::*;

pub struct EditorPane {
    pub container: gtk::ScrolledWindow,
    pub view: sv::View,
    pub buffer: sv::Buffer,
}

impl EditorPane {
    pub fn new(tab_width: u32, insert_spaces: bool, show_line_numbers: bool) -> Self {
        let buffer = sv::Buffer::new(None);
        buffer.set_highlight_matching_brackets(true);
        buffer.set_highlight_syntax(true);

        let scheme_manager = sv::StyleSchemeManager::default();
        if let Some(scheme) = scheme_manager
            .scheme("Adwaita")
            .or_else(|| scheme_manager.scheme("classic"))
        {
            buffer.set_style_scheme(Some(&scheme));
        }

        let view = sv::View::with_buffer(&buffer);
        view.set_monospace(true);
        view.set_show_line_numbers(show_line_numbers);
        view.set_highlight_current_line(true);
        view.set_auto_indent(true);
        view.set_insert_spaces_instead_of_tabs(insert_spaces);
        view.set_tab_width(tab_width);
        view.set_indent_width(tab_width as i32);
        view.set_left_margin(10);
        view.set_right_margin(14);
        view.set_top_margin(10);
        view.set_bottom_margin(14);
        view.add_css_class("rcode-editor-view");

        let container = gtk::ScrolledWindow::builder()
            .child(&view)
            .hexpand(true)
            .vexpand(true)
            .build();
        container.add_css_class("rcode-editor-pane");
        container.set_kinetic_scrolling(true);

        Self {
            container,
            view,
            buffer,
        }
    }

    pub fn set_language_for_path(&self, path: Option<&Path>) -> String {
        let manager = sv::LanguageManager::default();
        let lang = path.and_then(|p| manager.guess_language(Some(p), None));
        self.buffer.set_language(lang.as_ref());
        lang.map_or_else(|| "Plain Text".to_string(), |l| l.name().to_string())
    }

    pub fn apply_settings(&self, tab_width: u32, insert_spaces: bool, show_line_numbers: bool) {
        self.view.set_tab_width(tab_width);
        self.view.set_indent_width(tab_width as i32);
        self.view.set_insert_spaces_instead_of_tabs(insert_spaces);
        self.view.set_show_line_numbers(show_line_numbers);
    }

    pub fn cursor_position(&self) -> (u32, u32) {
        let mark = self.buffer.get_insert();
        let iter = self.buffer.iter_at_mark(&mark);
        let line = iter.line().max(0) as u32 + 1;
        let col = iter.line_offset().max(0) as u32 + 1;
        (line, col)
    }

    pub fn text(&self) -> String {
        let start = self.buffer.start_iter();
        let end = self.buffer.end_iter();
        self.buffer.text(&start, &end, true).to_string()
    }

    pub fn set_text(&self, text: &str) {
        self.buffer.set_text(text);
        let start = self.buffer.start_iter();
        self.buffer.place_cursor(&start);
    }

    pub fn jump_to_line(&self, line_1based: u32) {
        let line_idx = line_1based.saturating_sub(1) as i32;
        if let Some(mut iter) = self.buffer.iter_at_line(line_idx) {
            self.buffer.place_cursor(&iter);
            self.view.scroll_to_iter(&mut iter, 0.15, false, 0.0, 0.3);
            self.view.grab_focus();
        }
    }
}

pub fn build_blank_pane(
    has_project: bool,
    on_primary: impl Fn() + 'static,
    on_new_file: impl Fn() + 'static,
) -> gtk::Box {
    let box_ = gtk::Box::new(gtk::Orientation::Vertical, 10);
    box_.set_hexpand(true);
    box_.set_vexpand(true);
    box_.set_halign(gtk::Align::Fill);
    box_.set_valign(gtk::Align::Fill);
    box_.add_css_class("rcode-blank-pane");

    let inner = gtk::Box::new(gtk::Orientation::Vertical, 10);
    inner.set_halign(gtk::Align::Center);
    inner.set_valign(gtk::Align::Center);
    inner.set_vexpand(true);

    let title = gtk::Label::new(Some("No file selected"));
    title.add_css_class("rcode-blank-title");
    inner.append(&title);

    let sub_text = if has_project {
        "Open a file or create one in this pane."
    } else {
        "Open a project folder or start a new file."
    };
    let sub = gtk::Label::new(Some(sub_text));
    sub.add_css_class("rcode-blank-sub");
    inner.append(&sub);

    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    actions.set_halign(gtk::Align::Center);
    actions.set_margin_top(6);

    let primary_label = if has_project {
        "Open file"
    } else {
        "Open project"
    };
    let primary_btn = gtk::Button::with_label(primary_label);
    primary_btn.add_css_class("rcode-droplet");
    primary_btn.connect_clicked(move |_| on_primary());
    actions.append(&primary_btn);

    let new_btn = gtk::Button::with_label("New file");
    new_btn.add_css_class("rcode-icon-btn");
    new_btn.add_css_class("rcode-well");
    new_btn.set_margin_start(2);
    new_btn.connect_clicked(move |_| on_new_file());
    actions.append(&new_btn);

    inner.append(&actions);
    box_.append(&inner);
    box_
}
