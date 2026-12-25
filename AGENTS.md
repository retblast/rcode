# rcodE

A GTK4 + Rust code editor styled after the Meniscus design language.
Feature notes live in `docs/features.md`. Settings go through dconf using the
GSettings schema `io.github.retblast.rcode`, with incremental snippet support.

<!-- rsuite-agent-layers:start -->
## Agent knowledge layers

This guide is one layer of the R-suite instructions. Load the layers in this
order. A later layer adds local rules and overrides an earlier layer only where
it says so.

1. **Shared R-suite guide** — `retblast/meniscus` `AGENTS.md` on `main`. It
   applies to Meniscus and every R-suite application.
2. **Shared topic notes** — `retblast/meniscus` `agents/*.md` on `main`. Read
   `agents/README.md` for the index, then load the notes for the current task.
3. **Repository guide** — `AGENTS.md` in the current repository. It holds entry
   points, local rules, and overrides.
4. **Repository topic notes** — `agents/*.md` in the current repository. Read
   `agents/README.md` for the index, then load the notes for the current task.
5. **Project documents** — `PLAN.md`, `STATUS.md`, `docs/`, and ADRs remain
   canonical for their subjects.

Read shared layers from the `main` branch of `retblast/meniscus`. Use a sibling
checkout at `../meniscus` when it is on `main`. Otherwise read the file from
GitHub `main`:
`https://raw.githubusercontent.com/retblast/meniscus/main/AGENTS.md` and
`https://raw.githubusercontent.com/retblast/meniscus/main/agents/<name>.md`.
Do not use a feature-branch copy or a vendored copy, and do not copy shared
text into another repository.

Shared files can change during a session when `main` moves. Re-read a shared
file when the task touches its topic. Reloading mid-session is safe and
expected.

To add knowledge, put a Markdown file in `agents/` and list it in
`agents/README.md`. Keep the guidance agnostic to the coding tool and model.
<!-- rsuite-agent-layers:end -->

## Local architecture overrides

- rcodE targets GTK4 + Rust with minimal external dependencies.
- Keep `main.rs` and every `mod.rs` to module wiring only.
- Return typed `crate::Result<T>` / `crate::Error` with readable `Display`.
- Avoid `unwrap()` and `expect()`, including in tests.
- Keep every dependency recorded and justified in `docs/DEPENDENCIES.md`.
- Keep UI templates in Blueprint (`data/ui/*.blp`) compiled into the gresource bundle.
- Use Lucide 0.468.0 icons in `data/icons/` with `data/icons/Lucide-LICENSE.txt`.

## Development

Enter the dev shell with `nix develop` (or direnv with `use flake`). On entry,
the shell compiles the gschema and exports `GSETTINGS_SCHEMA_DIR`.

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --locked -- -D warnings
env -u WAYLAND_DISPLAY -u WAYLAND_SOCKET -u DISPLAY \
    -u HYPRLAND_INSTANCE_SIGNATURE -u DBUS_SESSION_BUS_ADDRESS \
    cargo test --locked
cargo build --locked
```

A file argument opens Simple mode. A directory argument opens Complex mode.
No argument opens Complex mode.

## Rules

- Commits are atomic: one commit per item type (`feat`, `fix`, `chore`, `docs`,
  `test`, `build`, `refactor`).
- Never relax test assertions or claim parity without running verification.
- Respect user font preferences (`system-ui`, `monospace`, `serif`).
- Respect `reduced-motion`, `reduced-transparency`, `high-contrast`, and
  `power-saver` with solid fallbacks.
- Keep personal data and reference fixtures out of commits and dumps.

## Layout

- `agents/` — repository topic notes index
- `data/` — gschema, Blueprint UI, CSS, Lucide icon assets
- `src/` — application code
- `docs/` — feature notes, dependency ledger, and docs
