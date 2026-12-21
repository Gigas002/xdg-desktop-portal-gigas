# xdg-desktop-portal-gigas

An extensible, script-driven Linux [`xdg-desktop-portal`](https://github.com/flatpak/xdg-desktop-portal)
backend written in Rust and configured in TOML — designed to replace `xdg-desktop-portal-gtk`
and compositor-specific dialog portals while keeping every user-facing tool modular via `.sh`
scripts.

## Supported portals

Every portal interface is gated behind its own Cargo feature (all enabled in `default`) and
has an independent runtime `enabled = true | false` toggle in `config.toml`:

| Portal interface | Cargo feature | Default script(s) | Included preset(s) |
| --- | --- | --- | --- |
| `org.freedesktop.impl.portal.FileChooser` (`OpenFile`, `SaveFile`, `SaveFiles`) | `filechooser` | `chooser.sh` | `filechooser-yazi-alacritty.sh` |
| `org.freedesktop.impl.portal.Screenshot` (`Screenshot`, `PickColor`) | `screenshot` | `screenshot.sh`, `colorpicker.sh` | `screenshot-wayshot-waysip.sh`, `colorpicker-waypicker.sh` |
| `org.freedesktop.impl.portal.AppChooser` (`ChooseApplication`, `UpdateChoices`) | `appchooser` | `appchooser.sh` | `appchooser-tofi.sh` |
| `org.freedesktop.impl.portal.Wallpaper` (`SetWallpaperURI`) | `wallpaper` | `wallpaper.sh` | `wallpaper-awww-imgvwr.sh`, `wallpaper-hyprpaper-imgvwr.sh` |
| `org.freedesktop.impl.portal.Notification` (`AddNotification`, `RemoveNotification`, `ActionInvoked`) | `notification` | `notification.sh` | `notification-notred.sh` |
| `org.freedesktop.impl.portal.Access` (`AccessDialog`) | `access` | `access.sh` | `access-tofi.sh` |
| `org.freedesktop.impl.portal.Settings` (`ReadAll`, `Read`, `ReadOne`, `SettingChanged`) | `settings` | *(static TOML; optional `settings.sh`)* | *(configured directly in `config.toml`)* |
| `org.freedesktop.impl.portal.Inhibit` (`Inhibit`, `CreateMonitor`, `QueryEndResponse`, `Session.Close`) | `inhibit` | `inhibit.sh` | `inhibit-systemd.sh` |
| `org.freedesktop.impl.portal.ScreenCast` (`CreateSession`, `SelectSources`, `Start`, `Session.Close`; monitors, regions and windows; restore tokens) | `screencast` | `screencast.sh` | `screencast-waycast-tofi.sh` |
| `org.freedesktop.impl.portal.Email` (`ComposeEmail`) | `email` | `email.sh` | `email-xdg-email.sh` |
| `org.freedesktop.impl.portal.Account` (`GetUserInformation`) | `account` | `account.sh` | `account-tofi.sh` |
| `org.freedesktop.impl.portal.Print` (`PreparePrint`, `Print`) | `print` | `print.sh` | `print-lp.sh` |
| `org.freedesktop.impl.portal.Background` (`GetAppState`, `NotifyBackground`, `EnableAutostart`) | `background` | `background.sh` | `background-hyprland.sh` |
| `org.freedesktop.impl.portal.DynamicLauncher` (`PrepareInstall`, `RequestInstallToken`) | `dynamiclauncher` | `dynamiclauncher.sh` | `dynamiclauncher-tofi.sh` |
| `org.freedesktop.impl.portal.Lockdown` (the seven `disable-*` properties) | `lockdown` | *(static TOML)* | *(configured directly in `config.toml`)* |

## Highlights

- **Modular scripts, zero hardcoded tools**: every interactive portal invokes your executable
  script directly via `execve` (never via a shell string) with clean `XDP_GIGAS_*` environment
  variables and matching CLI flags.
- **Generic templates + ready-to-use presets**: copy generic templates from [`examples/`](examples/)
  or drop in ready-to-use scripts from [`examples/presets/`](examples/presets/) (`yazi` +
  `alacritty`, `wayshot` + `waysip` + `wayfreeze`, `waypicker`, `tofi` (tofi-rs), `awww`/`hyprpaper` + `imgvwr`, `notred`,
  `systemd-inhibit`, `waycast`, `xdg-email`, CUPS `lp`, `hyprctl`).
- **Drop-in `Settings` replacement for `xdg-desktop-portal-gtk`**: serves
  `org.freedesktop.appearance` (`color-scheme`, `accent-color`, `contrast`) and arbitrary
  custom namespaces (such as `org.gnome.desktop.interface`) directly from `config.toml` with
  zero subprocess overhead, plus an optional `settings.sh` override script.
- **Immediate subprocess cancellation** on `org.freedesktop.impl.portal.Request.Close`.
- **Strict TOML configuration** (`deny_unknown_fields`) with `CLI > config.toml > defaults`
  precedence.
- **Pure-Rust D-Bus** (`zbus`, `#![forbid(unsafe_code)]`), `--replace` / `NameLost` handover,
  and graceful `SIGTERM`/`SIGINT` shutdown.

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

Configure `xdg-desktop-portal` in `~/.config/xdg-desktop-portal/portals.conf` to use `gigas`
for everything (dropping `xdg-desktop-portal-gtk`, and on Hyprland
`xdg-desktop-portal-hyprland` too, once `screencast.sh` streams through waycast):

```ini
[preferred]
default=gigas
```

Or selectively route individual portals:

```ini
[preferred]
org.freedesktop.impl.portal.FileChooser=gigas
org.freedesktop.impl.portal.Screenshot=gigas
org.freedesktop.impl.portal.AppChooser=gigas
org.freedesktop.impl.portal.Wallpaper=gigas
org.freedesktop.impl.portal.Notification=gigas
org.freedesktop.impl.portal.Access=gigas
org.freedesktop.impl.portal.Settings=gigas
org.freedesktop.impl.portal.Inhibit=gigas
org.freedesktop.impl.portal.ScreenCast=gigas
org.freedesktop.impl.portal.Email=gigas
org.freedesktop.impl.portal.Account=gigas
org.freedesktop.impl.portal.Print=gigas
org.freedesktop.impl.portal.Background=gigas
org.freedesktop.impl.portal.DynamicLauncher=gigas
org.freedesktop.impl.portal.Lockdown=gigas
```

Then restart the portal service:

```sh
systemctl --user daemon-reload
systemctl --user restart xdg-desktop-portal.service
```

## Configuration

Copy [`examples/config.toml`](examples/config.toml) to
`~/.config/xdg-desktop-portal-gigas/config.toml` and install the scripts you want into
`~/.config/xdg-desktop-portal-gigas/` (or `~/.config/xdg-desktop-portal-gigas/scripts/`) with
`chmod +x`. Disable any portal you do not use by setting `enabled = false` in its section.

| Key | Default | Meaning |
| --- | ------- | ------- |
| `log_level` | `"warn"` | Log verbosity: `error`, `warn`, `info`, `debug`, `trace` (`-l, --log-level`) |
| `<portal>.enabled` | `true` | Enable or disable this portal interface at runtime (every portal section) |
| `<portal>.env` | `{}` | Extra environment variables passed to that portal's script(s) |
| `filechooser.script` | `"chooser.sh"` | FileChooser script filename or path (`~` supported) |
| `filechooser.default_dir` | `"~"` | Fallback directory when suggested or last directory is unavailable |
| `filechooser.open_mode` | `"suggested"` | Starting directory mode for `OpenFile`: `suggested`, `default`, `last` |
| `filechooser.save_mode` | `"suggested"` | Starting directory mode for `SaveFile`/`SaveFiles`: `suggested`, `default`, `last` |
| `filechooser.create_help_file` | `true` | Create temporary placeholder file with save instructions for `SaveFile` |
| `screenshot.script` | `"screenshot.sh"` | Script for `Screenshot` captures |
| `screenshot.colorpicker_script` | `"colorpicker.sh"` | Script for `PickColor` |
| `screenshot.save_dir` | `"~/.cache/xdg-desktop-portal-gigas/screenshots"` | Directory where suggested screenshot paths are generated |
| `appchooser.script` | `"appchooser.sh"` | Script for `ChooseApplication` |
| `wallpaper.script` | `"wallpaper.sh"` | Script for `SetWallpaperURI` |
| `notification.script` | `"notification.sh"` | Script for `AddNotification` and `RemoveNotification` |
| `access.script` | `"access.sh"` | Script for `AccessDialog` |
| `settings.color_scheme` | `"default"` | `org.freedesktop.appearance` `color-scheme`: `default`, `dark`, `light` |
| `settings.accent_color` | *(unset)* | Optional `#RRGGBB` hex for `org.freedesktop.appearance` `accent-color` |
| `settings.contrast` | `"normal"` | `org.freedesktop.appearance` `contrast`: `normal`, `high` |
| `settings.namespaces.<ns>` | `{}` | Additional custom setting namespaces (strings, booleans, integers, floats) |
| `settings.script` | *(unset)* | Optional dynamic override script (`settings.sh`) |
| `inhibit.script` | `"inhibit.sh"` | Script held open for `Inhibit` until `Request.Close` |
| `screencast.script` | `"screencast.sh"` | Script that picks and streams for `ScreenCast.Start`, held until `Session.Close` |
| `email.script` | `"email.sh"` | Script that hands `ComposeEmail` to your mail client |
| `account.script` | `"account.sh"` | Script that answers `GetUserInformation` |
| `print.script` | `"print.sh"` | Script that picks print settings (`PreparePrint`) and prints (`Print`) |
| `background.script` | `"background.sh"` | Script that lists app states, asks about background apps and manages autostart |
| `dynamiclauncher.script` | `"dynamiclauncher.sh"` | Script that confirms a new launcher (`PrepareInstall`) and decides on install tokens |
| `lockdown.disable_printing`, `lockdown.disable_save_to_disk`, `lockdown.disable_application_handlers`, `lockdown.disable_location`, `lockdown.disable_camera`, `lockdown.disable_microphone`, `lockdown.disable_sound_output` | `false` | What `Lockdown` reports as disabled (its `disable-*` properties); read at startup |

Unknown keys in `config.toml` are rejected with exit code `2` so typos are never silently
ignored.

## Script contracts

Every script is invoked directly (`execve`, never through a shell) with `XDP_GIGAS_*`
environment variables and matching CLI flags. Any key-value pairs under `[<portal>.env]` are
exported with `XDP_GIGAS_*` contract variables taking precedence.

- **FileChooser (`chooser.sh`)**: receives `XDP_GIGAS_MODE` (`open`|`save`|`save-files`),
  `XDP_GIGAS_MULTIPLE`, `XDP_GIGAS_DIRECTORY`, `XDP_GIGAS_SAVE`, `XDP_GIGAS_PATH`,
  `XDP_GIGAS_OUT`, `XDP_GIGAS_TITLE`, `XDP_GIGAS_APP_ID`, `XDP_GIGAS_CURRENT_NAME`,
  `XDP_GIGAS_ACCEPT_LABEL`, `XDP_GIGAS_DEBUG`. Write newline-separated absolute paths to
  `$XDP_GIGAS_OUT` (empty = cancel).
- **Screenshot (`screenshot.sh`)**: receives `XDP_GIGAS_MODE=screenshot`,
  `XDP_GIGAS_INTERACTIVE`, `XDP_GIGAS_IMAGE_OUT`, `XDP_GIGAS_OUT`, `XDP_GIGAS_APP_ID`,
  `XDP_GIGAS_DEBUG`. Write the final absolute image path to `$XDP_GIGAS_OUT` (empty = cancel).
- **PickColor (`colorpicker.sh`)**: receives `XDP_GIGAS_MODE=pick-color`, `XDP_GIGAS_OUT`,
  `XDP_GIGAS_APP_ID`, `XDP_GIGAS_DEBUG`. Write `#RRGGBB`, `#RRGGBBAA`, `rgb(R, G, B)`, or
  `R G B` (0..255 ints or 0.0..1.0 floats) to `$XDP_GIGAS_OUT` (empty = cancel).
- **AppChooser (`appchooser.sh`)**: receives `XDP_GIGAS_MODE=appchooser`,
  `XDP_GIGAS_CHOICES_FILE` (newline-separated desktop IDs), `XDP_GIGAS_OUT`,
  `XDP_GIGAS_LAST_CHOICE`, `XDP_GIGAS_CONTENT_TYPE`, `XDP_GIGAS_FILENAME`,
  `XDP_GIGAS_TITLE`, `XDP_GIGAS_APP_ID`, `XDP_GIGAS_DEBUG`. Write chosen desktop ID to
  `$XDP_GIGAS_OUT` (empty = cancel).
- **Wallpaper (`wallpaper.sh`)**: receives `XDP_GIGAS_MODE=wallpaper`, `XDP_GIGAS_PATH`,
  `XDP_GIGAS_SET_ON` (`background`|`lockscreen`|`both`), `XDP_GIGAS_SHOW_PREVIEW`,
  `XDP_GIGAS_OUT`, `XDP_GIGAS_APP_ID`, `XDP_GIGAS_DEBUG`. Exit 0 with empty `$XDP_GIGAS_OUT`
  when applied, or write `cancel` to `$XDP_GIGAS_OUT` when the user declines preview.
- **Notification (`notification.sh`)**: receives `XDP_GIGAS_MODE` (`add`|`remove`),
  `XDP_GIGAS_NOTIFICATION_ID`, `XDP_GIGAS_APP_ID`, `XDP_GIGAS_DEBUG`, and (on `add`)
  `XDP_GIGAS_TITLE`, `XDP_GIGAS_BODY`, `XDP_GIGAS_PRIORITY` (`low`|`normal`|`high`|`urgent`),
  `XDP_GIGAS_ICON`, `XDP_GIGAS_DEFAULT_ACTION`.
- **Access (`access.sh`)**: receives `XDP_GIGAS_MODE=access`, `XDP_GIGAS_OUT`,
  `XDP_GIGAS_TITLE`, `XDP_GIGAS_SUBTITLE`, `XDP_GIGAS_BODY`, `XDP_GIGAS_GRANT_LABEL`,
  `XDP_GIGAS_DENY_LABEL`, `XDP_GIGAS_APP_ID`, `XDP_GIGAS_DEBUG`. Write `grant` (allow) or
  `deny`/empty (reject) to `$XDP_GIGAS_OUT`.
- **Settings (`settings.sh`, optional)**: receives `XDP_GIGAS_MODE=settings`, `XDP_GIGAS_OUT`,
  `XDP_GIGAS_DEBUG`. Write tab-separated lines `<namespace>\t<key>\t<type>\t<value>` (`type`:
  `u32`, `i64`, `f64`, `bool`, `str`, `rgb`) to `$XDP_GIGAS_OUT`.
- **Inhibit (`inhibit.sh`)**: receives `XDP_GIGAS_MODE=inhibit`, `XDP_GIGAS_FLAGS` (CSV of
  `logout`, `user-switch`, `suspend`, `idle`), `XDP_GIGAS_FLAGS_BITS`, `XDP_GIGAS_REASON`,
  `XDP_GIGAS_APP_ID`, `XDP_GIGAS_DEBUG`. Stay running (prefer `exec`) until `Request.Close`
  terminates the process.
- **ScreenCast (`screencast.sh`)**: runs at `Start` and receives `XDP_GIGAS_MODE=screencast`,
  `XDP_GIGAS_TYPES` (`monitor`, `window` or `monitor,window`), `XDP_GIGAS_CURSOR`
  (`hidden`|`embedded`), `XDP_GIGAS_PERSIST` (`0`|`1`|`2`), `XDP_GIGAS_RESTORE` (the restore
  text it wrote last time, when the app restores), `XDP_GIGAS_OUT`, `XDP_GIGAS_APP_ID`,
  `XDP_GIGAS_DEBUG`. Write `monitor <restore text>` or `window <restore text>` to
  `$XDP_GIGAS_OUT` (a region is a monitor stream), then stream: the first stdout line is the
  PipeWire node id (`exec waycast --pipewire ...`). `Session.Close` kills the script; its exit
  closes the session. Exit 0 without a node id cancels. One stream per session; the cursor is
  hidden or embedded (no metadata mode).
- **Email (`email.sh`)**: receives `XDP_GIGAS_MODE=email`, `XDP_GIGAS_TO`, `XDP_GIGAS_CC`,
  `XDP_GIGAS_BCC` (one address per line), `XDP_GIGAS_SUBJECT`, `XDP_GIGAS_BODY_FILE` (the
  body), `XDP_GIGAS_ATTACHMENTS_FILE` (attachment paths, one per line; only local files are
  accepted), `XDP_GIGAS_OUT`, `XDP_GIGAS_APP_ID`, `XDP_GIGAS_DEBUG`. Exit 0 once the composer
  has the mail; write `cancel` to `$XDP_GIGAS_OUT` to cancel.
- **Account (`account.sh`)**: receives `XDP_GIGAS_MODE=account`, `XDP_GIGAS_REASON`,
  `XDP_GIGAS_OUT`, `XDP_GIGAS_APP_ID`, `XDP_GIGAS_DEBUG`. Write `id=`, `name=` and optionally
  `image=` (an absolute path or `file://` URI) lines to `$XDP_GIGAS_OUT` to share; nothing
  declines.
- **Print (`print.sh`)**: receives `XDP_GIGAS_MODE` (`prepare`|`print`), `XDP_GIGAS_TITLE`,
  `XDP_GIGAS_SETTINGS_FILE` (`key=value` lines with GTK keys such as `printer`, `n-copies`,
  `duplex`: the app's on `prepare`, the chosen ones on `print`, empty when the app skipped
  `PreparePrint`), `XDP_GIGAS_FILE` (the document, on `print`), `XDP_GIGAS_OUT`,
  `XDP_GIGAS_APP_ID`, `XDP_GIGAS_DEBUG`. On `prepare`, write the chosen settings to
  `$XDP_GIGAS_OUT` (nothing cancels); the daemon returns them with a token, which hands them
  to one later `Print` of the same app. On `print`, print the file; write `cancel` to cancel.
- **Background (`background.sh`)**: receives `XDP_GIGAS_MODE` (`app-state`|`notify`|`autostart`),
  `XDP_GIGAS_OUT`, `XDP_GIGAS_DEBUG`; on `notify` also `XDP_GIGAS_APP_ID` and `XDP_GIGAS_NAME`;
  on `autostart` also `XDP_GIGAS_APP_ID`, `XDP_GIGAS_ENABLE`, `XDP_GIGAS_COMMANDLINE_FILE` (one
  argument per line) and `XDP_GIGAS_DBUS_ACTIVATABLE`. On `app-state`, write
  `<app id> <background|running|active>` lines (an app not listed counts as background); on
  `notify`, write `allow`, `forbid` or `allow-once` (nothing is `allow-once`); on `autostart`,
  add or remove the entry. `RunningApplicationsChanged` is never emitted: the frontend polls
  `GetAppState`.
- **DynamicLauncher (`dynamiclauncher.sh`)**: receives `XDP_GIGAS_MODE` (`prepare`|`token`),
  `XDP_GIGAS_APP_ID`, `XDP_GIGAS_OUT`, `XDP_GIGAS_DEBUG`; on `prepare` also `XDP_GIGAS_NAME` (the
  suggested name), `XDP_GIGAS_LAUNCHER_TYPE` (`application`|`webapp`), `XDP_GIGAS_TARGET` (a web
  app's URI), `XDP_GIGAS_EDITABLE_NAME` (`1`|`0`) and `XDP_GIGAS_ICON_FILE` (the icon's bytes, when
  the icon is an image). On `prepare`, write the launcher's name to confirm (nothing cancels; a
  name the app doesn't let change stays the suggested one); the portal writes the `.desktop`
  file and icon itself. On `token`, write `allow` to let the app install launchers without
  asking; anything else, or a failure, denies it.

See the commented templates in [`examples/`](examples/) and ready-to-use scripts in
[`examples/presets/`](examples/presets/) for complete examples.

## Usage & CLI flags

```sh
xdg-desktop-portal-gigas                     # run D-Bus portal daemon
xdg-desktop-portal-gigas -r -l debug         # replace running instance with debug logs
xdg-desktop-portal-gigas --print-config      # print resolved effective settings
xdg-desktop-portal-gigas --check-config      # validate config and enabled portal scripts
xdg-desktop-portal-gigas -c /path/to.toml    # use explicit config file
xdg-desktop-portal-gigas --no-config         # ignore default config file
```

### Exit codes

- `0`: success or clean shutdown (`SIGTERM`, `SIGINT`, or D-Bus `NameLost`)
- `1`: runtime, D-Bus, or script validation failure
- `2`: invalid CLI usage or missing/invalid TOML configuration

## Cargo features

Every portal feature (`filechooser`, `screenshot`, `appchooser`, `wallpaper`, `notification`,
`access`, `settings`, `inhibit`, `screencast`, `email`, `account`, `print`, `background`, `dynamiclauncher`, `lockdown`) is enabled in `default`. Build any subset with
`--no-default-features --features ...`, or build `--no-default-features` for the minimal
daemon shell.

## Development

```sh
scripts/gates.sh      # every check CI runs: fmt, typos, crate rules, deny, clippy and tests x3, docs
scripts/gates.sh quick # fmt, clippy and tests at the default level only
scripts/stress.sh 20  # every test binary 20 times in parallel
```

[`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) describes the layout and rules;
[`crates/README.md`](crates/README.md) documents the crates and allowed dependencies;
[`docs/DECISIONS.md`](docs/DECISIONS.md) records design and dependency choices.

## License

`GPL-3.0-or-later`, see [LICENSE](LICENSE).
