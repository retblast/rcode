# rcodE featuresq

## MVP
1. When pressing 'alt' and the hamburger menu is open, ALL the items in there change to alternate ones.
2. All app settings are configured with GNOME's dconf store.
3. Plugin support (to be developed later...)
4. Written in Rust and GTK, and if possible, minimal external crate usage, unless absolutely necessary.
5. Has to be fast. Open almost instantly, and the text area and file display have to be the 1st thing the user sees, and both have to be responsive right as the user opens it.
6. Maybe usage modes? Simple (for one off file viewing/editing) and Complex (for whole project workflows).
7. Fonts used are ui-system/system-ui, ui-monospace/monospace, ui-sefif/serif, for stuff appropiate to each font type. Regardless of what the Figma svgs show. Gotta respect the user's font preferences.
8. split view: when the user presses the split view button, the right side pane for the split view becomes the 'no file selected' screen. The tab the user was grows, and its left side is the file that was originally opened. Once a file is selected, you can see how the tab has the two files, which correspond to the sides they are on. Each has its own dirty and close indicators, and pressing alt when hovering over them shows an red close button which exists to close both tabs. When pressing the split view button and a split view tab is focused, the file in the right side of the view has its own tab be 'let go/created', leaving everything neatly set up. A tab obviously can be closed in either side, and this also creates the 'no file selected' screen for it. When the split view button is tapped to switch off the mode in this state, the tab is still accomodated properly in the tab bar, but the 'no file selected' tab doesn't leave a tab behind.
9. Configuration supports incremental snippets, warns on found conflicts and resolves them. In nix, when setting the config of an app, this renders it usually unconfigurable at runtime. This is bad. This app will support loading snippets (and the nix module for this when i make one should put stuff in snippets), and the (for now) settings UI will show which settings are locked due to nix, or perhaps, a read-only file holding that setting.  
10. Transparency turns solid when on power saving mode.
11. 
## Future
1. 1st class Nix support (devenv, direnv, whatever else is popular, but limited that what i can use. what i use: direnv and nix, home-manager on nixOS lole)
2. Terminal should move from libvterm to libghostty-vt, the terminal core ghostty itself uses (c api, real xterm compliance, kitty graphics, tmux and vim actually behave). libvterm is fine for now, but nixpkgs only ships the ghostty app and not the lib, so this means building the lib from source with a pinned zig, which i dont want in the app closure yet.
