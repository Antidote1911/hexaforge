#!/usr/bin/env bash
# Exécute la version locale sur trois sorties Wayland virtuelles de PackArch.
# Usage après compilation : tools/test-fenetres-packarch.sh [binaire HexaForge]
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
binary=${1:-"$root/target/release/hexaforge"}
compositor=$(command -v "${PACKARCH_BIN:-packarch}") || {
    echo "PackArch introuvable. Indiquez son chemin dans PACKARCH_BIN." >&2
    exit 1
}
compositor=$(realpath "$compositor")
test -x "$binary" || { echo "Exécutable introuvable : $binary" >&2; exit 1; }
scratch=$(mktemp -d)
trap 'rm -rf -- "$scratch"' EXIT
mkdir -m 700 "$scratch"/{cfg,run,home}
ln -s "$(realpath "$binary")" "$scratch/hexaforge"
cp "$root/examples/formatting/capteurs.cpp" "$scratch/capteurs.cpp"
cd "$scratch"

cat >cfg/rc.xml <<'XML'
<packarch_config>
  <core><decoration>server</decoration><gap>0</gap></core>
  <placement><policy>center</policy></placement>
</packarch_config>
XML

# Ctrl+A puis Ctrl+Maj+T doivent créer une seconde fenêtre, sans clic intermédiaire.
cat >scenario <<'STEPS'
wait 350
output-scale HEADLESS-3 1.5
wait 250
spawn ./hexaforge --wayland "$PWD/capteurs.cpp"
wait-views 1 8000
wait 1000
combo 29 30
wait 250
combo 29 42 20
wait-views 2 5000
wait 600
expect-views 2
expect-decorated Sélection décodée — HexaForge yes
expect-primary Sélection décodée — HexaForge HEADLESS-1
STEPS
for output in 2 3; do
    cat >>scenario <<STEPS
point Sélection décodée — HexaForge title
wait 120
press left
wait 120
move-by 160 0
wait 90
move-by 1280 0
wait 220
release left
wait 500
expect-primary Sélection décodée — HexaForge HEADLESS-$output
STEPS
done
cat >>scenario <<STEPS
expect-scale Sélection décodée — HexaForge 1.5
expect-primary $scratch/capteurs.cpp  —  HexaForge HEADLESS-1

# Modifier la sélection sur le premier écran et ouvrir « journal » par Ctrl+P.
move 345 299
wait 150
click left
wait 300
combo 29 25
wait-views 3 5000
wait 500
key 36
key 24
key 22
key 19
key 49
key 30
key 38
wait 250
key 28
wait 850
expect-views 3
expect-decorated Journal de diagnostic — HexaForge yes
point Journal de diagnostic — HexaForge title
wait 120
press left
wait 120
move-by 160 0
wait 90
move-by 1280 0
wait 220
release left
wait 600
expect-primary Journal de diagnostic — HexaForge HEADLESS-2
expect-scale Journal de diagnostic — HexaForge 1
expect-primary Sélection décodée — HexaForge HEADLESS-3
expect-scale Sélection décodée — HexaForge 1.5
point Journal de diagnostic — HexaForge close
wait 120
click left
wait 600
expect-views 2
point Sélection décodée — HexaForge close
wait 120
click left
wait 600
expect-views 1
point $scratch/capteurs.cpp  —  HexaForge close
wait 160
click left
wait 950
expect-views 0
quit
STEPS

# Aucun accès au socket graphique ni aux préférences de la session de travail.
env -i HOME="$scratch/home" PATH=/usr/bin:/bin LANG=C.UTF-8 XKB_DEFAULT_LAYOUT=us \
    XDG_RUNTIME_DIR="$scratch/run" LIBGL_ALWAYS_SOFTWARE=1 \
    __EGL_VENDOR_LIBRARY_FILENAMES=/usr/share/glvnd/egl_vendor.d/50_mesa.json \
    timeout 35 "$compositor" --backend headless --outputs 3 --size 1440x940 \
    --no-animations -C "$scratch/cfg" --script "$scratch/scenario" >journal 2>&1 || {
        cat journal >&2
        exit 1
    }
echo "Éditeur, journal et sélection décodée vérifiés sur trois écrans Wayland à 100 % et 150 %."
