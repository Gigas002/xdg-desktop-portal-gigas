#!/usr/bin/env sh
# Generic Background script template for xdg-desktop-portal-gigas.
#
# Copy to ~/.config/xdg-desktop-portal-gigas/background.sh, make it executable
# (chmod +x), and edit it for your compositor.
# Ready-to-use preset: examples/presets/background-hyprland.sh
#
# Environment variables provided by xdg-desktop-portal-gigas:
#   XDP_GIGAS_MODE   "app-state" | "notify" | "autostart"
#   XDP_GIGAS_OUT    file to write the answer to
#   XDP_GIGAS_DEBUG  "1" | "0"
#   notify:    XDP_GIGAS_APP_ID, XDP_GIGAS_NAME (the app's display name)
#   autostart: XDP_GIGAS_APP_ID, XDP_GIGAS_ENABLE ("1" add | "0" remove),
#              XDP_GIGAS_COMMANDLINE_FILE (one argument per line),
#              XDP_GIGAS_DBUS_ACTIVATABLE ("1" | "0")
#
# Contract:
#   app-state: write "<app id> <background|running|active>" lines (apps with
#              windows; an app not listed counts as background).
#   notify:    write "allow", "forbid" or "allow-once" (nothing is allow-once).
#   autostart: add or remove the app's autostart entry and exit 0.
#   A non-zero exit is a failure.

set -eu

if [ "${XDP_GIGAS_DEBUG:-0}" = "1" ]; then
    set -x
fi

if [ -n "${XDP_GIGAS_CUSTOM_CMD:-}" ]; then
    exec "$XDP_GIGAS_CUSTOM_CMD" "$@"
fi

printf 'xdg-desktop-portal-gigas: customize %s (mode=%s)\n' "$0" "${XDP_GIGAS_MODE:-}" >&2
exit 1
