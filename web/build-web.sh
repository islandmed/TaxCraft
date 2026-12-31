#!/usr/bin/env bash
set -euo pipefail
export PATH="$HOME/.cargo/bin:$PATH"

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DIST_DIR="$ROOT_DIR/web/dist"

echo "==> Building TaxCraft WebAssembly (wasm32-unknown-unknown, release)..."
cd "$ROOT_DIR"
# Keep local build paths (and the username in them) out of the public WASM file.
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$ROOT_DIR=/taxcraft --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo --remap-path-prefix=$HOME=/build"
cargo build -p tc-ui --target wasm32-unknown-unknown --release

echo "==> Generating JS/WASM bindings with wasm-bindgen..."
rm -rf "$DIST_DIR"
mkdir -p "$DIST_DIR/pkg"
wasm-bindgen \
  --target web \
  --no-typescript \
  --out-dir "$DIST_DIR/pkg" \
  --out-name taxcraft_ui \
  "$ROOT_DIR/target/wasm32-unknown-unknown/release/taxcraft-ui.wasm"

echo "==> Copying static PWA shell, headers, and app icon..."
mkdir -p "$DIST_DIR/app"
cp "$ROOT_DIR/web/index.html" "$ROOT_DIR/web/count.js" "$DIST_DIR/"
cp "$ROOT_DIR/web/app/index.html" "$DIST_DIR/app/index.html"
cp -r "$ROOT_DIR/web/site" "$DIST_DIR/site"
# Without a 404 page, Cloudflare answers a missing file with index.html, and that can get cached as the app file.
cp "$ROOT_DIR/web/404.html" "$DIST_DIR/404.html"
cp "$ROOT_DIR/web/manifest.json" "$DIST_DIR/manifest.json"
cp "$ROOT_DIR/web/_headers" "$DIST_DIR/_headers"
cp "$ROOT_DIR/web/CNAME" "$DIST_DIR/CNAME"
cp "$ROOT_DIR"/assets/icon{,-small,-touch,-maskable}.png "$DIST_DIR/"

if grep -aqF "$HOME" "$DIST_DIR/pkg/taxcraft_ui_bg.wasm"; then
  echo "ERROR: the WASM file still contains local paths ($HOME)" >&2
  exit 1
fi

# Name the app folder after its contents. Browsers and Cloudflare cache the JS and WASM separately,
# so with fixed names an update can pair an old JS file with a new WASM file and fail to start.
BUILD_ID="$(cat "$DIST_DIR/pkg/taxcraft_ui.js" "$DIST_DIR/pkg/taxcraft_ui_bg.wasm" | sha256sum | cut -c1-12)"
mv "$DIST_DIR/pkg" "$DIST_DIR/pkg-$BUILD_ID"
sed -i "s#\.\./pkg/#../pkg-$BUILD_ID/#g" "$DIST_DIR/app/index.html"
if [ "$(grep -c "\.\./pkg-$BUILD_ID/" "$DIST_DIR/app/index.html")" -ne 2 ]; then
  echo "ERROR: app/index.html doesn't point at pkg-$BUILD_ID" >&2
  exit 1
fi

echo "==> Done! Static WebApp bundle ready at: $DIST_DIR"
ls -lh "$DIST_DIR" "$DIST_DIR/pkg-$BUILD_ID"

# The front page's own files keep their names, so tag their addresses with their contents for the same reason.
for f in site/pay.js site/griffin.webp site/app.webp count.js; do
  tag="$(sha256sum "$DIST_DIR/$f" | cut -c1-8)"
  sed -i "s#\(\./\|\"\.\./\)$f\"#\1$f?v=$tag\"#g" "$DIST_DIR/index.html" "$DIST_DIR/app/index.html"
done
