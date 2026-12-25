#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuCommand {
    NewFile,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuRowSpec {
    pub cmd: MenuCommand,
    pub label: &'static str,
    pub shortcut: &'static str,
    pub group_break: bool,
}

pub fn menu_specs(has_project: bool, is_split: bool, alt_mode: bool) -> Vec<MenuRowSpec> {
    if alt_mode {
        // Per docs/features.md #1: holding Alt swaps ALL items to alternate ones.
        return vec![
            MenuRowSpec {
                cmd: MenuCommand::SaveFile,
                label: "Save file",
                shortcut: "Ctrl S",
                group_break: false,
            },
            MenuRowSpec {
                cmd: MenuCommand::SaveAll,
                label: "Save all files",
                shortcut: "Ctrl Shift S",
                group_break: false,
            },
            MenuRowSpec {
                cmd: MenuCommand::ReloadProject,
                label: "Reload project",
                shortcut: "",
                group_break: false,
            },
            MenuRowSpec {
                cmd: MenuCommand::CloseBothSplit,
                label: "Close both split files",
                shortcut: "Alt x",
                group_break: true,
            },
            MenuRowSpec {
                cmd: MenuCommand::NewShellSession,
                label: "New shell session",
                shortcut: "",
                group_break: false,
            },
            MenuRowSpec {
                cmd: MenuCommand::TogglePowerSaver,
                label: "Toggle power saver",
                shortcut: "",
                group_break: true,
            },
            MenuRowSpec {
                cmd: MenuCommand::ToggleHighContrast,
                label: "Toggle high contrast",
                shortcut: "",
                group_break: false,
            },
        ];
    }

    vec![
        MenuRowSpec {
            cmd: MenuCommand::NewFile,
            label: "New file",
            shortcut: "Ctrl N",
            group_break: false,
        },
        MenuRowSpec {
            cmd: MenuCommand::OpenFile,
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
            label: "Toggle terminal",
            shortcut: "Ctrl `",
            group_break: false,
        },
        MenuRowSpec {
            cmd: MenuCommand::Preferences,
            label: "Preferences",
            shortcut: "",
            group_break: true,
        },
        MenuRowSpec {
            cmd: MenuCommand::Plugins,
            label: "Plugins",
            shortcut: "",
            group_break: false,
        },
        MenuRowSpec {
            cmd: MenuCommand::Shortcuts,
            label: "Keyboard shortcuts",
            shortcut: "",
            group_break: true,
        },
        MenuRowSpec {
            cmd: MenuCommand::About,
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
