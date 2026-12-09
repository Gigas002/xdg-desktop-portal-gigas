#!/usr/bin/env sh
# Preset: AppChooser using tofi (dmenu mode).
#
# Copy to ~/.config/xdg-desktop-portal-gigas/appchooser.sh and chmod +x.

set -eu

if [ "${XDP_GIGAS_DEBUG:-0}" = "1" ]; then
    set -x
fi

choices="${XDP_GIGAS_CHOICES_FILE:?XDP_GIGAS_CHOICES_FILE is required}"
out="${XDP_GIGAS_OUT:?XDP_GIGAS_OUT is required}"
prompt="${XDP_GIGAS_TITLE:-Open with}: "

picked="$(tofi --mode dmenu --prompt-text "$prompt" < "$choices")" || {
    : > "$out"
    exit 0
}

if [ -z "$picked" ]; then
    : > "$out"
    exit 0
fi

printf '%s\n' "$picked" > "$out"
