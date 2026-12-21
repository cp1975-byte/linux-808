#!/bin/sh
# Compiles the sound engine for the web app: docs/app/l808.wasm.
# Needs Rust with the wasm32-unknown-unknown target (rustup target add wasm32-unknown-unknown).
set -e
cd "$(dirname "$0")"
${CARGO:-cargo} build --release --target wasm32-unknown-unknown
cp target/wasm32-unknown-unknown/release/linux808_web.wasm ../docs/app/l808.wasm
ls -l ../docs/app/l808.wasm
