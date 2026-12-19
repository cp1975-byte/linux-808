#!/bin/sh
# Builds the optimised plug-in and puts ready-to-use VST3 and CLAP bundles in dist/.
set -e
cd "$(dirname "$0")"
FEATURES=""
# The original's banks are built in only when their converted files are here (not in public packages).
if [ -f src/banks/preset.json ] && [ "${PUBLIC:-0}" != "1" ]; then FEATURES="--features original-banks"; fi
cargo build --release $FEATURES
mkdir -p dist/LINUX-808.vst3/Contents/x86_64-linux
cp target/release/liblinux808.so dist/LINUX-808.vst3/Contents/x86_64-linux/LINUX-808.so
cp target/release/liblinux808.so dist/LINUX-808.clap
cp target/release/linux808 dist/linux808
echo "Bundles are in $(pwd)/dist"
