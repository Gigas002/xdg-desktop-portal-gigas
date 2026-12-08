# xdg-desktop-portal-gigas-core

Pure domain layer for `xdg-desktop-portal-gigas`: portal primitives, URI codecs, and
`FileChooser` rules. Performs no IO, no D-Bus communication, and no config loading.

May depend on: no workspace crate ([crates/README.md](../README.md)).

Modules:
- [`error`](src/error/mod.rs): `CoreError` domain error enum.
- [`portal`](src/portal/mod.rs): `PortalResponse`, `PortalCapability`, `RequestHandle`, and
  `sanitize_text` control-character stripping.
- [`uri`](src/uri/mod.rs): RFC 3986 `file://` URI percent-encoding/decoding over raw Unix
  path bytes and D-Bus C-string byte array trimming.
- [`filechooser`](src/filechooser/mod.rs) (`filechooser` feature): `StartDirMode`,
  `ChooserMode`, request types, `ScriptInvocation` CLI-flag + `XDP_GIGAS_*` env builder,
  output parser, start-dir precedence, and `SaveFile`/`SaveFiles` path safety rules.

Features: `filechooser` (enabled by default).
