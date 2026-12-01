# Project guidance

The primary checkout is \\NAS\filestore\Projekte\G-13. Work in this directory.

G13 Control has a Rust egui desktop application for Windows and Linux. Windows uses
SendInput and Linux uses uinput. The current Windows package is 0.4.3 and the
Linux packages are 0.4.1. The application has no built-in updater.

## Build and verification

Use the GNU Rust toolchain on Windows with MinGW-w64 at C:\msys64\mingw64\bin.
The Windows installer build is `packaging/build-setup.cmd`. Linux instructions
are in `docs/linux.md` and `docs/arch-linux.md`. Keep `version.txt`,
`Cargo.toml` and the package version in `Cargo.lock` consistent.

The current user performs GUI and hardware checks and has requested that automated
tests are not run. Build the requested deliverables and verify the resulting files.

The root config.toml and profiles directory contain personal settings. Packaging
defaults live in packaging/defaults. Preserve personal profiles and import-backups.

## Conventions

- **TDD.** Every pure-logic module was built test-first (RED -> GREEN). Keep it: add a
  failing test before implementing, run it to confirm it fails, then make it pass. USB and
  `SendInput` code is the documented exception (manual verification only).
- **Error policy:** injection failures log a warning and continue — a missed keypress is
  recoverable, a crashed driver is not. Don't `panic!`/`unwrap()` in the runtime path.
- **Platform isolation:** all OS-specific code stays behind `#[cfg(...)]` inside
  `src/injector/`. Don't leak Win32 types into `dispatcher`/`config`/`protocol`.
- **G-key bindings are hold-means-hold** (a G-key holds its bound key/combo while held);
  multimedia keys are the tap-only exception. `KeyCombo.key` is `Option<String>` so a G-key
  can hold a modifier alone (e.g. `shift`).
- One focused commit per logical change; imperative subject line (matches existing history).
- `/target` is gitignored. Line endings are CRLF on checkout (Git autocrlf warnings are harmless).
