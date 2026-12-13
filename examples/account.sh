#!/usr/bin/env sh
# Generic Account script template for xdg-desktop-portal-gigas.
#
# Copy to ~/.config/xdg-desktop-portal-gigas/account.sh, make it executable
# (chmod +x), and edit it to ask the user what to share.
# Ready-to-use preset: examples/presets/account-tofi.sh
#
# Environment variables provided by xdg-desktop-portal-gigas:
#   XDP_GIGAS_MODE     "account"
#   XDP_GIGAS_REASON   why the app asks, to show the user (may be empty)
#   XDP_GIGAS_OUT      file to write the shared information to
#   XDP_GIGAS_APP_ID   sanitized caller app id (may be empty)
#   XDP_GIGAS_DEBUG    "1" | "0"
#
# Contract: write "id=<user id>", "name=<real name>" and optionally
# "image=<absolute path or file:// URI>" lines to "$XDP_GIGAS_OUT" to share;
# write nothing to decline. A non-zero exit is a failure.

set -eu

if [ "${XDP_GIGAS_DEBUG:-0}" = "1" ]; then
    set -x
fi

if [ -n "${XDP_GIGAS_CUSTOM_CMD:-}" ]; then
    exec "$XDP_GIGAS_CUSTOM_CMD" "$@"
fi

# Replace with a confirmation, e.g.:
#   printf 'id=%s\nname=%s\n' "$(id -un)" "$(id -un)" > "$XDP_GIGAS_OUT"
printf 'xdg-desktop-portal-gigas: customize %s (app=%s)\n' "$0" "${XDP_GIGAS_APP_ID:-}" >&2
exit 1
