#!/usr/bin/env sh
# Generic notification script template for xdg-desktop-portal-gigas.
#
# Copy to ~/.config/xdg-desktop-portal-gigas/notification.sh, make it executable
# (chmod +x), and edit it to forward notifications to your notification daemon.
# Ready-to-use preset: examples/presets/notification-notred.sh
#
# Environment variables provided by xdg-desktop-portal-gigas:
#   XDP_GIGAS_MODE             "add" | "remove"
#   XDP_GIGAS_NOTIFICATION_ID  application-scoped notification id
#   XDP_GIGAS_APP_ID           sanitized caller app id (may be empty)
#   XDP_GIGAS_TITLE            notification summary (add mode)
#   XDP_GIGAS_BODY             notification body (add mode)
#   XDP_GIGAS_PRIORITY         "low" | "normal" | "high" | "urgent" (add mode)
#   XDP_GIGAS_ICON             optional icon name or path (add mode)
#   XDP_GIGAS_DEFAULT_ACTION   optional default action name (add mode)
#   XDP_GIGAS_DEBUG            "1" | "0"

set -eu

if [ "${XDP_GIGAS_DEBUG:-0}" = "1" ]; then
    set -x
fi

mode="${XDP_GIGAS_MODE:?XDP_GIGAS_MODE is required}"

if [ -n "${XDP_GIGAS_CUSTOM_CMD:-}" ]; then
    exec "$XDP_GIGAS_CUSTOM_CMD" "$@"
fi

# Replace with your notification command, e.g.:
#   case "$mode" in
#       add)    notify-send --app-name="${XDP_GIGAS_APP_ID:-portal}" "${XDP_GIGAS_TITLE:-}" "${XDP_GIGAS_BODY:-}" ;;
#       remove) ;;
#   esac
printf 'xdg-desktop-portal-gigas: customize %s (mode=%s)\n' "$0" "$mode" >&2
exit 1
