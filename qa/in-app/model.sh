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

catalogue=()
if [[ -d "$library/catalogue/models" ]]; then
  catalogue=("$library"/catalogue/models/*.json)
fi
model="$(jq -ers '
  [.[].models[] | select((.jobs // []) | index("chat")) | .id] as $chat
  | [.[].models[]
     | select(.draft != true and .sha256 and .file_name and .size_bytes)
     | select(.source_url | strings | startswith("https://"))
     | .family as $family
     | select(((.capabilities // []) | index("chat")) or ($chat | index($family)))]
  | sort_by(.size_bytes, .id)[1] // error("Need two downloadable chat models")
  | "\(.source_url) \(.sha256) \(.file_name)"' \
  "$library/models.json" "$library"/models/*.json "${catalogue[@]}")"
read -r url sha name <<<"$model"
file="$2/$name"
whole() { echo "$sha  $file" | shasum -a 256 -c - > /dev/null 2>&1; }
if ! whole; then
  curl -fsSL --retry 5 --retry-all-errors -o "$file" "$url"
  whole || { echo "the model's file is not the recorded one" >&2; exit 1; }
fi
echo "$file"
