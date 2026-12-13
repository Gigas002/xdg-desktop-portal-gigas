# The crates

Every crate of the workspace, what it may depend on and what it owns. **This structure is a
rule**: a change to it needs a reason, the user's agreement, and lands here first.
`scripts/check_crates.py` (the `crates` gate) checks every manifest against the table and
the diagram below, so neither can drift from the code. The layers and why they exist are in
[docs/ARCHITECTURE.md](../docs/ARCHITECTURE.md) §1 and §14.

## The graph

Arrows point from a crate to what it may depend on. Dependencies point down only.

```mermaid
flowchart TD
    subgraph frontends [Frontends: binaries]
        cli[xdg-desktop-portal-gigas: the portal daemon and CLI]
    end
    xdg_desktop_portal_gigas_app[xdg-desktop-portal-gigas-app: use cases, ports]
    xdg_desktop_portal_gigas_core[xdg-desktop-portal-gigas-core: domain, no IO]

    cli --> xdg_desktop_portal_gigas_app
    cli --> xdg_desktop_portal_gigas_core
    xdg_desktop_portal_gigas_app --> xdg_desktop_portal_gigas_core
```

## The rules

<!-- crates:begin -->
| Crate | Depends on | Tests also use | Restricted dependencies |
| ----- | ---------- | -------------- | ----------------------- |
| `xdg-desktop-portal-gigas-core` | | | |
| `xdg-desktop-portal-gigas-app` | `xdg-desktop-portal-gigas-core` | | |
| `xdg-desktop-portal-gigas` | `xdg-desktop-portal-gigas-app`, `xdg-desktop-portal-gigas-core` | | `clap`, `dirs`, `tokio`, `toml`, `tracing-subscriber`, `zbus` |
<!-- crates:end -->

- **Depends on**: the workspace crates a crate may use; **Tests also use**: the workspace
  crates and restricted libraries its tests may add (`[dev-dependencies]`: a live test
  driving a compositor or a bus). Anything else is an error.
- **Restricted dependencies** are the libraries that decide a terminal, a toolkit, a
  command line, a file format or a backend. Each may appear only in the crates that list
  it; every other library (`serde`, `thiserror`, `tracing` ...) is free to use by the rules
  of ARCHITECTURE.md §10. The restricted libraries:
  <!-- restricted:begin -->
  `clap`, `crossterm`, `dirs`, `ratatui`, `serde_json`, `tokio`, `toml`, `tracing-subscriber`, `zbus`
  <!-- restricted:end -->
  A project adds its own (a GUI toolkit, a database driver) to this list when it adopts
  them.
- A table lists what is **allowed**, not what is used: an edge can be added here before
  its first use.

## Who owns what

| Concern | Owner | Never in |
| ------- | ------- | -------- |
| Portal domain rules, URI encoding, shared script invocation model, output parsing | `xdg-desktop-portal-gigas-core` | anything with IO, D-Bus, or UI |
| Portal use cases (`FileChooser`, `Screenshot`, `AppChooser`, `Wallpaper`, `Notification`, `Access`, `Settings`, `Inhibit`, `ScreenCast`, `Email`, `Account`, `Print`, `Background`, `Lockdown`, `DynamicLauncher`), script resolution, state store, help-file lifecycle, `ScriptRunner` port | `xdg-desktop-portal-gigas-app` | the core, the binary's CLI/config/D-Bus wiring |
| CLI, TOML config, settings resolution, logging, D-Bus server (`zbus`), process cancellation runner | `xdg-desktop-portal-gigas` | libraries |

**Headless first**: everything the project does runs without a UI (the core and the use
cases), so the command line, tests and any tool share it, and every frontend shows the same
behaviour.
