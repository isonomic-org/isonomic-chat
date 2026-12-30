#!/usr/bin/env bash
# Copyright 2026 Anud Inc.
# SPDX-License-Identifier: GPL-3.0-or-later
# Run with an unused scratch directory. No network or model download.
set -euo pipefail
root="${1:?scratch directory}"
library="$root/crates/library"
mkdir -p "$library/models" "$root/cache"
printf sample > "$root/cache/second"
sha=$(shasum -a 256 "$root/cache/second" | cut -d' ' -f1)
curl() { touch "$attempt"; echo "unexpected download" >&2; return 1; }
export attempt="$root/download-attempt"
export -f curl
pick() { bash "$(dirname "$0")/model.sh" "$root" "$root/cache"; }
echo '{"models":[]}' > "$library/models.json"
cat > "$library/models/files.json" <<JSON
{"models":[
 {"id":"missing","family":"small","size_bytes":1,"source_url":null,"sha256":"$sha","file_name":"missing"},
 {"id":"other-file","family":"other","size_bytes":1,"source_url":"https://example.org/a","sha256":"$sha","file_name":"other"},
 {"id":"small-file","family":"small","size_bytes":2,"source_url":"https://example.org/b","sha256":"$sha","file_name":"first"},
 {"id":"big-file","family":"big","size_bytes":3,"source_url":"https://example.org/c","sha256":"$sha","file_name":"second"}
]}
JSON
if pick 2>"$root/reason"; then exit 1; fi
grep -q "Need two downloadable chat models" "$root/reason"
echo "PASS missing metadata stops before download"
mkdir -p "$library/catalogue/models"
echo '{"models":[{"id":"other","jobs":["embeddings"]},{"id":"small","jobs":["chat"]},{"id":"big","jobs":["chat"]}]}' > "$library/catalogue/models/jobs.json"
[[ $(pick) == "$root/cache/second" ]]
echo "PASS chat jobs joined to files by family, cached hash verified"
jq 'del(.models[-1].source_url)' "$library/models/files.json" > "$root/limited.json"
cp "$root/limited.json" "$library/models/files.json"
if pick 2>"$root/reason"; then exit 1; fi
grep -q "Need two downloadable chat models" "$root/reason"
[[ ! -e "$attempt" ]]
echo "PASS null and absent URLs excluded before ranking or download"
