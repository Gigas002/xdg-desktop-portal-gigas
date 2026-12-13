#!/usr/bin/env sh
# Generic color picker script template for xdg-desktop-portal-gigas.
#
# Copy to ~/.config/xdg-desktop-portal-gigas/colorpicker.sh, make it executable
# (chmod +x), and edit it to invoke your color picker.
# Ready-to-use preset: examples/presets/colorpicker-waypicker.sh
#
# Environment variables provided by xdg-desktop-portal-gigas:
#   XDP_GIGAS_MODE    "pick-color"
#   XDP_GIGAS_OUT     output file: write the picked color here
#   XDP_GIGAS_APP_ID  sanitized caller app id (may be empty)
#   XDP_GIGAS_DEBUG   "1" | "0"
#
# Output contract:
#   Write a color in any supported format to "$XDP_GIGAS_OUT":
#     #RRGGBB | #RRGGBBAA | rgb(R, G, B) | R G B (0..255 ints or 0.0..1.0 floats)
#   Exit 0 with an empty "$XDP_GIGAS_OUT" to cancel.

set -eu

if [ "${XDP_GIGAS_DEBUG:-0}" = "1" ]; then
    set -x
fi

out="${XDP_GIGAS_OUT:?XDP_GIGAS_OUT is required}"

if [ -n "${XDP_GIGAS_CUSTOM_CMD:-}" ]; then
    exec "$XDP_GIGAS_CUSTOM_CMD" "$@"
fi

# Replace with your color picker command, e.g.:
#   color="$(my-color-picker)" || { : > "$out"; exit 0; }
#   printf '%s\n' "$color" > "$out"
printf 'xdg-desktop-portal-gigas: customize %s (out=%s)\n' "$0" "$out" >&2
exit 1
