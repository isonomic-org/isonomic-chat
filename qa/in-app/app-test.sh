#!/usr/bin/env bash
# Copyright 2026 Anud Inc.
# SPDX-License-Identifier: GPL-3.0-or-later
# Run with an unused scratch directory. Stub the build and sibling checkouts.
set -euo pipefail
script=$(cd "$(dirname "$0")" && pwd)/app.sh
mkdir -p "${1:?scratch directory}"
cd "$1"
mkdir -p requested desktop/{packaging/ci,qa/app}
echo sdk > requested/SDK_REF
echo ui-request > requested/UI_REF
echo 'isonomic-editor = "1"' > requested/Cargo.toml
cd desktop
cp ../requested/{SDK_REF,UI_REF,Cargo.toml} .
echo pinned > CHAT_REF
printf '#!/bin/sh\nexit 0\n' > packaging/ci/prepare.sh
printf '#!/bin/sh\necho /bin/sh\n' > qa/app/build.sh
chmod +x packaging/ci/prepare.sh qa/app/build.sh
git() {
  case "$*" in
    'rev-parse HEAD') echo desktop-head ;;
    '-C ../requested rev-parse HEAD') echo requested-head ;;
    '-C ../isonomic-chat rev-parse HEAD') cat CHAT_REF ;;
    '-C ../isonomic-ui rev-parse HEAD') echo ui-head ;;
    'checkout -q -- CHAT_REF Cargo.toml Cargo.lock') echo pinned > CHAT_REF ;;
    *) return 1 ;;
  esac
}
export -f git
check_summary() {
  export GITHUB_STEP_SUMMARY="$PWD/$1"
  [[ $(bash "$script" ../requested 2> "$1.log") == /bin/sh ]]
  grep -Fxq 'Requested Chat `requested-head`, Desktop `desktop-head`, UI (Chat pin) `ui-request`.' "$1"
  grep -Fxq "Built ($2) with Chat \`$3\`, Desktop \`desktop-head\`, UI \`ui-head\`." "$1"
  echo "PASS $2 reports actual checkouts and preserves program output"
}
check_summary direct "requested Chat" requested-head
echo ui-other > UI_REF
check_summary fallback "Desktop fallback" pinned
