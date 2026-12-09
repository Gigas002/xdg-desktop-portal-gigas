#!/usr/bin/env sh
# Generic access-permission dialog script template for xdg-desktop-portal-gigas.
#
# Copy to ~/.config/xdg-desktop-portal-gigas/access.sh, make it executable
# (chmod +x), and edit it to prompt the user for permission.
# Ready-to-use preset: examples/presets/access-tofi.sh
#
# Environment variables provided by xdg-desktop-portal-gigas:
#   XDP_GIGAS_MODE         "access"
#   XDP_GIGAS_OUT          output file: write "grant" or "deny" here
#   XDP_GIGAS_TITLE        dialog title
#   XDP_GIGAS_SUBTITLE     dialog subtitle
#   XDP_GIGAS_BODY         explanation text
#   XDP_GIGAS_GRANT_LABEL  optional grant button text
#   XDP_GIGAS_DENY_LABEL   optional deny button text
#   XDP_GIGAS_APP_ID       sanitized caller app id
#   XDP_GIGAS_DEBUG        "1" | "0"
#
# Output contract:
#   Write "grant" (or allow/yes/true/1) to "$XDP_GIGAS_OUT" to allow access.
#   Write "deny" (or empty output) to deny access.

set -eu

if [ "${XDP_GIGAS_DEBUG:-0}" = "1" ]; then
    set -x
fi

out="${XDP_GIGAS_OUT:?XDP_GIGAS_OUT is required}"

if [ -n "${XDP_GIGAS_CUSTOM_CMD:-}" ]; then
    exec "$XDP_GIGAS_CUSTOM_CMD" "$@"
fi

# Replace with your confirmation prompt, e.g.:
#   choice="$(printf '%s\n%s\n' "${XDP_GIGAS_GRANT_LABEL:-Grant}" "${XDP_GIGAS_DENY_LABEL:-Deny}" | my-dmenu)" || choice=""
#   if [ "$choice" = "${XDP_GIGAS_GRANT_LABEL:-Grant}" ]; then
#       printf 'grant\n' > "$out"
#   else
#       printf 'deny\n' > "$out"
#   fi
printf 'xdg-desktop-portal-gigas: customize %s (out=%s)\n' "$0" "$out" >&2
exit 1
