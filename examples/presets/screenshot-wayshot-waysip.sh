#!/usr/bin/env sh
# Preset: Screenshot using wayshot + waysip, the screen frozen by wayfreeze while you select.
#
# Copy to ~/.config/xdg-desktop-portal-gigas/screenshot.sh and chmod +x.

set -eu

if [ "${XDP_GIGAS_DEBUG:-0}" = "1" ]; then
    set -x
fi

out="${XDP_GIGAS_OUT:?XDP_GIGAS_OUT is required}"
image_out="${XDP_GIGAS_IMAGE_OUT:?XDP_GIGAS_IMAGE_OUT is required}"

if [ "${XDP_GIGAS_INTERACTIVE:-0}" = "1" ]; then
    geom="$(wayfreeze -- waysip -d)" || {
        : > "$out"
        exit 0
    }
    if [ -z "$geom" ]; then
        : > "$out"
        exit 0
    fi
    wayshot --no-config -G "$geom" --encoding png "$image_out"
else
    wayshot --no-config --encoding png "$image_out"
fi

printf '%s\n' "$image_out" > "$out"
