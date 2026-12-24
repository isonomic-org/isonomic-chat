#!/usr/bin/env bash
# Copyright 2026 Anud Inc.
# SPDX-License-Identifier: GPL-3.0-or-later
#
# model.sh <isonomic-inference> <folder>
# Fetches the catalogue's second smallest chat model (the smallest often
# answers badly), checks it against the hash recorded there, and prints its
# path. A file that is there already and whole is kept.
set -euo pipefail
library="$1/crates/library"
mkdir -p "$2"

model="$(cat "$library/models.json" "$library"/models/*.json | jq -ers '
  [.. | objects | select(.sha256? and .file_name? and (.capabilities? // [] | index("chat")))]
  | sort_by(.size_bytes)[1] | "\(.source_url) \(.sha256) \(.file_name)"')"
read -r url sha name <<<"$model"
file="$2/$name"
whole() { echo "$sha  $file" | shasum -a 256 -c - > /dev/null 2>&1; }
if ! whole; then
  curl -fsSL --retry 5 --retry-all-errors -o "$file" "$url"
  whole || { echo "the model's file is not the recorded one" >&2; exit 1; }
fi
echo "$file"
