# Changelog

All notable changes to this project will be documented in this file.

## [Unreleased]

### Changed

- Tags no longer publish to crates.io for now: a release is on GitHub only.

## [0.4.0] - 2026-12-13

### Added

- `org.freedesktop.impl.portal.Lockdown` (feature `lockdown`): the seven `disable-*`
  properties from a static `[lockdown]` section in `config.toml` (nothing locked by
  default).
- `org.freedesktop.impl.portal.DynamicLauncher` (feature `dynamiclauncher`):
  `PrepareInstall` confirms a launcher through `dynamiclauncher.sh`, which also decides per
  app on `RequestInstallToken`; template `examples/dynamiclauncher.sh` and preset
  `dynamiclauncher-tofi.sh` (tokens only for `XDP_GIGAS_TRUSTED_APPS`).

### Fixed

- The tofi presets (access, account, appchooser, background, print, screencast, wallpaper)
  no longer pass `--prompt-text`, which tofi-rs rejects, so they failed before showing a
  menu; each menu entry now says what it asks.
- The screenshot preset froze the screen with `waysip --freeze` and the color picker read
  the pixel with `wayshot --color`; both flags left those tools when they were split, so
  both presets cancelled at once. They now use `wayfreeze -- waysip -d` and
  `waysip -p | waypicker -f hex`; `colorpicker-wayshot.sh` is now
  `colorpicker-waypicker.sh`.
- The screenshot and screencast presets run `wayshot --no-config`: a personal or older
  `~/.config/wayshot/config.toml` made every portal screenshot fail.
- The hyprpaper wallpaper preset no longer fails on hyprpaper 0.8, which rejects
  `preload`; it still preloads for older hyprpaper.

## [0.3.0] - 2026-12-13

### Added

- `org.freedesktop.impl.portal.ScreenCast` (feature `screencast`): `screencast.sh` picks a
  monitor, a region or a window and streams it (the first stdout line is the PipeWire node
  id), with restore tokens, hidden or embedded cursor, and `Session.Close`; template
  `examples/screencast.sh` and preset `screencast-waycast-tofi.sh` (waycast, wayshot,
  waysip, tofi).
- `org.freedesktop.impl.portal.Email` (feature `email`): `ComposeEmail` hands recipients,
  subject, body and local attachments to `email.sh`; template `examples/email.sh` and preset
  `email-xdg-email.sh` (xdg-utils).
- `org.freedesktop.impl.portal.Account` (feature `account`): `GetUserInformation` returns
  the `id`, `name` and `image` that `account.sh` shares; template `examples/account.sh` and
  preset `account-tofi.sh` (passwd name and `~/.face`).
- `org.freedesktop.impl.portal.Print` (feature `print`): `PreparePrint` returns the settings
  `print.sh` chooses with a token; `Print` copies the document to a file and runs `print.sh`
  with the token's settings; template `examples/print.sh` and preset `print-lp.sh` (CUPS
  `lp`, tofi).
- `org.freedesktop.impl.portal.Background` (feature `background`): `GetAppState`,
  `NotifyBackground` and the deprecated `EnableAutostart` through `background.sh`; template
  `examples/background.sh` and preset `background-hyprland.sh` (hyprctl, tofi,
  `~/.config/autostart`).

## [0.2.0] - 2026-12-09

### Added

- Seven new modular, Cargo-feature-gated XDG desktop portal backends (all 8 enabled in
  `default`) with runtime `enabled = true | false` toggles per section in `config.toml`:
  - `org.freedesktop.impl.portal.Screenshot` (`Screenshot` via `screenshot.sh` and
    `PickColor` via `colorpicker.sh`, supporting `#RRGGBB`, `#RRGGBBAA`, `rgb(...)`, and
    normalized float RGB outputs).
  - `org.freedesktop.impl.portal.AppChooser` (`ChooseApplication` and `UpdateChoices` via
    `appchooser.sh`).
  - `org.freedesktop.impl.portal.Wallpaper` (`SetWallpaperURI` via `wallpaper.sh` with
    `set-on` and `show-preview` confirmation support).
  - `org.freedesktop.impl.portal.Notification` (`AddNotification`, `RemoveNotification`, and
    `ActionInvoked` signal via `notification.sh`).
  - `org.freedesktop.impl.portal.Access` (`AccessDialog` via `access.sh`).
  - `org.freedesktop.impl.portal.Settings` (`ReadAll`, `Read`, `ReadOne`, and
    `SettingChanged` signal) backed by static `[settings]` appearance keys (`color_scheme`,
    `accent_color`, `contrast`), arbitrary `[settings.namespaces.<ns>]` maps (e.g.
    `org.gnome.desktop.interface`), and an optional `settings.sh` dynamic override script.
  - `org.freedesktop.impl.portal.Inhibit` (`Inhibit`, `CreateMonitor`, `QueryEndResponse`,
    and `org.freedesktop.impl.portal.Session.Close`) holding `inhibit.sh` until
    `Request.Close`.
- Generic script templates (`examples/screenshot.sh`, `examples/colorpicker.sh`,
  `examples/appchooser.sh`, `examples/wallpaper.sh`, `examples/notification.sh`,
  `examples/access.sh`, `examples/inhibit.sh`, `examples/settings.sh`).
- Ready-to-use presets in `examples/presets/` (`filechooser-yazi-alacritty.sh`,
  `screenshot-wayshot-waysip.sh`, `colorpicker-wayshot.sh`, `appchooser-tofi.sh`,
  `wallpaper-awww-imgvwr.sh`, `wallpaper-hyprpaper-imgvwr.sh`, `notification-notred.sh`,
  `access-tofi.sh`, `inhibit-systemd.sh`).
- End-to-end private `dbus-daemon` integration tests covering all 8 portals and runtime
  `enabled = false` toggling.

### Changed

- Updated `data/gigas.portal` and `examples/config.toml` to expose all 8 portal interfaces.
- Added `version` D-Bus property (`4`) to `org.freedesktop.impl.portal.FileChooser` and
  runtime `filechooser.enabled` toggle.
- `--check-config` now validates scripts only for enabled portals and reports disabled
  portals cleanly.

### Fixed

- Fixed `org.freedesktop.impl.portal.Inhibit.CreateMonitor` D-Bus return signature to match
  the XDG spec (`u` instead of `(ua{sv})`), added the `StateChanged` signal, validated
  `inhibit.sh` upfront in `Inhibit`, and cancelled all active inhibit subprocesses on
  daemon shutdown (`SIGTERM`, `SIGINT`, or `NameLost`) so `--replace` / shutdown never hangs.
- Added the `SupportedOptions` D-Bus property required by `Notification` v2, added GLib
  serialized `GIcon` (`(sv)` themed/file) decoding for `AddNotification` icons, and added
  `--` option separators before user-controlled arguments in `notification-notred.sh` and
  `filechooser-yazi-alacritty.sh`.
- Drained remaining child `stderr` bytes to sink past the 16 KiB capture cap in both
  `TokioScriptRunner` and `StdScriptRunner` so verbose scripts (such as `--log-level debug`
  traces) never receive `SIGPIPE`.
- Replaced predictable `screenshot-<pid>-<seq>.png` filenames in `ScreenshotService` with
  unique RAII `NamedTempFile` targets in `screenshot.save_dir` that are cleaned up
  automatically on cancel, failure, or custom-path output and kept only on success.
- Added finite `f64` (`d`) setting value support in `[settings.namespaces.*]` and
  `settings.sh` (e.g. `org.gnome.desktop.interface` `text-scaling-factor`).
- Fixed D-Bus `version` property casing across all portal interfaces and `Session` to export
  lowercase `version` per XDG portal XML specifications (instead of `zbus`'s PascalCase
  `Version` default).

## [0.1.0] - 2026-12-08

### Added

- Initial `xdg-desktop-portal-gigas` workspace (`-core`, `-app`, binary) licensed under
  `GPL-3.0-or-later` with per-capability Cargo feature `filechooser` (enabled by default).
- Full `org.freedesktop.impl.portal.FileChooser` D-Bus backend (`OpenFile`, `SaveFile`,
  `SaveFiles`) and `org.freedesktop.impl.portal.Request.Close` subprocess cancellation via
  `zbus` 6.6 and `tokio`.
- Script-driven chooser execution searching `~/.config/xdg-desktop-portal-gigas/` and
  `~/.config/xdg-desktop-portal-gigas/scripts/` with clean CLI flags and `XDP_GIGAS_*`
  environment variables (no hardcoded file manager or terminal).
- Strict TOML configuration (`~/.config/xdg-desktop-portal-gigas/config.toml`) with
  `deny_unknown_fields`, tilde expansion, `CLI > config.toml > defaults` precedence,
  `--print-config`, `--check-config`, `--replace`, and `--bus-address`.
- Starting directory modes (`suggested`, `default`, `last` with atomic `last_dir` state
  persistence) and optional RAII-cleaned save placeholder help files.
- Integration templates (`data/gigas.portal`, D-Bus and systemd user service templates),
  `examples/config.toml`, generic `examples/chooser.sh`, and isolated private `dbus-daemon`
  integration tests.
- GitHub issue forms (`bug_report.yml`, `feature_request.yml`, `config.yml`) and pull
  request template (`.github/PULL_REQUEST_TEMPLATE.md`).

### Fixed

- Bound reads of chooser script output files (16 MiB) and `last_dir` state files (64 KiB)
  to prevent unbounded memory allocation on malformed or oversized files.
- Cap sanitized `SaveFile` and `SaveFiles` filenames to 200 UTF-8 bytes (preserving short
  extensions) to prevent `ENAMETOOLONG` errors when creating save placeholder files.
- Escape quotes and control characters when printing settings via `--print-config`.
