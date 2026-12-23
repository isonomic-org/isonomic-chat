#!/usr/bin/env bash
# Copyright 2026 Anud Inc.
# SPDX-License-Identifier: GPL-3.0-or-later
#
# fetch.sh <isonomic-inference> <isonomic-capsule> <folder>
# Fetches the model a new user is offered and the server that runs it, as the
# two checkouts name them, each checked against the hash recorded there.
set -euo pipefail
library="$1/crates/library"
sidecars="$2/sidecars.json"
out="$3"
mkdir -p "$out/server"

fetch() { # url, sha256, file
  curl -fsSL --retry 5 --retry-all-errors -o "$3" "$1"
  echo "$2  $3" | sha256sum -c --quiet -
}

id="$(jq -er .default_chat "$library/models.json")"
model="$(cat "$library/models.json" "$library"/models/*.json |
  jq -ers --arg id "$id" '[.. | objects | select(.id? == $id and .sha256?)][0] | "\(.source_url) \(.sha256)"')"
read -r url sha <<<"$model"
fetch "$url" "$sha" "$out/model.gguf"

server="$(jq -er '[.sidecars[] | select((.binaryInDir // "") | endswith("-server"))][0]
  | .binaryInDir as $bin | .targets["x86_64-unknown-linux-gnu"]
  | "\(.url) \(.sha256) \(.pathInArchive)/\($bin)"' "$sidecars")"
read -r url sha binary <<<"$server"
fetch "$url" "$sha" "$out/server.archive"
tar -xzf "$out/server.archive" -C "$out/server"
rm "$out/server.archive"
test -f "$out/server/$binary"
echo "$binary" > "$out/server/binary"

# How the app launches it: its sampling, and its template for one family of
# models. What is not found there would not be the app's setup, so it fails.
worker="$2/crates/gateway/src/chat_worker.rs"
sampling="$(sed -n '/^pub const CHAT_SAMPLING/,/^];/p' "$worker" | grep -o '"[^"]*"' | tr -d '"')"
family="$(sed -n 's/^const HISTORY_KEPT_FAMILY.*"\(.*\)";$/\1/p' "$worker")"
[ -n "$sampling" ] && [ -n "$family" ]
printf '%s\n' "$sampling" > "$out/server/args"
if [[ "$id" == "$family"* ]]; then
  cp "$2/crates/gateway/templates/history-kept.jinja" "$out/server/template"
fi
