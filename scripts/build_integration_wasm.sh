#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${ROOT_DIR}"

TOOLCHAIN="${CONTRACT_TOOLCHAIN:-1.99.1}"
OUT_DIR="${ROOT_DIR}/tests/res"
mkdir -p "${OUT_DIR}"

rustup run "${TOOLCHAIN}" cargo build --target wasm32-unknown-unknown --release --features integration-test --locked

cp "${ROOT_DIR}/target/wasm32-unknown-unknown/release/near_vault.wasm" "${OUT_DIR}/vault.wasm"
echo "Wrote ${OUT_DIR}/vault.wasm"
