# Plan: xdg-desktop-portal-gigas

## Goal

`xdg-desktop-portal-gigas` is an extensible Linux `xdg-desktop-portal` backend written in
Rust for users who want script-driven desktop portal integrations configured in TOML.
Version `0.1.0` implements the full `org.freedesktop.impl.portal.FileChooser` backend
(`OpenFile`, `SaveFile`, `SaveFiles`, and `Request.Close` cancellation) by invoking user
scripts from `~/.config/xdg-desktop-portal-gigas/` with clean CLI flags and `XDP_GIGAS_*`
environment variables — never hardcoding any file manager or terminal emulator in Rust.
"Done" means a green quality-gate suite across all feature levels, isolated integration
tests against a private `dbus-daemon`, portal/systemd integration templates, and a passed
audit.

## Decisions

Asked:
- **License**: `GPL-3.0-or-later` (official SPDX text in `LICENSE`).
- **UI**: Headless (`--ui none`); no TUI crates.
- **Script invocation contract**: Clean `XDP_GIGAS_*` environment variables + explicit CLI
  flags (`--mode`, `--path`, `--out`, `--multiple`, `--directory`, `--save`, `--title`,
  `--app-id`, `--debug`). No legacy `TERMCMD` splitting or positional `0/1` flags; user
  scripts own terminal and file-manager invocation.
- **FileChooser scope**: Full spec — `OpenFile`, `SaveFile`, `SaveFiles`, `Request.Close`
  cancellation, `open_mode` / `save_mode` (`suggested`, `default`, `last` persisted in XDG
  state dir), and optional `create_help_file` for `SaveFile`.
- **Integration files**: Ship `data/gigas.portal`, D-Bus `.service` and systemd user
  `.service` templates, `examples/config.toml`, and a generic example script in
  `examples/chooser.sh`.
- **Execution**: Bootstrap, plan, and implement end-to-end through verification and audit.

Asked for milestone 6 (2026-12-13; Hyprland is the main compositor):
- **ScreenCast through waycast**: monitors, regions (a monitor stream cropped by the
  picker) and windows (`waycast --toplevel`, added to waycast for this); one stream per
  session; restore tokens (`persist_mode`) so a choice can be reused without the picker.
- **More portals, scripts first**: `Email`, `Print`, `Account` and `Background`. Not
  added (far from cheap, or needing a compositor daemon): `RemoteDesktop`, `Clipboard`,
  `InputCapture`, `GlobalShortcuts`, `Secret`, `Usb`.

Asked for milestone 7 (2026-12-13; replace xdg-desktop-portal-gtk):
- **Lockdown**: a static `[lockdown]` section in `config.toml`, seven booleans, all `false`
  (nothing locked) by default; no script, read at startup.
- **DynamicLauncher**: `dynamiclauncher.sh` confirms a launcher (`PrepareInstall`) and
  decides per app whether it gets an install token (`RequestInstallToken`); the preset is
  tofi, pre-filled with the suggested name (Enter accepts, typing renames, Esc cancels).
- **Live check**: on the user's Hyprland session, with `portals.conf` routed to gigas
  (hyprland keeps `GlobalShortcuts` and `InputCapture`), kept active afterwards.

Chosen (details in [DECISIONS.md](DECISIONS.md)):
- Gate each portal behind a Cargo feature (`filechooser` in `default`) so future portals
  can be enabled or omitted independently.
- Use `zbus` 6.6 + `tokio` 1.x strictly in the binary crate; keep `-core` and `-app`
  synchronous and D-Bus-free.
- Use a synchronous `ScriptRunner` port with `CancelToken` so `Request.Close` kills the
  running chooser subprocess immediately in 100% safe Rust (`unsafe_code = "forbid"`).
- Use `tempfile::NamedTempFile` for per-request chooser output files and atomic `last_dir`
  writes instead of predictable `/tmp` paths.
- Support leading `~` expansion in TOML path settings (`default_dir`, `script`) resolved in
  `settings/` against the user's home directory.

## Interface

**Commands**

```text
xdg-desktop-portal-gigas [OPTIONS]
```

| Flag | Short | Meaning |
| ---- | ----- | ------- |
| `--config <PATH>` | `-c` | Path to TOML config file (must exist when passed) |
| `--no-config` | | Ignore default `~/.config/xdg-desktop-portal-gigas/config.toml` |
| `--log-level <LEVEL>` | `-l` | Log level: `error`, `warn`, `info`, `debug`, `trace` |
| `--replace` | `-r` | Replace an already running `org.freedesktop.impl.portal.desktop.gigas` instance |
| `--bus-address <ADDR>` | | Connect to a specific D-Bus address instead of the default session bus |
| `--print-config` | | Print resolved effective settings to stdout and exit 0 |
| `--check-config` | | Validate config and configured portal script(s), print summary, and exit |
| `--version` | `-V` | Print version and exit 0 |
| `--help` | `-h` | Print help and exit 0 |

**Config** (`~/.config/xdg-desktop-portal-gigas/config.toml`, all keys optional;
[`examples/config.toml`](../examples/config.toml))

| Key | Default | Meaning | Flag |
| --- | ------- | ------- | ---- |
| `log_level` | `"warn"` | Daemon log verbosity (`error`, `warn`, `info`, `debug`, `trace`) | `--log-level` |
| `filechooser.script` | `"chooser.sh"` | Script name (searched in `~/.config/xdg-desktop-portal-gigas/` and `.../scripts/`) or path (`~` supported) | — |
| `filechooser.default_dir` | `"~"` | Fallback directory when suggested/last dir is unavailable | — |
| `filechooser.open_mode` | `"suggested"` | Start dir mode for `OpenFile`: `suggested`, `default`, `last` | — |
| `filechooser.save_mode` | `"suggested"` | Start dir mode for `SaveFile`/`SaveFiles`: `suggested`, `default`, `last` | — |
| `filechooser.create_help_file` | `true` | Create temporary placeholder file with save instructions for `SaveFile` | — |
| `filechooser.env` | `{}` | Extra key-value environment variables passed to the chooser script | — |

**Script contract**

The portal executes the configured script directly (`execve`, never through a shell) with:
- CLI flags: `--mode <open|save|save-files>`, `--path <path>`, `--out <output_file>`, plus
  optional `--multiple`, `--directory`, `--save`, `--title <title>`, `--app-id <app_id>`,
  `--debug`.
- Environment variables: `XDP_GIGAS_MODE`, `XDP_GIGAS_MULTIPLE` (`0`/`1`),
  `XDP_GIGAS_DIRECTORY` (`0`/`1`), `XDP_GIGAS_SAVE` (`0`/`1`), `XDP_GIGAS_PATH`,
  `XDP_GIGAS_OUT`, `XDP_GIGAS_TITLE`, `XDP_GIGAS_APP_ID`, `XDP_GIGAS_CURRENT_NAME`,
  `XDP_GIGAS_ACCEPT_LABEL`, `XDP_GIGAS_DEBUG` (`0`/`1`), plus `[filechooser.env]`.
- Output: script writes newline-separated absolute paths to `$XDP_GIGAS_OUT` (`--out`).
  Leaving the file empty with exit code `0` cancels the dialog (`response = 1`).

**D-Bus interface**

- Service name: `org.freedesktop.impl.portal.desktop.gigas`
- Object path: `/org/freedesktop/portal/desktop`
- Interfaces: `org.freedesktop.impl.portal.FileChooser` (`OpenFile`, `SaveFile`,
  `SaveFiles`, property `version = 4`) and per-request `org.freedesktop.impl.portal.Request`
  (`Close`) on the caller-provided request handle path.

**Output**: Normal daemon mode produces no stdout (diagnostics on stderr via `tracing`).
`--print-config` and `--check-config` print structured plain text to stdout.

**Exit codes**: `0` success (or clean shutdown on SIGTERM/SIGINT/NameLost), `1` runtime,
D-Bus, or validation failure, `2` bad CLI usage or invalid/missing `--config` TOML file.

**Files**:
- Reads `~/.config/xdg-desktop-portal-gigas/config.toml` (unless `--no-config` or `--config`).
- Searches `~/.config/xdg-desktop-portal-gigas/` and
  `~/.config/xdg-desktop-portal-gigas/scripts/` for relative `filechooser.script`.
- Reads/writes `~/.local/state/xdg-desktop-portal-gigas/last_dir` atomically when `last`
  mode is active.
- Creates private temporary output files (auto-deleted on drop) and optional save help files
  (auto-deleted unless selected).

## Architecture

| Crate | Module | Responsibility |
| ----- | ------ | -------------- |
| `xdg-desktop-portal-gigas-core` | `error/` | `CoreError` domain error enum |
| `xdg-desktop-portal-gigas-core` | `portal/` | `PortalResponse`, `PortalCapability`, `RequestHandle`, control-char sanitization |
| `xdg-desktop-portal-gigas-core` | `uri/` | RFC 3986 `file://` URI percent-encoding and decoding over raw Unix path bytes |
| `xdg-desktop-portal-gigas-core` | `filechooser/` | (`filechooser` feature) `StartDirMode`, `ChooserMode`, request types, `ScriptInvocation`, output parser, start-dir & save-filename resolution |
| `xdg-desktop-portal-gigas-app` | `error/` | `AppError` use-case error enum |
| `xdg-desktop-portal-gigas-app` | `cancel/` | `CancelToken` cooperative & immediate-callback cancellation primitive |
| `xdg-desktop-portal-gigas-app` | `filechooser/` | (`filechooser` feature) `ScriptRunner` port, `StdScriptRunner`, script resolver, atomic `StateStore`, `HelpFileGuard`, `FileChooserService` |
| `xdg-desktop-portal-gigas` | `error/` | `CliError` wrapping library/config/D-Bus errors with exit codes |
| `xdg-desktop-portal-gigas` | `cli/` | `clap` CLI argument definitions |
| `xdg-desktop-portal-gigas` | `config/` | TOML file discovery, reading, deserialization (`deny_unknown_fields`) |
| `xdg-desktop-portal-gigas` | `settings/` | `cli > config > defaults` resolution + tilde expansion into `Settings` |
| `xdg-desktop-portal-gigas` | `logger/` | `tracing_subscriber` initialization writing to stderr |
| `xdg-desktop-portal-gigas` | `dbus/` | `zbus` connection, name acquisition/replacement, `Request` object, `TokioScriptRunner`, `FileChooser` D-Bus interface |
| `xdg-desktop-portal-gigas` | `app/` | Dispatches `--print-config`, `--check-config`, or D-Bus daemon run |

**Crate rules**: Updated [`crates/README.md`](../crates/README.md) to allow
`xdg-desktop-portal-gigas --> xdg-desktop-portal-gigas-core` and register `tokio` and `zbus`
as restricted libraries allowed only in `xdg-desktop-portal-gigas`.

**Features**: `default = ["filechooser"]`; `filechooser` enables the `FileChooser` domain
module, `FileChooserService` + `tempfile` in `-app`, and the `FileChooser` D-Bus interface
in the binary.

**Dependencies** (ARCHITECTURE.md §10):

| Crate | Version | For | Instead of |
| ----- | ------- | --- | ---------- |
| `thiserror` | `2` | Library and CLI error enums | Hand-written `Display`/`Error` |
| `tempfile` | `3` | Private temp output files, atomic writes, isolated tests | Predictable `/tmp` files |
| `serde` | `1.0` | TOML config deserialization | Manual parser |
| `toml` | `1.2` | TOML parsing in binary `config/` | INI / custom format |
| `clap` | `4.6` | CLI flag parsing in binary `cli/` | Manual `std::env::args` |
| `dirs` | `7.0` | XDG config/state/home directory discovery | Manual env-var plumbing |
| `tracing` | `0.1` | Structured diagnostics across crates | `log` / `eprintln!` |
| `tracing-subscriber` | `0.3` | Stderr log subscriber in binary `logger/` | Custom formatting |
| `tokio` | `1` | Async runtime for `zbus`, signals, and child cancellation | `async-io` + custom signal/process |
| `zbus` | `6.6` | Pure-Rust D-Bus service (`FileChooser`, `Request`, `NameLost`) | `dbus-rs` (C `libdbus`) |

## Risks and unknowns

| Risk | Spike step | Decides |
| ---- | ---------- | ------- |
| `zbus` 6.6 `#[interface]` signature with `OwnedValue` vardicts (`a{sv}`), `ay`/`aay` null-terminated byte arrays, and dynamic `Request` object registration/removal | 3.2 | Exact `zbus` 6.6 signatures and `Request.Close` wiring |
| Isolated D-Bus integration testing inside sandboxed environment (`dbus-daemon --session`) | 4.1 | Reliable private D-Bus test harness in `tests/` without touching user session bus |

## Milestones and steps

Each step is one commit that leaves `scripts/gates.sh` green.

### 1. Core domain layer (`xdg-desktop-portal-gigas-core`)

- [x] 1.1 Portal primitives, errors, and URI codec: add `error/`, `portal/`, `uri/` in
  `xdg-desktop-portal-gigas-core` (removing template `counter`/`greeting` placeholders);
  tests cover percent-encoding/decoding (spaces, UTF-8, `#`, `?`, `%`, non-UTF-8 bytes,
  NUL rejection, relative path rejection) and `PortalResponse` / control-char sanitization;
  done when gates pass at all 3 levels.
- [x] 1.2 FileChooser domain logic: add `filechooser/` behind the `filechooser` Cargo
  feature (`StartDirMode`, `ChooserMode`, request structs, `ScriptInvocation` flags +
  `XDP_GIGAS_*` env builder, output parser, start-dir & save-filename resolution, unique
  help-file naming, `SaveFiles` path traversal protection); unit tests for every rule and
  edge case; done when gates pass at all 3 levels.

### 2. Use-case layer (`xdg-desktop-portal-gigas-app`)

- [x] 2.1 Cancellation token, errors, and FileChooser use cases: replace template
  `clock`/`session` placeholders with `error/`, `cancel/`, and feature-gated `filechooser/`
  (`ScriptRunner` port, `StdScriptRunner`, script resolver checking `~/.config/...` and
  executability, atomic `StateStore` for `last_dir`, `HelpFileGuard` RAII cleanup, and
  `FileChooserService` implementing `open_file`, `save_file`, `save_files`); unit tests with
  hand-written `FakeScriptRunner` in temp dirs covering success, cancel, errors, collision
  avoidance, and `last_dir` persistence; done when gates + stress pass.

### 3. Binary crate: CLI, TOML config, settings, logging, and D-Bus daemon

- [x] 3.1 CLI, TOML config, settings, and logging: add `error/`, `cli/`, `config/`,
  `settings/`, `logger/`, `app/` (`--print-config`, `--check-config`), and
  `examples/config.toml`; unit tests verify `cli > config > defaults`, `deny_unknown_fields`,
  tilde expansion, and `examples/config.toml` == `Settings::default_with_paths`; done when
  gates pass at all 3 levels.
- [x] 3.2 D-Bus server and `FileChooser` + `Request` interfaces: add `dbus/` (`zbus` 6.6
  session/custom bus connection, `--replace`, `NameLost` + SIGTERM/SIGINT graceful exit,
  `Request.Close` cancellation, `TokioScriptRunner`, and `FileChooser` `OpenFile`,
  `SaveFile`, `SaveFiles` with `ay`/`aay` vardict decoding); unit tests for option parsing
  and runner cancellation; done when gates pass at all 3 levels.

### 4. Integration tests, portal templates, examples, hardening, and audit

- [x] 4.1 Integration tests and portal templates: add `data/gigas.portal`,
  `data/org.freedesktop.impl.portal.desktop.gigas.service.in`,
  `data/xdg-desktop-portal-gigas.service.in`, `examples/chooser.sh`, and end-to-end
  integration tests in `crates/xdg-desktop-portal-gigas/tests/` (CLI flags, config
  precedence, and live private `dbus-daemon` tests exercising `OpenFile`, `SaveFile`,
  `SaveFiles`, and `Request.Close` cancellation); done when gates + `scripts/stress.sh 20`
  pass.
- [x] 4.2 Hardening, documentation pass, and audit: verify `ARCHITECTURE.md` §8 checklist,
  update root and crate READMEs + `CHANGELOG.md`, run manual scratch-HOME verification,
  complete `docs/agents/AUDIT.md` → `docs/AUDIT.md`, and run release-prep checks (no tag).

### 5. Modular script-driven portal suite (`Screenshot`, `AppChooser`, `Wallpaper`, `Notification`, `Access`, `Settings`, `Inhibit`)

- [x] 5.1 Shared script invocation & runner infrastructure + 7 new portals across `-core`,
  `-app`, and binary crate: per-portal Cargo features (all 8 in `default`), runtime
  `enabled = true|false` toggles, two-script `Screenshot` (`screenshot.sh` +
  `colorpicker.sh`), static TOML + custom namespaces + optional `settings.sh` for `Settings`,
  `Inhibit` + `Session` lifecycle, generic `examples/*.sh` templates, and Gigas-stack
  `examples/presets/*.sh` presets (`wayshot`/`waysip`, `tofi`, `awww`/`hyprpaper` + `imgvwr`,
  `notred`, `yazi` + `alacritty`, `systemd-inhibit`).

### 6. ScreenCast (waycast) and the `Email`, `Account`, `Print`, `Background` portals

Script contracts (each also in the README's "Script contracts"):
- `screencast.sh` (`Start`): gets `XDP_GIGAS_TYPES` (`monitor,window`),
  `XDP_GIGAS_CURSOR` (`hidden`|`embedded`), `XDP_GIGAS_PERSIST` (`0`|`1`|`2`),
  `XDP_GIGAS_RESTORE` (what it wrote last time, when the app restores), `XDP_GIGAS_OUT`,
  `XDP_GIGAS_APP_ID`. It writes `<monitor|window> <restore text>` to `$XDP_GIGAS_OUT`
  and then streams: the first line on its stdout is the PipeWire node id (`exec waycast
  --pipewire ...`). It runs until `Session.Close`; when it exits, the session closes.
  Exiting before a node id: cancelled (status 0) or failed.
- `email.sh` (`ComposeEmail`): `XDP_GIGAS_TO`, `XDP_GIGAS_CC`, `XDP_GIGAS_BCC`
  (newline-separated), `XDP_GIGAS_SUBJECT`, `XDP_GIGAS_BODY_FILE` (a body can outgrow an
  environment variable), `XDP_GIGAS_ATTACHMENTS_FILE` (newline-separated paths); `cancel`
  in `$XDP_GIGAS_OUT` cancels.
- `account.sh` (`GetUserInformation`): `XDP_GIGAS_REASON`; writes `id=`, `name=`,
  `image=` lines (empty: cancelled).
- `print.sh` (`PreparePrint` then `Print`): `XDP_GIGAS_MODE=prepare` writes the chosen
  settings as `key=value` lines (empty: cancelled); `XDP_GIGAS_MODE=print` gets
  `XDP_GIGAS_FILE` (the document) and `XDP_GIGAS_SETTINGS_FILE` (what `prepare` chose).
- `background.sh`: `XDP_GIGAS_MODE=app-state` writes `<app_id> <background|running|active>`
  lines; `notify` writes `allow`, `forbid` or `allow-once`; `autostart` gets
  `XDP_GIGAS_ENABLE`, `XDP_GIGAS_COMMANDLINE_FILE`, `XDP_GIGAS_DBUS_ACTIVATABLE` and
  creates or removes the autostart entry.

- [x] 6.1 Shared tracker of long-running scripts: `Inhibit`'s `ActiveInhibits` becomes a
  tracker both `Inhibit` and `ScreenCast` use, so shutdown stops every held script.
- [x] 6.2 ScreenCast: `-core` (source types, cursor modes, restore data, invocation, the
  node-id and selection parsers), `-app` (`ScreenCastService` over a `StreamRunner` port
  that keeps the script running after its first stdout line), binary (`ScreenCast` v5 +
  per-session `Session` objects, `Closed` when the script ends), config, templates and the
  `screencast-waycast-tofi.sh` preset (outputs, windows and a waysip region).
- [x] 6.3 Email (`ComposeEmail`), template and `email-xdg-email.sh` preset.
- [x] 6.4 Account (`GetUserInformation`), template and `account-tofi.sh` preset.
- [x] 6.5 Print (`PreparePrint`, `Print`: the document's fd copied to a temp file),
  template and `print-lp.sh` preset.
- [x] 6.6 Background (`GetAppState`, `NotifyBackground`, `EnableAutostart`), template and
  `background-hyprland.sh` preset.

### 7. `Lockdown` and `DynamicLauncher`: every interface xdg-desktop-portal-gtk offers

Script contract (also in the README's "Script contracts"):
- `dynamiclauncher.sh`: `XDP_GIGAS_MODE=prepare` gets `XDP_GIGAS_APP_ID`,
  `XDP_GIGAS_NAME` (the suggested name), `XDP_GIGAS_LAUNCHER_TYPE`
  (`application`|`webapp`), `XDP_GIGAS_TARGET` (a web app's URI), `XDP_GIGAS_EDITABLE_NAME`
  (`1`|`0`) and `XDP_GIGAS_ICON_FILE` (the icon's bytes, when the icon is an image), and
  writes the launcher's name to `$XDP_GIGAS_OUT` (empty: cancelled; a name it may not edit
  stays the suggested one). `XDP_GIGAS_MODE=token` gets `XDP_GIGAS_APP_ID` and writes
  `allow` to give that app an install token (anything else denies it).

- [x] 7.1 Lockdown: the seven `disable-*` properties from `[lockdown]`, across the crates.
- [x] 7.2 DynamicLauncher (`PrepareInstall`, `RequestInstallToken`,
  `SupportedLauncherTypes`), template and `dynamiclauncher-tofi.sh` preset.
- [x] 7.3 Live check on Hyprland: the presets with the real tools, through the user's
  session's `xdg-desktop-portal`.

## Verification

| Milestone | Checked by hand | Measured (scripts/measure.py) |
| --------- | --------------- | ----------------------------- |
| 3 | Release binary in scratch `HOME`/`XDG_*`: `--help`, `--version`, `--print-config`, `--check-config`, bad config exit 2 | — |
| 4 | Release binary started against private `dbus-run-session` calling `OpenFile`, `SaveFile`, `SaveFiles`, and `Request.Close` with `examples/chooser.sh` and custom script | Cold startup (`--print-config` / `--check-config`) time and peak memory |
| 6 | Release binary in a scratch `HOME`: `--check-config` with all 13 portals, `--print-config`, bad config exit 2, introspection of every interface on a private bus, clean `SIGTERM`; the real `xdg-desktop-portal` 1.22.1 frontend on a private bus driving ScreenCast (two sessions, restore token round trip, `Session.Close`), Account and Email into fake scripts; every preset against fake tools. Not done: the presets with the real tools on Hyprland (needs waycast installed and the live session) | — |
| 7 | The user's Hyprland session, `default=gigas` (hyprland kept for GlobalShortcuts, InputCapture), the release build and the presets with the real tools (wayshot, waysip, wayfreeze, waypicker, waycast from their repos; tofi-rs, hyprpaper 0.8, imgvwr, xdg-email), driven through the session's real `xdg-desktop-portal` 1.22.1: Settings, Lockdown (a written `disable-application-handlers` made the frontend refuse `OpenURI`), Inhibit (systemd lists the idle block until `Close`), Notification, Screenshot (frozen region selection), PickColor, DynamicLauncher (`PrepareInstall`; `RequestInstallToken` granted and denied by the script for a registered host app), Account, AppChooser, Wallpaper, Email, Access (asked by the frontend before a non-interactive screenshot), ScreenCast (monitor chosen in tofi, waycast's node returned, waycast gone after `Session.Close`). It found five preset bugs and one icon-shape bug, all fixed. Not done: the frames themselves (GStreamer can't negotiate waycast's DMA-BUF stream and fell back to the webcam); `NotifyBackground` and gigas's token decision for sandboxed apps (no Flatpak apps here; the frontend grants host apps without asking); Print (no CUPS) | — |
| 5 | All 8 portals exercised end-to-end against private `dbus-daemon`, `sh -n` syntax validation across all 18 templates/presets, `--check-config` with enabled and disabled portals, and full `scripts/gates.sh` across all 3 feature levels | — |

## Progress

<!-- One line per landed step: `- [x] 1.1 <step> (<commit>): <note for later steps>`.
Also note plan changes here, with the reason. Newest last. -->
- [x] 1.1 Portal primitives, errors, and URI codec (`9e2e75d`): `CoreError`, `PortalResponse`, `PortalCapability`, `RequestHandle`, `sanitize_text`, RFC 3986 `file://` URI codec; placeholder `counter`/`greeting` kept until Milestone 2/3 replaces `-app` and binary.
- [x] 1.2 FileChooser domain logic: feature-gated `filechooser/` (`StartDirMode`, `ChooserMode`, `ScriptInvocation`, `parse_chooser_output`, `paths` safety/collision rules); workspace crate deps set `default-features = false` so minimal builds truly disable `filechooser`.
- [x] 2.1 Cancellation token, errors, and FileChooser use cases: `AppError`, `CancelToken`, `ScriptRunner` port + `StdScriptRunner`, script resolver, atomic `StateStore`, RAII `HelpFileGuard`, `FileChooserService` (`open_file`, `save_file`, `save_files`), and `FakeScriptRunner` tests (`dep:tracing` gated on `filechooser` for warning-free minimal builds).
- [x] 3.1 CLI, TOML config, settings, and logging: added `cli/`, `config/`, `settings/`, `logger/`, `error/`, `app/` (`--print-config`, `--check-config`), and `examples/config.toml` verified against defaults; removed all template placeholder modules (`counter`, `greeting`, `clock`, `session`, `extra`).
- [x] 3.2 D-Bus server and FileChooser + Request interfaces: `zbus` 6.6 + `tokio` daemon (`org.freedesktop.impl.portal.desktop.gigas`), `OpenFile`, `SaveFile`, `SaveFiles`, `Request.Close` killing running scripts via `TokioScriptRunner`, `NameLost` + `SIGTERM`/`SIGINT` graceful shutdown.
- [x] 4.1 Integration tests and portal templates: added `data/gigas.portal`, D-Bus and systemd service templates, executable `examples/chooser.sh`, expanded `tests/cli.rs`, and isolated private `dbus-daemon` integration tests (`tests/dbus_portal.rs`) covering `OpenFile`, `SaveFile`, `SaveFiles`, `Request.Close`, and `--replace` (passed `stress.sh 20`, 20 x 5 binaries, 0 failures).
- [x] 4.2 Hardening, docs, and audit (`da61567`, `9c063ca`, `904684f`, `f438e62`): updated root/crate READMEs and `CHANGELOG.md`, verified release binary (`4.0 MB`, `1.12 ms` `--print-config`), fixed 3 audit findings (bounded file reads, 200-byte filename cap avoiding `ENAMETOOLONG`, `--print-config` escaping), recorded coverage (`72.33%` lines), and wrote `docs/AUDIT.md`.
- [x] 5.1 Modular portal suite: added `Screenshot` (`Screenshot` + `PickColor`), `AppChooser`, `Wallpaper`, `Notification`, `Access`, `Settings`, and `Inhibit` (+ `Session`) across `-core`, `-app`, and binary crate with per-portal Cargo features, runtime `enabled` toggles, generic `examples/*.sh` templates, and Gigas-stack `examples/presets/*.sh` presets.
- [x] 6.1 Shared tracker of long-running scripts: `dbus/active` (`ActiveScripts`, from `Inhibit`'s `ActiveInhibits`), unit-tested; `ScreenCast` registers its scripts there too.
- [x] 6.2 ScreenCast: core, `-app` `StreamRunner` port, binary `dbus/stream` + `dbus/screencast`, config, template and Hyprland preset; unit + private-bus tests.
- [x] 6.3 Email: `ComposeEmail` across the three crates, `email.sh` template and `email-xdg-email.sh` preset; unit + private-bus tests.
- [x] 6.4 Account: `GetUserInformation` across the three crates, `account.sh` template and `account-tofi.sh` preset; unit + private-bus tests.
- [x] 6.5 Print: `PreparePrint` (settings + one-use token bound to the app) and `Print` (document fd copied to a temp file) across the three crates, `print.sh` template and `print-lp.sh` preset; unit + private-bus tests (a real fd).
- [x] 6.6 Background: `GetAppState`, `NotifyBackground`, `EnableAutostart` across the three crates (no `RunningApplicationsChanged`: nothing watches the compositor), `background.sh` template and `background-hyprland.sh` preset; unit + private-bus tests.
- [x] 7.1 Lockdown: `LockdownSwitches` (core), `LockdownConfig` (app), the seven writable `disable-*` properties (binary; a write stays in memory) from `[lockdown]`; unit + private-bus tests.
- [x] 7.2 DynamicLauncher: `PrepareInstall` (a `GBytesIcon`'s bytes handed to the script as a file, the icon given back to the frontend as a variant holding it), `RequestInstallToken` (denied unless the script writes `allow`), `SupportedLauncherTypes` 3, version 1, across the crates; template and `dynamiclauncher-tofi.sh` preset; unit + private-bus tests. Also: the app crate's `make_executable_script` test helper now builds with `account`, `print` and `background` alone, and the bus-test harness allows the helpers a single portal leaves unused.
- [x] 7.3 Live check on Hyprland (Verification row 7): the tofi presets pass no `--prompt-text` (tofi-rs rejects it); the screenshot and color picker presets use wayfreeze and waypicker; the presets run `wayshot --no-config`; the hyprpaper preset survives 0.8's missing `preload`; `PrepareInstall` returns the icon as the variant the frontend expects.
