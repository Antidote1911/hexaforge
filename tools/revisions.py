"""Actualise l’historique embarqué depuis les révisions Git locales, sans adresses mail."""
from collections import Counter
from pathlib import Path
from subprocess import check_output

root = Path(__file__).resolve().parents[1]
log = check_output(
    ["git", "log", "--no-show-signature", "--format=%h%x00%as%x00%aN%x00%s", "HEAD"],
    cwd=root, encoding="utf-8", errors="replace",
)
authors = Counter()
revisions = []
for line in log.split("\n"):
    if not line:
        continue
    short, date, author, subject = line.replace("\t", " ").split("\0", 3)
    authors[author] += 1
    if len(revisions) < 100:
        revisions.append((short, date, author, subject))

for name, records in [
    ("revisions", revisions),
    ("contributeurs", sorted(authors.items(), key=lambda row: (-row[1], row[0]))),
]:
    data = "".join("\t".join(map(str, row)) + "\n" for row in records)
    (root / "docs" / (name + ".tsv")).write_text(data, encoding="utf-8")
