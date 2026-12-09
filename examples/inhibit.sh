#!/usr/bin/env sh
# Generic session inhibit script template for xdg-desktop-portal-gigas.
#
# Copy to ~/.config/xdg-desktop-portal-gigas/inhibit.sh, make it executable
# (chmod +x), and edit it to hold an inhibition lock until killed.
# Ready-to-use preset: examples/presets/inhibit-systemd.sh
#
# Environment variables provided by xdg-desktop-portal-gigas:
#   XDP_GIGAS_MODE        "inhibit"
#   XDP_GIGAS_FLAGS       comma-separated flag names (logout,user-switch,suspend,idle)
#   XDP_GIGAS_FLAGS_BITS  numeric bitmask (1=logout, 2=user-switch, 4=suspend, 8=idle)
#   XDP_GIGAS_REASON      human-readable reason string (may be empty)
#   XDP_GIGAS_APP_ID      sanitized caller app id (may be empty)
#   XDP_GIGAS_DEBUG       "1" | "0"
#
# Lifecycle contract:
#   Stay running while the inhibition is active (prefer `exec` so the portal can
#   terminate the inhibitor cleanly when Request.Close is called).

set -eu

if [ "${XDP_GIGAS_DEBUG:-0}" = "1" ]; then
    set -x
fi

if [ -n "${XDP_GIGAS_CUSTOM_CMD:-}" ]; then
    exec "$XDP_GIGAS_CUSTOM_CMD" "$@"
fi

# Replace with your inhibitor command, e.g.:
#   exec systemd-inhibit --what=idle:sleep --who="${XDP_GIGAS_APP_ID:-portal}" \
#       --why="${XDP_GIGAS_REASON:-Inhibited via portal}" sleep infinity
printf 'xdg-desktop-portal-gigas: customize %s (flags=%s)\n' "$0" "${XDP_GIGAS_FLAGS:-}" >&2
exit 1
