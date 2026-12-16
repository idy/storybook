#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ -z "${PYTHON:-}" ]]; then
    PYTHON=python3
    for exe in python3 python3.12 python3.11 python; do
        if command -v "$exe" >/dev/null && "$exe" -c 'import tomllib' 2>/dev/null; then
            PYTHON=$exe; break
        fi
    done
fi
export PYTHON
cmd=${1:-run}
if (($#)); then shift; fi
case "$cmd" in
    run) exec cargo run --release --locked -- "$@" ;;
    build) exec cargo build --release --locked "$@" ;;
    test)
        cargo test --locked
        "$PYTHON" -B tests/routes/test_routes.py
        "$PYTHON" -B tests/content/test_books.py
        "$PYTHON" -B tests/xhs/test_pack.py
        node tests/web/score.cjs data/verne data/tide
        ;;
    web) exec "$PYTHON" tools/build_web.py data/verne data/tide --output dist/web "$@" ;;
    test-web) exec node tests/web/play.cjs dist/web "${1:-web}" ;;
    package) exec scripts/package.sh "$@" ;;
    *) echo "usage: $0 run|build|test|web|test-web|package [targets...]" >&2;exit 2 ;;
esac
