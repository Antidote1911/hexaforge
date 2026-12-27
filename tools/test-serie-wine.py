#!/usr/bin/env python3
"""Teste les échanges binaires Win32 avec un port COM créé pour cet essai."""

import json
import os
from pathlib import Path
import pty
import select
import subprocess
import sys
import tempfile
import time
import tty

ROOT = Path(__file__).resolve().parents[1]
MESSAGE = bytes([0, 255, 3, 4, 26, 13, 10, 17, 19])


def build():
    lines = subprocess.check_output([
        "cargo", "test", "--locked", "--target", "x86_64-pc-windows-gnu",
        "-p", "hexaforge", "--bin", "hexaforge", "--no-run", "--message-format", "json-render-diagnostics",
    ], cwd=ROOT, text=True)
    for line in lines.splitlines():
        obj = json.loads(line)
        if (obj.get("reason") == "compiler-artifact" and obj.get("executable")
                and obj["target"]["name"] == "hexaforge" and obj["profile"]["test"]):
            return obj["executable"]
    raise RuntimeError("Binaire de test Windows introuvable")


def echo(binary, env, root, log):
    master, slave = pty.openpty()
    try:
        tty.setraw(slave)
        # Never replace an existing Wine mapping.
        port = root / "prefix/dosdevices/com247"
        port.symlink_to(os.ttyname(slave))
        received = bytearray()
        with subprocess.Popen(["wine", binary, "serial_port::", "--include-ignored",
                               "--test-threads=1"], cwd=root, env=env, stderr=log) as proc:
            try:
                end = time.monotonic() + 40
                while proc.poll() is None and time.monotonic() < end:
                    if select.select([master], [], [], 0.1)[0]:
                        data = os.read(master, 256)
                        received.extend(data)
                        os.write(master, data)
                status = proc.wait(timeout=3)
                if status or received != MESSAGE:
                    raise RuntimeError(f"Code {status}, reçu {received.hex()}")
                print("COM247 ·", received.hex(" "))
            finally:
                if proc.poll() is None:
                    proc.kill()
    finally:
        os.close(slave)
        os.close(master)


def run(binary):
    with tempfile.TemporaryDirectory(prefix="hf-serial-") as directory:
        root = Path(directory)
        env = dict(PATH=os.environ["PATH"], LANG="C.UTF-8", HOME=directory,
                   DISPLAY=os.environ["DISPLAY"], XAUTHORITY=os.environ.get("XAUTHORITY", ""),
                   WINEPREFIX=str(root / "prefix"), WINEDEBUG="-all",
                   WINEDLLOVERRIDES="mscoree,mshtml=", LIBGL_ALWAYS_SOFTWARE="1",
                   HEXAFORGE_TEST_VIRTUAL_COM="COM247")
        with tempfile.TemporaryFile() as log:
            try:
                try:
                    subprocess.run(["wineboot", "-i"], cwd=root, env=env,
                                   timeout=90, check=True, stderr=log)
                    echo(binary, env, root, log)
                finally:
                    subprocess.run(["wineserver", "-w"], env=env, timeout=45,
                                   check=True, stderr=log)
            except Exception:
                log.seek(0)
                sys.stderr.buffer.write(log.read(4096))
                raise


if __name__ == "__main__":
    if len(sys.argv) == 3 and sys.argv[1] == "--xvfb":
        run(sys.argv[2])
    else:
        sys.exit(subprocess.call(["xvfb-run", "-a", sys.executable, __file__,
                                  "--xvfb", build()]))
