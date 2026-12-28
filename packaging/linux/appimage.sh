#!/usr/bin/env bash
# Build from the release binary, without FUSE or system-wide installation.
set -euo pipefail
cd "$(dirname "$0")/../.."
version=$(target/release/hexaforge --version)
name="HexaForge-${version#HexaForge }-x86_64.AppImage"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

fetch() {
    curl -fsSL --retry 3 -o "$work/$1" "https://github.com/AppImage/$2"
    echo "$3  $work/$1" | sha256sum --check --quiet
    chmod +x "$work/$1"
}
fetch appimagetool appimagetool/releases/download/1.9.1/appimagetool-x86_64.AppImage \
    ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0
fetch runtime type2-runtime/releases/download/20251108/runtime-x86_64 \
    2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d

app="$work/AppDir"
packaging/linux/install.sh "$app"
strip --strip-unneeded "$app/usr/bin/hexaforge"
ln -s usr/bin/hexaforge "$app/AppRun"
ln -s usr/share/applications/HexaForge.desktop "$app/HexaForge.desktop"
ln -s usr/share/icons/hicolor/scalable/apps/HexaForge.svg "$app/HexaForge.svg"
ln -s HexaForge.svg "$app/.DirIcon"

mkdir -p target/appimage
export APPIMAGE_EXTRACT_AND_RUN=1
ARCH=x86_64 "$work/appimagetool" --no-appstream --runtime-file "$work/runtime" \
    "$app" "target/appimage/$name"
cd target/appimage
[[ $(./"$name" --version) == "$version" ]]
./"$name" --ui-test
sha256sum "$name" > "$name.sha256"
