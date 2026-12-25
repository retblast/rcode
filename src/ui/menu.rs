use std::rc::Rc;

use gtk::prelude::*;
use gtk4 as gtk;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuCommand {
    NewFile,
    NewWindow,
    OpenFile,
    OpenProject,
    SaveFile,
    SaveAll,
    CloseProject,
    ReloadProject,
    SplitEditor,
    CloseBothSplit,
    ToggleTerminal,
    NewShellSession,
    Preferences,
    Plugins,
    Shortcuts,
    About,
    TogglePowerSaver,
    ToggleHighContrast,
}

#[derive(Clone, Copy)]
struct MenuRowSpec {
    cmd: MenuCommand,
    icon: &'static str,
    label: &'static str,
    shortcut: &'static str,
    group_break: bool,
}

pub fn build_hamburger_popover(
    has_project: bool,
    is_split: bool,
    alt_mode: bool,
    plugin_count: usize,
    on_command: Rc<dyn Fn(MenuCommand)>,
) -> gtk::Popover {
    let popover = gtk::Popover::new();
    popover.set_has_arrow(false);
    popover.set_autohide(true);
    popover.set_position(gtk::PositionType::Bottom);

    let body = gtk::Box::new(gtk::Orientation::Vertical, 2);
    body.set_width_request(264);

    let specs = menu_specs(has_project, is_split, alt_mode);
    let plugin_badge = format!("{plugin_count} active");

    for spec in specs {
        if spec.group_break {
            let sep = gtk::Separator::new(gtk::Orientation::Horizontal);
            sep.add_css_class("rcode-menu-sep");
            body.append(&sep);
        }
        let row_btn = gtk::Button::new();
        row_btn.add_css_class("rcode-menu-item");
        if alt_mode {
            row_btn.add_css_class("alt-mode");
        }
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        let img = gtk::Image::from_icon_name(spec.icon);
        img.set_pixel_size(15);
        row.append(&img);

        let label = gtk::Label::new(Some(spec.label));
        label.set_halign(gtk::Align::Start);
        label.set_hexpand(true);
        row.append(&label);

        let right_text = if spec.cmd == MenuCommand::Plugins && !alt_mode {
            plugin_badge.as_str()
        } else {
            spec.shortcut
        };
        if !right_text.is_empty() {
            let hint = gtk::Label::new(Some(right_text));
            hint.add_css_class("rcode-menu-shortcut");
            row.append(&hint);
        }

        row_btn.set_child(Some(&row));
        let cmd = spec.cmd;
        let cb = on_command.clone();
        let pop = popover.clone();
        row_btn.connect_clicked(move |_| {
            pop.popdown();
            cb(cmd);
        });
        body.append(&row_btn);
    }

    popover.set_child(Some(&body));
    popover
}

fn menu_specs(has_project: bool, is_split: bool, alt_mode: bool) -> Vec<MenuRowSpec> {
    if alt_mode {
        // Per docs/features.md #1: holding Alt swaps ALL items to alternate ones.
        return vec![
            MenuRowSpec {
                cmd: MenuCommand::SaveFile,
                icon: "rcode-file-plus",
                label: "Save file",
                shortcut: "Ctrl S",
                group_break: false,
            },
            MenuRowSpec {
                cmd: MenuCommand::SaveAll,
                icon: "rcode-check",
                label: "Save all files",
                shortcut: "Ctrl Shift S",
                group_break: false,
            },
            MenuRowSpec {
                cmd: MenuCommand::ReloadProject,
                icon: "rcode-folder-open",
                label: "Reload project",
                shortcut: "",
                group_break: false,
            },
            MenuRowSpec {
                cmd: MenuCommand::CloseBothSplit,
                icon: "rcode-split",
                label: "Close both split files",
                shortcut: "Alt ×",
                group_break: true,
            },
            MenuRowSpec {
                cmd: MenuCommand::NewShellSession,
                icon: "rcode-terminal",
                label: "New shell session",
                shortcut: "",
                group_break: false,
            },
            MenuRowSpec {
                cmd: MenuCommand::TogglePowerSaver,
                icon: "rcode-settings",
                label: "Toggle power saver",
                shortcut: "",
                group_break: true,
            },
            MenuRowSpec {
                cmd: MenuCommand::ToggleHighContrast,
                icon: "rcode-info",
                label: "Toggle high contrast",
                shortcut: "",
                group_break: false,
            },
            MenuRowSpec {
                cmd: MenuCommand::NewWindow,
                icon: "rcode-plus",
                label: "New window",
                shortcut: "",
                group_break: true,
            },
        ];
    }

    vec![
        MenuRowSpec {
            cmd: MenuCommand::NewFile,
            icon: "rcode-file-plus",
            label: "New file",
            shortcut: "Ctrl N",
            group_break: false,
        },
        MenuRowSpec {
            cmd: MenuCommand::OpenFile,
            icon: "rcode-folder-open",
            label: "Open file…",
            shortcut: "Ctrl O",
            group_break: false,
        },
        MenuRowSpec {
            cmd: if has_project {
                MenuCommand::CloseProject
            } else {
                MenuCommand::OpenProject
            },
            icon: if has_project {
                "rcode-folder-off"
            } else {
                "rcode-folder-closed"
            },
            label: if has_project {
                "Close project"
            } else {
                "Open project…"
            },
            shortcut: "",
            group_break: false,
        },
        MenuRowSpec {
            cmd: MenuCommand::SplitEditor,
            icon: "rcode-split",
            label: if is_split {
                "Join panes"
            } else {
                "Split editor"
            },
            shortcut: "",
            group_break: true,
        },
        MenuRowSpec {
            cmd: MenuCommand::ToggleTerminal,
            icon: "rcode-terminal",
            label: "Toggle terminal",
            shortcut: "Ctrl `",
            group_break: false,
        },
        MenuRowSpec {
            cmd: MenuCommand::Preferences,
            icon: "rcode-settings",
            label: "Preferences",
            shortcut: "",
            group_break: true,
        },
        MenuRowSpec {
            cmd: MenuCommand::Plugins,
            icon: "rcode-plugins",
            label: "Plugins",
            shortcut: "",
            group_break: false,
        },
        MenuRowSpec {
            cmd: MenuCommand::Shortcuts,
            icon: "rcode-keyboard",
            label: "Keyboard shortcuts",
            shortcut: "",
            group_break: true,
        },
        MenuRowSpec {
            cmd: MenuCommand::About,
            icon: "rcode-info",
            label: "About rcodE",
            shortcut: "",
            group_break: false,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_menu_alt_mode_replaces_all_items() {
        let normal: Vec<&str> = menu_specs(true, false, false)
            .iter()
            .map(|s| s.label)
            .collect();
        let alt: Vec<&str> = menu_specs(true, false, true)
            .iter()
            .map(|s| s.label)
            .collect();
        assert!(!normal.is_empty());
        assert!(!alt.is_empty());
        for label in &alt {
            assert!(
                !normal.contains(label),
                "alt item '{label}' should not duplicate normal menu"
            );
        }
    }
}
