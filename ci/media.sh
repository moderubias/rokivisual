#!/usr/bin/env bash
# Optional end-to-end checks for format converters on the host.
set -euo pipefail
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}"
export CARGO_PROFILE_DEV_DEBUG="${CARGO_PROFILE_DEV_DEBUG:-0}"
cd "$(dirname "$0")/.."
cargo build --locked --all-features --example export
target_dir=$(cargo metadata --locked --no-deps --format-version 1 | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')
mkdir -p "$target_dir/media"
cd "$target_dir/media"
"$target_dir/debug/examples/export"
gs -q -dSAFER -dBATCH -dNOPAUSE -sDEVICE=nullpage plot.ps plot.eps
for file in plot.jpg plot.bmp plot.tiff plot.webp; do
    test "$(identify -regard-warnings -format '%wx%h' "$file")" = 480x270
done
for file in travel.mp4 travel.webm; do
    frames=$(ffprobe -v error -select_streams v:0 -count_frames -show_entries stream=nb_read_frames -of csv=p=0 "$file")
    test "$frames" = 24
    echo "$file contains $frames decoded video frames"
done
