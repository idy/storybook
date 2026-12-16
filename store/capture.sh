#!/usr/bin/env bash
# Capture the six Store frames using only shipped scenes and reader UI.
set -euo pipefail
cd "$(dirname "$0")/.."
binary=${1:-${CARGO_TARGET_DIR:-target}/release/storybook}
export STORYBOOK_WINDOW=1024x768 GIZLET_LANG=zh GIZLET_APP_DIR="$PWD"
capture() {
    STORYBOOK_CAPTURE="$PWD/store/$1.png" STORYBOOK_SCENE="$2" STORYBOOK_AT_MS="$3" "$binary" "${@:4}"
}
capture soup c01s05 920
capture fork c19s02 1430
capture voyage c33s09 1700
capture choice choices 0
capture library bell4 1720 --book data/tide
capture gallery gallery 0
