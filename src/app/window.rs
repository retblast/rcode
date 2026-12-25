use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use gtk::prelude::*;
use gtk4 as gtk;

use crate::accent::palette::{AccentPalette, Rgb, DEFAULT_ACCENT};
use crate::accent::watcher::{read_rshell_accent, rshell_config_dir};
use crate::app::launch::LaunchMode;
use crate::config::settings::AppSettings;
use crate::editor::buffer::{read_document, write_document};
use crate::editor::view::{build_blank_pane, EditorPane};
use crate::tabs::bar::{rebuild_tab_bar, TabBarCallbacks};
use crate::tabs::model::{LineEnding, PaneSide, TabModel};
use crate::terminal::pane::TerminalPane;
use crate::ui::dialogs::{
    open_file_dialog, open_folder_dialog, save_file_dialog, show_about_dialog,
    show_shortcuts_dialog,
};
use crate::ui::menu::{build_hamburger_popover, MenuCommand};
use crate::ui::palette::show_file_palette;
use crate::ui::preferences::show_preferences;
use crate::ui::status::build_line_ending_popover;
use crate::workspace::git::{query_git, GitSnapshot};
use crate::workspace::outline::{active_symbol_for_line, extract_symbols, OutlineSymbol};
use crate::workspace::plugins::PluginRegistry;
use crate::workspace::runner::{detect_runner, RunSpec};
use crate::workspace::tree::{collect_files, scan_directory, TreeEntry};

struct State {
    settings: AppSettings,
    project_root: Option<PathBuf>,
    simple_mode: bool,
    tree_entries: Vec<TreeEntry>,
    folded_dirs: HashSet<PathBuf>,
    git: GitSnapshot,
    runner: Option<RunSpec>,
    plugins: PluginRegistry,
    tabs: TabModel,
    editors: HashMap<usize, Rc<EditorPane>>,
    symbols_cache: HashMap<usize, Vec<OutlineSymbol>>,
    alt_held: bool,
}

#[derive(Clone)]
struct Widgets {
    window: gtk::ApplicationWindow,
    sidebar_revealer: gtk::Revealer,
    sidebar_show_btn: gtk::Button,
    project_title: gtk::Label,
    section_title: gtk::Label,
    sidebar_stack: gtk::Stack,
    files_list: gtk::Box,
    outline_list: gtk::Box,
    plugins_list: gtk::Box,
    plugin_status_label: gtk::Label,
    project_path_label: gtk::Label,
    seg_files: gtk::ToggleButton,
    seg_outline: gtk::ToggleButton,
    seg_plugins: gtk::ToggleButton,
    tabs_row: gtk::Box,
    run_btn: gtk::Button,
    run_btn_label: gtk::Label,
    split_btn: gtk::ToggleButton,
    menu_btn: gtk::MenuButton,
    paper_card: gtk::Box,
    crumb_label: gtk::Label,
    crumb_symbol: gtk::Label,
    panes_box: gtk::Box,
    terminal_revealer: gtk::Revealer,
    terminal_toggle_btn: gtk::ToggleButton,
    branch_box: gtk::Box,
    branch_label: gtk::Label,
    cursor_label: gtk::Label,
    indent_label: gtk::Label,
    ending_btn: gtk::MenuButton,
    lang_label: gtk::Label,
    accent_provider: gtk::CssProvider,
    terminal: TerminalPane,
}

pub fn build_window(
    app: &gtk::Application,
    settings: AppSettings,
    mode: LaunchMode,
) -> gtk::ApplicationWindow {
    install_theme_providers();

    let builder = gtk::Builder::from_resource("/io/github/retblast/rcode/ui/window.ui");
    let window: gtk::ApplicationWindow = builder
        .object("main_window")
        .unwrap_or_else(|| gtk::ApplicationWindow::builder().title("rcodE").build());
    window.set_application(Some(app));
    window.add_css_class("rcode-window");

    let (w, h) = settings.window_size();
    window.set_default_size(w, h);

    let accent_provider = gtk::CssProvider::new();
    if let Some(display) = gtk::gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &accent_provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1,
        );
    }

    let initial_cwd = match &mode {
        LaunchMode::Complex { root: Some(dir) } => dir.clone(),
        LaunchMode::Simple { file } => file
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map_or_else(
                || std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
                Path::to_path_buf,
            ),
        LaunchMode::Complex { root: None } => {
            std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
        }
    };

    let terminal_revealer: gtk::Revealer = get_widget(&builder, "terminal_revealer");
    let terminal_container: gtk::Box = get_widget(&builder, "terminal_container");
    let terminal_toggle_btn: gtk::ToggleButton = get_widget(&builder, "terminal_toggle_btn");

    let tr_close = terminal_revealer.clone();
    let tb_close = terminal_toggle_btn.clone();
    let settings_close = settings.clone();
    let terminal = TerminalPane::new(initial_cwd.clone(), move || {
        tr_close.set_reveal_child(false);
        tb_close.set_active(false);
        settings_close.set_terminal_visible(false);
    });
    terminal_container.append(&terminal.container);

    let widgets = Widgets {
        window: window.clone(),
        sidebar_revealer: get_widget(&builder, "sidebar_revealer"),
        sidebar_show_btn: get_widget(&builder, "sidebar_show_btn"),
        project_title: get_widget(&builder, "project_title"),
        section_title: get_widget(&builder, "section_title"),
        sidebar_stack: get_widget(&builder, "sidebar_stack"),
        files_list: get_widget(&builder, "files_list"),
        outline_list: get_widget(&builder, "outline_list"),
        plugins_list: get_widget(&builder, "plugins_list"),
        plugin_status_label: get_widget(&builder, "plugin_status_label"),
        project_path_label: get_widget(&builder, "project_path_label"),
        seg_files: get_widget(&builder, "seg_files"),
        seg_outline: get_widget(&builder, "seg_outline"),
        seg_plugins: get_widget(&builder, "seg_plugins"),
        tabs_row: get_widget(&builder, "tabs_row"),
        run_btn: get_widget(&builder, "run_btn"),
        run_btn_label: get_widget(&builder, "run_btn_label"),
        split_btn: get_widget(&builder, "split_btn"),
        menu_btn: get_widget(&builder, "menu_btn"),
        paper_card: get_widget(&builder, "paper_card"),
        crumb_label: get_widget(&builder, "crumb_label"),
        crumb_symbol: get_widget(&builder, "crumb_symbol"),
        panes_box: get_widget(&builder, "panes_box"),
        terminal_revealer,
        terminal_toggle_btn,
        branch_box: get_widget(&builder, "branch_box"),
        branch_label: get_widget(&builder, "branch_label"),
        cursor_label: get_widget(&builder, "cursor_label"),
        indent_label: get_widget(&builder, "indent_label"),
        ending_btn: get_widget(&builder, "ending_btn"),
        lang_label: get_widget(&builder, "lang_label"),
        accent_provider,
        terminal,
    };

    let simple_mode = matches!(mode, LaunchMode::Simple { .. });
    let state = Rc::new(RefCell::new(State {
        settings: settings.clone(),
        project_root: None,
        simple_mode,
        tree_entries: Vec::new(),
        folded_dirs: HashSet::new(),
        git: GitSnapshot::default(),
        runner: None,
        plugins: PluginRegistry::default(),
        tabs: TabModel::default(),
        editors: HashMap::new(),
        symbols_cache: HashMap::new(),
        alt_held: false,
    }));

    apply_theme_and_fallbacks(&state, &widgets);
    apply_sidebar_visibility(&state, &widgets, !simple_mode && settings.sidebar_visible());
    let term_vis = settings.terminal_visible();
    widgets.terminal_revealer.set_reveal_child(term_vis);
    widgets.terminal_toggle_btn.set_active(term_vis);

    wire_sidebar_controls(&state, &widgets, &builder);
    wire_toolbar_controls(&state, &widgets);
    wire_status_controls(&state, &widgets);
    wire_keyboard_shortcuts(&state, &widgets);

    match mode {
        LaunchMode::Simple { file } => {
            if file.is_file() {
                open_file_in_tab(&state, &widgets, file);
            } else {
                new_untitled_tab(&state, &widgets);
            }
        }
        LaunchMode::Complex { root: Some(dir) } => {
            load_project(&state, &widgets, dir);
        }
        LaunchMode::Complex { root: None } => {}
    }

    let s_close = state.clone();
    window.connect_close_request(move |win| {
        let st = s_close.borrow();
        st.settings.set_window_size(win.width(), win.height());
        glib::Propagation::Proceed
    });

    refresh_all(&state, &widgets);
    window
}

fn install_theme_providers() {
    if let Some(display) = gtk::gdk::Display::default() {
        let icon_theme = gtk::IconTheme::for_display(&display);
        icon_theme.add_resource_path("/io/github/retblast/rcode/icons");

        let base_css = gtk::CssProvider::new();
        base_css.load_from_resource("/io/github/retblast/rcode/style.css");
        gtk::style_context_add_provider_for_display(
            &display,
            &base_css,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

fn get_widget<T: IsA<glib::Object>>(builder: &gtk::Builder, id: &str) -> T {
    builder
        .object::<T>(id)
        .unwrap_or_else(|| panic!("missing Blueprint widget '{id}'"))
}

fn apply_theme_and_fallbacks(state: &Rc<RefCell<State>>, widgets: &Widgets) {
    let settings = state.borrow().settings.clone();
    let accent_rgb = if settings.accent_mode() == "manual" {
        Rgb::from_hex(&settings.accent_color()).unwrap_or(DEFAULT_ACCENT)
    } else if let Some(dir) = rshell_config_dir() {
        read_rshell_accent(&dir).color
    } else {
        DEFAULT_ACCENT
    };

    let palette = AccentPalette::from_accent(accent_rgb);
    let css = palette.to_css(
        &settings.ui_font(),
        &settings.mono_font(),
        &settings.serif_font(),
    );
    widgets.accent_provider.load_from_data(&css);

    if settings.is_solid_surface() {
        widgets.window.add_css_class("solid-surface");
    } else {
        widgets.window.remove_css_class("solid-surface");
    }
    if settings.high_contrast() {
        widgets.window.add_css_class("high-contrast");
    } else {
        widgets.window.remove_css_class("high-contrast");
    }
    if settings.reduced_motion() {
        widgets.window.add_css_class("reduced-motion");
        widgets.sidebar_revealer.set_transition_duration(0);
        widgets.terminal_revealer.set_transition_duration(0);
    } else {
        widgets.window.remove_css_class("reduced-motion");
        widgets.sidebar_revealer.set_transition_duration(160);
        widgets.terminal_revealer.set_transition_duration(160);
    }

    let tab_width = settings.tab_width();
    let insert_spaces = settings.insert_spaces();
    let show_nums = settings.show_line_numbers();
    for editor in state.borrow().editors.values() {
        editor.apply_settings(tab_width, insert_spaces, show_nums);
    }
    let indent_kind = if insert_spaces { "Spaces" } else { "Tabs" };
    widgets
        .indent_label
        .set_label(&format!("{indent_kind}: {tab_width}"));
}

fn apply_sidebar_visibility(state: &Rc<RefCell<State>>, widgets: &Widgets, visible: bool) {
    widgets.sidebar_revealer.set_reveal_child(visible);
    widgets.sidebar_show_btn.set_visible(!visible);
    let st = state.borrow();
    if !st.simple_mode {
        st.settings.set_sidebar_visible(visible);
    }
}

fn wire_sidebar_controls(state: &Rc<RefCell<State>>, widgets: &Widgets, builder: &gtk::Builder) {
    let hide_btn: gtk::Button = get_widget(builder, "sidebar_hide_btn");
    let s = state.clone();
    let w = widgets.clone();
    hide_btn.connect_clicked(move |_| apply_sidebar_visibility(&s, &w, false));

    let s = state.clone();
    let w = widgets.clone();
    widgets
        .sidebar_show_btn
        .connect_clicked(move |_| apply_sidebar_visibility(&s, &w, true));

    let search_btn: gtk::Button = get_widget(builder, "search_btn");
    let s = state.clone();
    let w = widgets.clone();
    search_btn.connect_clicked(move |_| open_palette_action(&s, &w));

    let new_btn: gtk::Button = get_widget(builder, "sidebar_new_btn");
    let s = state.clone();
    let w = widgets.clone();
    new_btn.connect_clicked(move |_| new_untitled_tab(&s, &w));

    let buttons = [
        (widgets.seg_files.clone(), 0, "files", "Project files"),
        (widgets.seg_outline.clone(), 1, "outline", "Outline"),
        (widgets.seg_plugins.clone(), 2, "plugins", "Plugins"),
    ];

    for (btn, idx, stack_name, title) in buttons {
        let s = state.clone();
        let w = widgets.clone();
        btn.connect_toggled(move |toggled| {
            if !toggled.is_active() {
                return;
            }
            w.seg_files.set_active(idx == 0);
            w.seg_outline.set_active(idx == 1);
            w.seg_plugins.set_active(idx == 2);
            w.sidebar_stack.set_visible_child_name(stack_name);
            w.section_title.set_label(title);
            s.borrow().settings.set_sidebar_section(idx);
            if idx == 1 {
                rebuild_outline_list(&s, &w);
            } else if idx == 2 {
                rebuild_plugins_list(&s, &w);
            }
        });
    }

    let initial_section = state.borrow().settings.sidebar_section();
    match initial_section {
        1 => {
            widgets.seg_outline.set_active(true);
            widgets.sidebar_stack.set_visible_child_name("outline");
            widgets.section_title.set_label("Outline");
        }
        2 => {
            widgets.seg_plugins.set_active(true);
            widgets.sidebar_stack.set_visible_child_name("plugins");
            widgets.section_title.set_label("Plugins");
        }
        _ => {
            widgets.seg_files.set_active(true);
            widgets.sidebar_stack.set_visible_child_name("files");
            widgets.section_title.set_label("Project files");
        }
    }
}

fn wire_toolbar_controls(state: &Rc<RefCell<State>>, widgets: &Widgets) {
    let s = state.clone();
    let w = widgets.clone();
    widgets.run_btn.connect_clicked(move |_| {
        let spec = s.borrow().runner.clone();
        if let Some(runner) = spec {
            w.terminal_revealer.set_reveal_child(true);
            w.terminal_toggle_btn.set_active(true);
            s.borrow().settings.set_terminal_visible(true);
            w.terminal.run_command(runner.command);
            w.terminal.focus_input();
        }
    });

    let s = state.clone();
    let w = widgets.clone();
    widgets.split_btn.connect_toggled(move |btn| {
        let want_split = btn.is_active();
        if s.borrow().tabs.split == want_split {
            return;
        }
        s.borrow_mut().tabs.toggle_split();
        refresh_all(&s, &w);
    });

    refresh_hamburger_menu(state, widgets);
}

fn refresh_hamburger_menu(state: &Rc<RefCell<State>>, widgets: &Widgets) {
    let (has_project, is_split, alt_mode, plugin_count) = {
        let st = state.borrow();
        (
            st.project_root.is_some(),
            st.tabs.split,
            st.alt_held,
            st.plugins.active_count(),
        )
    };
    let s = state.clone();
    let w = widgets.clone();
    let pop = build_hamburger_popover(
        has_project,
        is_split,
        alt_mode,
        plugin_count,
        Rc::new(move |cmd| dispatch_menu_command(&s, &w, cmd)),
    );
    widgets.menu_btn.set_popover(Some(&pop));
}

fn dispatch_menu_command(state: &Rc<RefCell<State>>, widgets: &Widgets, cmd: MenuCommand) {
    match cmd {
        MenuCommand::NewFile => new_untitled_tab(state, widgets),
        MenuCommand::NewWindow => {
            if let Some(app) = widgets.window.application() {
                let settings = state.borrow().settings.clone();
                let win = build_window(&app, settings, LaunchMode::Complex { root: None });
                win.present();
            }
        }
        MenuCommand::OpenFile => {
            let s = state.clone();
            let w = widgets.clone();
            open_file_dialog(
                &widgets.window,
                Rc::new(move |path| open_file_in_tab(&s, &w, path)),
            );
        }
        MenuCommand::OpenProject => {
            let s = state.clone();
            let w = widgets.clone();
            open_folder_dialog(
                &widgets.window,
                Rc::new(move |path| load_project(&s, &w, path)),
            );
        }
        MenuCommand::SaveFile => save_active_file(state, widgets),
        MenuCommand::SaveAll => save_all_files(state, widgets),
        MenuCommand::CloseProject => {
            let mut st = state.borrow_mut();
            st.project_root = None;
            st.tree_entries.clear();
            st.folded_dirs.clear();
            st.git = GitSnapshot::default();
            st.runner = None;
            drop(st);
            refresh_all(state, widgets);
        }
        MenuCommand::ReloadProject => {
            let root = state.borrow().project_root.clone();
            if let Some(dir) = root {
                load_project(state, widgets, dir);
            }
        }
        MenuCommand::SplitEditor => {
            state.borrow_mut().tabs.toggle_split();
            refresh_all(state, widgets);
        }
        MenuCommand::CloseBothSplit => {
            state.borrow_mut().tabs.close_both_split();
            refresh_all(state, widgets);
        }
        MenuCommand::ToggleTerminal => toggle_terminal(state, widgets),
        MenuCommand::NewShellSession => {
            widgets.terminal_revealer.set_reveal_child(true);
            widgets.terminal_toggle_btn.set_active(true);
            state.borrow().settings.set_terminal_visible(true);
            widgets.terminal.spawn_session();
        }
        MenuCommand::Preferences => {
            let settings = state.borrow().settings.clone();
            let s = state.clone();
            let w = widgets.clone();
            show_preferences(
                &widgets.window,
                settings,
                Rc::new(move || apply_theme_and_fallbacks(&s, &w)),
            );
        }
        MenuCommand::Plugins => {
            apply_sidebar_visibility(state, widgets, true);
            widgets.seg_plugins.set_active(true);
        }
        MenuCommand::Shortcuts => show_shortcuts_dialog(&widgets.window),
        MenuCommand::About => show_about_dialog(&widgets.window),
        MenuCommand::TogglePowerSaver => {
            let cur = state.borrow().settings.power_saver();
            state.borrow().settings.set_power_saver(!cur);
            apply_theme_and_fallbacks(state, widgets);
        }
        MenuCommand::ToggleHighContrast => {
            let cur = state.borrow().settings.high_contrast();
            state.borrow().settings.set_high_contrast(!cur);
            apply_theme_and_fallbacks(state, widgets);
        }
    }
}

fn wire_status_controls(state: &Rc<RefCell<State>>, widgets: &Widgets) {
    let s = state.clone();
    let w = widgets.clone();
    widgets.terminal_toggle_btn.connect_toggled(move |btn| {
        let vis = btn.is_active();
        w.terminal_revealer.set_reveal_child(vis);
        s.borrow().settings.set_terminal_visible(vis);
        if vis {
            w.terminal.focus_input();
        }
    });

    refresh_ending_popover(state, widgets);
}

fn refresh_ending_popover(state: &Rc<RefCell<State>>, widgets: &Widgets) {
    let current = {
        let st = state.borrow();
        st.tabs
            .active_id()
            .and_then(|id| st.tabs.find(id))
            .map_or_else(|| st.settings.line_ending(), |e| e.line_ending)
    };
    widgets.ending_btn.set_label(current.as_str());
    let s = state.clone();
    let w = widgets.clone();
    let pop = build_line_ending_popover(
        current,
        Rc::new(move |ending| {
            let mut st = s.borrow_mut();
            if let Some(id) = st.tabs.active_id() {
                st.tabs.set_line_ending(id, ending);
                st.tabs.set_dirty(id, true);
            }
            drop(st);
            refresh_all(&s, &w);
        }),
    );
    widgets.ending_btn.set_popover(Some(&pop));
}

fn wire_keyboard_shortcuts(state: &Rc<RefCell<State>>, widgets: &Widgets) {
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);

    let s_press = state.clone();
    let w_press = widgets.clone();
    keys.connect_key_pressed(move |_, key, _, mods| {
        if matches!(key, gtk::gdk::Key::Alt_L | gtk::gdk::Key::Alt_R) {
            let was_open = w_press.menu_btn.is_active();
            s_press.borrow_mut().alt_held = true;
            refresh_tab_bar(&s_press, &w_press);
            refresh_hamburger_menu(&s_press, &w_press);
            if was_open {
                w_press.menu_btn.popup();
            }
            return glib::Propagation::Proceed;
        }

        let ctrl = mods.contains(gtk::gdk::ModifierType::CONTROL_MASK);
        if !ctrl {
            return glib::Propagation::Proceed;
        }

        match key {
            gtk::gdk::Key::n | gtk::gdk::Key::N => {
                new_untitled_tab(&s_press, &w_press);
                glib::Propagation::Stop
            }
            gtk::gdk::Key::o | gtk::gdk::Key::O => {
                let s = s_press.clone();
                let w = w_press.clone();
                open_file_dialog(
                    &w_press.window,
                    Rc::new(move |p| open_file_in_tab(&s, &w, p)),
                );
                glib::Propagation::Stop
            }
            gtk::gdk::Key::s | gtk::gdk::Key::S => {
                save_active_file(&s_press, &w_press);
                glib::Propagation::Stop
            }
            gtk::gdk::Key::p | gtk::gdk::Key::P => {
                open_palette_action(&s_press, &w_press);
                glib::Propagation::Stop
            }
            gtk::gdk::Key::w | gtk::gdk::Key::W => {
                let active = s_press.borrow().tabs.active_id();
                if let Some(id) = active {
                    s_press.borrow_mut().tabs.close_entry(id);
                    s_press.borrow_mut().editors.remove(&id);
                    refresh_all(&s_press, &w_press);
                }
                glib::Propagation::Stop
            }
            gtk::gdk::Key::grave | gtk::gdk::Key::asciitilde => {
                toggle_terminal(&s_press, &w_press);
                glib::Propagation::Stop
            }
            gtk::gdk::Key::b | gtk::gdk::Key::B => {
                let vis = !w_press.sidebar_revealer.reveals_child();
                apply_sidebar_visibility(&s_press, &w_press, vis);
                glib::Propagation::Stop
            }
            _ => glib::Propagation::Proceed,
        }
    });

    let s_rel = state.clone();
    let w_rel = widgets.clone();
    keys.connect_key_released(move |_, key, _, _| {
        if matches!(key, gtk::gdk::Key::Alt_L | gtk::gdk::Key::Alt_R) {
            let was_open = w_rel.menu_btn.is_active();
            s_rel.borrow_mut().alt_held = false;
            refresh_tab_bar(&s_rel, &w_rel);
            refresh_hamburger_menu(&s_rel, &w_rel);
            if was_open {
                w_rel.menu_btn.popup();
            }
        }
    });

    widgets.window.add_controller(keys);
}

fn toggle_terminal(state: &Rc<RefCell<State>>, widgets: &Widgets) {
    let next = !widgets.terminal_revealer.reveals_child();
    widgets.terminal_revealer.set_reveal_child(next);
    widgets.terminal_toggle_btn.set_active(next);
    state.borrow().settings.set_terminal_visible(next);
    if next {
        widgets.terminal.focus_input();
    }
}

fn open_palette_action(state: &Rc<RefCell<State>>, widgets: &Widgets) {
    let root = state.borrow().project_root.clone();
    let Some(root) = root else {
        let s = state.clone();
        let w = widgets.clone();
        open_file_dialog(
            &widgets.window,
            Rc::new(move |path| open_file_in_tab(&s, &w, path)),
        );
        return;
    };
    let files = collect_files(&root);
    let s = state.clone();
    let w = widgets.clone();
    show_file_palette(
        &widgets.window,
        root,
        files,
        Rc::new(move |path| open_file_in_tab(&s, &w, path)),
    );
}

fn load_project(state: &Rc<RefCell<State>>, widgets: &Widgets, root: PathBuf) {
    let root = std::fs::canonicalize(&root).unwrap_or(root);
    let entries = scan_directory(&root);
    let git = query_git(&root);
    let runner = detect_runner(&root);
    {
        let mut st = state.borrow_mut();
        st.project_root = Some(root.clone());
        st.tree_entries = entries;
        st.folded_dirs.clear();
        st.git = git;
        st.runner = runner;
    }
    widgets.terminal.set_cwd(root);
    refresh_all(state, widgets);
}

fn create_editor_for_doc(
    state: &Rc<RefCell<State>>,
    widgets: &Widgets,
    id: usize,
    content: &str,
    path: Option<&Path>,
) -> Rc<EditorPane> {
    let (tab_width, insert_spaces, show_nums) = {
        let st = state.borrow();
        (
            st.settings.tab_width(),
            st.settings.insert_spaces(),
            st.settings.show_line_numbers(),
        )
    };
    let editor = Rc::new(EditorPane::new(tab_width, insert_spaces, show_nums));
    editor.set_language_for_path(path);
    editor.set_text(content);

    let symbols = extract_symbols(content);
    state.borrow_mut().symbols_cache.insert(id, symbols);

    let s_change = state.clone();
    let w_change = widgets.clone();
    let ed_change = editor.clone();
    editor.buffer.connect_changed(move |_| {
        let mut st = s_change.borrow_mut();
        st.tabs.set_dirty(id, true);
        let syms = extract_symbols(&ed_change.text());
        st.symbols_cache.insert(id, syms);
        drop(st);
        refresh_tab_bar(&s_change, &w_change);
        refresh_status_and_crumb(&s_change, &w_change);
    });

    let s_cursor = state.clone();
    let w_cursor = widgets.clone();
    editor.buffer.connect_cursor_position_notify(move |_| {
        refresh_status_and_crumb(&s_cursor, &w_cursor);
    });

    let click = gtk::GestureClick::new();
    let s_click = state.clone();
    let w_click = widgets.clone();
    click.connect_pressed(move |_, _, _, _| {
        let mut st = s_click.borrow_mut();
        if st.tabs.split {
            if st.tabs.left == Some(id) {
                st.tabs.active_side = PaneSide::Left;
            } else if st.tabs.right == Some(id) {
                st.tabs.active_side = PaneSide::Right;
            }
        }
        drop(st);
        refresh_status_and_crumb(&s_click, &w_click);
    });
    editor.view.add_controller(click);

    editor
}

fn open_file_in_tab(state: &Rc<RefCell<State>>, widgets: &Widgets, path: PathBuf) {
    if let Some(existing) = state.borrow().tabs.find_by_path(&path) {
        state.borrow_mut().tabs.focus_entry(existing);
        refresh_all(state, widgets);
        return;
    }
    let loaded = match read_document(&path) {
        Ok(doc) => doc,
        Err(err) => {
            widgets.crumb_label.set_label(&err.to_string());
            return;
        }
    };
    let id = state
        .borrow_mut()
        .tabs
        .open_file(path.clone(), loaded.line_ending);
    let editor = create_editor_for_doc(state, widgets, id, &loaded.content, Some(&path));
    state.borrow_mut().tabs.set_dirty(id, false);
    state.borrow_mut().editors.insert(id, editor);
    refresh_all(state, widgets);
}

fn new_untitled_tab(state: &Rc<RefCell<State>>, widgets: &Widgets) {
    let ending = state.borrow().settings.line_ending();
    let id = state.borrow_mut().tabs.new_untitled(ending);
    let editor = create_editor_for_doc(state, widgets, id, "", None);
    state.borrow_mut().tabs.set_dirty(id, false);
    state.borrow_mut().editors.insert(id, editor);
    refresh_all(state, widgets);
}

fn save_active_file(state: &Rc<RefCell<State>>, widgets: &Widgets) {
    let active = state.borrow().tabs.active_id();
    let Some(id) = active else {
        return;
    };
    let path_opt = state.borrow().tabs.find(id).and_then(|e| e.path.clone());
    match path_opt {
        Some(path) => write_doc_by_id(state, widgets, id, &path),
        None => {
            let s = state.clone();
            let w = widgets.clone();
            save_file_dialog(
                &widgets.window,
                Rc::new(move |path| {
                    s.borrow_mut().tabs.set_path(id, path.clone());
                    write_doc_by_id(&s, &w, id, &path);
                }),
            );
        }
    }
}

fn save_all_files(state: &Rc<RefCell<State>>, widgets: &Widgets) {
    let targets: Vec<(usize, PathBuf)> = state
        .borrow()
        .tabs
        .entries()
        .iter()
        .filter_map(|e| e.path.clone().map(|p| (e.id, p)))
        .collect();
    for (id, path) in targets {
        write_doc_by_id(state, widgets, id, &path);
    }
}

fn write_doc_by_id(state: &Rc<RefCell<State>>, widgets: &Widgets, id: usize, path: &Path) {
    let (text, ending) = {
        let st = state.borrow();
        let Some(editor) = st.editors.get(&id) else {
            return;
        };
        let ending = st
            .tabs
            .find(id)
            .map_or(LineEnding::Lf, |entry| entry.line_ending);
        (editor.text(), ending)
    };
    match write_document(path, &text, ending) {
        Ok(()) => {
            let mut st = state.borrow_mut();
            st.tabs.set_dirty(id, false);
            if let Some(root) = st.project_root.clone() {
                st.git = query_git(&root);
            }
            drop(st);
            refresh_all(state, widgets);
        }
        Err(err) => {
            widgets.crumb_label.set_label(&err.to_string());
        }
    }
}

fn refresh_all(state: &Rc<RefCell<State>>, widgets: &Widgets) {
    refresh_project_header(state, widgets);
    rebuild_files_tree(state, widgets);
    rebuild_outline_list(state, widgets);
    rebuild_plugins_list(state, widgets);
    refresh_tab_bar(state, widgets);
    rebuild_editor_panes(state, widgets);
    refresh_status_and_crumb(state, widgets);
    refresh_ending_popover(state, widgets);
    refresh_hamburger_menu(state, widgets);
}

fn refresh_project_header(state: &Rc<RefCell<State>>, widgets: &Widgets) {
    let st = state.borrow();
    if let Some(root) = &st.project_root {
        let name = root
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("project");
        widgets.project_title.set_label(name);
        widgets.project_title.remove_css_class("empty");
        widgets
            .project_path_label
            .set_label(&root.display().to_string());
        widgets.project_path_label.set_visible(true);
    } else {
        widgets.project_title.set_label("No project open");
        widgets.project_title.add_css_class("empty");
        widgets.project_path_label.set_visible(false);
    }

    let active_plugins = st.plugins.active_count();
    let plural = if active_plugins == 1 { "" } else { "s" };
    widgets
        .plugin_status_label
        .set_label(&format!("{active_plugins} plugin{plural} active"));

    if let Some(runner) = &st.runner {
        widgets.run_btn.set_sensitive(true);
        widgets.run_btn_label.set_label(runner.label);
        widgets
            .run_btn
            .set_tooltip_text(Some(&format!("Run: {}", runner.command)));
    } else {
        widgets.run_btn.set_sensitive(false);
        widgets.run_btn_label.set_label("Run");
        widgets
            .run_btn
            .set_tooltip_text(Some("No supported project runner detected"));
    }

    widgets.split_btn.set_active(st.tabs.split);

    if let Some(branch) = &st.git.branch {
        widgets.branch_label.set_label(branch);
        widgets.branch_box.set_visible(true);
    } else {
        widgets.branch_box.set_visible(false);
    }
}

fn refresh_tab_bar(state: &Rc<RefCell<State>>, widgets: &Widgets) {
    let callbacks = Rc::new(TabBarCallbacks {
        on_select: {
            let s = state.clone();
            let w = widgets.clone();
            Box::new(move |id| {
                s.borrow_mut().tabs.focus_entry(id);
                refresh_tab_bar(&s, &w);
                rebuild_editor_panes(&s, &w);
                refresh_status_and_crumb(&s, &w);
                rebuild_outline_list(&s, &w);
            })
        },
        on_close: {
            let s = state.clone();
            let w = widgets.clone();
            Box::new(move |id| {
                let alt = s.borrow().alt_held;
                if alt && s.borrow().tabs.is_split_pair(id) {
                    let left = s.borrow().tabs.left;
                    let right = s.borrow().tabs.right;
                    let mut st = s.borrow_mut();
                    if let Some(l) = left {
                        st.editors.remove(&l);
                        st.symbols_cache.remove(&l);
                    }
                    if let Some(r) = right {
                        st.editors.remove(&r);
                        st.symbols_cache.remove(&r);
                    }
                    st.tabs.close_both_split();
                    st.alt_held = false;
                } else {
                    let mut st = s.borrow_mut();
                    st.tabs.close_entry(id);
                    st.editors.remove(&id);
                    st.symbols_cache.remove(&id);
                }
                refresh_all(&s, &w);
            })
        },
        on_close_both: {
            let s = state.clone();
            let w = widgets.clone();
            Box::new(move || {
                let mut st = s.borrow_mut();
                let left = st.tabs.left;
                let right = st.tabs.right;
                if let Some(l) = left {
                    st.editors.remove(&l);
                    st.symbols_cache.remove(&l);
                }
                if let Some(r) = right {
                    st.editors.remove(&r);
                    st.symbols_cache.remove(&r);
                }
                st.tabs.close_both_split();
                st.alt_held = false;
                drop(st);
                refresh_all(&s, &w);
            })
        },
        on_new_tab: {
            let s = state.clone();
            let w = widgets.clone();
            Box::new(move || new_untitled_tab(&s, &w))
        },
    });

    let st = state.borrow();
    if st.tabs.entries().is_empty() && !st.tabs.split {
        widgets.paper_card.add_css_class("no-tabs");
    } else {
        widgets.paper_card.remove_css_class("no-tabs");
    }
    rebuild_tab_bar(&widgets.tabs_row, &st.tabs, st.alt_held, &callbacks);
}

fn rebuild_editor_panes(state: &Rc<RefCell<State>>, widgets: &Widgets) {
    while let Some(child) = widgets.panes_box.first_child() {
        widgets.panes_box.remove(&child);
    }

    let (split, left_id, right_id, has_project) = {
        let st = state.borrow();
        (
            st.tabs.split,
            st.tabs.left,
            st.tabs.right,
            st.project_root.is_some(),
        )
    };

    append_pane(state, widgets, left_id, PaneSide::Left, has_project);
    if split {
        append_pane(state, widgets, right_id, PaneSide::Right, has_project);
    }
}

fn append_pane(
    state: &Rc<RefCell<State>>,
    widgets: &Widgets,
    doc_id: Option<usize>,
    side: PaneSide,
    has_project: bool,
) {
    if let Some(id) = doc_id {
        if let Some(editor) = state.borrow().editors.get(&id).cloned() {
            widgets.panes_box.append(&editor.container);
            return;
        }
    }

    let s_primary = state.clone();
    let w_primary = widgets.clone();
    let s_new = state.clone();
    let w_new = widgets.clone();
    let blank = build_blank_pane(
        has_project,
        move || {
            s_primary.borrow_mut().tabs.active_side = side;
            if has_project {
                let s = s_primary.clone();
                let w = w_primary.clone();
                open_file_dialog(
                    &w_primary.window,
                    Rc::new(move |p| open_file_in_tab(&s, &w, p)),
                );
            } else {
                let s = s_primary.clone();
                let w = w_primary.clone();
                open_folder_dialog(&w_primary.window, Rc::new(move |p| load_project(&s, &w, p)));
            }
        },
        move || {
            s_new.borrow_mut().tabs.active_side = side;
            new_untitled_tab(&s_new, &w_new);
        },
    );
    widgets.panes_box.append(&blank);
}

fn rebuild_files_tree(state: &Rc<RefCell<State>>, widgets: &Widgets) {
    while let Some(child) = widgets.files_list.first_child() {
        widgets.files_list.remove(&child);
    }

    let st = state.borrow();
    if st.project_root.is_none() {
        let open_btn = gtk::Button::with_label("Open project");
        open_btn.add_css_class("rcode-droplet");
        open_btn.set_margin_top(10);
        let s = state.clone();
        let w = widgets.clone();
        open_btn.connect_clicked(move |_| {
            let s2 = s.clone();
            let w2 = w.clone();
            open_folder_dialog(&w.window, Rc::new(move |p| load_project(&s2, &w2, p)));
        });
        widgets.files_list.append(&open_btn);
        return;
    }

    let active_path = st
        .tabs
        .active_id()
        .and_then(|id| st.tabs.find(id))
        .and_then(|e| e.path.clone());

    let mut hidden_prefix: Option<PathBuf> = None;

    for entry in &st.tree_entries {
        if let Some(prefix) = &hidden_prefix {
            if entry.path.starts_with(prefix) && entry.path != *prefix {
                continue;
            }
            hidden_prefix = None;
        }
        if entry.is_dir && st.folded_dirs.contains(&entry.path) {
            hidden_prefix = Some(entry.path.clone());
        }

        let btn = gtk::Button::new();
        btn.add_css_class("rcode-tree-row");
        if entry.is_dir {
            btn.add_css_class("rcode-tree-dir");
        }
        if active_path.as_deref() == Some(entry.path.as_path()) {
            btn.add_css_class("selected");
        }

        let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        row.set_margin_start((entry.depth * 14) as i32);

        if entry.is_dir {
            let chevron_icon = if st.folded_dirs.contains(&entry.path) {
                "rcode-chevron-right"
            } else {
                "rcode-chevron-down"
            };
            let chev = gtk::Image::from_icon_name(chevron_icon);
            chev.set_pixel_size(12);
            row.append(&chev);
        }

        let icon_name = if entry.is_dir {
            "rcode-folder"
        } else {
            "rcode-file"
        };
        let icon = gtk::Image::from_icon_name(icon_name);
        icon.set_pixel_size(14);
        row.append(&icon);

        let name = gtk::Label::new(Some(&entry.name));
        name.set_halign(gtk::Align::Start);
        name.set_hexpand(true);
        name.set_ellipsize(gtk::pango::EllipsizeMode::End);
        row.append(&name);

        if let Some(badge_text) = st.git.statuses.get(&entry.path) {
            let badge = gtk::Label::new(Some(badge_text));
            badge.add_css_class("rcode-git-badge");
            row.append(&badge);
        }

        btn.set_child(Some(&row));

        let path = entry.path.clone();
        let is_dir = entry.is_dir;
        let s = state.clone();
        let w = widgets.clone();
        btn.connect_clicked(move |_| {
            if is_dir {
                let mut st = s.borrow_mut();
                if !st.folded_dirs.remove(&path) {
                    st.folded_dirs.insert(path.clone());
                }
                drop(st);
                rebuild_files_tree(&s, &w);
            } else {
                open_file_in_tab(&s, &w, path.clone());
            }
        });

        widgets.files_list.append(&btn);
    }
}

fn rebuild_outline_list(state: &Rc<RefCell<State>>, widgets: &Widgets) {
    while let Some(child) = widgets.outline_list.first_child() {
        widgets.outline_list.remove(&child);
    }
    let (active_id, symbols) = {
        let st = state.borrow();
        let id = st.tabs.active_id();
        let syms = id
            .and_then(|d| st.symbols_cache.get(&d))
            .cloned()
            .unwrap_or_default();
        (id, syms)
    };
    if symbols.is_empty() {
        let empty = gtk::Label::new(Some("No symbols in current file"));
        empty.add_css_class("rcode-muted");
        empty.set_halign(gtk::Align::Start);
        empty.set_margin_start(6);
        widgets.outline_list.append(&empty);
        return;
    }
    for sym in symbols {
        let btn = gtk::Button::new();
        btn.add_css_class("rcode-tree-row");
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let kind = gtk::Label::new(Some(sym.kind));
        kind.add_css_class("rcode-muted");
        kind.set_width_request(40);
        kind.set_halign(gtk::Align::Start);
        row.append(&kind);

        let name = gtk::Label::new(Some(&sym.name));
        name.set_halign(gtk::Align::Start);
        name.set_hexpand(true);
        name.set_ellipsize(gtk::pango::EllipsizeMode::End);
        row.append(&name);

        let line_lbl = gtk::Label::new(Some(&sym.line.to_string()));
        line_lbl.add_css_class("rcode-muted");
        row.append(&line_lbl);

        btn.set_child(Some(&row));
        let line = sym.line;
        let s = state.clone();
        btn.connect_clicked(move |_| {
            if let Some(id) = active_id {
                if let Some(editor) = s.borrow().editors.get(&id) {
                    editor.jump_to_line(line);
                }
            }
        });
        widgets.outline_list.append(&btn);
    }
}

fn rebuild_plugins_list(state: &Rc<RefCell<State>>, widgets: &Widgets) {
    while let Some(child) = widgets.plugins_list.first_child() {
        widgets.plugins_list.remove(&child);
    }
    let plugins: Vec<_> = state.borrow().plugins.all().to_vec();
    for plugin in plugins {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        row.add_css_class("rcode-tree-row");

        let text_col = gtk::Box::new(gtk::Orientation::Vertical, 2);
        text_col.set_hexpand(true);
        let name = gtk::Label::new(Some(plugin.name));
        name.set_halign(gtk::Align::Start);
        text_col.append(&name);

        let summary = gtk::Label::new(Some(plugin.summary));
        summary.set_halign(gtk::Align::Start);
        summary.set_wrap(true);
        summary.add_css_class("rcode-muted");
        summary.add_css_class("rcode-micro");
        text_col.append(&summary);
        row.append(&text_col);

        let sw = gtk::Switch::new();
        sw.set_active(plugin.enabled);
        sw.set_valign(gtk::Align::Center);
        let pid = plugin.id;
        let s = state.clone();
        let w = widgets.clone();
        sw.connect_state_set(move |_, enabled| {
            s.borrow_mut().plugins.set_enabled(pid, enabled);
            refresh_project_header(&s, &w);
            refresh_hamburger_menu(&s, &w);
            glib::Propagation::Proceed
        });
        row.append(&sw);
        widgets.plugins_list.append(&row);
    }
}

fn refresh_status_and_crumb(state: &Rc<RefCell<State>>, widgets: &Widgets) {
    let st = state.borrow();
    let active = st.tabs.active_id().and_then(|id| st.tabs.find(id));
    let Some(entry) = active else {
        widgets.crumb_label.set_label("No file selected");
        widgets.crumb_symbol.set_visible(false);
        widgets.cursor_label.set_label("Ln 1, Col 1");
        widgets.lang_label.set_label("Plain Text");
        return;
    };

    let crumb_text = match (&st.project_root, &entry.path) {
        (Some(root), Some(path)) => path
            .strip_prefix(root)
            .unwrap_or(path)
            .display()
            .to_string()
            .replace('/', "  ›  "),
        (None, Some(path)) => path.display().to_string(),
        _ => entry.title.clone(),
    };
    widgets.crumb_label.set_label(&crumb_text);

    if let Some(editor) = st.editors.get(&entry.id) {
        let (line, col) = editor.cursor_position();
        widgets
            .cursor_label
            .set_label(&format!("Ln {line}, Col {col}"));

        let lang = editor.set_language_for_path(entry.path.as_deref());
        widgets.lang_label.set_label(&lang);

        if let Some(syms) = st.symbols_cache.get(&entry.id) {
            if let Some(sym) = active_symbol_for_line(syms, line) {
                widgets.crumb_symbol.set_label(&sym.name);
                widgets.crumb_symbol.set_visible(true);
            } else {
                widgets.crumb_symbol.set_visible(false);
            }
        } else {
            widgets.crumb_symbol.set_visible(false);
        }
    }

    widgets.ending_btn.set_label(entry.line_ending.as_str());
}
