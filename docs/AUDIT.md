# Audit

A whole-application audit of `xdg-desktop-portal-gigas` (2026-12-08, from `da61567`) in six
parts: bugs (§2), performance (§3), security and robustness (§4), usability (§5), code
quality, tests and project hygiene (§6), and architecture and layers (§7, against
[`docs/ARCHITECTURE.md`](ARCHITECTURE.md) and [`crates/README.md`](../crates/README.md)). §8
lists what was left open, and §9 is the checklist to re-run the audit.

Each finding says what was found, how serious it is, and what was done: **fixed** (with
the commit), **accepted** (with the reason), or **OK** (checked, nothing to do). Every fix
is its own commit, with a regression test that fails without it where one can be written.

Severity: **high** (a crash in normal use, data loss, a broken state, a security hole
reachable by normal input), **medium** (wrong behavior in a reachable case, an ignored
setting, a large waste of time or memory), **low** (hardening, polish, or needs an unusual
setup).

## 1. Method

Every source module, manifest, CI workflow, example file, and doc across
`xdg-desktop-portal-gigas-core`, `xdg-desktop-portal-gigas-app`, and
`xdg-desktop-portal-gigas` was read in full. Findings were reproduced using targeted unit
and integration regression tests and the stripped release binary (`target/release/xdg-desktop-portal-gigas`,
4.0 MB) in an isolated scratch `HOME` (`XDG_CONFIG_HOME` / `XDG_STATE_HOME` pointed at temp
dirs) and an isolated private `dbus-daemon`. Real user config, home data, and the live
session D-Bus were never touched.

Checks run:
- `scripts/gates.sh`: `fmt`, `typos`, `crates` (`scripts/check_crates.py`), `deny`
  (`cargo deny check`), `clippy` ×3 levels (`--no-default-features`, default,
  `--all-features`), `test` ×3 levels, and `doc` (`RUSTDOCFLAGS="-D warnings"`).
- `scripts/stress.sh 20`: 20 parallel runs of all 5 test binaries (including live private
  `dbus-daemon` tests).
- `scripts/coverage.sh` (`cargo-llvm-cov` with system `llvm-cov` / `llvm-profdata`).
- `scripts/measure.py -n 30`: interleaved release-binary timing and peak RSS.

## 2. Bugs

| Area | Finding | Status |
| ---- | ------- | ------ |
| Overlong `SaveFile` suggested filenames | `sanitize_filename` previously allowed up to 4096 bytes (`MAX_SANITIZED_TEXT_LEN`), exceeding Linux `NAME_MAX` (255 bytes). Creating a save placeholder file for a 400-byte `current_name` failed with `Os { code: 36, kind: InvalidFilename, message: "File name too long" }`. Now capped to 200 UTF-8 bytes on a char boundary while preserving short extensions (≤32 bytes). | Fixed, medium (`904684f`) |
| `SaveFile` help-file cleanup | Created with `O_CREAT \| O_EXCL` (`create_new`) and wrapped in RAII `HelpFileGuard`; deleted automatically on cancel, error, directory target, or selection of a different path; kept only when the placeholder itself is selected. | OK |
| `Request.Close` cancellation | `TokioScriptRunner` cancels running scripts via `tokio::select!` on `CancelToken` + `child.kill().await` with `kill_on_drop(true)`. Verified end-to-end against private `dbus-daemon`. | OK |
| Atomic `last_dir` state persistence | `StateStore::write_last_dir` writes a `NamedTempFile` in the same state directory and atomically persists (renames) it; interrupted writes cannot corrupt existing state. | OK |

## 3. Performance

Measured on the stripped release binary (`4.0 MB`) in an isolated scratch `HOME` with
`examples/config.toml` and `examples/chooser.sh`, 30 interleaved runs after 2 warm-up runs
(`scripts/measure.py`):

| Scenario | Base (`da61567`) | Final (`f438e62`) | Peak RSS (median) | Status |
| -------- | ---------------- | ----------------- | ----------------- | ------ |
| `--print-config` | 1.12 ms (min 0.96 ms) | 1.12 ms (min 0.95 ms) | 5.3 MB → 5.2 MB | OK |
| `--check-config` | 1.13 ms (min 0.98 ms) | 1.13 ms (min 0.96 ms) | 5.3 MB → 4.6 MB | OK |

Not measured: interactive chooser script latency (dominated by the user's external terminal
emulator and file manager process).

## 4. Security and robustness

| Area | Finding | Status |
| ---- | ------- | ------ |
| Unbounded chooser output & state reads | `FileChooserService` (`open_file`, `save_file`, `save_files`) and `StateStore::read_last_dir` previously called unbounded `fs::read`. A misbehaving script writing huge output or a corrupted `last_dir` could allocate unbounded memory. Replaced with `Read::take`-bounded reads (16 MiB for chooser output returning `AppError::OutputTooLarge`, 64 KiB for `last_dir`). | Fixed, medium (`9c063ca`) |
| Terminal escapes in `--print-config` | `app::print_config` previously interpolated paths and `[filechooser.env]` values raw inside `"..."`, allowing unescaped quotes or ANSI control characters (`\x1b`, `\x07`) to reach stdout. Now rendered with Rust Debug escaping (`{:?}`). | Fixed, low (`f438e62`) |
| Untrusted D-Bus text & filenames | `title`, `app_id`, `accept_label` pass through `sanitize_text` (strips ASCII control chars including ESC/NUL, bounded to 4096 bytes); `SaveFile`/`SaveFiles` strip directory components and `..` traversal segments; scripts are executed directly via `execve` (never through a shell). | OK |
| Temporary output files | Per-request `NamedTempFile` (`0600`, auto-removed on drop) instead of predictable `/tmp` paths. | OK |
| Unsafe code | `#![forbid(unsafe_code)]` enforced workspace-wide; pure-Rust D-Bus (`zbus`). | OK |
| Dependencies | `cargo deny check` passed (`advisories ok, bans ok, licenses ok, sources ok`). Transitive duplicate warning for `syn` (v2.0.119 from `tracing-attributes` vs v3.0.10 from `clap`/`serde`/`zbus`/`thiserror`) is upstream and benign. | OK |

## 5. Usability

| Area | Finding | Status |
| ---- | ------- | ------ |
| Unknown config keys | `FileConfig` and `FileChooserFileConfig` use `#[serde(deny_unknown_fields)]`; typos fail with exit code `2` naming the config file and unknown key. | OK |
| Error messages | Every `CoreError`, `AppError`, and `CliError` names its offending path, option, line number, or searched directories. | OK |
| Pipe handling | Closed stdout (`BrokenPipe`, e.g., `--print-config \| head -n 1`) exits `0`. | OK |
| Examples and docs | `examples/config.toml` is verified by a unit test against `Settings::default_with_paths`; `examples/chooser.sh` is verified with `sh -n`, `--check-config`, and end-to-end over private D-Bus. | OK |

## 6. Code quality, tests and hygiene

| Area | Finding | Status |
| ---- | ------- | ------ |
| Coverage | Workspace totals: **72.33% lines**, **68.32% regions** (`scripts/coverage.sh`). Core domain modules sit at 82%–100%; app use cases at 66%–93%. `main.rs` and `dbus/mod.rs` show 0% in `llvm-cov` because `tests/cli.rs` and `tests/dbus_portal.rs` intentionally call `Command::env_clear()` for isolation (which strips `LLVM_PROFILE_FILE`), even though those integration tests exercise them end-to-end. | OK |
| Gates | `fmt`, `typos`, `crates`, `deny`, `clippy` ×3, `test` ×3, and `doc` pass with zero warnings across minimal, default, and full feature levels. | OK |
| Flaky tests | `scripts/stress.sh 20` passed (`20 x 5 binaries, failures: 0`) with zero sleeps or wall-clock assertions. | OK |
| Workspace hygiene | All template placeholders removed; no stray `*.profraw`, `lcov.info`, or probe files in the repository. | OK |

## 7. Architecture and layers

| Area | Finding | Status |
| ---- | ------- | ------ |
| Crate rules | `scripts/check_crates.py` passes (`3 crates follow crates/README.md`); `crates/README.md` diagram, table, restricted libraries (`tokio`, `zbus`, `clap`, `dirs`, `toml`, `tracing-subscriber`), and ownership table match manifests and code. | OK |
| Domain | `xdg-desktop-portal-gigas-core` has zero IO, D-Bus, async, clock, or file-format dependencies. | OK |
| Use cases | `xdg-desktop-portal-gigas-app` owns `FileChooserService`, script resolution, atomic state store, help-file lifecycle, and `ScriptRunner`/`CancelToken` ports; never sees `Cli`, TOML, or D-Bus. | OK |
| UI | Headless daemon (`--ui none`); no UI crates. | OK |
| Ports and fakes | `ScriptRunner` behind a trait with hand-written `FakeScriptRunner` in `testing.rs`; no mock libraries. | OK |
| Docs | `README.md`, per-crate `README.md`, `crates/README.md`, `CHANGELOG.md`, `docs/PLAN.md`, and `docs/DECISIONS.md` agree with each other and with the code. | OK |

## 8. Left open

- **File filters (`filters` / `current_filter`) and custom `choices` widgets.** `OpenFile` /
  `SaveFile` currently log unsupported D-Bus options (`filters`, `choices`) at `debug` level
  and ignore them, matching terminal file manager limitations. If desired later, filter
  globs can be forwarded via `XDP_GIGAS_FILTERS` without breaking existing scripts.
- **Additional portal interfaces.** Only `org.freedesktop.impl.portal.FileChooser` is
  implemented in `0.1.0`; future portals (`Screenshot`, `Settings`, `OpenURI`, etc.) can be
  added as independent Cargo features alongside `filechooser`.
- **Per-desktop config fallback (`$XDG_CURRENT_DESKTOP.toml`).** Currently reads a single
  `~/.config/xdg-desktop-portal-gigas/config.toml` (plus `--config` and `--no-config`) per
  `ARCHITECTURE.md` §3.3.

## 9. Re-running the audit

```sh
scripts/gates.sh
scripts/stress.sh 20
LLVM_COV=/usr/bin/llvm-cov LLVM_PROFDATA=/usr/bin/llvm-profdata scripts/coverage.sh

cargo build --release --locked
scratch=$(mktemp -d)
mkdir -p "$scratch/.config/xdg-desktop-portal-gigas"
cp examples/config.toml examples/chooser.sh "$scratch/.config/xdg-desktop-portal-gigas/"
chmod +x "$scratch/.config/xdg-desktop-portal-gigas/chooser.sh"
scripts/measure.py -n 30 \
  --env HOME="$scratch" \
  --env XDG_CONFIG_HOME="$scratch/.config" \
  --env XDG_STATE_HOME="$scratch/.local/state" \
  "print-config=./target/release/xdg-desktop-portal-gigas --print-config" \
  "check-config=./target/release/xdg-desktop-portal-gigas --check-config"
rm -rf "$scratch"
```
