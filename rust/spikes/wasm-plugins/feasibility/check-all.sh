#!/bin/sh
# Builds every group crate for wasm32-wasip2 and records which ones compile.
cd "$(dirname "$0")/.." || exit 1
mkdir -p target/feasibility-logs
for crate in api converters encoders-decoders formatters generators graphic testers testers-without-xml text; do
  if cargo build --release --target wasm32-wasip2 -p "feasibility-$crate" > "target/feasibility-logs/$crate.log" 2>&1; then
    echo "$crate: OK"
  else
    echo "$crate: FAILED (see target/feasibility-logs/$crate.log)"
  fi
done
