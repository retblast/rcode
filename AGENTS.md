# rcodE

A GTK4 + Rust code editor. The design lives in `docs/design`, the feature
list in `docs/features.md`. All app settings go through dconf, using our
GSettings schema `io.github.retblast.rcode`.

## Development

Enter the dev shell with `nix develop` (or direnv). On entry the shell
compiles the gschema and exports `GSETTINGS_SCHEMA_DIR`.

- build: `cargo build`
- run: `cargo run -- [file-or-directory]`
- lint: `cargo clippy -- -D warnings`
- test: `cargo test`

A file argument opens Simple mode. A directory argument opens Complex
mode. No argument opens Complex mode.

## Rules

- Commits are atomic. One commit per type of item: feat, fix, chore,
  docs, test, build, refactor.
- Everything gets a proper test. Do not cheat in them. Adversarial
  review happens, and a cheated test is worse than no test.
- Every dependency needs a justification. Record it in
  `docs/DEPENDENCIES.md` when the crate enters `Cargo.toml`. No
  justification, no dependency.
- The UI is defined in Blueprint files under `data/ui` and compiled into
  the gresource bundle. Widget logic stays in Rust.
- Icons come from the design SVGs. Regenerate with
  `python3 tools/extract_icons.py`. Never hand-edit `data/icons`.

## Layout

- `data/` - gschema, Blueprint UI, CSS, icon assets
- `src/` - application code
- `tools/` - design-to-asset pipeline scripts
- `docs/` - design exports, feature notes, dependency ledger
