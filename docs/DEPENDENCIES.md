# Dependency ledger

Every crate needs a reason. Update this file whenever `Cargo.toml`
changes. If a crate has no entry here, it should not be a dependency.

## In use

| Crate | Why |
|---|---|
| gpui | Native Rust GPU-accelerated UI toolkit (`retblast/gpui`, pinned to the same revision as `rterm`). |
| gpui_platform | Linux Wayland platform backend for GPUI (`retblast/gpui`, `wayland` feature). |
| meniscus-core | Shared Meniscus design tokens, color contrast, and preference resolution (`retblast/meniscus`). |
| meniscus-client | Shared Meniscus compositor/client integration (`retblast/meniscus`). |
| meniscus-ui | Shared Meniscus controls (`pebble`, `button`, `row`, `tab`, `materials`, `compositor`). |
| log | Logging macros for opt-in startup features (UI snapshot socket). |
| nucleo-matcher | Fuzzy scoring for the project file palette (`Ctrl+P`). |
| serde_json | Reading `rshell` `shell.json` accent settings (matching `rterm`). |
| toml | Reading `rshell` `tokens.toml` and `rcode` `settings.toml` (matching `rterm`). |
| wayland-client | Wayland client protocol dependency for Meniscus compositor integration. |
| wayland-protocols | Staging Wayland protocol bindings required alongside `wayland-client`. |

Runtime note: the git status provider shells out to the `git` binary, and the embedded terminal runs commands via `sh -c` until `libghostty-vt` is integrated.
