# Paquets locaux HexaForge

Dans **Affichage → Catalogue de ressources**, ouvrez `mesures-1.hfpkg` puis `mesures-2.hfpkg` pour essayer [l’installation, la mise à jour et le retour arrière](../../README.technical.md#catalogue-de-ressources). La commande `python3 examples/catalogue/paquets.py` régénère ces deux fichiers à l’identique.

Un fichier `.hfpkg` est une archive ZIP ordinaire, sans mot de passe, de 32 Mio au maximum. À sa racine, `catalogue.json` est un objet JSON UTF-8 de 4 Mio au maximum. Le champ `format` vaut `1`. Le tableau `resources` contient entre 1 et 4 096 entrées. Chaque entrée décrit une version complète d’un fichier. Les dossiers et noms forment une clé unique, même si seule la casse change.

| Champ | Valeur |
|---|---|
| `kind` | L’une des catégories du tableau ci-dessous. |
| `filename` | Nom simple avec extension, limité à 160 octets. Utilisez des lettres ASCII, chiffres, espaces, points, tirets et traits de soulignement. Commencez par une lettre, un chiffre ou un trait de soulignement. |
| `sha256` | Empreinte de 64 chiffres hexadécimaux sur les octets décompressés du fichier. |
| `info.version` | Chaîne non vide de 100 octets au maximum. Pour les mises à jour automatiques de la liste, utilisez des composantes numériques séparées par des points, par exemple `1.10`. |
| `info.date` | Date de publication au format `AAAA-MM-JJ` pour le tri chronologique. |
| `info.authors`, `category`, `description`, `requires`, `masks`, `signature`, `change_by`, `changes` | Textes facultatifs dans `info` pour la fiche et les filtres. |
| `info.permissions` | Liste facultative de 32 textes au maximum. La confirmation affiche ces déclarations. Elles n’activent aucun droit. |

Placez le fichier dans `files/<dossier>/<filename>`. Le catalogue n’extrait que l’entrée demandée. Tous les chemins d’installation sont relatifs au dossier de configuration du profil.

| Type | Dossier | Extensions acceptées | Limite par fichier |
|---|---|---|---|
| `model` | `models` | bt, hexpat, pat | 1 Mio |
| `script` | `scripts` | 1sc | 1 Mio |
| `library` | `includes` | hexpat, pat, bt, h, hexlib | 1 Mio |
| `encoding` | `encodings` | tbl, json, hexenc | 4 Mio |
| `node` | `nodes` | hexnode | 2 Mio |
| `theme` | `themes` | json, hextheme | 4 Mio |
| `constants` | `constants` | json | 4 Mio |
| `disassembler` | `disassemblers` | json, hexdis, spec | 4 Mio |
| `magic` | `magic` | mgc, magic | 16 Mio |
| `yara` | `yara` | yar, yara | 4 Mio |

Le classement permet de retrouver un fichier et de l’ouvrir dans l’éditeur. Chaque outil conserve ses propres formats et limites. Sur les systèmes Unix, les exemplaires présents sous `/usr/share/hexaforge` et `/usr/local/share/hexaforge` sont protégés. Sous Windows, ce contrôle concerne `%ProgramData%\HexaForge`. Les sauvegardes des fichiers gérés et leurs reçus se trouvent dans `catalogue/<dossier>/<filename>` dans le profil.
