#!/usr/bin/env bash
# Native == WASM: build kernel.wasm, run the same seeds and years natively and
# in WebAssembly (Node), and fail if any state hash differs.
#   tools/check.sh [years] [seed ...]      (default: 100 years, seeds 1 and 20261207)
set -euo pipefail
cd "$(dirname "$0")/.."
years="${1:-100}"
shift || true
seeds=("$@")
[ "${#seeds[@]}" -gt 0 ] || seeds=(1 20261207)

./build.sh
cargo build --manifest-path kernel/Cargo.toml --release --example hash

status=0
for seed in "${seeds[@]}"; do
  native="$(kernel/target/release/examples/hash "$seed" "$years" 4)"
  wasm="$(node tools/determinism.mjs "$seed" "$years" 4)"
  if [ "$native" == "$wasm" ]; then
    echo "seed $seed: native == wasm over $years years"
    echo "$native" | sed 's/^/    /'
  else
    echo "seed $seed: MISMATCH between native and wasm" >&2
    diff <(echo "$native") <(echo "$wasm") >&2 || true
    status=1
  fi
done
[ "$status" -eq 0 ] && echo "check ok: native and WASM agree" || echo "check FAILED" >&2
exit "$status"
