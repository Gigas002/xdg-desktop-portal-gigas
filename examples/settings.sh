#!/usr/bin/env sh
# Optional dynamic settings override script template for xdg-desktop-portal-gigas.
#
# By default, [settings] serves static values directly from config.toml with zero
# subprocess overhead. To dynamically override settings (e.g., from a theme toggle
# file), set `script = "settings.sh"` under [settings] in config.toml and copy
# this script to ~/.config/xdg-desktop-portal-gigas/settings.sh (chmod +x).
#
# Environment variables provided by xdg-desktop-portal-gigas:
#   XDP_GIGAS_MODE   "settings"
#   XDP_GIGAS_OUT    output file: write tab-separated setting overrides here
#   XDP_GIGAS_DEBUG  "1" | "0"
#
# Output format (one setting per line, `#` comments and blank lines ignored):
#   <namespace><TAB><key><TAB><type><TAB><value>
#   Supported <type> values: u32, i64, f64, bool, str, rgb (#RRGGBB)

set -eu

if [ "${XDP_GIGAS_DEBUG:-0}" = "1" ]; then
    set -x
fi

out="${XDP_GIGAS_OUT:?XDP_GIGAS_OUT is required}"

if [ -n "${XDP_GIGAS_CUSTOM_CMD:-}" ]; then
    exec "$XDP_GIGAS_CUSTOM_CMD" "$@"
fi

# Example dynamic overrides (replace with your theme state lookup):
cat <<'EOF' > "$out"
org.freedesktop.appearance	color-scheme	u32	1
org.freedesktop.appearance	contrast	u32	0
EOF
