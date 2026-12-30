#!/usr/bin/env bash
# Copyright 2026 Anud Inc.
# SPDX-License-Identifier: GPL-3.0-or-later
# Run with an unused scratch directory. All transfers use the stub below.
set -euo pipefail
root="${1:?scratch directory}"
library="$root/crates/library"
mkdir -p "$library" "$root/cache"
sha=$(printf sample | shasum -a 256 | cut -d' ' -f1)
export attempt="$root/attempt" target="$root/cache/model-2.gguf"
export source_url='https://example.org:443/path/[1-3]?q={a,b}'
curl() {
  printf '%s\n' "$@" >> "$attempt"
  printf sample > "$target"
}
export -f curl
pick() { bash "$(dirname "$0")/model.sh" "$root" "$root/cache"; }
catalogue() {
  jq -n --arg sha "$sha" --arg url "$source_url" --arg key "$1" --arg value "$2" '
    {capabilities:["chat"],sha256:$sha,source_url:$url} as $base
    | {models:[
        ($base + {id:"first",size_bytes:1,file_name:"one"}),
        ($base + {id:"second",size_bytes:2,file_name:"model-2.gguf",sha256:($sha|ascii_upcase)}
         | .[$key]=$value)
      ]}' > "$library/models.json"
}
reject() {
  local key=$1 value
  shift
  for value in "$@"; do
    catalogue "$key" "$value"
    if pick 2>"$root/reason"; then echo "accepted invalid $key" >&2; exit 1; fi
    grep -q "Need two downloadable chat models" "$root/reason"
    [[ ! -e "$attempt" ]]
  done
  echo "PASS rejected $# invalid $key values before download"
}
reject source_url http://example.org https:///path https://:443/a https://?q https://#x \
  https://user@ https://bad..host https://example.org:65536 'https://a b' $'https://a/b\n'
reject file_name . .. ../escape /absolute 'dir\file' dir/file 'a b' $'a\nb' -o ''
reject sha256 "${sha:1}" "${sha}a" "g${sha:1}" "$sha extra" "$sha"$'\n'
ln -s "$root/outside" "$root/cache/link"
catalogue file_name link
if pick 2>"$root/reason"; then exit 1; fi
grep -q "symbolic link" "$root/reason"
[[ ! -e "$attempt" ]]
echo "PASS refused a cache symlink before download"
catalogue source_url "$source_url"
[[ $(pick) == "$target" ]]
printf '%s\n' -q --globoff --proto '=https' --proto-redir '=https' -fsSL \
  --retry 5 --retry-all-errors -o "$target" -- "$source_url" > "$root/expected"
cmp "$root/expected" "$attempt"
echo 'PASS literal URL, HTTPS only including redirects, verified stub output'
