# xdg-desktop-portal-gigas

An extensible Linux [`xdg-desktop-portal`](https://github.com/flatpak/xdg-desktop-portal)
backend written in Rust, configured in TOML.

Currently implements the `org.freedesktop.impl.portal.FileChooser` backend (`OpenFile`,
`SaveFile`, `SaveFiles`, and `org.freedesktop.impl.portal.Request.Close` cancellation) by
invoking user-provided scripts in `~/.config/xdg-desktop-portal-gigas/` — no terminal
emulator or file manager is hardcoded in the binary. Each portal capability is gated behind
its own Cargo feature (`filechooser` in `default`) so additional portals can be added
cleanly over time.

## Features

- Full `org.freedesktop.impl.portal.FileChooser` support:
  - `OpenFile` (single file, multiple files, directory selection)
  - `SaveFile` (with optional temporary save placeholder/help file and RAII cleanup)
  - `SaveFiles` (batch directory selection with traversal sanitization and collision avoidance)
- Immediate subprocess cancellation on `org.freedesktop.impl.portal.Request.Close`
- Script-driven: calls your executable script in `~/.config/xdg-desktop-portal-gigas/` with
  structured `XDP_GIGAS_*` environment variables and explicit CLI flags (never through a
  shell string)
- Starting directory modes (`suggested`, `default`, `last` persisted atomically in
  `$XDG_STATE_HOME/xdg-desktop-portal-gigas/last_dir`)
- Strict TOML configuration (`deny_unknown_fields`) with `CLI > config.toml > defaults`
  precedence
- Pure-Rust D-Bus (`zbus`, `#![forbid(unsafe_code)]`), `--replace` / `NameLost` handover,
  and graceful `SIGTERM`/`SIGINT` shutdown

## Install

### Build from source

```sh
cargo build --release
```

Install the binary (typically into `/usr/local/libexec` or `/usr/lib`) and the integration
files from [`data/`](data/):

```sh
install -Dm755 target/release/xdg-desktop-portal-gigas /usr/local/libexec/xdg-desktop-portal-gigas
install -Dm644 data/gigas.portal /usr/share/xdg-desktop-portal/portals/gigas.portal
sed 's|@libexecdir@|/usr/local/libexec|g' data/org.freedesktop.impl.portal.desktop.gigas.service.in \
  > /usr/share/dbus-1/services/org.freedesktop.impl.portal.desktop.gigas.service
sed 's|@libexecdir@|/usr/local/libexec|g' data/xdg-desktop-portal-gigas.service.in \
  > /usr/lib/systemd/user/xdg-desktop-portal-gigas.service
```

Configure `xdg-desktop-portal` to prefer `gigas` for `FileChooser` in
`~/.config/xdg-desktop-portal/portals.conf`:

```ini
[preferred]
org.freedesktop.impl.portal.FileChooser=gigas
```

Then restart the portal service:

```sh
systemctl --user daemon-reload
systemctl --user restart xdg-desktop-portal.service
```

## Configuration

Copy [`examples/config.toml`](examples/config.toml) to
`~/.config/xdg-desktop-portal-gigas/config.toml` and copy
[`examples/chooser.sh`](examples/chooser.sh) to
`~/.config/xdg-desktop-portal-gigas/chooser.sh` (`chmod +x`), then customize `chooser.sh`
for your preferred terminal and file manager.

| Key | Default | Meaning | CLI override |
| --- | ------- | ------- | ------------ |
| `log_level` | `"warn"` | Log verbosity: `error`, `warn`, `info`, `debug`, `trace` | `-l, --log-level` |
| `filechooser.script` | `"chooser.sh"` | Script filename (searched in `~/.config/xdg-desktop-portal-gigas/` then `.../scripts/`) or explicit path (`~` supported) | — |
| `filechooser.default_dir` | `"~"` | Fallback directory when suggested or last directory is unavailable | — |
| `filechooser.open_mode` | `"suggested"` | Starting directory mode for `OpenFile`: `suggested`, `default`, `last` | — |
| `filechooser.save_mode` | `"suggested"` | Starting directory mode for `SaveFile`/`SaveFiles`: `suggested`, `default`, `last` | — |
| `filechooser.create_help_file` | `true` | Create a temporary placeholder file with save instructions for `SaveFile` | — |
| `filechooser.env` | `{}` | Extra environment variables passed to the chooser script | — |

Unknown keys in `config.toml` are rejected with exit code `2` so typos are never silently
ignored.

## Chooser script contract

The portal invokes your script directly (`execve`, never via a shell) and passes both
structured environment variables and matching CLI flags so you can consume whichever is
easiest in your script language.

### Environment variables

| Variable | Values | Meaning |
| -------- | ------ | ------- |
| `XDP_GIGAS_MODE` | `open` \| `save` \| `save-files` | Portal operation |
| `XDP_GIGAS_MULTIPLE` | `1` \| `0` | Multiple selection allowed (`OpenFile`) |
| `XDP_GIGAS_DIRECTORY` | `1` \| `0` | Directory selection (`OpenFile --directory` or `SaveFiles`) |
| `XDP_GIGAS_SAVE` | `1` \| `0` | `1` for `SaveFile`, `0` otherwise |
| `XDP_GIGAS_PATH` | absolute path | Start directory (`open`/`save-files`) or suggested target path (`save`) |
| `XDP_GIGAS_OUT` | absolute path | Private temp file where your script writes selected path(s) |
| `XDP_GIGAS_TITLE` | string | Sanitized dialog title from the requesting app |
| `XDP_GIGAS_APP_ID` | string | Sanitized application ID from the requesting app |
| `XDP_GIGAS_CURRENT_NAME` | string | Suggested filename (`SaveFile`), empty otherwise |
| `XDP_GIGAS_ACCEPT_LABEL` | string | Optional custom accept label, empty otherwise |
| `XDP_GIGAS_DEBUG` | `1` \| `0` | `1` when log level is `debug` or `trace` |

Any key-value pairs under `[filechooser.env]` are also exported (with `XDP_GIGAS_*`
contract variables taking precedence).

### CLI flags passed to the script

```text
--mode <open|save|save-files> --path <path> --out <out_file> \
  [--multiple] [--directory] [--save] [--title <title>] [--app-id <id>] [--debug]
```

### Output contract

- Write selected absolute path(s), one per line, to `$XDP_GIGAS_OUT` (`--out`).
- Exit `0` with an empty `$XDP_GIGAS_OUT` to cancel the dialog (`response = 1`).
- Exiting non-zero logs stderr and returns portal failure (`response = 2`).
- If the calling application invokes `Request.Close`, the daemon terminates the running
  script immediately and returns `response = 1`.

## Usage & CLI flags

```sh
xdg-desktop-portal-gigas                     # run D-Bus portal daemon
xdg-desktop-portal-gigas -r -l debug         # replace running instance with debug logs
xdg-desktop-portal-gigas --print-config      # print resolved effective settings
xdg-desktop-portal-gigas --check-config      # validate config and chooser script
xdg-desktop-portal-gigas -c /path/to.toml    # use explicit config file
xdg-desktop-portal-gigas --no-config         # ignore default config file
```

### Exit codes

- `0`: success or clean shutdown (`SIGTERM`, `SIGINT`, or D-Bus `NameLost`)
- `1`: runtime, D-Bus, or script validation failure
- `2`: invalid CLI usage or missing/invalid TOML configuration

## Cargo features

- `filechooser` (enabled in `default`): compiles the `FileChooser` domain, use cases, and
  D-Bus interface. Building with `--no-default-features` compiles the core daemon shell
  without `FileChooser`.

## Development

```sh
scripts/gates.sh      # every check CI runs: fmt, typos, crate rules, deny, clippy and tests x3, docs
scripts/stress.sh 20  # every test binary 20 times in parallel
```

[`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) describes the layout and rules;
[`crates/README.md`](crates/README.md) documents the crates and allowed dependencies;
[`docs/DECISIONS.md`](docs/DECISIONS.md) records design and dependency choices.

## License

`GPL-3.0-or-later`, see [LICENSE](LICENSE).
