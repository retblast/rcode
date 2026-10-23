# rcodE features

## MVP
1. When pressing 'alt' and the hamburger menu is open, ALL the items in there change to alternate ones.
2. All app settings are configured with GNOME's dconf store.
3. Plugin support (to be developed later...)
4. Written in Rust and GTK, and if possible, minimal external crate usage, unless absolutely necessary.
5. Has to be fast. Open almost instantly, and the text area and file display have to be the 1st thing the user sees, and both have to be responsive right as the user opens it.
6. Maybe usage modes? Simple (for one off file viewing/editing) and Complex (for whole project workflows).
7. Fonts used are ui-system/system-ui, ui-monospace/monospace, ui-sefif/serif, for stuff appropiate to each font type.

## Future
1. 1st class Nix support (devenv, direnv, whatever else is popular, but limited that what i can use. what i use: direnv and nix, home-manager on nixOS lole)

