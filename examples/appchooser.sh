#!/usr/bin/env sh
# Generic application chooser script template for xdg-desktop-portal-gigas.
#
# Copy to ~/.config/xdg-desktop-portal-gigas/appchooser.sh, make it executable
# (chmod +x), and edit it to invoke your launcher/menu.
# Ready-to-use preset: examples/presets/appchooser-tofi.sh
#
# Environment variables provided by xdg-desktop-portal-gigas:
#   XDP_GIGAS_MODE          "appchooser"
#   XDP_GIGAS_CHOICES_FILE  file containing candidate desktop IDs, one per line
#   XDP_GIGAS_OUT           output file: write the chosen desktop ID here
#   XDP_GIGAS_LAST_CHOICE   previously selected app ID (may be empty)
#   XDP_GIGAS_CONTENT_TYPE  MIME content type (may be empty)
#   XDP_GIGAS_FILENAME      target filename (may be empty)
#   XDP_GIGAS_TITLE         dialog title (may be empty)
#   XDP_GIGAS_APP_ID        sanitized caller app id (may be empty)
#   XDP_GIGAS_DEBUG         "1" | "0"
#
# Output contract:
#   Write one chosen application ID (with or without .desktop) to "$XDP_GIGAS_OUT".
#   Exit 0 with an empty "$XDP_GIGAS_OUT" to cancel.

set -eu

if [ "${XDP_GIGAS_DEBUG:-0}" = "1" ]; then
    set -x
fi

choices="${XDP_GIGAS_CHOICES_FILE:?XDP_GIGAS_CHOICES_FILE is required}"
out="${XDP_GIGAS_OUT:?XDP_GIGAS_OUT is required}"

if [ -n "${XDP_GIGAS_CUSTOM_CMD:-}" ]; then
    exec "$XDP_GIGAS_CUSTOM_CMD" "$@"
fi

# Replace with your dmenu-compatible launcher, e.g.:
#   picked="$(my-dmenu --prompt "${XDP_GIGAS_TITLE:-Open with}" < "$choices")" || { : > "$out"; exit 0; }
#   printf '%s\n' "$picked" > "$out"
printf 'xdg-desktop-portal-gigas: customize %s (choices=%s)\n' "$0" "$choices" >&2
exit 1
