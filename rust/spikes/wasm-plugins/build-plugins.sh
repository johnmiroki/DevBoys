#!/bin/sh
# Builds the guest plugins for wasm32-wasip2 and copies the two tool plugins to target/plugins, where the host
# loads them. The group probe stays in target/wasm32-wasip2/release, where tests/probe.rs loads it.
set -e
cd "$(dirname "$0")"
cargo build --release --target wasm32-wasip2 -p base64-text-plugin -p color-blindness-plugin -p group-probe-plugin
mkdir -p target/plugins
cp target/wasm32-wasip2/release/base64_text_plugin.wasm target/wasm32-wasip2/release/color_blindness_plugin.wasm target/plugins/
ls -l target/plugins
