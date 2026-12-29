# HexaForge · Manuel technique

[Guide de démarrage](README.fr.md) · [English](docs/en/manual.md) · [Compilation](#lancement) · [Options du terminal](#options-du-terminal) · [Validation](#validation)

Éditeur hexadécimal natif en Rust et egui, avec grille sombre, onglets, recherche et inspecteur modifiable. Les index de référence recensent les fonctions de [010 Editor](docs/010-editor.md) et [ImHex](docs/imhex.md).

## Lancement

Utiliser Rust stable 1.95 ou plus récent, Cargo et un compilateur C++20 pour les [calculs de compatibilité](crates/core/native/README.md). La version Linux utilise OpenGL, X11 ou Wayland. La compilation du lecteur audio nécessite aussi `pkg-config` et les en-têtes ALSA (`alsa-lib` sur Arch). Les commandes se lancent à la racine du projet.

```sh
cargo run --release --locked
cargo run --release --locked -- fichier.bin archive.zip
```

Le binaire compilé se trouve dans `target/release/hexaforge`. Chaque fichier s’ouvre dans un onglet. Sans argument, l’accueil apparaît par défaut. La première saisie hexadécimale dans une session vide ouvre directement la grille.

### Options du terminal

`hexaforge --help` et `hexaforge --version` fonctionnent sans écran. Une option inconnue ou incomplète renvoie le code 2. La position et la longueur sont physiques. La base ne change que les adresses affichées. Les réglages s’appliquent aux fichiers suivants jusqu’à `--reset`. L’option `--records` s’applique uniquement au prochain fichier.

```sh
target/release/hexaforge --read-only --offset 0x40 --length 16 donnees.bin
target/release/hexaforge --base 0x400000 module.bin --reset autre.bin
target/release/hexaforge --single-instance archive.zip
target/release/hexaforge --single-instance -o 0x6B -l 4 archive.zip
target/release/hexaforge --wayland --text examples/formatting/capteurs.cpp
target/release/hexaforge --wayland --line 3:8 --length 7 examples/formatting/capteurs.cpp
target/release/hexaforge --import c examples/formatting/mesure.c -select:3:2 -startaddress:0x1000
target/release/hexaforge --project atelier.hfproj
```

`--text` et `--hex` choisissent la vue au lancement. `--line L[:C]` active la vue texte et positionne le curseur une fois le texte indexé. Ligne et colonne commencent à 1. La colonne tient compte des tabulations et de la largeur des caractères. Les retours visuels ne créent pas de nouvelles lignes logiques. La longueur reste exprimée en octets. L’exemple ci-dessus sélectionne `Capteur`. Une nouvelle option `--offset` remplace la position sans changer la vue. `--hex` annule un saut à la ligne en attente.

Les variantes 010 `-line:4`, `-goto:0x20`, `-select:16:4`, `-select::4`, `-startaddress:0x1000` et `-readonly` s’appliquent au document précédent. `-goto:` attend ici un décalage physique absolu. `-select::4` garde la position demandée. Utilisez `--read-only-all` ou `-readonlyall` pour verrouiller tous les documents nommés dans la commande, même de part et d’autre de `--reset`. Les autres onglets d’une fenêtre existante ne sont pas concernés.

- `--project CHEMIN` ou `-project:CHEMIN` reconnaît les projets `.hfproj`, les migrations `.hexproj`, les échanges `.1pj` et `.1wk` ainsi que les dispositions `.hexlyt`.
- `--import FORMAT CHEMIN` décode une source textuelle de 32 Mio au plus en mémoire avec `hex`, `decimal`, `binary`, `utf8`, `base64`, `uu`, `c` ou `java`. Le résultat n’a aucun chemin d’enregistrement associé au texte initial. `records` suit le circuit d’import Intel HEX ou Motorola S-Record avec sa cartographie. `--import auto CHEMIN` et `-import:CHEMIN` choisissent le format selon l’extension. Un fichier `.hex` suit le circuit `records`. Pour une suite d’octets hexadécimaux, précisez `--import hex`.
- `--process PID|NOM|FICHIER` ou `-process:VALEUR` ouvre une [capture de mémoire de test](#mémoire-de-test). Sous Linux, le PID ou le nom désigne un programme qui publie ses données. Les fichiers `.hfproc` sont utilisables sur chaque système. Les positions et sélections sont locales à la capture.
- `--drive ID` ou `-drive:ID` ouvre un [support répertorié](#disques-et-volumes) en lecture seule. Utilisez son nom, son chemin système, `UUID=identifiant` ou `LABEL=étiquette`. Sous Windows, une lettre désigne un volume et un numéro désigne le disque physique correspondant. Un identifiant ambigu, un support disparu ou des droits insuffisants interrompent l’ouverture.

Sous Unix, chaque lancement avec `--single-instance` transmet les chemins absolus et les positions à la fenêtre de ce mode si elle existe. Le canal local est dans un dossier privé du compte utilisateur. Sans cette option ou avec `--new-instance`, l’application démarre séparément. Le séparateur `--` permet d’ouvrir un nom commençant par un tiret.

### Mode de secours et réinitialisation

Pour vérifier l’ouverture des fenêtres avec des réglages neufs sous Wayland, lancez la commande suivante. Sélectionnez les octets avec **Ctrl+A**, puis ouvrez *Sélection décodée* avec **Ctrl+Maj+T**.

```sh
target/release/hexaforge --safe-mode --wayland examples/formatting/capteurs.cpp
```

**Mode de secours.** `--safe-mode` démarre une nouvelle fenêtre avec des préférences temporaires. La session enregistrée et les programmes configurés ne sont pas chargés. L’exécution automatique des modèles est désactivée. L’exécution manuelle, l’édition des documents et les journaux de récupération restent disponibles. Les préférences temporaires disparaissent à la fermeture normale de la fenêtre.

**Avertissements.** `--no-warnings` masque les avis de démarrage consignés dans le journal et les directives `#warning` informatives des modèles. Les avertissements traités comme erreurs, les erreurs de lecture ou d’exécution et les demandes d’autorisation restent actifs. Ces deux options de lancement s’utilisent sans `--single-instance` ni `--file-info`.

**Sans écran.** `--no-ui` ou `--headless` devant une commande du terminal interdit l’ouverture d’une fenêtre. Par exemple, `hexaforge --no-ui --file-info capture.bin` indique le chemin, la taille et le type du fichier dans le terminal. Une action nécessitant l’éditeur renvoie le code 2.

**Réinitialisation durable.** Fermez les fenêtres utilisant le profil avant la réinitialisation. Chaque commande ci-dessous archive les fichiers concernés dans un nouveau sous-dossier `avant-reinitialisation-…` du profil, affiche son chemin puis quitte. Le prochain démarrage reprend les valeurs par défaut. Pour restaurer un réglage, recopiez son fichier depuis cette archive lorsque l’éditeur est fermé.

- `hexaforge --reset-layout` archive uniquement les espaces de travail et leur disposition dans `workspaces.json`.
- `hexaforge --reset-settings` archive les groupes de préférences, les tables de caractères personnalisées, les profils de calcul, les derniers dossiers et la session enregistrée. Les documents, les signets, les points d’arrêt, les favoris, les modèles installés et les journaux de récupération restent à leur place.
- `hexaforge --reset-all` archive tout le profil : préférences, signets, points d’arrêt, favoris, autorisations, extensions, thèmes et modèles installés. Le même choix se trouve dans **Outils → Paramètres généraux → Dossiers et services → Transfert et réinitialisation → Tout réinitialiser…**. Il s’applique au démarrage suivant et peut être annulé d’ici là. Les documents et les journaux de récupération restent à leur place.
- Ajoutez `--portable` pour viser le profil situé à côté de l’exécutable. La commande `--reset` seule conserve sa fonction de remise à zéro des options d’ouverture des prochains fichiers.

### Diagnostics de la version installée

```sh
target/release/hexaforge --version-long
target/release/hexaforge --ui-test
target/release/hexaforge --list-extensions /chemin/vers/tree-sitter
target/release/hexaforge --validate-extension /chemin/vers/tree-sitter cpp
target/release/hexaforge --inspect-native examples/models/prototypes.bt
target/release/hexaforge --wayland --log-level info examples/formatting/capteurs.cpp
```

**Version et tests.** `--version-long` ou `--version --long` indique l’architecture, le système, le mode de compilation, la dernière révision documentée et les versions d’interface Tree-sitter admises. `--ui-test` exécute sans écran les raccourcis de la vue texte, de la sélection et de la fermeture d’une fenêtre secondaire egui. Le profil temporaire est supprimé à la fin. Pour tester le déplacement réel sur trois sorties Wayland virtuelles, lancez `tools/test-fenetres-packarch.sh` avec PackArch disponible.

**Prototypes 010.** `--inspect-native SOURCE` produit un relevé JSON des déclarations [`#link` et de leurs contraintes de plateforme](docs/010-editor.md#fonctions-natives) pour un fichier autonome `.bt` ou `.1sc`. Cette inspection ne lance aucune instruction de la source et ne recherche aucune bibliothèque.

**Extensions.** Le dossier des grammaires étant choisi pour la session, précisez son chemin. `--list-extensions` inventorie les bibliothèques correspondant aux noms connus sans les charger. Les colonnes donnent la clé, le langage et le chemin. **Utilisez uniquement une grammaire de confiance avec `--validate-extension`**. La validation charge du code natif dans un processus enfant et vérifie que Tree-sitter accepte son interface et peut lancer une analyse. Le processus enfant conserve les droits du compte utilisateur. Les éventuels avis sur les règles de coloration sont affichés séparément.

**Journal.** `--log-level` fixe le niveau minimal enregistré par la nouvelle fenêtre d’édition. Les valeurs sont `debug` (par défaut), `info`, `warning` et `error`. Les filtres du journal portent ensuite sur les entrées retenues. Ce réglage est incompatible avec `--single-instance` et `--file-info`.

### Modèles en ligne de commande et sauvegardes

```sh
target/release/hexaforge --pl run examples/models/mesures-json.hexpat examples/models/mesures.json
target/release/hexaforge --pl run examples/models/rapport.hexpat examples/catalogue/thermo.hfm --extract export/mesure.txt
target/release/hexaforge --pl format examples/models/sauvegarde.hexpat examples/models/station.sav -f json
target/release/hexaforge --pl info -P examples/models -I examples/models
target/release/hexaforge --pl docs examples/models/sauvegarde.hexpat
target/release/hexaforge --wayland --save-editor file examples/models/sauvegarde.hexpat --save-file examples/models/station.sav
```

Les [quatre commandes du terminal](docs/modeles.md#pattern-language-sans-fenêtre) fonctionnent sans écran. La dernière ligne ouvre l’[éditeur de sauvegardes](docs/modeles.md#éditeur-de-sauvegardes) sous Wayland. Essayez **Niveau** à 12, cliquez sur **Appliquer**, puis utilisez **Enregistrer sous…** avec un nouveau nom pour conserver l’exemple intact.

### Traitement par lots

La commande `--batch` enchaîne les étapes sans écran, sans profil et sans lancer les règles d’ouverture. Cet exemple permute deux mesures en mémoire, vérifie les quatre octets attendus, puis crée une copie.

```sh
D=$(mktemp -d)
printf '\011\000\005\000' > "$D/attendu.bin"
target/release/hexaforge --batch examples/scripts/paire.bin \
  --template examples/models/paire.bt \
  --script examples/scripts/permuter.1sc --arg station \
  --compare "$D/attendu.bin" --require-equal \
  --save-as "$D/resultat.bin" --close --exit-no-errors
```

- Donnez un chemin ou `--open CHEMIN` pour activer un fichier, `--read-only CHEMIN` pour le verrouiller ou `--new` pour créer un document vide. `--use 1` réactive le premier document encore ouvert. Le numéro change si vous fermez un document précédent.
- Après l’ouverture, `--text` active les fonctions de ligne des modèles et scripts 010 sur ce document. L’encodage est détecté à chaque exécution sur les données en mémoire. `--hex` rétablit le mode hexadécimal initial. L’[exemple sur un fichier C++](docs/modeles.md#lignes-et-colonnes-en-vue-texte) retrouve le nom de la structure à partir de sa ligne et de sa colonne.
- `--template` exécute un modèle autonome `.bt`, `.pat` ou `.hexpat`. `--script` lance un script 010 sur la version en mémoire. Chaque `--arg TEXTE` suit le modèle 010 ou le script auquel il appartient. `RunTemplate` accède uniquement au dernier modèle `.bt` exécuté sur ce document ou au fichier précisé par `--with-template CHEMIN` après le script. Les inclusions externes, les appels natifs et les écritures inter-onglets par `FPrintf` sont désactivés dans les lots.
- `--replace AVANT APRÈS` remplace les occurrences UTF-8 exactes, de gauche à droite et sans chevauchement. `--replace-hex 0D0A 0A` convertit les fins de ligne CRLF en LF. Une valeur de remplacement vide supprime les occurrences. Placez `--all-files` juste après le remplacement pour l’appliquer aux documents ouverts.
- `--compare CHEMIN` compare le document actif au fichier sur disque, même si les deux chemins sont identiques. `--compare-files A B` utilise les versions en mémoire des documents ouverts. Le rapport donne le nombre de différences et les seize premières plages. `--require-equal` arrête le lot en erreur si une différence existe. Après une édition, renouvelez la comparaison.
- `--save` enregistre sur place, `--save-as CHEMIN` crée un fichier distinct et `--save-all` traite les documents modifiés dans l’ordre d’ouverture. Les destinations du groupe sont vérifiées avant la première écriture. Chaque remplacement est atomique à l’échelle d’un fichier. Les enregistrements terminés sont conservés si un autre échoue.
- `--close` refuse les modifications non enregistrées. `--discard` ferme en les abandonnant. `--exit-if` accepte `equal` ou `different` après une comparaison, `zero` ou `nonzero` après un script et `changed` ou `unchanged` pour le document actif. Une condition satisfaite termine immédiatement le lot avec succès et abandonne les changements encore en mémoire.
- Une erreur, un retour de script négatif ou une fin implicite avec des modifications en attente donne le code 2. Le lot s’arrête à la première erreur. `--exit` et `--exit-no-errors` donnent donc tous deux le code 0 lorsqu’ils sont atteints et abandonnent les changements en attente. Un script peut renvoyer une valeur positive, affichée dans le journal du lot.

Dans `--batch` uniquement, les variantes 010 `-template:fichier.bt:(arg1,arg2)`, `-script:fichier.1sc:(arg1,arg2)`, `-replace:avant:après`, `-compare:A::B`, `-save`, `-save:copie`, `-saveall`, `-close`, `-exit` et `-exitnoerrors` sont aussi reconnues. Protégez ces arguments des interprétations du shell avec des apostrophes. Le remplacement 010 ignore la casse ASCII par défaut. Il accepte `,h` pour les octets, `\m` pour respecter la casse, `\w` pour les mots entiers, `\p` pour compléter avec des zéros, `\a` pour tous les fichiers, `\*` pour un octet quelconque représenté par `?` et `\:` pour un deux-points littéral. Les options de comparaison acceptées après un second `::` sont `\b`, `\i`, `\xN`, `\nN`, `\qN`, `\saN`, `\sbN`, `\zaN` et `\zbN`. Voir aussi `--batch --help`.

L’option `--list-directory DOSSIER` fournit les noms du premier niveau à la commande `--template` ou `--script` qui précède. Le [script d’inventaire](examples/scripts/inventaire.1sc) affiche les sources C et C++ sans ouvrir les fichiers. Le [dossier virtuel](docs/modeles.md#dossier-virtuel-des-modèles-010) disparaît à la fin de cet appel.

```sh
target/release/hexaforge --batch --script examples/scripts/inventaire.1sc \
  --list-directory examples/formatting --arg "*.c;*.cpp" --exit
```

### Documents et modèles au démarrage

```sh
target/release/hexaforge --new --language fr --scaling 125%
target/release/hexaforge donnees.bin --pattern 'u8 premier @ 0;'
target/release/hexaforge donnees.bin --pattern-file examples/models/mesures.hexpat
target/release/hexaforge --wayland --file-info examples/formatting/capteurs.cpp
```

Chaque `--new` réserve un onglet vide, y compris devant un chemin de fichier. Pour associer un modèle à un document, placez le document avant `--pattern`. L’éditeur ouvre le code et attend une demande d’exécution. Un fichier déjà ouvert conserve ses modifications. Un modèle fourni en texte devient un brouillon à enregistrer.

`--pattern` reconnaît les fichiers existants et les noms se terminant par `.hexpat`, `.pat` ou `.bt`. Utilisez `--pattern-text` pour imposer du texte Pattern Language et `--pattern-file` pour exiger un fichier. La limite est de 1 Mio. Sous Unix, le message transmis à une instance existante doit tenir dans 64 Kio, chemins et texte compris.

`--language fr` ou `--language en` choisit la langue de la fenêtre. `--scaling` accepte un facteur entre `0.75` et `2` ou un pourcentage entre `75%` et `200%`, en plus de l’échelle de l’écran. Le lancement seul ne modifie pas les préférences enregistrées. Ces deux options et `--file-info` nécessitent une nouvelle instance.

`--file-info` ouvre un fichier seul en lecture seule, sans ajouter de document aux fichiers récents. La fiche présente la taille, le type MIME, les signatures et les modèles compatibles, puis les 256 premiers octets. L’identification porte sur les 256 premiers Kio au maximum et les règles locales peuvent consulter leurs propres positions. Aucun modèle n’est exécuté. **F11** bascule entre fenêtre et plein écran. **Échap** ferme la fiche.

### Outils sans interface

Utilisez une seule commande par lancement, en première position. Elle s’exécute sans écran et sans charger de profil. Les opérations sur fichiers ouvrent la source en lecture seule. Les erreurs sont écrites sur la sortie d’erreur et renvoient le code 2.

```sh
target/release/hexaforge --calc "(1 Kio - 0x10) / 4"
target/release/hexaforge --hexdump examples/formatting/capteurs.cpp 0x10 32
target/release/hexaforge --identify examples/formatting/capteurs.cpp
target/release/hexaforge --magic mime examples/formatting/capteurs.cpp
target/release/hexaforge --demangle "_ZN7atelier5totalEii"
target/release/hexaforge --hash-list
target/release/hexaforge --hash sha256 examples/formatting/capteurs.cpp
target/release/hexaforge --encode hex "été"
printf 'abc' | target/release/hexaforge --encode base64 -
target/release/hexaforge --decode base64 "YWJj"
```

`--calc` emploie la [calculatrice](#palette-et-calculatrice) sans document actif. `--hexdump` prend le décalage physique et le nombre d’octets. La plage doit tenir dans le fichier. `--identify` affiche la description et le type MIME détectés sur les 256 premiers Kio. `--magic desc` ou `--magic mime` limite la réponse à un champ. Les signatures intégrées restent disponibles si `file` manque. `--demangle` reprend le [décodeur de symboles](#convertisseurs).

`--hash-list` liste les profils fixes sans clé. `--hash` lit le fichier entier et imprime uniquement le résultat. Les calculs à graine utilisent zéro. Les noms acceptent plusieurs graphies, comme `SHA-256` et `sha256`. Les limites de taille des méthodes qui conservent toute l’entrée restent applicables.

`--encode` et `--decode` acceptent `hex` ou `base64` et un argument UTF-8 ou `-` pour lire l’entrée standard, jusqu’à 32 Mio. L’encodage produit une ligne. Le décodage écrit les octets bruts, sans retour à la ligne ajouté. Pour des données binaires, redirigez la sortie vers un fichier ou un autre programme.

### Wayland et lanceur Linux

Sous PackArch, lancez `target/release/hexaforge --wayland`. Sélectionnez des octets et appuyez sur **Ctrl+Maj+T** pour ouvrir [Sélection décodée sur un autre écran](#fenêtres-détachées). La ligne **Bureau** dans **Fenêtre → Journal de diagnostic** indique le système de fenêtres utilisé. Sans option, le choix est automatique. `--x11` force X11, y compris via XWayland. Le mode automatique et chacun des deux modes explicites ont leur propre canal d’instance unique.

Pour ajouter HexaForge au menu du compte utilisateur, installez les outils `desktop-file-utils` et `shared-mime-info`, puis exécutez à la racine du projet les commandes suivantes.

```sh
cargo build --locked --release -p hexaforge
python3 tools/installer-bureau.py --wayland
```

Le lanceur propose aussi les actions **Ouvrir sous Wayland** et **Ouvrir sous X11**. Il enregistre HexaForge comme choix d’ouverture des binaires, projets `.hfproj`, dispositions `.hexlyt` et modèles `.hexpat`, sans changer les applications préférées. Si une étape échoue, corrigez l’erreur puis relancez la commande. Elle garde les fichiers identiques, protège les fichiers personnalisés non gérés et actualise les index. Pour un autre exécutable, précisez `--binary /chemin/vers/hexaforge`. Le lanceur utilise un chemin absolu et doit être actualisé après un déplacement.

### AppImage Linux x86-64

Après la compilation en mode release, lancez `packaging/linux/appimage.sh` depuis la racine du dépôt. Le script utilise `curl`, `sha256sum`, `strip` et `desktop-file-validate`. Il vérifie les empreintes des outils AppImage téléchargés, teste l’exécutable empaqueté et écrit l’AppImage et son fichier `.sha256` dans `target/appimage/`.

L’envoi d’un tag au format `vMAJEURE.MINEURE.CORRECTIF` déclenche le [workflow Linux AppImage](.github/workflows/linux-appimage.yml). La version doit correspondre à celle de `[workspace.package]` dans `Cargo.toml`. GitHub publie les deux fichiers après les contrôles de version, d’interface et d’intégrité.

### Menu de l’Explorateur Windows

Depuis le dossier qui contient l’exécutable Windows, lancez la commande voulue dans PowerShell.

```powershell
.\hexaforge.exe --context-menu status
.\hexaforge.exe --context-menu install
.\hexaforge.exe --context-menu remove
```

**install** ajoute **Ouvrir avec HexaForge** au [menu contextuel des fichiers](https://learn.microsoft.com/en-us/windows/win32/shell/context) du compte courant. **status** affiche l’état et la commande. **remove** retire l’entrée de cet exécutable. Si vous déplacez le programme, retirez l’entrée avant le déplacement puis installez-la au nouvel emplacement. La clé utilisée est `HKEY_CURRENT_USER\Software\Classes\*\shell\HexaForge.Open`. Le programme laisse les associations par défaut en place et refuse de modifier une entrée différente ou personnalisée.

Sous Linux, après la compilation de débogage pour `x86_64-pc-windows-gnu`, `python3 tools/test-explorateur.py` vérifie l’inscription et le retrait dans un profil Wine temporaire sous Xvfb.

### Profil portable

Lancez `hexaforge --portable` depuis une copie placée dans un dossier accessible en écriture. Le programme conserve les réglages, la récupération et, sous Unix, le canal d’instance dans `hexaforge-data` à côté de l’exécutable. Le lanceur accepte aussi `--portable` lors de son installation. Fermez l’application avant de déplacer le dossier entier.

Les chemins internes des fichiers récents, du dernier modèle, des documents et du projet de la session précédente, des dossiers de travail, d’inclusion, de ressources, de sauvegarde, de cache et des dialogues sont enregistrés relativement au dossier de l’exécutable. Les chemins externes restent absolus. Les arguments relatifs du terminal partent du dossier courant. Ce mode ne réécrit pas les chemins inclus dans les documents et n’empêche pas l’emploi des fichiers temporaires du système.

## Accueil et démarrage

L’accueil permet d’ouvrir, de créer ou de déposer des fichiers et des projets. **Échap** revient à la grille. Le menu *Aide* permet de retrouver l’accueil depuis un onglet. **F1** ouvre le manuel consultable hors ligne, avec un filtre par chapitre, des [exercices](docs/tutoriels.md), la [documentation des modèles](docs/modeles.md) et les [notes de version](docs/versions.md).

**Visite guidée**, sur l’accueil ou dans le menu **Aide**, présente l’application en 36 étapes et sept chapitres : lire un fichier, le modifier, chercher, analyser, les outils et les sources, l’organisation. Chaque étape ouvre le véritable outil sur un petit exemple : deux fichiers comparés, un programme désassemblé, un modèle appliqué à une image, des octets visualisés, un script exécuté. Une flèche désigne la zone et une bulle l’explique. **Suivant** et **Précédent** restent toujours disponibles. **Sommaire** mène directement à un sujet. Les essais proposés sont facultatifs.

Les exemples restent en mémoire et chaque étape repart d’exemples neufs. Pendant la visite, les outils s’affichent dans la fenêtre principale au lieu d’ouvrir une fenêtre sur le bureau. **Quitter la visite** ou **Échap** ferme les exemples, revient au document précédent et remet les outils et les panneaux comme avant. Le fichier local `guide-progress.json` contient seulement le choix du mode simplifié.

**Aide → Mode simplifié** remplace la barre d’outils par les commandes essentielles avec leur nom. Les menus restent disponibles. **Barre complète** retrouve la disposition personnalisée.

**Aide → Mises à jour** compare la version installée aux publications du projet. Après avoir activé les [services en ligne](#services-en-ligne), choisissez **Vérifier maintenant**. L’option **Vérifier chaque jour** autorise une vérification toutes les 24 heures pendant l’utilisation de l’application. Elle est désactivée par défaut, indépendante du catalogue et suspendue hors ligne.

Le canal **Stable** écarte les préversions. **Développement** les inclut. **Revenir au canal stable** rétablit le filtre et permet de retrouver la dernière version stable, y compris si elle est antérieure à la préversion installée. Les liens ouvrent la publication choisie dans le navigateur. HexaForge laisse l’installation à l’utilisateur ou à son gestionnaire de paquets.

La vérification lit jusqu’à 100 publications via [l’API des versions GitHub](https://docs.github.com/en/rest/releases/releases#list-releases). Elle classe les étiquettes de version sémantique comme `v1.2.3` et `1.3.0-beta.2`, en ignorant les brouillons. La dernière réponse valide reste consultable hors ligne. Les notes distantes sont affichées en texte brut. **Aide → Notes de version** conserve les notes fournies avec cette compilation.

**Aide → Assistance** prépare un signalement hors ligne. Saisissez les étapes, le résultat attendu et le résultat obtenu. L’aperçu indique exactement ce que **Copier le signalement** place dans le presse-papiers. La version d’HexaForge, le système et l’architecture sont facultatifs. Aucun document, chemin ou journal n’est joint. Le brouillon reste en mémoire jusqu’à la fermeture de l’aide.

Après relecture, vous pouvez coller le texte dans un [ticket HexaForge](https://github.com/Antidote1911/hexaforge/issues). Le [forum de GitHub](https://github.com/orgs/community/discussions) répond aux questions sur l’utilisation de GitHub. Les liens sont copiables hors ligne. En ligne, **Ouvrir dans le navigateur** transmet seulement l’adresse affichée. La publication se fait dans le navigateur.

**Aide → À propos** regroupe cinq rubriques consultables hors ligne.

- **Bibliothèques** filtre les paquets par nom, version et licence. Le fichier `docs/licences.tsv` est produit par `python3 tools/licences.py` à partir des métadonnées Cargo de la cible locale et de la référence des sources C++ intégrées.
- **Extensions** distingue les grammaires Tree-sitter détectées dans le dossier actif de celles utilisées pendant la session. Le nom, le chemin et la version de l’interface binaire (ABI) proviennent des analyses réussies, y compris les langages imbriqués. Les bibliothèques sont chargées dans des processus temporaires. Consulter cette liste ne lance aucune analyse.
- **Dossiers** affiche les chemins de configuration, de modèles, de grammaires, d’inclusions et de ressources. Chaque bouton **Copier** reprend le chemin affiché.
- **Contributeurs** et **Révisions** affichent les auteurs du dépôt et jusqu’aux 100 derniers commits. `python3 tools/revisions.py` renouvelle les deux relevés avant compilation, sans collecter les adresses électroniques. Les changements non validés dans Git restent hors de cet historique.

Dans *Aide → Démarrage*, choisir l’accueil, la reprise de session, un document neuf ou une interface vide. Les chemins fournis au lancement ont priorité. Les options de logo initial, de nouveautés locales et de retour à l’accueil après fermeture du dernier fichier sont indépendantes.

La reprise est facultative. Ce mode écrit les chemins et les états des onglets nommés dans `previous-session.json` à la fermeture normale, indépendamment de la liste des fichiers récents. Le fichier est supprimé en quittant ce mode. Les octets modifiés et les onglets sans chemin relèvent du journal de récupération.

## Projets et explorateur

**Ctrl+Maj+N** transforme la session en projet `.hfproj`. **Ctrl+Maj+O** rouvre un projet. On peut aussi passer son chemin en argument ou le déposer sur la fenêtre. Le menu *Projet → Ouvrir un dossier comme projet* utilise `hexaforge.hfproj` dans le dossier choisi et crée ce fichier s’il manque. Fermer un projet garde les onglets ouverts. Les documents sans chemin et les vues de sous-plage restent temporaires.

**Ctrl+Alt+P** affiche l’explorateur. Sa liste déroulante regroupe les onglets ouverts, favoris, projets, fichiers récents ou annotés et le parcours d’un dossier. Le tri par date utilise la dernière modification du fichier. Le clic droit permet de classer une source dans un groupe virtuel, de l’ajouter aux favoris ou de la relocaliser. *Ajouter → Dossier synchronisé* propose les masques `*.bin;*.dat`, l’inclusion des sous-dossiers et une actualisation à la demande. Les liens symboliques sont ignorés pendant le parcours. La liste s’arrête à 20 000 fichiers ou 100 000 entrées examinées.

Le projet conserve en JSON les chemins, l’onglet actif, les positions et sélections, les bornes, la base, le boutisme, le verrouillage, les options d’import et de texte, les analyses de fréquence et les structures intégrées. Les résultats se recalculent à la consultation. Un modèle externe associé attend **F5**. Les onglets déjà modifiés conservent leurs données et leur position. Les chemins internes sont relatifs par défaut. *Organiser* permet de les rendre absolus.

La sauvegarde automatique du projet suit les changements après 750 ms de repos. Elle ne contient aucun octet du document. **Ctrl+S** reste nécessaire pour écrire les modifications binaires. En cas de conflit sur disque, l’explorateur permet de réessayer, d’enregistrer sous un nouveau nom ou de fermer le projet en abandonnant les changements de métadonnées. Une création exige un nouveau nom. Les limites sont de 16 Mio par projet, 8 192 sources et 128 réouvertures simultanées. Les chemins, les noms de groupes et les alias sont lisibles dans le fichier.

### Organiser l’explorateur

Dans **Projet → Réglages de l’explorateur…**, choisissez les sections visibles et le tri de chacune. Les listes récentes proposent **Accès** pour retrouver en premier les derniers fichiers ou projets ouverts. **Date** les classe par dernière modification sur disque. Réglez aussi la mise en évidence des en-têtes et des onglets modifiés, les étoiles des favoris et l’affichage des chemins. Ces préférences restent locales.

Dans **Contenu du projet**, sélectionnez **Manuel** puis faites glisser une ligne au-dessus ou au-dessous d’une autre. La source rejoint le groupe de la ligne visée. Le clic droit **Déplacer dans** permet aussi de choisir un groupe vide ou la racine. Le projet retient l’ordre manuel et les associations entre sources. Ces déplacements laissent les fichiers à leur emplacement sur disque.

### Éditer la définition XML

**Projet → Éditer la définition XML…** ouvre la définition de projet au format `.1pj`. Pour un projet 010 Editor sans changement en attente, le texte vient du fichier ouvert. Dans les autres cas, la définition est générée à partir du projet courant. Les chemins relatifs sont évalués depuis son dossier.

**Vérifier** indique les sources ajoutées, retirées ou introuvables. **Appliquer au projet** reprend la liste, les groupes, les dossiers synchronisés et les options reconnues. Les fichiers retirés restent sur disque et leurs onglets restent ouverts. Les vues des sources conservées et les analyses détachées suivent la nouvelle organisation. Une application au projet natif suit son réglage d’enregistrement automatique.

**Enregistrer une copie .1pj…** écrit le texte vérifié sous un nouveau nom, sans générer ni charger de fichier `.1wk`. Vérifiez les chemins relatifs si vous changez de dossier. Les éléments XML inconnus et les commentaires subsistent dans cette copie textuelle. Seules les données reconnues sont intégrées au projet natif.

### Fichiers du projet

**Projet → Gérer les fichiers…** ouvre le dossier qui contient le projet. La même commande se trouve sous **Organiser** dans l’explorateur. Un double-clic ouvre un fichier ou descend dans un dossier. Les colonnes indiquent les sources du projet, les onglets ouverts et les dossiers synchronisés. **Ajouter au projet** inscrit le fichier sélectionné parmi les sources explicites.

Créez un fichier vide ou un dossier, renommez une entrée, ou utilisez **Copier** ou **Couper** puis **Coller** dans le dossier voulu. On peut changer le nom avant le collage. Le presse-papiers de cette fenêtre est indépendant du presse-papiers système. Fermez les onglets concernés avant un déplacement ou une suppression. Pour la copie, enregistrez leurs modifications. Une copie de dossier conserve les dossiers vides et s’arrête si elle rencontre un lien, un fichier spécial ou une entrée protégée. La limite est de 100 000 entrées. Les déplacements exigent un même système de fichiers.

**Supprimer** demande confirmation et déplace l’entrée dans `.hexaforge-corbeille`, à côté du projet. Les fichiers restent sur le disque. Les parcours synchronisés, la recherche récursive et l’export autonome ignorent ce dossier. **Restaurer** propose la dernière suppression de ce projet, même après réouverture. Si le nom a été repris, libérez-le avant de réessayer. Les suppressions précédentes redeviennent disponibles dans l’ordre inverse. **Retirer du projet** dans l’explorateur conserve le fichier à sa place.

### Réutiliser une analyse

Dans l’explorateur, ouvrez d’abord une source pour que le projet enregistre sa vue. Un clic droit sur son nom propose ensuite trois actions.

- **Détacher en gardant l’analyse** retire la référence au fichier du projet. Les onglets restent ouverts et le fichier reste à sa place. L’analyse conserve son nom, son groupe, la position, la sélection, la base d’adresse, l’ordre des octets, les repères A et B, les options de texte et d’analyse et, si elle existe, la référence à l’autre membre du couple modèle et cible. Elle ne contient aucun octet du fichier.
- **Appliquer l’analyse à…** reprend cette vue sur une autre source du projet ou un fichier choisi sur disque. Un fichier extérieur peut être copié au préalable dans le dossier du projet. Les positions sont bornées à la taille de la cible. Les résultats se recalculent sur les nouveaux octets. Vérifiez le modèle externe avant de l’exécuter avec **F5**.
- **Copier le fichier dans le projet…** ajoute une copie indépendante à côté du manifeste. Le nom doit être libre. Enregistrez d’abord les changements binaires et arrêtez le suivi en direct. Le projet garde aussi sa référence au fichier initial.

**Projet → Analyses détachées…** permet de choisir une analyse et de la réassocier à une cible. Cochez **Conserver aussi l’analyse détachée** pour l’appliquer à plusieurs fichiers. La cible reçoit la vue après une ouverture réussie. En cas d’annulation, de fichier absent ou de modifications en attente, l’analyse détachée reste disponible. Les projets natifs et les copies autonomes conservent ces analyses. L’export 010 Editor ne reprend que les sources associées.

### Copie autonome

*Projet → Exporter une copie autonome…* dresse la liste des sources du projet et des fichiers retenus par les masques des dossiers synchronisés. Vérifiez aussi les chemins extérieurs au projet. Survolez une ligne pour voir son chemin dans la copie. Le filtre ne change que la liste affichée.

Enregistrez les modifications en cours et rechargez les fichiers qui ont changé sur disque. Un fichier manquant, un parcours incomplet ou une modification détectée pendant la copie interrompt l’export. Les fichiers inclus par le modèle associé doivent déjà figurer parmi les sources ou dans un dossier synchronisé. L’inventaire respecte les limites du parcours par dossier et accepte en tout 100 000 fichiers distincts.

Choisissez un **dossier vide**, hors des dossiers synchronisés. Pour déplacer la copie, emportez ensemble `hexaforge.hfproj` et le dossier `sources-…` placé à côté. Ouvrez ce nouveau projet pour retrouver groupes, vues, sélections et association du modèle avec sa cible. Les chemins de la copie sont relatifs. La session en cours reste sur les originaux.

### Migrer un ancien projet ImHex

Ouvrez un fichier `.hexproj` ou choisissez **Projet → Migrer un ancien projet ImHex…**. L’aperçu indique les chemins déclarés par l’archive. Les chemins relatifs partent du dossier de l’archive. Cochez uniquement les fichiers que vous souhaitez copier depuis le disque. **Relocaliser…** permet d’indiquer un fichier déplacé. Enregistrez d’abord les changements que vous voulez retrouver dans la copie.

Choisissez un **dossier vide**. HexaForge crée `hexaforge.hfproj` et un dossier `sources-…` à déplacer ensemble. Les fichiers ordinaires sont copiés séparément par source. Les correctifs valides s’appliquent aux copies selon l’adresse de base ImHex. La liste originale reste dans `patches.json`. Le rapport `migration.txt` indique les sources écartées ou inaccessibles et les correctifs non repris. **Ouvrir le projet migré** affiche la première copie disponible. Les autres fichiers sont accessibles dans l’explorateur.

Les signets, graphes de traitement, tables de caractères, règles de coloration, informations, modèles, listes de sommes de contrôle et règles YARA reconnus sont conservés comme annexes dans leur format d’origine, sans import automatique de leurs réglages ni exécution. Les sources virtuelles, vues, fichiers Base64 et liens symboliques sont signalés dans le rapport. La migration accepte une archive tar non compressée de 64 Mio au maximum, 8 192 entrées et 512 sources. L’index et chaque descripteur sont limités à 64 Kio. Une liste de correctifs illisible, ambiguë ou supérieure à 2 Mio reste disponible sans être appliquée.

### Échange avec 010 Editor

L’ouverture reconnaît aussi les [projets et espaces de travail de 010 Editor](https://www.sweetscape.com/010editor/manual/Project.htm) en XML 1.0. Un `.1pj` peut référencer un `.1wk` voisin de même nom. Un espace autonome ouvre ses fichiers avec leurs curseurs, sélections linéaires et verrouillages. Les groupes de fenêtres deviennent une liste unique d’onglets. Les dispositions, défilements et colonnes de sélection de 010 Editor ne sont pas repris.

*Projet → Exporter vers 010 Editor* crée un projet seul, un projet accompagné de son espace, ou un espace autonome à partir des onglets ouverts. Les deux fichiers d’une paire exigent des noms disponibles. Les masques, la récursivité, les dossiers virtuels et le mode de chemins suivent le projet. Un espace de travail utilise des chemins absolus. Les images Intel HEX et Motorola importées doivent être converties en binaires pour cet échange.

Les originaux XML restent intacts. *Enregistrer le projet sous* crée une copie native pour la suite du travail. Le menu *Organiser* règle les chemins et l’enregistrement automatique. En mode manuel, enregistrer ou fermer explicitement le projet avant de quitter. Les essais croisés avec 010 Editor 17.0.3 ont vérifié le retour d’une sélection de huit octets à la position 37.

## Barre d’outils

Les boutons affichent uniquement leur icône par défaut. Survolez-les pour lire leur nom et leur raccourci. L’icône de grille règle le nombre d’octets par ligne et les groupes. Les commandes qui dépassent la largeur de la fenêtre passent dans le menu à trois points.

Un clic droit sur une barre, l’icône de réglages à droite ou **Outils → Paramètres généraux → Barres d’outils et menus** ouvre les préférences. **Nouvelle** crée une barre sans commandes et **Dupliquer** reprend celles de la barre courante. Nommez chaque barre, choisissez sa position, la taille des icônes et l’affichage facultatif des libellés. Filtrez les commandes, cochez les boutons et déplacez-les avec les poignées ou les flèches. Le menu **Affichage** permet de retrouver une barre masquée.

Le clic droit dans l’éditeur donne accès à la copie directe dans vingt formats, au redimensionnement, à l’insertion, à la suppression et au remplissage. Il permet aussi de rechercher les occurrences de la sélection. **Suivre la sélection** lit de 1 à 8 octets comme une adresse LE ou BE, l’affiche et s’y rend.

Dans **Menus et clic droit**, modifiez le contenu des menus contextuels de l’éditeur et des onglets. Un nouveau menu peut aussi rejoindre la barre de menus ou un des menus principaux. Saisissez un même nom de sous-menu pour y regrouper plusieurs commandes. **Ajouter… → Séparateur** place une ligne entre deux groupes. **Appliquer** enregistre les barres et les menus dans `hexaforge/toolbar.json`. Les fichiers de configuration des versions à barre unique restent lisibles.

**Outils → Paramètres généraux → Raccourcis clavier** filtre les commandes par nom ou par combinaison. Le bouton **+** ajoute un raccourci à une commande. Les affectations de grille sont inactives dans les champs de saisie. Les conflits sont signalés avant validation. La croix retire une combinaison et Échap annule la capture. **Modifiés** affiche les commandes personnalisées, repérées en orange. Rétablissez une commande ou réinitialisez toute la liste. Les réglages sont conservés dans `shortcuts.json`. Les infobulles et la palette reprennent les combinaisons supplémentaires. Les raccourcis indiqués ici sont ceux du premier lancement.

## Palette et calculatrice

**Ctrl+P** retrouve une commande ou une vue par son nom. Utilisez les flèches et Entrée ou cliquez sur une ligne. Tapez `@mes` pour filtrer les onglets, `>0x1B0` pour rejoindre une adresse ou `=1,5 Mio + 0x200` pour calculer une taille. **Ctrl+Maj+K** ouvre la calculatrice dans une fenêtre indépendante. Elle peut rester sur un autre écran pendant que vous sélectionnez des octets dans le document.

### Adresse web ou commande système

Dans **Ctrl+P**, ouvrez **Web** ou tapez `/web https://example.org/`. Une adresse commençant par `https://` ou `http://` sélectionne aussi ce mode. **Entrée** ou **Vérifier** affiche l’adresse normalisée. Contrôlez le domaine puis cliquez sur **Ouvrir dans le navigateur**. Le mode hors ligne interdit cette ouverture. Les autres protocoles et les adresses contenant des identifiants sont refusés. Le navigateur utilise ses propres réglages réseau.

Dans **Système**, indiquez un chemin absolu ou un nom d’exécutable disponible dans les dossiers absolus de `PATH`. Sous Windows, seuls les programmes `.exe` sont acceptés. Vous pouvez aussi précéder la commande de `$` dans la palette, par exemple `$ notepad.exe "C:\Mes notes\mesure.txt"` sur Windows. Les guillemets simples ou doubles réunissent les mots d’un argument. Les barres obliques inverses restent littérales. Les variables de shell, les redirections et les codes des [programmes externes](#programmes-externes) ne sont pas développés.

**Vérifier** affiche le chemin retenu et chaque argument séparément. Toute modification annule la validation. Le bouton **Lancer le programme** démarre l’exécutable avec vos droits. La palette ne conserve aucun historique de ces commandes et ne présente pas la sortie d’un terminal. **Échap** abandonne l’action.

### Programmeur et calcul rapide

Les expressions acceptent les entiers binaires, octaux, décimaux et hexadécimaux, les parenthèses ainsi que les opérateurs `+ - * / % << >> & | ^ ~`. Les opérations utilisent des entiers signés de 128 bits avec contrôle de dépassement. Séparez les unités du nombre par une espace. Les multiples décimaux vont de ko à To et les multiples binaires de Kio à Tio. Une fraction doit donner un nombre entier d’octets.

Les variables `offset`, `adresse`, `taille` et `selection` suivent le document actif. Entrée mémorise le résultat dans l’historique des 32 derniers calculs de la session. Réutilisez-le avec `ans + 32 Kio`. Cliquez sur une conversion pour la copier. Les largeurs de 8, 16, 32 et 64 bits représentent les valeurs négatives en complément à deux et signalent les valeurs hors limites.

### Calculs réels et tracé de fonctions

**Standard**, **Scientifique** et **Ingénieur** partagent la saisie et leur historique. Tapez `1 / 47000` et passez en mode ingénieur pour lire `21.27660e-6` avec sept chiffres significatifs. En mode ingénieur, l’exposant est un multiple de trois. Utilisez un point décimal et séparez les arguments par des virgules. Les angles sont en radians. Les fonctions comprennent `sin`, `cos`, `tan`, `rad`, `deg`, `exp`, `log` en base dix, `ln`, `sqrt`, `min`, `max`, `hypot` et `pow`. La puissance se note `**`.

**Tracé** représente cette même expression en fonction de `x`. Cliquez sur **Exemple** pour tracer `sin(3*x) * exp(-abs(x)/4)`. La molette zoome sous le pointeur. Glissez pour déplacer la courbe. Désactivez **Ajuster Y** pour déplacer ou agrandir les deux axes ensemble. Cliquez pour fixer une abscisse et retrouvez sa valeur dans les autres modes. Un clic sur les coordonnées les copie. Le tracé échantillonne 1 537 points, omet les valeurs hors domaine ou supérieures à 10¹⁴ en valeur absolue et interrompt les segments présentant une forte discontinuité. Des détails plus fins que l’échantillonnage peuvent rester invisibles.

### Bloc C et conversion

**Bloc C** accepte un sous-ensemble numérique de la syntaxe C. Cliquez sur **Exemple de bloc** pour essayer une fonction et deux variables. Le résultat vaut `352`. Les valeurs des variables sont affichées sous le résultat. **Ctrl+Entrée** mémorise le calcul.

```c
int doubler(int n) { return n * 2; }
int base = 0x120;
int tailleBloc = doubler(32);
return base + tailleBloc;
```

Les déclarations acceptent `int`, `long`, `int64`, `int128`, `float`, `double`, `bool` et `auto`. Les calculs utilisent des entiers signés de 128 bits et des réels de 64 bits. Entre entiers, `7 / 2` vaut `3` dans ce mode. Les comparaisons, décalages, opérateurs logiques et conditions `?:` sont disponibles. Chaque fonction contient une expression de retour et peut appeler les fonctions définies avant elle. Le calcul se limite à 4 096 octets, 64 affectations, 16 fonctions de quatre arguments au plus et 2 048 opérations. Les variables restent locales au calcul. Aucun accès aux fichiers ni exécution de code natif.

**Conversion** interprète une valeur ou une suite d’octets en base 2, 8, 10 ou 16. Choisissez Float 32 ou 64, ASCII, EBCDIC 037, UTF-8, UTF-16 ou UTF-32. L’ordre LE ou BE s’applique aux flottants, à UTF-16 et à UTF-32. **Réutiliser** reprend la ligne choisie comme saisie. Les séquences invalides sont signalées. La conversion porte sur 256 octets au maximum.

### Extensions Rust

**Outils → Extensions → Extensions Rust** ouvre les sept outils du module intégré. La fenêtre peut passer sur un autre écran. Avec [mesures.json](examples/models/mesures.json) ouvert, choisissez **Plus longue répétition**, **Exécuter** puis **Sélectionner dans la grille**. Les quatre espaces avant la première clé sont sélectionnés. **Tableau Rust** transforme la plage en texte et peut la décoder à nouveau. **Ouvrir dans un nouvel onglet** laisse le document initial intact.

L’inspecteur lit deux octets au curseur. Les outils de calcul, de rendu, de conversion et de consultation lisent la sélection continue ou, à défaut, le document entier, dans la limite de 1 Mio. Le plan de bits accepte jusqu’à 64 Kio. **Rampe de 00 à FF** génère un document indépendant de 256 octets par défaut. Le [guide des interfaces Rust](crates/extensions/README.md) explique comment ajouter un module à la compilation et le tester sans écran.

### Gestion des extensions et scripts .NET

**Outils → Extensions → Gérer les extensions…** présente les modules actifs et le nombre d’outils enregistrés dans la session. **Appliquer** met à jour le profil dans `extensions.json`. **Rétablir** abandonne les changements en attente. Le mode de secours utilise les sept outils Rust standard et désactive les options expérimentales et le chargeur externe.

Pour ajouter une vue au module `hexaforge.atelier`, cochez **Fonction expérimentale · Paires d’octets fréquentes**, puis **Appliquer → Ouvrir les outils**. La vue classe les seize paires les plus fréquentes de la sélection, chevauchements compris. Par exemple, `41 41 41` contient deux fois la paire `41 41`.

Le chargeur .NET est désactivé par défaut. **Activer le chargeur de scripts .NET** mémorise uniquement la disponibilité de l’outil. Le lancement de chaque programme reste manuel. Les scripts sont des applications console .NET compilées. Le programme et ses dépendances s’exécutent dans un processus distinct avec vos droits, y compris l’accès possible aux fichiers et au réseau. N’utilisez que des programmes de confiance.

Pour essayer le [programme de démonstration](examples/dotnet/Program.cs), utilisez le SDK .NET 11 et lancez la [compilation](https://learn.microsoft.com/en-us/dotnet/core/tools/dotnet-build) depuis le dépôt.

```sh
dotnet build examples/dotnet/Station.csproj -c Release -o target/station
```

1. Activez le chargeur, cliquez sur **Appliquer**, puis ouvrez **Scripts .NET** et choisissez `target/station/Station.dll`. Gardez les fichiers `.runtimeconfig.json` et `.deps.json` produits par la compilation dans le même dossier.
2. En mode **Interactif**, choisissez **Vérifier le programme…**. Contrôlez le chemin de la DLL, son empreinte et le chemin de [dotnet exec](https://learn.microsoft.com/en-us/dotnet/core/tools/dotnet). Cliquez sur **Confirmer le lancement**, puis envoyez `215` et `-54` sur deux lignes. La console affiche `21.5 °C` puis `-5.4 °C`. Envoyez `fin` ou fermez l’entrée pour terminer cet exemple. Fermer le gestionnaire arrête la session interactive.
3. En mode **Arrière-plan**, le programme reçoit l’argument `--background` et son entrée standard est fermée. Il continue si vous fermez le gestionnaire. Rouvrez ce dernier pour suivre la sortie ou cliquer sur **Arrêter**. L’exemple produit cinq relevés. Quitter HexaForge arrête le programme encore suivi.

HexaForge revérifie avant le lancement le chemin du moteur et les empreintes de l’application, de sa configuration et du manifeste de dépendances éventuel. Cette vérification ne certifie ni l’origine ni le comportement des bibliothèques chargées. Le dossier de travail est celui de la DLL. Aucun document de l’éditeur n’est passé au programme. Les entrées sont limitées à 4 096 octets par ligne. La console conserve les 64 derniers Kio de chacun des deux flux de sortie.

### Wikipédia

**Outils → Wikipédia…** ou **Ctrl+P** puis `wiki` ouvre une fenêtre détachable. Choisissez la langue de l’article, saisissez son titre, par exemple `Hexadécimal`, puis appuyez sur **Entrée**. Le choix de langue reste valable jusqu’à la fermeture d’HexaForge. La fermeture de l’outil efface le titre et l’extrait.

La consultation nécessite les [services en ligne](#services-en-ligne). La recherche demande l’introduction d’un article à l’édition choisie via [TextExtracts de MediaWiki](https://www.mediawiki.org/wiki/Extension:TextExtracts). Seul le titre saisi sert à la recherche. Les articles absents et les introductions vides sont signalés. Aucun lien ou média inclus dans la réponse n’est chargé.

**Copier avec la source** ajoute le titre, l’édition, le lien vers l’article, le crédit aux contributeurs et la [licence CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/). **Lire l’article** ouvre le navigateur sur demande.

### Requêtes HTTP et TCP

Ouvrez **Outils → Requêtes HTTP et TCP…** ou cherchez `http` dans **Ctrl+P**. Activez les [services en ligne](#services-en-ligne) pour envoyer une requête ou établir une connexion. La fenêtre regroupe trois volets indépendants. Un point indique une activité en cours, même quand un autre volet est affiché.

**Choisir les octets à envoyer.** Saisissez du texte UTF-8 ou des paires hexadécimales comme `48 46 00 FF`, dans la limite de 64 Kio de saisie. **Copier depuis un onglet** propose la sélection ou le document entier, jusqu’à 1 Mio. Vérifiez le nom, le décalage, la taille et les premiers octets. La copie inclut les modifications en cours et reste figée si vous changez ensuite de document ou de sélection. Seul **Envoyer** transmet les données.

**HTTP.** Choisissez la méthode et saisissez une adresse HTTP ou HTTPS sans identifiants ni fragment. Indiquez un en-tête par ligne, par exemple `Content-Type: application/json`. Le client gère lui-même l’hôte et la longueur du corps. Les en-têtes sont limités à 16 Kio. Les méthodes `POST`, `PUT`, `PATCH`, `DELETE` et `OPTIONS` acceptent un corps. `GET` et `HEAD` partent sans corps.

La requête utilise le proxy configuré et un délai de dix secondes. En HTTP simple, les données circulent en clair. Le résultat présente le statut, les en-têtes et un aperçu du corps, y compris pour les erreurs HTTP. Les redirections ne sont pas suivies. **Ouvrir en lecture seule** copie le corps complet dans un onglet indépendant. Une réponse interrompue ou de plus de 8 Mio est refusée.

**Essayer les deux côtés d’un échange TCP sur cette machine**

1. Dans **Serveur TCP**, gardez `127.0.0.1` et le port `0`, puis cliquez sur **Démarrer le serveur**. Le système attribue un port libre. Le serveur accepte une seule connexion sur la boucle locale par démarrage.
2. Dans **Client TCP**, cliquez sur **Utiliser le serveur local**, puis sur **Connecter**. Pour joindre un autre service de test, indiquez son adresse IPv4 ou IPv6 et son port. La connexion TCP est directe, sans proxy ni chiffrement.
3. Envoyez `48 46 00 FF` en mode **Hexadécimal**. Dans **Serveur TCP**, retrouvez les quatre octets dans l’historique puis répondez en texte. Un double-clic sur une ligne ouvre les octets du bloc en lecture seule.

Chaque historique conserve au plus 512 blocs et 8 Mio avec l’heure UTC et le sens de l’échange. TCP transporte un flux continu. Un envoi peut arriver en plusieurs lectures et une lecture peut regrouper plusieurs envois. **Arrêter** conserve l’historique. Le retour hors ligne interrompt les échanges. Fermer la fenêtre efface aussi les saisies, les copies et les historiques.

### Convertisseurs

**Outils → Convertisseurs** ouvre neuf outils indépendants, également accessibles depuis **Ctrl+P**. Chacun garde ses valeurs pendant la session. Les boutons de lecture et les conversions laissent le document et les droits des fichiers intacts.

- **Droits UNIX** accepte trois ou quatre chiffres octaux ou neuf lettres et tirets. Modifiez une case, le code ou les lettres pour voir les autres représentations. Par exemple, `4755` donne `rwsr-xr-x` et `4644` donne `rwSr--r--`. La majuscule signale que le bit spécial est actif alors que l’exécution est désactivée.
- **Flottants IEEE 754** interprète une valeur décimale ou ses bits en hexadécimal sur 16, 32 ou 64 bits. **Lire dans le document** prélève ce nombre de bits au début de la sélection ou au curseur, en petit-boutiste (**LE**) ou grand-boutiste (**BE**). **Détails** montre le signe, l’exposant brut, la fraction de la mantisse et le calcul de la valeur. Cliquez sur un bit ou modifiez les champs. Le passage à une autre largeur convertit la valeur, avec les arrondis propres à la largeur choisie. Pour examiner les bits d’un NaN, conservez sa largeur et utilisez la saisie hexadécimale.
- **Permutation d’octets** inverse chaque groupe de 16, 32, 64 ou 128 bits, ou le bloc entier. Entrez les octets en hexadécimal, lisez un groupe au curseur ou reprenez une sélection de 256 octets au maximum. Un groupe incomplet déclenche un avertissement. **Réutiliser** reprend la sortie comme entrée.
- **Table ASCII** réunit les 128 codes, de NUL à DEL. Cliquez sur un caractère ou lisez un octet du document. Cochez **Octal** pour afficher aussi la base 8. Cliquez sur une valeur en haut du tableau pour la copier.
- **Sélecteur de couleur** accepte une couleur CSS, comme `cornflowerblue` ou `#6495ED`, et les vecteurs RVB ou RVBA, comme `[1, 0, 0.5, 1]` ou `[100%, 0%, 50%, 100%]`. Les boutons **RGB** et **RGBA** prélèvent trois ou quatre octets dans le document. Le nom CSS apparaît seulement pour une couleur qui correspond exactement.
- **Test de remplacement regex** reprend la syntaxe de la recherche sur un texte d’essai ou une sélection UTF-8. **Tester** affiche le compte et le résultat à copier. Par exemple, `([a-z]+)=(\d+)` et `$1[$2]` transforment `alpha=12` en `alpha[12]`. L’entrée est limitée à 16 Kio, la sortie à 64 Kio et le nombre de correspondances à 512.
- **Décoder un symbole** accepte un nom saisi ou une sélection UTF-8 de 4 096 octets au maximum. Le mode automatique reconnaît C++ Itanium, C++ MSVC, Rust et D. Choisissez une famille pour lever une ambiguïté, notamment entre les anciens noms Rust et C++ Itanium. Les boutons d’exemple montrent la même fonction dans les quatre formats. Le résultat donne le nom et les types disponibles dans le symbole. En D, les noms qualifiés et les signatures usuelles sont pris en charge, avec types simples, pointeurs et tableaux. Les modèles et les références arrière restent hors périmètre.
- **PGCD, PPCM et Bézout** accepte deux expressions entières, positives ou négatives, dont la valeur absolue tient sur 64 bits. Pour `240` et `46`, le PGCD vaut `2`, le PPCM vaut `5520` et l’identité affichée est `240 × (-9) + 46 × 47 = 2`. Un dépassement du PPCM laisse les autres résultats disponibles. Par convention, deux entrées nulles donnent zéro pour les quatre résultats.
- **Division par multiplication** compare la division entière non signée `X / d` au calcul `(X × M) >> k`. Choisissez la largeur de X, de 1 à 64 bits. Le mode automatique cherche le premier décalage exact avec un multiplicateur de 64 bits et un produit complet de 128 bits. En mode manuel, réglez le décalage ou partez d’un multiplicateur connu. Si les résultats diffèrent sur la plage, l’outil propose une valeur de X qui le démontre. Il ne modélise ni les corrections additives ni un produit tronqué.

## Édition

En vue texte (**Ctrl+E**), **Édition → Insérer une date, une heure ou une couleur…** propose un aperçu. L’insertion remplace la sélection ou décale le texte au curseur, même en mode écrasement. Elle conserve l’encodage du document et s’annule avec **Ctrl+Z**. La commande exige un document redimensionnable en sélection linéaire.

Choisissez l’heure locale ou UTC, puis un exemple ou un format comme `%d/%m/%Y à %H:%M`. **Actualiser** remet l’horloge de l’aperçu à l’heure. L’onglet **Couleur** reprend la valeur du [sélecteur de couleur](#convertisseurs). Choisissez le rendu hexadécimal, le vecteur, les pourcentages ou le nom CSS exact. Le format validé reste disponible pour la session.

| Commande | Effet |
|---|---|
| Ctrl+N, Ctrl+O | Créer un document ou ouvrir des fichiers |
| Ctrl+S, Ctrl+Maj+S | Enregistrer ou choisir une nouvelle destination pour le document actif |
| Ctrl+Alt+S, Ctrl+Maj+W | Enregistrer tous les onglets modifiés ou fermer tous les onglets |
| Alt+Entrée | Afficher les propriétés du document et les dates disponibles en UTC |
| Ctrl+W, Ctrl+Q | Fermer l’onglet ou quitter, avec confirmation en présence de modifications |
| Tab, Inser | Basculer entre hexadécimal et ASCII, puis entre écrasement et insertion avec Inser |
| Flèches, Ctrl+← ou Ctrl+→ | Se déplacer par octet, ligne ou groupe |
| Début, Fin, Ctrl+Début, Ctrl+Fin | Atteindre les bornes de la ligne ou du document |
| Maj + déplacement, glisser, Ctrl+A | Étendre la sélection ou sélectionner tout |
| Ctrl+R | Insérer, écraser ou redimensionner une plage ou le document |
| Ctrl+Maj+B | Régler l’adresse de base ou l’adresse affichée d’un octet |
| Ctrl+G | Aller à une adresse ou définir une plage par longueur ou fin incluse |
| Ctrl+J | Répéter le dernier déplacement relatif |
| Alt+← ou Alt+→ | Revenir en arrière ou en avant dans les sauts entre onglets |
| Alt+Page précédente ou suivante | Aller au début du secteur précédent ou suivant |
| Ctrl+↑ ou Ctrl+↓ | Atteindre le premier octet différent vers le haut ou le bas |
| Ctrl+D, Ctrl+L | Sélectionner le mot de 16 bits ou la ligne |
| Alt+Maj+← ou Alt+Maj+→ | Décaler la sélection de sa longueur |
| Ctrl+F, F3, Maj+F3 | Chercher dans le fichier ou la sélection, puis parcourir les résultats |
| Ctrl+H | Rechercher et remplacer une occurrence |
| Ctrl+C, Ctrl+X, Ctrl+V | Copier, couper ou coller les octets, en donnant priorité au format binaire |
| Ctrl+Alt+C, Ctrl+Alt+V | Prévisualiser une copie ou effectuer un collage spécial |
| Ctrl+Alt+Maj+V | Transférer une plage entre deux onglets |
| Ctrl+Maj+V | Coller la représentation textuelle en UTF-8 |
| Ctrl+Z, Ctrl+Y | Annuler ou rétablir dans l’onglet actif |

Le premier chiffre hexadécimal reste en attente. Le second valide l’octet. Échap abandonne une saisie incomplète. La colonne ASCII représente les octets imprimables et encode le texte saisi en UTF-8. Un collage remplace la sélection active. Sans sélection, il suit le mode indiqué en bas de fenêtre.

## Sélection rectangulaire

**Alt + glisser** sélectionne des colonnes. Si le gestionnaire de fenêtres intercepte Alt, activez **Édition → Sélection rectangulaire** avec **Ctrl+Alt+R** puis faites glisser la souris. Cette commande peut aussi prendre les deux extrémités d’une sélection existante comme coins du rectangle. Utilisez **Maj + flèches** pour ajuster le second coin et **Échap** pour quitter.

**Ctrl+C** copie les lignes séparées par des sauts de ligne. Dans la grille, chaque octet est représenté par deux chiffres hexadécimaux. **Ctrl+V** remplace chaque portion par la ligne correspondante ou répète une ligne unique. **Ctrl+Maj+V** accepte du texte UTF-8 dans la grille. Un nombre de lignes incohérent annule l’opération. Le collage et la coupe forment chacun une seule étape d’historique.

La frappe dans la grille remplit les colonnes choisies dans l’ordre des octets. En texte, elle remplace le rectangle puis continue sur toutes les lignes. Les retours visuels comptent comme des lignes. Les tabulations et les caractères larges restent entiers. Sur une ligne trop courte, la saisie complète les espaces manquants. Le mode travaille sur une page à la fois, jusqu’à 16 384 lignes, avec une limite de 16 Mio pour les données produites et le texte examiné.

## Navigation

**Grille → Défilement** règle la vitesse de la molette, l’animation et la vitesse horizontale pour la grille et la vue texte. **Maj + molette** défile horizontalement. Un clic central pose un repère. Le déplacement accélère avec la distance au repère et s’arrête au retour au centre, au prochain clic ou à la prochaine touche. **Échap** arrête le défilement en conservant la position visible. Sous Linux, le collage de la sélection primaire prend le dessus s’il est activé. Les pilotes peuvent transmettre plusieurs pas de défilement par cran mécanique.

Dans **Aller à**, saisir `1024` ou `0x400` pour une position absolue, `+32` ou `-0x20` pour un déplacement depuis le curseur, `<16` pour rejoindre les seize derniers octets. La borne finale affichée est incluse.

Les préfixes `0b`, `0o`, `0d`, `0x` et les suffixes `b`, `o`, `d`, `h` précisent la base. Les lignes, colonnes, secteurs et mots sont numérotés depuis zéro. La taille de secteur initiale est de 512 octets. La barre retient vingt positions par onglet. **Garder le focus** permet d’enchaîner les sauts.

**Recherche → Historique des sauts** affiche jusqu’à 256 positions des onglets ouverts avec motif, ligne et aperçu actualisé. Un retour rétablit les deux extrémités de la sélection. Un nouveau saut remplace la branche suivante. **Recherche → Navigation** permet aussi de lire la sélection comme une adresse LE ou BE, de retrouver un champ de modèle ou son parent et de poser deux bornes de sélection. Les bornes A et B suivent les insertions, les suppressions et l’annulation dans la session.

## Inspecteur

L’inspecteur lit à partir du début de la sélection ou du curseur. Cliquer sur une valeur pour la copier, double-cliquer pour la modifier ou cliquer sur un bit pour l’inverser. Le choix de l’ordre des octets est propre à l’onglet. Un tiret indique une valeur indisponible.

**Tout** réunit les nombres, formats, textes et dates dans une seule liste. La liste déroulante permet de n’en garder qu’une partie, ou de passer aux instructions et aux champs du modèle. Les réglages d’encodage, de date et de virgule fixe se trouvent alors dans **Options**. Les boutons **«**, **‹**, **›** et **»** déplacent la sélection d’un bloc de même taille.

**Nombres** propose les bases 10, 16 et 8 et ajoute les entiers de 24 et 48 bits. Le clic droit masque, déplace ou copie une ligne et permet de suivre une adresse ou un numéro de secteur valide. **Options** rétablit les lignes, filtre les tailles selon la sélection et peut complémenter chaque octet ou renverser ses bits. L’édition d’une interprétation ainsi transformée applique la transformation inverse avant l’écriture.

**Dates** distingue la [date et l’heure DOS](https://learn.microsoft.com/en-us/windows/win32/sysinfo/ms-dos-date-and-time), les secondes Unix signées sur 32 ou 64 bits, [FILETIME](https://learn.microsoft.com/en-us/windows/win32/sysinfo/file-times) et [OLETIME](https://learn.microsoft.com/en-us/dotnet/api/system.datetime.fromoadate). Les instants Unix et FILETIME sont exprimés en UTC. Le champ de format accepte par exemple `%d/%m/%Y %H:%M:%S`.

**Texte** montre le premier caractère avec son point de code, puis la chaîne, en UTF-8, UTF-16 et UTF-32. Les deux ordres d’octets, LE et BE, ont chacun leur ligne. Le dernier champ accepte un nom d’encodage comme `windows-1252` ou `shift_jis`. L’aperçu lit jusqu’à 96 octets contigus.

**Formats** présente les GUID, booléens, LEB128, bfloat16, FP24 à sept bits d’exposant, [long double x87 sur dix octets](https://docs.oracle.com/cd/E19957-01/806-3568/ncg_math.html), virgule fixe paramétrable, RGB565 et RGBA8. Les valeurs étendues qui ne tiennent pas dans l’affichage décimal court emploient une mantisse hexadécimale et un exposant binaire exacts.

**Instruction** utilise [Capstone](https://docs.rs/capstone/0.14.0/capstone/struct.Capstone.html) pour lire une instruction à l’adresse affichée. Les lignes montrent x86 32 et 64 bits, ARM 32 bits, Thumb et ARM 64 bits. Choisir la notation Intel ou AT&T pour le x86. Le réglage d’ordre des octets concerne ARM et Thumb. Une instruction invalide ou incomplète donne un tiret. Le clic droit sélectionne les octets de l’instruction. Le décodage ne choisit pas automatiquement l’architecture.

Pour un modèle personnalisé, **Source** dans l’inspecteur ou l’arbre retrouve l’onglet du modèle et peut rouvrir le fichier s’il a été fermé. En cas d’erreur d’évaluation, **Ligne** sélectionne le texte incriminé. Quand une inclusion autorisée est en cause, la commande ouvre le fichier inclus à sa propre ligne. Elle ne relance pas le modèle.

**Modèle** remplace les interprétations génériques par les champs de la structure au curseur. Le choix du modèle est partagé avec l’arbre. Les champs du modèle utilisent directement les octets du document. Les réglages de l’inspecteur restent propres à l’onglet dans la session.

## Désassemblage

Ouvrez [somme.bin](examples/instructions/somme.bin), puis **Outils → Désassemblage…** ou **Ctrl+P** et tapez `desass`. Cette fenêtre se déplace sur un deuxième écran. Le fichier contient les 14 octets de la boucle [somme.s](examples/instructions/somme.s), qui additionne les entiers de 1 à 5. Le désassembleur lit les octets sans exécuter le programme.

1. Gardez **x86**, **64 bits**, **Intel**. La fenêtre indique le décalage dans le fichier, l’adresse de chargement, la taille en octets, les octets et l’instruction. Pour lire la syntaxe du fichier source, choisissez **AT&T**.
2. Saisissez `0x1000` dans **Chargement** et cliquez sur **Appliquer**. Les adresses suivent la formule `chargement + décalage du fichier − début de l’image`. Pour une image précédée d’un en-tête, sélectionnez ses octets puis saisissez le décalage du début de l’image.
3. Cliquez sur la ligne `jne 0x1007`. La grille sélectionne les octets `75 FA`. Cliquez sur la cible `↑ 0x1007` pour retrouver l’addition et sur **Retour** pour revenir au saut. Dans l’autre sens, cliquez sur le quatrième octet du fichier. La fenêtre surligne l’instruction qui le contient.
4. **Sélection** fixe une nouvelle plage. **Document entier** repart du premier octet. La liste avance par pages de 2 048 lignes ou 64 Kio. Les octets non décodés ou incomplets restent visibles sous la forme `.byte`. **Exporter .asm…** écrit la plage entière, avec les adresses et les décalages en commentaire. L’export sert de listing de lecture et peut nécessiter des adaptations pour être réassemblé.

Les familles disponibles sont x86, ARM, AArch64, MIPS, PowerPC, SPARC, SystemZ, XCore, M68K, TMS320C64x, M680X, EVM, WebAssembly, RISC-V, MOS 65xx, BPF, SuperH et TriCore. Les modes proposés dépendent du moteur intégré. Pour le 65816, seules les variantes M, X et MX sont disponibles. Les cinq familles Alpha, HPPA, LoongArch, Xtensa et ARC sont aussi disponibles, grâce au [sous-ensemble intégré de Capstone 6.0.0-alpha10](crates/editor/native/README.md) qui décode également WebAssembly. La colonne **Cible** reconnaît certains sauts et appels directs en x86, ARM, AArch64, MIPS et PowerPC. Une destination calculée par le programme reste indéterminée.

Pour lire une instruction depuis un modèle ou un script, voir [Instructions en tant que champs](docs/modeles.md#instructions-en-tant-que-champs).

### Architecture JSON

Ouvrez [station.bin](examples/instructions/station.bin), puis **Outils → Désassemblage… → Architecture JSON…**. Sélectionnez [station.json](examples/instructions/station.json) avec **Parcourir…** ou saisissez son chemin et validez avec **Entrée**. La description « Station 8 » donne sept lignes. Les octets `40 D7` indiquent une mesure d’air de 215 dixièmes. Le lien de la ligne `REPRISE` rejoint l’adresse `0x01`.

La fenêtre et l’export utilisent la même copie des règles. Rechargez le JSON pour intégrer ses modifications ou choisissez **Revenir aux architectures intégrées**. Une définition incorrecte laisse la vue précédente intacte. Le diagnostic désigne la propriété en cause avec des indices commençant à zéro.

Le lecteur accepte un sous-ensemble déclaratif du format du module Disassembler d’ImHex.

- Un fichier JSON de 1 Mio maximum contient `name`, `opcodes` et éventuellement `tables`. Chaque règle donne `mnemonic`, `mask` et `format`. La première règle complète qui correspond l’emporte. En l’absence de règle, un octet est affiché avec `.byte`.
- Un masque décrit de 1 à 32 octets, bit fort en premier. Les espaces et apostrophes séparent les groupes. Les chiffres `0` et `1` imposent les bits. Les lettres ASCII rassemblent les autres bits en champs non signés de 64 bits maximum, dans leur ordre d’apparition.
- Les formats acceptent un champ comme `{A}`, une table comme `{canal[C]}` ou un entier comme `{A:04X}`. Les bases admises sont `d`, `x`, `X`, `b` et `o`, avec remplissage par des zéros jusqu’à 64 caractères. Les expressions combinent constantes, champs et adresse affichée `offset` par addition ou multiplication. Les métadonnées `jump` et `data` distinguent une destination déclarée et une donnée.
- Le lecteur accepte jusqu’à 4 096 règles et 256 candidates par premier octet. Il signale les préfixes, inclusions, options et réglages non vides, les conditions `if`, les tailles dynamiques `sizeof` et les constructions inconnues. Il ne lance aucun code fourni par la description.

## Vues et groupes d’onglets

Le menu **Fenêtre** liste les vues par groupe. **Ctrl+Alt+T** duplique la vue active, **Ctrl+F7** la scinde à droite et **Ctrl+F8** en bas. **Ctrl+F6** parcourt les vues dans l’ordre des onglets et **Ctrl+Maj+F6** remonte la liste. Une vue peut afficher le texte avec **Ctrl+E** pendant qu’une autre affiche les octets. Les vues ont leur propre curseur, sélection et défilement. Les modifications, l’historique, les signets et le fichier restent communs.

Faites glisser un onglet devant un autre ou sur un éditeur pour le déplacer. **Ctrl+Alt+X** le détache. La séparation se déplace à la souris et un double clic rétablit deux volets égaux. *Synchroniser le défilement* aligne les volets visibles sur le premier octet affiché, dans la limite de leurs lignes et de leurs tailles. **Ctrl+F10** réunit les groupes en conservant toutes les vues.

**Ctrl+W** ou un clic central ferme une vue. La fermeture de la dernière vue d’un document modifié demande une confirmation. La session accepte jusqu’à 64 vues supplémentaires, avec deux groupes ancrés et plusieurs groupes flottants. Les vues supplémentaires sont temporaires.

### Langue, titre et onglets

**Fenêtre → Réglages des fenêtres** propose **Français** et **English**. Le dialogue montre un aperçu dans la langue choisie. **Appliquer** change la langue sans redémarrage. La traduction anglaise couvre l’interface, les messages, l’aide des commandes et le manuel intégré. Les exemples fournis et l’historique des révisions restent en français. La palette accepte aussi les noms français en anglais. La langue n’altère ni les fichiers ni les raccourcis enregistrés.

**Titre aléatoire** affiche un nom choisi au lancement et le conserve dans toutes les fenêtres pendant la session. Le titre masque le chemin et garde l’astérisque des modifications. Activez **Palette de commandes dans la barre de titre** pour ouvrir la palette depuis le bandeau supérieur, à droite des menus. Le bouton se réduit à son icône quand l’espace manque.

Les onglets sont toujours visibles par défaut. Si vous décochez cette option, chaque groupe masque sa barre quand il n’a qu’une vue. Elle revient pendant un glissement pour accepter un dépôt. **Surligner le menu lors d’un raccourci clavier** indique brièvement le menu de la commande sans l’ouvrir.

### Fenêtres détachées

Les outils et les dialogues s’ouvrent par défaut dans des fenêtres du bureau. Par exemple, sélectionnez des octets puis utilisez **Ctrl+Maj+T** ou **Affichage → Sélection décodée**. Faites glisser la barre de titre de cette fenêtre sur un deuxième ou un troisième écran. La vue se met à jour quand la sélection change. Sous Wayland, le compositeur choisit la position de départ.

Chaque fenêtre se déplace librement par sa barre de titre, y compris hors de l’éditeur, et se ferme avec sa croix. Si le système ne permet pas d’ouvrir d’autres fenêtres, les outils s’affichent dans l’éditeur.

Pour l’inspecteur, choisissez directement **Fenêtre → Panneaux détachés → Inspecteur et structure**. Ce sous-menu liste les panneaux visibles. Décochez le panneau pour le ramener à son bord. Fermer sa fenêtre le masque.

Le **Journal de diagnostic**, par exemple, peut rester ouvert sur le côté pendant que vous travaillez. Les dialogues comme **Formater le texte** attendent toujours votre réponse. Pendant ce temps, l’éditeur est assombri. Si le dialogue est caché par une autre fenêtre, retrouvez-le avec la barre des tâches ou le sélecteur de fenêtres de votre bureau. Fermer un dialogue de confirmation avec la croix n’approuve aucune modification.

Pour sortir une vue de document, utilisez **Fenêtre → Détacher la vue** ou déposez son onglet en dehors des barres d’onglets et des éditeurs, par exemple sur la barre d’outils. La croix d’un groupe flottant ramène ses vues dans le groupe principal.

Les règles de `windows.json` s’appliquent aux prochaines ouvertures. Elles acceptent plusieurs masques de noms, par exemple `*.bt;*.hexpat`, sans tenir compte de la casse. Le premier masque compatible détermine le groupe. Un second volet suppose qu’un premier document soit ouvert. L’emplacement et la visibilité dans la barre des tâches sont soumis au gestionnaire de fenêtres. Sous X11, une fenêtre masquée dans la barre est déclarée comme utilitaire. Wayland peut ignorer ces demandes.

## Espaces de travail

**Ctrl+Alt+W** ouvre l’éditeur de dispositions. L’ordre des panneaux va du bord extérieur vers la grille. L’explorateur et l’inspecteur peuvent s’ancrer à gauche ou à droite. Les bandeaux de modèles et d’identification, la comparaison, le report de modifications, l’analyse, les recherches, les signets et l’historique s’ancrent en haut ou en bas. Pour déplacer un panneau visible sur un autre écran, cochez-le dans **Fenêtre → Panneaux détachés**. Décochez-le pour le remettre à sa place. Cette opération conserve la disposition enregistrée, même pour un panneau ancré. Si la place devient insuffisante, un panneau peut flotter temporairement pour laisser la grille accessible.

Créer ou dupliquer un espace, régler son nom, ses dimensions et les panneaux visibles puis choisir *Appliquer*. Le menu *Affichage → Changer d’espace* bascule entre les dispositions. *Rétablir* reprend les valeurs de départ. Le verrouillage fige la disposition enregistrée. On peut toujours afficher temporairement un outil. L’espace *Minimal* est livré verrouillé. La géométrie de la fenêtre et les dispositions sont mémorisées dans `workspaces.json`. Le bureau peut ignorer la position demandée au lancement.

L’import `.hexlyt` propose un aperçu des réglages avant application. Le fichier peut aussi être déposé sur la fenêtre. L’échange avec ImHex couvre les vues communes et traduit les ancrages disponibles. Les groupes d’onglets ImHex et les outils propres à chaque éditeur n’ont pas tous d’équivalent. ImHex peut réancrer une fenêtre flottante. Une section complémentaire de l’export conserve tous les paramètres de l’espace pour le retour dans HexaForge.

## Profils de fichier

**Ctrl+Alt+E** ou **Affichage → Éditer en tant que** choisit le profil de cet onglet et celui des prochains documents neufs. Les deux exemples fournis sont sans masque. En mode automatique, le premier masque correspondant au nom du fichier l’emporte, sans distinction de casse. Séparer plusieurs masques par un point-virgule, par exemple `*.hexpat ; *.pat`. **Haut** et **Bas** règlent la priorité. **Utiliser ici** force le profil en cours d’édition.

Un profil hérite de son parent par rubrique. Les réglages couvrent la grille, la mini-carte, le texte, sa règle, son encodage, la syntaxe, les couleurs et la police. L’adresse de base, l’ordre des octets, l’insertion et la lecture seule s’appliquent à l’ouverture ou à la création. La base d’une image importée est conservée. Changer de profil ne convertit aucun octet.

Dans **Mémoire et associations**, chaque option est désactivée initialement. Les options cochées, les chemins et les positions des 256 derniers fichiers au maximum sont mémorisés en clair dans `profiles.json` à la fermeture. La sélection conserve son sens, même si le curseur seul n’est pas mémorisé. Une position explicite de la ligne de commande ou d’un projet reste prioritaire. La désactivation d’une option supprime ses valeurs enregistrées. Les liens vers un projet, un modèle ou un script s’ouvrent sur demande. Un script s’ouvre comme texte et un modèle attend le lancement manuel.

## Paramètres généraux

**Ctrl+Alt+G** ou **Outils → Paramètres généraux…** réunit six pages dans une fenêtre : **Interface et fenêtres**, **Apparence**, **Barres d’outils et menus**, **Raccourcis clavier**, **Fichiers et modèles** et **Dossiers et services**. **Appliquer** enregistre la page et laisse la fenêtre ouverte. Après une modification, la liste des pages reste inactive jusqu’à **Appliquer** ou **Annuler**. La dernière page consultée revient à l’ouverture suivante pendant la session. Les raccourcis propres à une page, comme **Maj+F11** pour l’apparence, l’ouvrent directement.

Le menu **Affichage** contient les vues, les panneaux, la grille, les couleurs et la disposition. La comparaison, le report de modifications, l’analyse, les modèles, les calculs, le réseau et les extensions se trouvent dans **Outils**.

### Dossiers et services

Dans **Outils → Paramètres généraux → Dossiers et services**, l’onglet **Dossiers** regroupe les copies de sécurité, le cache temporaire et le dossier de travail. Les deux premiers réglages sont partagés avec les préférences de fichiers. Le dossier de travail sert aussi à la recherche multifichier en l’absence de document sur disque.

Ajoutez jusqu’à 16 dossiers d’[inclusions de modèles](docs/modeles.md#accès-aux-fichiers-inclus) et 16 dossiers de ressources. Les flèches changent la priorité. **Retirer** supprime le chemin de la liste et laisse les fichiers en place. La détection examine le dossier de modèles principal, puis chaque dossier de ressources et son sous-dossier `models`. Les répertoires déjà parcourus sont ignorés. La liste globale accepte jusqu’à 2 048 modèles.

**Dialogues** filtre les commandes par nom et permet de choisir le dossier de départ de chacune. **Automatique** suit la suggestion de la commande, puis le dossier de travail. On peut privilégier le document actif, le projet actif, le dossier de travail, un dossier fixe ou le dernier dossier utilisé par cette commande. Si ce choix est indisponible, HexaForge essaie le dossier de travail puis la suggestion de la commande. **Choix du système** laisse la décision au sélecteur natif. Seul **Dernier dossier utilisé** retient un chemin après validation.

Dans **Transfert et réinitialisation**, cochez un ou plusieurs groupes, ou sélectionnez tout. **Exporter** crée un nouveau fichier JSON. **Importer** permet de revoir les groupes présents et de décocher ceux à conserver localement. La réinitialisation demande une confirmation. Les groupes choisis sont contrôlés ensemble avant écriture. En cas d’échec, HexaForge tente de restaurer les fichiers précédents et signale toute erreur de restauration.

Le fichier de préférences est limité à 16 Mio et peut contenir des chemins de dossiers, des polices et des définitions de programmes externes. Utilisez un fichier de confiance. Les historiques, associations par document, signets, favoris de fichiers et journaux de récupération restent locaux. Désactiver la mémorisation efface les listes de fichiers et de projets récents. Les nouveaux profils de fichier prennent effet aux prochaines ouvertures.

### Services en ligne

Au premier lancement avec un profil neuf, le bandeau **Hors ligne** permet de consulter **Aperçu et réglages…** ou de choisir **Rester hors ligne**. La fermeture de l’aperçu sans validation conserve le mode hors ligne. Le bandeau revient jusqu’à ce qu’un choix soit enregistré. Le mode silencieux et le mode de secours le masquent sans modifier le profil habituel.

HexaForge ne collecte pas de statistiques d’usage et n’envoie pas de rapport de plantage. L’aperçu distingue la vérification des versions et des catalogues, le chargement explicite d’un Gist, la lecture SSH ou SFTP, l’écoute UDP, les [échanges HTTP et TCP](#requêtes-http-et-tcp), la recherche Wikipédia, le test de connexion et l’ouverture de la carte. Ouvrir cet aperçu ne déclenche aucune requête.

**Outils → Paramètres généraux → Dossiers et services → Services en ligne** démarre en mode **Hors ligne**. La connexion directe ignore les proxys de l’environnement. **Environnement** utilise le premier proxy valide parmi `ALL_PROXY`, `HTTPS_PROXY` et `HTTP_PROXY`, avec leurs variantes minuscules et les exceptions `NO_PROXY`. Sans proxy valide, la requête échoue.

**Proxy manuel** accepte les adresses HTTP, HTTPS, SOCKS5 ou SOCKS5H avec un port explicite, par exemple `socks5h://localhost:1080`. SOCKS5H confie la résolution du nom au proxy. Les identifiants sont refusés dans le champ manuel. L’adresse manuelle fait partie du groupe **Services en ligne** dans le JSON. Les valeurs de l’environnement restent locales.

**Tester la connexion** essaie les réglages affichés avec une requête HTTPS `HEAD` vers `github.com`, sans document ni chemin de fichier, sans suivre les redirections et avec un délai de dix secondes. Le [suivi du catalogue](#suivre-les-mises-à-jour) utilise ces réglages pour lire une adresse HTTPS choisie par vos soins. Le retour en ligne permet la reprise d’une vérification quotidienne arrivée à échéance. Le navigateur et les programmes externes conservent leurs propres réglages.

## Apparence

**Maj+F11** ou **Affichage → Apparence** ouvre le choix entre onze thèmes, douze couleurs modifiables et un aperçu de la grille. Les thèmes sombres sont Graphite, Abysses, Aubergine, Ambre, Charbon (gris neutre), Noir et Sapin. Les thèmes clairs sont Papier (blanc neutre), Brume, Sable et Sauge. Sur fond clair, la coloration du code et les marques sont assombries pour rester lisibles. **Exporter** et **Importer** échangent les couleurs, la densité des commandes, l’arrondi des angles et les tailles en JSON sans les chemins des polices locales.

#### Thèmes dans des fichiers

Chaque fichier `.json` du dossier `themes` du profil ajoute un thème à la ligne **Fichiers**. **Ouvrir le dossier des thèmes** affiche cet emplacement, `~/.config/hexaforge/themes` par défaut sous Linux. Saisissez un nom puis **Ajouter à mes thèmes** pour créer un fichier à partir des couleurs affichées, sans remplacer un fichier existant. La liste est relue toutes les deux secondes tant que la page est ouverte. Resélectionnez le thème après une modification, puis **Appliquer**.

Un fichier peut partir d’un thème intégré et changer seulement quelques couleurs :

```json
{
  "name": "Papier rouge",
  "base": "Papier",
  "colors": { "accent": "#a3123a", "selection": "#f6cfd8" }
}
```

`base` accepte le nom français ou anglais d’un thème intégré. Sans ce champ, les douze couleurs sont obligatoires : `background`, `panel`, `surface`, `border`, `text`, `muted`, `accent`, `selection`, `warning`, `value`, `row` et `zero`, dans l’ordre de la palette. Un thème invalide apparaît grisé et son infobulle indique l’erreur. Les options `corners`, `compact` et `sizes` sont lues par **Importer**. Dans la ligne **Fichiers**, seules les couleurs sont reprises. Les dossiers de ressources peuvent aussi contenir un sous-dossier `themes`. Copiez [ardoise.json](examples/themes/ardoise.json) ou [papier-rouge.json](examples/themes/papier-rouge.json) pour commencer.

Les zones **Interface**, **Valeurs**, **Grille** et **Texte** ont chacune leur taille et leur police TTF ou OTF, dans la limite de 32 Mio par fichier. Les trois dernières exigent une chasse fixe sur les caractères ASCII. Si une police manque au démarrage, la police intégrée prend le relais. L’onglet **Fenêtre** règle le zoom de 75 à 200 %, les décorations natives et le maintien au premier plan selon les possibilités du système. La réglette en bas à droite de la fenêtre change aussi cette échelle pendant le glissement et la mémorise au relâchement. Les boutons **−** et **+** la modifient par pas de 5 %, **100 %** la rétablit. **Afficher la réglette d’échelle en bas à droite** permet de la masquer. **F11** bascule le plein écran. **Appliquer** mémorise les préférences dans `appearance.json`.

Le lissage concerne les contours des formes. L’alignement sur les pixels s’applique au texte, aux rectangles et aux traits. La fréquence maximale de 30 à 240 images par seconde limite les rafraîchissements en activité. *Auto* laisse le rythme au système. Un curseur animé continue à se rafraîchir au repos.

Sous Linux avec X11, l’option *Partager les menus avec le bureau* publie 59 commandes dans neuf menus via le [registre AppMenu](https://github.com/KDE/plasma-workspace/blob/master/appmenu/com.canonical.AppMenu.Registrar.xml) sur le bus de session. Le bureau doit proposer ce service. Les menus internes restent accessibles et conservent les commandes spécifiques, dont les listes de fichiers et d’onglets. Seuls les libellés de commandes et leur disponibilité sont transmis. Le partage est désactivé par défaut.

### Curseurs et barres de recherche

Dans **Apparence → Éditeur**, choisissez séparément pour l’insertion et l’écrasement la forme du curseur et son animation. L’aperçu montre les deux modes et le contour facultatif des vues inactives. **Automatique** suit le réglage **Surligner le curseur** de la grille et utilise un trait en vue texte. Le curseur est fixe par défaut. Le clignotement et le fondu acceptent un cycle de 300 à 3 000 ms.

L’interligne se règle indépendamment pour la grille et le texte, de 0 à 24 points. **Rétablir ces réglages** remet uniquement cet onglet à ses valeurs initiales. Validez avec **Appliquer**.

Les barres **Rechercher** (**Ctrl+F**), **Remplacer** (**Ctrl+H**) et **Aller à** (**Ctrl+G**) peuvent apparaître en haut ou en bas. Le masquage automatique est facultatif. Son délai de 1 à 600 secondes démarre après avoir quitté la barre. Le survol, la saisie et une recherche en cours suspendent le masquage. **Garder le focus** maintient la barre de navigation ouverte. Les occurrences restent disponibles après masquage. **Ctrl+F** retrouve le motif.

Sous Linux, **Autoriser la méthode de saisie Linux (IME)** active la composition en vue texte et dans les colonnes de caractères modifiables. Cette option est désactivée par défaut. Le texte en cours de composition apparaît au curseur. Seule la validation modifie le document, en respectant l’encodage ou la table de caractères choisis. **Échap** annule la composition.

## Grille

**Grille → Règle et adresses** règle la visibilité des en-têtes, le premier numéro de colonne et l’intervalle entre les graduations. La marge peut afficher une adresse en octets avec sa base ou un numéro physique de ligne, de mot de 16 bits ou de secteur, à partir de zéro. En mode secteur, le nombre après `+` est l’offset dans le secteur. La base numérique, la largeur minimale et le groupement des chiffres sont réglables. Les divisions horizontales et les limites de secteurs sont indépendantes. Une limite au milieu d’une ligne marque le premier octet du nouveau secteur. Une taille saisie dans **Aller à** est prioritaire pour cet onglet.

**Grille → Saisie et caractères** permet de signaler pendant quatre secondes le nombre d’octets ajoutés au document. Cet avertissement est actif par défaut. On peut aussi désactiver **Suppr** et **Retour arrière** en écrasement, y compris pour les rectangles. Retour arrière permet toujours de corriger un chiffre en cours de saisie. La colonne de décodage UTF-8 peut s’élargir automatiquement lorsqu’un caractère large est visible.

L’icône de grille et **Affichage → Grille** règlent chaque zone indépendamment. Les modes disponibles sont Hex, ASCII, Binaire, Octal, Décimal et HexII. La zone droite peut être masquée. Tab bascule entre les deux zones visibles. La saisie d’un octet demande deux chiffres en hexadécimal, trois en décimal ou octal et huit en binaire. Les modes numériques acceptent aussi un collage de valeurs séparées par des espaces.

La colonne de décodage UTF-8 affiche le caractère au début de la séquence. Les options d’aspect règlent la casse, les séparateurs, les codes de contrôle, le gris des zéros et les surlignages. En little endian, l’inversion visuelle des groupes s’applique à gauche. Les adresses, la sélection et le contenu du presse-papiers conservent l’ordre physique. Les réglages de grille sont mémorisés dans `grid.json`.

**Grille → Cellules** ajoute une colonne de valeurs aux octets visibles. Les entiers hexadécimaux, signés et non signés acceptent 8, 16, 32 et 64 bits, les flottants 16, 32 et 64 bits. Choisissez LE ou BE dans l’inspecteur. **RGBA8** conserve l’ordre physique rouge, vert, bleu, alpha. Un clic sélectionne la cellule. Double-cliquer pour éditer sa valeur ou utiliser le sélecteur de couleur, avec un aperçu des octets qui seront écrits. Une cellule incomplète ne peut pas être modifiée en bloc.

**Affichage → Pagination de la grille** limite la vue à une page. Saisir une longueur en octets, puis **Appliquer**. Les pages sont numérotées à partir de 1. Les flèches, une saisie directe ou une navigation à une adresse choisissent la page. La recherche, la sélection et les opérations restent relatives au document complet.

**Ctrl+Maj+E** ouvre la sélection dans un onglet en lecture seule. La vue conserve les adresses affichées et les signets fixes entièrement contenus. Elle partage les octets de la révision initiale avec la source, même si celle-ci est ensuite modifiée ou fermée. **Revoir dans la source** retrouve la plage si la révision correspond encore. Sur une plage continue, **Enregistrer sous** crée un document indépendant et modifiable.

## Mini-carte

**Ctrl+Maj+M** bascule la carte à côté de la grille. Un clic rejoint une position, le glissement déplace le cadre visible et la molette règle le zoom. Les traits bleus indiquent le curseur et la sélection. Les bandes colorées sur les bords signalent les signets et les résultats de recherche.

Faites glisser le bord entre la carte et la grille pour changer sa largeur. Un double-clic sur ce bord rétablit la largeur d’origine. De même, la ligne entre les octets et la colonne ASCII se déplace pour élargir l’une ou l’autre, sans changer le nombre d’octets par ligne.

Le bouton **Carte** et le clic droit ouvrent les réglages. Choisir le côté, la largeur, le nombre de colonnes et son pas, le contraste ou la luminosité. La classe d’octet, la valeur, l’entropie, les zéros, les densités de zéros et d’ASCII, le RGB565, le RGBA8 et les surlignages sont disponibles. Les indicateurs quantitatifs proposent six palettes dont un dégradé personnalisable. Le RGB565 suit l’ordre des octets de l’onglet.

Le calcul en arrière-plan conserve les trous non mappés. En vue réduite, un point représente un échantillon de la plage indiquée au survol. L’entropie et les densités utilisent des blocs locaux de 128 à 256 octets, plus courts aux limites des régions. Pour une mesure exhaustive, utiliser **Ctrl+I**. La carte et ses réglages sont mémorisés avec la grille.

## Plages et adresses

**Ctrl+R** utilise la sélection comme plage initiale. On peut entrer l’adresse et la longueur ou la fin incluse, répéter un motif, générer des octets aléatoires ou importer le contenu d’un fichier. L’écrasement reste dans les limites du document. La taille d’une sélection se modifie par sa fin, celle du fichier par le dernier octet. La réduction supprime le surplus et l’agrandissement emploie le remplissage choisi. Chaque opération forme une seule entrée dans l’historique.

Un motif répété est conservé une seule fois, y compris dans le journal. Le cache des fichiers insérés et des blocs aléatoires est partagé entre les onglets et l’historique. Dans **Fichiers et modèles → Cache**, le budget par défaut de 64 Mio est réglable en Mio ou en pourcentage de la RAM si sa taille est disponible. Les blocs dépassant le budget sont préparés dans un fichier temporaire privé, dans le dossier choisi. Le journal de récupération possède ses propres limites.

**Ctrl+Maj+B** ajuste la base ou fixe l’adresse affichée pour le premier octet choisi. La grille, les modèles et les listes suivent ce réglage. Dans **Aller à** ou **Modifier une plage**, `@0x10` désigne toujours l’offset physique 16. Les exports et les alignements utilisent les offsets physiques. Cliquer sur la base dans la barre d’état pour revenir à zéro.

## Opérations numériques

**Ctrl+M** applique une opération à la sélection ou au document entier. Choisissez une largeur de 8 à 64 bits pour les entiers signés ou non, de 16 à 64 bits pour les flottants. L’ordre des octets est indépendant du réglage de la grille. Les entiers acceptent quatre bases. L’incrément s’ajoute à l’opérande après chaque valeur. Le saut laisse intacts les octets entre deux groupes.

L’aperçu distingue les octets modifiés sur les 64 premiers octets. Par défaut, une valeur hors limites ou un groupe incomplet interrompt l’opération. **Reboucler** conserve les bits de poids faible des résultats entiers. **Conserver le groupe incomplet** laisse les derniers octets intacts. La division par zéro et les résultats flottants non finis sont refusés. Les décalages de bloc traitent la plage comme un flux de bits, le bit de poids fort du premier octet en tête. Les rotations réintroduisent les bits sortants à l’autre bout.

Le calcul complet utilise le cache des modifications. Une erreur au-delà de l’aperçu ou une annulation laisse la source intacte. Une opération réussie s’annule avec **Ctrl+Z**.

## Tri binaire, texte et CSV

**Édition → Trier** calcule les clés de la sélection continue ou du document et affiche les quatre premières après tri avec leur adresse d’origine. La sélection fixe les limites exactes de lecture et d’écriture. Le tri est stable dans les deux sens. **Ctrl+Z** restaure le contenu initial en une étape. L’enregistrement sur disque reste manuel.

- **Enregistrements binaires** utilise une taille fixe et un décalage de clé depuis zéro. Les clés entières et flottantes acceptent les deux ordres d’octets. Les chaînes se comparent par octet ou par unité de 16 bits, sur une longueur fixe ou jusqu’au zéro terminal. Une clé hors limites, un terminateur absent ou un dernier enregistrement incomplet bloquent l’application.
- **Lignes de texte** compare les caractères à partir de la colonne choisie, numérotée depuis 1. Le tri numérique lit le préfixe décimal, avec signe, point et exposant facultatifs. Les clés sans nombre précèdent les nombres en ordre croissant. Le retrait des doublons conserve la première ligne de chaque clé. Le BOM, l’en-tête optionnel et les octets des lignes conservées restent intacts. Les fins de ligne gardent leur ordre et la dernière conserve sa terminaison d’origine.
- **CSV** applique ces options à un champ, numéroté depuis 1. Un champ absent donne une clé vide. Le séparateur peut être une virgule, un point-virgule, une tabulation, une barre verticale, une espace ou une chaîne personnalisée. Les champs entre guillemets peuvent contenir un séparateur, des guillemets doublés ou plusieurs lignes.

Le tri accepte jusqu’à 500 000 enregistrements et 64 Mio de clés. La taille d’une ligne ou d’un enregistrement CSV décodé en UTF-8 est limitée à 4 Mio, comme celle d’une clé binaire. L’aperçu et la préparation de la sortie sont annulables. La sortie utilise le cache des modifications.

## Vue texte

**Ctrl+E** bascule entre la grille et le texte du même document. L’adresse et la sélection restent identiques. La vue texte choisit l’encodage indiqué par le BOM ou, à défaut, UTF-8. Le sélecteur change l’interprétation des données sans les convertir. Le champ de filtre recherche un nom, une langue ou un numéro de page. Les étoiles épinglent les favoris devant les cinq choix récents, conservés dans `encodings.json`. Un caractère de remplacement signale une unité invalide. Les polices système complètent les glyphes manquants si elles sont disponibles.

Les 38 encodages comprennent ASCII, ISO-8859-1, UTF-8, UTF-16 et UTF-32 dans les deux ordres d’octets, ANSI (Windows-1252), OEM 437 et 850, EBCDIC 037, Macintosh, les autres pages Windows-1250 à 1258, les variantes ISO-8859-2, 4, 5, 6, 7, 8, 9 et 13, KOI8-R et U, GB18030, GBK, Big5, Shift_JIS, EUC-JP, EUC-KR, TIS-620 et Windows-874. Les pages asiatiques utilisent les correspondances de `encoding_rs`. Les séquences produisant plusieurs points de code à la fois, notamment quatre combinaisons Big5, ne sont pas représentables par le décodeur. Une écriture ambiguë ou sans correspondance fidèle est refusée.

La règle, la numérotation, la taille des tabulations et la longueur maximale se règlent dans **Affichage** au-dessus du texte. **Retour visuel** adapte la largeur à la fenêtre et passe à la ligne entre les mots. Un mot plus long que la ligne est coupé. **Espaces** matérialise les espaces, tabulations et fins de ligne. Aucune de ces options ne modifie les octets. Le champ **Ligne** rejoint une ligne logique. Dans la vue texte, le mode **Ligne** de **Ctrl+G** compte les lignes et colonnes depuis 1. La grille conserve ses indices depuis zéro.

La saisie commence en mode insertion si la source le permet. **Inser** bascule en écrasement. Entrée reprend la fin de ligne majoritaire, sauf si une autre fin est imposée dans la barre d’état. Les flèches, la suppression et la sélection tiennent compte de la largeur des caractères. Double-cliquez sur un mot pour le sélectionner. **Ctrl+C** place la sélection décodée et ses octets dans le presse-papiers. **Ctrl+V** écrit le texte dans l’encodage choisi. Les documents discontinus conservent la grille.

Dans les deux vues, **Ctrl+L** sélectionne une ligne et **Ctrl+Alt+J** duplique la sélection exacte ou la ligne courante. **Alt+Haut** et **Alt+Bas** déplacent les lignes touchées. Dans la vue texte, une ligne logique peut occuper plusieurs rangées. Le menu **Édition → Lignes et texte** rassemble ces commandes.

La vue texte donne aussi accès à **Édition → Transformer le texte**. Les commandes de casse portent sur la sélection exacte ou le mot sous le curseur. L’indentation et les commentaires de ligne agissent sur les lignes sélectionnées ou la ligne courante. Le nettoyage des espaces, des lignes blanches et des tabulations s’applique aux lignes sélectionnées ou au document entier sans sélection. Chaque transformation est annulable.

### Occurrences de la sélection

Sélectionnez un mot ou un nombre dans le texte. Un contour bleu indique ses autres occurrences visibles et suit le défilement. Les options **Affichage → Surligner les occurrences de la sélection**, **Respecter la casse** et **Mot entier** sont actives initialement. Le surlignage reste indépendant des résultats de recherche. Il reconnaît les caractères Unicode et les retours visuels. Une sélection rectangulaire, vide, entièrement blanche, sur plusieurs lignes logiques ou supérieure à 1 024 octets ne déclenche aucun calcul.

### Formatage avec aperçu

Pour reproduire la capture C++, ouvrez [capteurs.cpp](examples/formatting/capteurs.cpp) avec **Ctrl+O**. Si vous voyez des octets hexadécimaux, utilisez **Ctrl+E** ou **Affichage → Vue texte**. Vérifiez **C / C++** dans la barre d’état. La vue texte affiche le contenu d’un fichier source. Elle ne reconstitue pas le C++ d’un programme compilé.

En vue texte, ouvrez **Édition → Formater le texte**. La sélection continue est prioritaire. Choisissez **Document** pour traiter l’ensemble. Le langage proposé suit la syntaxe de l’onglet. Modifiez l’indentation, les accolades ou la largeur et vérifiez le résultat coloré et sa taille avant de cliquer sur **Formater**. **Ctrl+Z** annule l’opération entière. **Édition → Réappliquer le formatage** utilise le dernier langage et ses réglages sur la nouvelle sélection ou le document, sans rouvrir l’aperçu. Ces deux commandes sont disponibles dans la palette, les raccourcis et les barres personnalisées.

- C, C++, C#, Java, JavaScript et Objective-C utilisent l’exécutable local `clang-format` disponible dans le `PATH`. Le moteur lui transmet le texte par l’entrée standard avec les réglages explicites du profil. Le délai maximal est de huit secondes. L’absence de cet outil laisse les trois autres formats disponibles.
- JSON accepte une seule valeur complète. Le mode compact et l’indentation conservent les clés répétées, leur ordre, les séquences d’échappement et la notation des nombres.
- XML exige un document bien formé sans DTD. HTML attend des balises explicitement appariées, sauf les éléments vides comme `img` ou `br`. Le moteur conserve le contenu mixte, les blocs préformatés, les scripts et les éléments marqués `xml:space`. Évitez de reformater des documents dont les espaces entre éléments ont une signification particulière.
- L’entrée est limitée à 1 Mio et la sortie à 8 Mio. Un aperçu partiel affiche jusqu’à 2 000 lignes de 512 caractères. Le traitement conserve le BOM et l’encodage, refuse les octets invalides et utilise la première fin de ligne rencontrée pour les nouveaux retours. Une source à taille fixe refuse les changements de longueur.

**Exporter** écrit les profils des neuf langages en JSON. **Importer** relit ce fichier ou adapte au langage de code choisi un fichier `.astylerc`. La traduction couvre notamment les styles Allman, Java, K&R, Linux, Stroustrup, Whitesmith et GNU, l’indentation, la largeur, les blocs courts et les espaces après les conditions. Les options sans équivalent sont signalées. **Réinitialiser** ne concerne que le langage affiché. Les profils et le dernier langage appliqué sont enregistrés dans `formatting.json` à la validation.

### Grammaires et arbre syntaxique

En vue texte, la barre d’état propose les [47 grammaires du catalogue local](docs/010-editor.md#catalogue), le texte brut et Pattern. **Automatique** tient compte du nom de fichier, de ses extensions et de certains masques. En l’absence de correspondance, les 4 premiers Kio servent à retrouver notamment les scripts avec une ligne d’interpréteur, les documents XML et HTML et certaines sources sans extension. Pour un fichier `.m`, le contenu aide à distinguer MATLAB et Objective-C.

HexaForge intègre 33 grammaires libres : Ada, assembleur, Bash, C et C++, C#, CSS, Dart, Elixir, Fortran, GLSL, Go, Haskell, HTML, Java, JavaScript, JSON, LLVM, Lua, Makefile, Objective-C, PHP, PowerShell, Python, R, Ruby, Rust, Scala, Scheme, Swift, TypeScript, XML, YAML et Zig. Elles s’appliquent sans réglage aux fichiers jusqu’à 1 Mio, dans un processus distinct, avec le repli des blocs et l’arbre syntaxique. Le JavaScript et le CSS d’une page HTML sont aussi analysés. Pendant la frappe, les couleurs suivent le texte jusqu’à l’analyse suivante. Les autres langages, dont Markdown et SQL, gardent la coloration simple. Dans le panneau **Arbre**, décochez **Utiliser la grammaire intégrée** pour y revenir dans la vue courante. Les licences figurent dans **Aide → À propos**.

**Arbre → Grammaires…** remplace ces grammaires par celles d’un dossier de bibliothèques Tree-sitter, par exemple `Data/tree-sitter` dans une installation locale compatible. Activez uniquement un dossier de confiance. Les bibliothèques exécutent du code natif avec vos droits dans un processus distinct. Le choix vaut pour la session. Les fichiers de grammaire restent à leur emplacement d’origine. **Désactiver** revient aux grammaires intégrées.

- Chaque grammaire utilise sa description `.syntax010` ou `.scm` placée dans le dossier, ou le fichier `.syntax010` dans l’archive ZIP voisine de même nom. Les requêtes couvrent la couleur, les blocs repliables, les paires de balises et jusqu’à 16 injections à un niveau si la langue est indiquée par une propriété fixe.
- Dans l’arbre, cliquez sur un nœud pour sélectionner ses octets. **Étendre** sélectionne le parent qui englobe la sélection. **Sections** filtre les déclarations, les fonctions et les structures. Le champ de recherche accepte un type de nœud ou un nom. **Au curseur** recentre la liste. Les adresses de l’arbre sont physiques et commencent à zéro, même si les caractères occupent plusieurs octets.
- Les commandes de repli et de navigation entre paires sont celles du menu **Code**. Les blocs repérés par la grammaire participent à l’indentation lors de la saisie d’un retour à la ligne. Les modèles conservent leur analyse sémantique intégrée pour la navigation dans les déclarations.
- Le cache conserve une analyse par vue, invalidée lors d’une modification du texte, de la syntaxe ou de la disposition des lignes. L’analyse native se limite à 1 Mio source, 2 Mio après décodage, 50 000 nœuds, 100 000 captures et huit secondes par calcul. Au-delà, la vue dispose toujours de la coloration lexicale des lignes visibles.

### Coloration par modèle

**Arbre → Coloration par modèle** active une syntaxe pour la vue courante. Essayez **Exemple · journal** ou chargez le fichier [journal.bt](examples/syntax/journal.bt) et adaptez ses mots-clés. **Relire** charge les changements sur disque. **Retirer** désactive cette coloration. Elle se superpose à la coloration intégrée ou à Tree-sitter. Choisissez **Texte brut** pour afficher uniquement les couleurs du modèle.

Le [profil de coloration](docs/modeles.md) accepte un sous-ensemble de `HighlightLineRealtime`. Les règles travaillent sur les lignes logiques du texte décodé en arrière-plan, y compris si l’affichage replie un bloc ou coupe une ligne. Elles ne modifient aucun octet.

### Navigation dans les modèles

Dans un onglet de modèle, les icônes à droite de **Code** lancent le modèle courant, ouvrent le dépôt local, démarrent le débogueur ou basculent un point d’arrêt. **Ctrl+F5** démarre en pause. **Maj+F9** ajoute ou retire un point à la ligne courante. Le [guide des modèles](docs/modeles.md) explique le pas à pas et les conditions de conservation des points d’arrêt.

Vous pouvez garder le débogueur sur un autre écran et y suivre jusqu’à seize expressions entières. Dans un modèle Pattern Language, **Environnement…** définit les valeurs propres à l’onglet et **Console** montre les messages de l’exécution. L’[exemple commenté](docs/modeles.md#environnement-et-console) utilise un nombre de mesures et un nom de lot.

Les syntaxes **Pattern** et **Binary Template** ajoutent le menu **Code**. Les types, champs, fonctions, variables et espaces de noms reçoivent des couleurs distinctes. **F12** rejoint la déclaration locale reconnue sous le curseur. L’analyse suit les noms du document courant, sans résoudre les inclusions ou tous les types de champ. Elle est limitée à 1 Mio et à 131 072 éléments. Au-delà, la coloration lexicale reste disponible.

Placer le curseur sur un délimiteur ou juste après pour repérer son partenaire. **Ctrl+Alt+B** rejoint l’autre extrémité. **F9** ou un clic sur le chevron de marge plie et déplie un bloc. **Maj+clic** agit aussi sur les blocs imbriqués. **Ctrl+F9** plie tout et **Ctrl+Maj+F9** déplie tout. Le champ **Ligne** et les recherches révèlent une destination masquée. Les lignes repliées font toujours partie du document et des sélections qui les traversent. Une édition du document réouvre les blocs.

Dans **Outils → Paramètres généraux → Fichiers et modèles → Modèles**, choisir la limite de résultats, la reprise de l’indentation et le pas des tabulations converties en espaces. La recherche d’un modèle commence en mode texte. En option, l’enregistrement peut retirer les espaces et les tabulations finales, terminer la dernière ligne et imposer LF, CRLF ou CR. Le nettoyage est désactivé par défaut. Il s’applique uniquement depuis la vue texte d’un modèle de 1 Mio au plus et s’annule en une étape. Un encodage invalide interrompt ce traitement avant toute modification.

## Tables de caractères

**Affichage → Tables de caractères** définit la correspondance entre un octet et un symbole dans les colonnes de caractères de la grille. Partez d’une page simple ou dupliquez une table enregistrée. Cliquez sur l’une des 256 cases, entrez un symbole, un code comme `U+03A9` ou un nombre décimal comme `937,d`, puis cliquez sur **Changer**. La police, la taille, l’indicateur de la barre d’état et le masquage des octets supérieurs à 127 sont réglables.

**Enregistrer et appliquer** mémorise la table dans `character-sets.json` et l’active pour le document de la session. Les favoris et les quatre dernières tables sont proposés en tête de liste. L’indicateur dans la barre d’état rouvre l’éditeur. **Rétablir ASCII** désactive la table. Dans la zone de caractères, la saisie et le collage de texte refusent un caractère absent ou associé à plusieurs octets. La copie binaire conserve les octets d’origine.

L’import et l’export CSV échangent les 256 points de code Unicode, dans l’ordre des octets 00 à FF. Les valeurs sont décimales ou hexadécimales avec le préfixe `0x`, séparées par une virgule ou par des espaces blancs. À l’import, `-1` conserve le symbole de la table en cours. Les attributs d’affichage restent dans le catalogue local.

## Décodage de la sélection

**Ctrl+Maj+T** affiche une fenêtre qui suit la sélection ou, en l’absence de sélection, les octets à partir du curseur. La navigation par pages garde les caractères multioctets entiers. **Copier la page** reprend la représentation affichée.

**Ctrl+Alt+L** charge une table Thingy autonome `.tbl` en UTF-8. Écrivez une correspondance par ligne, par exemple `41=A`, `4142=Ω`, `20= ` ou `00=\u000A`. La séquence la plus longue l’emporte et la première définition d’une même clé est conservée. Les octets inconnus apparaissent entre chevrons. La lecture accepte un nom et une description, sans suivre les inclusions ou alias. Une table est limitée à 8 Mio et une clé à 256 octets.

## Conversion du texte

**Édition → Convertir le texte** ou **Ctrl+Maj+U** agit sur la sélection ou sur le document. Le BOM en tête de plage détermine l’encodage initial. À défaut, la conversion reprend l’encodage de la vue texte active ou UTF-8 en vue hexadécimale. La source et la destination utilisent le même sélecteur que la vue texte. Vous pouvez ajouter, conserver ou retirer le BOM et uniformiser les fins de ligne en LF, CRLF, CR ou NEL.

Une première lecture vérifie la plage entière, compte les fins de ligne et calcule la taille exacte. L’aperçu montre les premiers caractères avec les séparateurs échappés et les 32 premiers octets de sortie. Une séquence source invalide bloque la conversion et indique son décalage. Pour les destinations sans BOM, vous pouvez choisir un caractère de remplacement pour les valeurs non représentables. La conversion s’annule en une étape.

## Comparaison binaire

**Ctrl+Maj+D** ouvre ou ferme la comparaison. À l’ouverture, A est l’onglet précédent et B l’onglet actif. Choisissez deux sources, éventuellement le même onglet, et pour chacune le document entier, une plage ou la sélection courante. Les décalages physiques partent de zéro. **Comparer** relance le calcul après un changement de paramètres.

**Par position** compare les octets à distance égale du début de chaque plage. **Myers** réaligne les blocs par fenêtres de 64 à 8 192 octets. L’alignement est local et peut différer d’un calcul sur le fichier entier. Réglez la longueur minimale des correspondances internes et le seuil qui permet d’accepter rapidement un décalage. Zéro désactive ce raccourci. Le calcul s’arrête avec un avertissement au-delà de la limite de lignes, 250 000 par défaut, correspondances comprises. Les adresses absentes sont distinctes des zéros.

**Graphe et vues** place les fichiers côte à côte ou l’un sous l’autre. Cliquez sur une zone colorée pour atteindre un écart ou sur une zone neutre pour sélectionner un octet. **Modèles** affiche les champs et leurs valeurs avec la couleur des écarts. Pour un modèle source, exécutez-le au préalable dans chaque onglet. La synchronisation du défilement se règle séparément pour les octets et les champs. Elle suit les plages alignées pour les fichiers et les chemins de champs pour les modèles, avec repli sur le rang si un chemin manque.

- **Alt+F8** et **Alt+Maj+F8** parcourent les écarts et synchronisent les deux sélections. Cliquez dans une colonne pour afficher l’onglet correspondant. Dans un seul document, le clic choisit la plage visible.
- **A vers B** ou **B vers A** remplace l’écart sélectionné, y compris les ajouts et suppressions. **Ctrl+Z** annule la fusion dans l’onglet cible. Après modification, la table est recalculée en arrière-plan.
- **Correspondances** inclut les plages égales dans la liste et dans les exports CSV, TSV ou JSON. Le clic droit copie les bornes inclusives. Les exports indiquent le début et la longueur de chaque plage.

## Report de modifications

**Ctrl+Alt+M** ouvre le report. Il retrouve dans un fichier C les changements qui séparent un original A de sa version modifiée B, même si les adresses diffèrent. À l’ouverture, C est l’onglet actif, A et B les deux onglets qui le précèdent. Les listes permettent d’en choisir d’autres et **A ⇄ B** permute les références. **Essayer avec un exemple** apparaît tant que trois onglets différents ne sont pas choisis.

**Octets** place les trois fichiers côte à côte, chacun à ses propres adresses. Dans C, un octet orange diffère de A alors que B ne le modifie pas. **Changements** liste les écarts de A vers B avec la meilleure position trouvée. **Positions dans C** liste jusqu’à douze emplacements pour le changement affiché. **F6** et **Maj+F6** parcourent les changements, **F4** et **Maj+F4** les positions.

- **Appliquer à C** reporte le changement affiché, y compris s’il ajoute ou supprime des octets. A et B ne sont pas modifiés. **Ctrl+Z** annule dans l’onglet C et les positions sont recalculées. Le fichier sur disque ne change qu’à l’enregistrement.
- Une confirmation est demandée si la valeur diffère, si l’emplacement est ambigu, incertain, secondaire ou choisi à la main, ou si la taille de C change.
- Pour imposer une adresse, cliquez sur un octet du volet C ou placez le curseur dans l’onglet C, puis cliquez sur **Au curseur de C**.
- **Contexte ±** règle le nombre d’octets voisins examinés, de 4 à 128. Augmentez-le pour départager des passages répétés. Réduisez-le si les alentours ont beaucoup changé dans C.

| État | Signification |
|---|---|
| Conforme à A | C contient les octets de A et le contexte concorde |
| Déjà modifié | C contient déjà les octets de B |
| Valeur différente | Le contexte concorde, mais les octets diffèrent de A et de B |
| Ambigu | Les deux meilleurs scores ont cinq points d’écart ou moins |
| À vérifier | Le contexte est court ou le score inférieur à 85 % |
| Non localisé | Aucun emplacement convaincant |

Les voisins inchangés entre A et B comptent pour 80 points, la présence exacte des octets de A ou de B pour 20. Un score de 100 % ne garantit pas que la modification aura le même effet : les longueurs, pointeurs et sommes de contrôle ne sont pas recalculés. Chaque document est limité à 512 Mio et doit être entièrement mappé. La liste s’arrête à 100 000 changements. Au-delà de 64 Kio, la recherche s’appuie sur de courtes suites exactes et peut manquer une correspondance approximative.

## Comparaison à trois

**Outils → Comparer trois documents** compare A, B et C aux mêmes adresses, sans réalignement. Le même panneau sert au report : les deux premiers boutons changent de mode en gardant les sources. Les documents sont lus par blocs, sans limite de taille.

**Octets** colore les versions qui s’écartent des deux autres, ou les trois s’il n’y a pas de majorité. `--` indique un octet absent. **Écarts** et **Blocs communs** listent les plages, jusqu’à 100 000 chacune. **F6** et **Maj+F6** parcourent les écarts, **F4** et **Maj+F4** les blocs communs, et la plage est sélectionnée dans les trois onglets. **Blocs communs dès** règle leur longueur minimale.

Chaque taux A/B, A/C ou B/C rapporte les octets identiques à la même adresse à la taille du plus grand document de la paire, arrondi vers le bas. **Recopier l’écart** remplace la plage d’une version par celle d’une autre, à la même adresse et sans changer la taille. **Ctrl+Z** annule dans l’onglet modifié. Pour des versions décalées, utilisez le report ou la comparaison binaire.

## Correctifs binaires

Dans **Fichier → Correctifs binaires**, **Ctrl+Alt+I** prépare un correctif [IPS](https://ipsy.readthedocs.io/en/latest/index.html) ou [IPS32](https://pkg.go.dev/github.com/olsonb97/RomPatcher.go). **Ctrl+Alt+D** compare un fichier modifié de même taille au document actif et prépare uniquement les plages différentes. Vérifiez le nom de la destination, les octets avant et après ainsi que la variation de taille. Le format IPS ne contient aucune empreinte permettant d’authentifier le fichier d’origine.

**Appliquer** modifie le document en mémoire. **Ctrl+Z** annule toutes les plages en une étape. Le fichier sur disque ne change qu’à l’enregistrement. Pour partager les modifications en cours, exportez un correctif avant d’enregistrer le document. Le point de départ est sa dernière version enregistrée, ou le contenu initial pour un document sans nom.

Le lecteur vérifie les signatures, les adresses, les longueurs et le marqueur final. Il accepte les répétitions, les écritures successives sur une même plage et une taille finale facultative. Les extensions sont complétées avec des zéros. Les données doivent être continues. Les enregistrements se limitent aux 16 premiers Mio en IPS et aux 4 premiers Gio en IPS32. La limite est de 250 000 enregistrements ou plages importées. Une erreur ou une annulation interrompt la préparation sans modifier le document.

## Sommes de contrôle et empreintes

**Ctrl+Alt+K** ouvre les calculs sur le document, la sélection, une région à bornes inclusives ou du texte UTF-8. **Exclure** accepte par exemple `0x10..0x13, 64, @82`. Les adresses suivent la base affichée, le préfixe `@` désigne un offset physique. Les octets restants sont lus dans l’ordre, en sautant les trous et sans compter deux fois les exclusions imbriquées. Un seul parcours alimente les calculs cochés. On peut annuler la lecture puis copier un résultat ou le tableau tabulé.

**Calculs** regroupe 90 choix couvrant les [74 entrées du catalogue ImHex](docs/imhex.md#analyse). Tapez un nom ou une famille, par exemple `SHA-3`, `BLAKE2` ou `Murmur`. **Tous** et **Aucun** s’appliquent aux lignes visibles. **Usuels** rétablit les cinq choix initiaux. Les sommes, CRC et empreintes modernes côtoient les variantes historiques pour comparer des fichiers à des références anciennes.

- **Graine** accepte un entier décimal ou hexadécimal pour xxHash, Jenkins3 et Murmur. Chaque variante utilise les bits de poids faible correspondant à sa largeur de graine.
- **SipHash-2-4** accepte 16 octets hexadécimaux. Le champ vide utilise la clé de test publique `00 01 … 0F`.
- **HMAC** propose SHA-256, SHA-384, SHA-512 et SHA3-256. Entrez la clé en UTF-8 ou en hexadécimal. Les clés sont masquées et exclues des profils. **Effacer**, le chargement d’un profil et la fermeture de la fenêtre vident les champs.
- DEK, SuperFast, Jenkins3 et les deux Murmur2, marqués ¹, gardent toute l’entrée en mémoire. Pour ces cinq calculs, la limite est de 16 Mio après exclusions. Les autres calculs traitent les données par blocs.

Dans **Paramètres**, choisissez la précision des sommes, leur valeur initiale et le repli des retenues. Un dernier mot incomplet est complété par des zéros à droite dans le flux, avant prise en compte de l’ordre des octets, comme dans [010 Editor](https://www.sweetscape.com/010editor/manual/CheckSum.htm). Le CRC supplémentaire reprend 15 profils du [catalogue CRC RevEng](https://reveng.sourceforge.io/crc-catalogue/all.htm). Les paramètres sont modifiables de 1 à 64 bits. Entrez le polynôme direct sans son terme de plus haut degré, par exemple `0x1021` pour CCITT.

**Mémoriser** enregistre un profil nommé dans `checksums.json` avec les calculs, les paramètres, la portée et les exclusions. Le contenu du texte libre et les résultats restent en mémoire. Un changement de données ou de paramètres invalide le tableau.

## Tableaux de résultats

Les fréquences et les chaînes extraites partagent les mêmes commandes. Cliquer sur un en-tête pour changer le tri. **Colonnes** règle l’ordre, la largeur, la visibilité, les bases numériques et la précision des pourcentages. Le choix **Lignes** ou **Cellules** détermine comment sélectionner avec Maj et les flèches. Début, Fin et les touches de page déplacent la sélection. **Ctrl+A** sélectionne le tableau visible, **Ctrl+C** copie les valeurs séparées par des tabulations.

Le clic droit copie une cellule, une ligne, une colonne, la sélection ou le tableau. **Copier / CSV → Exporter en CSV** écrit les colonnes affichées et les lignes triées en UTF-8 dans un nouveau fichier. La limite est de 64 Mio. Les colonnes de texte des chaînes extraites contiennent les aperçus affichés.

**Importer des signets** accepte les résultats CSV de recherche avec `offset` et `length` en positions physiques. Pour les chaînes extraites, conserver **Adresse** et **Octets**. L’adresse tient compte de la base du document cible et le texte de la colonne **Aperçu** fournit le nom du signet. La limite d’import est de 16 Mio et 50 000 signets. Une plage invalide annule l’import entier.

## Fréquences et entropie

**Ctrl+I** ou **Outils → Fréquences et entropie** ouvre l’analyse de l’onglet actif. On peut recalculer sur la sélection et annuler sans modifier le document. Une édition invalide les statistiques de la révision précédente. Dans les images discontinues, seuls les octets mappés sont comptés.

Le tableau trie les valeurs par octet ou par fréquence. Cliquer sur une barre de l’histogramme retrouve sa ligne. Cliquer sur une ligne rejoint le premier octet correspondant. Survoler la courbe de Shannon indique l’intervalle, l’entropie et les proportions de zéros et d’ASCII imprimable. Un clic ou glissement sélectionne le bloc dans la grille.

**Réglages** choisit le type de valeurs et les bornes incluses. **Par octet** rétablit les 256 valeurs de 0 à 255. Pour analyser des mesures, choisissez un entier signé ou non signé sur 8, 16, 32 ou 64 bits, ou un flottant sur 32 ou 64 bits. Les types sur plusieurs octets proposent les deux ordres, celui de l’onglet par défaut. Les bornes entières acceptent aussi le préfixe `0x`. Pour les flottants, la plage initiale va de −1 à 1.

L’histogramme répartit les valeurs dans 1 à 4 096 classes. Les intervalles flottants incluent leur borne inférieure, le dernier inclut aussi sa borne supérieure. La lecture se fait par valeurs successives sans chevauchement, à partir du début de la sélection ou de chaque région mappée. Le pourcentage porte sur les valeurs retenues. Survolez le résumé pour voir les valeurs hors bornes, les flottants non finis et les octets incomplets. **Recalculer sur la même plage** conserve la plage initiale après un déplacement dans les résultats.

L’entropie et la **Synthèse** portent toujours sur les octets mappés de la plage entière. Une taille de bloc de zéro choisit la taille automatiquement, à partir de 64 octets. Le maximum de 1 à 262 144 blocs peut augmenter la taille effective. Chaque région exige au moins un bloc. Les projets conservent les réglages et la vue choisie.

La synthèse distingue sept catégories et donne la part d’ASCII imprimable, de l’espace à `~`. Les repères indiquent le minimum, le maximum et jusqu’à six pics et six creux locaux, classés à l’écran par adresse. La sélection des repères privilégie les plus grands écarts avec les deux voisins directs. Un plateau compte une fois et les comparaisons s’arrêtent aux trous. Cliquez sur un repère pour sélectionner son bloc. Une entropie élevée peut notamment provenir de données compressées ou de bruit et ne suffit pas à identifier un chiffrement.

### Cartes des octets

Dans **Ctrl+I → Cartes**, l’axe horizontal va de `00` à `FF` sur les deux cartes. Sur **Paires d’octets**, l’axe vertical donne l’octet suivant. Sur **Distribution superposée**, il indique la position dans les données mappées, réparties de haut en bas en 256 tranches. Plus une cellule est claire, plus elle est fréquente sur la carte. Survolez un point pour lire le nombre d’occurrences et l’adresse du premier exemple observé. Un clic sélectionne la paire ou l’octet dans la grille.

Par défaut, les cartes échantillonnent jusqu’à 65 536 positions par groupes répartis sur la plage. Chaque paire vient de deux octets voisins de la même région. **Tout → Appliquer** utilise l’ensemble de la plage, même si sa taille dépasse la limite. Le filtre linéaire lisse l’affichage. **Plus proche** conserve les pixels distincts. La luminosité et le filtre se règlent sans relire la source. Les comptes restent ceux de l’échantillon choisi.

## Barre d’état

Un clic sur l’adresse ouvre **Aller à**. En vue texte, un clic sur la ligne ou la colonne ouvre la saisie des coordonnées à partir de 1. Cliquer sur la taille du document ou de la sélection copie le nombre d’octets. Le clic droit donne accès à d’autres bases de numération. L’adresse de base, l’ordre des octets, le format de grille, les repères A et B et l’état du journal sont également interactifs.

La vue texte donne accès à l’encodage, à la largeur de tabulation, à la syntaxe et aux fins de ligne. Le choix de **CRLF**, **LF**, **CR** ou **NEL** agit sur les prochaines saisies. **Convertir le texte existant** permet de transformer les données déjà présentes. Le menu de syntaxe permet de corriger la détection automatique. La coloration lexicale intégrée reste disponible sans grammaire native. Elle applique les règles de chaque langage : en Markdown, les titres, le gras, les liens, les adresses, les citations et les blocs de code ; en HTML et XML, les balises et leurs attributs ; ailleurs, les mots-clés, les types, les constantes, les fonctions, les chaînes et les commentaires. Pour des raisons de réactivité, elle examine les lignes visibles et un contexte limité à 1 024 lignes visuelles et 262 144 colonnes. Un très long commentaire commencé en dehors de ce contexte peut être mal coloré.

## Impression et aperçu

**Fichier → Impression et aperçu…** ouvre une fenêtre détachable. Elle conserve une copie logique du document, de la sélection, de l’adresse de base et de la date, y compris les modifications en mémoire. Changer d’onglet ou poursuivre l’édition laisse cet aperçu intact. **Reprendre l’onglet actif** le met à jour. La grille imprimée présente les adresses, les octets et les caractères ASCII. Les lacunes sont indiquées par `??`.

- Dans **Mise en page**, choisissez le document ou la sélection, le format A3, A4, Letter ou Legal, puis l’orientation. Réglez la police Courier de 5 à 24 points, en gras ou en italique, les octets par ligne et les quatre marges en millimètres ou en pouces. Un message signale les lignes trop larges.
- Dans **En-tête et pied**, utilisez `{file}`, `{path}`, `{address}`, `{page}`, `{pages}`, `{date}` et `{time}`. Un clic sur un champ copie son code. Un champ vide libère la place correspondante sur la page. Les textes trop longs sont abrégés au centre. Les caractères absents de Windows-1252 sont représentés par leur référence numérique dans l’aperçu et le PDF.
- Les flèches et le numéro de page permettent de parcourir l’aperçu sans charger tout le document. **Ajuster** montre la page entière. Les autres niveaux de zoom permettent de la parcourir à la souris. **Pages** limite la sortie à un intervalle inclusif. Le numéro en pied reste celui de la page dans le document ou la sélection.
- **Copies** va de 1 à 99. **Assembler** donne par exemple les pages 1, 2, 1, 2 pour deux exemplaires de deux pages. Sans cette option, l’ordre est 1, 1, 2, 2. La limite par travail est de 4 096 pages, copies comprises, et de 64 Mio de PDF.

**Créer un PDF…** enregistre un nouveau fichier sans écrasement. Sous Linux, **Lister les imprimantes** interroge le service CUPS configuré via `libcups.so.2`. Choisissez la file puis cliquez sur **Imprimer** pour lui envoyer le PDF. L’annulation reste possible pendant la préparation des pages. Une fois transmis, le travail est géré par CUPS. Sous Windows et sur les postes sans CUPS, ouvrez le PDF dans un lecteur pour l’imprimer.

## Programmes externes

**Outils → Programmes externes…** ouvre la liste dans une fenêtre détachable. Cliquez sur **Nouveau**, donnez un nom au programme et choisissez le chemin absolu de son exécutable. Sous Windows, choisissez un fichier `.exe`. Le dossier de travail est facultatif. En son absence, le programme hérite du dossier courant d’HexaForge.

Saisissez **un argument par ligne**. Un chemin avec espaces reste un seul argument. Les guillemets saisis sont transmis littéralement. Les boutons sous le texte ajoutent un code sur une nouvelle ligne.

| Code | Valeur transmise |
|---|---|
| `%f` | Chemin du fichier associé à l’onglet actif, vide pour un document sans fichier. |
| `%c` | Position du curseur. |
| `%s` | Début de la sélection continue, vide en l’absence de sélection. |
| `%z` | Longueur de la sélection en octets, zéro en l’absence de sélection. |
| `%%` | Signe `%` littéral. |

Les positions sont physiques par défaut. **Ajouter la base aux positions** utilise l’adresse affichée pour `%c` et `%s`. **Valeurs hexadécimales** ajoute le préfixe `0x` aux positions et longueurs. Par exemple, pour transmettre un chemin et deux options, saisissez trois lignes.

```text
%f
--offset=%s
--length=%z
```

Vérifiez l’exécutable et l’aperçu avant de cliquer sur **Lancer**. HexaForge utilise directement le programme choisi et lui transmet les arguments affichés. L’application externe lit le fichier sur disque, les modifications en mémoire restent dans HexaForge. **Enregistrer** conserve la liste dans `programs.json`. **Rétablir la liste** annule les changements de configuration non enregistrés. L’ouverture de la fenêtre et l’import des préférences ne lancent aucun programme.

## Découpage et recombinaison

**Fichier → Découper et recombiner…** ouvre une fenêtre indépendante. Dans **Découper**, choisissez l’onglet actif pour inclure les modifications en mémoire ou un fichier sur disque pour utiliser ses octets enregistrés. La source doit être continue et non vide.

Choisissez un préréglage ou saisissez une taille en octets, par exemple `512 Kio`, `1,5 Mio` ou `4 Gio - 1`. L’aperçu indique le nombre de parties et la taille de la dernière. Le dossier de sortie doit être nouveau. Les fichiers sont numérotés dans l’ordre, à partir de `part.001`, avec davantage de chiffres si nécessaire. Une opération accepte jusqu’à 10 000 parties.

**Charger ces parties pour les recombiner** remplit la liste avec le résultat du découpage. Vous pouvez aussi utiliser **Recombiner → Ajouter…** avec d’autres fichiers. Sélectionnez une ligne puis **Monter** ou **Descendre** pour changer l’ordre. **Retirer** et **Vider** modifient uniquement la liste. Indiquez un nouveau fichier de destination et cliquez sur **Recombiner**.

Les écritures se font en arrière-plan par blocs de 1 Mio au maximum. Le résultat apparaît une fois l’opération terminée. Une annulation ou une erreur abandonne la copie temporaire. Une destination existante est refusée.

## Effacer un fichier par réécriture

Sous Linux et Windows, fermez d’abord les onglets qui utilisent le fichier. Ouvrez **Fichier → Effacer un fichier par réécriture…** et choisissez un fichier ordinaire modifiable. L’outil démarre avec un chemin vide. Il refuse les dossiers, les liens symboliques et les fichiers qui portent plusieurs noms sur le disque.

Cliquez sur **Vérifier le fichier…**. Contrôlez le chemin, la taille et le mode, puis recopiez le nom exact, extension comprise. **Retour** permet encore de changer de fichier. **Effacer définitivement** lance une opération irréversible, sans corbeille ni annulation. Le fichier reste ouvert entre la vérification et la confirmation. Si un autre programme le modifie ou le remplace, recommencez la vérification.

HexaForge remplit le fichier de zéros, synchronise les écritures et relit chaque bloc avant de le supprimer. Le **mode rapide** saute la relecture. En cas d’échec de la relecture, le fichier reste sur le disque, mais son contenu a déjà été réécrit. Sous Linux, le verrou est consultatif. Fermez les autres logiciels susceptibles d’écrire dans le fichier pendant l’opération.

**Limite importante** — La relecture vérifie les octets visibles par le système. Des copies peuvent subsister sur un SSD, dans les blocs conservés par le système de fichiers, dans les instantanés ou les sauvegardes. Le [manuel GNU Coreutils sur les limites de la réécriture](https://www.gnu.org/software/coreutils/manual/coreutils.pdf#page=141) détaille ces cas.

## Transferts et formats

Dans la barre d’état, **Système** ouvre le même sélecteur que **Édition → Presse-papiers**. Les commandes de copie, coupe, collage, copie formatée et collage spécial de l’éditeur utilisent l’emplacement choisi. Les petits champs de saisie gardent le presse-papiers du système. Au démarrage, la sélection revient sur **Système**. Seuls les réglages sont conservés dans `clipboard.json`.

- Les neuf emplacements internes conservent les octets par référence. **Ctrl+C** puis **Ctrl+V** dans la grille permet de déplacer plusieurs Gio sans les convertir en texte. La fermeture ou la modification de la source est signalée. Une écriture externe sur un fichier encore référencé peut empêcher le collage ou l’enregistrement.
- Les conversions en texte des emplacements internes sont limitées à 32 Mio en entrée et en sortie. La vue texte réencode le collage selon l’encodage de destination.
- Sous Linux, l’option **Sélection primaire et clic central** publie le texte sélectionné à la souris pour les autres applications. Elle est désactivée par défaut. Le clic central interprète le texte dans la colonne visée, indépendamment de l’emplacement actif.

**Édition → Copier sous** et **Fichier → Exporter → Exporter avec un format** partagent un aperçu de 384 octets. Choisir la sélection, l’octet actif ou le document entier. L’export traite la source par blocs et conserve le fichier précédent en cas d’annulation. Le début des vues peut être une adresse personnalisée. La largeur, l’espacement, la casse et les fins de ligne LF ou CRLF sont mémorisés par format dans `transfer.json`.

- La copie propose l’adresse, les octets en hexadécimal, décimal ou binaire, l’ASCII imprimable, une chaîne échappée, le texte UTF-8, UTF-16 LE ou BE et Latin-1. Le décodage remplace les séquences invalides. Un caractère nul exige une copie échappée ou un export.
- Les vues texte, HTML et RTF juxtaposent adresses, valeurs et caractères. Les tableaux d’octets couvrent C, C++, Java, Python, C#, JavaScript, Rust, Lua, Go, Crystal, Swift et Pascal.
- **Fichier → Importer des données textuelles** ouvre les octets décodés dans un nouvel onglet modifiable. L’import et le collage spécial détectent un tableau C ou Java et affichent les octets avant validation. Ils acceptent une seule déclaration de tableau d’octets, avec ou sans commentaires, ou des valeurs entre accolades avec choix manuel du langage. Les valeurs sont comprises entre −128 et 255. Les expressions et les tailles déclarées différentes du nombre de valeurs sont refusées. Ces deux commandes lisent aussi l’hexadécimal, le décimal, le binaire, le texte UTF-8, le [Base64](https://www.rfc-editor.org/rfc/rfc4648.html) et l’[UUencode](https://linux.die.net/man/5/uuencode). La taille maximale du texte d’entrée ou de la copie formatée est de 32 Mio. Le texte en sortie de fichier n’a pas cette limite.
- **Collage spécial → Limiter à la sélection** écrase uniquement les octets qui tiennent dans la plage. Si les données sont plus courtes, les derniers octets restent en place. Pour un seul octet, choisir une application unique ou le remplissage de la sélection. Le choix peut être mémorisé et modifié dans ce dialogue.
- **Édition → Transférer une plage** permet de choisir deux onglets, permuter les rôles et ajuster indépendamment les plages. L’insertion précède ou suit la plage de destination. Le remplacement peut modifier sa taille. L’écrasement part de son premier octet et reste dans le document. Une seule annulation dans la destination suffit, même après la fermeture de la source.

## Extraction de chaînes

**Ctrl+Maj+F** ouvre le panneau **Chaînes**. Choisissez l’encodage et la longueur minimale en caractères, puis **Extraire**. **Fin NUL** impose une terminaison par zéro sans l’inclure dans la sélection. **Classes** règle les lettres et accents, nombres, signes de ponctuation, symboles, espaces, tabulations et retours. Les régions disjointes sont examinées séparément. Pour les encodages UTF-16 et UTF-32, la première unité commence au début de la plage ou de la région.

Le filtre est une expression régulière appliquée à la chaîne entière. Par exemple, `Capteur .*` sélectionne les noms commençant par ce préfixe. L’analyse retient 10 000 lignes par défaut, au maximum 100 000, et compte les résultats suivants. Avec un filtre, les chaînes de plus de 1 Mio une fois décodées en UTF-8 sont signalées et ignorées.

Un clic sur l’adresse ou le texte sélectionne la chaîne dans le document. **Copier la chaîne entière** relit le texte complet dans la limite de 16 Mio. **Copier le symbole décodé** reprend le [décodeur de symboles](#convertisseurs) pour les noms C++ Itanium et MSVC, Rust et D de 4 096 octets au maximum. Une modification du document invalide les résultats.

## Expressions régulières

**Ctrl+Alt+F** ou le bouton `.*` de la recherche propose un mode binaire **Octets** et sept encodages. **Depuis sélection** échappe le contenu sélectionné pour le chercher littéralement. Le mode binaire accepte les octets arbitraires avec `\xFF`. Pour des captures de caractères et des conversions Unicode, choisir un encodage correspondant aux données. Les options règlent la casse, les ancres de ligne et les retours à la ligne dans le point.

**Remplacer** active l’aperçu. Le motif `(?P<nom>Capteur) ([0-9]+)` et le remplacement `\U${nom}\E-$2` transforment `Capteur 02` en `CAPTEUR-02`. Le modèle accepte `$0`, `$1`, `\1`, `${nom}`, `$$`, `\n`, `\r`, `\t`, `\x00`, `\U…\E`, `\L…\E`, `\u` et `\l`. Une valeur de remplacement vide supprime l’occurrence. Le clic sur un résultat, **F3** et **Maj+F3** déplacent la sélection. Toutes les substitutions d’un lot partagent la même opération d’annulation.

Le moteur travaille sur une plage continue de 64 Mio maximum, avant et après décodage. La somme des valeurs de remplacement est limitée à 64 Mio. Au-delà de 100 000 résultats, **Tout remplacer** est désactivé pour éviter un traitement partiel. Les plages plus grandes restent accessibles à la recherche classique par blocs.

**Jokers** interprète `?` comme un octet en mode binaire et un caractère en mode texte. `*` couvre de zéro à la limite réglée, entre 1 et 4 096 unités. Pour les signes littéraux, employer `\?` et `\*`. Le motif `Capteur ?? - P*ion` retrouve par exemple `Capteur 04 - Pression`.

## Recherche et remplacement

Les résultats du remplacement classique et des expressions régulières comportent des cases à cocher. Choisir les occurrences une par une ou avec **Tout cocher**, **Décocher** et **Inverser**. Le filtrage précède la résolution des chevauchements. Une recherche relancée réinitialise ce choix. Une liste tronquée ne permet pas de remplacer en lot.


Les **Options** autorisent les suffixes de type de 010 Editor. Par défaut, `453f,h` désigne deux octets, `0x100,i32` un entier signé, `42,ui16` un entier non signé, `2.5,f` un flottant simple et `2.5,lf` un double. Les entiers acceptent 8, 16, 32 et 64 bits. Les suffixes `,a`, `,u`, `,e` et `,s` choisissent Latin-1, UTF-16 dans l’ordre du document, EBCDIC IBM 037 ou l’encodage courant. Désactiver les suffixes pour rechercher une de ces fins de chaîne littéralement.

L’aperçu montre les 32 premiers octets des motifs convertis de 4 096 octets UTF-8 au plus, ainsi que les jokers par demi-octet. Pour les flottants, la **Tolérance** définit un intervalle absolu inclusif. Zéro demande une correspondance exacte des bits.

- **Hex** accepte `DE AD ?? ?F 3?`, les séquences sans espaces et les expressions mixtes comme `"PK" 03 04 u16le(20)`. Chaque `?` remplace un demi-octet. Les types `u8`, `i16`, `u32`, `i64` et leurs variantes signées ou non, ainsi que `f16`, `f32` et `f64`, acceptent les suffixes `be` et `le`.
- **Texte** prend en charge UTF-8, UTF-16 LE ou BE, Latin-1 et les 31 pages de codes de la vue texte. La recherche directe compare les octets encodés. Les expressions en mode texte imposent les frontières de caractères. Les options permettent d’ignorer la casse ASCII ou de reprendre les octets sélectionnés comme motif.
- **Options** permet une recherche au fil de la frappe après une pause de 220 ms. Choisir le sens et le départ au curseur ou à l’extrémité du périmètre. Désactiver la boucle pour arrêter la navigation au premier ou au dernier résultat. La sélection d’origine reste fixe jusqu’à sa désactivation ou à une modification du document.
- **Similitude** trouve aussi des occurrences approchées, de 50 à 100 % d’octets identiques, en hexadécimal comme en texte. Les jokers complets ne comptent pas et un octet en partie masqué compte pour un. L’occurrence a la longueur du motif : une insertion interne n’est pas réalignée. **Par score** classe les 4 096 meilleurs résultats, que **F3** parcourt dans cet ordre depuis le meilleur. **Par adresse** montre toute la liste. À 100 %, seul le motif exact est trouvé. Le réglage vaut aussi pour la recherche dans plusieurs fichiers, où le remplacement en lot exige 100 %.
- **Mots entiers** considère les lettres et chiffres Unicode et le tiret bas comme caractères de mot. Cette option tient compte des caractères voisins, même hors de la sélection.
- **Compter seulement** calcule le total sans conserver de liste d’adresses. La limite facultative garde les premières lignes dans l’ordre du fichier, indique le total et s’applique aussi à l’export. La recherche complète reste le réglage initial.
- **Nombre** recherche la représentation exacte ou un intervalle inclusif comme `-100..42`. Les entiers couvrent 8 à 64 bits, les flottants 32 et 64 bits. L’ordre des octets est partagé avec l’inspecteur. L’alignement se mesure depuis l’adresse zéro, même dans une sélection.
- **Remplacer** utilise le même format, sans joker ni intervalle. Une valeur vide supprime l’occurrence. La plage modifiée est sélectionnée et l’édition peut être annulée. **Puis précédent** et **Puis suivant** remplacent l’occurrence active et relancent la recherche dans le sens choisi. **Compléter par des zéros** conserve la largeur du motif et refuse les données trop longues.
- **Tout remplacer** traite les lignes cochées de la liste complète du document ou de la sélection d’origine. En cas de chevauchement, le sens choisi dans **Options** détermine quelles occurrences sont retenues. Un panneau compare les anciennes et les nouvelles adresses et valeurs. Un clic rejoint la plage résultante et **Ctrl+Z** annule tout le lot. Une liste tronquée doit être recherchée à nouveau sans limite avant cette opération.
- **Exporter** écrit toutes les pages en CSV, TSV ou JSON, avec le rang, l’adresse décimale, l’adresse hexadécimale et la longueur en octets. L’adresse hexadécimale est une chaîne pour rester exacte au-delà de 53 bits.

### Groupes et historique

Dans la barre **Ctrl+F**, **Historique** relance une requête avec ses options et son ordre des octets. Un remplacement mémorisé reste à confirmer. La croix oublie une entrée et **Effacer l’historique** vide la liste. Les 32 dernières requêtes distinctes de chaque document restent en mémoire, dans une limite cumulée de 8 Mio.

Dans **Occurrences**, **Conserver** crée un groupe. **Groupes** permet de comparer jusqu’à huit listes, de choisir leurs couleurs, de masquer un surlignage ou de replier une carte. Les barres représentent le nombre de débuts d’occurrence par portion du document. La ligne blanche indique l’occurrence courante. Cliquer sur la carte rejoint le résultat le plus proche. Cliquer sur le motif reprend sa liste, sa position et ses cases cochées sans relire le fichier. Toute modification du document retire les groupes et libère la sélection d’origine des requêtes mémorisées.

### Actions sur les résultats

Le menu **Actions** propose trois commandes pour les recherches classiques, les expressions régulières et les jokers de longueur variable. Elles prennent en compte toute la liste, même les lignes décochées pour un remplacement.

- **Créer une règle de surlignage** conserve le motif actif sur la grille et dans la vue texte. La règle est recalculée après les modifications, sur le document ou entre les adresses physiques de la sélection d’origine. **Ctrl+F → Options → Règles de surlignage** permet de nommer, colorer, désactiver ou retirer les règles de l’onglet, jusqu’à 16. Elles restent en mémoire.
- **Créer un signet par résultat** reprend les plages de la liste affichée sur toutes les pages. Un signet ne peut pas être vide. Si le total dépasserait 50 000 signets, aucun n’est ajouté. Les noms enregistrés indiquent le rang et l’adresse.
- **Supprimer des lignes…** conserve au choix les lignes avec ou sans résultat. La commande exige une liste complète et du texte valide dans l’encodage indiqué. Une occurrence sur plusieurs lignes les marque toutes. Le filtrage respecte les limites de la sélection d’origine, les séparateurs CR, LF, CRLF et NEL, ainsi que la marque d’ordre des octets. L’opération est limitée à 100 000 blocs de suppression et s’annule avec **Ctrl+Z**.

### Recherche dans un modèle

Dans **Structure** (**Ctrl+T**), le filtre porte sur les noms, chemins, valeurs, types et commentaires. Dès la saisie, choisir une de ces catégories ou garder **Tout**. **Aa** distingue les majuscules des minuscules. En mode **Tout**, `Largeur=16` ou `BMP.DIB.Largeur=16` exige le nom ou le chemin exact et la valeur affichée exacte. Pour chercher littéralement un signe égal, choisir une catégorie. **Entrée**, **Préc.** et **Suiv.** sélectionnent les octets du champ et changent de page si nécessaire.

### Recherche dans plusieurs fichiers

**Recherche → Rechercher dans les fichiers** accepte les motifs hexadécimaux, le texte et les valeurs numériques. Choisir les onglets ouverts, le projet actif ou un dossier. Les onglets ouverts sont lus avec leurs modifications, même lorsqu’ils font aussi partie d’un dossier. Les masques comme `*.bin;*.dat;!copie*` portent sur le nom et ignorent la casse. `?` remplace un caractère, `*` une suite de caractères et `!` exclut un masque.

La récursivité et le suivi des liens sont indépendants. Les liens ne sont pas suivis par défaut. Les dossiers de projet conservent leurs propres masques et limites de récursivité. Le parcours refuse de dépasser 100 000 entrées et 20 000 fichiers. La liste garde jusqu’à un million d’adresses au total. **Compter seulement** calcule les totaux sans index d’adresses. Les fichiers illisibles sont signalés, même si les fichiers sans résultat sont masqués.

La colonne de gauche regroupe les résultats par fichier. Cliquer sur une adresse à droite ouvre le document à l’occurrence. Le CSV contient les chemins absolus, les totaux, les adresses physiques décimales, la taille et les erreurs par fichier. Un CSV importé permet de naviguer vers ces adresses sans exécuter de nouvelle recherche. Les chemins sont ouverts uniquement sur demande. Les résultats d’un onglet sans chemin ne permettent pas de le rouvrir par CSV.

**Remplacer → Prévisualiser le lot** indique le premier emplacement, les octets avant et après, le nombre de remplacements sans chevauchement et la variation de taille par fichier. Une valeur vide supprime les occurrences. Le lot exige une recherche complète effectuée dans cette fenêtre. Il accepte jusqu’à 128 fichiers avec résultats, hors images mappées. Décocher les fichiers à exclure avant d’appliquer.

L’application prépare une seule opération annulable par onglet et laisse les fichiers sur disque intacts jusqu’à l’enregistrement. Le bilan signale les opérations ignorées, notamment si un fichier a changé depuis la recherche. **Restaurer le lot** annule chaque remplacement encore actif dans son onglet. Une modification ultérieure ou la fermeture de l’onglet empêche cette restauration. Si le fichier a déjà été enregistré, enregistrer de nouveau après restauration pour rétablir son contenu sur disque. Fermer le bilan laisse les historiques individuels accessibles avec **Ctrl+Z**.

### Règles de couleur

**Affichage → Règles de couleur** permet de nommer, activer et ordonner des règles. Chaque motif a sa couleur. La première condition vérifiée l’emporte. Les préréglages couvrent les zéros, les caractères de contrôle, le non-ASCII, les alphanumériques et les fins de ligne.

- Une **Expression** évalue l’octet `value` et son adresse physique `offset`. Par exemple, `value >= 0x80 && (offset & 1) == 0` colore les octets non ASCII aux adresses paires. Les entiers, comparaisons, opérateurs logiques et opérations sur les bits sont disponibles. Un calcul invalide ignore l’octet.
- Les autres motifs couvrent les séquences d’octets avec jokers, les mots de 16 bits LE ou BE, les intervalles d’octets inclusifs, le texte UTF-8 et les expressions régulières sur octets. Ces motifs sont réévalués en arrière-plan. Les regex reprennent la limite de 64 Mio et de 100 000 résultats. Chaque jeu accepte 24 règles et 48 motifs au total, dont 16 nécessitant une recherche.
- **Cet onglet** conserve les réglages en mémoire. **Ce fichier** écrit le chemin et les règles dans `profiles.json`. **Hériter du profil** retire cette personnalisation. Dans les profils (**Ctrl+Alt+E**), activer **Règles de couleur** pour définir les réglages hérités selon les masques de noms.

### Mini-carte du texte et visualisation

**Ctrl+Maj+M** affiche aussi une mini-carte en vue texte. Elle indique la zone visible, la coloration syntaxique et les règles de couleur. Un clic ou un glissement déplace le curseur. L’aperçu échantillonne les longs documents sur 512 lignes au plus. Les lignes repliées restent représentées.

**Outils → Visualiser les octets** ouvre une vue indépendante de la mini-carte. Régler les colonnes, le mode de couleur, la palette, le contraste et la luminosité. La molette déplace la vue. Le défilement automatique accepte une vitesse positive ou négative en lignes par seconde. Elle s’ouvre dans sa propre fenêtre. Un clic sur un point sélectionne ses octets, y compris les groupes RGB565 et RGBA8.

### Catalogues de constantes

**Recherche → Rechercher des constantes** reconnaît les en-têtes réunis dans [le catalogue intégré](examples/constantes/formats.json). **Catalogues…** permet de choisir plusieurs fichiers JSON. Chacun contient un groupe ou une liste de groupes. Voici un exemple de groupe.

```json
{"name":"Mesures","values":[{"name":"Vitesse","value":"u16le(513) 3?","desc":"Valeur suivie d’un indicateur"}]}
```

Le motif accepte des octets hexadécimaux, des jokers, du texte entre guillemets et des valeurs typées. Le champ `desc` est facultatif. L’alignement part de l’adresse physique zéro. La sélection cochée reste fixe pendant la navigation. Filtrer par groupe, nom, description ou octets effectivement lus, puis cliquer sur une ligne pour sélectionner la plage. L’export reprend les lignes filtrées.

Les catalogues sont limités à 4 Mio et 4 096 motifs au total. Le panneau signale toute liste partielle à la limite de 100 000 résultats ou de 8 Mio d’octets reconnus.

## Journal de diagnostic

**Fenêtre → Journal de diagnostic** affiche les 512 derniers événements de la session, les plus récents en premier. Chaque ligne indique le temps depuis le lancement, la gravité, le composant et le message. Le journal réunit notamment les ouvertures de fichiers, les commandes, les notifications et les résultats des tâches. Il est distinct du journal de récupération des documents.

Cliquez sur **Erreur** pour isoler les erreurs, puis sur **Avertissement** pour inclure aussi les avertissements. **Tous** réactive les quatre niveaux. La recherche filtre les composants et les messages sans tenir compte de la casse. Cliquez sur une ligne pour lire ses détails et la copier. Un message est limité à 4 096 octets. L’historique peut contenir des chemins locaux. Il reste en mémoire et **Effacer le journal** le vide pour tous les niveaux.

Sous Windows et Linux, le bandeau indique la mémoire résidente du processus et son pic. Le CPU apparaît après deux mesures, en pourcentage de la capacité des processeurs accessibles à HexaForge. La fenêtre actualise les compteurs une fois par seconde tant qu’elle reste ouverte. Un tiret indique une valeur indisponible.

## Tâches en arrière-plan

**Ctrl+Maj+J**, **Fenêtre → Tâches en arrière-plan** ou le bouton **Tâches** dans la barre d’état affichent les travaux en cours et les 32 derniers résultats de la session. Le suivi indique la durée, la progression et les demandes d’annulation. Survolez un échec pour lire le diagnostic. Une opération longue signale sa fin dans la barre d’état. Effacer les résultats conserve les travaux en cours. Cet historique reste en mémoire.

La fermeture attend les écritures, l’enregistrement du projet et la préparation des modifications en cours. Une recherche ou une analyse en lecture seule peut être interrompue en quittant.

## Rapport Markdown

**Fichier → Exporter → Rapport Markdown** écrit un fichier `.md` à partir de la révision active. Le chemin complet est facultatif. On peut joindre les signets visibles avec leurs notes, les champs et diagnostics du modèle à jour, les régions mappées d’un import ou les différences depuis le dernier enregistrement. L’export en arrière-plan est annulable.

La comparaison avant/après porte sur les mêmes offsets physiques. Une insertion peut donc faire apparaître des différences jusqu’à la fin du fichier. Le rapport affiche de 1 à 64 octets par plage, les 10 000 premières plages et le total. Les valeurs sont écrites en clair. Les textes des signets et des champs sont échappés pour ne pas devenir des liens ou des balises.

## Disques et volumes

**Fichier → Disques et volumes…** ou **Ctrl+P** puis `disques` ouvre une fenêtre détachable. Vous pouvez l’installer sur un autre écran et garder la grille sur le premier.

**Document actif** permet de créer une image brute du fichier, de la sélection ou d’une plage. **Tout le document** et **Sélection** remplissent les deux champs. Le début et la longueur se saisissent en octets ou en secteurs, à partir de zéro. L’aperçu indique les adresses physiques du premier et du dernier octet inclus. Lorsqu’une plage ne tombe pas sur des secteurs entiers, le passage en secteurs demande de ressaisir ses bornes.

Pour essayer sans ouvrir de support, ouvrez un fichier image, saisissez `1` et `3` en mode **Secteurs**, choisissez un nouveau nom, puis cliquez sur **Créer l’image**. Avec des secteurs de 512 octets, le fichier obtenu contient 1 536 octets, de `0x200` à `0x7FF` inclus. L’image conserve la version affichée du document au lancement de la copie, y compris les modifications en mémoire. La copie se déroule en arrière-plan. Un fichier existant, un trou, une erreur de lecture ou une annulation empêchent la publication de la destination. L’image ne contient ni en-tête ajouté ni métadonnées de session.

**Périphériques → Lister les périphériques** consulte les données du système à la demande. Les droits restent ceux de la session. Sous Linux, HexaForge utilise [lsblk](https://man7.org/linux/man-pages/man8/lsblk.8.html) avec la prise en charge de `--properties-by udev`. Sous Windows, il utilise les commandes PowerShell [Get-Disk](https://learn.microsoft.com/en-us/powershell/module/storage/get-disk), [Get-Partition](https://learn.microsoft.com/en-us/powershell/module/storage/get-partition) et [Get-Volume](https://learn.microsoft.com/en-us/powershell/module/storage/get-volume). Une partition Windows est lue à son décalage sur le disque physique. L’accès effectif est vérifié lors de l’ouverture.

**Droits d’accès** explique ce que demande la lecture directe sur le système courant. Sous Linux, la fenêtre distingue l’utilisateur effectif de `root` et vérifie le [droit de lecture effectif](https://man7.org/linux/man-pages/man2/access.2.html) de chaque périphérique identifié. Sous Windows, elle indique [l’élévation du processus](https://learn.microsoft.com/en-us/windows/win32/api/winnt/ns-winnt-token_elevation). L’ouverture du [disque physique](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-createfilew#physical-disks-and-volumes) requiert des droits administrateur, y compris pour une partition lue à travers ce disque. La mention [Restart as Administrator de 010 Editor](https://www.sweetscape.com/010editor/manual/EditingDrives.htm) est un repère pour les utilisateurs de cet éditeur. HexaForge ne demande aucune élévation.

**Lecture refusée** signale un problème de droits. **Support indisponible** indique que le périphérique manque ou que son identité n’a pas pu être confirmée. Utilisez **Actualiser** après un changement, ou ouvrez une image à laquelle vous avez accès.

**Ouvrir en lecture seule** vérifie de nouveau le support sélectionné, puis ouvre un onglet sans écriture ni enregistrement sur place. La navigation utilise le secteur logique du support. Pour une image cohérente, utilisez une source stable et choisissez un support de destination distinct. La lecture en direct ne fige pas les changements d’un disque monté. Les erreurs des secteurs illisibles sont conservées dans la grille.

Le panneau affiche les informations disponibles sur le système de fichiers, l’identifiant du volume, le numéro de série du disque, la taille et la géométrie. Pour les secteurs de démarrage [FAT](https://wiki.osdev.org/FAT), [exFAT](https://learn.microsoft.com/en-us/windows/win32/fileio/exfat-specification) et [NTFS](https://wiki.osdev.org/NTFS) reconnus, il complète ces informations avec la taille de grappe et le numéro de série du volume. Les pistes et cylindres déduits des champs du secteur de démarrage décrivent la géométrie déclarée par le formatage.

## Mémoire de test

**Fichier → Mémoire de test…** ouvre la carte des régions publiées par un programme de test. Chaque lecture crée un instantané en lecture seule. La carte indique le PID, le système, l’architecture, les modules, les tailles et les droits déclarés. Même si la région porte le droit `w`, aucune modification ne revient au programme.

### Essai sur une capture

Dans la fenêtre, cliquez sur **Ouvrir une capture…** et choisissez [station.hfproc](examples/sources/station.hfproc). La commande suivante ouvre la même carte et sélectionne les quinze octets des mesures.

```sh
./target/release/hexaforge --process examples/sources/station.hfproc -select:43:15
```

1. Les six régions contiennent 59 octets lisibles. **Tas** laisse deux lignes. La zone réservée est interdite. Cochez **Lisibles** pour ne conserver que **Mesures**.
2. Cliquez sur **Mesures**. L’adresse du processus `0x100002000` correspond à la position locale `0x2B`. Les positions locales commencent à zéro. Un octet non mappé sépare deux régions distantes. La grille distingue cet intervalle, une erreur de lecture et une lecture interdite d’un octet de valeur zéro.
3. Choisissez **Locales** et saisissez `0x2B` et `0x2F`. La fin est incluse. Le filtre par module accepte une partie du nom sans tenir compte de la casse. Les filtres limitent la liste et les exports. La grille conserve ses positions.
4. **Capture filtrée…** garde les propriétés et les adresses du processus pour les cinq octets retenus. À la réouverture, les positions locales sont recalculées. **Image brute…** concatène les plages lisibles par adresse croissante, sans en-tête ni remplissage. Les deux exports exigent un nouveau fichier et excluent les plages illisibles.

Le modèle [regions.bt](examples/models/regions.bt) affiche les correspondances dans la console. [Les fonctions 010](docs/modeles.md#régions-de-mémoire-de-test) se limitent à la plage d’analyse.

### Publication sous Linux

Dans un premier terminal, lancez le [programme de démonstration](crates/app/examples/processus.rs) avec `cargo run --locked -p hexaforge --example processus -- --publish`. Dans un second, lancez `./target/release/hexaforge --process 'Station 01'` ou utilisez le PID indiqué. Une deuxième instance du programme peut être jointe par son propre PID. **Nouvelle capture** ouvre un nouvel onglet. La touche Entrée dans le premier terminal arrête la publication, qui expire au bout de cinq minutes. Les captures déjà ouvertes restent disponibles.

Le programme choisit les seules régions qu’il transmet. HexaForge vérifie le compte et le PID de son interlocuteur sur une prise Unix privée. Le programme ne reçoit aucune adresse à lire. Une application sans publication reste inaccessible. Sur tous les systèmes, la commande `cargo run --locked -p hexaforge --example processus -- --output essai.hfproc` crée un exemple hors ligne. **Relire le fichier** recharge la capture depuis le disque.

### Format de capture

Une ligne JSON UTF-8 terminée par LF décrit le format `hexaforge-process-1`, le PID, le nom, le système, l’architecture et les régions classées par adresse croissante. Chaque région a un nom, un module facultatif, un type (`heap`, `module`, `stack` ou `data`), une adresse, une taille positive, des droits au format `rwx` avec des tirets pour les droits absents, et un état. Seules les régions d’état `data` fournissent des octets à la suite de la ligne, dans l’ordre de la carte. Les états `denied` et `error` réservent leur place dans la grille. Les limites sont de 1 Mio pour la ligne, 4 096 régions, 32 Mio de données et 256 Mio de positions locales, séparateurs compris. Les chevauchements, les dépassements d’adresse et les données manquantes ou excédentaires interrompent l’ouverture.

## Fichiers distants

**Fichier → Fichier distant SSH / SFTP…** ou **Ctrl+P** puis `sftp` ouvre une fenêtre détachable. Activez les [services en ligne](#services-en-ligne) et indiquez un hôte déjà vérifié dans [OpenSSH](https://man.openbsd.org/ssh). Vous pouvez aussi saisir un alias de votre [configuration SSH](https://man.openbsd.org/ssh_config). Laissez les champs utilisateur et port vides pour conserver ses valeurs. Le client `ssh` doit être disponible sur le système et pouvoir se connecter sans invite. Aucun mot de passe n’est demandé par HexaForge. La connexion utilise les réglages SSH du système, indépendamment du proxy HTTP de l’application.

- **Parcourir en SFTP** ouvre le dossier indiqué ou votre répertoire distant si le champ est vide. Cliquez sur **Parcourir**, filtrez les noms, puis double-cliquez sur un dossier ou un fichier. **Ouvrir la copie** lit le fichier sélectionné. Les noms doivent être en UTF-8. La liste accepte jusqu’à 10 000 entrées et 8 Mio de réponses. Le client utilise [SFTP v3](https://www.openssh.org/txt/draft-ietf-secsh-filexfer-02.txt) et vérifie la taille, le type et la date de modification lorsqu’elle est fournie.
- **Lecture SSH directe** accepte un chemin exact sur un serveur POSIX disposant de `wc` et de `cat`. Les caractères spéciaux du chemin restent littéraux. Le transfert doit fournir exactement le nombre d’octets annoncé. Un changement de contenu à taille constante peut passer inaperçu.

Chaque opération ouvre une connexion à la demande. Seuls les fichiers ordinaires de 512 Mio au plus sont acceptés. Les liens symboliques proposés dans la liste sont désactivés. Après 30 secondes sans progression, en cas d’erreur ou si vous annulez, la copie incomplète est abandonnée. Au-delà de 8 Mio, le transfert utilise un fichier temporaire local. L’onglet affiche le nom du fichier et l’hôte en lecture seule. **Enregistrer sous…** crée une copie locale. HexaForge ne renvoie aucune modification au serveur.

## GDB Server

**Fichier → Source → GDB Server…** affiche les registres généraux d’une cible de développement autorisée, déjà suspendue sur un serveur GDB local. Le mode **Hors ligne** bloque la connexion. Le serveur doit être réservé à cet essai. **Selon la configuration du serveur, la déconnexion peut mettre fin au programme cible.**

1. Pour essayer avec des données synthétiques, lancez `python3 examples/sources/registres.py` dans le dépôt. La [station](examples/sources/registres.py) indique son port local. Elle ne lance aucun autre programme.
2. Saisissez ce port et cliquez sur **Connecter**. La fenêtre indique l’heure de la lecture, le signal d’arrêt et la taille du bloc. Les quatre premiers octets de l’exemple valent `48 46 53 54`.
3. Cliquez sur **Relire les registres** ou cochez **Chaque seconde**. Les octets modifiés depuis la lecture précédente changent de couleur. Le compteur de l’exemple progresse à la position 4.
4. Cliquez sur **Figer dans un onglet**. La copie en lecture seule conserve la lecture choisie. **Enregistrer sous…** permet de créer un fichier complet sans écrire sur la cible. Si le serveur déclare des registres indisponibles, leurs octets apparaissent en `??`. La copie conserve ces erreurs et l’export brut est désactivé.
5. **Déconnecter** arrête le suivi et laisse la dernière lecture identifiée comme telle. Fermer la fenêtre ou passer hors ligne coupe également le lien. Arrêtez la station avec **Ctrl+C** dans le terminal.

La connexion TCP est limitée à `127.0.0.1` et au port indiqué. Le client utilise les paquets `?` et `g` du protocole distant GDB en mode d’arrêt global avec accusés de réception. Il vérifie la somme de contrôle et lit jusqu’à 64 Kio de registres dans l’ordre des octets de la cible. Les positions correspondent au bloc de registres transmis. HexaForge ne lance ni ne reprend l’exécution et n’envoie aucune commande de modification ou de lecture de la mémoire du processus.

## Réception UDP

**Fichier → Source → Réception UDP…** ou **Ctrl+P** puis `udp` ouvre la fenêtre détachable. Activez les [services en ligne](#services-en-ligne), puis cliquez sur **Écouter**. L’adresse proposée, `127.0.0.1`, reçoit uniquement les messages de cette machine. Le port `0` demande au système de choisir un port libre. Le numéro attribué s’affiche en haut de la fenêtre.

Pour une autre interface, saisissez son adresse locale IPv4 ou IPv6 et confirmez la réception depuis d’autres machines. Les adresses génériques sont refusées. HexaForge ne répond pas aux datagrammes. Leur livraison et leur ordre ne sont pas garantis.

La liste garde les 512 derniers messages dans une limite de 8 Mio. Chaque ligne affiche l’heure UTC de réception, la taille et l’adresse source. Le compteur indique le nombre de messages conservés sur le nombre reçu depuis le démarrage ou le dernier effacement. Cliquez pour voir les premiers octets. Un double-clic ouvre une copie indépendante en lecture seule, y compris pour un message vide.

**Arrêter** ou le passage hors ligne libère le port et conserve la liste. Une nouvelle écoute et la fermeture de la fenêtre effacent la liste. Les copies déjà ouvertes dans l’éditeur restent disponibles.

## Console série

Ouvrez **Fichier → Source → Console série…** ou tapez `console serie` dans **Ctrl+P**. La fenêtre peut passer sur un autre écran. Aucun port n’est ouvert au démarrage.

1. Pour essayer la console sans matériel, gardez **Boucle locale** (`loop`) et cliquez sur **Connecter**. Chaque envoi revient à l’identique. La simulation n’utilise aucun périphérique et ne simule ni temporisation ni erreurs de transmission.
2. Saisissez une ligne de texte UTF-8 ou cochez **Saisie hex** puis indiquez `48 46 00 FF`. Choisissez éventuellement **LF**, **CR** ou **CRLF**. **Entrée** ou **Envoyer** transmet le message, limité à 4 096 octets, fin de ligne comprise. Les boutons **EOT**, **ETX** et **SUB** envoient directement un seul octet, respectivement `04`, `03` et `1A`.
3. Les lignes **TX** indiquent les données envoyées, les lignes **RX** celles reçues. **Hexadécimal** modifie uniquement l’affichage. Désactivez **Défilement auto** pour relire les échanges. L’historique retient les 512 derniers Kio dans la limite de 4 096 lignes. Un compteur indique le volume retiré. **Effacer** vide l’historique et remet les compteurs à zéro.
4. **Ouvrir la réception** crée une copie des octets RX encore présents dans un onglet en lecture seule. La déconnexion et l’effacement de la console laissent la copie intacte.

Pour du matériel réel, cliquez sur **Détecter les ports** puis **Choisir…** ou saisissez le nom local, par exemple `COM12` sous Windows ou `/dev/ttyUSB0` sous Linux. Réglez le débit, les 5 à 8 bits de données, la parité, les bits d’arrêt et le contrôle de flux **RTS/CTS** avant de cliquer sur **Connecter**. Le réglage initial est 115 200 bauds, 8 bits, sans parité, un bit d’arrêt. Avec 5 bits de données, les choix sont 1 ou 1,5 bit d’arrêt. Avec 6 à 8 bits, choisissez 1 ou 2. Les modes dépendent du pilote [Windows](https://learn.microsoft.com/en-us/windows/win32/api/winbase/ns-winbase-dcb) ou [Linux](https://man7.org/linux/man-pages/man3/termios.3.html).

L’ouverture peut réinitialiser certains appareils. Les envois s’effectuent dans l’ordre et la file d’attente accepte 32 messages. **Déconnecter** et la fermeture de la fenêtre interrompent les échanges. Les octets en attente peuvent être perdus. Une connexion réussie commence un nouvel historique. Sous Linux, `python3 tools/test-serie-wine.py` vérifie le chemin Windows avec un pseudo-terminal relié à un port COM temporaire dans un profil Wine isolé.

## Source par commandes

**Fichier → Source → Source par commandes…** ouvre une copie locale de données fournies par des programmes de votre choix. Les programmes s’exécutent avec vos droits et leur comportement dépend de leur propre code. Vérifiez le chemin de chaque exécutable et ses arguments. Les commandes de cet onglet ne sont ni enregistrées dans le profil ni restaurées au démarrage.

Pour essayer avec cinq octets, placez-vous à la racine du dépôt et créez un nouveau dossier de démonstration. La commande refuse de réutiliser un dossier existant.

```sh
python3 examples/sources/station.py essai-station init
./target/release/hexaforge --wayland
```

1. Saisissez `Station` comme nom et `python3 examples/sources/station.py essai-station` comme **Programme commun**. Les chemins relatifs des arguments partent du dossier où HexaForge a été lancé. Si nécessaire, utilisez des chemins absolus entre guillemets. Sous Windows, indiquez le chemin de `python.exe`.
2. Cliquez sur **Exemple de commandes**. Pour une consultation seule, effacez les trois lignes facultatives. Cliquez sur **Vérifier les commandes…** puis **Lire dans un nouvel onglet**. Vous devez voir `48 46 01 D7 00`.
3. Si vous avez conservé les cinq commandes, remplacez `D7` par `E1` à l’adresse 3. **Ctrl+S** ouvre le récapitulatif. Seul **Confirmer l’écriture** transmet les modifications. Après relecture, `essai-station/station.hfm` contient `48 46 01 E1 00`.

| Ligne | Commande d’exemple | Contrat |
|---|---|---|
| Taille | `size` | Renvoyer le nombre décimal d’octets sur la sortie standard. |
| Lecture | `read {address} {size}` | Renvoyer exactement les octets demandés sur la sortie standard. |
| Écriture | `write {address} {size}` | Lire les octets bruts sur l’entrée standard. Sans cette commande, l’onglet reste en lecture seule. |
| Redimensionnement | `resize {size}` | Ajuster la longueur totale. Sans cette commande, la taille reste fixe. |
| Sauvegarde | `save` | Valider les changements après le dernier bloc si le programme l’exige. |

Laissez **Programme commun** vide pour saisir des commandes indépendantes. Les guillemets regroupent les arguments. HexaForge lance directement l’exécutable, sans interpréter les redirections ou les variables du shell. Les adresses commencent à zéro. Les deux valeurs sont décimales. Chaque commande doit terminer avec le code zéro en 12 secondes au maximum. Seules la taille et la lecture renvoient des données sur la sortie standard.

HexaForge limite la copie à 64 Mio et les blocs à 1 Mio. Il relit la source avant l’envoi et refuse d’écrire si elle a changé. Il agrandit d’abord si nécessaire, écrit les plages modifiées, réduit la taille en dernier, lance la sauvegarde éventuelle puis vérifie la totalité du résultat. Un autre programme peut encore intervenir pendant cette opération. **Une interruption ou une erreur peut laisser des modifications partielles sur la source externe.** Rouvrez-la pour vérifier son état. **Ctrl+Z** et **Ctrl+Y** agissent uniquement sur la copie dans l’éditeur.

**Enregistrer sous…** crée un fichier ordinaire et détache les commandes de cet onglet. L’enregistrement groupé et la fermeture proposent aussi une destination locale si la copie a changé. Ils ne déclenchent pas les commandes d’écriture.

### Écritures à taille fixe

Les deux essais ci-dessous utilisent **Source par commandes**. Choisissez un dossier neuf pour chacun. Les périphériques ouverts par **Disques et volumes** et les instantanés de **Mémoire de test** restent en lecture seule. L’essai sur support utilise une image ordinaire. Le programme de test en mémoire ne modifie que son propre tableau de mesures.

| Cible | Préparation depuis le dépôt | Programme commun | Octet à tester |
|---|---|---|---|
| [Image fixe](examples/sources/station.py) de 512 octets | `python3 examples/sources/station.py essai-image init-fixed` | `python3 examples/sources/station.py essai-image fixed` | `0x1FF` dans `station.img` |
| [Tableau en mémoire](examples/sources/memoire.py) de 16 octets sous Unix | `python3 examples/sources/memoire.py essai-ram serve --write` dans un autre terminal | `python3 examples/sources/memoire.py essai-ram` | `0x0F` dans le tableau |

Saisissez un nom et le programme commun, puis cliquez sur **Exemple à taille fixe**. Le formulaire renseigne uniquement la taille, la lecture et l’écrasement. Vérifiez les commandes puis ouvrez la copie. Les insertions et suppressions sont interdites. Remplacez le dernier octet par `E1`. **Ctrl+S** présente l’envoi à confirmer. Les deux programmes protègent leurs quatre premiers octets et refusent les écritures hors limites ou incomplètes.

**L’écriture externe est sans annulation.** Après confirmation et relecture, **Ctrl+Z** restaure le dernier octet dans l’éditeur. Rouvrez la source dans un nouvel onglet pour y retrouver `E1`. Le fichier image persiste. Le tableau disparaît quand vous appuyez sur Entrée dans le terminal du programme ou après cinq minutes. Sans `--write`, le programme en mémoire refuse toute écriture, même si une commande d’écriture est configurée. Pour une copie en lecture seule, laissez également vide la ligne **Écriture**.

## Réception locale de modèles

Ouvrez `examples/catalogue/thermo.hfm`, puis **Fichier → Source → Interface locale…** ou cherchez `interface locale` avec **Ctrl+P**. Le mode **Hors ligne** bloque l’activation. Si vous choisissez un autre mode dans **Réglages des services…**, la réception reste désactivée jusqu’au clic sur **Activer pour cette session**.

Cliquez sur **Copier la connexion** et lancez depuis le dépôt le client Python fourni.

```sh
python3 tools/envoyer-modele.py examples/models/transfert.hexpat
```

Collez la connexion à l’invite masquée. Elle contient un port temporaire sur `127.0.0.1` et un jeton de session. Gardez cette valeur privée, y compris dans l’historique du presse-papiers. Sans fichier, le client affiche simplement les commandes disponibles.

Vérifiez le texte reçu dans la fenêtre. **Refuser** libère la place pour la proposition suivante. **Ouvrir sans exécuter** place le texte dans un nouvel onglet Pattern non enregistré et désactive **Auto**. Vérifiez la cible `thermo.hfm` et appuyez sur **F5** pour lire la mesure. La console indique `Température · 21.5 °C`. **Arrêter**, fermer la fenêtre ou passer hors ligne supprime toute proposition en attente et révoque la connexion. Les onglets déjà ouverts restent disponibles.

## Serveur MCP en ligne de commande

Le serveur démarre uniquement avec `--mcp`, sans interface graphique ni port réseau. Le client communique par l’entrée et la sortie standard. La sortie d’erreur indique le nom et la version annoncés par le client, le protocole retenu et le nombre de sources partagées. Fermez l’entrée pour terminer la session.

```sh
hexaforge --mcp --share-read examples/catalogue/thermo.hfm \
  --allow-patterns examples/catalogue/thermo.hfm < examples/mcp/station.jsonl
```

Cette session d’exemple lit cinq octets, applique le modèle `transfert.hexpat` inclus dans la requête et renvoie la mesure brute `215` et sa conversion en degrés. Retirez `--allow-patterns` et son chemin pour vérifier que la lecture reste possible et que l’exécution est refusée.

Par défaut, aucune source n’est partagée. Répétez `--share-read CHEMIN` pour ouvrir jusqu’à 16 fichiers ordinaires en lecture seule. La première source est active. Chaque `--allow-patterns CHEMIN` doit reprendre exactement un chemin déjà partagé. Ce droit autorise le client à soumettre ses propres modèles Pattern autonomes sur ce seul fichier, sans confirmation supplémentaire. Les modèles n’ont accès ni aux autres sources, ni aux fichiers inclus, ni aux services réseau, ni aux fonctions natives. Les résultats restent séparés par source. Voir les [sept outils et leurs limites](docs/imhex.md#interfaces).

## Fichiers et historique

**Ctrl+Alt+Y** ou **Fichier → Source → Suivre le fichier en direct** surveille un fichier local en lecture seule. La taille, la date de modification et, sous Unix, l’identité du fichier sont vérifiées chaque seconde. HexaForge rouvre le fichier après un changement détecté et signale les interruptions. Le suivi reprend si le chemin redevient disponible. Il s’active sur un onglet sans historique d’édition pour préserver les annulations et rétablissements. **Arrêter le suivi** rétablit les droits d’origine. Un changement conservant les mêmes métadonnées peut passer inaperçu.


**Outils → Paramètres généraux → Fichiers et modèles → Ouverture** choisit entre accès direct par pages, copie complète en mémoire ou chargement en mémoire sous un seuil de taille inclusif. L’accès direct est le réglage initial. La copie en mémoire est annulable et conserve l’accès direct en cas d’annulation. Le réglage indépendant des modifications à l’ouverture permet de démarrer en lecture seule. Les changements restent locaux jusqu’à l’enregistrement dans les deux modes. **Alt+Entrée** indique le mode effectif.

Un fichier texte s’affiche directement en mode texte. HexaForge examine ses 64 premiers Kio : une marque d’ordre des octets ou un contenu UTF-8 sans caractère de contrôle suffit, quelle que soit l’extension. Un ancien fichier Latin-1 est reconnu si son extension est celle d’un texte. Au-delà de 64 Mio, l’ouverture reste hexadécimale. Décochez **Afficher les fichiers texte en mode texte** pour toujours commencer par les octets.

La même section règle les ouvertures en double. On peut activer l’onglet existant, créer une vue partageant le document ou refuser la seconde ouverture. Un chemin absent peut donner un brouillon en mémoire si son dossier existe. Le premier enregistrement propose le nom et le dossier dans le sélecteur. Les fichiers `.lnk` fournis à l’éditeur s’ouvrent comme des octets, éventuellement en lecture seule, ou sont refusés. HexaForge ne résout pas la cible des raccourcis Windows. Le réglage des alertes répétées permet de revoir l’avertissement après **Ignorer** si l’état sur disque change à nouveau. Le contrôle avant écriture reste actif.

Le menu contextuel d’un onglet et **Fichier → Source** permettent de choisir un nom temporaire dans la fenêtre, d’ouvrir le dossier ou de lancer l’application système sur le fichier enregistré. Cette dernière voit la version sur disque. Un nom d’onglet vide rétablit le nom du fichier.

Ces menus permettent aussi de copier le chemin et de renommer le fichier dans son dossier. Le renommage refuse les collisions, conserve les modifications en mémoire et met à jour les signets, les fichiers récents, les profils et le projet actif. Sous Linux, la mise à la corbeille exige un fichier sans modification en attente et une confirmation. Si le bureau refuse le déplacement (`gio trash`), le document reste ouvert. **Préparer un courriel** demande confirmation avant d’ouvrir la messagerie (`xdg-email`) avec le fichier enregistré en pièce jointe. HexaForge ne définit aucun destinataire et n’envoie rien.

**Alt+Entrée** ouvre les propriétés de la source. *Droits* affiche sous Unix le mode octal, les identifiants du propriétaire et du groupe, les droits de chaque classe et les bits spéciaux. Les ACL ou le montage peuvent restreindre les droits effectifs. *Attributs étendus* liste les noms accessibles sur les systèmes pris en charge, lit la valeur sélectionnée sur disque et propose une vue UTF-8 ou hexadécimale. **Actualiser** relit la liste. Une valeur ou une liste de noms est limitée à 1 Mio.

**Fichier → Exporter** écrit une copie du document ou de la sélection, sans déplacer le point de sauvegarde. La commande **Tout enregistrer** traite les onglets modifiés successivement. Un conflit ou une annulation interrompt la suite. Les onglets déjà enregistrés restent enregistrés.

Lors d’un enregistrement, HexaForge écrit un fichier temporaire dans le dossier de destination, le synchronise puis le relit par blocs de 1 Mio au maximum. Il compare la taille et l’empreinte SHA-256 des octets relus à celles du flux envoyé à l’écriture. Cette relecture prend la seconde moitié de la progression pour chaque fichier, y compris les copies de sécurité. Elle peut allonger l’enregistrement des grands fichiers. Vous pouvez encore annuler pendant cette étape.

Avant le remplacement, HexaForge contrôle de nouveau les droits d’écriture et vérifie si la source ou la destination a changé. En cas d’écart, d’erreur ou d’annulation, il laisse la destination en place. Les modifications et l’historique restent disponibles dans l’onglet.

**Fichier → Fichiers récents** conserve les douze dernières ouvertures, en distinguant les imports par régions. On peut retirer un chemin, vider la liste ou désactiver la mémorisation. Le mode **Lecture seule** bloque les modifications et les retours dans l’historique. Il reste possible d’enregistrer sous un autre nom.

Dans **Outils → Paramètres généraux → Fichiers et modèles**, on peut conserver la date de modification de la destination et activer une copie de sécurité avant remplacement. Ces deux options sont désactivées par défaut. La limite initiale de 256 Mio porte sur la taille de l’original. Au-dessus du seuil, l’enregistrement continue sans copie. Une limite de zéro autorise toutes les tailles. Le dossier et le traitement de l’extension sont réglables. Les collisions de noms entraînent une numérotation. Une erreur de copie interrompt l’enregistrement sans remplacer le fichier.

**Ctrl+Maj+H** ouvre l’historique. Un clic sur une ligne sélectionne la plage concernée, un double-clic restaure cette étape. Modifier une ancienne version remplace la branche suivante.

## Récupération

En cas de panique Rust, un diagnostic local remplace le précédent dans `recovery/last-incident.json` si le dossier est accessible. Il indique l’heure UTC, la version, le système, le fil d’exécution et la position dans le code. Il exclut le texte de la panique, les octets et les chemins des documents. Une tâche interceptée peut échouer sans arrêter l’éditeur. Au lancement suivant, la fenêtre de récupération indique l’incident une fois. **Fichier → Récupérer des documents** ou la palette permettent de le revoir et de le copier. Une coupure de courant ou un arrêt forcé du processus ne produit pas ce diagnostic.

Par défaut, trois secondes après la dernière modification, HexaForge écrit un journal local des changements dans le dossier utilisateur de données, sous `hexaforge/recovery`. Sous Linux, il se trouve dans `$XDG_DATA_HOME` ou `~/.local/share`. **Les données modifiées et les chemins y sont en clair.** Le statut indique quand la version courante est protégée. Une interruption avant cette indication peut faire perdre les dernières frappes. Un clic sur un échec relance la tentative.

Les fichiers conservés volontairement et les journaux automatiques disposent chacun de 40 emplacements et de 512 Mio par défaut. **Outils → Paramètres généraux → Fichiers et modèles → Récupération** règle le délai, l’activation, les deux quotas et le choix automatique de **Garder pour plus tard** à la fermeture. Une erreur de conservation laisse le document ouvert. Les anciens journaux ne sont jamais évincés pour respecter les quotas.

Au lancement ou dans **Fichier → Récupérer des documents**, sélectionner les entrées à restaurer ou à supprimer. La restauration vérifie l’intégrité du journal et la correspondance de la source avec sa taille, sa date et, sous Unix, son identité sur le disque. Si la source manque ou a changé, on peut examiner l’original séparément. La récupération ne modifie aucun fichier d’origine. Un enregistrement explicite reste nécessaire. La reprise inclut les modifications, les annulations et rétablissements depuis le dernier enregistrement, la position du curseur, le verrouillage et l’ordre des octets.

## Signets

**Ctrl+B** annote une position ou la sélection. Choisir la couleur du fond et du texte, le type et l’ordre des octets. Une plage contenant plusieurs valeurs du même type est lue comme un tableau. Activer **Suivre le curseur** pour observer les valeurs à la position courante.

**Ctrl+F2** pose ou retire un signet rapide. **F2** et **Maj+F2** parcourent les signets fixes dans l’ordre des adresses. **Alt+B** ouvre leur liste. Elle permet de filtrer, réordonner, masquer, verrouiller ou supprimer les annotations. Un clic sur le nom sélectionne la plage et le survol montre sa description en Markdown. Le formulaire propose un aperçu en direct. Le bouton **Vue** ouvre un instantané de la plage dans un onglet distinct.

Les signets fixes désignent des offsets physiques. Une insertion ne déplace pas ces repères. Les annotations des documents nommés et leurs chemins sont enregistrés séparément dans `bookmarks.json`, même si la liste des fichiers récents est désactivée. Le menu **Signets → Fichiers annotés** les retrouve. Pour un document sans nom, enregistrer le fichier afin de conserver ses signets.

**Signets → Importer des signets** accepte le CSV de 010 Editor et les fichiers ImHex `.hexbm`. La liste **Échanger** donne aussi accès aux deux exports. L’import ajoute les signets après validation de toutes les plages. Limites de 16 Mio par fichier et 50 000 signets après import.

- Le CSV utilise les offsets physiques, les noms de tableaux, les types, les couleurs de fond et de texte. La colonne `Value` reste vide à l’export, 010 Editor recalcule les valeurs sur ses propres octets. L’ordre des octets est celui de l’onglet à l’import. Notes, verrous, visibilité et suivi dynamique ne font pas partie des six colonnes.
- Le format ImHex conserve les notes, la couleur, le verrouillage, la visibilité et les identifiants uniques. Les adresses sont recalées selon la base enregistrée. Une extension `hexaforge` conserve le type, l’ordre des octets, la couleur de texte et le suivi entre deux ouvertures directes. Les autres lecteurs peuvent ignorer cette extension.

## Structure binaire

**Ctrl+Maj+I** ou un clic sur le format dans la barre d’état ouvre l’identification. Le programme local [file](https://man7.org/linux/man-pages/man1/file.1.html) reçoit sur son entrée standard les premiers 256 Kio contigus de la révision active, modifications comprises. Il consulte sa base Magic pour la description, le type MIME, les extensions et les codes Apple. Des signatures internes restent disponibles en son absence. Le résultat est indicatif, notamment pour les formats qui exigent un accès à la fin du fichier.

### Visualisation des champs

Dans **Structure**, faites un clic droit sur un champ ou sélectionnez-le puis ouvrez **Rendu…**. Vous pouvez afficher une couleur, une jauge ou un bouton sous sa valeur. **Grille hexadécimale** et **Entropie par blocs** ouvrent une fenêtre déplaçable sur un autre écran. Cliquez sur un bloc pour en sélectionner les octets dans le document puis sur **Voir dans la grille** pour retrouver la page correspondante.

**Séries numériques** représente les valeurs du champ sous forme de courbe, de nuage de points X/Y, de signal numérique ou de tableau. Cliquez sur un point puis passez au tableau pour retrouver son adresse, ses octets et sa valeur. L’[exemple de séries](docs/modeles.md#séries-numériques) fournit trois jeux de données.

**Image, audio, date et GPS** permet de décoder une image, de sélectionner les octets d’un pixel dans un bitmap brut, de lire un extrait PCM ou de comparer plusieurs interprétations d’un horodatage. L’[exemple multimédia](docs/modeles.md#images-audio-et-horodatages) comprend une seconde de silence. La lecture audio commence uniquement sur **Écouter**.

La vue [Coordonnées](docs/modeles.md#coordonnées-géographiques) affiche chaque paire latitude et longitude hors ligne. Si les services en ligne sont activés, **Rechercher l’adresse en ligne…** propose d’ouvrir la paire affichée dans Google Maps après confirmation. Le navigateur utilise ses propres réglages réseau.

**Maillage 3D** utilise le champ de positions XYZ et les tableaux associés du modèle. Faites tourner l’objet par glissement, ajustez l’éclairage puis cliquez sur une face pour retrouver ses indices dans la grille. L’[exemple de maillage](docs/modeles.md#maillage-3d) fournit une surface texturée.

Les rendus restent liés au résultat du modèle dans l’onglet actif. Une nouvelle exécution ou une modification du document les efface. L’[exemple de rendu](docs/modeles.md#rendus-de-champ) permet d’essayer ces commandes sans modifier le fichier.

### Graphe de données

Ouvrez **Outils → Graphe de données** et cliquez sur **Exemple** pour partir d’une sélection, ou sur **Ajouter un nœud** pour composer votre graphe. Glissez entre deux ports de même couleur ou cliquez sur chacun à son tour. Une sortie accepte plusieurs destinations. Chaque entrée reçoit une seule liaison. Seul le port **Retour** d’une boucle accepte un cycle.

Déplacez un nœud par glissement. Pour modifier une constante ou une annotation, sélectionnez-la, saisissez sa valeur sous le graphe puis cliquez sur **Appliquer**. Cliquez sur une liaison ou un nœud puis sur **Supprimer** pour le retirer. Les flèches d’annulation et de rétablissement conservent jusqu’à 32 étapes propres au graphe.

La molette zoome sous le pointeur. Glissez sur le fond pour déplacer la vue et cliquez sur **Centrer** pour retrouver l’ensemble. Le graphe reste disponible après fermeture de la fenêtre tant que son onglet est ouvert. Il est limité à 256 nœuds.

**Évaluer** lance un calcul sur la révision ouverte. **En continu** le relance après un changement de sélection, de document ou de calcul. Une erreur signale le nœud concerné et les sorties qui en dépendent. Les autres branches restent utilisables. Sélectionnez un nœud pour lire son résultat ou son erreur sous le graphe.

Pour lire une longueur calculée par un modèle, ouvrez [series.bin](examples/models/series.bin), appliquez [parametres.hexpat](examples/models/parametres.hexpat) avec **F5**, puis importez [sortie.hexnode](examples/graphes/sortie.hexnode) sur la cible. Cochez **En continu**. Le graphe lit les 16 premiers octets. Réglez ensuite [l’entrée du modèle](docs/modeles.md#entrées-et-sorties-du-modèle) `nombre` sur `4` et relancez le modèle. La longueur passe à 8.

Dans vos propres graphes, choisissez **Ajouter un nœud → Document → Sortie du modèle**, puis **Sorties** sous le graphe. Ce menu propose les noms déclarés avec `out` et leurs valeurs. Le fichier du graphe mémorise uniquement le nom de la sortie. Utilisez **Tampon vers entier** pour relier ce résultat à une entrée entière.

Pour essayer la surcouche, sélectionnez quelques octets dans la grille, ouvrez un graphe vide et choisissez **Exemple avec surcouche → Évaluer**. La colonne de gauche montre la plage inversée en vert. Survolez un octet pour le comparer à sa valeur d’origine. **Masquer** ou la fermeture du graphe retire cet aperçu. L’inspecteur, la copie, les modifications et l’enregistrement utilisent toujours les données du document.

Les positions sont des décalages en octets à partir de zéro, indépendants de la base d’affichage. **Extraire** exclut la borne finale. **Remplacer des octets** peut prolonger un tampon à partir d’une position existante. **Surcouche** doit tenir dans le document. Si des surcouches se recouvrent, le numéro de nœud le plus élevé a priorité. Chaque tampon est limité à 4 Mio et le calcul à 32 Mio de sorties binaires cumulées. Les nœuds de décodage acceptent du texte hexadécimal ou Base64.

**Arithmétique** accepte les entiers signés sur 128 bits, calcule la moyenne et la médiane des octets et arrondit les flottants. **Opérations sur les bits** traite les deux tampons jusqu’à la fin du plus court. Pour les décalages, le bit de poids faible du premier octet est le bit zéro. **Si** choisit un tampon selon que l’entier reçu est non nul ou nul.

**Exemple de boucle** double un entier six fois. La boucle part de **Initial** et remplace sa valeur par celle de **Retour** à chaque tour, de **Début** inclus à **Fin exclue**. Les opérations du retour peuvent utiliser les calculs, comparaisons et opérateurs logiques entiers. Le graphe effectue au plus 100 000 tours par boucle et deux millions d’opérations de boucle au total.

Pour comparer les fréquences, sélectionnez des octets et choisissez **Distributions → Évaluer** dans un graphe vide. Les trois vues montrent l’histogramme, les paires d’octets consécutifs et les fréquences par tranche du tampon. Double-cliquez sur une vue pour l’agrandir. Déplacez le pointeur pour lire un effectif ou la couleur d’un pixel.

L’exemple **Image** attend une sélection contenant une image PNG, JPEG, GIF, WebP ou BMP. Pour du RGBA brut, reliez la largeur et la hauteur au nœud **Image RGBA8**. Chaque pixel occupe exactement quatre octets. Les limites sont de 4 096 pixels par côté, de 4 194 304 pixels par image et de 16 rendus pour 32 Mio d’images et de compteurs par graphe.

#### Déchiffrer ses données avec une clé AES

Dans le graphe principal, choisissez **Ajouter un nœud → Cryptographie → Déchiffrer AES**. Reliez le tampon chiffré, puis sélectionnez le nœud et choisissez le mode et la longueur de clé utilisés pour vos données. Entrez votre clé au format hexadécimal dans le champ masqué et cliquez sur **Utiliser la clé**. Pour 128, 192 et 256 bits, il faut respectivement 32, 48 et 64 chiffres hexadécimaux.

| Mode | Entrées attendues en plus du tampon chiffré |
|---|---|
| GCM | IV de 12 ou 16 octets, étiquette de 16 octets et données associées (AAD) facultatives |
| CCM | Nonce de 7 à 13 octets, étiquette de 16 octets et AAD facultatives |
| CBC, CFB128, CTR, OFB | IV de 16 octets |
| ECB | Aucune |

GCM et CCM ne rendent aucun octet si l’authentification échoue. Les autres modes ne permettent pas de vérifier la validité du résultat. ECB et CBC exigent des blocs complets de 16 octets et conservent le bourrage. Un nonce CCM de 13 octets limite le message à 65 535 octets.

La clé saisie est propre au nœud. **Oublier la clé** et la fermeture du graphe effacent la saisie et retirent les résultats. Les exports et l’historique du graphe excluent cette clé. Les constantes et annotations sont enregistrées en clair. N’y inscrivez aucune clé. Pour importer un graphe ImHex, retirez les sources de clé et leurs liaisons avant de l’exporter.

Pour essayer sans donnée personnelle, importez [aes-gcm.hexnode](examples/graphes/aes-gcm.hexnode), sélectionnez le nœud AES et saisissez 32 fois la lettre `a` comme clé de démonstration. Après **Utiliser la clé → Évaluer**, le nœud de texte affiche `HexaForge OK`.

#### Échanger des graphes et des nœuds

Dans la fenêtre du graphe, **Graphe → Importer un graphe…** ouvre un fichier `.hexnode`. **Exporter le graphe…** préserve les sous-graphes et leurs connexions. L’import se fait en une étape annulable. L’export crée un nouveau fichier et refuse de remplacer un fichier existant. Les résultats, le contenu du document et la sélection en cours ne sont pas inclus. Les constantes et les annotations saisies font partie du fichier.

Pour créer un nœud réutilisable, sélectionnez plusieurs nœuds avec **Ctrl+clic** puis cliquez sur **Encapsuler la sélection**. Les liaisons avec le reste du graphe deviennent ses ports. Renommez le nœud sous le graphe, cliquez sur **Appliquer**, puis utilisez **Graphe → Exporter ce nœud…**. Dans un autre graphe, choisissez **Insérer un nœud…**. Il est également possible de créer les entrées et les sorties directement avec **Ajouter un nœud → Ports du sous-graphe**.

Essayez le [graphe de lecture](examples/graphes/lecture-selection.hexnode) sur une plage sélectionnée, puis cliquez sur **Évaluer**. Son [nœud de lecture](examples/graphes/lecture.hexnode) reçoit le début et la taille de la plage et fournit ses octets et leur nombre.

**Exporter pour ImHex…** déplie les sous-graphes et espace les aperçus, comme dans [cet exemple](examples/graphes/lecture-imhex.hexnode). Dans ImHex, ouvrez le document et utilisez **File → Import → Data Processor Workspace**. Cette commande évite la perte des liaisons des nœuds personnalisés constatée avec la version locale 1.39.0.WIP. Les types absents d’HexaForge et les références de ports invalides empêchent l’import. Les fichiers sont limités à 2 Mio et 256 nœuds au total, avec quatre niveaux de sous-graphes, 16 entrées et 16 sorties par sous-graphe.

### Classification locale

Dans **Ctrl+Maj+I → Magic et YARA**, ajoutez des bases ou des fichiers de règles de confiance, choisissez **Document** ou **Sélection**, puis cliquez sur **Analyser**. Les chemins restent attachés à l’onglet pendant la session. Le moteur travaille sur la révision ouverte, y compris les octets modifiés. Une modification ultérieure efface les résultats et le surlignage.

- **Magic** accepte jusqu’à quatre bases compilées `.mgc` de 64 Mio maximum chacune. La commande locale `file` doit être disponible et compatible avec la version de ces bases. Chaque base examine au plus les 256 premiers Kio contigus de la plage.
- **YARA** accepte jusqu’à 16 fichiers UTF-8 `.yar` ou `.yara` et 512 Kio de règles au total. Le moteur Boreal intégré isole les noms par fichier et désactive les inclusions. Il examine une plage continue de 64 Mio au maximum. Pour une sélection, les conditions utilisent le début de la sélection comme origine et sa longueur comme taille de fichier.
- Le moteur accepte jusqu’à 512 règles, 128 chaînes par règle et 32 768 plages au total. Une variable atteignant 4 096 occurrences ou une analyse dépassant huit secondes interrompt le calcul. Une erreur laisse la grille sans résultats partiels.

Essayez les [règles BMP, WAVE et PNG](examples/classification/formats.yar). Cliquez sur une règle pour voir ses variables et leurs plages aux adresses du document. Un clic sur une plage sélectionne ses octets. **Surligner** agit sur la grille et la vue texte, y compris lorsque la fenêtre est fermée. Les propriétés du document reprennent les résultats Magic et les premières règles reconnues.

### Catalogue de ressources

Ouvrez **Outils → Modèles et scripts → Catalogue de ressources** ou saisissez `catalogue` dans **Ctrl+P**. La fenêtre peut se déplacer sur un autre écran. Les **Exemples intégrés** sont disponibles hors ligne. Filtrez par type, catégorie ou auteur, ou recherchez un nom, une description, un masque ou des octets de signature. **Installés** limite la liste aux fichiers présents. **Plus récents** trie par date de publication. **Actualiser** relit la source et vérifie les fichiers locaux.

Pour essayer une mise à jour sans réseau, chargez [mesures-1.hfpkg](examples/catalogue/mesures-1.hfpkg), sélectionnez `capteur.hexpat`, puis **Installer**. Vérifiez le chemin et les permissions déclarées et confirmez. Recommencez avec `station.bt`. Chargez ensuite [mesures-2.hfpkg](examples/catalogue/mesures-2.hfpkg). **Mettre à jour** ne traite que le fichier choisi. **Tout mettre à jour** traite toutes les mises à jour complètes disponibles dans la source, y compris les lignes hors filtre. La confirmation en donne la liste. Une erreur laisse les autres mises à jour se poursuivre. L’arrêt prend effet entre deux fichiers. Appliquée avec **F5** aux octets `D7 00 B7 01`, la première version lit 215. La seconde lit également 439 pour l’humidité.

**Restaurer** remet la version précédente, y compris après **Désinstaller**. Le catalogue protège les fichiers ouverts dans l’éditeur, les fichiers préexistants hors catalogue et les modifications locales. Il signale les exemplaires venant des dossiers de ressources et ceux gérés par le système. Les modèles rejoignent le sélecteur après actualisation. Les autres fichiers restent disponibles dans leur dossier pour les outils qui savent les charger. L’installation ne lance aucun script, modèle ou programme et n’accorde aucune permission. Une empreinte conforme garantit la correspondance avec le manifeste. Vérifiez aussi l’origine du paquet.

#### Suivre les mises à jour

Dans **Suivi…**, cliquez sur **Reconstruire le catalogue local** pour retrouver les ressources présentes dans le profil, les dossiers de ressources et les répertoires système, ainsi que les installations dont une sauvegarde reste disponible. La reconstruction relit les fichiers et les reçus d’installation. Elle laisse les fichiers personnels en place. La fiche donne le chemin, l’empreinte locale et, quand elles sont connues, la version et les indications de l’en-tête du modèle ou du script.

Pour surveiller une source, indiquez un fichier local ou une adresse HTTPS directe vers un fichier `.hfpkg`, `.hflist` ou `.xml`. Cliquez sur **Vérifier et conserver une copie**. Une seule source est suivie à la fois. Après une vérification réussie, **Consulter la copie** rouvre le dernier contenu validé, même après redémarrage ou si la source disparaît. Le nombre de mises à jour indiqué dans **Suivi…** est celui relevé lors de la vérification. La consultation recalcule les états à partir des fichiers actuellement installés.

**Vérifier cette source chaque jour** est facultatif. HexaForge vérifie la source après 24 heures lorsqu’il est ouvert, ou au prochain lancement si l’échéance est passée. En cas d’échec, il conserve la dernière copie et attend une heure avant de réessayer pendant la session. Le mode **Hors ligne** suspend les requêtes HTTPS. Aucune mise à jour ne s’installe automatiquement.

Pour une adresse HTTPS, utilisez une URL sans identifiant, paramètres ni fragment. Elle est enregistrée dans le profil. Le téléchargement refuse les redirections et les réponses partielles. Les paquets et listes sont limités à 32 Mio, les contenus décompressés des paquets à 64 Mio. Le suivi XML lit uniquement le manifeste de 4 Mio au maximum. Pour utiliser son ZIP associé, ouvrez le fichier XML local directement dans le catalogue.

#### Échanger des listes de modèles et de scripts

Filtrez le catalogue, par exemple avec `bitmap`, puis choisissez **Listes… → Exporter une liste**. Donnez un nouveau nom en `.hflist`. Par défaut, la liste contient les fiches des modèles et scripts visibles. **Joindre les fichiers aux fiches** ajoute leur contenu, y compris les modifications enregistrées sur disque. En l’absence de copie locale, il faut une version complète dans la source. Vérifiez l’aperçu puis confirmez.

Pour consulter une liste sans écrire de fichiers, ouvrez-la directement avec **Parcourir…** dans le catalogue. Pour la copier, choisissez **Listes… → Importer une liste** et un dossier existant. Vous pouvez ignorer toutes les pièces jointes. Deux choix indépendants permettent de conserver ou de remplacer les fiches en double et les fichiers existants. L’aperçu détaille le sort de chaque élément avant confirmation.

Les fiches rejoignent `hexaforge.hflist` dans le dossier choisi. Les fichiers sont copiés à côté et les originaux remplacés sont sauvegardés dans un sous-dossier. Fermez les fichiers à remplacer dans l’éditeur. Si la destination change après l’aperçu, recommencez l’opération. La liste JSON est limitée à 32 Mio et 4 096 fiches. Les pièces jointes sont vérifiées par SHA-256 et limitées à 1 Mio par fichier et 20 Mio au total.

#### Suggestions à l’ouverture

À l’ouverture d’un fichier, HexaForge peut proposer les modèles disponibles dans le catalogue actif. Par défaut, il consulte les exemples intégrés. Quand le modèle déclare un masque de nom et une signature, les deux doivent correspondre. Un masque générique seul, par exemple `*.bin`, ne déclenche aucune proposition. Le bandeau indique le motif et permet de choisir entre les modèles compatibles. Avec un BMP commençant par `42 4D`, choisissez par exemple `bitmap.bt` ou `bitmap.hexpat`.

- **Installer…** ouvre la confirmation du catalogue. Vous gardez la main sur le lancement du modèle.
- **Plus tard** masque le bandeau jusqu’à l’ouverture de **Format et modèles suggérés** avec **Ctrl+Maj+I**.
- **Ignorer ici** écarte les propositions pour cet onglet.
- **Désactiver les suggestions** mémorise le choix dans le profil. Pour les retrouver, cochez **Suggestions à l’ouverture** dans le catalogue.

#### Comparer et fusionner les versions

Après avoir installé un modèle, modifiez sa copie locale, enregistrez puis fermez son onglet. **Actualiser** le signale comme **Modifié** et l’exclut de la mise à jour en lot. Sur une version complète, cliquez sur **Comparer…**. Les trois colonnes montrent le texte initial, votre copie et le texte du dépôt. Les flèches parcourent les passages différents. **Version précédente** permet de comparer avec la sauvegarde et de la restaurer.

Les changements indépendants se combinent automatiquement. Pour chaque conflit, choisissez **Local**, **Dépôt**, **Base** ou **Local puis dépôt**. Ce dernier choix concatène exactement les deux passages. **Appliquer la fusion** reste indisponible tant qu’un conflit subsiste. Vous pouvez aussi conserver le fichier local ou le remplacer intégralement par celui du dépôt. Toute écriture exige une confirmation.

Le catalogue garde une copie exacte du fichier local avant l’écriture et utilise la version originale du nouveau paquet comme base de la prochaine comparaison. Si la copie fusionnée contient des modifications personnelles, elle reste marquée **Modifié**. La fusion accepte les modèles, les scripts et les bibliothèques en texte UTF-8 de 1 Mio et 32 768 lignes au maximum.

Pour consulter un catalogue 010 Editor existant, choisissez `010Repository.xml`. Si le fichier `010Repository.zip` accompagne le manifeste, les versions complètes sont installables après contrôle de l’empreinte SHA-1 du manifeste. Dans **Historique**, le symbole Δ désigne un correctif différentiel. Pour ces versions, la fiche précise la version de départ requise. L’installation d’un correctif `.bdiff` reste indisponible. Choisissez une version complète en connaissance de sa date et de ses prérequis. Une entrée du catalogue ne garantit pas la compatibilité du langage avec HexaForge.

Le [format des paquets locaux](examples/catalogue/README.md) décrit les catégories, les limites et la structure d’un paquet. Les deux exemples et leur générateur ne contiennent que des modèles créés pour HexaForge.

### Préparer une ressource à partager

1. Dans **Outils → Modèles et scripts → Catalogue de ressources**, choisissez **Préparer un paquet…**, sélectionnez [thermo.bt](examples/catalogue/thermo.bt) puis cliquez sur **Préparer la fiche**.
2. Vérifiez le nom du fichier, la famille, l’auteur, la version, la date, l’objet et la catégorie. Complétez **Historique** avec les modifications de cette version. Vous pouvez préciser les prérequis, les autorisations et les critères de reconnaissance. Pour cet exemple, le masque `*.hfm` et les octets `48 46 01` correspondent à [thermo.hfm](examples/catalogue/thermo.hfm).
3. Cliquez sur **Vérifier le paquet**. Consultez **catalogue.json** et **Fichier joint**. Le paquet contient exactement la copie lue sur disque à la première étape. Pour prendre en compte des modifications ultérieures, utilisez **Modifier la fiche → Changer de fichier** et relisez le fichier.
4. Choisissez un nouveau fichier `.hfpkg`, cochez la confirmation, puis cliquez sur **Exporter le paquet**. **Ouvrir le paquet** permet de contrôler le résultat dans le catalogue. Le partage reste manuel. HexaForge n’envoie rien.

### Scripts 010

Ouvrez un fichier `.1sc` pour l’éditer en vue texte. **Outils → Modèles et scripts → Scripts 010**, également disponible avec **Ctrl+P** puis `scripts`, ouvre une fenêtre déplaçable sur un autre écran. Vous pouvez y créer un script et choisir la cible, la sélection éventuelle, les arguments et le seul modèle `.bt` autorisé pour cette exécution.

Pour essayer, ouvrez [paire.bin](examples/scripts/paire.bin), [permuter.1sc](examples/scripts/permuter.1sc) et [paire.bt](examples/models/paire.bt). Dans **Scripts 010**, choisissez ces trois onglets et saisissez `mesures` comme argument. **Exécuter le script** affiche les valeurs 9 et 5, le retour 9 et les octets avant et après. **Appliquer à la cible** permute les deux mesures en mémoire. **Ctrl+Z** annule l’ensemble en une étape. **Ctrl+S** enregistre le document actif.

L’ouverture seule d’un script ne l’exécute pas. Le [guide des scripts](docs/modeles.md#scripts-010) précise les fonctions prises en charge et les limites.

### Mes modèles et scripts

Dans **Outils → Modèles et scripts → Mes modèles et scripts**, installez [session.1sc](examples/scripts/session.1sc), puis choisissez **Définir…** et tapez un raccourci libre, par exemple **Ctrl+Maj+F7**. Cliquez sur **Enregistrer la règle**. Avec [paire.bin](examples/scripts/paire.bin) actif, ce raccourci ouvre la fenêtre **Scripts 010** et affiche la taille de la cible, 4 octets.

Vous pouvez aussi [classer les ressources et régler leur lancement](docs/modeles.md#règles-de-lancement). Les automatismes sont désactivés par défaut. Le **Journal des lancements** affiche les résultats et signale les sources qui ont changé depuis votre accord.

### Détection et choix des modèles

Dans la barre des onglets, **Modèle ▾** permet de choisir une source ouverte, récente ou installée. Le filtre recherche son nom. Les modèles sans signature figurent aussi parmi les modèles installés. **Actualiser** relit la bibliothèque et le dépôt local consulté. Depuis un onglet de modèle, **Cible ▾** fait le lien dans l’autre sens. **Sans modèle** retire l’association du fichier. Le panneau **Modèles** offre le même sélecteur lorsque la barre des onglets est masquée.

Le choix ouvre la source si nécessaire et conserve les modifications d’un modèle déjà ouvert. Vérifiez le code, puis lancez-le avec **F5**. Un changement de modèle depuis le sélecteur désactive **Auto**. Chaque cible conserve son association en session. Pour la retrouver à la réouverture, activez la mémorisation du modèle dans **Profils → Mémoire et associations**. Le dernier choix de fichier de modèle apparaît séparément si **Mémoriser les fichiers** est activé. Vider les fichiers récents efface aussi ce dernier choix.

Dans **Dossier de modèles**, choisissez un répertoire local ou placez vos sources dans `models` sous la configuration d’HexaForge. **Actualiser** relit les en-têtes des fichiers directs, hors liens symboliques, dans la limite de 2 048 entrées par dossier et de 128 lignes ou 16 Kio par source. Les fichiers `.bt` peuvent combiner les [masques et signatures de 010 Editor](https://www.sweetscape.com/010editor/manual/OptionsTemplates.htm) avec `// File Mask:` et `// ID Bytes:`. Les motifs `.hexpat` et `.pat` acceptent `#pragma MIME`, `#pragma magic [42 4D] @ 0` ou `#pragma filename`. Les critères retenus sont visibles à côté de chaque proposition. Ouvrir un modèle externe le charge dans l’éditeur sans l’exécuter. Les deux exemples de [bitmap](examples/models) permettent d’essayer cette détection.

**Ctrl+Maj+P** ouvre le panneau des modèles. Les fichiers UTF-8 `.bt`, `.hexpat` et `.pat` s’éditent dans la vue texte. Sélectionnez une cible puis **F5** pour appliquer le modèle. **Auto** réévalue le résultat après modification. Un bouton rejoint la ligne en erreur. Les expressions entières, fonctions de calcul, boucles, conditions et variables locales permettent de lire des structures de longueur variable. Les inclusions exigent un accord par fichier. Vous pouvez mémoriser la décision pour cette version du modèle. Le [guide des deux langages](docs/modeles.md) présente les limites et deux exemples, un BMP et une série de mesures.

**Ctrl+T** bascule entre l’inspecteur et l’arbre de structure. Le mode automatique reconnaît les signatures [BMP](https://learn.microsoft.com/en-us/windows/win32/api/wingdi/ns-wingdi-bitmapfileheader), [RIFF/WAVE](https://www.mmsp.ece.mcgill.ca/Documents/AudioFormats/WAVE/WAVE.html) et [ZIP](https://pkware.cachefly.net/webdocs/casestudies/APPNOTE.TXT). Pour analyser un fichier embarqué, sélectionnez ses octets puis cliquez sur **Sélection**. Les adresses de l’arbre restent celles du document entier.

**Modèles → Réglages** donne accès aux [préférences d’exécution](docs/modeles.md#réglages-dexécution), aux dossiers d’inclusion, aux [autorisations des modèles](docs/modeles.md#autorisations-des-modèles) et à la fenêtre de sortie. Essayez [console.bt](examples/models/console.bt) pour produire un message et un avertissement.

Lors d’une exécution manuelle, [journal.bt](examples/models/journal.bt) propose d’écrire une mesure dans un autre onglet et [bibliotheque.bt](examples/models/bibliotheque.bt) demande l’accès à deux fonctions Zstandard déjà liées à HexaForge. **Modèles → Réglages → Autorisations des modèles…** permet de bloquer chaque catégorie et de révoquer une décision. Les autorisations mémorisées ne s’appliquent jamais en arrière-plan.

Les [exemples de lecture et de traitement de chaînes](docs/modeles.md#lectures-et-chaînes-de-lapi-010) montrent comment examiner une instruction sans avancer, retrouver un numéro et formater un libellé de champ.

Dans un Binary Template, **Fonctions…** donne accès aux [392 fiches de l’API 010](docs/modeles.md#aide-des-fonctions-010). Utilisez **F1** sur un nom pour afficher sa signature et les limites du moteur. La [vérification par groupe](docs/modeles.md#vérification-des-fonctions-010) couvre 321 noms disponibles et 71 refus explicites. Le [bilan et le tri des octets](docs/modeles.md#bilan-et-tri-des-octets) se testent sur les cinq octets de `cafe.bin`.

Pour [extraire les colonnes d’un relevé](docs/modeles.md#extraire-les-colonnes-dun-relevé), ouvrez [releve.txt](examples/models/releve.txt) en vue texte et appliquez [releve.bt](examples/models/releve.bt). La console affiche la station, la température, la date et les options actives. L’exemple [dates.bt](examples/models/dates.bt) lit le même instant dans [horodatage.bin](examples/models/horodatage.bin) et le convertit aux formats DOS et Windows.

Le modèle [attributs.bt](examples/models/attributs.bt) illustre les [styles, placements et conversions de champs](docs/modeles.md#présentation-et-placement). L’exemple donne deux noms au même octet et permet de modifier une mesure exprimée dans une autre unité.

Le [préprocesseur 010](docs/modeles.md#préprocesseur-010) sélectionne les branches actives avant de demander les fichiers inclus. Essayez [conditions.bt](examples/models/conditions.bt) sur quatre octets et ouvrez **Console** pour lire son avertissement.

Le modèle [formats.bt](examples/models/formats.bt) associe des [chaînes UTF-8 et UTF-16, une date, un GUID, un flottant 16 bits et des instructions](docs/modeles.md#chaînes-dates-et-instructions). Le guide fournit les 36 octets à essayer.

Le modèle [positions.bt](examples/models/positions.bt) montre comment [retrouver une structure parente](docs/modeles.md#taille-et-position-des-champs), mesurer un champ et obtenir sa position dans la plage analysée.

Les [déclarations et paramètres Binary Template](docs/modeles.md#déclarations-et-paramètres) couvrent les fonctions à arguments facultatifs, les références aux entiers locaux et les structures paramétrées, locales ou récursives. [parametres.bt](examples/models/parametres.bt) illustre la différence entre les octets du document et un compteur en mémoire.

Les modèles `.bt` peuvent changer le [sens de lecture et le bourrage des bits](docs/modeles.md#ordre-et-bourrage-des-bits), associer des énumérations aux groupes de bits et désactiver les cases automatiques. L’[exemple sur trois octets](examples/models/bits.bt) montre des drapeaux à cheval sur deux octets.

Les modèles Pattern Language peuvent [choisir un format et reprendre une lecture tronquée](docs/modeles.md#choix-du-format-et-lecture-facultative). Pour essayer le décodage de texte et l’ordre des bits, appliquez [directives.hexpat](examples/models/directives.hexpat) aux octets `41 00 42 00 00 00 12 AB 07`. Le nom affiché est « AB ». La console donne le mode 11, le niveau 10 et la version 7.

Pour [décoder des données structurées](docs/modeles.md#données-structurées-et-chaînes-encodées), ouvrez [mesures.json](examples/models/mesures.json) et appliquez [mesures-json.hexpat](examples/models/mesures-json.hexpat) avec **F5**. Dans **Structure**, développez `mesures` et cliquez sur `[0]`. HexaForge sélectionne les trois octets de `-50`. **Console** affiche le nom du fichier, le capteur et la troisième mesure.

Dans un modèle Pattern Language, **Structure → Sections…** ouvre les [sections et fichiers virtuels](docs/modeles.md#sections-et-fichiers-virtuels). L’[exemple de paquet](examples/models/sections.hexpat) assemble une section en mémoire et permet de parcourir trois fichiers virtuels. Chaque extrait s’ouvre dans un onglet indépendant.

Pour [décompresser un bloc](docs/modeles.md#décompresser-un-bloc), appliquez [decompression.hexpat](examples/models/decompression.hexpat) à [mesures.json.zlib](examples/models/mesures.json.zlib). Dans **Structure → Sections…**, sélectionnez **mesures.json** et cliquez sur **Ouvrir en mémoire**. Les sept décompresseurs limitent la sortie à 8 Mio par appel. Le modèle peut fixer un plafond plus bas.

Les [structures à la demande](docs/modeles.md#structures-à-la-demande) réservent leur place dans le document et chargent leurs données à l’ouverture. Pour essayer les tableaux paginés et le regroupement des déclarations répétées, appliquez [pages.bt](examples/models/pages.bt) à une cible d’au moins douze octets. Le filtre et les exports portent sur les champs chargés.

Les [contrôles des modèles Binary Template](docs/modeles.md#contrôles-de-champ) permettent de cocher un bit, choisir une couleur ou modifier des drapeaux d’énumération dans **Structure**. La validation est annulable. L’[exemple sur douze octets](examples/models/controles.bt) montre aussi comment masquer et protéger des champs.

Après exécution, **Variables…** ouvre la [table des champs et variables locales](docs/modeles.md#variables-du-modèle). Elle se détache dans une fenêtre indépendante. On peut y choisir les colonnes et le format des entiers, rejoindre la déclaration ou la définition du type et suivre une valeur vers son adresse ou son secteur.

Un clic sélectionne le champ dans la grille. Déplacez le curseur pour retrouver le champ correspondant. Le survol affiche les bornes, le type et le commentaire. Le double-clic permet d’éditer les valeurs numériques dans l’ordre des octets du champ. Les modifications portent uniquement sur les octets du champ. Les tailles, sommes de contrôle et autres champs liés ne sont pas recalculés.

Dans **Structure**, le filtre recherche un chemin, un type, une valeur ou un commentaire. **Vue** permet d’afficher un arbre compact, la liste des chemins ou seulement les valeurs. Les pages comprennent 32, 128 ou 512 champs. Un clic droit copie les informations du champ et permet de garder un favori. Les chemins favoris sont enregistrés par famille de modèle dans `field-favorites.json`.

**Exporter** écrit l’ensemble du résultat en CSV, XML, JSON, YAML ou HTML, indépendamment du filtre et de la page. Les fichiers contiennent les adresses affichées et les positions physiques. Les champs de bits indiquent également leur origine et leur longueur en bits.

Le lecteur ZIP présente la structure des en-têtes sans décompresser les fichiers. ZIP64 et les archives multidisques ne sont pas pris en charge. La vue se limite aux 256 premiers blocs WAVE ou fichiers ZIP, avec un avertissement.

## Données discontinues

La grille affiche `00` pour une valeur nulle, `--` pour une plage non mappée, `XX` pour une plage à lecture interdite et `!!` pour un échec de lecture. Le survol et l’inspecteur indiquent la cause. Les lectures strictes refusent de compléter une zone manquante par des zéros.


**Fichier → Importer Intel HEX ou S-Record** ouvre une vue décodée en lecture seule. La commande `cargo run --release -- --records image.hex` fait de même. Par défaut, une ouverture ordinaire conserve le texte du fichier. Les lecteurs [Intel HEX](https://srecord.sourceforge.net/man/man5/srec_intel.5.html) et [Motorola S-Record](https://srecord.sourceforge.net/man/man5/srec_motorola.5.html) vérifient les longueurs et les sommes de contrôle. Ils rejettent les chevauchements.

**Fichiers et modèles → Intel / Motorola** règle l’import automatique pour les extensions `.hex`, `.ihex`, `.ihx`, `.srec`, `.s19`, `.s28`, `.s37` et `.mot`. La commande **Ouvrir sans import automatique** reste disponible lorsque cette option est active. Choisissez séparément l’unité des adresses de chaque famille, la valeur de remplissage éventuelle et le retrait du vide initial. Si la première adresse devient la base de l’onglet, le premier octet de données se retrouve à l’offset physique zéro.

**Fichier → Exporter → Intel HEX ou Motorola S-Record** prévisualise le document ou la sélection. Intel 8 utilise des adresses de 16 bits, Intel 16 un adressage segmenté sur 20 bits et Intel 32 des adresses linéaires sur 32 bits. S19, S28 et S37 utilisent respectivement 16, 24 et 32 bits. Indiquez la première adresse en octets. En [mode mots de 16 bits](https://www.sweetscape.com/010editor/manual/ImportExport.htm), les adresses écrites sont divisées par deux. Un début de région impair est refusé. Les compteurs de longueur restent en octets.

Par défaut l’export conserve les intervalles non mappés entre les régions. Le remplissage les matérialise dans le fichier produit, dont la taille peut alors augmenter fortement. Les adresses de démarrage et les en-têtes descriptifs de la source ne sont pas conservés. Les enregistrements Motorola de fin utilisent l’adresse zéro.

Le sélecteur de régions navigue entre les blocs de données. Les adresses absentes sont marquées `--`. La recherche et les valeurs de l’inspecteur ne traversent jamais une zone absente.

## Organisation

| Composant | Responsabilité |
|---|---|
| [core](crates/core/src/lib.rs) | Documents et révisions. Une table de pièces dans un arbre AVL persistant partage les plages inchangées entre les révisions. Le cache de lecture contient au plus 32 pages de 64 Kio par fichier source. |
| [editor](crates/editor/src/lib.rs) | Curseur, sélections, saisie, analyse des adresses et conversions de l’inspecteur. |
| [search](crates/search/src/lib.rs) | Recherche littérale par blocs de 1 Mio, avec recouvrement et annulation. |
| [models](crates/models/src/lib.rs) | Arbre de champs, adresses et diagnostics des modèles intégrés. |
| [app](crates/app/src/main.rs) | Fenêtre native, grille virtualisée, commandes, onglets, inspecteur et tâches en arrière-plan. |

Les positions et les numéros de ligne restent en entiers 64 bits. Les plages internes excluent leur borne finale. La grille ne convertit en coordonnées graphiques que les positions relatives à la fenêtre visible.

## Limites de cette version

- Les fichiers ordinaires sont pris en charge. Les modèles acceptent un sous-ensemble des deux langages. Les scripts restent à développer.
- La recherche accepte un motif de 1 octet à 1 Mio. Les occurrences sont paginées par groupes de 1 024. L’index en mémoire compresse les suites régulières.
- Le presse-papiers système accepte par défaut 16 Mio de données sources et 64 Mio de texte. On peut régler ces limites à 1–64 et 1–128 Mio. Il propose les octets bruts et du texte. Lorsque le service natif est indisponible ou que l’une des représentations dépasse 15 Mio, seule la version textuelle est proposée.
- L’historique complet est disponible pendant la session. Une insertion peut faire apparaître en surbrillance tous les octets décalés, car la comparaison porte sur les mêmes adresses dans la dernière version enregistrée.
- L’[enregistrement](#fichiers-et-historique) nécessite de la place pour la copie et le droit d’écrire dans le répertoire. La relecture contrôle les octets renvoyés par le système, qui peut utiliser son cache. Les permissions ordinaires de la destination sont reprises. Les liens physiques, attributs étendus et ACL ne sont pas préservés par le remplacement.
- Une écriture externe sur le même fichier peut rendre les pages en cache périmées. En cas d’alerte, vérifier la source avant de recharger. Le rechargement abandonne l’historique et les modifications locales.

## Validation

```sh
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
cargo test --locked -p hexaforge --test large_file -- --ignored
```

La dernière commande est volontairement séparée. Elle crée un fichier creux de 5 Gio dans le répertoire temporaire, recherche un motif qui traverse la borne de 4 Gio, effectue trois éditions, les annule puis rétablit la première. Elle rouvre la copie enregistrée et la compare intégralement à l’original en tenant compte des quatre octets modifiés. Un autre test recherche tous les octets nuls dans 5 Gio de zéros. Sur un système de fichiers sans prise en charge des fichiers creux, prévoir de la place pour les fichiers temporaires.

Sous Linux, les contrôles X11 couvrent un écran virtuel à 100 % et à 150 %, l’ouverture par dialogue, le dépôt de deux chemins avec espaces et le transfert binaire vers GTK.

Sous Wayland, le test suivant répartit l’éditeur, le journal et **Sélection décodée** sur trois écrans virtuels de PackArch à 100 %, 100 % et 150 %. Il contrôle l’écran et l’échelle de chaque outil, puis ferme les fenêtres une à une. Il utilise un profil temporaire et le rendu logiciel de Mesa. La variable `PACKARCH_BIN` permet de choisir le compositeur à tester.

```sh
cargo build --locked --release -p hexaforge
tools/test-fenetres-packarch.sh
python3 tools/test-installation.py
```

Le test d’installation utilise un compte simulé et `gio`. Il vérifie la reprise, les associations et la transmission de plusieurs fichiers au lanceur.

Le déplacement entre deux écrans à 100 % et 150 % a aussi été vérifié avec la correction de rendu de PackArch. Sur PackArch 1.4.24 d’origine, les fenêtres aux coins arrondis peuvent présenter un contenu agrandi et coupé sur l’écran à 150 %.
