#!/usr/bin/env sh
# Generic DynamicLauncher script template for xdg-desktop-portal-gigas.
#
# Copy to ~/.config/xdg-desktop-portal-gigas/dynamiclauncher.sh, make it executable
# (chmod +x), and edit it.
# Ready-to-use preset: examples/presets/dynamiclauncher-tofi.sh
#
# Environment variables provided by xdg-desktop-portal-gigas:
#   XDP_GIGAS_MODE   "prepare" | "token"
#   XDP_GIGAS_OUT    file to write the answer to
#   XDP_GIGAS_DEBUG  "1" | "0"
#   XDP_GIGAS_APP_ID the app asking
#   prepare: XDP_GIGAS_NAME (the suggested name), XDP_GIGAS_LAUNCHER_TYPE
#            ("application" | "webapp"), XDP_GIGAS_TARGET (a web app's URI),
#            XDP_GIGAS_EDITABLE_NAME ("1" | "0"), XDP_GIGAS_ICON_FILE (the icon's
#            bytes, when the icon is an image)
#
# Contract:
#   prepare: write the launcher's name (one line) to confirm it; write nothing to
#            cancel. A name the app doesn't let the user edit stays the suggested one.
#            The portal writes the .desktop file and icon itself.
#   token:   write "allow" to let the app install launchers without asking; anything
#            else (or nothing) denies it.
#   A non-zero exit is a failure (a token request then gets no token).

set -eu

if [ "${XDP_GIGAS_DEBUG:-0}" = "1" ]; then
    set -x
fi

if [ -n "${XDP_GIGAS_CUSTOM_CMD:-}" ]; then
    exec "$XDP_GIGAS_CUSTOM_CMD" "$@"
fi

printf 'xdg-desktop-portal-gigas: customize %s (mode=%s)\n' "$0" "${XDP_GIGAS_MODE:-}" >&2
exit 1
