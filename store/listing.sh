#!/usr/bin/env bash
# The Store reads ordinary Git blobs at the release tag. Source art and
# full-size native captures are still in LFS. Export compact previews here.
set -euo pipefail
cd "$(dirname "$0")"
mkdir -p listing
for name in cover soup fork voyage choice library gallery; do
    magick "$name.png" -strip -sampling-factor 4:4:4 -quality 91 "listing/$name.jpg"
done
