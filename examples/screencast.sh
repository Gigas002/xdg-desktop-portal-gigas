#!/usr/bin/env sh
# Generic ScreenCast script template for xdg-desktop-portal-gigas.
#
# Copy to ~/.config/xdg-desktop-portal-gigas/screencast.sh, make it executable
# (chmod +x), and edit it to pick a source and stream it to PipeWire.
# Ready-to-use preset: examples/presets/screencast-waycast-tofi.sh
#
# Environment variables provided by xdg-desktop-portal-gigas:
#   XDP_GIGAS_MODE     "screencast"
#   XDP_GIGAS_TYPES    what the app accepts: "monitor", "window" or "monitor,window"
#   XDP_GIGAS_CURSOR   "hidden" | "embedded" (paint the cursor into the frames)
#   XDP_GIGAS_PERSIST  "0" (forget the choice) | "1" (while the app runs) | "2" (until revoked)
#   XDP_GIGAS_RESTORE  the restore text this script wrote last time, when the app restores
#                      (may be empty; reuse it without asking when the source still exists)
#   XDP_GIGAS_OUT      file to write the choice to
#   XDP_GIGAS_APP_ID   sanitized caller app id (may be empty)
#   XDP_GIGAS_DEBUG    "1" | "0"
#
# Contract:
#   1. Write one line to "$XDP_GIGAS_OUT": "monitor <restore text>" or
#      "window <restore text>". The restore text is yours (e.g. "output DP-1"): the
#      portal hands it back as XDP_GIGAS_RESTORE next time.
#   2. Then stream: the first line on stdout is the PipeWire node id (what
#      `waycast --pipewire` prints), and keep running (prefer `exec`). Closing the
#      session kills the script; exiting closes the session.
#   Exit 0 without printing a node id to cancel; a non-zero exit is a failure.

set -eu

if [ "${XDP_GIGAS_DEBUG:-0}" = "1" ]; then
    set -x
fi

if [ -n "${XDP_GIGAS_CUSTOM_CMD:-}" ]; then
    exec "$XDP_GIGAS_CUSTOM_CMD" "$@"
fi

# Replace with your picker and streamer, e.g. the first output:
#   output="$(wayshot -l | head -n 1)"
#   printf 'monitor output %s\n' "$output" > "$XDP_GIGAS_OUT"
#   exec waycast --pipewire -o "$output"
printf 'xdg-desktop-portal-gigas: customize %s (types=%s)\n' "$0" "${XDP_GIGAS_TYPES:-}" >&2
exit 1
