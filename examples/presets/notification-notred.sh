#!/usr/bin/env sh
# Preset: Notification using notify-send (to notred) + notredctl close on remove.
#
# Copy to ~/.config/xdg-desktop-portal-gigas/notification.sh and chmod +x.
# Tracks app_id:notification_id -> freedesktop notification ID under $XDG_RUNTIME_DIR.

set -eu

if [ "${XDP_GIGAS_DEBUG:-0}" = "1" ]; then
    set -x
fi

mode="${XDP_GIGAS_MODE:?XDP_GIGAS_MODE is required}"
notif_id="${XDP_GIGAS_NOTIFICATION_ID:?XDP_GIGAS_NOTIFICATION_ID is required}"
app_id="${XDP_GIGAS_APP_ID:-portal}"

state_dir="${XDG_RUNTIME_DIR:-/tmp}/xdg-desktop-portal-gigas-notred"
mkdir -p "$state_dir"
key_name="$(printf '%s__%s' "$app_id" "$notif_id" | tr -c 'A-Za-z0-9._-' '_')"
id_file="$state_dir/$key_name"

case "$mode" in
    add)
        case "${XDP_GIGAS_PRIORITY:-normal}" in
            low)    urgency="low" ;;
            high|urgent) urgency="critical" ;;
            *)      urgency="normal" ;;
        esac

        set -- --print-id --urgency="$urgency" --app-name="$app_id"
        if [ -n "${XDP_GIGAS_ICON:-}" ]; then
            set -- "$@" --icon="$XDP_GIGAS_ICON"
        fi
        if [ -f "$id_file" ]; then
            prev_id="$(cat "$id_file" 2>/dev/null || true)"
            if [ -n "$prev_id" ]; then
                set -- "$@" --replace-id="$prev_id"
            fi
        fi

        fdn_id="$(notify-send "$@" -- "${XDP_GIGAS_TITLE:-$app_id}" "${XDP_GIGAS_BODY:-}")"
        if [ -n "$fdn_id" ]; then
            printf '%s\n' "$fdn_id" > "$id_file"
        fi
        ;;
    remove)
        if [ -f "$id_file" ]; then
            fdn_id="$(cat "$id_file" 2>/dev/null || true)"
            rm -f "$id_file"
            if [ -n "$fdn_id" ]; then
                notredctl close "$fdn_id" >/dev/null 2>&1 || true
            fi
        fi
        ;;
    *)
        printf 'unknown notification mode: %s\n' "$mode" >&2
        exit 1
        ;;
esac
