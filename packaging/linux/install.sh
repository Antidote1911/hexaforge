#!/usr/bin/env bash
# Stage the Linux package or AppDir without touching the user's desktop.
set -euo pipefail
cd "$(dirname "$0")/../.."
prefix=${1:?Usage: packaging/linux/install.sh DESTDIR}/usr
assets=packaging/linux

install -Dm755 target/release/hexaforge "$prefix/bin/hexaforge"
install -Dm644 "$assets/HexaForge.svg" "$prefix/share/icons/hicolor/scalable/apps/HexaForge.svg"
install -Dm644 "$assets/hexaforge.xml" "$prefix/share/mime/packages/hexaforge.xml"
desktop="$prefix/share/applications/HexaForge.desktop"
install -d "$(dirname "$desktop")"
sed 's/\$COMMAND/hexaforge/g; s/\$BINARY/hexaforge/g' "$assets/HexaForge.desktop.in" > "$desktop"
desktop-file-validate "$desktop"

install -Dm644 -t "$prefix/share/doc/hexaforge" README.md README.fr.md README.technical.md
install -Dm644 -t "$prefix/share/doc/hexaforge/docs" docs/*.md docs/*.tsv
install -Dm644 -t "$prefix/share/doc/hexaforge/docs/en" docs/en/*.md
install -Dm644 LICENSE "$prefix/share/licenses/hexaforge/LICENSE"
install -Dm644 crates/core/native/hashlibplus/LICENSE "$prefix/share/licenses/hexaforge/HashLibPlus/LICENSE"
install -Dm644 -t "$prefix/share/licenses/hexaforge/Capstone" crates/editor/native/capstone6/LICENSES/*
