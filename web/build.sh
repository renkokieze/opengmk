#!/bin/sh
# Builds gm8emulator for the browser into web/out (gm8emulator.js, gm8emulator.wasm, player.html).
# Needs emsdk's emcc on PATH (and EMCC = its emcc.exe on Windows, see WEB-PORT.md).
# FULL=1 builds with the release profile's thin LTO (slow, needs a few GB of RAM).
set -e
cd "$(dirname "$0")/.."
WEB="$PWD/web"
WEBN="$(cygpath -m "$WEB" 2>/dev/null || echo "$WEB")"   # emcc.exe wants C:/ paths

L="-C link-arg="
FLAGS="-C panic=abort"
for a in \
  -sJSPI \
  -sENVIRONMENT=web \
  -sALLOW_MEMORY_GROWTH=1 -sINITIAL_MEMORY=128MB -sMAXIMUM_MEMORY=2GB -sSTACK_SIZE=16MB \
  -sMIN_WEBGL_VERSION=2 -sMAX_WEBGL_VERSION=2 -sGL_ENABLE_GET_PROC_ADDRESS=1 \
  -sFORCE_FILESYSTEM=1 -lidbfs.js \
  -sINVOKE_RUN=0 -sEXIT_RUNTIME=1 \
  -sEXPORTED_RUNTIME_METHODS=FS,IDBFS,callMain,HEAPU8 \
  -sASSERTIONS=${ASSERTIONS:-1} \
  "--js-library=$WEBN/gm8web.lib.js" ; do
  FLAGS="$FLAGS $L$a"
done
export RUSTFLAGS="$FLAGS"

if [ -z "$FULL" ]; then
  export CARGO_PROFILE_RELEASE_LTO=false
  export CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16
fi
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}"

cargo build -p gm8emulator --target wasm32-unknown-emscripten --release

OUT="$WEB/out"
mkdir -p "$OUT"
cp target/wasm32-unknown-emscripten/release/gm8emulator.js target/wasm32-unknown-emscripten/release/gm8emulator.wasm "$OUT/"
cp "$WEB/player.html" "$OUT/"
ls -l "$OUT"
