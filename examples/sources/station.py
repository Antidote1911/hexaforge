#!/usr/bin/env python3
"""Source locale d’exemple. Utilisez un nouveau dossier réservé à cet essai."""

import os
from pathlib import Path
import sys

MAXIMUM = 64 << 20


def entier(texte):
    if not texte.isascii() or not texte.isdecimal() or int(texte) > MAXIMUM:
        raise ValueError
    return int(texte)


def main(dossier, commande, *arguments):
    racine = Path(dossier)
    fixe = commande in ("init-fixed", "fixed")
    fichier = racine / ("station.img" if fixe else "station.hfm")
    if commande in ("init", "init-fixed") and not arguments:
        racine.mkdir(mode=0o700)
        with fichier.open("xb") as sortie:
            sortie.write(b"HFIM" + bytes(508) if fixe else b"HF\x01\xd7\x00")
        return
    if commande == "fixed":
        commande, *arguments = arguments
    if racine.is_symlink() or fichier.is_symlink() or not fichier.is_file():
        raise ValueError
    taille = fichier.stat().st_size
    if taille > MAXIMUM or (fixe and taille != 512):
        raise ValueError
    if fixe:
        with fichier.open("rb") as entree:
            if entree.read(4) != b"HFIM":
                raise ValueError
    if commande == "size" and not arguments:
        print(taille)
    elif commande in ("read", "write"):
        debut, nombre = map(entier, arguments)
        if debut + nombre > taille:
            raise ValueError
        if commande == "read":
            with fichier.open("rb") as entree:
                entree.seek(debut)
                bloc = entree.read(nombre)
            if len(bloc) != nombre:
                raise ValueError
            sys.stdout.buffer.write(bloc)
        else:
            if fixe and debut < 4:
                raise ValueError
            bloc = sys.stdin.buffer.read(nombre + 1)
            if len(bloc) != nombre:
                raise ValueError
            with fichier.open("r+b") as sortie:
                sortie.seek(debut)
                sortie.write(bloc)
    elif commande == "resize" and not fixe:
        longueur, = map(entier, arguments)
        with fichier.open("r+b") as sortie:
            sortie.truncate(longueur)
    elif commande == "save" and not arguments:
        with fichier.open("r+b") as sortie:
            os.fsync(sortie.fileno())
    else:
        raise ValueError


if __name__ == "__main__":
    try:
        main(*sys.argv[1:])
    except (TypeError, ValueError, OSError):
        sys.exit("Vérifiez le dossier de démonstration et les arguments de la commande.")
