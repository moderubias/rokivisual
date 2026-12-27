#!/usr/bin/env bash
# Optional external comparison. Keep Python dependencies isolated from the project.
set -euo pipefail
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}"
cd "$(dirname "$0")/.."
target_dir=$(cargo metadata --locked --no-deps --format-version 1 | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')
mkdir -p "$target_dir/compare"
cargo build --locked --release --no-default-features --features png --bench compare --message-format=json > "$target_dir/compare/build.jsonl"
OPENBLAS_NUM_THREADS=1 OMP_NUM_THREADS=1 MPLBACKEND=Agg uv run --script ci/compare.py "$target_dir/compare"
