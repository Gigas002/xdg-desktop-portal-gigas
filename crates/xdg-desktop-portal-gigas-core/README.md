# xdg-desktop-portal-gigas-core

Pure domain layer for `xdg-desktop-portal-gigas`: portal primitives, URI codecs, shared
script invocation builders, and portal domain rules. Performs no IO, no D-Bus communication,
and no config loading.

May depend on: no workspace crate ([crates/README.md](../README.md)).

Modules:
- [`error`](src/error/mod.rs): `CoreError` domain error enum.
- [`portal`](src/portal/mod.rs): `PortalResponse`, `PortalCapability`, `RequestHandle`, and
  `sanitize_text` control-character stripping.
- [`uri`](src/uri/mod.rs): RFC 3986 `file://` URI percent-encoding/decoding over raw Unix
  path bytes and D-Bus C-string byte array trimming.
- [`script`](src/script/mod.rs): shared shell-free `ScriptInvocation` builder primitives.
- Portal domain modules (each gated behind its own Cargo feature, all in `default`):
  [`filechooser`](src/filechooser/mod.rs), [`screenshot`](src/screenshot/mod.rs),
  [`appchooser`](src/appchooser/mod.rs), [`wallpaper`](src/wallpaper/mod.rs),
  [`notification`](src/notification/mod.rs), [`access`](src/access/mod.rs),
  [`settings`](src/settings/mod.rs), [`inhibit`](src/inhibit/mod.rs), and
  [`screencast`](src/screencast/mod.rs), [`background`](src/background/mod.rs), [`print`](src/print/mod.rs), [`account`](src/account/mod.rs), [`email`](src/email/mod.rs), [`lockdown`](src/lockdown/mod.rs), [`dynamiclauncher`](src/dynamiclauncher/mod.rs).

Features: `filechooser`, `screenshot`, `appchooser`, `wallpaper`, `notification`, `access`,
`settings`, `inhibit`, `screencast`, `email`, `account`, `print`, `background`, `dynamiclauncher`, `lockdown` (all enabled in `default`).
