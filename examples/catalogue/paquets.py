#!/usr/bin/env python3
"""Regénère les deux paquets locaux de démonstration depuis leurs sources."""
import hashlib
import json
from pathlib import Path
from zipfile import ZipFile, ZipInfo


def build(version):
    items = []
    filename = Path(__file__).with_name(f"mesures-{version}.hfpkg")
    with ZipFile(filename, "w") as archive:
        for name, first, second in (
            ("capteur.hexpat", "le u16 temperature @ 0;", "le u16 humidite @ $;"),
            ("station.bt", "LittleEndian();\nushort temperature;", "ushort humidite;"),
        ):
            fields = first if version == 1 else f"{first}\n{second}"
            data = f"// File Mask: *.hfm\n{fields}\n".encode()
            if name.endswith(".hexpat"):
                data = data.replace(b"// File Mask:", b"#pragma filename")
            items.append(
                {
                    "kind": "model",
                    "filename": name,
                    "sha256": hashlib.sha256(data).hexdigest(),
                    "info": {
                        "version": f"{version}.0",
                        "date": f"2026-12-{25 + version}",
                        "authors": "HexaForge",
                        "category": "Mesures",
                        "description": "Relevé de station météo, en dixièmes.",
                        "masks": "*.hfm",
                        "changes": "Lecture de la température." if version == 1
                        else "Ajout de l’humidité après la température.",
                        "permissions": ["Lire la cible pendant l’exécution du modèle"],
                    },
                }
            )
            archive.writestr(ZipInfo(f"files/models/{name}"), data)
        body = {"format": 1, "resources": items}
        archive.writestr(
            ZipInfo("catalogue.json"),
            json.dumps(body, ensure_ascii=False, indent=2).encode(),
        )


if __name__ == "__main__":
    for number in (1, 2):
        build(number)
