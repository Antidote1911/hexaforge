# Modèles binaires

[Guide de l’éditeur](../README.md) · [Liste des tâches](../TODO.md)

Les deux profils interprètent un sous-ensemble des deux langages. Ils construisent le même arbre de champs et ne modifient jamais la cible pendant l’analyse. Les écritures passent par les commandes normales de l’éditeur. L’ouverture d’un fichier de modèle ne lance aucune analyse.

## Pattern Language sans fenêtre

Depuis la racine du projet, les commandes suivantes lisent les exemples en mode terminal. Elles ne chargent ni le profil de l’éditeur ni ses règles automatiques.

```sh
HF=./target/release/hexaforge
M=examples/models
"$HF" --pl run -p "$M/mesures-json.hexpat" -i "$M/mesures.json"
"$HF" --pl run "$M/environnement.hexpat" "$M/series.bin" --env lot=essai --env nombre=2
"$HF" --pl run "$M/parametres.hexpat" "$M/series.bin" --in nombre=3
"$HF" --pl format "$M/sauvegarde.hexpat" "$M/station.sav" -f json
"$HF" --pl format "$M/sauvegarde.hexpat" "$M/station.sav" -b 0x100 -f csv -o progression.csv
"$HF" --pl info -P "$M" -I "$M" -f json
"$HF" --pl run "$M/modules.hexpat" "$M/pointeurs.bin" -I "$M"
"$HF" --pl docs "$M/sauvegarde.hexpat" -o progression.md
```

- **run** écrit la console sur la sortie standard. Sans fichier de données, la cible est vide. Les paramètres `--env` et `--in` peuvent être répétés avec des noms distincts. Un entier décimal, un réel et les mots `true` et `false` sont typés. Pour conserver un nombre sous forme de texte, passez par exemple `--env 'lot="001"'`. Les variables du processus restent inaccessibles.
- **format** exporte les champs visibles du fichier principal. Le format par défaut liste les chemins et les valeurs. JSON et YAML préservent les groupes et les tableaux. Ajoutez `-m` pour obtenir les fiches détaillées avec adresse, position physique, type, longueur, bits et commentaires. CSV, HTML et XML emploient toujours ces fiches. Les champs différés provoquent une erreur pour éviter une sortie partielle. Pour conserver des noms répétés en JSON ou YAML, utilisez `-m`.
- **info** analyse les déclarations, y compris les branches conditionnelles, sans lire de données. `-P` traite les fichiers ordinaires `.hexpat` et `.pat` directement dans le dossier, par nom, sans suivre les liens symboliques. Le dossier est limité à 256 modèles et à 8 Mio de sources. `-f json` produit un objet pour un modèle et une liste pour un dossier.
- **docs** génère du Markdown à partir des déclarations, des métadonnées et des commentaires `///` placés juste avant un symbole. `-n` masque les variables locales, les constantes, les membres et les lignes. Comme **info**, cette commande analyse le code sans l’exécuter.

Pour les quatre commandes, `-o` publie un nouveau fichier après réussite. Un nom déjà pris provoque une erreur. La sortie standard est utilisée par défaut ou avec `-o -`. Les avertissements, les erreurs et les détails de `-v` vont sur la sortie d’erreur. Le code de sortie vaut 2 en cas d’erreur. Pour **run** et **format**, `-b` règle les adresses affichées et `builtin::std::mem::base_address()`. Les placements restent relatifs au premier octet. Les modèles sont en UTF-8, avec une limite cumulée de 1 Mio par modèle et ses dépendances. Les quatre commandes exigent `-I DOSSIER` ou `--include-dir DOSSIER` pour ouvrir un [module ou une inclusion](#modules-et-types-paramétrés). Consultez `--pl --help` pour les options prises en charge.

## Éditeur de sauvegardes

```sh
./target/release/hexaforge --wayland --save-editor file examples/models/sauvegarde.hexpat --save-file examples/models/station.sav
```

Omettez `--save-file` pour choisir le fichier depuis la fenêtre et `--wayland` sur les autres plateformes. [Le modèle de progression](../examples/models/sauvegarde.hexpat) décrit les 14 octets de [station.sav](../examples/models/station.sav). Il contrôle le niveau et l’énergie.

1. Sélectionnez **Niveau**, changez 7 en 12 et appuyez sur **Entrée** ou **Appliquer**. Le modèle relit la nouvelle version en mémoire. Un niveau de 35 est refusé et la version précédente reste disponible.
2. **Ctrl+Z** annule et **Ctrl+Y** rétablit une modification. **Abandonner la saisie** réinitialise uniquement la valeur en cours de saisie.
3. **Enregistrer sous…** crée un nouveau fichier. **Ctrl+S** demande confirmation avant de remplacer la sauvegarde ouverte. Une modification externe empêche le remplacement. Une fermeture avec des changements en attente demande confirmation.

Seuls les nombres de largeur fixe sur 1 à 8 octets ayant un encodage direct sont modifiables. Les champs protégés, les chaînes, les champs de bits et les champs nécessitant une conversion personnalisée restent en lecture seule. Les tableaux différés demandent l’éditeur complet.

Pour utiliser un modèle distant, activez les services en ligne dans les préférences et passez `--save-editor gist IDENTIFIANT`. HexaForge interroge [l’API Gist de GitHub](https://docs.github.com/en/rest/gists/gists#get-a-gist) avec l’identifiant hexadécimal. Il accepte un seul fichier complet dans un Gist public, avec une réponse de 4 Mio au maximum. Il ignore les liens annexes et ne transmet aucune donnée de la sauvegarde. Relisez la source et cliquez sur **Appliquer à cette sauvegarde** ou **Choisir une sauvegarde…** pour lancer le modèle.

## Scripts 010

**Outils → Modèles et scripts → Scripts 010** propose **Nouveau script**, **Ouvrir un script…** et **Ouvrir un modèle…**. Le nouveau script reprend [lecture.1sc](../examples/scripts/lecture.1sc). **Éditer** ramène à son onglet. Le code est lu dans les onglets ouverts, modifications non enregistrées comprises. Chaque source doit être en UTF-8 et tenir dans 1 Mio.

1. Sélectionnez le document à lire. **Sélection seulement** limite le script à la sélection actuelle. L’adresse 0 désigne alors le premier octet sélectionné.
2. Saisissez un argument par ligne, dans la limite de 256 arguments et 64 Kio. `GetNumArgs()` fournit leur nombre et `GetArg(0)` le premier. Les guillemets font partie du texte. `GetScriptName()` et `GetScriptFileName()` donnent le nom et le chemin du script.
3. Si nécessaire, choisissez un modèle. **Exécuter avant le script** met ses champs à disposition dès la première instruction. Vous pouvez aussi appeler `RunTemplate()` ou `RunTemplate("paire.bt")`. Seul l’onglet choisi est accessible, par son nom ou son chemin exact. Un second argument égal à 1 efface la sortie texte avant l’appel. Un script peut évaluer le modèle jusqu’à 16 fois.
4. Cliquez sur **Exécuter le script**. Les entiers, les chaînes et les structures locales de ce sous-ensemble de 010 Editor vivent en mémoire. Les champs entiers ordinaires du modèle peuvent être lus et affectés par leur chemin, y compris les éléments de tableau déjà décodés. Les champs de bits, les nombres flottants et les textes du modèle ne sont pas modifiables par ce mécanisme. Les inclusions externes et les appels de bibliothèques restent indisponibles pour les scripts.
5. Contrôlez la sortie de `Printf`, les variables, la valeur de retour et les modifications. `return` au niveau principal et `Exit` terminent le script. En fin normale sans retour, le résultat vaut zéro. Une erreur écarte les écritures et conserve les messages déjà produits.

Les appels entiers `WriteByte`, `WriteShort`, `WriteInt`, `WriteInt64`, `WriteQuad` et leurs variantes non signées écrivent à une position dans la plage choisie. Une lecture ultérieure voit immédiatement ces changements sur la copie de travail. **Appliquer à la cible** vérifie à nouveau les onglets avant de créer une seule opération annulable. Une cible verrouillée reste consultable. L’exécution et la confirmation n’enregistrent rien sur disque.

Essayez [permuter.1sc](../examples/scripts/permuter.1sc) avec [paire.bt](../examples/models/paire.bt) et [paire.bin](../examples/scripts/paire.bin). Les octets `05 00 09 00` deviennent `09 00 05 00` après confirmation.

Pour travailler avec des mesures réelles, appliquez [etalonnage.1sc](../examples/scripts/etalonnage.1sc) à [vecteur.hfv](../examples/models/vecteur.hfv). Le script lit les deux valeurs 3 et 4, les divise par deux et écrit les résultats en grand-boutiste. L’aperçu doit donner `3F C0 00 00 40 00 00 00`.

- `WriteHFloat`, `WriteFloat` et `WriteDouble` écrivent respectivement 2, 4 et 8 octets dans l’ordre courant. Une valeur non finie ou trop grande pour la précision choisie interrompt le script.
- `WriteBytes(tampon,position,n)` copie les `n` premiers octets, même après un zéro. `OverwriteBytes(position,n[,valeur])` remplit la plage avec l’octet fourni ou zéro par défaut. La limite est de 64 Kio par appel.
- `WriteString` et `WriteWString` s’arrêtent au premier zéro sans écrire de terminateur. La variante large écrit les unités UTF-16 dans l’ordre courant.

### Changement de taille et aperçu

Sur un document entier redimensionnable, les écritures peuvent commencer à la fin du fichier ou la dépasser en cours d’écriture. Sur une sélection partielle, elles doivent tenir dans la plage. `InsertBytes(position,n[,valeur])` insère des octets, initialisés à zéro par défaut. `DeleteBytes(position,n)` en retire. Les deux opérations acceptent jusqu’à 64 Kio par appel et mettent à jour `FileSize()`. Après un changement de taille, relancez `RunTemplate()` pour rétablir les champs à leurs nouvelles adresses.

L’aperçu indique les deux tailles du document et les adresses de chaque groupe d’octets avant et après modification. Un tiret indique une insertion ou une suppression. **Ctrl+Z** annule toutes les modifications du script en une fois, y compris les déplacements des bornes.

En vue texte, [ligne.1sc](../examples/scripts/ligne.1sc) espace la déclaration de la structure dans [capteurs.cpp](../examples/formatting/capteurs.cpp). La ligne passe de 53 à 58 octets. Pour enregistrer une copie dans un nouveau fichier, lancez

```sh
target/release/hexaforge --batch examples/formatting/capteurs.cpp --text \
  --script examples/scripts/ligne.1sc --save-as copie.cpp --exit
```

`TextWriteLine(tampon,ligne,false)` conserve la fin de ligne existante. Avec `true` ou sans troisième argument, fournissez une ligne terminée par LF, CR ou CRLF. Les indices commencent à zéro. `TextWriteLineW` prend un tampon UTF-16 et le convertit dans l’encodage de la vue, en conservant la marque d’ordre des octets du document. Utilisez cette variante pour les documents UTF-16 et UTF-32. Chaque appel remplace une seule ligne et peut retirer ou ajouter jusqu’à 64 Kio.

## Règles de lancement

Ouvrez **Outils → Modèles et scripts → Mes modèles et scripts** ou cherchez `mes mod` dans **Ctrl+P**. **Installer un fichier…** copie une source UTF-8 de 1 Mio au maximum dans le profil. Le gestionnaire accepte les scripts `.1sc` et les modèles `.bt`, `.hexpat` et `.pat`. Il refuse de remplacer un fichier existant. **Actualiser** relit les dossiers du profil.

1. Sélectionnez une source, indiquez une catégorie et choisissez éventuellement **Définir…** pour saisir un raccourci. **Échap** annule la saisie. Les raccourcis déjà pris sont signalés à l’enregistrement.
2. À l’ouverture d’un document, choisissez **Ne rien faire**, **Afficher la source** ou **Exécuter**. Pour ces deux dernières options, indiquez les noms concernés, par exemple `paire.bin,*.dat`. Le filtre ignore la casse. `*` désigne une suite de caractères et `?` un caractère.
3. Pour un script, **Au démarrage** et **À la fermeture** utilisent une cible vide. [session.1sc](../examples/scripts/session.1sc) affiche alors une taille de zéro. La sortie de fermeture est enregistrée dans `scripts-fin.json` pour la prochaine session. Les autres résultats restent en mémoire dans le **Journal des lancements**.
4. Cliquez sur **Enregistrer la règle**. Une source modifiée doit être relue et approuvée à nouveau. **Masquer dans les listes de lancement** conserve les raccourcis et les automatismes. Cochez **Afficher les éléments masqués** pour retrouver la source et **Retirer la règle** pour supprimer ses réglages sans effacer le fichier.

Les lancements automatiques travaillent en lecture seule. Les scripts disposent d’une seconde, sans arguments ni modèle associé. Les modèles produisent leurs champs sur la cible si celle-ci est toujours à jour. Le profil accepte au plus 16 règles automatiques actives. `--safe-mode` les suspend. Un raccourci de script ou **Exécuter sur l’onglet actif** permet de vérifier les changements proposés dans **Scripts 010** avant de les appliquer.

## Essai sur une image BMP

1. Ouvrez un fichier BMP comportant un en-tête DIB de 40 octets ou plus.
2. Affichez **Modèles binaires** avec **Ctrl+Maj+P**. Ouvrez [bitmap.bt](../examples/models/bitmap.bt) ou [bitmap.hexpat](../examples/models/bitmap.hexpat). Les fichiers sont éditables en vue texte, avec la recherche, le remplacement et l’historique habituels.
3. Choisissez le BMP comme **Cible**, puis **Document** et **Appliquer** ou **F5**. Dans les deux profils, le champ `image.largeur` se trouve à l’offset 18 et occupe quatre octets signés en petit-boutiste. Les exemples décrivent les 30 premiers octets. Ils ne valident pas la signature.
4. Cliquez sur un champ pour retrouver ses octets, ou double-cliquez sur un nombre pour le modifier. **Ctrl+Z** annule l’écriture. **Auto** relance l’analyse après une courte pause lors de la modification du modèle ou des données, tant que le panneau reste ouvert.
5. Le bouton **Éditer** ramène à la source. **Ctrl+S** enregistre l’onglet actif. En cas d’erreur, **Ligne** retrouve la déclaration et **Console** affiche les 40 derniers messages.

**Sélection** fige la plage sélectionnée au moment du clic. Toutes les adresses utilisées dans le code partent du début de cette plage, y compris les décalages absolus du modèle. La grille affiche les adresses du document. Cliquez à nouveau sur **Sélection** pour actualiser les bornes.

**Placer au curseur** mémorise l’offset physique de la cible. Saisissez un nom de type, par exemple `u16`, `uint` ou `Entete`. Le sélecteur **Tableau** ajoute un nombre d’éléments. Le lecteur utilise les définitions de la source éventuelle et l’ordre des octets de la cible, puis applique les indications locales de chaque champ. Il ignore les instructions de placement au niveau global. **Sans modèle** autorise les types intégrés du profil sélectionné.

## Aide des fonctions 010

Dans **Modèles**, choisissez **Binary Template** puis **Fonctions…**. Les 392 fonctions de référence sont rangées de A à Z. Filtrez par nom ou par groupe et utilisez les flèches haut et bas pour changer de fiche. **Disponibles dans HexaForge** limite la liste aux fonctions intégrées reconnues par `function_exists`. Chaque fiche distingue la signature de 010 Editor des restrictions du moteur local. Les fonctions déclarées dans votre modèle ne font pas partie de cette liste.

- **Insérer l’appel** écrit dans la source du modèle et sélectionne le premier argument à compléter. Les paramètres avec valeur par défaut sont omis. En présence de plusieurs signatures, choisissez la variante avant l’insertion. **Copier l’appel** fonctionne également sans source ouverte.
- Dans la vue texte d’un fichier `.bt` ou `.1sc`, placez le curseur sur un nom tel que `ReadUByte` et appuyez sur **F1**. **Remplacer le nom** conserve les arguments de l’appel existant. **Ctrl+Z** annule la modification. Ailleurs, **F1** ouvre le manuel.
- Les fiches **Référence 010 Editor** peuvent servir à éditer une source destinée à 010 Editor. Leur présence dans le catalogue ne leur confère aucun droit d’exécution. La consultation est hors ligne.

L’[index des signatures](../crates/models/src/language/api/signatures.tsv) se vérifie avec `python3 tools/catalogue_010.py /chemin/010Editor.qch --check`. Le contrôle compare les cinq groupes à l’[inventaire 010](010-editor.md#api) et la liste des signatures à l’aide locale de la version 17.0.3.

### Vérification des fonctions 010

Sur les **392 noms** du catalogue, HexaForge en reconnaît **292 dans un modèle** et **29 supplémentaires dans un script**. Les **71 autres** restent consultables. Leur fiche explique la limite et le moteur refuse leur appel avant d’évaluer les arguments. Les droits de la cible continuent de s’appliquer aux fonctions reconnues. Par exemple, `FPrintf` exige une exécution manuelle du modèle et une destination autorisée.

| Groupe | Modèle | Script uniquement | Référence uniquement | Tests complémentaires |
|---|---:|---:|---:|---|
| Interface | 108 | 4 | 63 | [Vue et console](../crates/models/tests/api_interface.rs), [dossier virtuel](../crates/models/tests/api_directories.rs), [présentation](../crates/models/tests/presentation.rs) |
| Entrées et sorties | 60 | 21 | 0 | [Lecture](../crates/models/tests/api_io.rs), [lignes](../crates/models/tests/api_lines.rs), [écritures](../crates/models/tests/api_binary.rs), [changements de taille](../crates/models/tests/script_resize.rs) |
| Mathématiques | 16 | 0 | 0 | [Calculs, domaines et graines](../crates/models/tests/math.rs) |
| Chaînes | 87 | 0 | 0 | [Tampons et conversions](../crates/models/tests/api_strings.rs), [dates](../crates/models/tests/api_calendar.rs) |
| Outils | 21 | 4 | 8 | [Sommes, histogrammes, recherche, opérations et tri](../crates/models/tests/api_tools.rs) |

Le [test du catalogue](../crates/models/tests/api_catalogue.rs) exécute [cinq modèles et un script](../crates/models/tests/010) sur une cible de 24 octets. Pour chaque nom disponible, il remplace son premier appel par un nom inconnu et vérifie que l’exécution échoue à cette ligne. Pour chaque appel indisponible, il vérifie le motif de refus et l’absence de sortie produite par ses arguments. Ces essais couvrent le profil d’HexaForge. Ils ne garantissent pas la prise en charge de toutes les variantes de 010 Editor.

### Régions de mémoire de test

Ouvrez [station.hfproc](../examples/sources/station.hfproc) avec [Mémoire de test](../README.md#mémoire-de-test) puis exécutez [regions.bt](../examples/models/regions.bt). La console affiche les quatre régions lisibles, dont les quinze octets de `capteur` à la position locale `0x2B` et à l’adresse `0x100002000` du processus.

- `IsProcess()` identifie une capture. `ProcessGetNumHeaps()` compte les régions lisibles de tout type dans la plage analysée. Sur un fichier ordinaire, ce nombre vaut zéro.
- `ProcessGetHeapLocalAddress(i)`, `ProcessGetHeapStartAddress(i)`, `ProcessGetHeapSize(i)` et `ProcessGetHeapModule(i)` donnent la position locale, l’adresse du processus, la taille et le module. Les indices commencent à zéro. Les régions sont recoupées avec la plage analysée avant leur numérotation. Une sélection décale l’origine locale au début de la sélection.
- `ProcessHeapToLocalAddress(adresse)` et `ProcessLocalToHeapAddress(position)` convertissent les adresses dans les deux sens. Un trou, un octet illisible, une adresse hors plage ou un indice invalide donne `-1`, ou une chaîne large vide pour le module. Les fonctions `OpenProcessById` et `OpenProcessByName` restent indisponibles.

### Bilan et tri des octets

Appliquez [bilan-octets.bt](../examples/models/bilan-octets.bt) à [cafe.bin](../examples/models/cafe.bin). La console indique cinq octets, un zéro à la position 1 et le CRC32 `611170CB`. Le script [trier-octets.1sc](../examples/scripts/trier-octets.1sc) vérifie que le tri conserve le nombre d’occurrences de chaque octet. Son aperçu donne `00 7F 81 FE FF`. Après application, **Ctrl+Z** annule le tri entier.

```sh
./target/release/hexaforge --batch --read-only examples/models/cafe.bin --template examples/models/bilan-octets.bt --exit
./target/release/hexaforge --batch examples/models/cafe.bin --script examples/scripts/trier-octets.1sc --save-as cafe-trie.bin --exit
```

- **Vue privée.** `SetCursorPos`, `SetSelection`, les signets, la base, la largeur des lignes et l’encodage agissent sur la vue de l’exécution. La position de lecture `FTell()` est indépendante du curseur. `FindOpenFile` compare le chemin exact de la cible. `SetReadOnly(false)` ne peut pas déverrouiller une cible protégée par l’hôte.
- **Presse-papiers.** Les indices 0 à 9 désignent dix emplacements privés, initialement vides, de 64 Kio chacun. `OutputPaneCopy` utilise le numéro 0. `CopyBytesToClipboard` et `GetClipboardBytes` conservent les zéros internes. `CutToClipboard` et `PasteFromClipboard` modifient l’aperçu du script. Le presse-papiers du bureau reste inchangé.
- **Comptage.** `Histogram(0, FileSize(), effectifs)` remplit les 256 premières cases d’un tableau local `int64`. Une taille nulle met les compteurs à zéro. `Checksum` renvoie un entier. Les variantes `ChecksumAlg…` produisent une chaîne hexadécimale ou des octets dans un tampon local. Les exclusions comme `"0..3,0x10"` incluent les deux bornes. Les adresses sont relatives à la plage du modèle ou au tableau fourni.
- **Recherche.** `FindFirst`, `FindNext` et `FindAll` travaillent sur 4 Mio au plus par recherche. Une taille nulle étend la recherche jusqu’à la fin de la plage. Les chaînes s’arrêtent au premier zéro, les tableaux `uchar` conservent tous leurs octets et les nombres suivent leur type et l’ordre courant. Les jokers et les expressions régulières portent sur des chaînes étroites. La casse est gérée en ASCII. Les résultats sont non vides et sans chevauchement. Une écriture invalide la recherche en cours.
- **Résultats.** `local TFindResults r = FindAll("ab");` fournit `r.count`, `r.start[i]` et `r.size[i]`. `FindStrings` retourne un `TFindStringsResults` avec en plus `r.type[i]` pour l’ASCII et l’UTF-16, aligné sur le début de la plage. Les positions et tailles sont en octets. La limite est de 100 000 résultats par liste, sous réserve du budget mémoire.
- **Modifications.** `ReplaceAll` insère des octets littéraux et peut compléter les remplacements courts par des zéros. `HexOperation` déduit la largeur de l’opérande, par exemple `(ushort)1` pour deux octets. `SortRecords` trie les enregistrements à clé fixe et `SortLines` utilise l’encodage de la vue texte, ou UTF-8 par défaut. Ces quatre commandes de script acceptent 64 Kio au plus en entrée et en sortie. Un changement de taille exige une cible redimensionnable.

### Dossier virtuel des modèles 010

Par défaut, le dossier `/` contient uniquement le nom du document cible s’il est associé à un fichier. Pour fournir une autre liste de noms, ajoutez `--list-directory DOSSIER` après le modèle `.bt` ou le script `.1sc` en mode lot. Cette autorisation vaut pour une exécution. Le dossier doit être ordinaire et contenir au plus 1 024 entrées. HexaForge ignore les liens symboliques et les fichiers spéciaux. Le modèle reçoit les noms directs en UTF-8 et le type de chaque entrée. Il ne reçoit ni les données des fichiers, ni le contenu des sous-dossiers.

```sh
./target/release/hexaforge --batch --script examples/scripts/inventaire.1sc \
  --list-directory examples/formatting --arg "*.cpp;*.c" --exit
```

Le [script d’inventaire](../examples/scripts/inventaire.1sc) affiche `capteurs.cpp` et `mesure.c`. L’expression `local TFileList fl = FindFiles(".", "*.cpp;*.c");` capture la liste triée. Les masques acceptent `*` et `?`. Utilisez `fl.filecount` et `fl.file[i].filename` pour parcourir les résultats. Les sous-dossiers apparaissent séparément, indépendamment du masque, dans `fl.dircount` et `fl.dir[i].dirname`. Les indices commencent à zéro. Une nouvelle affectation à `fl` actualise la liste.

**Toutes les opérations sur ces noms restent en mémoire.** `FileExists` et `DirectoryExists` consultent le dossier virtuel. `MakeDir` y crée les dossiers parents manquants. `RenameFile` et `DeleteFile` agissent uniquement sur les noms fournis à la copie de travail. `GetWorkingDirectory`, `SetWorkingDirectory` et leurs variantes `W` changent ou lisent le chemin courant de cette copie. `GetTempDirectory` et `GetTempFileName` réservent des noms propres au modèle. Aucune de ces opérations ne change le dossier de l’application ou les originaux.

### Environnement des modèles 010

Ouvrez [station-env.bt](../examples/models/station-env.bt) sur [thermo.hfm](../examples/catalogue/thermo.hfm). Cliquez sur **Environnement…** à côté de **Console**. Définissez `station` en choisissant **Texte** et indiquez `Nice`. Validez, puis appuyez sur **F5**. La console affiche la station, puis **contrôle**. Une nouvelle exécution retrouve **Nice**.

`GetEnv` lit les valeurs de cet onglet sous forme de texte. Un nom absent donne une chaîne vide. `SetEnv` écrit dans la copie privée de l’exécution et renvoie zéro en cas de succès. Le modèle n’accède à aucune variable d’environnement du système. La limite est de 64 variables, avec 64 octets par nom et 1 024 octets par texte.

`OffsetGetStart` donne le début de la plage dans le fichier. `OffsetGetLimitSize` indique sa taille ou zéro si elle va jusqu’à la fin du document. `IsDrive`, `IsPhysicalDrive`, `IsLogicalDrive` et `IsProcess` interrogent la nature de la source indiquée par l’hôte. `GetFileAttributesUnix` et `GetFileAttributesWin` utilisent les métadonnées capturées à l’ouverture. Ils renvoient `FILEATTR_INVALID` si l’information manque.

`RequiresFile()` arrête un script lancé sans cible. L’option `--new` fournit une cible vide. `RequiresVersion` compare la version demandée à celle de la référence 010 Editor 17.0.3. Utilisez `function_exists` pour vérifier la disponibilité effective de chaque fonction.

## Lectures et chaînes de l’API 010

Appliquez [lectures.bt](../examples/models/lectures.bt) à `02 41 42 0D 0A 00 00 43 00 00 90 C3 7F`. Dans **Variables**, le titre vaut `AB`, la chaîne large vaut `C` et la première instruction est `nop`. Le modèle saute cette instruction et place **suivante** sur l’octet `C3`.

- `ReadString`, `ReadWString`, `ReadLine` et `ReadWLine` lisent à une adresse relative à la plage sans déplacer la position courante. `-1` omet la longueur maximale. La limite du modèle reste active, avec 4 Kio par valeur par défaut. `ReadLine(pos,-1,false)` exclut la fin de ligne. `ReadStringLength` et `ReadWStringLength` comptent aussi le terminateur s’il est atteint.
- `FSeek` et `FSkip` s’emploient comme instructions au niveau principal. `FSkip` accepte un déplacement négatif. Sortir de la plage arrête le modèle avec un diagnostic. `ReadQuad` et `ReadUQuad` sont les variantes 64 bits des lecteurs signés et non signés.
- `IsBigEndian`, `IsLittleEndian`, `IsBitfieldLeftToRight`, `IsBitfieldPaddingEnabled` et `BitfieldGetCurrentShift` rendent compte de l’état de lecture. Sans bourrage, le décalage reste compris entre 0 et 7. Après `DisasmSetMode`, les fonctions `DisasmOpSizeFromFile` et `DisasmOpStringFromFile` renvoient zéro et une chaîne vide si l’instruction est tronquée.

Appliquez [chaines.bt](../examples/models/chaines.bt) à `69 6D 67 5F 34 32 2E 62 69 6E 00 05 A0`. La première ligne s’appelle **Image 42**. Le modèle a copié le texte dans un tampon local, isolé le numéro par expression régulière et construit le libellé avec `SPrintf`.

- `ReadBytes`, `Memcpy`, `Memset` et les copies de chaînes exigent une destination locale modifiable. Les tableaux de caractères et d’octets ont une capacité fixe. Une copie brute préserve les octets après un zéro, alors que les recherches et comparaisons de chaînes s’arrêtent au premier zéro.
- `ConvertDataToBytes(valeur,tampon)` écrit un nombre dans un tableau local d’octets, renvoie la largeur écrite et conserve le reste du tampon. Pour une expression, précisez le type avec une conversion comme `(float)(x / 2.0)`. `ConvertBytesToHFloat`, `ConvertBytesToFloat` et `ConvertBytesToDouble` lisent les 2, 4 ou 8 premiers octets d’un tableau local ou d’un champ d’octets. Toutes ces conversions suivent `BigEndian()` et `LittleEndian()` sans déplacer le curseur.
- `SubStr`, `StrDel`, `Strchr` et `Strstr` utilisent des indices en octets. Les variantes larges comptent les unités UTF-16. Les fonctions de classification et de casse traitent l’ASCII sur un octet et les caractères représentables sur une unité en mode large.
- `RegExMatch` teste toute la chaîne et renvoie `-1` pour un motif invalide. `RegExSearch` écrit la longueur dans un entier local et renvoie la première position, `-1` si le motif est absent ou `-2` s’il est invalide. Les variantes larges portent le suffixe `W`. Le moteur regex de Rust exclut les références arrière et les assertions de contexte.
- Les fonctions `FileNameGet…` et `FileNameSetExtension` traitent les deux séparateurs de chemin sans lire le disque. `IntToBinaryStr` produit jusqu’à huit groupes de huit bits. `BinaryStrToInt` accepte les espaces entre groupes.

### Extraire les colonnes d’un relevé

Ouvrez [releve.txt](../examples/models/releve.txt) avec le modèle [releve.bt](../examples/models/releve.bt). Utilisez **F5**, puis **Console**. Pour répéter l’essai en lecture seule depuis le terminal, lancez la commande suivante.

```sh
./target/release/hexaforge --batch --read-only examples/models/releve.txt --text --template examples/models/releve.bt --exit
```

Le nom **Lyon Centre** comporte une espace. La conversion `%[^;]` conserve tout le nom jusqu’au séparateur. Les deux ensembles suivants lisent la date et l’heure. Les conversions `%lf` et `%x` lisent la température et les options. Les cinq valeurs doivent être présentes avant que le modèle affiche **21.5 °C** et **Actif | Interieur**.

- `SScanf(texte, format, ...)` reçoit les variables locales sans `&`. Les affectations déjà réussies restent acquises si la lecture s’arrête. Le résultat compte les affectations. Un format incorrect, un type incompatible ou un tampon trop court donne une erreur. La lecture utilise une copie de la chaîne d’entrée.
- Les largeurs comptent les octets. Sont reconnus `%d`, `%i`, `%u`, `%o`, `%x`, `%X`, `%f`, `%e`, `%E`, `%g`, `%G`, `%c`, `%s`, `%[…]`, `%[^…]` et `%%`. Une étoile après le signe pour cent ignore le résultat du champ. La largeur de la variable locale détermine le stockage numérique.
- `EnumToString` donne le nom correspondant à la valeur ou une chaîne vide. `EnumFlagsToString` sépare les noms par une barre verticale entourée d’espaces et conserve les bits inconnus en hexadécimal. `EnumStringToFlags` réunit les valeurs par OU binaire et signale tout nom inconnu.

### Convertir un jeu de caractères

`ConvertString("Été", CHARSET_UTF8, CHARSET_ANSI)` renvoie les octets `C9 74 E9`. Les noms `CHARSET_*` désignent les jeux de la vue texte. Les numéros internes ne sont pas portables entre éditeurs. Une séquence incorrecte ou un caractère absent du jeu de destination provoque une erreur. Les tables personnalisées et le coréen Johab sont indisponibles. Utilisez `StringToWString` et `WStringToString` pour UTF-16.

`GetFileInterface()` renvoie `Hex`, `Text` ou `Unicode` selon la vue au lancement. `GetFileCharSet()` donne le jeu de caractères courant, avec `CHARSET_ASCII` en vue hexadécimale. Les vues UTF-16 et UTF-32 correspondent à `Unicode` et `CHARSET_UNICODE`.

`ConvertASCIIToEBCDIC` et `ConvertEBCDICToASCII` convertissent un octet selon la table IBM 037. `ConvertASCIIToUNICODE` et `ConvertUNICODEToASCII` traitent le nombre de caractères demandé, zéros compris. Le tableau d’octets Unicode occupe deux fois cette longueur, en petit-boutiste par défaut ou en grand-boutiste si le quatrième argument vaut `true`. Les variantes `W` utilisent un tableau local de `ushort` ou de `wchar_t`. Le reste du tampon est conservé. Un mot supérieur à 255 ne peut pas être ramené à un seul octet.

### Lignes et colonnes en vue texte

Ouvrez [capteurs.cpp](../examples/formatting/capteurs.cpp), passez en vue texte avec **Ctrl+E** si nécessaire, puis appliquez [lignes.bt](../examples/models/lignes.bt) avec **F5**. Cliquez sur **identifiant** dans la structure pour sélectionner `Capteur`. La console indique la ligne 3, la colonne 8 et l’adresse `0x1C`. Pour obtenir le même relevé sans ouvrir de fenêtre, lancez depuis la racine du dépôt

```sh
target/release/hexaforge --batch --read-only examples/formatting/capteurs.cpp \
  --text --template examples/models/lignes.bt --exit
```

- Les lignes et les colonnes de l’API 010 commencent à zéro. `TextGetNumLines` compte les lignes logiques, y compris une dernière ligne vide après un saut de ligne. Le retour visuel ne modifie pas le résultat. `TextGetLineSize(ligne,false)` exclut les octets de fin de ligne, inclus par défaut.
- `TextLineToAddress`, `TextColumnToAddress`, `TextAddressToLine` et `TextAddressToColumn` utilisent des adresses en octets relatives à la plage analysée. La première ligne commence après l’éventuelle marque d’ordre des octets. Les colonnes tiennent compte des tabulations. Une colonne trop grande désigne le dernier caractère de la ligne. En vue hexadécimale, les six fonctions de position et de taille renvoient `-1`.
- `TextReadLine(tampon,ligne,maximum[,inclureFin])` copie les octets d’origine. `TextReadLineW` décode le texte et compte les unités UTF-16 sans couper une paire de substituts. La fin de ligne est incluse par défaut. Une ligne absente ou la vue hexadécimale donne une lecture vide de longueur zéro. Les deux fonctions laissent la position de lecture inchangée.

## Réglages d’exécution

Accédez à **Modèles → Réglages → Exécution des modèles…** ou à **Outils → Paramètres généraux → Fichiers et modèles → Exécution**. **Appliquer** mémorise les choix dans les préférences de fichiers. **Annuler** ferme la fenêtre sans les changer.

- **Avertissements #warning** propose **Afficher**, **Masquer** et **Traiter comme erreurs**. Ce dernier choix interrompt la préparation avant la lecture des données et garde la ligne d’origine, y compris dans une inclusion. Les messages de `Warning()` et les erreurs restent visibles quel que soit ce choix.
- **Modèles → Réglages → Dossiers d’inclusion…** ouvre la liste ordonnée des emplacements. Le dossier du modèle est prioritaire. Ajouter un dossier n’accorde aucune permission de lecture. Consultez les [autorisations des modèles](#autorisations-des-modèles).
- **Ouvrir la fenêtre de sortie** propose une ouverture manuelle, en cas d’erreur, pour tout message du modèle ou à chaque exécution. Le mode **Si le modèle émet un message** inclut les erreurs et les avertissements. Le simple bilan du nombre de champs ne déclenche pas l’ouverture. Vous pouvez aussi ouvrir la fenêtre depuis **Console**. Les 40 derniers messages sont consultables, copiables et effaçables.
- Désactivez **Après une exécution réussie, revenir au document cible** pour conserver la source active après **F5**. Le résultat reste accessible par **Voir**. En cas d’erreur, choisissez de rejoindre la ligne signalée et, indépendamment, de désactiver **Auto**. Une relance en arrière-plan ne change jamais l’onglet actif pour montrer un diagnostic.

## Console et contexte de lecture

[console.bt](../examples/models/console.bt) s’applique aux mêmes octets que [chaines.bt](../examples/models/chaines.bt). Ouvrez **Console** dans le panneau **Modèles**. Le modèle affiche le nom du document, sa taille, le nom lu et les options `0xA005`. Un avertissement signale que le bit 15 est actif.

- `Printf` ajoute du texte et renvoie le nombre d’octets UTF-8 écrits. `OutputPaneClear` efface uniquement le texte de l’exécution en cours. `Warning` ajoute un avertissement et `StatusMessage` remplace le dernier état. La console reçoit ces résultats après une exécution réussie. Chaque exécution accepte 64 Kio de texte et 40 avertissements au maximum. `Assert(condition, message)` arrête le modèle si la condition est fausse. Le message est facultatif.
- Le modèle reçoit au lancement les noms des deux documents, la largeur de grille, la taille de secteur et l’état de la cible. Les positions sont relatives à la plage analysée. `AddressLocalToFile` et `AddressFileToLocal` ajoutent ou retranchent sa base affichée. La sélection est limitée à son intersection avec la plage. La position du curseur est ramenée à la borne la plus proche si elle est en dehors.
- Les signets visibles entièrement compris dans la plage sont numérotés à partir de zéro. Les fonctions `GetBookmark…` consultent leur nom, type, position, couleurs, taille de tableau et suivi du curseur. Les arguments de modèle se transmettent par la requête du moteur. En l’absence d’arguments, `GetNumArgs()` vaut zéro et `GetArg` renvoie une chaîne vide.
- Ces informations restent celles du lancement pendant la consultation des pages différées. Relancez le modèle pour actualiser les valeurs après un déplacement du curseur ou une modification de signet.

## Présentation et placement

Appliquez [presentation.bt](../examples/models/presentation.bt) à [thermo.hfm](../examples/catalogue/thermo.hfm). Les deux octets de signature apparaissent en hexadécimal, la version en décimal et la mesure sous la forme **215 (0xD7)**. Les calculs gardent la valeur entière 215.

`DisplayFormatBinary`, `DisplayFormatDecimal`, `DisplayFormatDecimalHex`, `DisplayFormatHex` et `DisplayFormatOctal` choisissent le format des entiers déclarés ensuite. Sauvegardez le choix avec `GetDisplayFormat()`, puis restaurez-le par `SetDisplayFormat`. Un attribut de champ ou de type a priorité.

`SetForeColor`, `SetBackColor` et `SetColor` règlent les couleurs au format `0xBBGGRR`. `GetForeColor` et `GetBackColor` rendent les composantes d’origine. `SetStyle` choisit une couleur de la palette et `GetStyle` rend le style actif ou `sNone`. Les couleurs des styles se consultent avec `GetStyleBackColor` et `GetStyleForeColor`. Les styles intégrés laissent la couleur de texte indéfinie. Le thème d’HexaForge est sombre. `ThemeAutoScaleColors(ThemeIsDark(), 0.6)` réduit les composantes du fond à 60 %. Cet ajustement est facultatif. La valeur par défaut du facteur est 0,5 lorsque la fonction est activée.

Appliquez [attributs.bt](../examples/models/attributs.bt) à `02 19 00 03 0A 0B 0C 7F`. Dans **Structure**, la ligne **En-tête** indique la version 2. Le champ **Niveau** affiche 50 pour la valeur stockée 25. Double-cliquez sur cette ligne, saisissez `120` et validez. Les deux octets deviennent `3C 00`. **F5** actualise le résultat et **Ctrl+Z** annule la modification.

- `name` et `comment` acceptent un texte, une fonction ou une expression entre parenthèses. Le nom affiché reste distinct du chemin utilisé par le modèle. La recherche de **Structure** accepte les deux. `format` accepte `decimal`, `hex`, `decimalhex`, `octal` et `binary`.
- `style` sélectionne une couleur de la palette HexaForge. Les styles `sHeading1` à `sHeading4`, `sSection1` à `sSection4`, `sMarker` et `sData` ont une variante portant le suffixe `Accent`. `sNone` supprime le style hérité. `fgcolor` et `bgcolor` acceptent une couleur au format `0xBBGGRR`, une constante telle que `cRed` ou un calcul comme `(this==127?cGreen:cRed)`.
- `open=true` et `open=false` règlent l’état initial. `open=suppress` exclut le groupe de l’ouverture générale. `hidden=(this==0)` masque un champ sans le retirer des calculs. `warn=false` masque le diagnostic de structure vide.
- `pos` part du début de la plage analysée. `localpos` part du début de la structure ou de l’union courante. Ces deux attributs préservent la position séquentielle. Dans l’exemple, **repere** et **Fin du bloc** renvoient au même octet. **Données** se lit à la demande à partir de la quatrième position.
- `size=Taille` appelle une fonction avant de lire les membres. Elle peut utiliser `startof` et les lecteurs entiers `ReadByte`, `ReadUByte`, `ReadShort`, `ReadUShort`, `ReadInt`, `ReadUInt`, `ReadInt64` et `ReadUInt64`. Ces lectures respectent la plage autorisée et l’ordre des octets. Sans adresse explicite, elles lisent à la position courante.
- `read` personnalise le résumé d’une structure ou la valeur d’un champ. Une fonction peut renvoyer une chaîne. Une expression comme `Str("%04X",this)` peut également être fournie directement. Les conversions de `Str` couvrent `%d`, `%i`, `%u`, `%x`, `%X`, `%o`, `%c`, `%s`, `%%` et la largeur avec remplissage.
- Une lecture personnalisée seule verrouille l’édition de la valeur. Sur un entier de taille fixe, `write` accepte une fonction `void Enregistrer(Type &brut, string saisie)` ou une affectation en ligne telle que `(this=Atoi(value)-1)`. Seuls le texte saisi et la valeur d’origine sont disponibles dans le contexte isolé de conversion. Le moteur vérifie la largeur, l’ordre des octets et la révision du document avant l’écriture. Les conversions flottantes personnalisées et les écritures de structures entières ne sont pas proposées.

## Chaînes, dates et instructions

Pour essayer [formats.bt](../examples/models/formats.bt), collez ces 36 octets dans un document vide en mode hexadécimal.

```text
48 46 00 4C 00 79 00 6F 00 6E 00 00 00 5D 58 00
3E 00 01 02 03 04 05 06 07 08 09 0A 0B 0C 0D 0E
0F 89 D8 90
```

Dans **Variables…**, **titre** vaut `"HF / Lyon"`. L’arbre présente le 29 février 2024, la mesure 1,5 et un GUID. Les trois derniers octets contiennent deux instructions. Sélectionnez **instructions[1]** pour rejoindre le dernier octet.

### Chaînes et caractères

- `string nom;` et `char nom[];` lisent jusqu’à l’octet nul inclus. `wstring ville;` et `wchar_t ville[];` cherchent une unité UTF-16 nulle en respectant l’ordre des octets. `wchar_t ville[8];` réserve toujours 16 octets. Le premier zéro arrête l’affichage. Les unités suivantes restent accessibles par indice.
- Les chaînes locales peuvent être affectées, comparées et concaténées avec `+` ou `+=`. Préfixez une constante large avec `L`, par exemple `L"été"` ou `L'é'`. Les échappements usuels de C, les nombres octaux sur un à trois chiffres et `\x` suivi d’un ou deux chiffres hexadécimaux sont reconnus. Une constante caractère occupe exactement une unité.
- `Strlen` mesure les octets et `WStrlen` les unités UTF-16 avant le zéro. `StringToWString` et `WStringToString` convertissent entre UTF-8 et UTF-16. Les séquences invalides apparaissent avec un caractère de remplacement. L’indexation conserve les unités d’origine. Les tableaux locaux de caractères ont une capacité fixe vérifiée à chaque affectation.

### Dates et identifiants

Les types `DOSDATE` et `DOSTIME` occupent deux octets chacun. `time_t` et `time64_t` interprètent les secondes Unix signées sur quatre ou huit octets. `FILETIME` et `OLETIME` occupent huit octets. Les horodatages Unix et Windows sont affichés en UTC. Une date impossible conserve sa représentation hexadécimale dans l’arbre. `GUID` lit seize octets et `GUIDToString` renvoie l’identifiant entre accolades. L’ordre des octets s’applique aux trois premiers groupes. `hfloat` ou `HFLOAT` lit un flottant IEEE 754 sur seize bits, modifiable comme les autres flottants.

Appliquez [dates.bt](../examples/models/dates.bt) à [horodatage.bin](../examples/models/horodatage.bin). La console affiche le **29 février 2024 à 12 h 34 min 56 s UTC**. Vous pouvez comparer le résultat avec la [version Pattern](../examples/models/horodatage.hexpat).

- `DosDateToString`, `DosTimeToString`, `TimeTToString`, `Time64TToString`, `FileTimeToString` et `OleTimeToString` acceptent un masque facultatif. Pour le sens inverse, utilisez par exemple `StringToDosDate("29/02/2024", jour, "dd/MM/yyyy")` avec une variable locale `DOSDATE jour`. Les six fonctions `StringTo…` renvoient zéro en cas de succès. Une saisie incorrecte renvoie -1 et laisse la destination intacte. Une heure DOS arrondit les secondes à la valeur paire inférieure et une date DOS couvre les années 1980 à 2107.
- `GetCurrentDate`, `GetCurrentTime` et `GetCurrentDateTime` consultent l’horloge locale. `GetDefaultDateFormat`, `GetDefaultTimeFormat` et `GetDefaultDateTimeFormat` donnent les formats du moteur, respectivement `MM/dd/yyyy`, `hh:mm:ss` et `MM/dd/yyyy hh:mm:ss`.
- Utilisez `d`, `M`, `h`, `m`, `s` pour le jour, le mois, l’heure, les minutes et les secondes. Doublez la lettre pour imposer deux chiffres. `yy` et `yyyy` règlent l’année, `z` ou `zzz` les millisecondes. `AP` et `ap` passent au cycle de douze heures. Les jours et les mois en lettres sont en anglais, courts avec trois lettres et complets avec quatre. Placez les parties littérales entre apostrophes. Le masque est limité à 1 024 octets.
- `StringToGUID(texte, destination)` attend les cinq groupes hexadécimaux entre accolades. La destination est un GUID local ou un tableau local de seize octets. Dans un tableau, les trois premiers groupes suivent l’ordre des octets courant. En cas d’échec, la fonction renvoie -1 sans modifier la destination.

### Instructions en tant que champs

`DisasmSetMode(DISASM_X86_64);` définit le mode des champs `Opcode` suivants. Une déclaration peut le remplacer pour un seul champ, par exemple `Opcode instruction <disasm=(DISASM_ARM_32 | DISASM_OPTION_ARM_THUMB)>;`. Les modes disponibles sont `DISASM_X86_16`, `DISASM_X86_32`, `DISASM_X86_64`, `DISASM_ARM_32` et `DISASM_ARM_64`. L’option `DISASM_OPTION_ATT` sélectionne la syntaxe AT&T sur x86. ARM applique l’ordre des octets du modèle.

Un champ simple consomme une instruction. Dans `Opcode bloc[12];`, 12 désigne la longueur en **octets**. Chaque instruction reçoit son propre champ, sa position et sa taille. `DisasmNumOps(bloc)` donne leur nombre et `DisasmOpString(bloc[0])` donne le texte de la première. Les instructions restent en lecture seule. La fin d’un tableau ou de la sélection constitue une limite stricte. Une instruction incomplète ou invalide arrête l’analyse à son adresse. Les limites habituelles de temps et de nombre de champs s’appliquent.

Dans un script, `DisasmSetMode` et `DisasmGetMode` sélectionnent et relisent le mode. `DisasmOpStringFromFile(position)` et `DisasmOpSizeFromFile(position)` lisent le document de travail sans déplacer le curseur. Après `RunTemplate`, le script peut aussi consulter les champs `Opcode` visibles avec `DisasmNumOps` et `DisasmOpString`. Une écriture modifiant les données invalide ce relevé. Relancez le modèle pour le recalculer.

Les extensions HexaForge `DisasmOpStringFromBuffer(tampon, décalage, adresse)` et `DisasmOpSizeFromBuffer(tampon, décalage, adresse)` lisent un tampon `char[]` ou une chaîne d’octets, zéros compris. Le décalage facultatif vaut zéro par défaut. L’adresse de l’instruction sert au calcul des sauts et prend par défaut la valeur du décalage. Un décodage impossible donne une chaîne vide et une taille nulle.

Le [script de lecture](../examples/instructions/lecture.1sc) compare les deux méthodes sur six instructions.

```sh
target/release/hexaforge --batch --read-only examples/instructions/somme.bin --script examples/instructions/lecture.1sc --exit
```

## Taille et position des champs

Appliquez [positions.bt](../examples/models/positions.bt) aux octets `42 07 34 12`. Dans **Variables…**, la copie du code vaut 66, le champ **valeur** commence à l’octet 2 et la structure **entete** occupe 4 octets. Ces résultats restent identiques si les quatre octets forment une sélection au milieu du fichier.

- `startof(entete.detail.valeur)` renvoie une position en octets depuis le début de la plage analysée. Une variable locale n’a pas d’adresse dans le document.
- `sizeof(entete)` mesure les octets déjà déclarés, y compris dans une structure de taille variable. Sur un type, par exemple `sizeof(unsigned short)`, le calcul exige une taille fixe déductible des déclarations. Une union simple occupe la taille de son plus grand membre.
- `exists(lignes[i])` teste une déclaration à l’indice demandé. Un indice au-delà du dernier élément donne zéro. Lire un membre différé conserve la page affichée. `function_exists(lireCode)` vérifie la présence d’une fonction du modèle ou d’une fonction intégrée disponible.
- `this` désigne la structure ou l’union en cours de lecture et vaut `NULL` à la racine. `parentof(this)` remonte à la structure englobante. Sur un champ de premier niveau, l’absence de parent déclenche une erreur. La fonction de l’exemple reçoit une référence en lecture seule à la structure du fichier.
- Les pointeurs C et les tableaux multidimensionnels directs sont refusés. Pour lire une matrice, déclarez par exemple `struct Ligne { ushort cellules[8]; }; Ligne lignes[4];` puis utilisez `lignes[1].cellules[2]`.

## Déclarations et paramètres

Appliquez [parametres.bt](../examples/models/parametres.bt) à `03 10 11 12 20 21 01` et ouvrez **Variables…**. Le bloc **premier** consomme trois octets. **suivant** emploie la longueur par défaut de deux octets. La structure locale **bilan** ne prend aucune place dans le fichier. Son compteur **bilan.total** vaut 6 après les trois appels à **ajouter**.

- Les déclarations `unsigned short a, b;`, `struct Point { int x, y; } debut, fin;` et `local int n = 1, m = n+1;` suivent l’ordre du source. Une structure ou une union peut être annoncée avant sa définition. La récursion est limitée en profondeur et doit s’arrêter en fonction des données.
- Une structure ou une union accepte jusqu’à seize paramètres entiers. Par exemple, `struct Bloc(int n=2) { ubyte valeurs[n]; };` se déclare avec `Bloc a(4);` ou `Bloc b;`. Dans le profil actuel, les arguments explicites et une taille différée ne peuvent pas être combinés sur la même déclaration.
- Les paramètres facultatifs se placent en dernier. Une référence comme `int &total` désigne une variable entière locale modifiable du même type, y compris un membre de structure locale. Une référence peut être transmise à une autre fonction. Les constantes, les expressions sans emplacement et les champs du document sont refusés comme références modifiables.
- `local Point p;` initialise ses membres entiers à zéro. Les structures locales peuvent contenir des structures simples imbriquées. Les tableaux locaux autres que les tableaux d’octets ou de caractères, les unions locales et les références à des structures locales entières restent hors du profil. Les [déclarations répétées](#structures-à-la-demande) et les [énumérations de drapeaux](#contrôles-de-champ) conservent leurs indices et leurs masques respectifs.

## Ordre et bourrage des bits

Appliquez [bits.bt](../examples/models/bits.bt) aux octets `D5 79 07`. Le modèle lit le mode **Alerte**, deux drapeaux et un compteur de 121. L’éditeur de drapeaux modifie les quatre bits de **options** qui chevauchent les deux premiers octets. L’inspecteur indique le sens de lecture et la présence de bourrage.

- Par défaut, `LittleEndian()` remplit les unités de droite à gauche et `BigEndian()` de gauche à droite. `BitfieldLeftToRight()` et `BitfieldRightToLeft()` choisissent le sens pour les déclarations suivantes. Un nouvel appel d’ordre des octets rétablit le sens associé.
- Avec bourrage, un changement de largeur du type ou le manque de place dans l’unité lance une nouvelle unité. `BitfieldDisablePadding()` passe en flux continu, y compris entre structures consécutives. `BitfieldEnablePadding()` rétablit les unités. Un changement de sens ou de mode commence à l’octet disponible suivant.
- `ubyte : 3;` saute trois bits. Une énumération peut être déclarée directement, par exemple `enum <ubyte> Etat { Off=0, On=2 } etat : 2;`. Un type d’énumération déjà déclaré s’utilise aussi avec une largeur explicite. Les masques de `edit=flags` doivent tenir dans les bits réservés.
- `BitfieldSetAutoCheckBox(false)` empêche l’ajout automatique de cases aux champs d’un seul bit déclarés ensuite. `BitfieldSetAutoCheckBox(true)` le rétablit et `BitfieldGetAutoCheckBox()` en lit l’état. Le réglage est propre à l’analyse en cours.

## Sections et fichiers virtuels

Appliquez [sections.hexpat](../examples/models/sections.hexpat) à un document ou à une sélection d’au moins seize octets. Dans **Structure**, ouvrez **Sections…**. Le modèle garde le paquet d’origine et assemble un aperçu qui commence par `HF01`. Le reste vient des douze derniers octets du paquet.

- **Section principale** affiche la plage de la cible. Ses adresses tiennent compte de la base du document. **Ouvrir la plage** en crée un instantané en lecture seule.
- **Sections calculées** présente les données construites par le modèle, chacune à partir de zéro. Le choix d’un champ rejoint sa page et repère ses octets. Chaque page contient jusqu’à 256 octets en hexadécimal et en ASCII.
- **Fichiers virtuels** permet de parcourir les dossiers et de retrouver la plage d’origine. Sélectionnez `export/donnees.bin` et choisissez **Ouvrir en mémoire**. L’onglet contient une copie indépendante et modifiable des douze octets. Son libellé ne fixe aucun chemin d’enregistrement. La même commande existe sur les sections calculées.
- La fonction `builtin::std::mem::create_section("nom")` renvoie un identifiant. Le numéro 0 désigne la plage principale, en lecture seule. `get_section_size`, `set_section_size`, `copy_to_section`, `copy_value_to_section` et `delete_section` utilisent le même préfixe. Les copies entre sections prennent des décalages relatifs à chacune. Une copie de valeur accepte une chaîne UTF-8 ou un champ déjà déclaré. Placez les champs avec `Type nom @ position in identifiant;` après avoir terminé les écritures de la section.
- `builtin::hex::core::add_virtual_file("dossier/fichier", champ)` conserve une copie du champ. Les chemins relatifs acceptent jusqu’à 16 composantes et 512 octets. Les chemins ambigus, les doublons et les collisions entre fichiers et dossiers sont refusés. Aucun accès au système de fichiers n’est effectué.
- Chaque analyse autorise jusqu’à 128 créations de sections et 512 fichiers virtuels. Une section ou un extrait occupe au plus 8 Mio. Le cumul des copies est limité à 64 Mio et les données conservées restent soumises au budget de mémoire du modèle. La modification de la cible invalide l’aperçu. Les onglets extraits conservent leurs données.

### Lire la mémoire et la sélection

Ouvrez [thermo.hfm](../examples/catalogue/thermo.hfm) et chargez [piste.hexpat](../examples/models/piste.hexpat). Revenez dans l’onglet **thermo.hfm**, sélectionnez ses cinq octets avec **Ctrl+A**, puis appuyez sur **F5**. Dans **Console**, la signature `HF` précède la mesure de 21,5 °C et la position de la sélection. Une sélection dans le texte du modèle ne change pas celle des données.

```sh
./target/release/hexaforge --pl run examples/models/piste.hexpat examples/catalogue/thermo.hfm --base 0x1000
```

Les appels suivants utilisent le préfixe `builtin::std::mem::`. Ils lisent la plage figée au lancement du modèle.

- `base_address([section])` et `size([section])` donnent la première adresse et la longueur en octets. Les lectures et les recherches utilisent **les adresses affichées**. Les placements `@ 0` et les copies entre sections gardent leurs décalages relatifs. Une section calculée commence à zéro.
- `read_unsigned(adresse, largeur, ordre[, section])` et `read_signed` lisent de 1 à 16 octets. Les ordres 0, 1 et 2 indiquent respectivement natif, grand-boutiste et petit-boutiste. `read_bits(adresse, décalage, largeur)` applique l’ordre du modèle. Le décalage va de 0 à 7 et la plage de bits doit tenir dans 16 octets. `current_bit_offset()` vaut zéro sur une frontière d’octet.
- `read_string(adresse, longueur[, section])` conserve les zéros inclus et exige un texte UTF-8 valide de 64 Kio au plus.
- `find_sequence_in_range(rang, début, fin, octet, …)` et `find_string_in_range(rang, début, fin, texte)` renvoient l’adresse du motif ou `-1`. Le rang commence à zéro et la fin est exclue. Dans `ababa`, le second `aba` commence au décalage 2. Les recherches procèdent par blocs de 64 Kio, acceptent un motif de 64 Kio au plus et partagent le budget de copies.

Dans `builtin::std::string`, `length(texte)`, `at(texte, indice)` et `substr(texte, début, longueur)` comptent des octets. L’indice `-1` désigne le dernier octet. La valeur absolue de l’indice doit rester inférieure à la longueur. Une sous-chaîne qui coupe un caractère provoque un diagnostic. `parse_int(texte, base)` accepte les bases de 2 à 36 et renvoie zéro si le texte ne représente pas un entier signé de 128 bits. Les variables locales `str` et `auto` permettent de réutiliser ces textes.

`builtin::hex::core::get_selection()` renvoie `u128(-1)` sans sélection dans la cible, notamment en ligne de commande. Pour une sélection, `zone >> 64` donne l’adresse du premier octet et `u64(zone)` donne la longueur. Seule la partie commune à la sélection et à la plage du modèle est visible.

### Vérification des fonctions Pattern

Les [103 fonctions du catalogue](imhex.md#pl) sont vérifiées par groupe sur des entrées locales. Le tableau indique les tests qui précisent leur comportement dans HexaForge. Les limites de taille, les formats acceptés et l’isolation des ressources sont décrits dans les sections suivantes.

| Groupe | Nombre | Tests |
|---|---:|---|
| `builtin::std` | 6 | [Environnement](../crates/models/tests/pattern_environment.rs) et [arguments variables](../crates/models/tests/pattern_flow.rs) |
| `std::core` | 16 | [Champs et présentation](../crates/models/tests/reflection.rs) |
| `std::file` et `hex::http` | 11 | [Fichiers virtuels et réponses préparées](../crates/models/tests/files.rs) et [ligne de commande](../crates/app/tests/terminal.rs) |
| `std::hash` | 4 | [CRC](../crates/models/tests/conversion.rs) |
| `std::math` et `std::random` | 28 | [Calculs et distributions](../crates/models/tests/math.rs) |
| `std::mem`, `std::string` et `hex::core` | 22 | [Lectures et chaînes](../crates/models/tests/memory.rs), [sections](../crates/models/tests/sections.rs) et [conversion en réel](../crates/models/tests/math.rs) |
| `std::time` | 5 | [Calendrier](../crates/models/tests/time.rs) |
| `hex::dec` | 10 | [Encodages et symboles](../crates/models/tests/conversion.rs) et [décompression](../crates/models/tests/compression.rs) |
| `hex::prv` | 1 | [Informations de la source](../crates/models/tests/decoders.rs) |

### Fichiers de travail et réponses web

Avec [rapport.hexpat](../examples/models/rapport.hexpat) et [thermo.hfm](../examples/catalogue/thermo.hfm), ouvrez **Sections → Fichiers virtuels → export → mesure.txt**. Les 27 octets contiennent deux lignes de texte. **Ouvrir en mémoire** crée un onglet modifiable. Utilisez **Enregistrer sous** pour en garder une copie sur disque.

```sh
./target/release/hexaforge --pl run examples/models/rapport.hexpat examples/catalogue/thermo.hfm --extract export/mesure.txt -o mesure.txt
```

Le groupe `builtin::std::file` travaille dans un espace privé à l’exécution du modèle. Un nom désigne un fichier virtuel. Aucun appel de ce groupe ne résout un chemin sur la machine. Une copie fournie en entrée et un fichier produit par `add_virtual_file` y sont accessibles. Les fichiers restants apparaissent dans le rapport. Une écriture, un redimensionnement ou une suppression ne modifie jamais la source.

- `create_directories(chemin)` crée les dossiers parents. Utilisez des noms relatifs et des barres obliques. `open(chemin, mode)` renvoie un identifiant. Le mode 1 ouvre en lecture, le mode 2 en lecture et écriture sur un fichier existant, le mode 3 crée ou vide le fichier virtuel.
- `read(id, taille)` lit jusqu’à 64 Kio depuis la position courante et s’arrête en fin de fichier. `write(id, valeur)` écrit les octets d’un champ, d’un texte ou d’une chaîne binaire. Les identifiants d’un même fichier partagent son contenu et gardent des positions indépendantes.
- `seek(id, position)` déplace la position depuis le début. `size(id)` renvoie la longueur en octets. `resize(id, taille)` coupe le contenu ou ajoute des zéros. Les écritures en mémoire sont immédiates. `flush(id)` vérifie que le fichier est ouvert. `close(id)` ferme un identifiant et `remove(id)` supprime la copie virtuelle accessible en écriture et ferme tous ses identifiants.
- Limites par exécution de 64 fichiers ouverts simultanément, 512 fichiers, 512 dossiers et 8 Mio par fichier. Les budgets de mémoire et de copies restent actifs. Un bloc `try` qui échoue rend aux fichiers leur contenu et leurs positions précédentes.

Les commandes **run** et **format** acceptent jusqu’à 64 ressources et 32 Mio cumulés. Les options suivantes prennent des arguments séparés.

| Option | Effet |
|---|---|
| `--file NOM CHEMIN` | Fournit une copie du fichier local sous le nom virtuel indiqué. |
| `--response URL CHEMIN` | Associe un fichier local à une URL HTTPS exacte pour rejouer une réponse hors ligne. |
| `--fetch URL` | Demande explicitement un téléchargement HTTPS direct de cette URL avant l’évaluation, sans redirection. Cette option ne modifie pas les préférences du bureau. |
| `--extract NOM` | Avec **run**, écrit les octets du fichier virtuel sur la sortie standard ou dans le nouveau fichier choisi par `-o`. Avec `-v`, les messages du modèle vont sur la sortie d’erreur. |

`builtin::hex::http::get(url)` lit uniquement la réponse préparée pour cette adresse, paramètres compris. Un second appel renvoie les mêmes données. Chaque réponse est limitée à 64 Kio. Une adresse non fournie déclenche une erreur. Les modèles lancés depuis le bureau ne disposent d’aucune réponse par défaut.

### Convertir et contrôler un message

Le modèle [cafe.hexpat](../examples/models/cafe.hexpat) traduit les cinq octets `FE 00 7F 81 FF` de [cafe.bin](../examples/models/cafe.bin) en « Café ». Il réencode le message dans une section, calcule le CRC-32 `611170CB` et décode un nom C++. Dans **Sections**, comparez **Message réencodé** avec les données d’origine.

- `builtin::hex::dec::decode(champ, encodage)` et `encode(texte, encodage)` acceptent un nom de l’éditeur tel que `UTF-8`, `UTF-16 LE`, `ASCII` ou `ISO-8859-1`, ou une table intégrée au modèle. Une entrée absente donne une erreur. Les valeurs d’une table utilisée en écriture doivent être distinctes et aucune ne doit être le préfixe d’une autre. Le texte doit rester identique après réencodage et décodage. En entrée comme en sortie, la limite est de 64 Kio.
- La chaîne binaire issue de `encode` conserve tous les octets. On peut la stocker dans `auto` ou `str`, en extraire une partie avec `substr`, la transmettre à une fonction ou la copier dans une section. La console rend ses octets sous la forme `\xFE\x00`. Pour retrouver le texte, appelez `decode` avec le même encodage.
- `builtin::hex::dec::demangle(symbole)` utilise le convertisseur C++ Itanium, MSVC, Rust et D de l’éditeur. Les noms non reconnus sont conservés. Le symbole peut occuper jusqu’à 4 096 octets.
- Les quatre fonctions `builtin::std::hash::crc8`, `crc16`, `crc32` et `crc64` prennent dans l’ordre les données, la valeur initiale, le polynôme normal sans bit de tête, le XOR final et les indicateurs de réflexion en entrée et en sortie. Un champ fournit ses octets bruts, même si sa présentation affiche une étiquette. Les textes fournissent leurs octets UTF-8. Les limites de copie des sections s’appliquent.

### Examiner et présenter les champs

Appliquez [thermometre.hexpat](../examples/models/thermometre.hexpat) à [thermo.hfm](../examples/catalogue/thermo.hfm). La ligne **Température · 21.5 °C** reprend le champ `capteur.dixiemes` au premier niveau. Les deux lignes désignent les mêmes octets `D7 00` et restent sélectionnables séparément. Le libellé inclut la mesure en degrés tandis que la colonne des valeurs affiche l’entier stocké, soit `215`.

Les appels suivants appartiennent à `builtin::std::core`.

- `member_count(champ)` donne le nombre de membres directs. `has_member(champ, nom)` recherche le nom déclaré, y compris `"[1]"` pour une entrée de tableau. `array_index()` fournit l’indice courant à partir de zéro, ou zéro en dehors d’un tableau. `is_valid_enum(champ)` vérifie que la valeur est déclarée dans son énumération.
- `has_attribute(champ, nom)` et `get_attribute_argument(champ, nom, indice)` lisent les attributs déclarés, y compris ceux hérités du type. Un attribut absent donne un texte vide à la lecture. Un indice hors limites sur un attribut présent provoque un diagnostic. `formatted_value(champ)` renvoie la valeur présentée dans la structure.
- `set_display_name(champ, texte)`, `set_pattern_comment(champ, texte)` et `set_pattern_color(champ, couleur)` agissent sur la présentation. Le chemin du champ et les octets restent identiques. Les trois octets de poids faible de la couleur correspondent au rouge, au vert puis au bleu. `set_pattern_palette_colors(couleur, …)` définit une suite cyclique. `reset_pattern_palette()` reprend la première couleur. Une couleur explicite est prioritaire.
- `set_endian(ordre)` règle les lectures suivantes. Les valeurs 0, 1 et 2 indiquent natif, grand-boutiste et petit-boutiste. `get_endian()` renvoie 1 ou 2. Un préfixe `be` ou `le` sur un champ reste prioritaire pour ce champ.
- `execute_function(nom, …)` appelle une fonction définie dans le modèle chargé. `insert_pattern(champ)` reprend un membre nommé d’un groupe déjà lu dans la portée courante, avec ses descendants et leurs positions. Les conflits de noms sont refusés. Cette opération ne déplace pas la position de lecture. En cas d’échec dans un bloc `try`, les insertions et les changements de présentation sont annulés avec les lectures du bloc.

### Convertir une date Unix

Le fichier [horodatage.bin](../examples/models/horodatage.bin) contient un entier signé de huit octets en petit-boutiste. Lancez [horodatage.hexpat](../examples/models/horodatage.hexpat) pour afficher le 29 février 2024 à 12 h 34 min 56 s UTC, son équivalent dans votre fuseau horaire et la valeur d’origine `1709210096`.

```sh
./target/release/hexaforge --pl run examples/models/horodatage.hexpat examples/models/horodatage.bin
```

Le groupe `builtin::std::time` comprend cinq fonctions.

- `epoch()` lit l’heure courante en secondes Unix entières. `to_utc(secondes)` et `to_local(secondes)` tronquent les fractions vers zéro. Le résultat est une date structurée sur 128 bits dans l’ordre des octets du modèle. Une valeur hors plage donne zéro.
- `format(masque, date)` produit une chaîne. Les directives courantes sont `%Y-%m-%d` pour le jour et `%H:%M:%S` pour l’heure. Les noms de jours et de mois sont en anglais. Un masque inconnu ou une date invalide donne `Invalid`. Le masque est limité à 1 Kio et le résultat à 64 Kio.
- `to_epoch(date)` interprète toujours la date en **heure locale**. Utilisez `to_epoch(to_local(secondes))` pour revenir au même instant. L’indicateur d’heure d’été distingue les deux occurrences d’une heure lors du passage à l’heure d’hiver. Une date invalide donne `-1`.

Les conversions utilisent le calendrier grégorien de Jiff, sans seconde intercalaire. Seules les dates valides sont acceptées. La structure encode dans l’ordre les secondes, minutes, heures, jour du mois, mois à partir de zéro, année depuis 1900 sur deux octets, jour de semaine à partir du dimanche, jour de l’année à partir de zéro sur deux octets et indicateur d’heure d’été. Les cinq octets restants valent zéro.

### Décompresser un bloc

Ouvrez [mesures.json.zlib](../examples/models/mesures.json.zlib) et appliquez [decompression.hexpat](../examples/models/decompression.hexpat) avec **F5**. Dans **Structure → Sections…**, choisissez **Relevé JSON**, puis le fichier virtuel **mesures.json**. **Ouvrir en mémoire** en crée un onglet indépendant. La console affiche 113 octets consommés, 135 octets produits et la troisième mesure, 550.

```cpp
padding bloc[builtin::std::mem::size()] @ 0;
auto id = builtin::std::mem::create_section("Relevé JSON");
auto lus = builtin::hex::dec::zlib_decompress(bloc, id, 15, 4096);
auto taille = builtin::std::mem::get_section_size(id);
padding donnees[taille] @ 0 in id;
builtin::hex::dec::Json<donnees> station @ 0 in id;
```

Le premier argument désigne un champ déjà lu et le deuxième une section calculée encore modifiable. Le dernier argument facultatif fixe le plafond de sortie en octets, ici 4 096. En son absence, le plafond est de 8 Mio par opération. Les budgets de mémoire et de durée du modèle s’appliquent aussi. Chaque fonction renvoie le nombre d’octets consommés dans la source. Pour les formats à flux, la lecture s’arrête à la fin du premier flux. Délimitez exactement le bloc pour LZF et LZ4 brut.

| Fonction de `builtin::hex::dec` | Arguments après le champ et la section |
|---|---|
| `zlib_decompress` | Fenêtre obligatoire, puis plafond facultatif. Pour zlib, utilisez 0 ou 9 à 15. Pour DEFLATE brut, utilisez −15 à −9. Pour gzip, utilisez 25 à 31. Pour détecter zlib ou gzip, utilisez 41 à 47. |
| `bzip_decompress` | Plafond facultatif pour un flux bzip2. |
| `lzma_decompress` | Plafond facultatif pour un flux XZ ou LZMA autonome. Le décodeur dispose de 32 Mio de mémoire de travail. |
| `zstd_decompress` | Plafond facultatif pour une trame Zstandard. La fenêtre est limitée à 8 Mio. |
| `lz4_decompress` | `true` pour une trame ou `false` pour un bloc brut, puis plafond facultatif. |
| `lzf_decompress`, `dcl_decompress` | Plafond facultatif pour LZF ou PKWARE DCL. |

Une décompression réussie remplace la section entière. En cas d’erreur, la section garde ses octets précédents. `try` et `catch` peuvent traiter un flux incorrect. Un dépassement de la limite de sortie ou une annulation interrompt le modèle. La section principale et les sections qui ont déjà des champs ou des fichiers virtuels restent protégées.

## Structures à la demande

L’exemple [pages.bt](../examples/models/pages.bt) interprète un en-tête de huit octets, puis des relevés de quatre octets. Dépliez **infos** et cliquez sur **Charger** pour inspecter les quatre premiers octets. Les deux déclarations de **code** entourent **lot** et restent accessibles séparément.

- Dépliez **releves**, choisissez **Charger** ou saisissez un numéro de page à partir de 1 et validez par **Entrée**. Les flèches changent de page. **Ici** rejoint la page contenant le curseur. Les indices du modèle commencent à 0. Le menu **Vue** propose 32, 128 ou 512 éléments par page.
- `<size=4>` sur une structure ou une union réserve sa plage sans lire ses membres. `<size=(n+2)>` calcule sa taille à partir de valeurs déjà disponibles. Le lecteur vérifie les bornes, puis la longueur réelle au chargement. Une expression qui utilise un membre différé provoque la lecture de son enregistrement. Une [fonction de taille](#présentation-et-placement) peut également lire les premiers octets de l’enregistrement.
- Un tableau Binary Template de taille fixe peut porter `<optimize=true>`. Le lecteur déduit le pas de types à disposition constante. Il active aussi la pagination pour les tableaux réguliers d’au moins 128 éléments dont la taille estimée atteint 8 192 champs. Il évite de déduire le pas d’une série variable à partir du premier élément. `<optimize=false>` demande une lecture séquentielle complète, adaptée aux tailles variables dans les limites du modèle.
- Les déclarations répétées d’un même bloc se lisent par indice, par exemple `code[0]` et `code[1]`. Le nom sans indice désigne la dernière occurrence. **Vue → Regrouper les déclarations répétées** permet de les rassembler ou de retrouver l’ordre des déclarations. Les adresses des autres champs restent inchangées.
- Chaque chargement réévalue en arrière-plan le code déjà accepté sur la même révision. Une structure différée ne peut pas modifier les variables de son contexte extérieur. Une erreur ou une annulation conserve la page précédente. Seules les pages chargées figurent dans les résultats, le filtre et les exports. La limite est de 128 fenêtres de données par analyse, dans les budgets de champs et de mémoire usuels. **F5** repart du début.

## Contrôles de champ

Ouvrez une cible contenant `01 05 80 38 9A FF 01 63 18 42 89 C0` et appliquez [controles.bt](../examples/models/controles.bt). Dans **Structure**, la couleur **accent** est orange et les droits **Lecture** et **Partage** sont actifs.

- Une case modifie un entier déclaré avec `<edit=check>` en écrivant 0 ou 1. Les champs d’un seul bit en bénéficient automatiquement. Les autres bits de l’octet restent intacts.
- **droits** ouvre la liste des masques d’une énumération `<edit=flags>`. Les valeurs doivent tenir dans le type de stockage et être positives ou nulles. La liste accepte jusqu’à 128 entrées. Le masque nul décrit l’état sans drapeau. Les bits inconnus, ici `0x8000`, sont conservés.
- Cliquez sur une couleur pour régler ses composantes. `<edit=color>` accepte trois ou quatre octets consécutifs dans l’ordre RVB ou RVBA. L’exemple montre comment décrire un autre ordre sur une structure avec `read=Str(...)` et `write=SScanf(...)`. Les conversions acceptent uniquement trois ou quatre paires hexadécimales `%02X` ou `%02x` précédées de `#`, avec la même liste de membres distincts en lecture et en écriture. Une conversion de lecture seule verrouille la couleur et ses composantes.
- **Appliquer** valide ensemble les changements de couleur ou de drapeaux. **Échap** ferme le sélecteur sans écrire. **Ctrl+Z** annule chaque validation en une fois. Relancez le modèle avec **F5** ou activez **Auto**.
- `<hidden=true>` masque un champ et ses descendants dans les résultats, y compris les exports. Le champ conserve sa position et peut servir aux calculs. `<hidden=false>` sur une déclaration réaffiche un type masqué. Dans ce profil, `<edit=none>` protège un champ et ses descendants dans le panneau. La grille conserve les droits du document.
- Les contrôles sont désactivés pendant l’enregistrement et en lecture seule. La modification d’une cible invalide les anciens résultats. Le modèle ne déclenche jamais une écriture à lui seul.

## Rendus de champ

Depuis la racine du projet, ouvrez le [fichier d’essai](../examples/models/rendus.bin) avec son [modèle](../examples/models/rendus.hexpat).

```sh
./target/release/hexaforge examples/models/rendus.bin --pattern examples/models/rendus.hexpat
```

Appuyez sur **F5**. Dans **Structure**, faites un clic droit sur chaque nom de champ ou choisissez **Rendu…** après l’avoir sélectionné.

1. Sur `charge`, choisissez **Jauge en pourcentage**. La valeur est de 72 %. Pour une valeur numérique finie hors de la plage de 0 à 100, seule la longueur de la barre est limitée.
2. Sur `teinte`, choisissez **Couleur RVB ou RVBA**. Le résultat est `#29B992FF`. Le rendu prend la couleur déclarée par le modèle, ou trois ou quatre octets dans l’ordre du fichier. Trois octets donnent une couleur opaque.
3. Sur `donnees`, choisissez **Bouton vers l’entropie** puis cliquez sur le bouton sous le champ. Vous pouvez déplacer la fenêtre sur un deuxième écran. Le calcul en arrière-plan découpe les 4 096 octets en 64 blocs de 64 octets. Avec **Octets par bloc** à zéro, la taille est automatique. Une taille trop petite est relevée pour respecter la limite de 32 768 blocs.
4. Cliquez sur la courbe pour sélectionner un bloc dans l’éditeur. **Voir dans la grille** ouvre sa première page. La grille lit jusqu’à 256 octets par page à partir du début du champ. **Sélectionner cette page** limite la sélection aux octets visibles de cette page.

La grille et l’entropie exigent une plage contiguë non vide. Les boutons ouvrent ces vues en lecture seule. **Retirer le rendu** enlève l’élément sous la valeur. Le choix reste associé au chemin du champ pendant la consultation des pages du même résultat. Il disparaît à la prochaine exécution du modèle ou modification du document.

### Séries numériques

Pour essayer les quatre vues, ouvrez [series.bin](../examples/models/series.bin) avec [series.hexpat](../examples/models/series.hexpat), puis appuyez sur **F5**.

```sh
./target/release/hexaforge examples/models/series.bin --pattern examples/models/series.hexpat
```

Dans **Structure**, ouvrez le menu du champ par un clic droit et choisissez **Séries numériques**.

| Champ | Vue | Vérification |
|---|---|---|
| `onde` | Courbe | Le point 192 vaut 23 200. Cliquez sur ce sommet pour sélectionner ses deux octets. |
| `onde` | Tableau | La ligne 192 indique l’adresse `0x184` et les octets `5A A0`. Cliquer sur une ligne sélectionne son échantillon. |
| `points` | Nuage de points | Les coordonnées sont entrelacées dans l’ordre X, Y. Le point de droite (16 000, 0) sélectionne les quatre octets à partir de `0x204`. |
| `impulsions` | Signal numérique | Passez du bit 0 au bit 1. Le second alterne entre quatre valeurs basses et quatre valeurs hautes. |

L’interprétation porte sur les octets contigus du champ. Les tableaux numériques proposent le type et l’ordre des octets du modèle, même avant le chargement d’un tableau différé. Pour un champ sans type numérique reconnu, la vue propose `UInt8`. Vous pouvez choisir des entiers signés ou non de 8, 16, 24, 32, 48 ou 64 bits, ou des flottants de 16, 32 ou 64 bits. **LE** et **BE** indiquent l’ordre des octets. Le signal lit un bit par entier, à partir du bit 0 de poids faible.

Les indices commencent à zéro. Une page contient 64, 256, 1 024 ou 4 096 valeurs, ou autant de paires pour le nuage. Les axes s’adaptent à chaque page. Un échantillon incomplet, une coordonnée manquante ou un type incompatible donne une explication. Une valeur infinie ou indéfinie bloque le tracé de sa page et reste consultable dans le tableau.

### Images, audio et horodatages

L’exemple [medias.bin](../examples/models/medias.bin) comprend quatre champs décrits par [medias.bt](../examples/models/medias.bt).

```sh
./target/release/hexaforge examples/models/medias.bin --pattern examples/models/medias.bt
```

Appuyez sur **F5**, faites un clic droit sur le champ dans **Structure** et ouvrez **Image, audio, date et GPS**.

- **date_ms**. Dans **Horodatage**, choisissez **LE**. La ligne Unix en millisecondes donne `2023-11-14 22:13:20.125 UTC`. Les champs de deux octets proposent les dates et heures DOS, ceux de quatre octets les secondes Unix signées ou non et la date FAT combinée. Sur huit octets, les lignes comparent les secondes, millisecondes, microsecondes et nanosecondes Unix, FILETIME et OLE. Le fichier ne précise pas le fuseau des dates DOS et OLE.
- **logo_png**. Cliquez sur **Décoder l’image** pour afficher le logo de 64 × 64 pixels. La vue accepte PNG, JPEG, GIF, WebP et BMP. Elle affiche la première image d’un fichier animé. Utilisez **Ajuster** ou un zoom de 25 à 1 600 %.
- **palette_rgb**. Dans **Bitmap brut**, vérifiez les dimensions 16 × 16 et le format RGB, puis décodez. Le coin supérieur gauche a pour coordonnées (0, 0). Le pixel (3, 9) sélectionne les trois octets `33 99 AA` à partir de `0x4F1`. Les formats L8, RGB, BGR, RGBA et BGRA utilisent des composantes de huit bits et des lignes jointives. **De bas en haut** inverse l’ordre des lignes. La taille calculée doit correspondre exactement au champ.
- **silence**. Dans **Audio PCM**, choisissez Int16, **LE**, **Mono** et 44 100 Hz, puis **Écouter**. Les 44 100 trames correspondent à une seconde de silence. **Sélectionner l’extrait** montre la plage concernée dans l’éditeur.

Les images sont limitées à 16 Mio pour le champ, 4 096 pixels par côté et 4 194 304 pixels en tout. Le calcul se fait en arrière-plan. Un pixel d’une image compressée ne correspond généralement pas à une plage individuelle du fichier. Seul un bitmap brut permet de sélectionner ses octets par clic.

L’audio attend des échantillons PCM bruts sans en-tête, mono ou stéréo entrelacée, de 1 000 à 192 000 Hz. Les types acceptés sont UInt8, Int8, Int16, Int24, Int32 et Float32. **Première trame** compte depuis zéro. Une écoute est limitée à 30 secondes et deux millions de trames. Le volume initial est de 10 %. Des données arbitraires peuvent produire un bruit fort. Vérifiez le format et commencez à faible volume. **Annuler**, un changement de vue ou d’onglet et la fermeture de la fenêtre interrompent la lecture.

### Maillage 3D

L’exemple fournit un [maillage coloré](../examples/models/maillage.bin), sa [description binaire](../examples/models/maillage.bt) et le [générateur Rust](../crates/app/examples/maillage.rs). Les tableaux sont différés. Il est inutile de développer les milliers de lignes dans Structure pour les visualiser.

```sh
./target/release/hexaforge examples/models/maillage.bin --pattern examples/models/maillage.bt
```

1. Appuyez sur **F5**, faites un clic droit sur **positions** puis choisissez **Maillage 3D**. Le champ courant fournit les sommets.
2. Vérifiez les tableaux proposés et cliquez sur **Afficher le maillage**. L’exemple contient 3 045 sommets et 5 760 triangles. **Tableaux du modèle** permet de modifier les associations.
3. Faites glisser la surface pour la tourner. Réglez le zoom, les arêtes et la texture. **Éclairage** affiche l’azimut, la hauteur de la lumière et la part de lumière ambiante.
4. Cliquez sur un triangle visible. Un repère suit sa face lors des rotations tant qu’elle reste visible. L’éditeur sélectionne ses trois indices ou, sans indices, ses trois sommets. Dans l’exemple, le triangle 4 081 correspond aux six octets de `0xEE66` à `0xEE6B` et aux indices 2 163, 2 143 et 2 164.

| Tableau | Format attendu |
|---|---|
| Positions | De 3 à 65 536 triplets XYZ en Float32. |
| Indices | Triplets UInt8, UInt16 ou UInt32 à partir de zéro, jusqu’à 100 000 triangles. Sans tableau, chaque groupe de trois sommets forme une face. |
| Normales | Un triplet XYZ Float32 non nul par sommet. À défaut, la normale est calculée par face. |
| Couleurs | Une couleur RGB ou RGBA par sommet, huit bits par composante. |
| Coordonnées UV | Deux Float32 par sommet. L’origine est en haut à gauche. Les valeurs sont limitées aux bords de la texture lors du rendu. |
| Texture | Image encodée avec les mêmes limites que la vue image. Nécessite les coordonnées UV. |

Chaque tableau occupe une plage contiguë. L’ordre des octets est celui de chaque champ. La liste propose les 512 premiers champs voisins admissibles du même groupe. Les associations automatiques dépendent des noms de ces champs. Seules les positions sont obligatoires. Les valeurs non finies, les tailles incompatibles et les indices hors limites sont signalés avant le rendu.

La projection est orthographique. Le calcul conserve la surface visible la plus proche pour chaque pixel. Les surfaces transparentes superposées ne sont pas composées en profondeur. Le rendu est limité à 1 200 pixels par côté. En cas de recouvrement excessif, réduisez le zoom ou la fenêtre.

### Coordonnées géographiques

Ouvrez [coordonnees.bin](../examples/models/coordonnees.bin) avec [coordonnees.bt](../examples/models/coordonnees.bt). Ces trois points sont des exemples numériques.

```sh
./target/release/hexaforge examples/models/coordonnees.bin --pattern examples/models/coordonnees.bt
```

Appuyez sur **F5**, faites un clic droit sur **gps**, puis choisissez **Image, audio, date et GPS → Coordonnées**. Le second point indique 45,5° nord et 73,25° ouest. **Sélectionner la paire** retrouve les 16 octets de `0x14` à `0x23`. **Copier les coordonnées** copie la latitude et la longitude en degrés décimaux.

Chaque paire comporte deux valeurs consécutives du même type. Vous pouvez choisir Float32, Float64, Int32 en millionièmes de degré ou Int32 en dix-millionièmes de degré. Vérifiez l’ordre des octets et l’ordre des deux axes. Les latitudes vont de −90 à 90°, les longitudes de −180 à 180°. La grille des coordonnées, les degrés décimaux et la conversion en degrés, minutes et secondes fonctionnent hors ligne.

La recherche est désactivée par défaut. Si vous avez activé les [services en ligne](../README.md#services-en-ligne), **Rechercher l’adresse en ligne…** affiche la paire à transmettre. Vérifiez que vous pouvez la partager. **Ouvrir Google Maps** confie au navigateur une [recherche par coordonnées](https://developers.google.com/maps/documentation/urls/get-started#search) arrondies à sept décimales. Le lien ne contient ni le chemin du fichier ni les autres points. Le navigateur applique ses propres paramètres de connexion et d’historique. La disponibilité d’une adresse dépend du lieu. Changer de point ou fermer la vue annule une confirmation en attente.

## Variables du modèle

Après **F5**, choisissez **Variables…** dans l’inspecteur Structure de la cible. La fenêtre regroupe les champs du document, les constantes, les paramètres de fonctions et les variables locales. Une variable locale n’occupe aucun octet du document. La table montre sa dernière valeur calculée par déclaration et par chemin, y compris à la sortie d’une boucle. Pour les appels répétés d’une même fonction, la dernière valeur observée remplace la précédente. Le débogueur permet de suivre le détail des étapes.

- **Locales** et **Champs** filtrent les lignes. Le champ de recherche accepte un nom, un chemin, un type ou la valeur affichée.
- **Colonnes** masque ou rétablit les colonnes facultatives. La liste de formats change les valeurs entières entre l’affichage du modèle, le décimal, l’hexadécimal, le binaire et l’octal. Les valeurs négatives gardent leur signe.
- Cliquez sur un champ pour sélectionner ses octets. **Déclaration** et **Définition du type** rejoignent la ligne de code correspondante, y compris dans une source incluse précédemment autorisée. Un type intégré n’a pas de définition dans le modèle.
- **Suivre cette adresse** tient compte de la base affichée. **Aller à ce secteur** multiplie la valeur par la taille de secteur du document. Les destinations négatives, hors limites ou situées dans un trou ne sont pas proposées.
- **Détacher** ouvre une fenêtre indépendante qui reste liée à la cible pendant la consultation du code. **Rattacher** la replace dans la fenêtre principale.

## Déboguer un modèle

Ouvrez une cible puis le modèle à examiner. La flèche de la barre de texte exécute le modèle de cet onglet. Le bouton du débogueur ou **Ctrl+F5** ouvre le même modèle en pause avant sa première instruction exécutable. Le débogage désactive la réévaluation automatique.

- Cliquez entre la flèche de repli et le numéro de ligne pour poser ou enlever un point rouge. **Maj+F9** agit sur la ligne courante. Un arrêt ne se produit que si le lecteur passe par une instruction de cette ligne. Les lignes vides et les commentaires ne déclenchent rien.
- **Alt+F5** reprend jusqu’au prochain point ou jusqu’à la fin. Le bouton de pause interrompt le lecteur à la prochaine instruction. **Maj+F5** ou la fermeture du débogueur interrompt le calcul et abandonne les résultats en attente.
- **F8** entre dans un appel. **F10** avance sans entrer. **Maj+F10** sort de l’appel ou de la structure. Placez le curseur sur une autre instruction puis utilisez **Alt+F10** pour la rejoindre lors de l’exécution. Les points d’arrêt restent prioritaires.
- Le fond jaune marque la prochaine instruction. Cliquez sur un appel dans la pile pour rejoindre sa ligne. Survolez un identifiant dans le modèle pour lire sa valeur en décimal et en hexadécimal. La portée globale et les blocs locaux sont séparés. Si un nom apparaît dans plusieurs portées, l’infobulle et les calculs utilisent la déclaration la plus proche. La pause conserve jusqu’à 512 variables, 512 champs et 512 constantes entières. Une instruction incluse renvoie à la ligne de la directive du fichier principal.
- Dans **Évaluation rapide**, saisissez par exemple `nombre * 2`. **Surveiller** ou **Entrée** conserve l’expression jusqu’à la fin du débogage et recalcule sa valeur à chaque arrêt. Vous pouvez l’ajouter avant que le champ soit lu. Cliquez sur son nom pour la reprendre ou sur **×** pour la retirer. La limite est de 16 expressions de 256 caractères chacune.
- L’évaluation utilise les entiers de la pause, les opérateurs du modèle, les indices et les positions relatives à la plage analysée (`FTell()` et `FileSize()` en 010, `$` en Pattern). Elle ne lance aucune fonction du modèle, ne charge aucun champ différé et ne modifie aucun octet. Un nom hors de portée devient indisponible jusqu’à un arrêt où il est à nouveau visible.
- La fenêtre du débogueur se déplace sur un autre écran. Les raccourcis de pas à pas y fonctionnent également quand le champ d’évaluation a le focus.
- Les points posés sur un modèle enregistré conservent le chemin du fichier et les numéros de ligne en clair dans `model-breakpoints.json`. Ils restent attachés aux numéros de ligne après modification du texte. Retirez le dernier point pour supprimer cette entrée. Les points d’un onglet sans chemin restent en mémoire.

Pour un essai, créez un document contenant `03 01 12 00 34 12 01 24` et ouvrez [mesures.bt](../examples/models/mesures.bt). Posez un point ligne 20, puis utilisez **Ctrl+F5**, **Alt+F5** et **F8**. Dans `borner`, les arguments valent 3 et 32. **Maj+F10** revient à la boucle. Reprenez pour afficher les trois mesures dans l’arbre. Une modification de la cible ou du modèle invalide la session. Le temps d’attente en pause ne compte pas dans le budget d’exécution.

Pour examiner une lecture différée, ouvrez [debogage.bt](../examples/models/debogage.bt) sur les octets `03 02`. Posez un point ligne 8, dans la structure, et un autre ligne 3, dans la fonction de coloration. La lecture de `paire.valeur` déclenche le premier arrêt. Le second permet d’examiner l’argument de `teinte`. Avec `03 00`, la division par zéro suspend le calcul dans `quotient`, même sans point d’arrêt. Les arguments et la pile restent consultables. **Terminer et afficher le diagnostic** transmet l’erreur à la sortie du modèle. La fermeture du débogueur abandonne le calcul.

## Dépôt local

L’icône du tiroir ouvre le dossier `models` de la configuration, ou un dossier choisi pour la session. **Ajouter une copie** y enregistre le texte UTF-8 courant, y compris les modifications non enregistrées de l’onglet. Choisissez un nom de fichier simple avec une extension `.bt`, `.hexpat` ou `.pat`. Un nom existant est refusé. Les fichiers inclus sont à gérer séparément. Filtrez les modèles par nom et cliquez pour en ouvrir un sans exécution automatique. Cette liste locale accepte jusqu’à 4 096 fichiers.

## Préprocesseur 010

Appliquez [conditions.bt](../examples/models/conditions.bt) à `02 10 20 7F`. La constante `DEUX_OCTETS` active la déclaration de deux valeurs et d’un octet final. Le modèle ignore la demande de lecture de `ancien.bt` dans l’autre branche. Ouvrez **Console** pour lire l’avertissement de la ligne 12.

- Placez les directives en début de ligne, après les espaces éventuels. `#define NOM texte` remplace les identifiants entiers en dehors des commentaires, chaînes et caractères. Une définition vide sert de drapeau. Une barre oblique inverse finale prolonge la définition sur la ligne suivante. `#undef NOM` la retire. Les macros à paramètres ne font pas partie de ce dialecte.
- `#ifdef`, `#ifndef`, `#else` et `#endif` sélectionnent les branches actives. Les définitions sont partagées entre le modèle et les [fichiers inclus](#accès-aux-fichiers-inclus). Les conditions doivent se fermer dans le même fichier. L’export du projet vérifie uniquement les inclusions actives sur cette plateforme.
- Le profil de compatibilité définit `_010EDITOR`, le symbole de la plateforme parmi `_010_WIN`, `_010_MAC` et `_010_LINUX`, ainsi que `_010_64BIT` pour une application 64 bits. `_010_SCRIPT` est réservé au prétraitement des scripts et reste absent des modèles.
- `#warning "message"` ajoute un avertissement à la console. `#error "message"` arrête l’analyse. Les diagnostics conservent le nom et la ligne de la source incluse. Le bouton **Ligne** retrouve la déclaration en erreur.
- Entre `#link "nom"` et `#endlink`, les prototypes sans corps comme `int mesure(int n);` sont enregistrés avec leur bibliothèque, leur type de retour et leurs arguments. Le modèle ne peut charger aucune bibliothèque. `function_exists(mesure)` renvoie zéro pour un prototype sans liaison reconnue. Un appel à ce prototype entraîne une erreur à la ligne correspondante. Deux [fonctions Zstandard](#appels-natifs) sont disponibles sur autorisation. [L’inspection statique](010-editor.md#fonctions-natives) décrit également les références, les tableaux et les contraintes de plateforme.
- Le texte développé est limité à 1 Mio, les constantes à 4 096 et leur expansion à 32 niveaux. Le lecteur accepte jusqu’à 64 conditions imbriquées et 40 avertissements par exécution. Il interrompt les substitutions cycliques ou trop nombreuses.

## Accès aux fichiers inclus

Un modèle déjà enregistré peut utiliser `#include "types.bt"` ou `#include <types/entete.hexpat>` sur une ligne séparée. Le chemin part du dossier du fichier qui contient la directive. Si le fichier manque, HexaForge cherche sous la racine du modèle principal, puis dans les dossiers d’inclusions choisis dans **Outils → Paramètres généraux → Dossiers et services**, dans l’ordre affiché. Une inclusion imbriquée privilégie la racine qui a fourni sa source. Un refus ou une erreur de lecture arrête la recherche. Les chemins absolus, la remontée avec `..` et les liens symboliques dans le chemin inclus sont refusés. Les sources doivent être en UTF-8. La limite cumulée est de 1 Mio, avec 32 inclusions actives au maximum et jusqu’à 12 niveaux d’imbrication.

Lancez l’évaluation avec **F5**. Avant la lecture sur disque, le dialogue indique le modèle, la ligne et le chemin demandé. **Échap** ou **Refuser** arrête le traitement. Par défaut, **Autoriser cette lecture** charge seulement ce fichier pour cette évaluation. La case **Mémoriser** permet de conserver la décision. Un changement de modèle ou de cible invalide une demande en attente. L’analyse automatique s’arrête si elle rencontre une inclusion.

La restauration d’un projet ou d’une session interrompt l’évaluation automatique. Les modèles associés restent à vérifier et à lancer à la main. Une restauration ne déclenche aucun des accès décrits ci-dessous.

## Autorisations des modèles

En lançant un modèle avec **F5**, vous pouvez **Refuser** ou **Autoriser** l’opération proposée. La décision vaut pour l’exécution en cours. Cochez **Mémoriser** pour l’appliquer aussi aux prochaines exécutions manuelles. **Échap** ou la fermeture de la fenêtre annule la demande sans enregistrer le choix.

**Modèles → Réglages → Autorisations des modèles…** sépare les lectures d’inclusions, les écritures dans un autre onglet et les appels natifs. Un refus global l’emporte sur toutes les décisions individuelles de sa catégorie. La désactivation de ce refus rétablit les règles enregistrées. Pour revenir à une demande systématique, choisissez **Demander**, **Révoquer** ou **Tout révoquer**, puis **Appliquer**. **Annuler** conserve les réglages précédents.

Chaque règle associe le chemin du modèle, l’empreinte SHA-256 de son texte et des dépendances déjà résolues, le type d’opération et sa destination exacte. Un changement du code demande un nouvel accord. Une autorisation de lecture couvre le chemin indiqué, y compris si le contenu de ce fichier change. Son nouveau texte intervient ensuite dans l’empreinte des demandes suivantes. Les données analysées peuvent changer entre deux exécutions. Vérifiez donc le code avant de mémoriser une écriture. Si le modèle ou le document de destination n’a pas de chemin, la décision reste ponctuelle.

Le profil conserve les chemins en clair dans `model-permissions.json`, dans la limite de 512 décisions et de 1 Mio. Un profil illisible bloque ces opérations. Un autre exemplaire d’HexaForge relit les règles à la prochaine demande. Les évaluations automatiques, les scripts, les traitements par lots et le chargement de pages de tableaux ne réutilisent pas ces autorisations. L’option `-I` de `--pl` reste indépendante.

### Écrire dans un autre onglet

Depuis la racine du dépôt, lancez une nouvelle instance avec un premier fichier vide. Sous Linux, la commande suivante prépare un journal temporaire.

```sh
journal=$(mktemp --suffix=.txt)
target/release/hexaforge --text "$journal" --hex examples/catalogue/thermo.hfm --pattern examples/models/journal.bt
```

Appuyez sur **F5**. Le modèle [journal.bt](../examples/models/journal.bt) lit les cinq octets de [thermo.hfm](../examples/catalogue/thermo.hfm). Les deux appels à `FPrintf(0, format, ...)` proposent ensemble la ligne « Capteur v1 · 21.5 °C » dans l’onglet 0. Le premier numéro est zéro. Une évaluation peut proposer une seule destination et 64 Kio de texte UTF-8 au total.

Le dialogue affiche la destination, le décalage, le changement de taille et le texte. **Autoriser cette écriture** remplace les octets à partir du curseur et peut prolonger le document si ses droits le permettent. L’opération n’est appliquée qu’après réussite du modèle. L’éditeur annule la demande si la destination a changé de position, de contenu ou de curseur, a été fermée ou est devenue protégée. Revenez dans le journal pour vérifier le résultat. **Ctrl+Z** annule l’ensemble en une fois. Le fichier sur disque ne change qu’après un enregistrement explicite.

### Appels natifs

Appliquez [bibliotheque.bt](../examples/models/bibliotheque.bt) à **thermo.hfm** avec une version 64 bits. La première fonction appelée demande l’accès à la bibliothèque `zstd`. Après autorisation, **Console** affiche sa version numérique, la taille du document et la borne maximale calculée pour une compression de ces cinq octets.

Le moteur reconnaît uniquement `#link "zstd"` et les signatures `uint ZSTD_versionNumber(void)` et `uint64 ZSTD_compressBound(uint64 taille)` sur 64 bits. Sur 32 bits, les deux `uint64` de cette dernière signature deviennent des `uint`. Ces deux fonctions sont déjà liées à HexaForge. Le modèle ne peut choisir ni chemin de bibliothèque ni symbole arbitraire. Déclarer le prototype ou tester sa disponibilité avec `function_exists` ne provoque aucun appel. Une signature incompatible reste indisponible. [L’inspection en ligne de commande](010-editor.md#fonctions-natives) reste purement descriptive.

## Profil de coloration

Utilisez **Arbre → Charger un modèle** sur le texte à colorer. Le [modèle de journal](../examples/syntax/journal.bt) montre la signature et la boucle reconnues pour `HighlightLineRealtime`. Le profil accepte les déclarations de styles et de listes avant la fonction, puis les applications directes et une boucle `while (pos < count)` qui avance après chaque correspondance ou incrémente `pos`.

- `HighlightFindStyle` résout notamment `keyword`, `type`, `string`, `comment`, `number`, `function` et `error`. Pour un style personnalisé, indiquez des couleurs de repli au format `0xBBGGRR`. La valeur `-1` laisse la couleur précédente.
- `HighlightApplyStyle` et `HighlightApplyColor` acceptent un début numérique et une longueur numérique ou `count`. Une condition `if (line == 0)` permet de viser la première ligne.
- `HighlightBuildKeywordList` et `HighlightCheckKeywordRule` acceptent les mots littéraux, `HIGHLIGHT_WHOLEWORD` et `HIGHLIGHT_IGNORECASE`. Les contrôles de commentaire et de chaîne utilisent `HighlightCheckCommentRule` et `HighlightCheckSingleLineRule`. L’option `HIGHLIGHT_CSTRING` respecte les guillemets échappés. `HighlightCheckMultiLineRule` conserve le bloc actif d’une ligne à la suivante avec un état de départ nul.
- Le lecteur refuse les expressions régulières de coloration, les inclusions, les appels externes et les autres instructions hors de ce profil. Les erreurs de lecture du modèle donnent la ligne en cause. Le modèle UTF-8 est limité à 64 Kio, la cible à 1 Mio et le résultat à 100 000 plages. Les règles suivent les révisions de la vue pendant la session.

## Profil Binary Template

Un fichier UTF-8 d’extension `.bt` utilise le profil inspiré des [types et énumérations](https://www.sweetscape.com/010editor/manual/DataTypes.htm) et des [champs de bits](https://www.sweetscape.com/010editor/manual/Bitfields.htm) de 010 Editor.

```c
LittleEndian();
typedef struct {
    ushort nombre;
    ushort actif : 1;
    ushort reserve : 15;
} Bloc;
Bloc entete;
int valeurs[entete.nombre];
```

| État | Constructions et exemple |
|---|---|
| Pris en charge | Lecture séquentielle, `BigEndian();`, `LittleEndian();`, `FSeek(16);`, `FTell()` et `FileSize()` dans les expressions. Entiers `byte`, `ubyte`, `short`, `ushort`, `int`, `uint`, `int64`, `uint64` et alias usuels. Flottants `hfloat`, `float`, `double`. |
| Pris en charge | `typedef ushort Mot;`, structures, unions, `typedef enum <ubyte> { Non, Oui } Choix;`, tableaux à une dimension, `char texte[8];`, `string titre;` terminé par zéro. |
| Pris en charge | [Préprocesseur 010](#préprocesseur-010), constantes, branches conditionnelles, inclusions, avertissements, erreurs et déclarations externes. |
| Pris en charge | [Chaînes, dates et instructions](#chaînes-dates-et-instructions), UTF-16, caractères échappés, dates DOS, Unix et Windows, GUID et champs `Opcode` x86 et ARM. |
| Pris en charge | [Taille et position des champs](#taille-et-position-des-champs), `sizeof`, `startof`, `exists`, `function_exists`, `this` et `parentof`. |
| Pris en charge | [Paramètres et déclarations](#déclarations-et-paramètres), valeurs par défaut entières, références à des entiers locaux et structures paramétrées, locales ou récursives. |
| Pris en charge | [Champs de bits](#ordre-et-bourrage-des-bits) de 1 à 64 bits, sens de lecture, bourrage facultatif, bits anonymes, énumérations et cases automatiques. |
| Partiel | [Structures à la demande](#structures-à-la-demande), tableaux réguliers paginés, tableaux de taille variable et déclarations répétées. |
| Pris en charge | [Présentation et placement](#présentation-et-placement), expressions en ligne, styles, [contrôles de champ](#contrôles-de-champ), lecture personnalisée et conversion d’écriture sur entiers. |
| Refusé | Appels système, chargement de bibliothèques externes, conversions hors du profil décrit et écritures directes pendant l’analyse. |

## Profil Pattern Language

Les fichiers UTF-8 `.hexpat` et `.pat` utilisent le profil inspiré des [types du Pattern Language](https://docs.werwolv.net/pattern-language/core-language/data-types).

```cpp
#pragma endian little
bitfield Flags { valide : 1; valeur : 7; };
struct Bloc { u16 nombre; Flags etat; };
Bloc entete @ 0x00;
be s32 valeurs[entete.nombre] @ $;
```

| État | Constructions et exemple |
|---|---|
| Pris en charge | `#pragma endian big`, `little` ou `native`, `le`, `be`, placement global explicite avec `@ 0x10` ou `@ $` pour poursuivre à la position courante. `u8`, `s8` et largeurs 16, 24, 32, 48, 64, 96 et 128. `float16`, `float`, `double`, `char`. |
| Pris en charge | `using Mot = u16;`, structures, unions, `enum Mode : u8 { A, B };`, tableaux à une dimension, `char nom[] @ 0;` terminé par zéro, `padding[4];` dans une structure. |
| Partiel | [Sections et fichiers virtuels](#sections-et-fichiers-virtuels) avec les fonctions qualifiées de mémoire et de création de fichiers du modèle. |
| Partiel | `bitfield F { signed n : 3; reste : 5; };` accepte les champs nommés de 1 à 64 bits, sans imbrication. Les groupes sont arrondis à l’octet. Le profil accepte `bitfield_order` sur le type et `hidden`, `name`, `comment`, `color` sur les déclarations de champs. Les plages de valeurs dans une énumération restent hors du profil. |
| Refusé | `u8 v[while(true)] @ 0;`, import d’un modèle comme type avec `import * from` et appels externes. |

### Pointeurs typés et grands entiers

Ouvrez [pointeurs.bin](../examples/models/pointeurs.bin), associez [pointeurs.hexpat](../examples/models/pointeurs.hexpat), puis appuyez sur **F5**. Dans **Structure**, utilisez **+** pour déplier l’arbre. La ligne **Station** sélectionne les deux octets de l’adresse, `00 08`. Son enfant **\*station** sélectionne les seize octets situés à l’offset 8. Le champ **nombre** se trouve juste après l’adresse, à l’offset 2. Dépliez **mesures** pour retrouver −37, 12 et 105.

```cpp
Station *station : be u16 @ 0;
u8 nombre @ $;
s16 *mesures[nombre] : le u16 @ $;
```

Le type placé après les deux-points décrit l’adresse entière sur 8, 16, 24, 32, 48 ou 64 bits. L’ordre des octets de l’adresse est indépendant de celui de la cible. Les offsets partent du début de la sélection, du document ou de la section calculée. Pour ajouter une base à un décalage signé, utilisez par exemple `fn base(s8 delta) { return 32; };` puis `u8 *p : s8 @ 32 [[pointer_base("base")]];`. La fonction reçoit la valeur lue. La somme doit rester dans la plage analysée. Une lecture hors limites peut être interceptée par `try/catch`.

Les expressions accèdent directement à `station.identifiant` et à `mesures[1]`. Le JSON compact exporte la cible. Avec `--metadata`, l’adresse a son propre chemin, par exemple `station.$adresse`. Les champs `s96`, `u96`, `s128` et `u128` sont en lecture seule. La console et les exports conservent les chiffres exacts, y compris au-delà de la capacité de `i128`. Les grands nombres qui dépassent la plage entière du sérialiseur JSON sont écrits sous forme de chaînes décimales. L’arithmétique et les paramètres numériques restent limités à `i128`.

### Modules et types paramétrés

Le même fichier se lit avec [modules.hexpat](../examples/models/modules.hexpat) et [modules/station.pat](../examples/models/modules/station.pat). Dans l’éditeur, vérifiez le chemin de la dépendance dans la fenêtre **Autorisation de lecture**. Par défaut, la décision vaut pour cette évaluation. Dans le terminal, utilisez depuis la racine du dépôt

```sh
target/release/hexaforge --pl run examples/models/modules.hexpat examples/models/pointeurs.bin -I examples/models
```

`import modules.station as Meteo;` cherche `modules/station.pat`. On peut aussi écrire `import "modules/station.pat" as Meteo;`. Sans `as`, les déclarations restent dans l’espace courant. Placez une seule instruction d’import par ligne. Les chemins imbriqués partent du dossier du module demandeur. Les chemins absolus, les remontées par `..`, les liens symboliques et les cycles sont refusés. Les limites sont de 32 inclusions ou imports et de 12 niveaux. Une même source importée deux fois sous le même alias est traitée une seule fois.

```cpp
namespace Meteo {
    struct Serie<T, auto N> { T valeurs[N]; };
    using Paire<T> = Serie<T, 2>;
}
Meteo::Serie<s16, 3> releve @ 24;
```

Les noms peuvent être imbriqués et qualifiés, y compris pour les fonctions et les constantes d’énumération. Déclarez les types paramétrés avant emploi. Les structures, unions et alias acceptent jusqu’à 16 paramètres de type ou entiers constants non négatifs désignés par `auto`. Les types peuvent s’imbriquer sur 12 niveaux, dans la limite de 256 spécialisations et 32 768 jetons développés. `sizeof(releve)` et `sizeof(Meteo::Serie<s16, 3>)` donnent chacun 6. Les types à taille variable exigent un champ déjà lu.

### Données structurées et chaînes encodées

Appliquez [mesures-json.hexpat](../examples/models/mesures-json.hexpat) à [mesures.json](../examples/models/mesures.json). On peut aussi isoler un document incorporé à un fichier plus grand en changeant la taille et la position du bloc.

```cpp
padding brut[builtin::std::mem::size()] @ 0 [[hidden]];
builtin::hex::dec::Json<brut> station @ 0 [[name("Relevé de la station"), color("72D3B7")]];
builtin::std::print("{} · {}", station.capteur, station.mesures[2]);
```

Le premier champ délimite les octets à lire. Le second place la vue décodée. Donnez-leur la même position pour sélectionner les octets correspondants dans **Structure**. La position 0 est relative au début du document, de la sélection ou de la section en cours. Les champs décodés sont en lecture seule. Les entiers et les booléens sont utilisables dans les calculs. Une chaîne peut être affichée ou comparée à une chaîne littérale.

| Type sous `builtin::hex::dec` | Contenu et limites |
|---|---|
| `Json` | Texte UTF-8, avec ou sans marque d’ordre des octets. |
| `Bson` | Document, tableaux et sous-documents. Les identifiants et décimaux 128 bits restent affichés en octets. Le code inclus est traité comme du texte. |
| `Cbor`, `Msgpack` | Objets à clés textuelles, tableaux, nombres et blocs binaires. CBOR accepte les longueurs indéfinies. Les étiquettes et types d’extension figurent en commentaire. |
| `Ubjson`, `Bjdata` | Collections ordinaires, comptées ou typées. Pour une matrice BJData, les valeurs apparaissent dans l’ordre du fichier et le commentaire indique les dimensions. |
| `EncodedString` | Le deuxième argument fournit la table de caractères. [table.hexpat](../examples/models/table.hexpat) décode `01 02 03 01` en « AéA ». La séquence la plus longue l’emporte. Les octets inconnus restent visibles entre chevrons. |

Un décodeur structuré attend une seule valeur complète. Les clés répétées et les documents tronqués donnent un diagnostic avec la position relative dans le bloc. `try` et `catch` permettent de traiter une erreur de données. Le bloc est limité à 8 Mio et partage les budgets de mémoire, de champs et de profondeur du modèle. La limite par texte est de 4 Kio par défaut. Les blocs binaires affichent leurs 32 premiers octets.

`builtin::hex::prv::get_information("file_name")` interroge la cible capturée au lancement du modèle. Les autres catégories comprennent `file_path`, `file_extension` avec son point, `provider_type`, `size`, `read_only`, `mime`, `description`, `creation_time`, `access_time`, `modification_time` et `permissions`. Les dates sont en secondes Unix. L’identification doit déjà être disponible pour le type MIME et la description. Les dates dépendent du système de fichiers et les permissions numériques sont disponibles sur Unix. Une information indisponible renvoie zéro.

### Entrées et sorties du modèle

Dans un fichier `.hexpat`, déclarez les paramètres au niveau global. Avec `u32 nombre in = 8;`, le modèle utilise huit mesures par défaut. Ouvrez **Modèles → Entrées…**, ajoutez `nombre` comme entier, saisissez `4` et cliquez sur **Appliquer**. Appuyez sur **F5** pour recalculer la structure. Supprimez la ligne pour retrouver la valeur par défaut. En l’absence de valeur fournie ou de valeur par défaut, le paramètre vaut zéro.

Une déclaration comme `u64 longueur out;` expose la dernière valeur affectée à `longueur` après une exécution réussie. Dans **Structure → Variables…**, la colonne **Origine** distingue les entrées, les sorties et les variables locales. Les paramètres restent propres à l’onglet du modèle et sont indépendants des variables saisies dans **Environnement…**.

Les paramètres acceptent les types entiers du profil, `bool`, `char` et leurs alias. Dans le [graphe de données](../README.md#graphe-de-données), les sorties entières occupent huit octets en ordre petit-boutiste, avec extension du signe pour les valeurs négatives. Les types de 96 et 128 bits conservent leurs douze ou seize octets. Les sorties `bool` et `char` occupent un octet. Si le résultat est invalidé, les nœuds qui en dépendent attendent une nouvelle exécution réussie. Voir [parametres.hexpat](../examples/models/parametres.hexpat).

### Choix du format et lecture facultative

Le modèle [choix.hexpat](../examples/models/choix.hexpat) lit le format et la version de l’en-tête. Dans `match (format, version)`, le cas `(1 | 2, 1 ... 3)` accepte les formats 1 et 2 pour les versions 1 à 3 incluses. Un `_` accepte toute valeur de la colonne. Le cas `(_, _)` sert de repli, quelle que soit sa place dans la liste. Deux cas explicites applicables aux mêmes données produisent un diagnostic avec leurs numéros de ligne. Chaque expression de départ est évaluée une seule fois.

Appliquez [lecture-optionnelle.hexpat](../examples/models/lecture-optionnelle.hexpat) à `01 34 12`. Le modèle essaie d’abord de lire la valeur et sa précision. Comme la précision manque, `catch` repart juste après le code et lit uniquement la valeur. Ajoutez `02 00` et relancez le modèle pour obtenir les deux champs.

Un bloc `try` peut intercepter une lecture tronquée, une position invalide, une erreur arithmétique ou un appel à `builtin::std::error`. La reprise restaure la position, les champs, les variables et les sections. Les messages déjà émis et le coût de la tentative restent comptabilisés. Sans `catch`, le modèle poursuit après le bloc. Une erreur de syntaxe, une erreur d’accès à la source, une annulation ou le dépassement d’un budget arrête l’exécution.

### Arguments variadiques

`builtin::std::sizeof_pack(valeurs)` compte les arguments après expansion. Sans argument, le résultat vaut zéro.

Dans [arguments.hexpat](../examples/models/arguments.hexpat), `fn ligne(auto format, auto ... valeurs)` reçoit un format et une liste de valeurs. L’appel `builtin::std::print(format, valeurs)` transmet tous les arguments dans leur ordre d’origine. La liste peut être vide. Elle doit être déclarée en dernier avec `auto ...`. Chaque appel accepte au total 16 arguments après expansion. Les textes et les réels peuvent être transmis aux fonctions de message. Les calculs et les retours des fonctions utilisateur restent entiers.

### Directives du modèle

Écrivez chaque directive sur sa propre ligne, avant les déclarations, sans point-virgule. [directives.hexpat](../examples/models/directives.hexpat) s’applique aux neuf octets `41 00 42 00 00 00 12 AB 07`. On obtient le nom « AB », le mode 11, le niveau 10 et la version 7.

| Directive | Effet |
|---|---|
| `#pragma endian big`, `little` ou `native` | Fixe l’ordre des octets par défaut. Les préfixes `be` et `le` d’une déclaration restent prioritaires. |
| `#pragma encoding UTF-16LE` | Choisit le décodage de `char`. Les tailles fixes restent en octets. Pour `char nom[]`, le zéro final occupe une unité entière, alignée sur le début du champ. |
| `#pragma eval_depth 12` | Limite la profondeur des structures, des appels et des expressions imbriquées. |
| `#pragma array_limit 16` | Limite le nombre d’éléments de chaque tableau, terminaison comprise pour les chaînes. |
| `#pragma pattern_limit 32` | Limite le nombre de champs construits sur toute l’exécution. |
| `#pragma loop_limit 8` | Limite le nombre de passages dans chaque boucle. |

Une valeur de zéro retire la limite demandée par le modèle. Les [limites communes](#limites-communes) d’HexaForge restent actives. Les encodages comprennent UTF-8 par défaut, UTF-16LE, UTF-16BE, UTF-32LE, UTF-32BE, ASCII, ISO-8859-1 et les pages de codes de l’éditeur, par exemple Windows-1252, EBCDIC-037 et Shift_JIS.

Sur un type `bitfield`, placez `[[bitfield_order(1, 16)]]` entre l’accolade fermante et le point-virgule. Le second nombre réserve 16 bits, même si les membres en occupent moins. Le premier vaut `1` pour commencer par les bits de poids faible et `0` pour commencer par les bits de poids fort. Le type peut être lu dans les deux ordres d’octets. Pour les anciens modèles sans attribut, HexaForge accepte aussi `#pragma bitfield_order left_to_right` ou `right_to_left`. Privilégiez l’attribut pour les modèles destinés à ImHex.

### Environnement et console

Ouvrez [environnement.hexpat](../examples/models/environnement.hexpat) avec une cible de quatre octets. Dans le bandeau **Modèles**, ouvrez **Environnement…**. Ajoutez `nombre` de type **Entier** avec la valeur `3`, puis `lot` de type **Texte** avec la valeur `A`. Cliquez sur **Appliquer** dans la fenêtre, puis lancez le modèle avec **F5**. L’arbre montre trois mesures. **Console** affiche « Lot A · 3 mesures ». Avec `nombre` à `20`, la sortie conserve le message émis avant l’erreur.

- Les valeurs restent en mémoire dans cet onglet du modèle. Chaque modification validée invalide le résultat précédent. Le mode **Auto** utilise les nouvelles valeurs. **Annuler** laisse les anciennes valeurs intactes.
- `builtin::std::env("nom")` consulte uniquement la table du modèle. Un nom absent produit un avertissement et une chaîne vide. Les entiers, booléens et réels participent aux calculs. Les messages acceptent aussi les textes.
- `builtin::std::print` écrit une ligne. `builtin::std::format` prépare un message pour un autre appel. Le profil accepte les emplacements `{}`, `{:x}`, `{:X}`, les décimales comme `{:.3f}` et les accolades littérales `{{` et `}}`. `builtin::std::warning` signale un avertissement et `builtin::std::error` signale une erreur que `try` peut intercepter.
- Limites par onglet de modèle — 64 variables, 64 octets par nom et 1 024 octets par texte. Une exécution peut produire 64 Kio de texte et 40 avertissements.

## Expressions, fonctions et conditions

Les deux exemples [mesures.bt](../examples/models/mesures.bt) et [mesures.hexpat](../examples/models/mesures.hexpat) lisent une série de valeurs de largeur variable. Dans un nouveau document, collez `03 01 20 02 34 12 01 7F` sous forme d’octets. Ouvrez un des exemples et appliquez-le au document. Vous obtenez trois structures. Le champ `mesure[1].valeur` vaut 4 660 et occupe les octets 4 et 5. Le compteur de boucle et la limite locale n’occupent aucun octet.

- Dans un [Binary Template](https://www.sweetscape.com/010editor/manual/Functions.htm), utilisez `local int i = 0;`, une constante `const uint maximum = 32;`, une fonction avec un type de retour et des points-virgules dans la boucle `for`.
- En [Pattern Language](https://docs.werwolv.net/pattern-language/core-language/functions), utilisez `u32 i = 0;` pour un temporaire et `u32 i @ $;` pour un champ. Une fonction commence par `fn`. Les parties de la boucle `for` sont séparées par des virgules.
- Les instructions `if`, `else`, `while`, `for`, `continue`, `break` et `return` sont disponibles. La lecture d’un champ dépend de la branche choisie. Les champs lus plusieurs fois dans une boucle reçoivent des indices successifs. Les expressions peuvent référencer `tableau[i].taille`.
- Les calculs entiers acceptent les opérateurs arithmétiques, logiques, binaires, les comparaisons et la condition ternaire. Les branches inutiles de `&&`, `||` et `?:` sont ignorées. Les calculs intermédiaires utilisent 128 bits signés avec contrôle du débordement. Une conversion explicite réduit la valeur à la largeur du type, par exemple `(ubyte)257` ou `u8(257)`.
- Les fonctions reçoivent jusqu’à 16 paramètres. Les entiers et les réels sont communs aux deux profils. Binary Template accepte aussi des références en lecture seule aux structures du fichier. Le profil Binary Template accepte aussi les [références locales et les arguments par défaut](#déclarations-et-paramètres). Les variables locales respectent la portée des blocs. Seules les variables temporaires modifiables acceptent une affectation. Les fonctions de calcul ne déclarent aucun champ lié à la cible.

## Mesures et fonctions mathématiques

Ouvrez [vecteur.hfv](../examples/models/vecteur.hfv) puis appliquez [vecteur.bt](../examples/models/vecteur.bt) ou [vecteur.hexpat](../examples/models/vecteur.hexpat). Les deux champs sont des mesures de 3 et 4 mm en simple précision. La sortie indique `Longueur 5.000 mm`. Le modèle Pattern calcule aussi l’angle de `0.9273 rad`.

Les deux langages acceptent `1.5`, `.25` et `1e-3`. La division de deux entiers reste entière. Avec un opérande réel, l’opération utilise la double précision. L’affectation à un champ local `float` ou demi-précision arrondit à sa largeur. Les positions et longueurs exigent une conversion explicite en entier, par exemple `u32(longueur)`. Les conversions entières tronquent vers zéro. Un calcul non fini produit un diagnostic. Les champs non finis restent visibles dans la structure.

- En 010, `Sin`, `Cos` et `Tan` utilisent des **degrés**. `Abs`, `Min`, `Max`, `Floor`, `Ceil`, `Log`, `Log10`, `Pow`, `Exp` et `Sqrt` travaillent en double précision. `ReadHFloat`, `ReadFloat` et `ReadDouble` conservent la position, même avec une adresse explicite. `SwapBytes` inverse les octets selon le type de la variable. Pour une expression, indiquez la largeur par une conversion. `Atof` lit un nombre décimal. Les formats `%f`, `%e` et `%E` acceptent jusqu’à 64 décimales.
- En Pattern, les fonctions trigonométriques de `builtin::std::math` utilisent des **radians**. Les [26 fonctions du groupe](imhex.md#pl) sont disponibles. `builtin::std::string::parse_float` convertit un texte en réel. Un texte non numérique renvoie zéro.
- `builtin::std::math::accumulate(début, fin, largeur, section[, opération[, ordre]])` parcourt la plage jusqu’à la fin exclue. Les positions sont relatives à la sélection pour la section 0. La largeur de 1 à 16 octets doit diviser exactement la longueur, limitée à 8 Mio. Les ordres 0, 1 et 2 signifient natif, grand-boutiste et petit-boutiste. Les opérations 0 à 4 sont l’addition, la multiplication, le reste, le minimum et le maximum. Comme dans le moteur ImHex de référence, toutes partent de zéro. Sur des entiers non signés, multiplication, reste et minimum donnent donc zéro. Un diviseur nul est refusé. Le résultat doit tenir dans un entier signé de 128 bits.
- En 010, `SRand(graine)` initialise une suite reproductible et `Random(n)` renvoie un entier de 0 à `n-1`. En Pattern, `builtin::std::random::set_seed` et `generate(loi, a, b)` utilisent une suite privée à chaque exécution. Le paramètre inutilisé doit être fourni, par exemple `generate(11, 0.5, 0)`. La suite dépend du générateur d’HexaForge et de sa version. Elle sert aux simulations.

| Loi | Paramètre a | Paramètre b |
|---|---|---|
| 0 · Uniforme entière | Minimum inclus | Maximum inclus |
| 1 · Normale | Moyenne | Écart type |
| 2 · Exponentielle | Taux | Ignoré |
| 3 · Gamma | Forme | Échelle |
| 4 · Weibull | Forme | Échelle |
| 5 · Gumbel | Position | Échelle |
| 6 · Khi carré | Degrés de liberté | Ignoré |
| 7 · Cauchy | Position | Échelle |
| 8 · Fisher | Degrés de liberté au numérateur | Degrés de liberté au dénominateur |
| 9 · Student | Degrés de liberté | Ignoré |
| 10 · Log-normale | Moyenne du logarithme | Écart type du logarithme |
| 11 · Bernoulli | Probabilité | Ignoré |
| 12 · Binomiale | Nombre d’essais | Probabilité |
| 13 · Binomiale négative | Nombre de succès | Probabilité |
| 14 · Géométrique | Probabilité | Ignoré |
| 15 · Poisson | Moyenne | Ignoré |

## Limites communes

- Les longueurs et positions utilisent un entier constant, une position ou un champ entier non négatif déjà lu, par exemple `entete.nombre`. Les pointeurs typés sont disponibles dans le profil Pattern Language. Les appels du profil Pattern Language restent par valeur et sans paramètres facultatifs. Les commentaires `//` et `/* … */` sont acceptés.
- Par défaut, les caractères et chaînes sont décodés en UTF-8 ou en UTF-16 avec substitution des séquences invalides à l’affichage. Les tableaux de caractères s’arrêtent visuellement au premier zéro. Un tableau de taille fixe occupe toute la taille déclarée. Les chaînes et les champs de bits ou énumérations dépourvus d’éditeur restent en lecture seule dans l’arbre.
- Le texte source est limité à 1 Mio et 65 536 jetons. L’exécution est limitée à 250 000 opérations, 20 niveaux de blocs et 48 niveaux imbriqués de calcul et d’appel. Par défaut, une analyse dispose de 3 secondes, de 20 000 champs, d’une profondeur de 24 niveaux, de 4 096 octets par chaîne et d’un budget estimé de 16 Mio pour le lecteur. Cette estimation couvre les jetons, les variables locales et les champs. Elle ne limite pas la mémoire totale du processus.
- Une lecture hors de la plage, un trou dans les données lues, une interruption ou le dépassement d’une limite annule le résultat. Une boucle non reconnue est rejetée dès l’analyse syntaxique. Les résultats d’une ancienne révision sont écartés.
- Les [tests des deux profils](../crates/models/tests/language.rs) vérifient les adresses, les valeurs, le double ordre des octets, les écritures et les erreurs sur des données synthétiques.
