#!/usr/bin/env python3
"""Découvrir l’interface locale ou proposer un modèle Pattern à HexaForge."""

import argparse
import getpass
import json
from pathlib import Path
import re
import socket
import sys


def connexion():
    if sys.stdin.isatty():
        ligne = getpass.getpass("Collez la connexion copiée dans HexaForge (saisie masquée) ")
    else:
        ligne = sys.stdin.buffer.readline(513)
    if len(ligne) > 512:
        raise ValueError
    session = json.loads(ligne)
    if not isinstance(session, dict) or session.keys() != {"port", "token"}:
        raise ValueError
    port, jeton = session["port"], session["token"]
    if type(port) is not int or not 1 <= port <= 65535:
        raise ValueError
    if not isinstance(jeton, str) or not re.fullmatch(r"[a-zA-Z0-9_-]{32}", jeton):
        raise ValueError
    return port, jeton


def requete(session, commande, **donnees):
    port, jeton = session
    message = {"token": jeton, "endpoint": commande, "data": donnees}
    bloc = json.dumps(message, ensure_ascii=False).encode()
    if len(bloc) > 2 << 20:
        raise SystemExit("Le message JSON dépasse 2 Mio.")
    with socket.create_connection(("127.0.0.1", port), timeout=4) as client:
        client.sendall(bloc + b"\n")
        with client.makefile("rb") as reponse:
            ligne = reponse.readline(8193)
    if len(ligne) > 8192 or not ligne.endswith(b"\n"):
        raise ValueError
    resultat = json.loads(ligne)
    if not isinstance(resultat, dict) or not isinstance(resultat.get("data"), dict):
        raise ValueError
    if resultat.get("status") != "success":
        if resultat["data"].get("error") == "Un modèle attend déjà une décision":
            raise SystemExit("Un modèle attend déjà une décision dans HexaForge.")
        raise SystemExit("Requête refusée. Vérifiez la connexion et le texte du modèle.")
    return resultat["data"]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("modele", type=Path, nargs="?", help="fichier UTF-8 à proposer")
    modele = parser.parse_args().modele
    session = connexion()
    infos = requete(session, "imhex/capabilities")
    version = infos["build"]["version"]
    if infos["build"]["name"] != "HexaForge" or not re.fullmatch(r"[0-9A-Za-z.+-]{1,64}", version):
        raise ValueError
    if infos.get("manual_review") is not True or "pattern_editor/set_code" not in infos["commands"]:
        raise SystemExit("Ce service ne propose pas de vérification manuelle.")
    print(f"HexaForge {version} · imhex/capabilities · pattern_editor/set_code")
    if modele is None:
        return
    limite = min(1 << 20, infos["maximum_code_bytes"])
    if not modele.is_file() or type(limite) is not int or limite <= 0:
        raise SystemExit("Fichier ordinaire et limite de taille valide attendus.")
    with modele.open("rb") as fichier:
        contenu = fichier.read(limite + 1)
    if not contenu.strip() or len(contenu) > limite:
        raise SystemExit(f"Modèle vide ou supérieur à {limite} octets.")
    resultat = requete(session, "pattern_editor/set_code", code=contenu.decode("utf-8"))
    if resultat.get("pending") is not True or resultat.get("executed") is not False:
        raise ValueError
    print(f"{len(contenu)} octets en attente de vérification dans HexaForge.")


if __name__ == "__main__":
    try:
        main()
    except (OSError, EOFError):
        sys.exit("Connexion ou fichier inaccessible. Vérifiez la session et le chemin.")
    except (TypeError, KeyError, ValueError, RecursionError):
        sys.exit("Connexion, texte UTF-8 ou réponse incorrects.")
