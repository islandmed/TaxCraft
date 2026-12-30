#!/usr/bin/env bash
# Builds the TaxCraft AppImage for Linux. Build on an older release, so it also runs on older systems.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
version="$(awk -F'"' '/^version/{print $2; exit}' Cargo.toml)"
cargo build --release --locked -p tc-ui

id=app.taxcraft.desktop; out=dist-app; dir="$out/TaxCraft.AppDir"; tools="$out/tools"
rm -rf "$out"; mkdir -p "$dir/usr/bin" "$dir/usr/share/doc/taxcraft" "$tools"
install -m755 target/release/taxcraft-ui "$dir/usr/bin/taxcraft"
cp LICENSE-MIT LICENSE-APACHE assets/fonts/OFL-*.txt "$dir/usr/share/doc/taxcraft/"
cp assets/icon.png "$dir/$id.png"
ln -s "$id.png" "$dir/.DirIcon"
ln -s usr/bin/taxcraft "$dir/AppRun"
cat > "$dir/$id.desktop" <<D
[Desktop Entry]
Type=Application
Name=TaxCraft
Comment=US and Canada tax estimates
Exec=taxcraft
Icon=$id
Categories=Office;Finance;
Terminal=false
D

fetch() { curl -fsSL "$1" -o "$2"; echo "$3  $2" | sha256sum -c -; }
fetch https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-x86_64.AppImage \
  "$tools/appimagetool" ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0
fetch https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64 \
  "$tools/runtime" 2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d
chmod +x "$tools/appimagetool"
ARCH=x86_64 "$tools/appimagetool" --appimage-extract-and-run --no-appstream --runtime-file "$tools/runtime" \
  "$dir" "$out/TaxCraft-$version-linux-x86_64.AppImage"
