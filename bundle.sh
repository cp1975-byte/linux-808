#!/bin/sh
# Builds the optimised plug-in and puts ready-to-use VST3 and CLAP bundles in dist/.
set -e
cd "$(dirname "$0")"
FEATURES=""
# The original's banks are built in only when their converted files are here (not in public packages).
if [ -f src/banks/preset.json ] && [ "${PUBLIC:-0}" != "1" ]; then FEATURES="--features original-banks"; fi
cargo build --release $FEATURES
rm -rf dist/LINUX-808.vst3 dist/LINUX-808.clap
mkdir -p dist/LINUX-8080.vst3/Contents/x86_64-linux
cp target/release/liblinux808.so dist/LINUX-8080.vst3/Contents/x86_64-linux/LINUX-8080.so
cp target/release/liblinux808.so dist/LINUX-8080.clap
cp target/release/linux808 dist/linux808
echo "Bundles are in $(pwd)/dist"
