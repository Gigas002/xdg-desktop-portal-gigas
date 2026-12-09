#!/usr/bin/env sh
# Generic screenshot script template for xdg-desktop-portal-gigas.
#
# Copy to ~/.config/xdg-desktop-portal-gigas/screenshot.sh, make it executable
# (chmod +x), and edit it to invoke your screenshot tool.
# Ready-to-use preset: examples/presets/screenshot-wayshot-waysip.sh
#
# Environment variables provided by xdg-desktop-portal-gigas:
#   XDP_GIGAS_MODE         "screenshot"
#   XDP_GIGAS_INTERACTIVE  "1" | "0" (whether to prompt for a region/window)
#   XDP_GIGAS_IMAGE_OUT    suggested PNG path inside screenshot.save_dir
#   XDP_GIGAS_OUT          output file: write the final absolute image path here
#   XDP_GIGAS_APP_ID       sanitized caller app id (may be empty)
#   XDP_GIGAS_DEBUG        "1" | "0"
#
# Output contract:
#   Write the captured image's absolute path (one line) to "$XDP_GIGAS_OUT".
#   Exit 0 with an empty "$XDP_GIGAS_OUT" to cancel.

set -eu

if [ "${XDP_GIGAS_DEBUG:-0}" = "1" ]; then
    set -x
fi

out="${XDP_GIGAS_OUT:?XDP_GIGAS_OUT is required}"
image_out="${XDP_GIGAS_IMAGE_OUT:?XDP_GIGAS_IMAGE_OUT is required}"

if [ -n "${XDP_GIGAS_CUSTOM_CMD:-}" ]; then
    exec "$XDP_GIGAS_CUSTOM_CMD" "$@"
fi

# Replace with your screenshot command, e.g.:
#   if [ "${XDP_GIGAS_INTERACTIVE:-0}" = "1" ]; then
#       geom="$(my-region-selector)" || { : > "$out"; exit 0; }
#       my-screenshot-tool --geometry "$geom" "$image_out"
#   else
#       my-screenshot-tool "$image_out"
#   fi
#   printf '%s\n' "$image_out" > "$out"
printf 'xdg-desktop-portal-gigas: customize %s (image_out=%s)\n' "$0" "$image_out" >&2
exit 1
