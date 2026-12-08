# Changelog

All notable changes to this project will be documented in this file.

## [Unreleased]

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
