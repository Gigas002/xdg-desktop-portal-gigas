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

app="${XDP_GIGAS_APP_ID:-an app}"
why=""
if [ -n "${XDP_GIGAS_REASON:-}" ]; then
    why=" ($XDP_GIGAS_REASON)"
fi

# tofi shows no per-call prompt, so each entry names the app.
with_picture="Share $name and picture with $app$why"
without_picture="Share $name only with $app$why"
choice="$(printf '%s\n%s\n%s\n' "$with_picture" "$without_picture" "Don't share with $app" |
    tofi --mode dmenu)" || choice=""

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
