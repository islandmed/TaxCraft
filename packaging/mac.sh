#!/usr/bin/env bash
# Builds TaxCraft.app for Apple silicon and Intel Macs, and puts it in a disk image. Run on a Mac.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
version="$(awk -F'"' '/^version/{print $2; exit}' Cargo.toml)"
export MACOSX_DEPLOYMENT_TARGET=11.0
rustup target add aarch64-apple-darwin x86_64-apple-darwin
cargo build --release --locked -p tc-ui --target aarch64-apple-darwin
cargo build --release --locked -p tc-ui --target x86_64-apple-darwin

out=dist-app; stage="$out/stage"; app="$stage/TaxCraft.app"
rm -rf "$out"; mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
lipo -create -output "$app/Contents/MacOS/TaxCraft" \
  target/aarch64-apple-darwin/release/taxcraft-ui target/x86_64-apple-darwin/release/taxcraft-ui

icons="$out/TaxCraft.iconset"; mkdir "$icons"
for s in 16 32 128 256 512; do
  sips -z $s $s assets/icon-mac.png --out "$icons/icon_${s}x${s}.png" >/dev/null
  sips -z $((s * 2)) $((s * 2)) assets/icon-mac.png --out "$icons/icon_${s}x${s}@2x.png" >/dev/null
done
iconutil -c icns "$icons" -o "$app/Contents/Resources/TaxCraft.icns"
cp LICENSE-MIT LICENSE-APACHE assets/fonts/OFL-*.txt "$app/Contents/Resources/"

cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>TaxCraft</string>
  <key>CFBundleDisplayName</key><string>TaxCraft</string>
  <key>CFBundleIdentifier</key><string>app.taxcraft.desktop</string>
  <key>CFBundleExecutable</key><string>TaxCraft</string>
  <key>CFBundleIconFile</key><string>TaxCraft</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.finance</string>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
plutil -lint "$app/Contents/Info.plist"
# Signed without an Apple developer certificate, so macOS asks people to approve it the first time.
codesign --force --sign - "$app"
codesign --verify --strict "$app"

ln -s /Applications "$stage/Applications"
dmg="$out/TaxCraft-$version-Mac.dmg"
for try in 1 2 3; do hdiutil create -volname TaxCraft -srcfolder "$stage" -format UDZO -ov "$dmg" && break; sleep 5; done
hdiutil verify "$dmg"
