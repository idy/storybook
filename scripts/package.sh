#!/usr/bin/env bash
# scripts/package.sh [TARGET...]: builds Storybook for each target and
# writes its .gzl to dist/. With no target it builds the Gizlet OS package.
#
# Gizlet OS (aarch64-unknown-linux-gnu) needs zig, the Rust target and Gizlet
# runtime 1's libraylib.so in GIZLET_RAYLIB_LIB (gizlet/os builds it with
# `bazel build --config=r36s //runtime:raylib`). macOS targets build on a Mac,
# the Windows target on Windows with Visual Studio's C++ tools, CMake and LLVM.
# Packing needs Python 3.11 or newer: set PYTHON when python3 is older.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
PYTHON=${PYTHON:-python3}
"$PYTHON" -c 'import sys, tomllib; sys.exit(sys.version_info < (3, 11))' 2>/dev/null || {
    echo "package: $PYTHON is older than Python 3.11; set PYTHON to a newer one" >&2
    exit 1
}
version=$("$PYTHON" -c 'import tomllib; print(tomllib.load(open("gizlet.toml", "rb"))["version"])')
host=$(uname -s)

if [[ $# -eq 0 ]]; then
    set -- aarch64-unknown-linux-gnu
fi

for target in "$@"; do
    exe=storybook
    features=()
    case "$target" in
        wasm32-unknown-emscripten)
            scripts/dev.sh web --gizlet
            "$PYTHON" scripts/pack.py "$target" dist/web
            continue
            ;;
        aarch64-unknown-linux-gnu)
            : "${GIZLET_RAYLIB_LIB:?set GIZLET_RAYLIB_LIB to the folder holding runtime 1 libraylib.so}"
            [[ -f "$GIZLET_RAYLIB_LIB/libraylib.so" ]] || { echo "package: no libraylib.so in $GIZLET_RAYLIB_LIB" >&2; exit 1; }
            # bindgen reads raylib.h for the device: give it zig's glibc headers.
            zig_lib=$(zig env | sed -n -e 's/.*\.lib_dir = "\(.*\)".*/\1/p' -e 's/.*"lib_dir": *"\([^"]*\)".*/\1/p')
            inc=$zig_lib/libc/include
            [[ -d "$inc/generic-glibc" ]] || { echo "package: zig's glibc headers are missing under $inc" >&2; exit 1; }
            export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER="$root/scripts/zig-cc"
            export CC_aarch64_unknown_linux_gnu="$root/scripts/zig-cc"
            export BINDGEN_EXTRA_CLANG_ARGS_aarch64_unknown_linux_gnu="-isystem $inc/aarch64-linux-gnu -isystem $inc/generic-glibc -isystem $inc/any-linux-any"
            features=(--features gizlet-os)
            ;;
        aarch64-apple-darwin | x86_64-apple-darwin)
            [[ $host == Darwin ]] || { echo "package: $target builds only on macOS" >&2; exit 1; }
            ;;
        x86_64-pc-windows-msvc)
            case "$host" in
                MINGW* | MSYS* | CYGWIN*) ;;
                *) echo "package: $target builds only on Windows" >&2; exit 1 ;;
            esac
            exe=storybook.exe
            ;;
        *)
            echo "package: gizlet.toml declares no package for $target" >&2
            exit 1
            ;;
    esac
    GIZLET_APP_VERSION="$version" cargo build --release --locked --target "$target" ${features[@]+"${features[@]}"}
    binary="${CARGO_TARGET_DIR:-$root/target}/$target/release/$exe"
    "$PYTHON" scripts/pack.py "$target" "$binary"
done
