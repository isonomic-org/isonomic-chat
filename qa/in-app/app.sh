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
  git -C "$chat" rev-parse HEAD > CHAT_REF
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
  say "Played with this Chat, \`$(pin CHAT_REF)\`."
else
  git checkout -q -- CHAT_REF Cargo.toml Cargo.lock
  echo "::warning::the app does not build with this Chat; the runs use the one it pins" >&2
  say "**The app does not build with this Chat** (the reason is in the log). Played with the one it pins, \`$(pin CHAT_REF)\`."
  program=$(build)
fi
[ -x "$program" ] || { echo "no program at $program" >&2; exit 1; }
echo "$program"
