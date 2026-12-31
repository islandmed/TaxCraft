#!/usr/bin/env bash
# Publishes web/dist to taxcraft.app, then waits until the live site serves exactly this build.
# Run web/build-web.sh first.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")"
export WRANGLER_HIDE_BANNER=true
tool="$(ls -dt ~/.npm/_npx/*/node_modules/wrangler/bin/wrangler.js 2>/dev/null | head -1)"
run() { if [ -n "$tool" ]; then node "$tool" "$@"; else npx wrangler "$@"; fi; }
run pages deploy --project-name taxcraft --branch main --commit-dirty=true --commit-message "TaxCraft web release" | tail -1

same() { [ "$(curl -s -m 30 "https://taxcraft.app/$1" | sha256sum)" = "$(sha256sum < "dist/$2")" ]; }
pkg="$(cd dist && ls -d pkg-*)"
for try in $(seq 1 12); do
  sleep 5
  # Ask for the page first. Requesting the app files before they arrive could cache a wrong answer.
  if same "?check=$RANDOM" index.html && same "app/?check=$RANDOM" app/index.html && same "$pkg/taxcraft_ui.js?check=$RANDOM" "$pkg/taxcraft_ui.js" \
    && same "$pkg/taxcraft_ui.js" "$pkg/taxcraft_ui.js" && same "$pkg/taxcraft_ui_bg.wasm" "$pkg/taxcraft_ui_bg.wasm"; then
    echo "Live: $pkg"
    exit 0
  fi
done
echo "ERROR: the live site doesn't match this build yet ($pkg)" >&2
exit 1
