#!/usr/bin/env sh
# Starter chooser script for xdg-desktop-portal-gigas.
#
# Copy to ~/.config/xdg-desktop-portal-gigas/chooser.sh, make it executable
# (chmod +x), and edit it to launch your preferred terminal and file manager.
#
# Environment variables always provided by xdg-desktop-portal-gigas:
#   XDP_GIGAS_MODE          "open" | "save" | "save-files"
#   XDP_GIGAS_MULTIPLE      "1" | "0"
#   XDP_GIGAS_DIRECTORY     "1" | "0"
#   XDP_GIGAS_SAVE          "1" | "0"
#   XDP_GIGAS_PATH          starting directory (open/save-files) or target path (save)
#   XDP_GIGAS_OUT           output file: write newline-separated absolute paths here
#   XDP_GIGAS_TITLE         sanitized dialog title (may be empty)
#   XDP_GIGAS_APP_ID        sanitized caller app id (may be empty)
#   XDP_GIGAS_CURRENT_NAME  suggested filename for save mode (may be empty)
#   XDP_GIGAS_ACCEPT_LABEL  optional accept button label (may be empty)
#   XDP_GIGAS_DEBUG         "1" | "0"
#
# Matching CLI flags are also passed directly to this script:
#   --mode <open|save|save-files> --path <path> --out <out_file>
#   [--multiple] [--directory] [--save] [--title <title>] [--app-id <id>] [--debug]
#
# Output contract:
#   Write selected absolute path(s), one per line, to "$XDP_GIGAS_OUT".
#   Exit 0 with an empty "$XDP_GIGAS_OUT" to cancel the dialog.

set -eu

if [ "${XDP_GIGAS_DEBUG:-0}" = "1" ]; then
    set -x
fi

mode="${XDP_GIGAS_MODE:?XDP_GIGAS_MODE is required}"
path="${XDP_GIGAS_PATH:?XDP_GIGAS_PATH is required}"
out="${XDP_GIGAS_OUT:?XDP_GIGAS_OUT is required}"

# Optional hook allowing automated tests or thin wrapper configs to supply a command
# without editing this template.
if [ -n "${XDP_GIGAS_CUSTOM_CMD:-}" ]; then
    exec "$XDP_GIGAS_CUSTOM_CMD" "$@"
fi

# Replace the block below with your terminal emulator and file manager of choice.
# For example:
#   exec my-terminal --title "${XDP_GIGAS_TITLE:-File Chooser}" -e \
#       my-file-manager --chooser-file="$out" "$path"
printf 'xdg-desktop-portal-gigas: customize %s for mode=%s path=%s\n' "$0" "$mode" "$path" >&2
exit 1
