#!/usr/bin/env sh
# Generic Print script template for xdg-desktop-portal-gigas.
#
# Copy to ~/.config/xdg-desktop-portal-gigas/print.sh, make it executable
# (chmod +x), and edit it to pick a printer and print.
# Ready-to-use preset: examples/presets/print-lp.sh
#
# Environment variables provided by xdg-desktop-portal-gigas:
#   XDP_GIGAS_MODE           "prepare" (PreparePrint) | "print" (Print)
#   XDP_GIGAS_TITLE          the dialog's title (may be empty)
#   XDP_GIGAS_SETTINGS_FILE  print settings as key=value lines (GTK keys: printer,
#                            n-copies, duplex, ...): the app's on prepare; the ones
#                            prepare chose on print (empty when the app skipped it)
#   XDP_GIGAS_FILE           the document to print (print only)
#   XDP_GIGAS_OUT            file to write the answer to
#   XDP_GIGAS_APP_ID         sanitized caller app id (may be empty)
#   XDP_GIGAS_DEBUG          "1" | "0"
#
# Contract:
#   prepare: write the chosen settings as key=value lines to "$XDP_GIGAS_OUT";
#            nothing cancels.
#   print:   print "$XDP_GIGAS_FILE" and exit 0; write "cancel" to cancel.
#   A non-zero exit is a failure.

set -eu

if [ "${XDP_GIGAS_DEBUG:-0}" = "1" ]; then
    set -x
fi

if [ -n "${XDP_GIGAS_CUSTOM_CMD:-}" ]; then
    exec "$XDP_GIGAS_CUSTOM_CMD" "$@"
fi

# Replace with your printing, e.g. prepare: `cat "$XDP_GIGAS_SETTINGS_FILE" > "$XDP_GIGAS_OUT"`
# and print: `lp "$XDP_GIGAS_FILE"`.
printf 'xdg-desktop-portal-gigas: customize %s (mode=%s)\n' "$0" "${XDP_GIGAS_MODE:-}" >&2
exit 1
