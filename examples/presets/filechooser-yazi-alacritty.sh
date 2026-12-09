#!/usr/bin/env sh
# Preset: FileChooser using yazi inside alacritty.
#
# Copy to ~/.config/xdg-desktop-portal-gigas/chooser.sh and chmod +x.
# Override the terminal binary via [filechooser.env] TERMCMD = "alacritty".

set -eu

if [ "${XDP_GIGAS_DEBUG:-0}" = "1" ]; then
    set -x
fi

path="${XDP_GIGAS_PATH:?XDP_GIGAS_PATH is required}"
out="${XDP_GIGAS_OUT:?XDP_GIGAS_OUT is required}"
termcmd="${TERMCMD:-alacritty}"
title="${XDP_GIGAS_TITLE:-File Chooser}"

if [ "${XDP_GIGAS_DIRECTORY:-0}" = "1" ]; then
    exec "$termcmd" --title "$title" -e yazi --cwd-file="$out" -- "$path"
fi

exec "$termcmd" --title "$title" -e yazi --chooser-file="$out" -- "$path"
