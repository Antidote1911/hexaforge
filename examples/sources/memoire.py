#!/usr/bin/env python3
"""Banc Unix. Seul le tableau de mesures de cet exemple peut changer."""

import os
from pathlib import Path
import select
import socket
import stat
import struct
import sys
import time

INITIAL = b"HFRM" + bytes(range(12))
ENTETE = struct.Struct("!cBB")


def recevoir(canal, limite):
    bloc = bytearray()
    while len(bloc) <= limite:
        morceau = canal.recv(limite + 1 - len(bloc))
        if not morceau:
            return bytes(bloc)
        bloc.extend(morceau)
    raise ValueError


def reponse(mesures, requete, modifiable):
    action, debut, nombre = ENTETE.unpack_from(requete)
    fin = debut + nombre
    if fin > len(mesures):
        raise ValueError
    bloc = requete[ENTETE.size:]
    if action == b"r" and not bloc:
        return mesures[debut:fin]
    if action == b"w" and modifiable and debut >= 4 and len(bloc) == nombre:
        memoryview(mesures)[debut:fin] = bloc
        return b""
    raise ValueError


def servir(chemin, modifiable):
    mesures = bytearray(INITIAL)
    chemin.parent.mkdir(mode=0o700)
    with socket.socket(socket.AF_UNIX) as serveur:
        serveur.bind(str(chemin))
        try:
            serveur.listen(4)
            print("Prêt · Entrée pour arrêter la station", flush=True)
            limite = time.monotonic() + 300
            while time.monotonic() < limite:
                actifs, _, _ = select.select([serveur, sys.stdin], [], [], 1)
                if sys.stdin in actifs:
                    break
                if serveur in actifs:
                    with serveur.accept()[0] as canal:
                        canal.settimeout(1)
                        try:
                            message = recevoir(canal, ENTETE.size + len(mesures))
                            canal.sendall(b"+" + reponse(mesures, message, modifiable))
                        except (OSError, ValueError, struct.error):
                            continue
        finally:
            chemin.unlink()


def main(dossier, commande, *arguments):
    chemin = Path(dossier) / "mesures.sock"
    if commande == "serve" and arguments in ((), ("--write",)):
        return servir(chemin, bool(arguments))
    meta = chemin.parent.lstat()
    if not stat.S_ISDIR(meta.st_mode) or meta.st_uid != os.geteuid() or meta.st_mode & 0o077:
        raise ValueError
    if not stat.S_ISSOCK(chemin.lstat().st_mode):
        raise ValueError
    if commande == "size" and not arguments:
        debut, nombre = 0, 0
    elif commande in ("read", "write"):
        debut, nombre = map(int, arguments)
        if min(debut, nombre) < 0 or debut + nombre > len(INITIAL):
            raise ValueError
    else:
        raise ValueError
    ecriture = commande == "write"
    bloc = sys.stdin.buffer.read(nombre + 1) if ecriture else b""
    if ecriture and len(bloc) != nombre:
        raise ValueError
    with socket.socket(socket.AF_UNIX) as canal:
        canal.settimeout(2)
        canal.connect(str(chemin))
        canal.sendall(ENTETE.pack(b"w" if ecriture else b"r", debut, nombre) + bloc)
        canal.shutdown(socket.SHUT_WR)
        resultat = recevoir(canal, 1 + len(INITIAL))
    if resultat[:1] != b"+" or len(resultat) != 1 + (0 if ecriture else nombre):
        raise ValueError
    if commande == "size":
        print(len(INITIAL))
    else:
        sys.stdout.buffer.write(resultat[1:])


if __name__ == "__main__":
    try:
        main(*sys.argv[1:])
    except (TypeError, ValueError, OSError):
        sys.exit("Station inaccessible ou opération refusée.")
