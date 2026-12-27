"""Rebuild the offline function index from a local 010 Editor Qt help file.

Extract only API identifiers, declaration types and default values. No prose
or example programs from the help system are included in the generated file.
"""
import argparse
import html
import re
import sqlite3
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "crates/models/src/language/api/signatures.tsv"
GROUPS = {"Interface": 175, "IO": 81, "Math": 16, "String": 87, "Tools": 33}


def declarations(name, text):
    # A help anchor can list several overloads. Stop before any narrative text.
    head = re.compile(r"(?:virtual )?[\w\[\]]+ " + re.escape(name) + r"\s*\(")
    while match := head.match(text):
        level = 1
        for end in range(match.end(), len(text)):
            level += int(text[end] == "(") - int(text[end] == ")")
            if level == 0:
                break
        if level:
            raise ValueError(f"Signature incomplète pour {name}")
        signature = text[:end + 1].replace("( ", "(").replace(" )", ")")
        yield signature
        text = text[end + 1:].lstrip(" ;")


def read(path):
    docs = (ROOT / "docs/010-editor.md").read_text(encoding="utf-8")
    rows = []
    seen = set()
    with sqlite3.connect(path.resolve().as_uri() + "?mode=ro", uri=True) as db:
        for group, count in GROUPS.items():
            body, = db.execute(
                "SELECT Data FROM FileNameTable JOIN FileDataTable ON FileId=Id WHERE Name=?",
                (f"html/Func{group}.htm",),
            ).fetchone()
            text = zlib.decompress(body[4:]).decode("utf-8")
            section = docs.split("(\x60Func" + group + "\x60)", 1)[1].split("\n#", 1)[0]
            expected = set(re.findall(r"\x60(\w+)\x60", section))
            if len(expected) != count:
                raise ValueError(f"Groupe incomplet dans docs/010-editor.md · {group}")
            for name, anchor in re.findall(r'<A\s+name="(\w+)"[^>]*>(.*?)</A>', text, re.I | re.S):
                if name not in expected:
                    continue
                raw = " ".join(html.unescape(re.sub("<[^>]*>", "", anchor)).split())
                signatures = list(declarations(name, raw))
                if not signatures or name in seen:
                    raise ValueError(f"Signature absente ou répétée · {name}")
                seen.add(name)
                rows.append((name, group, *signatures))
            if expected - seen:
                raise ValueError(f"Entrées manquantes · {sorted(expected - seen)}")
    if len(seen) != sum(GROUPS.values()):
        raise ValueError("Nombre de fonctions inattendu")
    return "".join("\t".join(row) + "\n" for row in sorted(rows, key=lambda r: r[0].lower()))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("qch", type=Path)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    output = read(args.qch)
    if args.check:
        if OUT.read_text(encoding="utf-8") != output:
            raise SystemExit("Index 010 différent du fichier local")
    else:
        OUT.write_text(output, encoding="utf-8")
