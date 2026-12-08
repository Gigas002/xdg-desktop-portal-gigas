# xdg-desktop-portal-gigas-app

Use-case layer and ports for `xdg-desktop-portal-gigas`: coordinates domain rules with
filesystem and process ports while staying independent of CLI parsing, TOML configuration,
and D-Bus transport.

May depend on: `xdg-desktop-portal-gigas-core` ([crates/README.md](../README.md)).

Modules:
- [`error`](src/error/mod.rs): `AppError` use-case error enum.
- [`cancel`](src/cancel/mod.rs): thread-safe `CancelToken` with immediate cancellation
  callbacks.
- [`filechooser`](src/filechooser/mod.rs) (`filechooser` feature):
  - `ScriptRunner` port and `StdScriptRunner` direct-exec implementation.
  - `resolve_script`: locates and checks executable user scripts in configured directories.
  - `StateStore`: atomic persistence of `last_dir` state.
  - `HelpFileGuard`: `O_CREAT | O_EXCL` save placeholder file with RAII drop cleanup.
  - `FileChooserService`: `open_file`, `save_file`, and `save_files` use cases.

Features: `filechooser` (enabled by default; forwards
`xdg-desktop-portal-gigas-core/filechooser` and enables `tempfile` and `tracing`).
