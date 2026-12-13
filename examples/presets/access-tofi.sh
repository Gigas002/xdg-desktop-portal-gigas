#!/usr/bin/env sh
# Preset: AccessDialog permission prompt using tofi (dmenu mode).
#
# Copy to ~/.config/xdg-desktop-portal-gigas/access.sh and chmod +x.

set -eu

if [ "${XDP_GIGAS_DEBUG:-0}" = "1" ]; then
    set -x
fi

out="${XDP_GIGAS_OUT:?XDP_GIGAS_OUT is required}"

if [ -n "${XDP_GIGAS_TITLE:-}" ]; then
    question="$XDP_GIGAS_TITLE"
elif [ -n "${XDP_GIGAS_APP_ID:-}" ]; then
    question="Allow $XDP_GIGAS_APP_ID?"
else
    question="Allow access?"
fi

if [ -n "${XDP_GIGAS_SUBTITLE:-}" ]; then
    question="$question — $XDP_GIGAS_SUBTITLE"
fi

# tofi shows no per-call prompt, so each entry carries the question.
grant_label="${XDP_GIGAS_GRANT_LABEL:-Grant}: $question"
deny_label="${XDP_GIGAS_DENY_LABEL:-Deny}: $question"

choice="$(printf '%s\n%s\n' "$grant_label" "$deny_label" | tofi --mode dmenu)" || choice=""

if [ "$choice" = "$grant_label" ]; then
    printf 'grant\n' > "$out"
else
    printf 'deny\n' > "$out"
fi
