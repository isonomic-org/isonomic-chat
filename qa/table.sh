#!/usr/bin/env bash
# Copyright 2026 Anud Inc.
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Prints a table of target/qa as Markdown, for a run's summary.
#   bash qa/table.sh target/qa/perf.tsv "Speed"
set -euo pipefail
[ -f "$1" ] || { echo "No table: $1 was not written."; exit 0; }
printf '### %s\n\n' "$2"
awk -F'\t' '{
  row = "|"; rule = "|"
  for (i = 1; i <= NF; i++) { row = row " " $i " |"; rule = rule " --- |" }
  print row
  if (NR == 1) print rule
}' "$1"
echo
