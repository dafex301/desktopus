# Where this comes from

A part of `crates/perihub-core` of [PeriHub](https://github.com/hex-dump/perihub), version 0.18.1, MIT.

The copy was made from a source tree without its git history, so the exact commit is not certain. The commit
named "Version 0.18.1" is `a7edbe2aa0df5dd4b007ef3182ec8942fb1edbed`; the main branch was at
`809041bf0780a997fee3afd35d97f734661effb7` on the day of the copy, 2026-12-25.

`LICENSE`, `THIRD-PARTY-NOTICES.md`, `data/` and every file in `src/` that is not named below are unchanged.

## Written or cut down for Desktopus

- `Cargo.toml`: only the dependencies that are left, and hidapi with the same Linux backend as Desktopus. `dirs` is version 6 here, as in Desktopus, and 7 upstream.
- `src/lib.rs`: only the modules that are left.
- `src/manager.rs`: two helper functions and two constants. Desktopus finds and opens devices itself.
- `src/config.rs`: only where backups go. The folder is set by Desktopus, not by PeriHub's settings file.
- `src/left_out.rs`: empty stand-ins for the parts below, where a kept file mentions them.

## Left out

The app and command line, `usbcap` and its installer download, game lighting, soft macros, profiles that follow the
program in front, raw input, QMK and Vial discovery, the settings file, the site tools, and the separate test files.
The tests inside kept files need upstream's test data and are not run here; upstream runs them.

## Updating

Copy the unchanged files over, compare the five files above with upstream by hand, then run `cargo test` and
`cargo run -p desktopus-core -- devices --markdown > docs/devices.md`. Desktopus's side is `core/src/families/perihub.rs`:
check its `channels` function against upstream's `manager.rs`.
`packaging/70-perihub.rules` is upstream's `packaging/linux/70-perihub.rules`, also unchanged.
