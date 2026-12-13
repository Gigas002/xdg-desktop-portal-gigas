# xdg-desktop-portal-gigas

Portal daemon and CLI binary for `xdg-desktop-portal-gigas`: a slim `main`
([docs/ARCHITECTURE.md](../../docs/ARCHITECTURE.md) §1.2) wiring `cli/`, `config/`,
`settings/`, `logger/`, `dbus/`, and `app/` over `xdg-desktop-portal-gigas-app` and
`xdg-desktop-portal-gigas-core`.

May depend on: `xdg-desktop-portal-gigas-app`, `xdg-desktop-portal-gigas-core`, plus the
restricted frontend/runtime libraries `clap`, `dirs`, `tokio`, `toml`,
`tracing-subscriber`, and `zbus` ([crates/README.md](../README.md)).

```sh
xdg-desktop-portal-gigas                 # run D-Bus portal daemon
xdg-desktop-portal-gigas --print-config  # inspect resolved TOML + CLI settings
xdg-desktop-portal-gigas --check-config  # validate config and enabled portal scripts
```

Exit codes: `0` success or clean shutdown, `1` runtime/D-Bus/script error, `2` bad CLI
usage or invalid/missing TOML config.

Features: `filechooser`, `screenshot`, `appchooser`, `wallpaper`, `notification`, `access`,
`settings`, `inhibit`, `screencast`, `email`, `account`, `print`, `background`, `dynamiclauncher`, `lockdown` (all enabled in `default`; each forwards to `-app` and `-core` and also
supports runtime `enabled = true | false` in `config.toml`).
