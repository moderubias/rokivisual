#!/usr/bin/env bash
# Verify one feature at a time, without workspace feature unification.
set -euo pipefail
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}"
export CARGO_PROFILE_DEV_DEBUG="${CARGO_PROFILE_DEV_DEBUG:-0}"
cd "$(dirname "$0")/.."
for feature in science finance stats png pdf gif images math raster video postscript; do
    cargo check --locked -p rokivisual --no-default-features --features "$feature" --all-targets
done
for crate in core plot render stats finance science; do
    cargo check --locked -p "rokivisual-$crate" --all-targets
done
