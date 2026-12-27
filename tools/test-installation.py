#!/usr/bin/env python3
"""Teste la reprise d’installation et le lancement GIO dans un profil Linux jetable."""

import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time
import unittest


class Installation(unittest.TestCase):
    def test_resume_and_launch(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            data = root / "data"
            env = dict(PATH=os.environ["PATH"], LANG="C.UTF-8", HOME=tmp,
                       XDG_DATA_HOME=str(data), GIO_USE_VFS="local")
            binary = root / "Éditeur 100% $COMMAND"
            binary.write_text(
                "#!/usr/bin/env python3\n"
                "from pathlib import Path\n"
                "import json, sys\n"
                "Path.home().joinpath('args').write_text(json.dumps(sys.argv))\n"
            )
            binary.chmod(0o700)
            command = [sys.executable, Path(__file__).with_name("installer-bureau.py"),
                       "--binary", binary, "--portable", "--wayland"]
            desktop = data / "applications/HexaForge.desktop"
            desktop.parent.mkdir(parents=True)
            desktop.write_text("Personnalisé")
            failure = subprocess.run(command, env=env, capture_output=True, text=True)
            self.assertNotEqual(failure.returncode, 0)
            self.assertIn("Fichier personnalisé conservé", failure.stderr)
            self.assertEqual(desktop.read_text(), "Personnalisé")
            icon = data / "icons/hicolor/scalable/apps/HexaForge.svg"
            first = icon.stat().st_ino
            desktop.rename(desktop.with_suffix(".bak"))
            for _ in range(2):
                subprocess.run(command, env=env, check=True, stdout=subprocess.DEVNULL)
            self.assertEqual(icon.stat().st_ino, first)
            self.assertFalse((root / ".config/mimeapps.list").exists())
            cache = (desktop.parent / "mimeinfo.cache").read_text()
            files = []
            for ext, mime in (("hfproj", "application/x-hexaforge-project"),
                              ("hexlyt", "application/x-hexaforge-layout"),
                              ("hexpat", "text/x-hexaforge-pattern")):
                path = root / f"été 1.{ext}"
                path.write_text("{}")
                files.append(path)
                self.assertIn(f"{mime}=HexaForge.desktop;", cache)
                info = subprocess.check_output(
                    ["gio", "info", "-a", "standard::content-type", path], env=env, text=True
                )
                self.assertIn(mime, info)
            subprocess.run(["gio", "launch", desktop, *files], env=env, check=True)
            result = root / "args"
            for _ in range(100):
                if result.exists() and result.stat().st_size:
                    break
                time.sleep(0.02)
            self.assertEqual(json.loads(result.read_text()),
                             [str(binary), "--portable", "--wayland", "--", *map(str, files)])


if __name__ == "__main__":
    unittest.main()
