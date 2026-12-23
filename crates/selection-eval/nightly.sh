#!/usr/bin/env bash
# Copyright 2026 Anud Inc.
# SPDX-License-Identifier: GPL-3.0-or-later
#
# nightly.sh <kit> <i>/<n> <folder>
# Runs the kit's model (see fetch.sh) and puts one part of the prompts to it:
# three times with the components, then once without.
set -euo pipefail
kit="$1"
part="$2"
out="$3"
port=8099
mkdir -p "$out"

server="$kit/server/$(cat "$kit/server/binary")"
# An artifact loses the mark that a file may be run.
chmod +x "$server" "$kit/selection-eval"
mapfile -t args < "$kit/server/args"
if [ -f "$kit/server/template" ]; then
  args+=(--chat-template-file "$kit/server/template")
fi
# One conversation at a time in 16k tokens, thinking off: as the app has it.
# The start every prompt shares is kept in steps of 512 tokens, so it is read once.
"$server" -m "$kit/model.gguf" -c 16384 -np 1 --jinja -rea off -b 512 -cms 512 \
  "${args[@]}" \
  --host 127.0.0.1 --port "$port" > "$out/server.log" 2>&1 &
running=$!
trap 'kill "$running"' EXIT

ready=""
for _ in $(seq 120); do
  if curl -fs -o /dev/null "http://127.0.0.1:$port/health"; then ready=yes; break; fi
  kill -0 "$running" || break
  sleep 2
done
if [ -z "$ready" ]; then
  tail -n 40 "$out/server.log"
  echo "::error::The model server did not start."
  exit 1
fi

play() {
  "$kit/selection-eval" play --url "http://127.0.0.1:$port/v1/chat/completions" \
    --model local --shard "$part" --out "$out" --seconds 900 "$@"
}
play --times 3
play --setup bare
