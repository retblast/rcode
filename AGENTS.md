# rcodE

A native Linux code editor in Rust using GPUI and Meniscus (`meniscus-core`,
`meniscus-client`, `meniscus-ui`), part of the same R-suite family as `rshell`
and `rterm`. Feature notes live in `docs/features.md`.

<!-- rsuite-agent-layers:start -->
## Agent knowledge layers

**Mandatory Turn-1 read (before your first reply, plan, or edit):** In any
R-suite repository, read these files from `retblast/meniscus` `main` (use
`../meniscus` when it is on `main`; otherwise fetch from raw GitHub `main`):

1. `AGENTS.md` (shared R-suite guide) and `agents/README.md` (topic index).
2. `agents/design-principles.md`, `agents/project-goals.md`, and
   `agents/empirical-research.md`.
3. The role and topic notes from `agents/README.md` that match the current task.

Do not answer, triage, plan, or edit until you have read those files. If a
shared file is unreachable, report the exact failure and stop rather than
guessing rules from memory. Re-read a shared file mid-session when `main` moves
or the task changes topic.

Layer order (a later layer adds local rules and overrides an earlier layer only
where it says so): (1) shared `retblast/meniscus` `AGENTS.md`, (2) shared
`agents/*.md`, (3) this repo's `AGENTS.md`, (4) this repo's `agents/*.md`,
(5) `PLAN.md`, `STATUS.md`, `docs/`, and ADRs.

Source URLs when `../meniscus` is absent or not on `main`:
`https://raw.githubusercontent.com/retblast/meniscus/main/AGENTS.md` and
`https://raw.githubusercontent.com/retblast/meniscus/main/agents/<name>.md`.
Do not use a feature-branch or vendored copy, and do not copy shared text into
another repository. To add shared knowledge, add a flat `agents/*.md` file and
list it in `agents/README.md`. Keep guidance tool- and model-agnostic.
<!-- rsuite-agent-layers:end -->

## Local architecture overrides

- rcodE uses `retblast/gpui` and `retblast/meniscus` (`meniscus-core`,
  `meniscus-client`, `meniscus-ui`), tracking `retblast/meniscus` `main`
  directly (do not blindly copy another app's older pin).
- Use `meniscus_ui::tab::tab_folder_styled` with `TabStyle::from_tokens` for
  the River Slate tab bar and editor sheet.
- Keep `main.rs` and every `mod.rs` to module wiring only.
- Return typed `crate::Result<T>` / `crate::Error` with readable `Display`.
- Avoid `unwrap()` and `expect()`, including in tests.
- Keep every dependency recorded and justified in `docs/DEPENDENCIES.md`.
- Reuse Meniscus controls (`button`, `pebble`, `row`, `tab`, `materials`,
  `compositor`) before adding custom widgets.
- Use Lucide 0.468.0 icons in `data/icons/` with `data/icons/Lucide-LICENSE.txt`.

## Development

Enter the dev shell with `nix develop` (or direnv with `use flake`).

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
- `data/` — Lucide icon assets
- `src/` — application code
- `docs/` — feature notes, dependency ledger, and docs
