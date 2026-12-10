#!/usr/bin/env bash
# Construit la version WebAssembly dans dist/ et la sert sur http://localhost:8000
set -euo pipefail
cd "$(dirname "$0")"

cargo build -p ballistic-client --release --target wasm32-unknown-unknown
rm -rf dist
mkdir -p dist
cp web/index.html web/gl.js dist/
cp target/wasm32-unknown-unknown/release/client.wasm dist/

if [[ "${1:-}" == "--build-only" ]]; then
  exit 0
fi

echo "http://localhost:8000"
python3 -m http.server 8000 --directory dist
