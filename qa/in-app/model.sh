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

shopt -s nullglob
files=("$library/models.json" "$library"/models/*.json "$library"/catalogue/models/*.json)
model="$(jq -ers '
  # Accept catalogue DNS names with an optional port. Keep all three
  # fields single tokens before passing the selected record to read.
  def https_url:
    strings | select(test("[[:space:][:cntrl:]\\\\]") | not)
    | capture("^https://(?<host>[A-Za-z0-9.-]+)(?::(?<port>[0-9]{1,5}))?(?:[/?#].*)?\\z")
    | (.host | length <= 253)
      and (.host | split(".") | all(test("^[A-Za-z0-9](?:[A-Za-z0-9-]{0,61}[A-Za-z0-9])?$")))
      and ((.port // "443" | tonumber) | . > 0 and . <= 65535);
  [.[].models[] | select(.id and ((.jobs // []) | index("chat"))) | .id] as $chat
  | [.[].models[]
     | select(.draft != true and .size_bytes)
     | select(.source_url | https_url)
     | select(.sha256 | strings | test("^[A-Fa-f0-9]{64}\\z"))
     | select(.file_name | strings | test("^[A-Za-z0-9_][A-Za-z0-9_.-]*\\z"))
     | .family as $family
     | select(((.capabilities // []) | index("chat")) or ($chat | index($family)))]
  | sort_by(.size_bytes, .id)[1] // error("Need two downloadable chat models")
  | "\(.source_url) \(.sha256 | ascii_downcase) \(.file_name)"' \
  "${files[@]}")"
read -r url sha name <<<"$model"
file="$2/$name"
[[ ! -L "$file" ]] || { echo "refusing a symbolic link in the model cache" >&2; exit 1; }
whole() { echo "$sha  $file" | shasum -a 256 -c - > /dev/null 2>&1; }
if ! whole; then
  curl -q --globoff --proto "=https" --proto-redir "=https" \
    -fsSL --retry 5 --retry-all-errors -o "$file" -- "$url"
  whole || { echo "the model's file is not the recorded one" >&2; exit 1; }
fi
echo "$file"
