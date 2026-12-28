#!/usr/bin/env bash
set -euo pipefail

HOST_TOOLCHAIN="${HOST_TOOLCHAIN:-1.99.1}"
CONTRACT_TOOLCHAIN="${CONTRACT_TOOLCHAIN:-1.99.1}"
CARGO_NEAR_VERSION="${CARGO_NEAR_VERSION:-0.24.1}"

rustup toolchain install "${HOST_TOOLCHAIN}" --profile minimal \
  --component rustfmt \
  --component clippy \
  --component rust-analyzer

rustup toolchain install "${CONTRACT_TOOLCHAIN}" --profile minimal \
  --component clippy \
  --target wasm32-unknown-unknown

rustup target add wasm32-unknown-unknown --toolchain "${HOST_TOOLCHAIN}"

# Prefer the official prebuilt cargo-near binary. Compiling cargo-near from source
# is slow and is not required for local unit tests or `cargo build --target wasm32`.
if ! command -v cargo-near >/dev/null 2>&1; then
  curl --proto '=https' --tlsv1.2 -LsSf \
    "https://github.com/near/cargo-near/releases/download/cargo-near-v${CARGO_NEAR_VERSION}/cargo-near-installer.sh" | sh
fi
