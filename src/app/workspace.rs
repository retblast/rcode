use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;

use gpui::{
    Context, FocusHandle, Focusable, Hsla, KeyDownEvent, SharedString, Window, div, prelude::*, px,
    rgb, rgba,
};
use meniscus_core::theme::Tokens;
use meniscus_ui::icons::{IconName, sized_icon};
use meniscus_ui::menu::{SimpleMenuItem, simple_menu_panel};
use meniscus_ui::tab::TabStyle;
use meniscus_ui::tab_group::{
    GroupedTabEntry, GroupedTabPane, GroupedTabStrip, grouped_tabs_folder,
};
use meniscus_ui::{button, controls, materials, panel, pebble, row, toggle};
use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config as MatchConfig, Matcher, Utf32Str};

use crate::accent::palette::{PRESETS, Rgb};
use crate::accent::tokens::build_tokens;
use crate::app::launch::LaunchMode;
use crate::config::settings::AppSettings;
use crate::editor::buffer::{read_document, write_document};
use crate::editor::highlight::{TokenKind, language_name, tokenize_line};
use crate::tabs::model::{LineEnding, PaneSide, TabModel};
use crate::terminal::runner::spawn_shell_command;
use crate::ui::menu::{MenuCommand, menu_specs};
use crate::workspace::git::{GitSnapshot, query_git};
use crate::workspace::outline::{OutlineSymbol, active_symbol_for_line, extract_symbols};
use crate::workspace::plugins::PluginRegistry;
use crate::workspace::runner::{RunSpec, detect_runner};
use crate::workspace::tree::{TreeEntry, collect_files, scan_directory};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Overlay {
    None,
    Menu,
    LineEndings,
    Palette,
    Preferences,
    Shortcuts,
    About,
}

struct DocBuffer {
    content: String,
    cursor_line: u32,
    cursor_col: usize,
    symbols: Vec<OutlineSymbol>,
}

impl DocBuffer {
    fn line_texts(&self) -> Vec<&str> {
        self.content.split('\n').collect()
    }

    fn clamp_cursor(&mut self) {
        let lines = self.line_texts();
        let clamped = self.cursor_line.clamp(1, lines.len().max(1) as u32);
        let len = lines
            .get((clamped - 1) as usize)
            .map_or(0, |l| l.chars().count());
        self.cursor_line = clamped;
        self.cursor_col = self.cursor_col.min(len);
    }

    fn cursor_byte_offset(&self) -> usize {
        let mut offset = 0;
        for (idx, line) in self.content.split('\n').enumerate() {
            if idx + 1 == self.cursor_line as usize {
                return offset
                    + line
                        .char_indices()
                        .nth(self.cursor_col)
                        .map_or(line.len(), |(byte, _)| byte);
            }
            offset += line.len() + 1;
        }
        offset
    }

    fn set_cursor_from_offset(&mut self, offset: usize) {
        let offset = offset.min(self.content.len());
        let before = &self.content[..offset];
        self.cursor_line = before.matches('\n').count() as u32 + 1;
        self.cursor_col = before
            .rsplit('\n')
            .next()
            .map_or(0, |last| last.chars().count());
    }

    fn insert_text(&mut self, text: &str) -> bool {
        if text.is_empty() {
            return false;
        }
        let offset = self.cursor_byte_offset();
        self.content.insert_str(offset, text);
        self.set_cursor_from_offset(offset + text.len());
        true
    }

    fn backspace(&mut self) -> bool {
        let offset = self.cursor_byte_offset();
        let Some(ch) = self.content[..offset].chars().last() else {
            return false;
        };
        let start = offset - ch.len_utf8();
        self.content.replace_range(start..offset, "");
        self.set_cursor_from_offset(start);
        true
    }

    fn delete_forward(&mut self) -> bool {
        let offset = self.cursor_byte_offset();
        let Some(ch) = self.content[offset..].chars().next() else {
            return false;
        };
        self.content
            .replace_range(offset..offset + ch.len_utf8(), "");
        true
    }

    fn move_left(&mut self) {
        if self.cursor_col > 0 {
            self.cursor_col -= 1;
        } else if self.cursor_line > 1 {
            self.cursor_line -= 1;
            self.cursor_col = usize::MAX;
            self.clamp_cursor();
        }
    }

    fn move_right(&mut self) {
        let lines = self.line_texts();
        let len = lines
            .get((self.cursor_line - 1) as usize)
            .map_or(0, |l| l.chars().count());
        if self.cursor_col < len {
            self.cursor_col += 1;
        } else if (self.cursor_line as usize) < lines.len() {
            self.cursor_line += 1;
            self.cursor_col = 0;
        }
    }

    fn move_up(&mut self) {
        if self.cursor_line > 1 {
            self.cursor_line -= 1;
            self.clamp_cursor();
        }
    }

    fn move_down(&mut self) {
        if (self.cursor_line as usize) < self.line_texts().len() {
            self.cursor_line += 1;
            self.clamp_cursor();
        }
    }

    fn move_home(&mut self) {
        self.cursor_col = 0;
    }

    fn move_end(&mut self) {
        self.cursor_col = self
            .line_texts()
            .get((self.cursor_line - 1) as usize)
            .map_or(0, |l| l.chars().count());
    }
}

struct TermSession {
    id: usize,
    cwd: PathBuf,
    log: String,
    pending: Option<Receiver<String>>,
}

pub struct Workspace {
    settings: AppSettings,
    tokens: Tokens,
    project_root: Option<PathBuf>,
    sidebar_visible: bool,
    sidebar_section: usize,
    tree_entries: Vec<TreeEntry>,
    folded_dirs: HashSet<PathBuf>,
    git: GitSnapshot,
    runner: Option<RunSpec>,
    plugins: PluginRegistry,
    tabs: TabModel,
    docs: HashMap<usize, DocBuffer>,
    terminal_visible: bool,
    sessions: Vec<TermSession>,
    active_session: usize,
    next_session: usize,
    term_input: String,
    palette_query: String,
    overlay: Overlay,
    tokens_dirty: bool,
    alt_held: bool,
    status_notice: Option<String>,
    focus_handle: FocusHandle,
    _snapshot_ipc: Option<gpui::UiSnapshotIpcHandle>,
}

impl Focusable for Workspace {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Workspace {
    pub fn new(
        window: &mut Window,
        settings: AppSettings,
        mode: LaunchMode,
        cx: &mut Context<Self>,
    ) -> Self {
        let _snapshot_ipc = match std::env::var("GPUI_UI_SNAPSHOT_SOCKET") {
            Ok(path) if !path.trim().is_empty() => {
                window.set_ui_snapshot_enabled(true);
                match window.start_ui_snapshot_socket(&path, cx) {
                    Ok(handle) => {
                        log::info!("UI snapshot socket listening on {path}");
                        Some(handle)
                    }
                    Err(err) => {
                        log::warn!("failed to start UI snapshot socket on {path}: {err}");
                        None
                    }
                }
            }
            Ok(_) => {
                log::warn!("GPUI_UI_SNAPSHOT_SOCKET is set but empty; ignoring");
                None
            }
            Err(_) => None,
        };
        let tokens = build_tokens(&settings, true);
        meniscus_ui::compositor::configure_window(window, &tokens, true);
        let simple_mode = matches!(mode, LaunchMode::Simple { .. });
        let initial_cwd = match &mode {
            LaunchMode::Complex { root: Some(dir) } => {
                std::fs::canonicalize(dir).unwrap_or_else(|_| dir.clone())
            }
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

        let mut ws = Self {
            sidebar_visible: !simple_mode && settings.sidebar_visible,
            sidebar_section: settings.sidebar_section,
            terminal_visible: settings.terminal_visible,
            settings,
            tokens,
            project_root: None,
            tree_entries: Vec::new(),
            folded_dirs: HashSet::new(),
            git: GitSnapshot::default(),
            runner: None,
            plugins: PluginRegistry::default(),
            tabs: TabModel::default(),
            docs: HashMap::new(),
            sessions: vec![TermSession {
                id: 1,
                cwd: initial_cwd,
                log: String::new(),
                pending: None,
            }],
            active_session: 1,
            next_session: 2,
            term_input: String::new(),
            palette_query: String::new(),
            overlay: Overlay::None,
            tokens_dirty: false,
            alt_held: false,
            status_notice: None,
            focus_handle: cx.focus_handle(),
            _snapshot_ipc,
        };

        match mode {
            LaunchMode::Simple { file } => {
                if file.is_file() {
                    ws.open_file(file);
                } else {
                    ws.new_untitled();
                }
            }
            LaunchMode::Complex { root: Some(dir) } => {
                ws.load_project(dir);
            }
            LaunchMode::Complex { root: None } => {}
        }

        ws
    }

    fn rebuild_tokens(&mut self) {
        self.tokens = build_tokens(&self.settings, true);
        // Applied in Render::render, where a `&mut Window` is available.
        self.tokens_dirty = true;
    }

    fn load_project(&mut self, dir: PathBuf) {
        let root = std::fs::canonicalize(&dir).unwrap_or(dir);
        self.tree_entries = scan_directory(&root);
        self.folded_dirs.clear();
        self.git = query_git(&root);
        self.runner = detect_runner(&root);
        if let Some(session) = self
            .sessions
            .iter_mut()
            .find(|s| s.id == self.active_session)
        {
            session.cwd = root.clone();
        }
        self.project_root = Some(root);
        self.status_notice = None;
    }

    fn open_file(&mut self, path: PathBuf) {
        if let Some(existing) = self.tabs.find_by_path(&path) {
            self.tabs.focus_entry(existing);
            return;
        }
        match read_document(&path) {
            Ok(loaded) => {
                let id = self.tabs.open_file(path, loaded.line_ending);
                let symbols = extract_symbols(&loaded.content);
                self.docs.insert(
                    id,
                    DocBuffer {
                        content: loaded.content,
                        cursor_line: 1,
                        cursor_col: 0,
                        symbols,
                    },
                );
                self.status_notice = None;
            }
            Err(err) => {
                self.status_notice = Some(err.to_string());
            }
        }
    }

    fn new_untitled(&mut self) {
        let id = self.tabs.new_untitled(self.settings.line_ending);
        self.docs.insert(
            id,
            DocBuffer {
                content: String::new(),
                cursor_line: 1,
                cursor_col: 0,
                symbols: Vec::new(),
            },
        );
    }

    fn save_active(&mut self) {
        let Some(id) = self.tabs.active_id() else {
            return;
        };
        let Some(path) = self.tabs.find(id).and_then(|e| e.path.clone()) else {
            self.status_notice = Some("Untitled file needs a path before saving".to_string());
            return;
        };
        self.write_doc(id, &path);
    }

    fn save_all(&mut self) {
        let targets: Vec<(usize, PathBuf)> = self
            .tabs
            .entries()
            .iter()
            .filter_map(|e| e.path.clone().map(|p| (e.id, p)))
            .collect();
        for (id, path) in targets {
            self.write_doc(id, &path);
        }
    }

    fn write_doc(&mut self, id: usize, path: &Path) {
        let Some(doc) = self.docs.get(&id) else {
            return;
        };
        let ending = self.tabs.find(id).map_or(LineEnding::Lf, |e| e.line_ending);
        match write_document(path, &doc.content, ending) {
            Ok(()) => {
                self.tabs.set_dirty(id, false);
                if let Some(root) = self.project_root.clone() {
                    self.git = query_git(&root);
                }
                self.status_notice = Some(format!("Saved {}", path.display()));
            }
            Err(err) => {
                self.status_notice = Some(err.to_string());
            }
        }
    }

    fn run_terminal_command(&mut self, raw: &str) {
        let cmd = raw.trim();
        if cmd.is_empty() {
            return;
        }
        let active = self.active_session;
        if cmd == "clear" {
            if let Some(s) = self.sessions.iter_mut().find(|s| s.id == active) {
                s.log.clear();
            }
            return;
        }
        let Some(cwd) = self
            .sessions
            .iter()
            .find(|s| s.id == active)
            .map(|s| s.cwd.clone())
        else {
            return;
        };
        if let Some(s) = self.sessions.iter_mut().find(|s| s.id == active) {
            s.log.push_str(&format!("$ {cmd}\n"));
            s.pending = Some(spawn_shell_command(cmd.to_string(), cwd));
        }
    }

    fn poll_terminal_output(&mut self) {
        for session in &mut self.sessions {
            let finished = if let Some(rx) = &session.pending {
                match rx.try_recv() {
                    Ok(text) => {
                        session.log.push_str(&text);
                        true
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => false,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => true,
                }
            } else {
                false
            };
            if finished {
                session.pending = None;
            }
        }
    }

    fn dispatch_menu(&mut self, cmd: MenuCommand) {
        self.overlay = Overlay::None;
        match cmd {
            MenuCommand::NewFile => self.new_untitled(),
            MenuCommand::OpenFile => self.overlay = Overlay::Palette,
            MenuCommand::OpenProject => {
                if let Ok(cwd) = std::env::current_dir() {
                    self.load_project(cwd);
                }
            }
            MenuCommand::SaveFile => self.save_active(),
            MenuCommand::SaveAll => self.save_all(),
            MenuCommand::CloseProject => {
                self.project_root = None;
                self.tree_entries.clear();
                self.folded_dirs.clear();
                self.git = GitSnapshot::default();
                self.runner = None;
            }
            MenuCommand::ReloadProject => {
                if let Some(root) = self.project_root.clone() {
                    self.load_project(root);
                }
            }
            MenuCommand::SplitEditor => self.tabs.toggle_split(),
            MenuCommand::CloseBothSplit => {
                let l = self.tabs.left;
                let r = self.tabs.right;
                if let Some(id) = l {
                    self.docs.remove(&id);
                }
                if let Some(id) = r {
                    self.docs.remove(&id);
                }
                self.tabs.close_both_split();
                self.alt_held = false;
            }
            MenuCommand::ToggleTerminal => {
                self.terminal_visible = !self.terminal_visible;
                self.settings.terminal_visible = self.terminal_visible;
                self.settings.save();
            }
            MenuCommand::NewShellSession => {
                self.terminal_visible = true;
                let cwd = self.project_root.clone().unwrap_or_else(|| {
                    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
                });
                let id = self.next_session;
                self.next_session += 1;
                self.sessions.push(TermSession {
                    id,
                    cwd,
                    log: String::new(),
                    pending: None,
                });
                self.active_session = id;
            }
            MenuCommand::Preferences => self.overlay = Overlay::Preferences,
            MenuCommand::Plugins => {
                self.sidebar_visible = true;
                self.sidebar_section = 2;
            }
            MenuCommand::Shortcuts => self.overlay = Overlay::Shortcuts,
            MenuCommand::About => self.overlay = Overlay::About,
            MenuCommand::TogglePowerSaver => {
                self.settings.power_saver = !self.settings.power_saver;
                self.settings.save();
                self.rebuild_tokens();
            }
            MenuCommand::ToggleHighContrast => {
                self.settings.high_contrast = !self.settings.high_contrast;
                self.settings.save();
                self.rebuild_tokens();
            }
        }
    }

    fn handle_key_down(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = event.keystroke.key.as_str();
        let mods = &event.keystroke.modifiers;

        if key == "alt" {
            self.alt_held = !self.alt_held;
            cx.notify();
            return;
        }
        if key == "escape" && (self.overlay != Overlay::None || self.alt_held) {
            self.overlay = Overlay::None;
            self.alt_held = false;
            cx.notify();
            return;
        }
        if mods.control {
            match key {
                "n" => self.new_untitled(),
                "p" | "o" => {
                    self.palette_query.clear();
                    self.overlay = Overlay::Palette;
                }
                "s" => self.save_active(),
                "w" => {
                    if let Some(id) = self.tabs.active_id() {
                        self.tabs.close_entry(id);
                        self.docs.remove(&id);
                    }
                }
                "b" => {
                    self.sidebar_visible = !self.sidebar_visible;
                    self.settings.sidebar_visible = self.sidebar_visible;
                    self.settings.save();
                }
                "`" => {
                    self.terminal_visible = !self.terminal_visible;
                    self.settings.terminal_visible = self.terminal_visible;
                    self.settings.save();
                }
                _ => return,
            }
            cx.notify();
            return;
        }

        if self.overlay == Overlay::Palette {
            if key == "backspace" {
                self.palette_query.pop();
                cx.notify();
            } else if key == "enter" {
                if let Some(first) = self.filtered_palette_files().into_iter().next() {
                    self.open_file(first);
                    self.overlay = Overlay::None;
                    cx.notify();
                }
            } else if let Some(ch) = &event.keystroke.key_char
                && !ch.is_empty()
            {
                self.palette_query.push_str(ch);
                cx.notify();
            }
            return;
        }

        if self.terminal_visible {
            if key == "backspace" {
                self.term_input.pop();
                cx.notify();
            } else if key == "enter" {
                let cmd = std::mem::take(&mut self.term_input);
                self.run_terminal_command(&cmd);
                cx.notify();
            } else if let Some(ch) = &event.keystroke.key_char
                && !ch.is_empty()
            {
                self.term_input.push_str(ch);
                cx.notify();
            }
            return;
        }

        // Editor typing: only with no overlay, and no ctrl/alt/platform
        // modifiers (handled above or reserved for shortcuts).
        if self.overlay != Overlay::None
            || mods.control
            || mods.alt
            || mods.platform
            || mods.function
        {
            return;
        }
        let Some(id) = self.tabs.active_id() else {
            return;
        };
        let Some(doc) = self.docs.get_mut(&id) else {
            return;
        };
        let mut edited = false;
        match key {
            "backspace" => edited = doc.backspace(),
            "delete" => edited = doc.delete_forward(),
            "enter" | "return" => edited = doc.insert_text("\n"),
            "tab" => edited = doc.insert_text("\t"),
            "left" => doc.move_left(),
            "right" => doc.move_right(),
            "up" => doc.move_up(),
            "down" => doc.move_down(),
            "home" => doc.move_home(),
            "end" => doc.move_end(),
            _ => {
                if let Some(ch) = &event.keystroke.key_char
                    && !ch.is_empty()
                {
                    edited = doc.insert_text(ch);
                }
            }
        }
        if edited {
            self.tabs.set_dirty(id, true);
        }
        cx.notify();
    }

    fn filtered_palette_files(&self) -> Vec<PathBuf> {
        let Some(root) = &self.project_root else {
            return Vec::new();
        };
        let files = collect_files(root);
        let query = self.palette_query.trim();
        if query.is_empty() {
            return files.into_iter().take(20).collect();
        }
        let mut matcher = Matcher::new(MatchConfig::DEFAULT.match_paths());
        let pattern = Pattern::parse(query, CaseMatching::Ignore, Normalization::Smart);
        let mut buf = Vec::new();
        let mut scored: Vec<(u32, PathBuf)> = files
            .into_iter()
            .filter_map(|p| {
                let rel = p.strip_prefix(root).unwrap_or(&p).to_string_lossy();
                buf.clear();
                let hay = Utf32Str::new(&rel, &mut buf);
                let score = pattern.score(hay, &mut matcher)?;
                Some((score, p))
            })
            .collect();
        scored.sort_by_key(|a| std::cmp::Reverse(a.0));
        scored.into_iter().take(20).map(|(_, p)| p).collect()
    }

    fn accent_ink(&self) -> Hsla {
        let c = self.tokens.accent_ink;
        rgb(pack_rgb(c.red, c.green, c.blue)).into()
    }

    fn ink_rgba(&self) -> gpui::Rgba {
        materials::to_rgba(self.tokens.colors.ink)
    }

    fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = self.tokens.clone();
        let title = self
            .project_root
            .as_deref()
            .and_then(Path::file_name)
            .and_then(|s| s.to_str())
            .unwrap_or("No project open")
            .to_string();
        let has_project = self.project_root.is_some();
        let bg = materials::bar_background(&tokens);

        let mut side = div()
            .w(px(248.0))
            .h_full()
            .flex()
            .flex_col()
            .p(px(10.0))
            .gap(px(6.0))
            .bg(bg)
            .border_r_1()
            .border_color(materials::bar_edge(&tokens));

        // Sidebar header
        let header = div()
            .h(px(38.0))
            .flex()
            .items_center()
            .justify_between()
            .child(button::icon_button(
                "side-hide",
                "Hide sidebar",
                sized_icon(IconName::PanelLeft, 15., self.ink_rgba()),
                None,
                true,
                &tokens,
                cx.listener(|this, _, _, cx| {
                    this.sidebar_visible = false;
                    this.settings.sidebar_visible = false;
                    this.settings.save();
                    cx.notify();
                }),
            ))
            .child(
                div()
                    .text_size(if has_project { px(14.0) } else { px(12.0) })
                    .font_weight(if has_project {
                        gpui::FontWeight::BOLD
                    } else {
                        gpui::FontWeight::MEDIUM
                    })
                    .text_color(if has_project {
                        materials::to_rgba(tokens.colors.ink)
                    } else {
                        materials::to_rgba(tokens.colors.ink_2)
                    })
                    .child(title),
            )
            .child(button::icon_button(
                "side-search",
                "Find file",
                sized_icon(IconName::Search, 15., self.ink_rgba()),
                None,
                true,
                &tokens,
                cx.listener(|this, _, _, cx| {
                    this.palette_query.clear();
                    this.overlay = Overlay::Palette;
                    cx.notify();
                }),
            ));
        side = side.child(header);

        // Section header
        let section_name = match self.sidebar_section {
            1 => "Outline",
            2 => "Plugins",
            _ => "Project files",
        };
        let sec_hdr = div()
            .px(px(6.0))
            .py(px(2.0))
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_size(px(12.0))
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(materials::to_rgba(tokens.colors.ink))
                    .child(section_name),
            )
            .child(button::icon_button(
                "side-new",
                "New file",
                sized_icon(IconName::Plus, 15., self.ink_rgba()),
                None,
                true,
                &tokens,
                cx.listener(|this, _, _, cx| {
                    this.new_untitled();
                    cx.notify();
                }),
            ));
        side = side.child(sec_hdr);

        // Scrollable list area
        let mut list = div()
            .id("sidebar-list")
            .flex_1()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .overflow_y_scroll();

        match self.sidebar_section {
            0 => {
                if !has_project {
                    list = list.child(div().pt(px(12.0)).child(pebble::button_with_style(
                        "open-project-side",
                        "Open project",
                        "Open project",
                        None,
                        true,
                        button::Tone::Accent.style(&tokens),
                        &tokens,
                        cx.listener(|this, _, _, cx| {
                            if let Ok(cwd) = std::env::current_dir() {
                                this.load_project(cwd);
                                cx.notify();
                            }
                        }),
                    )));
                } else {
                    let active_path = self
                        .tabs
                        .active_id()
                        .and_then(|id| self.tabs.find(id))
                        .and_then(|e| e.path.clone());
                    let mut hidden_prefix: Option<PathBuf> = None;

                    for (idx, entry) in self.tree_entries.iter().enumerate() {
                        if let Some(prefix) = &hidden_prefix {
                            if entry.path.starts_with(prefix) && entry.path != *prefix {
                                continue;
                            }
                            hidden_prefix = None;
                        }
                        if entry.is_dir && self.folded_dirs.contains(&entry.path) {
                            hidden_prefix = Some(entry.path.clone());
                        }
                        let is_selected = active_path.as_deref() == Some(entry.path.as_path());
                        let badge = self
                            .git
                            .statuses
                            .get(&entry.path)
                            .cloned()
                            .unwrap_or_default();
                        let path = entry.path.clone();
                        let is_dir = entry.is_dir;
                        let label = entry.name.clone();
                        let tree_icon = if is_dir {
                            if self.folded_dirs.contains(&entry.path) {
                                IconName::ChevronRight
                            } else {
                                IconName::ChevronDown
                            }
                        } else {
                            IconName::File
                        };
                        let indent_px = (entry.depth * 14) as f32;
                        let mut row_builder = row::Row::new(format!("tree-{idx}"), label)
                            .selected(is_selected)
                            .leading_icon(tree_icon)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if is_dir {
                                    if !this.folded_dirs.remove(&path) {
                                        this.folded_dirs.insert(path.clone());
                                    }
                                } else {
                                    this.open_file(path.clone());
                                }
                                cx.notify();
                            }));
                        if !badge.is_empty() {
                            row_builder = row_builder.trailing_hint(badge);
                        }
                        let row_el = div().pl(px(indent_px)).child(row_builder.build(&tokens));
                        list = list.child(row_el);
                    }
                }
            }
            1 => {
                let syms = self
                    .tabs
                    .active_id()
                    .and_then(|id| self.docs.get(&id))
                    .map(|d| d.symbols.clone())
                    .unwrap_or_default();
                if syms.is_empty() {
                    list = list.child(
                        div()
                            .px(px(8.0))
                            .text_size(px(12.0))
                            .text_color(rgb(0x46586a))
                            .child("No symbols in current file"),
                    );
                } else {
                    for (i, sym) in syms.into_iter().enumerate() {
                        let line = sym.line;
                        let label = format!("{}  {}", sym.kind, sym.name);
                        list = list.child(
                            row::Row::new(format!("sym-{i}"), label)
                                .trailing_hint(line.to_string())
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(id) = this.tabs.active_id()
                                        && let Some(doc) = this.docs.get_mut(&id)
                                    {
                                        doc.cursor_line = line;
                                    }
                                    cx.notify();
                                }))
                                .build(&tokens),
                        );
                    }
                }
            }
            _ => {
                let plugins = self.plugins.all().to_vec();
                for plugin in plugins {
                    let pid = plugin.id;
                    list = list.child(
                        toggle::row(
                            format!("plugin-{pid}"),
                            plugin.name,
                            plugin.enabled,
                            &tokens,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let next = !this
                                .plugins
                                .all()
                                .iter()
                                .find(|p| p.id == pid)
                                .is_some_and(|p| p.enabled);
                            this.plugins.set_enabled(pid, next);
                            cx.notify();
                        })),
                    );
                }
            }
        }

        side = side.child(list);

        // Footer meta
        let active_plugins = self.plugins.active_count();
        let mut meta = div().px(px(6.0)).flex().flex_col().gap(px(2.0)).child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .text_size(px(12.0))
                .text_color(rgb(0x46586a))
                .child(
                    div()
                        .w(px(7.0))
                        .h(px(7.0))
                        .rounded_full()
                        .bg(self.accent_ink()),
                )
                .child(format!(
                    "{active_plugins} plugin{} active",
                    if active_plugins == 1 { "" } else { "s" }
                )),
        );
        if let Some(root) = &self.project_root {
            meta = meta.child(
                div()
                    .text_size(px(11.0))
                    .text_color(rgb(0x46586a))
                    .child(root.display().to_string()),
            );
        }
        side = side.child(meta);

        // Segmented Files / Outline / Plugins switcher
        let mut seg = controls::segmented("sidebar-sections", &tokens);
        for (idx, label) in ["Files", "Outline", "Plugins"].into_iter().enumerate() {
            let selected = self.sidebar_section == idx;
            seg = seg.with_choice(
                format!("seg-{idx}"),
                label,
                selected,
                cx.listener(move |this, _, _, cx| {
                    this.sidebar_section = idx;
                    this.settings.sidebar_section = idx;
                    this.settings.save();
                    cx.notify();
                }),
            );
        }
        side.child(seg.finish())
    }

    fn render_tab_folder(&self, window: &Window, cx: &mut Context<Self>) -> gpui::AnyElement {
        let tokens = self.tokens.clone();
        let style = TabStyle::from_tokens(&tokens);
        let mut groups: Vec<GroupedTabEntry> = Vec::new();
        let mut active_group: usize = 0;
        let mut active_pane: usize = 0;
        let mut split_drawn = false;
        let make_pane = |id: usize,
                         label: String,
                         close_label: String,
                         alt_held: bool,
                         is_split: bool,
                         cx: &mut Context<Self>|
         -> GroupedTabPane {
            let on_select = Box::new(cx.listener(move |this, _, _, cx| {
                this.tabs.focus_entry(id);
                cx.notify();
            }));
            let on_close = Box::new(cx.listener(move |this, _, _, cx| {
                if is_split && (alt_held || this.alt_held) {
                    this.dispatch_menu(MenuCommand::CloseBothSplit);
                } else {
                    this.tabs.close_entry(id);
                    this.docs.remove(&id);
                }
                cx.notify();
            }));
            GroupedTabPane {
                id: SharedString::from(format!("pane-{id}")),
                label: SharedString::from(label),
                icon: Some(IconName::File),
                leading: None,
                status: None,
                accessory: None,
                middle_click_close: true,
                on_select,
                on_close: Some(on_close),
                close_label: SharedString::from(close_label),
            }
        };

        for doc_entry in self.tabs.entries() {
            if self.tabs.split && self.tabs.is_split_pair(doc_entry.id) {
                if split_drawn {
                    continue;
                }
                split_drawn = true;
                active_group = groups.len();
                let mut panes = Vec::new();
                active_pane = active_pane_for_split(
                    self.tabs
                        .left
                        .is_some_and(|id| self.tabs.find(id).is_some()),
                    self.tabs.active_side,
                );
                for maybe_id in [self.tabs.left, self.tabs.right].into_iter() {
                    if let Some(id) = maybe_id
                        && let Some(item) = self.tabs.find(id)
                    {
                        let dirty = if item.dirty { " •" } else { "" };
                        let label = format!("{}{dirty}", item.title);
                        let close_label = if self.alt_held {
                            "Close both split files".to_string()
                        } else {
                            format!("Close {}", item.title)
                        };
                        let alt_held = self.alt_held;
                        panes.push(make_pane(id, label, close_label, alt_held, true, cx));
                    }
                }
                groups.push(GroupedTabEntry {
                    id: SharedString::from("split-tab-group"),
                    panes,
                    on_close_group: Some(Box::new(cx.listener(|this, _, _, cx| {
                        this.dispatch_menu(MenuCommand::CloseBothSplit);
                        cx.notify();
                    }))),
                    close_group_label: SharedString::from("Close both split files"),
                });
            } else {
                let id = doc_entry.id;
                if self.tabs.active_id() == Some(id) {
                    active_group = groups.len();
                    active_pane = 0;
                }
                let dirty = if doc_entry.dirty { " •" } else { "" };
                let label = format!("{}{dirty}", doc_entry.title);
                let pane = make_pane(
                    id,
                    label,
                    format!("Close {}", doc_entry.title),
                    self.alt_held,
                    false,
                    cx,
                );
                groups.push(GroupedTabEntry {
                    id: SharedString::from(format!("tab-{id}")),
                    panes: vec![pane],
                    on_close_group: None,
                    close_group_label: SharedString::from(""),
                });
            }
        }

        let entity = cx.entity();
        let on_reorder = move |dragged: &SharedString,
                               target: &SharedString,
                               _window: &mut Window,
                               cx: &mut gpui::App| {
            let (Some(dragged), Some(target)) = (parse_tab_id(dragged), parse_tab_id(target))
            else {
                return;
            };
            entity.update(cx, |this, cx| {
                this.tabs.move_before(dragged, target);
                cx.notify();
            });
        };
        let entity = cx.entity();
        let on_cycle = move |forward: bool, _window: &mut Window, cx: &mut gpui::App| {
            entity.update(cx, |this, cx| {
                this.tabs.cycle(forward);
                cx.notify();
            });
        };

        let mut trailing =
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .pb(px(4.0))
                .child(button::icon_button(
                    "tab-new-btn",
                    "New tab",
                    sized_icon(IconName::Plus, 15., self.ink_rgba()),
                    None,
                    true,
                    &tokens,
                    cx.listener(|this, _, _, cx| {
                        this.new_untitled();
                        cx.notify();
                    }),
                ));
        if !self.sidebar_visible {
            trailing = trailing.child(button::icon_button(
                "side-show-top",
                "Show sidebar",
                sized_icon(IconName::PanelLeft, 15., self.ink_rgba()),
                None,
                true,
                &tokens,
                cx.listener(|this, _, _, cx| {
                    this.sidebar_visible = true;
                    this.settings.sidebar_visible = true;
                    this.settings.save();
                    cx.notify();
                }),
            ));
        }
        trailing = trailing
            .child(button::button(
                "run-btn",
                "Run project",
                div()
                    .flex()
                    .items_center()
                    .gap(px(5.0))
                    .child(sized_icon(IconName::Play, 15., self.ink_rgba()))
                    .child("Run"),
                None,
                self.runner.is_some(),
                &tokens,
                cx.listener(|this, _, _, cx| {
                    if let Some(spec) = this.runner.clone() {
                        this.terminal_visible = true;
                        this.run_terminal_command(spec.command);
                        cx.notify();
                    }
                }),
            ))
            .child(button::icon_button(
                "split-btn",
                "Split editor",
                sized_icon(IconName::Columns2, 15., self.ink_rgba()),
                Some(self.tabs.split),
                true,
                &tokens,
                cx.listener(|this, _, _, cx| {
                    this.tabs.toggle_split();
                    cx.notify();
                }),
            ))
            .child(button::icon_button(
                "menu-btn",
                "Menu",
                sized_icon(IconName::Menu, 15., self.ink_rgba()),
                Some(self.overlay == Overlay::Menu),
                true,
                &tokens,
                cx.listener(|this, _, _, cx| {
                    this.overlay = if this.overlay == Overlay::Menu {
                        Overlay::None
                    } else {
                        Overlay::Menu
                    };
                    cx.notify();
                }),
            ));

        let panel_content = self.render_paper_body(cx).into_any_element();
        let strip = GroupedTabStrip::new("rcode-tab-folder", "Editor tabs", groups, style)
            .active(active_group, active_pane)
            .with_trailing(trailing)
            .with_reorder(on_reorder)
            .with_cycle(on_cycle);
        grouped_tabs_folder(
            strip,
            panel_content,
            |_event, window, _cx| window.start_window_move(),
            &tokens,
            window,
            cx,
        )
        .into_any_element()
    }

    fn render_editor_pane(
        &self,
        doc_id: Option<usize>,
        side: PaneSide,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let tokens = self.tokens.clone();
        let Some(id) = doc_id else {
            let has_project = self.project_root.is_some();
            return div()
                .flex_1()
                .h_full()
                .bg(materials::to_rgba(tokens.colors.paper_empty))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(10.0))
                .child(
                    div()
                        .text_size(px(18.0))
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(materials::to_rgba(tokens.colors.ink))
                        .child("No file selected"),
                )
                .child(
                    div()
                        .text_size(px(13.0))
                        .text_color(materials::to_rgba(tokens.colors.ink_2))
                        .child(if has_project {
                            "Open a file or create one in this pane."
                        } else {
                            "Open a project folder or start a new file."
                        }),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(8.0))
                        .pt(px(6.0))
                        .child(pebble::button_with_style(
                            SharedString::from(format!("blank-primary-{side:?}")),
                            if has_project {
                                "Open file"
                            } else {
                                "Open project"
                            },
                            if has_project {
                                "Open file"
                            } else {
                                "Open project"
                            },
                            None,
                            true,
                            button::Tone::Accent.style(&tokens),
                            &tokens,
                            cx.listener(move |this, _, _, cx| {
                                this.tabs.active_side = side;
                                if has_project {
                                    this.overlay = Overlay::Palette;
                                } else if let Ok(cwd) = std::env::current_dir() {
                                    this.load_project(cwd);
                                }
                                cx.notify();
                            }),
                        ))
                        .child(pebble::button_with_style(
                            SharedString::from(format!("blank-new-{side:?}")),
                            "New file",
                            "New file",
                            None,
                            true,
                            pebble::Style::rounded(),
                            &tokens,
                            cx.listener(move |this, _, _, cx| {
                                this.tabs.active_side = side;
                                this.new_untitled();
                                cx.notify();
                            }),
                        )),
                )
                .into_any_element();
        };

        let Some(doc) = self.docs.get(&id) else {
            return div().flex_1().into_any_element();
        };

        let show_nums = self.settings.show_line_numbers;
        let cursor_line = doc.cursor_line;
        let mut code_col = div()
            .id(SharedString::from(format!("editor-scroll-{id}")))
            .flex_1()
            .h_full()
            .py(px(10.0))
            .overflow_y_scroll()
            .overflow_x_scroll()
            .flex()
            .flex_col();

        for (idx, line) in doc.content.lines().enumerate() {
            let line_no = idx as u32 + 1;
            let is_cur = line_no == cursor_line;
            let spans = tokenize_line(line);
            let mut row_el = div()
                .id(SharedString::from(format!("line-{id}-{line_no}")))
                .px(px(14.0))
                .flex()
                .items_center()
                .h(px(21.5))
                .bg(if is_cur {
                    rgba(0xd4e3f644)
                } else {
                    rgba(0x00000000)
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.tabs.active_side = side;
                    if let Some(d) = this.docs.get_mut(&id) {
                        d.cursor_line = line_no;
                    }
                    cx.notify();
                }));

            if show_nums {
                row_el = row_el.child(
                    div()
                        .w(px(40.0))
                        .pr(px(14.0))
                        .text_size(px(12.5))
                        .text_color(rgb(0x84898b))
                        .child(line_no.to_string()),
                );
            }

            for span in spans {
                let color = match span.kind {
                    TokenKind::Keyword => rgb(0x843e9a),
                    TokenKind::StringLit => rgb(0x237641),
                    TokenKind::Comment => rgb(0x67767a),
                    TokenKind::TypeName => rgb(0x1a5fb4),
                    TokenKind::Plain => rgb(0x2e3436),
                };
                row_el = row_el.child(div().text_size(px(12.5)).text_color(color).child(span.text));
            }

            code_col = code_col.child(row_el);
        }

        code_col.into_any_element()
    }

    fn render_paper_body(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let active = self.tabs.active_id().and_then(|id| self.tabs.find(id));
        let crumb_text = match (&self.project_root, active.and_then(|e| e.path.as_deref())) {
            (Some(root), Some(path)) => path
                .strip_prefix(root)
                .unwrap_or(path)
                .display()
                .to_string()
                .replace('/', "  ›  "),
            (None, Some(path)) => path.display().to_string(),
            _ => active.map_or_else(|| "No file selected".to_string(), |e| e.title.clone()),
        };
        let symbol = active.and_then(|e| {
            let doc = self.docs.get(&e.id)?;
            active_symbol_for_line(&doc.symbols, doc.cursor_line).map(|s| s.name.clone())
        });

        let mut crumb = div()
            .px(px(16.0))
            .py(px(9.0))
            .border_b_1()
            .border_color(rgba(0x1d324616))
            .flex()
            .items_center()
            .gap(px(8.0))
            .text_size(px(12.0))
            .text_color(rgb(0x59636c))
            .child(crumb_text);
        if let Some(sym) = symbol {
            crumb = crumb.child(
                div()
                    .px(px(7.0))
                    .py(px(2.0))
                    .rounded(px(7.0))
                    .bg(rgba(0x8753ab16))
                    .text_color(rgb(0x774793))
                    .font_weight(gpui::FontWeight::BOLD)
                    .child(sym),
            );
        }

        let mut panes = div().flex_1().flex().min_h(px(0.0));
        panes = panes.child(self.render_editor_pane(self.tabs.left, PaneSide::Left, cx));
        if self.tabs.split {
            panes = panes.child(div().w(px(2.0)).h_full().bg(rgb(0xeae8e2)));
            panes = panes.child(self.render_editor_pane(self.tabs.right, PaneSide::Right, cx));
        }

        div()
            .flex_1()
            .min_h(px(0.0))
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(crumb)
            .child(panes)
    }

    fn render_terminal(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = self.tokens.clone();
        let session = self
            .sessions
            .iter()
            .find(|s| s.id == self.active_session)
            .or_else(|| self.sessions.first());
        let (sid, cwd, log) = session.map_or((1, String::from("~"), String::new()), |s| {
            (s.id, s.cwd.display().to_string(), s.log.clone())
        });

        let header = div()
            .h(px(34.0))
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(
                div()
                    .text_size(px(12.0))
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(materials::to_rgba(tokens.colors.ink))
                    .child("Terminal"),
            )
            .child(pebble::button_with_style(
                "term-session",
                "Switch terminal session",
                format!("bash {sid}"),
                None,
                true,
                pebble::Style::rounded(),
                &tokens,
                cx.listener(|this, _, _, cx| {
                    if this.sessions.len() > 1 {
                        let idx = this
                            .sessions
                            .iter()
                            .position(|s| s.id == this.active_session)
                            .unwrap_or(0);
                        this.active_session = this.sessions[(idx + 1) % this.sessions.len()].id;
                        cx.notify();
                    }
                }),
            ))
            .child(
                div()
                    .flex_1()
                    .text_size(px(12.0))
                    .text_color(rgb(0x46586a))
                    .child(cwd),
            )
            .child(button::icon_button(
                "term-add",
                "New shell session",
                sized_icon(IconName::Plus, 15., self.ink_rgba()),
                None,
                true,
                &tokens,
                cx.listener(|this, _, _, cx| {
                    this.dispatch_menu(MenuCommand::NewShellSession);
                    cx.notify();
                }),
            ))
            .child(button::icon_button(
                "term-close",
                "Hide terminal",
                sized_icon(IconName::X, 15., self.ink_rgba()),
                None,
                true,
                &tokens,
                cx.listener(|this, _, _, cx| {
                    this.terminal_visible = false;
                    this.settings.terminal_visible = false;
                    this.settings.save();
                    cx.notify();
                }),
            ));

        let screen = div()
            .id("term-screen")
            .flex_1()
            .bg(rgb(0x242424))
            .text_color(rgb(0xe4e4e0))
            .rounded(px(tokens.radii.container))
            .p(px(14.0))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(div().text_size(px(13.0)).child(log))
            .child(
                div()
                    .flex()
                    .gap(px(6.0))
                    .text_size(px(13.0))
                    .child(
                        div()
                            .text_color(rgb(0x98d99b))
                            .font_weight(gpui::FontWeight::BOLD)
                            .child("rcode"),
                    )
                    .child(div().text_color(rgb(0x9ac8ff)).child("$"))
                    .child(div().child(self.term_input.clone())),
            );

        div()
            .h(px(220.0))
            .pt(px(6.0))
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(header)
            .child(screen)
    }

    fn render_status_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = self.tokens.clone();
        let active = self.tabs.active_id().and_then(|id| self.tabs.find(id));
        let ending = active.map_or(self.settings.line_ending, |e| e.line_ending);
        let lang = language_name(active.and_then(|e| e.path.as_deref()));
        let line_no = active
            .and_then(|e| self.docs.get(&e.id))
            .map_or(1, |d| d.cursor_line);
        let indent = if self.settings.insert_spaces {
            "Spaces"
        } else {
            "Tabs"
        };

        let (bar_ink, bar_ink_2) = materials::bar_inks(&tokens);
        let mut left = div()
            .flex_1()
            .flex()
            .items_center()
            .gap(px(8.0))
            .font_features(materials::tabular_numbers());
        if let Some(branch) = &self.git.branch {
            left = left.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .text_size(px(12.0))
                    .text_color(bar_ink_2)
                    .child(sized_icon(IconName::GitBranch, 15., bar_ink_2))
                    .child(branch.clone()),
            );
        }
        left = left.child(button::icon_button(
            "status-term",
            "Toggle terminal",
            sized_icon(IconName::Terminal, 15., bar_ink),
            Some(self.terminal_visible),
            true,
            &tokens,
            cx.listener(|this, _, _, cx| {
                this.terminal_visible = !this.terminal_visible;
                this.settings.terminal_visible = this.terminal_visible;
                this.settings.save();
                cx.notify();
            }),
        ));
        if let Some(msg) = &self.status_notice {
            left = left.child(
                div()
                    .text_size(px(12.0))
                    .text_color(self.accent_ink())
                    .child(msg.clone()),
            );
        }

        let right = div()
            .flex()
            .items_center()
            .gap(px(10.0))
            .text_size(px(12.0))
            .text_color(bar_ink_2)
            .font_features(materials::tabular_numbers())
            .child(format!("Ln {line_no}, Col 1"))
            .child(format!("{indent}: {}", self.settings.tab_width))
            .child("UTF-8")
            .child(pebble::button_with_style(
                "status-ending",
                "Line endings",
                ending.as_str(),
                Some(self.overlay == Overlay::LineEndings),
                true,
                pebble::Style::rounded(),
                &tokens,
                cx.listener(|this, _, _, cx| {
                    this.overlay = if this.overlay == Overlay::LineEndings {
                        Overlay::None
                    } else {
                        Overlay::LineEndings
                    };
                    cx.notify();
                }),
            ))
            .child(lang);

        div()
            .h(px(38.0))
            .flex()
            .items_center()
            .justify_between()
            .border_t_1()
            .border_color(materials::bar_edge(&tokens))
            .child(left)
            .child(right)
    }

    fn render_overlay(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        let inner = self.render_overlay_inner(cx)?;
        Some(
            div()
                .absolute()
                .inset_0()
                .child(
                    div()
                        .id("overlay-backdrop")
                        .absolute()
                        .inset_0()
                        .bg(rgba(0x00000040))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.overlay = Overlay::None;
                            cx.notify();
                        })),
                )
                .child(inner)
                .into_any_element(),
        )
    }

    fn render_overlay_inner(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        let tokens = self.tokens.clone();
        match self.overlay {
            Overlay::None => None,
            Overlay::Menu => {
                let specs = menu_specs(self.project_root.is_some(), self.tabs.split, self.alt_held);
                let mut items = Vec::new();
                for (idx, spec) in specs.into_iter().enumerate() {
                    if spec.group_break {
                        items.push(SimpleMenuItem::separator());
                    }
                    let cmd = spec.cmd;
                    let mut item = SimpleMenuItem::action(format!("menu-{idx}"), spec.label)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.dispatch_menu(cmd);
                            cx.notify();
                        }));
                    if !spec.shortcut.is_empty() {
                        item = item.shortcut(spec.shortcut);
                    }
                    items.push(item);
                }
                Some(
                    div()
                        .absolute()
                        .top(px(52.0))
                        .right(px(12.0))
                        .child(simple_menu_panel("rcode-menu", items, &tokens))
                        .into_any_element(),
                )
            }
            Overlay::LineEndings => {
                let mut items = Vec::new();
                for ending in [LineEnding::Lf, LineEnding::Crlf, LineEnding::Cr] {
                    items.push(
                        SimpleMenuItem::action(format!("lf-{}", ending.as_str()), ending.as_str())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(id) = this.tabs.active_id() {
                                    this.tabs.set_line_ending(id, ending);
                                    this.tabs.set_dirty(id, true);
                                }
                                this.overlay = Overlay::None;
                                cx.notify();
                            })),
                    );
                }
                Some(
                    div()
                        .absolute()
                        .bottom(px(40.0))
                        .right(px(70.0))
                        .child(simple_menu_panel("rcode-line-endings", items, &tokens))
                        .into_any_element(),
                )
            }
            Overlay::Palette => {
                let matches = self.filtered_palette_files();
                let mut content = materials::paper_card(&tokens)
                    .w(px(480.0))
                    .p(px(12.0))
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .px(px(10.0))
                            .py(px(8.0))
                            .rounded(px(tokens.radii.container))
                            .text_size(px(13.0))
                            .child(if self.palette_query.is_empty() {
                                "Type to find a file…".to_string()
                            } else {
                                self.palette_query.clone()
                            }),
                    );
                for (i, path) in matches.into_iter().enumerate() {
                    let rel = self
                        .project_root
                        .as_deref()
                        .and_then(|r| path.strip_prefix(r).ok())
                        .unwrap_or(&path)
                        .display()
                        .to_string();
                    content = content.child(
                        row::Row::new(format!("pal-{i}"), rel)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.open_file(path.clone());
                                this.overlay = Overlay::None;
                                cx.notify();
                            }))
                            .build(&tokens),
                    );
                }
                Some(
                    div()
                        .absolute()
                        .top(px(72.0))
                        .left(px(0.0))
                        .right(px(0.0))
                        .flex()
                        .justify_center()
                        .child(content)
                        .into_any_element(),
                )
            }
            Overlay::Preferences => {
                let mut swatches = div().flex().flex_wrap().gap(px(6.0));
                for preset in PRESETS {
                    let hex = preset.hex;
                    let is_sel = self.settings.accent_color.eq_ignore_ascii_case(hex)
                        && self.settings.accent_mode == "manual";
                    let rgb_val = Rgb::from_hex(hex).map_or(0x3584e4, |c| pack_rgb(c.r, c.g, c.b));
                    swatches = swatches.child(pebble::button_with_style(
                        format!("swatch-{}", preset.name),
                        preset.name,
                        div()
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .child(div().w(px(10.0)).h(px(10.0)).rounded_full().bg(rgb(rgb_val)))
                            .child(preset.name),
                        Some(is_sel),
                        true,
                        pebble::Style::rounded(),
                        &tokens,
                        cx.listener(move |this, _, _, cx| {
                            this.settings.accent_mode = "manual".to_string();
                            this.settings.accent_color = hex.to_string();
                            this.settings.save();
                            this.rebuild_tokens();
                            cx.notify();
                        }),
                    ));
                }
                let panel = panel::frost_panel(
                    "rcode-preferences",
                    1.0,
                    div()
                        .w(px(480.0))
                        .p(px(16.0))
                        .flex()
                        .flex_col()
                        .gap(px(10.0))
                        .child(
                            div()
                                .flex()
                                .justify_between()
                                .items_center()
                                .child(
                                    div()
                                        .text_size(px(16.0))
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .child("Preferences"),
                                )
                                .child(button::icon_button(
                                    "prefs-close",
                                    "Close preferences",
                                    sized_icon(IconName::X, 15., self.ink_rgba()),
                                    None,
                                    true,
                                    &tokens,
                                    cx.listener(|this, _, _, cx| {
                                        this.overlay = Overlay::None;
                                        cx.notify();
                                    }),
                                )),
                        )
                        .child(div().text_size(px(12.0)).child("Accent presets"))
                        .child(swatches)
                        .child(
                            div()
                                .flex()
                                .gap(px(6.0))
                                .child(pebble::button_with_style(
                                    "pref-theme-sync",
                                    "Use rshell theme accent",
                                    "Theme / rshell",
                                    Some(self.settings.accent_mode == "theme"),
                                    true,
                                    pebble::Style::rounded(),
                                    &tokens,
                                    cx.listener(|this, _, _, cx| {
                                        this.settings.accent_mode = "theme".to_string();
                                        this.settings.save();
                                        this.rebuild_tokens();
                                        cx.notify();
                                    }),
                                ))
                                .child(toggle::row(
                                    "pref-power-saver",
                                    "Power saver",
                                    self.settings.power_saver,
                                    &tokens,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.settings.power_saver = !this.settings.power_saver;
                                    this.settings.save();
                                    this.rebuild_tokens();
                                    cx.notify();
                                })))
                                .child(toggle::row(
                                    "pref-hc",
                                    "High contrast",
                                    self.settings.high_contrast,
                                    &tokens,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.settings.high_contrast = !this.settings.high_contrast;
                                    this.settings.save();
                                    this.rebuild_tokens();
                                    cx.notify();
                                }))),
                        )
                        .child(
                            div()
                                .text_size(px(12.0))
                                .font_features(materials::tabular_numbers())
                                .child(format!(
                                    "Snippets loaded: {} · Conflicts: {} · Warnings: {}",
                                    self.settings.snippets.values.len(),
                                    self.settings.snippets.conflicts.len(),
                                    self.settings.snippets.warnings.len(),
                                )),
                        ),
                    &tokens,
                );
                Some(
                    div()
                        .absolute()
                        .top(px(80.0))
                        .left(px(0.0))
                        .right(px(0.0))
                        .flex()
                        .justify_center()
                        .child(panel)
                        .into_any_element(),
                )
            }
            Overlay::Shortcuts => Some(
                div()
                    .absolute()
                    .top(px(90.0))
                    .left(px(0.0))
                    .right(px(0.0))
                    .flex()
                    .justify_center()
                    .child(
                        materials::paper_card(&tokens)
                            .w(px(360.0))
                            .p(px(16.0))
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .text_size(px(13.0))
                            .child(
                                div()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .child("Keyboard shortcuts"),
                            )
                            .child("Ctrl+N  New file")
                            .child("Ctrl+P / Ctrl+O  Find file")
                            .child("Ctrl+S  Save active file")
                            .child("Ctrl+W  Close active tab")
                            .child("Ctrl+B  Toggle sidebar")
                            .child("Ctrl+`  Toggle terminal")
                            .child("Alt  Swap menu / close both split")
                            .child("Esc  Dismiss overlay"),
                    )
                    .into_any_element(),
            ),
            Overlay::About => Some(
                div()
                    .absolute()
                    .top(px(110.0))
                    .left(px(0.0))
                    .right(px(0.0))
                    .flex()
                    .justify_center()
                    .child(
                        materials::paper_card(&tokens)
                            .w(px(340.0))
                            .p(px(16.0))
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .text_size(px(13.0))
                            .child(
                                div()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .child("rcodE · Meniscus + GPUI"),
                            )
                            .child("Native Linux code editor in the R-suite family (rshell, rterm, rcodE)."),
                    )
                    .into_any_element(),
            ),
        }
    }
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.poll_terminal_output();
        if self.tokens_dirty {
            self.tokens_dirty = false;
            meniscus_ui::compositor::configure_window(window, &self.tokens, true);
        }
        let tokens = self.tokens.clone();

        let mut main_col = div()
            .flex_1()
            .min_w(px(0.0))
            .h_full()
            .px(px(11.0))
            .pt(px(8.0))
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h(px(0.0))
                    .w_full()
                    .child(self.render_tab_folder(window, cx)),
            );

        if self.terminal_visible {
            main_col = main_col.child(self.render_terminal(cx));
        }
        main_col = main_col.child(self.render_status_bar(cx));

        let mut body = div()
            .id("rcode-body")
            .flex()
            .size_full()
            .text_color(self.ink_rgba());
        if self.sidebar_visible {
            body = body.child(self.render_sidebar(cx));
        }
        body = body.child(main_col);

        let mut root = div()
            .id("rcode-root")
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::handle_key_down))
            .relative()
            .size_full();
        let mut content = div().relative().size_full().child(body);
        if let Some(overlay) = self.render_overlay(cx) {
            content = content.child(meniscus_ui::compositor::overlay_layer(window, overlay));
        }
        root = root.child(panel::window_shell("rcode-window", content, &tokens));
        root
    }
}

/// Index of the active pane among the panes that will be drawn, in
/// left-then-right order. The reorder callback receives group ids
/// (`tab-<id>` for single tabs, `split-tab-group` for a split), so
/// `parse_tab_id` accepts only the single-tab form; a split group has
/// no single id to move.
fn active_pane_for_split(has_left: bool, active_side: PaneSide) -> usize {
    match active_side {
        PaneSide::Left => 0,
        PaneSide::Right => usize::from(has_left),
    }
}

fn parse_tab_id(id: &SharedString) -> Option<usize> {
    // Group ids are `tab-<id>`; pane ids (`pane-<id>`) identify the
    // same entry, so accept both. `split-tab-group` has no id.
    let suffix = id
        .strip_prefix("tab-")
        .or_else(|| id.strip_prefix("pane-"))?;
    suffix.parse().ok()
}

fn pack_rgb(r: u8, g: u8, b: u8) -> u32 {
    (u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn active_pane_tracks_active_side() {
        assert_eq!(active_pane_for_split(true, PaneSide::Left), 0);
        assert_eq!(active_pane_for_split(true, PaneSide::Right), 1);
        // A missing left pane shifts the right pane to index 0.
        assert_eq!(active_pane_for_split(false, PaneSide::Right), 0);
    }

    fn test_doc(content: &str) -> DocBuffer {
        DocBuffer {
            content: content.to_string(),
            cursor_line: 1,
            cursor_col: 0,
            symbols: Vec::new(),
        }
    }

    #[test]
    fn doc_insert_backspace_delete_and_newline() {
        let mut doc = test_doc("hello");
        assert!(doc.insert_text("X"));
        assert_eq!(doc.content, "Xhello");
        doc.move_end();
        assert_eq!(doc.cursor_col, 6);
        assert!(doc.insert_text("\nworld"));
        assert_eq!(doc.content, "Xhello\nworld");
        assert_eq!((doc.cursor_line, doc.cursor_col), (2, 5));
        assert!(doc.backspace());
        assert_eq!(doc.content, "Xhello\nworl");
        assert!(!doc.delete_forward());
        assert_eq!(doc.content, "Xhello\nworl");
        doc.move_home();
        assert!(doc.delete_forward());
        assert_eq!(doc.content, "Xhello\norl");
    }

    #[test]
    fn doc_arrows_cross_lines_and_clamp() {
        let mut doc = test_doc("ab\nc");
        doc.move_right();
        doc.move_right();
        doc.move_right();
        assert_eq!((doc.cursor_line, doc.cursor_col), (2, 0));
        doc.move_down();
        assert_eq!((doc.cursor_line, doc.cursor_col), (2, 0));
        doc.move_up();
        assert_eq!((doc.cursor_line, doc.cursor_col), (1, 0));
        doc.move_left();
        assert_eq!((doc.cursor_line, doc.cursor_col), (1, 0));
    }

    #[test]
    fn parse_tab_id_accepts_group_and_pane_ids() {
        assert_eq!(parse_tab_id(&SharedString::from("tab-42")), Some(42));
        assert_eq!(parse_tab_id(&SharedString::from("pane-42")), Some(42));
        assert_eq!(parse_tab_id(&SharedString::from("split-tab-group")), None);
        assert_eq!(parse_tab_id(&SharedString::from("tab-")), None);
        assert_eq!(parse_tab_id(&SharedString::from("other-1")), None);
    }
}
