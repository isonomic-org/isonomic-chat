#!/usr/bin/env bash
# Copyright 2026 Anud Inc.
# SPDX-License-Identifier: GPL-3.0-or-later
#
# app.sh <this repository's checkout>
# Run from a throwaway checkout of isonomic-desktop: it changes files there.
# Builds the app's check build with the Chat of the checkout named, and prints
# the program's path as its last line. When the app does not build with that
# Chat, which a change on one side can bring, it builds the one the app pins
# and says so: the runs are about what the app does, not about the pins.
set -euo pipefail
chat=$1
say() {
  echo "$1" >&2
  if [ -n "${GITHUB_STEP_SUMMARY:-}" ]; then echo "$1" >> "$GITHUB_STEP_SUMMARY"; fi
}
pin() { tr -d '[:space:]' < "$1"; }

requested_chat=$(git -C "$chat" rev-parse HEAD)
desktop=$(git rev-parse HEAD)
pinned_chat=$(git show HEAD:CHAT_REF | tr -d "[:space:]")
say "Requested Chat \`$requested_chat\`, Desktop \`$desktop\`, UI (Chat pin) \`$(pin "$chat/UI_REF")\`."

build() {
  packaging/ci/prepare.sh --engine >&2 && qa/app/build.sh | tail -1
}

with_this_chat() {
  local ref
  for ref in SDK_REF UI_REF; do
    if [ "$(pin $ref)" != "$(pin "$chat/$ref")" ]; then
      say "The app is at another $ref than this Chat."
      return 1
    fi
  done
  echo "$requested_chat" > CHAT_REF
  # Two editors in one window register the same actions, and the app ends as
  # it starts: it takes the one Chat names.
  local editor
  editor=$(grep '^isonomic-editor = ' "$chat/Cargo.toml")
  if ! grep -qxF "$editor" Cargo.toml; then
    grep -v '^isonomic-editor = ' Cargo.toml | awk -v line="$editor" \
      '{ print } /^\[workspace.dependencies\]$/ { print line }' > Cargo.toml.new
    mv Cargo.toml.new Cargo.toml
    say "The app pins another editor than this Chat: built with Chat's."
  fi
  build
}

if program=$(with_this_chat); then
  selection="requested Chat"
  selected_chat=$requested_chat
else
  git checkout -q -- CHAT_REF Cargo.toml Cargo.lock
  echo "::warning::the app does not build with this Chat; the runs use the one it pins" >&2
  selection="Desktop fallback"
  selected_chat=$pinned_chat
  program=$(build)
fi
[ -x "$program" ] || { echo "no program at $program" >&2; exit 1; }
effective_chat=$(git -C ../isonomic-chat rev-parse HEAD)
effective_ui=$(git -C ../isonomic-ui rev-parse HEAD)
effective_desktop=$(git rev-parse HEAD)
say "Built ($selection) with Chat \`$effective_chat\`, Desktop \`$effective_desktop\`, UI \`$effective_ui\`."
# A fallback is useful only when it actually built Desktop's pinned Chat.
# Never hand a stale sibling checkout to the runner, even after a successful build.
ui_ref=UI_REF
[ -f "$ui_ref" ] || ui_ref=../isonomic-sdk/UI_REF
selected_ui=$(pin "$ui_ref")
if [[ "$effective_chat" != "$selected_chat" || "$effective_ui" != "$selected_ui" || "$effective_desktop" != "$desktop" ]]; then
  say "Checkout mismatch. Expected Chat \`$selected_chat\`, Desktop \`$desktop\`, UI \`$selected_ui\`. Playback stopped."
  exit 1
fi
echo "$program"
