#!/usr/bin/env bash
# Build the runnable examples first. Do not write output into the working directory.
set -euo pipefail
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}"
export CARGO_PROFILE_DEV_DEBUG="${CARGO_PROFILE_DEV_DEBUG:-0}"
cd "$(dirname "$0")/.."
cargo build --locked --all-features --examples
target_dir=$(cargo metadata --locked --no-deps --format-version 1 | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')
out="$target_dir/gallery"
mkdir -p "$out"
(
    cd "$out"
    for name in signal gallery research market statistics facets fields matrices relationships custom wave; do
        "$target_dir/debug/examples/$name"
    done
)
python3 ci/gallery.py "$out"
cp "$out/gallery.svg" gallery.svg
mkdir -p docs/assets
cp "$out/signal.svg" "$out/market.png" "$out/fields.png" "$out/statistics.png" "$out/custom.png" docs/assets/
