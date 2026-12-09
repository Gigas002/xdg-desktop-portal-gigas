# Audit

A whole-application audit of `xdg-desktop-portal-gigas` (2026-12-09, from `58c9da6` through
`22fa9ff`, superseding the `0.1.0` FileChooser-only audit of `da61567`) covering all 8
modular portals (`FileChooser`, `Screenshot`, `AppChooser`, `Wallpaper`, `Notification`,
`Access`, `Settings`, `Inhibit`) in six parts: bugs (§2), performance (§3), security and
robustness (§4), usability (§5), code quality, tests and project hygiene (§6), and
architecture and layers (§7, against [`docs/ARCHITECTURE.md`](ARCHITECTURE.md) and
[`crates/README.md`](../crates/README.md)). §8 lists what was left open, and §9 is the
checklist to re-run the audit.

Each finding says what was found, how serious it is, and what was done: **fixed** (with
the commit), **accepted** (with the reason), or **OK** (checked, nothing to do). Every fix
is its own commit, with a regression test proven to fail without the fix where one can be
written.

Severity: **high** (a crash in normal use, data loss, a broken state, a protocol mismatch
breaking `xdg-desktop-portal`, or a security hole reachable by normal input), **medium**
(wrong behavior in a reachable case, an ignored setting, a large waste of time or memory),
**low** (hardening, polish, or needs an unusual setup).

## 1. Method

Every source module, manifest, CI workflow, shell template, preset script, and doc across
`xdg-desktop-portal-gigas-core`, `xdg-desktop-portal-gigas-app`, and
`xdg-desktop-portal-gigas` was read in full. All 8 exported D-Bus interfaces (plus
`Request` and `Session`) were checked method-by-method, property-by-property, and
signal-by-signal against the system XDG portal XML definitions in
`/usr/share/dbus-1/interfaces/org.freedesktop.impl.portal.*.xml`.

Findings were reproduced using targeted regression tests (verified failing without each fix
via `git stash`), an isolated private `dbus-daemon`, and the stripped release binary
(`target/release/xdg-desktop-portal-gigas`, 5.0 MB) run under `dbus-run-session` +
`busctl --user introspect` in an isolated scratch `HOME`. Real user config, home data, and
the live session D-Bus were never touched.

Checks run:
- `scripts/gates.sh`: `fmt`, `typos`, `crates` (`scripts/check_crates.py`), `deny`
  (`cargo deny check`), `clippy` ×3 levels (`--no-default-features`, default,
  `--all-features`), `test` ×3 levels (104 tests in default/full), and `doc`
  (`RUSTDOCFLAGS="-D warnings"`).
- `scripts/stress.sh 20`: 20 parallel runs of all 5 test binaries (including live private
  `dbus-daemon` tests).
- `scripts/coverage.sh` (`cargo-llvm-cov` with system `llvm-cov` / `llvm-profdata`).
- `scripts/measure.py -n 30`: interleaved release-binary timing and peak RSS.
- Live `dbus-run-session` + `busctl --user introspect org.freedesktop.impl.portal.desktop.gigas /org/freedesktop/portal/desktop` on the release binary.

## 2. Bugs

| Area | Finding | Status |
| ---- | ------- | ------ |
| D-Bus `version` property casing across all portals | `zbus::interface` PascalCased `fn version(&self)` to `Version` instead of the lowercase `version` specified by `/usr/share/dbus-1/interfaces/org.freedesktop.impl.portal.*.xml`. Real `xdg-desktop-portal` queries lowercase `version` and would fall back to v1 behavior. Annotated every portal interface and `SessionInterface` with `#[zbus(property, name = "version")]` and verified via live `busctl --user introspect` and D-Bus tests. | Fixed, high (`22fa9ff`) |
| `Inhibit.CreateMonitor` signature & orphaned inhibitors on shutdown | `CreateMonitor` returned `(u, a{sv})` instead of `u` per `org.freedesktop.impl.portal.Inhibit.xml` (causing `SignatureMismatch` with real `xdg-desktop-portal`), lacked the `StateChanged` signal, did not validate `inhibit.sh` upfront, and left active `inhibit.sh` subprocesses orphaned when the daemon exited on `SIGTERM`/`SIGINT`/`NameLost` (`--replace`). Fixed signature, added `StateChanged`, validated script upfront, and added `ActiveInhibits::cancel_and_wait` so every active inhibitor subprocess is killed and reaped before exit. | Fixed, high (`a41f2a2`) |
| `Notification` v2 `SupportedOptions` & GLib `GIcon` `(sv)` icons | `NotificationInterface` advertised `version = 2` without exposing the required `SupportedOptions` (`a{sv}`) property, and silently dropped GLib serialized `GIcon` `(sv)` icons (`("themed", as)` / `("file", s)`) sent by GTK/Flatpak/Electron apps. Added `SupportedOptions` and `(sv)` `GIcon` decoding. | Fixed, high (`56e462a`) |
| `SIGPIPE` killing verbose portal scripts | Both `TokioScriptRunner` and `StdScriptRunner` called `stderr.take(16 KiB)` and dropped the read-end of the stderr pipe, sending `SIGPIPE` (exit 141) to any script writing >16 KiB to stderr (e.g. under `--log-level debug` with `set -x`). Now drains remaining stderr to `sink()` past the 16 KiB capture cap. | Fixed, medium (`8a0b4ed`) |
| `Screenshot` predictable filename collisions & orphan files | `ScreenshotService::screenshot` generated predictable `screenshot-<pid>-<seq>.png` filenames (colliding across restarts) and left orphan partial PNG files in `save_dir` when cancelled or failing. Replaced with unique RAII `NamedTempFile` (`screenshot-XXXXXX.png`) kept only on success when returned. | Fixed, medium (`24d4034`) |
| `Settings` floating-point namespace values | `[settings.namespaces.*]` rejected TOML floats (such as `org.gnome.desktop.interface` `text-scaling-factor = 1.25`). Added finite `SettingValue::F64(f64)` (`d`) support in TOML config, `settings.sh`, and D-Bus encoding, and verified `accent-color` `(ddd)` + `f64` over D-Bus. | Fixed, medium (`bf95673`) |
| Overlong `SaveFile` suggested filenames | Capped to 200 UTF-8 bytes on a char boundary while preserving short extensions (≤32 bytes) to avoid `ENAMETOOLONG` (from `0.1.0` audit). | Fixed, medium (`904684f`) |
| `SaveFile` help-file cleanup & atomic `last_dir` state | `O_CREAT \| O_EXCL` with RAII `HelpFileGuard`; atomic temp-file + rename writes in `StateStore`. | OK |

## 3. Performance

Measured on the stripped release binary (`5.0 MB` with all 8 portals compiled in) in an
isolated scratch `HOME` with `examples/config.toml` and all 9 example templates, 30
interleaved runs after 2 warm-up runs (`scripts/measure.py`):

| Scenario | Base (`58c9da6`) | Final (`bf95673`) | Peak RSS (median) | Status |
| -------- | ---------------- | ----------------- | ----------------- | ------ |
| `--print-config` | 1.07 ms (min 0.92 ms) | 1.06 ms (min 0.89 ms) | 3.6 MB → 5.4 MB | OK |
| `--check-config` (all 8 portals) | 1.10 ms (min 0.95 ms) | 1.03 ms (min 0.88 ms) | 3.5 MB → 5.3 MB | OK |

Not measured: interactive script latency (dominated by external tools like `yazi`, `wayshot`,
`waysip`, `tofi`, `awww`, `imgvwr`).

## 4. Security and robustness

| Area | Finding | Status |
| ---- | ------- | ------ |
| Preset CLI option injection on leading `-` | `notification-notred.sh` and `filechooser-yazi-alacritty.sh` passed user-supplied titles/paths without `--`, allowing titles or paths starting with `-` to be parsed as CLI flags. Added `--` option separators. | Fixed, medium (`56e462a`) |
| Unbounded output & state reads | All script output reads (`FileChooser`, `Screenshot`, `AppChooser`, `Wallpaper`, `Access`, `Settings`) use `read_bounded_output` (16 MiB cap); `last_dir` capped at 64 KiB; stderr capture capped at 16 KiB while draining to sink. | OK |
| Terminal escapes in `--print-config` | All printed paths, modes, and `[<portal>.env]` values use Rust Debug escaping (`{:?}`). | OK |
| Untrusted D-Bus text, URIs, and filenames | Text fields pass through `sanitize_text` (strips ASCII control chars/NUL, bounded to 4096 bytes); `Wallpaper` decodes and validates absolute `file://` URIs; `SaveFile`/`SaveFiles` strip traversal segments; scripts run via direct `execve` (never through a shell). | OK |
| Temporary files | Per-request `NamedTempFile` (`0600`, RAII drop cleanup) for script output, choices lists, save help files, and screenshot targets. | OK |
| Unsafe code | `#![forbid(unsafe_code)]` enforced workspace-wide; pure-Rust D-Bus (`zbus`). | OK |
| Dependencies | `cargo deny check` passed (`advisories ok, bans ok, licenses ok, sources ok`). Zero new external crates added for the 7 new portals. Transitive warnings (`syn` v2/v3 duplicate, `serde 1.0.229` yanked in lockfile) are upstream/pre-existing; `deny` gate passes. | OK |

## 5. Usability

| Area | Finding | Status |
| ---- | ------- | ------ |
| Unknown config keys | `FileConfig` and all 8 portal config sections use `#[serde(deny_unknown_fields)]`; typos fail with exit code `2` naming the config file and key. | OK |
| Runtime portal toggles | Every portal section supports `enabled = true \| false`; disabled portals are neither exported on D-Bus nor required to have scripts present during `--check-config`. | OK |
| Error messages | Every `CoreError`, `AppError`, and `CliError` names its offending path, option, line number, or searched directories. | OK |
| Pipe handling | Closed stdout (`BrokenPipe`, e.g. `--print-config \| head -n 1`) exits `0`. | OK |
| Examples, presets, and docs | `examples/config.toml` is verified by a unit test against `Settings::default_with_paths`; all 9 generic templates and 9 Gigas-stack presets are verified with `sh -n`; `--check-config` is tested with all templates and with disabled portals. | OK |

## 6. Code quality, tests and hygiene

| Area | Finding | Status |
| ---- | ------- | ------ |
| Coverage | Workspace totals: **63.47% lines**, **60.20% regions** (`scripts/coverage.sh`, 104 tests across 5 test binaries). Core domain modules sit at 85%–100%; app services at 70%–93%. `main.rs` and the `dbus/*` interface adapters show 0% in `llvm-cov` because `tests/cli.rs` and `tests/dbus_portal.rs` intentionally call `Command::env_clear()` for isolation (stripping `LLVM_PROFILE_FILE`), even though those integration tests exercise all 8 D-Bus interfaces end-to-end. | OK |
| Gates | `fmt`, `typos`, `crates`, `deny`, `clippy` ×3, `test` ×3, and `doc` pass with zero warnings across minimal, default, and full feature levels. | OK |
| Flaky tests | `scripts/stress.sh 20` passed (`20 x 5 binaries, failures: 0`) with zero sleeps or wall-clock assertions. | OK |
| Workspace hygiene | No stray `*.profraw`, `lcov.info`, or probe files tracked in git. | OK |

## 7. Architecture and layers

| Area | Finding | Status |
| ---- | ------- | ------ |
| Per-crate README drift | `crates/xdg-desktop-portal-gigas-{core,app}/README.md` and `crates/xdg-desktop-portal-gigas/README.md` still documented only `filechooser`. Updated all three to document all 8 portals and features. | Fixed, low (`641d664`) |
| Crate rules | `scripts/check_crates.py` passes (`3 crates follow crates/README.md`); `crates/README.md` diagram, table, restricted libraries (`tokio`, `zbus`, `clap`, `dirs`, `toml`, `tracing-subscriber`), and ownership table match manifests and code. | OK |
| Domain | `xdg-desktop-portal-gigas-core` has zero IO, D-Bus, async, clock, or file-format dependencies. | OK |
| Use cases | `xdg-desktop-portal-gigas-app` owns all 8 portal services, script resolution, atomic state store, help-file lifecycle, and `ScriptRunner`/`CancelToken` ports; never sees `Cli`, TOML, or D-Bus. | OK |
| Ports and fakes | `ScriptRunner` behind a trait with hand-written fakes in tests; no mock libraries. | OK |
| Docs | `README.md`, per-crate `README.md`, `crates/README.md`, `CHANGELOG.md`, `docs/PLAN.md`, and `docs/DECISIONS.md` agree with each other and with the code. | OK |

## 8. Left open

- **File filters (`filters` / `current_filter`) and custom `choices` widgets.** `OpenFile` /
  `SaveFile` / `AccessDialog` log unsupported D-Bus options (`filters`, `choices`) at
  `debug` level and ignore them.
- **Screenshot v3 `AvailableTargets` / `target` option.** `ScreenshotInterface` cleanly
  advertises `version = 2` (matching v2 `Screenshot` + `PickColor`); v3 target selection can
  be added later if desired.
- **Live `Settings.SettingChanged` config hot-reload.** Static `[settings]` values are read
  at startup (and `settings.sh` runs per-read when configured); live file-watching to emit
  `SettingChanged` automatically on `config.toml` edits is not yet implemented.
- **Lockfile `serde 1.0.229` yanked warning.** `cargo deny check` reports a non-fatal
  warning on `serde 1.0.229` in `Cargo.lock`; updating `Cargo.lock` via `cargo update -p
  serde` when convenient will silence it.

## 9. Re-running the audit

```sh
scripts/gates.sh
scripts/stress.sh 20
LLVM_COV=/usr/bin/llvm-cov LLVM_PROFDATA=/usr/bin/llvm-profdata scripts/coverage.sh

cargo build --release --locked
scratch=$(mktemp -d)
mkdir -p "$scratch/.config/xdg-desktop-portal-gigas"
cp examples/config.toml examples/*.sh "$scratch/.config/xdg-desktop-portal-gigas/"
chmod +x "$scratch/.config/xdg-desktop-portal-gigas/"*.sh
scripts/measure.py -n 30 \
  --env HOME="$scratch" \
  --env XDG_CONFIG_HOME="$scratch/.config" \
  --env XDG_STATE_HOME="$scratch/.local/state" \
  --env XDG_CACHE_HOME="$scratch/.cache" \
  "print-config=./target/release/xdg-desktop-portal-gigas --print-config" \
  "check-config=./target/release/xdg-desktop-portal-gigas --check-config"
env -i PATH="$PATH" HOME="$scratch" XDG_CONFIG_HOME="$scratch/.config" \
  XDG_STATE_HOME="$scratch/.local/state" XDG_CACHE_HOME="$scratch/.cache" \
  dbus-run-session -- sh -c \
  './target/release/xdg-desktop-portal-gigas & pid=$!; sleep 0.2; busctl --user introspect org.freedesktop.impl.portal.desktop.gigas /org/freedesktop/portal/desktop; kill -TERM "$pid"; wait "$pid"'
rm -rf "$scratch"
```
