#!/usr/bin/env sh
# Preset: Account confirmation in tofi; shares the login name, the real name
# from passwd (GECOS) and ~/.face as the avatar.
#
# Copy to ~/.config/xdg-desktop-portal-gigas/account.sh and chmod +x.

set -eu

if [ "${XDP_GIGAS_DEBUG:-0}" = "1" ]; then
    set -x
fi

out="${XDP_GIGAS_OUT:?XDP_GIGAS_OUT is required}"
user="$(id -un)"
name="$(getent passwd "$user" | cut -d: -f5 | cut -d, -f1)"
[ -n "$name" ] || name="$user"

app="${XDP_GIGAS_APP_ID:-An app}"
prompt="$app wants your name"
if [ -n "${XDP_GIGAS_REASON:-}" ]; then
    prompt="$prompt ($XDP_GIGAS_REASON)"
fi

with_picture="Share $name and picture"
without_picture="Share $name only"
choice="$(printf '%s\n%s\n%s\n' "$with_picture" "$without_picture" "Don't share" |
    tofi --mode dmenu --prompt-text "$prompt: ")" || choice=""

case "$choice" in
"$with_picture" | "$without_picture")
    printf 'id=%s\nname=%s\n' "$user" "$name" > "$out"
    if [ "$choice" = "$with_picture" ] && [ -f "$HOME/.face" ]; then
        printf 'image=%s\n' "$HOME/.face" >> "$out"
    fi
    ;;
*)
    : > "$out"
    ;;
esac
