#!/usr/bin/env bash
# Собирает версию для браузера в папку сборка/веб.
# Нужны: rustup target add wasm32-unknown-unknown, cargo install wasm-bindgen-cli
# (той же версии, что wasm-bindgen в Cargo.lock) и по желанию wasm-opt.
# Быстрая сборка для проверки: PROFILE=release инструменты/собрать-веб.sh
set -euo pipefail
cd "$(dirname "$0")/.."
PROFILE=${PROFILE:-web}
OUT=сборка/веб
cargo build -p genofond --lib --target wasm32-unknown-unknown --profile "$PROFILE"
rm -rf "$OUT" && mkdir -p "$OUT"
wasm-bindgen --target web --no-typescript --out-dir "$OUT" "target/wasm32-unknown-unknown/$PROFILE/genofond_editor.wasm"
WASM=$OUT/genofond_editor_bg.wasm
if [ "$PROFILE" = web ] && command -v wasm-opt >/dev/null; then
  wasm-opt -Os --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext --enable-mutable-globals --enable-reference-types --enable-multivalue "$WASM" -o "$WASM.tmp" && mv "$WASM.tmp" "$WASM"
fi
sed "s/@@SIZE@@/$(stat -c %s "$WASM")/" editor/web/index.html > "$OUT/index.html"
du -h "$OUT"/*
