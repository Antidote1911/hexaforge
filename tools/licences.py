"""Actualise les expressions de licence des dépendances sur la cible locale."""
import json
from pathlib import Path
from subprocess import check_output

root = Path(__file__).resolve().parents[1]
rust = check_output(["rustc", "-vV"], text=True)
target = next(line[6:] for line in rust.splitlines() if line.startswith("host: "))
metadata = check_output(
    ["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", target],
    cwd=root, text=True,
)
packages = json.loads(metadata)["packages"]
rows = [
    (item["name"], item["version"], item["license"] or "Voir le paquet")
    for item in packages if item["source"] is not None
]
with (root / "docs" / "licences.tsv").open("w", encoding="utf-8") as file:
    file.write(target + "\n")
    for row in sorted(rows):
        file.write("\t".join(row) + "\n")
