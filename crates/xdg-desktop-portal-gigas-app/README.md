# xdg-desktop-portal-gigas-app

Use-case layer and ports for `xdg-desktop-portal-gigas`: coordinates domain rules with
filesystem and process ports while staying independent of CLI parsing, TOML configuration,
and D-Bus transport.

May depend on: `xdg-desktop-portal-gigas-core` ([crates/README.md](../README.md)).

Modules:
- [`error`](src/error/mod.rs): `AppError` use-case error enum.
- [`cancel`](src/cancel/mod.rs): thread-safe `CancelToken` with immediate cancellation
  callbacks.
- [`runner`](src/runner/mod.rs): `ScriptRunner` port, `StdScriptRunner` direct-exec
  implementation (with bounded stderr capture + sink draining), and `read_bounded_output`.
- [`resolver`](src/resolver/mod.rs): `resolve_script` locating executable user scripts in
  configured directories.
- Portal use-case services (each gated behind its own Cargo feature, all in `default`):
  - [`filechooser`](src/filechooser/mod.rs): `FileChooserService`, atomic `StateStore`, and
    RAII `HelpFileGuard`.
  - [`screenshot`](src/screenshot/mod.rs): `ScreenshotService` (`screenshot` + `pick_color`,
    unique RAII image temp files).
  - [`appchooser`](src/appchooser/mod.rs): `AppChooserService`.
  - [`wallpaper`](src/wallpaper/mod.rs): `WallpaperService`.
  - [`notification`](src/notification/mod.rs): `NotificationService`.
  - [`access`](src/access/mod.rs): `AccessService`.
  - [`settings`](src/settings/mod.rs): `SettingsService` (static store + optional dynamic
    override script).
  - [`inhibit`](src/inhibit/mod.rs): `InhibitService`.
  - [`screencast`](src/screencast/mod.rs): `ScreenCastService` over the `StreamRunner` port
    (a script that keeps running after its first stdout line, the PipeWire node id).
  - [`email`](src/email/mod.rs): `EmailService` (body and attachment list in temp files).
  - [`account`](src/account/mod.rs): `AccountService`.
  - [`print`](src/print/mod.rs): `PrintService` (one-use tokens bound to the app, at most `MAX_PRINT_TOKENS`).
  - [`background`](src/background/mod.rs): `BackgroundService`.
  - [`lockdown`](src/lockdown/mod.rs): `LockdownConfig` (static, no script).
  - [`dynamiclauncher`](src/dynamiclauncher/mod.rs): `DynamicLauncherService` (the icon handed to the script as a file).

Features: `filechooser`, `screenshot`, `appchooser`, `wallpaper`, `notification`, `access`,
`settings`, `inhibit`, `screencast`, `email`, `account`, `print`, `background`, `dynamiclauncher`, `lockdown` (all enabled in `default`, forwarding matching features to
`xdg-desktop-portal-gigas-core`).
