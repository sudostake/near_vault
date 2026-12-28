#!/usr/bin/env bash
set -euo pipefail

TOOLCHAIN="${CONTRACT_TOOLCHAIN:-1.99.1}"

exec rustup run "${TOOLCHAIN}" cargo clippy --target wasm32-unknown-unknown -- -D warnings
