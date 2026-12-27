#!/usr/bin/env python3
"""Cible de démonstration GDB locale. Registres synthétiques uniquement."""

import socket
import struct
import time


def repondre(canal, donnee):
    paquet = b"$" + donnee + b"#%02x" % (sum(donnee) & 255)
    for _ in range(3):
        canal.sendall(paquet)
        accuse = canal.recv(1)
        if accuse == b"+":
            return
        if accuse != b"-":
            break
    raise ConnectionError


def station(canal):
    canal.settimeout(60)
    n = 0
    while canal.recv(1) == b"$":
        trame = b""
        while len(trame) < 4:
            morceau = canal.recv(4 - len(trame))
            if not morceau:
                return
            trame += morceau
        if trame not in (b"?#3f", b"g#67"):
            return
        canal.sendall(b"+")
        if trame[0] == ord("?"):
            repondre(canal, b"S05")
        else:
            n += 1
            mesures = (n, 215 + n % 6, 4800, 0x0102, 0, 0, 0, 0)
            donnees = b"HFST" + struct.pack("<8I", *mesures) + bytes(92)
            repondre(canal, donnees.hex().encode("ascii"))


if __name__ == "__main__":
    with socket.socket() as serveur:
        serveur.bind(("127.0.0.1", 0))
        serveur.listen(1)
        serveur.settimeout(1)
        print(f"Station GDB · 127.0.0.1 · port {serveur.getsockname()[1]}", flush=True)
        fin = time.monotonic() + 300
        try:
            while time.monotonic() < fin:
                try:
                    with serveur.accept()[0] as client:
                        station(client)
                except OSError:
                    pass
        except KeyboardInterrupt:
            pass
