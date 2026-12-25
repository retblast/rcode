use std::cell::RefCell;
use std::path::PathBuf;
use std::process::Stdio;
use std::rc::Rc;

use glib::clone;
use gtk::prelude::*;
use gtk4 as gtk;

struct TermSession {
    id: usize,
    cwd: PathBuf,
    history: Vec<String>,
    log: String,
}

#[derive(Clone)]
pub struct TerminalPane {
    pub container: gtk::Box,
    sessions: Rc<RefCell<Vec<TermSession>>>,
    active_id: Rc<RefCell<usize>>,
    next_id: Rc<RefCell<usize>>,
    session_btn: gtk::Button,
    cwd_label: gtk::Label,
    output_buffer: gtk::TextBuffer,
    output_view: gtk::TextView,
    prompt_cwd: gtk::Label,
    entry: gtk::Entry,
}

impl TerminalPane {
    pub fn new(initial_cwd: PathBuf, on_close: impl Fn() + 'static) -> Self {
        let container = gtk::Box::new(gtk::Orientation::Vertical, 4);
        container.set_vexpand(false);
        container.set_height_request(230);

        let header = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        header.add_css_class("rcode-term-header");

        let title = gtk::Label::new(Some("Terminal"));
        title.add_css_class("rcode-term-title");
        header.append(&title);

        let session_btn = gtk::Button::with_label("bash 1");
        session_btn.add_css_class("rcode-term-chip");
        session_btn.set_tooltip_text(Some("Cycle shell session"));
        header.append(&session_btn);

        let cwd_label = gtk::Label::new(Some(&display_path(&initial_cwd)));
        cwd_label.set_hexpand(true);
        cwd_label.set_halign(gtk::Align::Start);
        cwd_label.set_ellipsize(gtk::pango::EllipsizeMode::Start);
        cwd_label.add_css_class("rcode-muted");
        header.append(&cwd_label);

        let add_btn = gtk::Button::builder()
            .icon_name("rcode-plus")
            .tooltip_text("New shell session")
            .build();
        add_btn.add_css_class("rcode-icon-btn");
        add_btn.add_css_class("rcode-small-icon");
        header.append(&add_btn);

        let close_btn = gtk::Button::builder()
            .icon_name("rcode-close")
            .tooltip_text("Hide terminal")
            .build();
        close_btn.add_css_class("rcode-icon-btn");
        close_btn.add_css_class("rcode-small-icon");
        close_btn.connect_clicked(move |_| on_close());
        header.append(&close_btn);

        container.append(&header);

        let screen = gtk::Box::new(gtk::Orientation::Vertical, 4);
        screen.set_vexpand(true);
        screen.add_css_class("rcode-term-screen");

        let output_buffer = gtk::TextBuffer::new(None);
        let output_view = gtk::TextView::with_buffer(&output_buffer);
        output_view.set_editable(false);
        output_view.set_cursor_visible(false);
        output_view.set_wrap_mode(gtk::WrapMode::WordChar);
        output_view.set_monospace(true);
        output_view.set_vexpand(true);
        output_view.add_css_class("rcode-term-output");

        let scroll = gtk::ScrolledWindow::builder()
            .child(&output_view)
            .vexpand(true)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .build();
        scroll.set_kinetic_scrolling(true);
        screen.append(&scroll);

        let prompt_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let prompt_user = gtk::Label::new(Some("rcode"));
        prompt_user.add_css_class("rcode-term-prompt");
        prompt_row.append(&prompt_user);

        let prompt_cwd = gtk::Label::new(Some(&display_path(&initial_cwd)));
        prompt_cwd.add_css_class("rcode-term-cwd");
        prompt_row.append(&prompt_cwd);

        let dollar = gtk::Label::new(Some("$"));
        dollar.add_css_class("rcode-term-prompt");
        prompt_row.append(&dollar);

        let entry = gtk::Entry::new();
        entry.set_hexpand(true);
        entry.set_has_frame(false);
        entry.set_placeholder_text(Some("Type a shell command and press Enter"));
        entry.add_css_class("rcode-term-entry");
        prompt_row.append(&entry);

        screen.append(&prompt_row);
        container.append(&screen);

        let sessions = Rc::new(RefCell::new(vec![TermSession {
            id: 1,
            cwd: initial_cwd,
            history: Vec::new(),
            log: String::new(),
        }]));
        let active_id = Rc::new(RefCell::new(1usize));
        let next_id = Rc::new(RefCell::new(2usize));

        let pane = Self {
            container,
            sessions,
            active_id,
            next_id,
            session_btn,
            cwd_label,
            output_buffer,
            output_view,
            prompt_cwd,
            entry,
        };

        let pane_for_add = pane.clone();
        add_btn.connect_clicked(move |_| pane_for_add.spawn_session());

        let pane_for_cycle = pane.clone();
        pane.session_btn
            .connect_clicked(move |_| pane_for_cycle.cycle_session());

        let pane_for_entry = pane.clone();
        pane.entry.connect_activate(move |entry| {
            let cmd = entry.text().to_string();
            entry.set_text("");
            pane_for_entry.run_command(&cmd);
        });

        pane
    }

    pub fn set_cwd(&self, cwd: PathBuf) {
        let active = *self.active_id.borrow();
        if let Some(session) = self
            .sessions
            .borrow_mut()
            .iter_mut()
            .find(|s| s.id == active)
        {
            session.cwd = cwd.clone();
        }
        let shown = display_path(&cwd);
        self.cwd_label.set_label(&shown);
        self.prompt_cwd.set_label(&shown);
    }

    pub fn focus_input(&self) {
        self.entry.grab_focus();
    }

    pub fn spawn_session(&self) {
        let cwd = self
            .current_cwd()
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
        let id = {
            let mut next = self.next_id.borrow_mut();
            let current = *next;
            *next += 1;
            current
        };
        self.sessions.borrow_mut().push(TermSession {
            id,
            cwd: cwd.clone(),
            history: Vec::new(),
            log: String::new(),
        });
        *self.active_id.borrow_mut() = id;
        self.sync_view();
        self.focus_input();
    }

    pub fn cycle_session(&self) {
        let sessions = self.sessions.borrow();
        if sessions.len() <= 1 {
            return;
        }
        let cur = *self.active_id.borrow();
        let idx = sessions.iter().position(|s| s.id == cur).unwrap_or(0);
        let next = &sessions[(idx + 1) % sessions.len()];
        *self.active_id.borrow_mut() = next.id;
        drop(sessions);
        self.sync_view();
    }

    pub fn run_command(&self, raw: &str) {
        let cmd = raw.trim();
        if cmd.is_empty() {
            return;
        }
        let active = *self.active_id.borrow();
        if cmd == "clear" {
            if let Some(session) = self
                .sessions
                .borrow_mut()
                .iter_mut()
                .find(|s| s.id == active)
            {
                session.log.clear();
                session.history.push(cmd.to_string());
            }
            self.sync_view();
            return;
        }

        if let Some(target) = cmd.strip_prefix("cd").and_then(|rest| {
            if rest.is_empty() || rest.starts_with(char::is_whitespace) {
                Some(rest.trim())
            } else {
                None
            }
        }) {
            let cur = self.current_cwd().unwrap_or_else(|| PathBuf::from("."));
            let next = if target.is_empty() || target == "~" {
                std::env::var_os("HOME").map_or(cur.clone(), PathBuf::from)
            } else {
                let candidate = PathBuf::from(target);
                if candidate.is_absolute() {
                    candidate
                } else {
                    cur.join(candidate)
                }
            };
            if next.is_dir() {
                let canonical = std::fs::canonicalize(&next).unwrap_or(next);
                self.append_log(active, &format!("$ {cmd}\n"));
                self.set_cwd(canonical);
            } else {
                self.append_log(
                    active,
                    &format!("$ {cmd}\ncd: no such directory: {target}\n"),
                );
            }
            return;
        }

        let cwd = self.current_cwd().unwrap_or_else(|| PathBuf::from("."));
        self.append_log(active, &format!("$ {cmd}\n"));
        let command_owned = cmd.to_string();
        let pane = self.clone();

        let (tx, rx) = std::sync::mpsc::channel::<String>();
        let builder = std::thread::Builder::new().name("rcode-term-cmd".to_string());
        let spawned = builder.spawn(move || {
            let out = std::process::Command::new("sh")
                .args(["-c", &command_owned])
                .current_dir(&cwd)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .output();
            let text = match out {
                Ok(output) => {
                    let mut buf = String::new();
                    buf.push_str(&String::from_utf8_lossy(&output.stdout));
                    let stderr = String::from_utf8_lossy(&output.stderr);
                    if !stderr.is_empty() {
                        if !buf.is_empty() && !buf.ends_with('\n') {
                            buf.push('\n');
                        }
                        buf.push_str(&stderr);
                    }
                    if !output.status.success() {
                        if !buf.is_empty() && !buf.ends_with('\n') {
                            buf.push('\n');
                        }
                        buf.push_str(&format!("[exit {}]\n", output.status));
                    } else if !buf.is_empty() && !buf.ends_with('\n') {
                        buf.push('\n');
                    }
                    buf
                }
                Err(err) => format!("failed to run command: {err}\n"),
            };
            let _ = tx.send(text);
        });

        if let Err(err) = spawned {
            self.append_log(active, &format!("failed to start worker thread: {err}\n"));
            return;
        }

        glib::timeout_add_local(
            std::time::Duration::from_millis(40),
            clone!(
                #[strong]
                pane,
                move || match rx.try_recv() {
                    Ok(output) => {
                        pane.append_log(active, &output);
                        glib::ControlFlow::Break
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => glib::ControlFlow::Break,
                }
            ),
        );
    }

    fn append_log(&self, session_id: usize, text: &str) {
        if let Some(session) = self
            .sessions
            .borrow_mut()
            .iter_mut()
            .find(|s| s.id == session_id)
        {
            session.log.push_str(text);
            if session.log.len() > 64_000 {
                let cut = session.log.len() - 48_000;
                let boundary = session
                    .log
                    .char_indices()
                    .map(|(idx, _)| idx)
                    .find(|idx| *idx >= cut)
                    .unwrap_or(cut);
                session.log.drain(..boundary);
            }
        }
        if *self.active_id.borrow() == session_id {
            self.sync_view();
        }
    }

    fn current_cwd(&self) -> Option<PathBuf> {
        let active = *self.active_id.borrow();
        self.sessions
            .borrow()
            .iter()
            .find(|s| s.id == active)
            .map(|s| s.cwd.clone())
    }

    fn sync_view(&self) {
        let active = *self.active_id.borrow();
        let sessions = self.sessions.borrow();
        if let Some(session) = sessions.iter().find(|s| s.id == active) {
            self.session_btn.set_label(&format!("bash {}", session.id));
            let shown = display_path(&session.cwd);
            self.cwd_label.set_label(&shown);
            self.prompt_cwd.set_label(&shown);
            self.output_buffer.set_text(&session.log);
            let end = self.output_buffer.end_iter();
            let mark = self.output_buffer.create_mark(None, &end, false);
            self.output_view.scroll_to_mark(&mark, 0.0, false, 0.0, 1.0);
            self.output_buffer.delete_mark(&mark);
        }
    }
}

fn display_path(path: &std::path::Path) -> String {
    if let Some(home) = std::env::var_os("HOME") {
        let home_path = PathBuf::from(home);
        if let Ok(rel) = path.strip_prefix(&home_path) {
            let rel_str = rel.display().to_string();
            return if rel_str.is_empty() {
                "~".to_string()
            } else {
                format!("~/{rel_str}")
            };
        }
    }
    path.display().to_string()
}
