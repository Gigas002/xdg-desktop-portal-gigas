#!/usr/bin/env sh
# Preset: Wallpaper using hyprpaper, with imgvwr preview + tofi confirmation.
#
# Copy to ~/.config/xdg-desktop-portal-gigas/wallpaper.sh and chmod +x.

set -eu

if [ "${XDP_GIGAS_DEBUG:-0}" = "1" ]; then
    set -x
fi

path="${XDP_GIGAS_PATH:?XDP_GIGAS_PATH is required}"
out="${XDP_GIGAS_OUT:?XDP_GIGAS_OUT is required}"

if [ "${XDP_GIGAS_SHOW_PREVIEW:-0}" = "1" ]; then
    imgvwr "$path" >/dev/null 2>&1 &
    preview_pid=$!

    choice="$(printf 'Apply wallpaper\nCancel\n' | tofi --mode dmenu)" || choice="Cancel"
    kill "$preview_pid" 2>/dev/null || true

    if [ "$choice" != "Apply wallpaper" ]; then
        printf 'cancel\n' > "$out"
        exit 0
    fi
fi

# hyprpaper before 0.8 needs the image preloaded; 0.8 loads it on demand and rejects preload.
hyprctl hyprpaper preload "$path" >/dev/null 2>&1 || true
hyprctl hyprpaper wallpaper ",$path" >/dev/null
: > "$out"
