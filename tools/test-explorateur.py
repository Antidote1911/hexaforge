#!/usr/bin/env python3
"""Teste le menu Windows sous Wine, dans un registre temporaire sans bureau actif."""

import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest


class Explorer(unittest.TestCase):
    def test_registration(self):
        root = Path(__file__).resolve().parents[1]
        binary = root / "target/x86_64-pc-windows-gnu/debug/hexaforge.exe"
        with tempfile.TemporaryDirectory(prefix="hf-wine-") as tmp:
            directory = Path(tmp) / "Édition locale"
            directory.mkdir()
            path = directory / "HexaForge.exe"
            shutil.copyfile(binary, path)
            env = dict(PATH=os.environ["PATH"], LANG="C.UTF-8", HOME=tmp,
                       DISPLAY=os.environ["DISPLAY"], XAUTHORITY=os.environ.get("XAUTHORITY", ""),
                       WINEPREFIX=str(Path(tmp) / "prefix"), WINEDEBUG="-all",
                       WINEDLLOVERRIDES="mscoree,mshtml=")
            key = r"HKCU\Software\Classes\*\shell\HexaForge.Open"

            def wine(*args, expected=0):
                result = subprocess.run(["wine", *args], env=env, cwd=tmp,
                                        stdout=subprocess.PIPE, timeout=90)
                self.assertEqual(result.returncode, expected, result.stdout)
                return result.stdout

            def menu(action, expected=0):
                return wine(path, "--context-menu", action, expected=expected)

            try:
                self.assertIn(b"Absent", menu("status"))
                self.assertIn(b"Install", menu("install"))
                self.assertIn(b"sent", menu("install"))
                self.assertIn(b"sent", menu("status"))
                command = wine("reg", "query", key + r"\command", "/ve")
                self.assertIn(b'ition locale\\HexaForge.exe" -- "%1"', command)
                self.assertIn(b"Retir", menu("remove"))
                self.assertIn(b"Absent", menu("remove"))
                wine("reg", "query", key, expected=1)
                wine("reg", "add", key, "/v", "Essai", "/d", "Personnalisation", "/f")
                menu("install", expected=2)
                menu("remove", expected=2)
                self.assertIn(b"Personnalisation", wine("reg", "query", key, "/v", "Essai"))
            finally:
                subprocess.run(["wineserver", "-w"], env=env, timeout=45, check=True)


if __name__ == "__main__":
    if "--xvfb" in sys.argv:
        sys.argv.remove("--xvfb")
        unittest.main()
    else:
        sys.exit(subprocess.call(["xvfb-run", "-a", sys.executable, __file__,
                                  "--xvfb", *sys.argv[1:]]))
