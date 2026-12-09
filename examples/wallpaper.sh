#!/usr/bin/env sh
# Generic wallpaper setter script template for xdg-desktop-portal-gigas.
#
# Copy to ~/.config/xdg-desktop-portal-gigas/wallpaper.sh, make it executable
# (chmod +x), and edit it to apply the wallpaper with your wallpaper daemon.
# Ready-to-use presets:
#   - examples/presets/wallpaper-awww-imgvwr.sh
#   - examples/presets/wallpaper-hyprpaper-imgvwr.sh
#
# Environment variables provided by xdg-desktop-portal-gigas:
#   XDP_GIGAS_MODE          "wallpaper"
#   XDP_GIGAS_PATH          decoded absolute path to the wallpaper image
#   XDP_GIGAS_SET_ON        "background" | "lockscreen" | "both"
#   XDP_GIGAS_SHOW_PREVIEW  "1" | "0" (whether to preview and ask confirmation)
#   XDP_GIGAS_OUT           output file: write "cancel" here if user rejects preview
#   XDP_GIGAS_APP_ID        sanitized caller app id (may be empty)
#   XDP_GIGAS_DEBUG         "1" | "0"
#
# Output contract:
#   Exit 0 with empty "$XDP_GIGAS_OUT" when applied.
#   Write "cancel" to "$XDP_GIGAS_OUT" and exit 0 if the user declined the preview.

set -eu

if [ "${XDP_GIGAS_DEBUG:-0}" = "1" ]; then
    set -x
fi

path="${XDP_GIGAS_PATH:?XDP_GIGAS_PATH is required}"
out="${XDP_GIGAS_OUT:?XDP_GIGAS_OUT is required}"

if [ -n "${XDP_GIGAS_CUSTOM_CMD:-}" ]; then
    exec "$XDP_GIGAS_CUSTOM_CMD" "$@"
fi

# Replace with your wallpaper daemon and optional preview flow, e.g.:
#   my-wallpaper-daemon "$path"
#   : > "$out"
printf 'xdg-desktop-portal-gigas: customize %s (path=%s)\n' "$0" "$path" >&2
exit 1
