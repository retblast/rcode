# Dependency ledger

Every crate needs a reason. Update this file whenever `Cargo.toml`
changes. If a crate has no entry here, it should not be a dependency.

## In use

| Crate | Why |
|---|---|
| gtk4 | The widget toolkit. No toolkit, no editor. |
| glib | GObject core, main loop integration, exit codes. |
| gio | GSettings (dconf) access and application plumbing. |
| glib-build-tools (build) | Generates Rust code that registers the gresource bundle: UI templates, stylesheet, icons. |
| tokio | Async runtime. The git subprocess, directory scan and file reads must never block the GTK main loop. Features: rt, macros, process, fs, sync. |
| sourceview5 | Syntax highlighting and the code view: line numbers, current-line highlight, language detection. Hand-rolling a highlighter costs weeks and performs worse. |

Runtime note: the git status provider shells out to the `git` binary (provided by the dev shell). |

## Planned

Added when the milestone that needs them lands. Do not add early.

| Crate | Why |
|---|---|
| log + env_logger | Startup timing and diagnostics for the performance goal. |
| anyhow | Error contexts without manual boxing. |
| nucleo-matcher | fzf-grade scoring for the file palette. A hand-rolled scorer gets the edge cases wrong. |
| proptest | Property tests for scoring and tree logic. |
| tempfile | Real git repositories in integration tests. |

## Considered, not added

| Crate | Why not |
|---|---|
| libadwaita | The app styles to its own design. libadwaita would fight the custom palette. |
| libpanel | The tab and split design is bespoke. |
| serde | dconf covers settings. Revisit if project config files appear. |
| gix | Git CLI behind a trait is enough. A hundred-crate dependency tree is not. |
| once_cell | `std::sync::LazyLock` exists. |
