#!/usr/bin/env sh
# Generic Email script template for xdg-desktop-portal-gigas.
#
# Copy to ~/.config/xdg-desktop-portal-gigas/email.sh, make it executable
# (chmod +x), and edit it to open your mail client's composer.
# Ready-to-use preset: examples/presets/email-xdg-email.sh
#
# Environment variables provided by xdg-desktop-portal-gigas:
#   XDP_GIGAS_MODE              "email"
#   XDP_GIGAS_TO                recipients, one per line (may be empty)
#   XDP_GIGAS_CC                cc recipients, one per line (may be empty)
#   XDP_GIGAS_BCC               bcc recipients, one per line (may be empty)
#   XDP_GIGAS_SUBJECT           subject (may be empty)
#   XDP_GIGAS_BODY_FILE         file holding the body (may be empty)
#   XDP_GIGAS_ATTACHMENTS_FILE  file listing attachment paths, one per line
#   XDP_GIGAS_OUT               write "cancel" here to cancel
#   XDP_GIGAS_APP_ID            sanitized caller app id (may be empty)
#   XDP_GIGAS_DEBUG             "1" | "0"
#
# Contract: exit 0 once the composer has the mail; write "cancel" to
# "$XDP_GIGAS_OUT" when the user declines. A non-zero exit is a failure.

set -eu

if [ "${XDP_GIGAS_DEBUG:-0}" = "1" ]; then
    set -x
fi

if [ -n "${XDP_GIGAS_CUSTOM_CMD:-}" ]; then
    exec "$XDP_GIGAS_CUSTOM_CMD" "$@"
fi

# Replace with your composer, e.g. aerc, neomutt or thunderbird -compose.
printf 'xdg-desktop-portal-gigas: customize %s (to=%s)\n' "$0" "${XDP_GIGAS_TO:-}" >&2
exit 1
