#!/usr/bin/env bash
# Build the kernel to WebAssembly and place it next to the Observatory page.
set -euo pipefail
cd "$(dirname "$0")"
rustup target list --installed | grep -q '^wasm32-unknown-unknown$' || rustup target add wasm32-unknown-unknown
cargo build --manifest-path kernel/Cargo.toml --release --target wasm32-unknown-unknown
cp kernel/target/wasm32-unknown-unknown/release/utakata_kernel.wasm kernel.wasm
echo "kernel.wasm: $(wc -c < kernel.wasm) bytes"
