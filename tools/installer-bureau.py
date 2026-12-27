#!/usr/bin/env python3
"""Installer ou actualiser le lanceur du compte Linux sans changer ses applications préférées."""

import argparse
import os
from pathlib import Path
from string import Template
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
ASSETS = ROOT / "packaging/linux"


def quote_exec(binary):
    # Le lecteur de fichiers .desktop traite les échappements avant le champ Exec.
    name = str(binary)
    if any(ord(ch) < 32 for ch in name):
        raise ValueError("Caractère de contrôle dans le chemin de l’exécutable")
    name = "".join("\\" + ch if ch in '\\"$`' else ch for ch in name)
    # GIO vérifie le premier mot avant de convertir %% en %. Dans ce cas,
    # placer le chemin après env pour qu’il soit traité comme un argument.
    prefix = "/usr/bin/env -- " if "%" in name else ""
    return prefix + '"' + name.replace("\\", "\\\\").replace("%", "%%") + '"'


def write(path, content):
    path.parent.mkdir(parents=True, exist_ok=True)
    if path.is_symlink():
        raise ValueError(f"Lien symbolique existant conservé · {path}")
    if path.exists():
        previous = path.read_text(encoding="utf-8")
        if previous == content:
            print(f"Déjà en place · {path}")
            return
        if not any(marker in previous for marker in ("X-HexaForge-Managed=true", "<!-- HexaForge -->")):
            raise ValueError(f"Fichier personnalisé conservé · {path}")
    with tempfile.TemporaryDirectory(dir=path.parent) as tmp:
        staged = Path(tmp) / path.name
        staged.write_text(content, encoding="utf-8")
        if path.suffix == ".desktop":
            subprocess.run(["desktop-file-validate", staged], check=True)
        staged.replace(path)
    print(f"Installé · {path}")


def install(args):
    binary = args.binary.resolve(strict=True)
    if not binary.is_file() or not os.access(binary, os.X_OK):
        raise ValueError(f"Exécutable requis · {binary}")
    data = Path(os.environ.get("XDG_DATA_HOME") or (Path.home() / ".local/share"))
    if not data.is_absolute():
        raise ValueError("XDG_DATA_HOME doit être absolu")
    base = quote_exec(binary) + (" --portable" if args.portable else "")
    command = base + (" --wayland" if args.wayland else " --x11" if args.x11 else "")
    template = (ASSETS / "HexaForge.desktop.in").read_text(encoding="utf-8")
    desktop = Template(template).substitute(BINARY=base, COMMAND=command)
    for dest in ("icons/hicolor/scalable/apps/HexaForge.svg", "mime/packages/hexaforge.xml"):
        write(data / dest, (ASSETS / Path(dest).name).read_text(encoding="utf-8"))
    write(data / "applications/HexaForge.desktop", desktop)
    subprocess.run(["update-mime-database", data / "mime"], check=True)
    subprocess.run(["update-desktop-database", data / "applications"], check=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, default=ROOT / "target/release/hexaforge")
    parser.add_argument("--portable", action="store_true")
    display = parser.add_mutually_exclusive_group()
    display.add_argument("--wayland", action="store_true")
    display.add_argument("--x11", action="store_true")
    try:
        install(parser.parse_args())
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        parser.exit(1, f"{error}\nAprès correction, relancez la même commande pour reprendre.\n")
