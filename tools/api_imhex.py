"""Relever les points d'entrée C v1 sans compiler ni charger ImHex."""
from argparse import ArgumentParser
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parents[1]
TABLE = ROOT / "docs" / "imhex-c-v1.tsv"
HEADER = "module\tsymbole\tretour\tparamètres\tC#\tinterface"
# Check the actual implementation behind an exported UI function. The two
# popup classes draw the controls, while a registered view draws through a
# callback. The menu callback is an action, not an ImGui rendering function.
UI = {
    "showMessageBox": ("PopupInfo::open", "notification"),
    "showToast": ("ToastInfo::open", "notification"),
    "showInputTextBox": ("PopupInputText::open", "dialogue ImGui"),
    "showYesNoQuestionBox": ("PopupYesNo::open", "dialogue ImGui"),
    "getImGuiContext": ("ImGui::GetCurrentContext", "contexte ImGui"),
    "registerView": ("add<ScriptView>", "rappel de dessin"),
    "addMenuItem": ("UserInterface::addMenuItem", "action de menu"),
}
CALLBACKS = {
    "ReadFunction": "void(*)(u64,void*,u64)",
    "WriteFunction": "void(*)(u64,constvoid*,u64)",
    "GetSizeFunction": "u64(*)()",
}


def require(ok, message):
    if not ok:
        raise ValueError(message)


def parameter_type(decl):
    # This version uses only simple types, pointers and named callback types.
    name = re.search(r"\b[A-Za-z_]\w*$", decl.strip())
    require(name, f"Paramètre inconnu · {decl}")
    ty = decl.strip()[:name.start()].strip().replace(" *", "*")
    require(ty, f"Type absent · {decl}")
    return ty.removeprefix("ScriptDataProvider::")


def inspect(root):
    plugin = root / "plugins" / "script_loader"
    c = plugin / "support" / "c"
    header = (c / "include/script_api.hpp").read_text(encoding="utf-8")
    require('extern "C"' in header and "CONCAT(ReturnAndName, VERSION)" in header,
            "Le mécanisme de nommage des symboles a changé")
    imports = set()
    for path in (plugin / "templates/CSharp/ImHexLibrary").glob("*.cs"):
        text = path.read_text(encoding="utf-8-sig")
        imports.update(re.findall(
            r'\[LibraryImport\("ImHex"\)\]\s+private\s+static\s+(?:unsafe\s+)?partial\s+\w+\s+(\w+V1)\s*\(', text))
    require(imports, "Aucune liaison C# v1 dans le modèle de script")
    rows, seen = [], set()
    for path in sorted((c / "source/script_api/v1").glob("*.cpp")):
        text = path.read_text(encoding="utf-8")
        require(re.search(r"^#define\s+VERSION\s+V1\s*$", text, re.M),
                f"{path.name} · suffixe V1 absent")
        if path.stem == "mem":
            for name, signature in CALLBACKS.items():
                require(f"using{name}={signature};" in re.sub(r"\s+", "", text),
                        f"Signature du rappel modifiée · {name}")
        if path.stem == "ui":
            for token in ("ImGui::InputText(", "ImGui::Button(", "m_drawFunction();"):
                require(token in text, f"Dessin de l’interface à réexaminer · {token}")
        functions = re.findall(r"^SCRIPT_API\(([^)]*)\)\s*\{(.*?)^\}", text, re.S | re.M)
        require(len(functions) == text.count("SCRIPT_API("), f"Prototype illisible · {path}")
        for declaration, body in functions:
            head, *args = declaration.split(",")
            ty, name = head.split()
            symbol = name + "V1"
            require(symbol not in seen, f"Symbole en double · {symbol}")
            seen.add(symbol)
            ui = "aucune"
            if path.stem == "ui":
                require(name in UI, f"Nouvelle commande à qualifier · {name}")
                marker, ui = UI[name]
                require(marker in body, f"Implémentation à réexaminer · {name}")
            params = ", ".join(map(parameter_type, args)) or "void"
            rows.append("\t".join((path.stem, symbol, ty, params,
                                   "oui" if symbol in imports else "non", ui)))
    require(not imports - seen, f"Imports C# sans déclaration C · {sorted(imports - seen)}")
    return [HEADER, *rows]


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("imhex", type=Path, help="racine des sources ImHex")
    parser.add_argument("--check", action="store_true", help="comparer au relevé du dépôt")
    args = parser.parse_args()
    rows = inspect(args.imhex)
    if args.check:
        expected = TABLE.read_text(encoding="utf-8").splitlines()
        for row in sorted(set(rows) ^ set(expected)):
            print(row, file=sys.stderr)
        require(rows == expected, "Le contrat C v1 ou les liaisons C# ont changé")
        print(f"{len(rows)-1} points d’entrée C v1 vérifiés")
    else:
        print("\n".join(rows))


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError) as error:
        sys.exit(str(error))
