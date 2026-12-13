#!/usr/bin/env sh
# Preset: PickColor with waysip (pick a point) + waypicker (read its color).
#
# Copy to ~/.config/xdg-desktop-portal-gigas/colorpicker.sh and chmod +x.

set -eu

if [ "${XDP_GIGAS_DEBUG:-0}" = "1" ]; then
    set -x
fi

out="${XDP_GIGAS_OUT:?XDP_GIGAS_OUT is required}"

color="$(waysip -p | waypicker -f hex)" || {
    : > "$out"
    exit 0
}

if [ -z "$color" ]; then
    : > "$out"
    exit 0
fi

printf '%s\n' "$color" > "$out"
