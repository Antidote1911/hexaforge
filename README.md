# HexaForge

Éditeur hexadécimal natif en Rust et egui, avec grille sombre, onglets, recherche et inspecteur modifiable. La [feuille de route](TODO.md#route) suit les fonctions recensées dans [010 Editor](docs/010-editor.md) et [ImHex](docs/imhex.md).

## Lancement

Utiliser Rust stable 1.95 ou plus récent et Cargo. La version Linux utilise OpenGL, X11 ou Wayland. Les commandes se lancent à la racine du projet.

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
```

Sous Unix, chaque lancement avec `--single-instance` transmet les chemins absolus et les positions à la fenêtre de ce mode si elle existe. Le canal local est dans un dossier privé du compte utilisateur. Sans cette option ou avec `--new-instance`, l’application démarre séparément. Le séparateur `--` permet d’ouvrir un nom commençant par un tiret.

## Accueil et démarrage

L’accueil permet d’ouvrir, de créer ou de déposer des fichiers et des projets. **Échap** revient à la grille. Le menu *Aide* permet de retrouver l’accueil depuis un onglet. **F1** ouvre le manuel consultable hors ligne, avec un filtre par chapitre, des [exercices](docs/tutoriels.md), la [documentation des modèles](docs/modeles.md) et les [notes de version](docs/versions.md). L’onglet *À propos* donne la version et les licences déclarées des dépendances. Le fichier intégré `docs/licences.tsv` est produit par `python3 tools/licences.py` à partir des métadonnées Cargo de la cible locale.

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

Un clic droit sur une barre, l’icône de réglages à droite ou **Affichage → Barres d’outils et menus** ouvre les préférences. **Nouvelle** crée une barre sans commandes et **Dupliquer** reprend celles de la barre courante. Nommez chaque barre, choisissez sa position, la taille des icônes et l’affichage facultatif des libellés. Filtrez les commandes, cochez les boutons et déplacez-les avec les poignées ou les flèches. Le menu **Affichage** permet de retrouver une barre masquée.

Dans **Menus et clic droit**, modifiez le contenu des menus contextuels de l’éditeur et des onglets. Un nouveau menu peut aussi rejoindre la barre de menus ou un des menus principaux. Saisissez un même nom de sous-menu pour y regrouper plusieurs commandes. **Appliquer** enregistre les barres et les menus dans `hexaforge/toolbar.json`. Les fichiers de configuration des versions à barre unique restent lisibles.

**Affichage → Raccourcis clavier** filtre les commandes par nom ou par combinaison. Le bouton **+** ajoute un raccourci à une commande. Les affectations de grille sont inactives dans les champs de saisie. Les conflits sont signalés avant validation. La croix retire une combinaison et Échap annule la capture. **Modifiés** affiche les commandes personnalisées, repérées en orange. Rétablissez une commande ou réinitialisez toute la liste. Les réglages sont conservés dans `shortcuts.json`. Les infobulles et la palette reprennent les combinaisons supplémentaires. Les raccourcis indiqués ici sont ceux du premier lancement.

## Palette et calculatrice

**Ctrl+P** retrouve une commande ou une vue par son nom. Utilisez les flèches et Entrée ou cliquez sur une ligne. Tapez `@mes` pour filtrer les onglets, `>0x1B0` pour rejoindre une adresse ou `=1,5 Mio + 0x200` pour calculer une taille. **Ctrl+Maj+K** ouvre directement la calculatrice.

Les expressions acceptent les entiers binaires, octaux, décimaux et hexadécimaux, les parenthèses ainsi que les opérateurs `+ - * / % << >> & | ^ ~`. Les opérations utilisent des entiers signés de 128 bits avec contrôle de dépassement. Séparez les unités du nombre par une espace. Les multiples décimaux vont de ko à To et les multiples binaires de Kio à Tio. Une fraction doit donner un nombre entier d’octets.

Les variables `offset`, `adresse`, `taille` et `selection` suivent le document actif. Entrée mémorise le résultat dans l’historique des 32 derniers calculs de la session. Réutilisez-le avec `ans + 32 Kio`. Cliquez sur une conversion pour la copier. Les largeurs de 8, 16, 32 et 64 bits représentent les valeurs négatives en complément à deux et signalent les valeurs hors limites.

## Édition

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

**Nombres** propose les bases 10, 16 et 8 et ajoute les entiers de 24 et 48 bits. Le clic droit masque, déplace ou copie une ligne et permet de suivre une adresse ou un numéro de secteur valide. **Options** rétablit les lignes, filtre les tailles selon la sélection et peut complémenter chaque octet ou renverser ses bits. L’édition d’une interprétation ainsi transformée applique la transformation inverse avant l’écriture.

**Dates** distingue la [date et l’heure DOS](https://learn.microsoft.com/en-us/windows/win32/sysinfo/ms-dos-date-and-time), les secondes Unix signées sur 32 ou 64 bits, [FILETIME](https://learn.microsoft.com/en-us/windows/win32/sysinfo/file-times) et [OLETIME](https://learn.microsoft.com/en-us/dotnet/api/system.datetime.fromoadate). Les instants Unix et FILETIME sont exprimés en UTC. Le champ de format accepte par exemple `%d/%m/%Y %H:%M:%S`.

**Texte** sépare caractère, point de code et chaîne en UTF-8, UTF-16 et UTF-32. L’ordre choisi s’applique aux unités de 16 et 32 bits. Le dernier champ accepte un nom d’encodage comme `windows-1252` ou `shift_jis`. L’aperçu lit jusqu’à 96 octets contigus.

**Formats** présente les GUID, booléens, LEB128, bfloat16, FP24 à sept bits d’exposant, [long double x87 sur dix octets](https://docs.oracle.com/cd/E19957-01/806-3568/ncg_math.html), virgule fixe paramétrable, RGB565 et RGBA8. Les valeurs étendues qui ne tiennent pas dans l’affichage décimal court emploient une mantisse hexadécimale et un exposant binaire exacts.

**Instruction** utilise [Capstone](https://docs.rs/capstone/0.14.0/capstone/struct.Capstone.html) pour lire une instruction à l’adresse affichée. Les lignes montrent x86 32 et 64 bits, ARM 32 bits, Thumb et ARM 64 bits. Choisir la notation Intel ou AT&T pour le x86. Le réglage d’ordre des octets concerne ARM et Thumb. Une instruction invalide ou incomplète donne un tiret. Le clic droit sélectionne les octets de l’instruction. Le décodage ne choisit pas automatiquement l’architecture.

Pour un modèle personnalisé, **Source** dans l’inspecteur ou l’arbre retrouve l’onglet du modèle et peut rouvrir le fichier s’il a été fermé. En cas d’erreur d’évaluation, **Ligne** sélectionne le texte incriminé. Quand une inclusion autorisée est en cause, la commande ouvre le fichier inclus à sa propre ligne. Elle ne relance pas le modèle.

**Modèle** remplace les interprétations génériques par les champs de la structure au curseur. Le choix du modèle est partagé avec l’arbre. Les champs du modèle utilisent directement les octets du document. Les réglages de l’inspecteur restent propres à l’onglet dans la session.

## Vues et groupes d’onglets

Le menu **Fenêtre** liste les vues par groupe. **Ctrl+Alt+T** duplique la vue active, **Ctrl+F7** la scinde à droite et **Ctrl+F8** en bas. **Ctrl+F6** parcourt les vues dans l’ordre des onglets et **Ctrl+Maj+F6** remonte la liste. Une vue peut afficher le texte avec **Ctrl+E** pendant qu’une autre affiche les octets. Les vues ont leur propre curseur, sélection et défilement. Les modifications, l’historique, les signets et le fichier restent communs.

Faites glisser un onglet devant un autre ou sur un éditeur pour le déplacer. **Ctrl+Alt+X** le détache. La séparation se déplace à la souris et un double clic rétablit deux volets égaux. *Synchroniser le défilement* aligne les volets visibles sur le premier octet affiché, dans la limite de leurs lignes et de leurs tailles. **Ctrl+F10** réunit les groupes en conservant toutes les vues.

**Ctrl+W** ou un clic central ferme une vue. La fermeture de la dernière vue d’un document modifié demande une confirmation. La session accepte jusqu’à 64 vues supplémentaires, avec deux groupes ancrés et plusieurs groupes flottants. Les vues supplémentaires sont temporaires.

### Fenêtres détachées

**Fenêtre → Réglages des fenêtres** choisit le titre, la position initiale et le type de fenêtre. Le mode intégré garde les groupes dans l’application. Le mode système permet de les déplacer sur un autre écran. La croix d’une fenêtre détachée ramène ses vues dans le groupe principal. Les commandes et les confirmations restent dans la fenêtre principale. Pour détacher à la souris, déposez un onglet en dehors des barres d’onglets et des éditeurs, par exemple sur la barre d’outils.

Les règles de `windows.json` s’appliquent aux prochaines ouvertures. Elles acceptent plusieurs masques de noms, par exemple `*.bt;*.hexpat`, sans tenir compte de la casse. Le premier masque compatible détermine le groupe. Un second volet suppose qu’un premier document soit ouvert. L’emplacement et la visibilité dans la barre des tâches sont soumis au gestionnaire de fenêtres. Sous X11, une fenêtre masquée dans la barre est déclarée comme utilitaire. Wayland peut ignorer ces demandes.

## Espaces de travail

**Ctrl+Alt+W** ouvre l’éditeur de dispositions. L’ordre des panneaux va du bord extérieur vers la grille. L’explorateur et l’inspecteur peuvent s’ancrer à gauche ou à droite. Les bandeaux de modèles et d’identification, la comparaison, l’analyse, les recherches, les signets et l’historique s’ancrent en haut ou en bas. Chaque panneau peut flotter dans la fenêtre principale. Si la place devient insuffisante, un panneau peut flotter temporairement pour laisser la grille accessible.

Créer ou dupliquer un espace, régler son nom, ses dimensions et les panneaux visibles puis choisir *Appliquer*. Le menu *Affichage → Changer d’espace* bascule entre les dispositions. *Rétablir* reprend les valeurs de départ. Le verrouillage fige la disposition enregistrée. On peut toujours afficher temporairement un outil. L’espace *Minimal* est livré verrouillé. La géométrie de la fenêtre et les dispositions sont mémorisées dans `workspaces.json`. Le bureau peut ignorer la position demandée au lancement.

L’import `.hexlyt` propose un aperçu des réglages avant application. Le fichier peut aussi être déposé sur la fenêtre. L’échange avec ImHex couvre les vues communes et traduit les ancrages disponibles. Les groupes d’onglets ImHex et les outils propres à chaque éditeur n’ont pas tous d’équivalent. ImHex peut réancrer une fenêtre flottante. Une section complémentaire de l’export conserve tous les paramètres de l’espace pour le retour dans HexaForge.

## Profils de fichier

**Ctrl+Alt+E** ou **Affichage → Éditer en tant que** choisit le profil de cet onglet et celui des prochains documents neufs. Les deux exemples fournis sont sans masque. En mode automatique, le premier masque correspondant au nom du fichier l’emporte, sans distinction de casse. Séparer plusieurs masques par un point-virgule, par exemple `*.hexpat ; *.pat`. **Haut** et **Bas** règlent la priorité. **Utiliser ici** force le profil en cours d’édition.

Un profil hérite de son parent par rubrique. Les réglages couvrent la grille, la mini-carte, le texte, sa règle, son encodage, la syntaxe, les couleurs et la police. L’adresse de base, l’ordre des octets, l’insertion et la lecture seule s’appliquent à l’ouverture ou à la création. La base d’une image importée est conservée. Changer de profil ne convertit aucun octet.

Dans **Mémoire et associations**, chaque option est désactivée initialement. Les options cochées, les chemins et les positions des 256 derniers fichiers au maximum sont mémorisés en clair dans `profiles.json` à la fermeture. La sélection conserve son sens, même si le curseur seul n’est pas mémorisé. Une position explicite de la ligne de commande ou d’un projet reste prioritaire. La désactivation d’une option supprime ses valeurs enregistrées. Les liens vers un projet, un modèle ou un script s’ouvrent sur demande. Un script s’ouvre comme texte et un modèle attend le lancement manuel.

## Apparence

**Maj+F11** ou **Affichage → Apparence** ouvre le choix entre quatre thèmes sombres, douze couleurs modifiables et un aperçu de la grille. **Exporter** et **Importer** échangent les couleurs, la densité des commandes, l’arrondi des angles et les tailles en JSON sans les chemins des polices locales.

Les zones **Interface**, **Valeurs**, **Grille** et **Texte** ont chacune leur taille et leur police TTF ou OTF, dans la limite de 32 Mio par fichier. Les trois dernières exigent une chasse fixe sur les caractères ASCII. Si une police manque au démarrage, la police intégrée prend le relais. L’onglet **Fenêtre** règle le zoom de 75 à 200 %, les décorations natives et le maintien au premier plan selon les possibilités du système. **F11** bascule le plein écran. **Appliquer** mémorise les préférences dans `appearance.json`.

Le lissage concerne les contours des formes. L’alignement sur les pixels s’applique au texte, aux rectangles et aux traits. La fréquence maximale de 30 à 240 images par seconde limite les rafraîchissements en activité. *Auto* laisse le rythme au système. L’éditeur conserve son rendu à la demande au repos.

Sous Linux avec X11, l’option *Partager les menus avec le bureau* publie 54 commandes dans huit menus via le [registre AppMenu](https://github.com/KDE/plasma-workspace/blob/master/appmenu/com.canonical.AppMenu.Registrar.xml) sur le bus de session. Le bureau doit proposer ce service. Les menus internes restent accessibles et conservent les commandes spécifiques, dont les listes de fichiers et d’onglets. Seuls les libellés de commandes et leur disponibilité sont transmis. Le partage est désactivé par défaut.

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

Le bouton **Carte** et le clic droit ouvrent les réglages. Choisir le côté, la largeur, le nombre de colonnes et son pas, le contraste ou la luminosité. La classe d’octet, la valeur, l’entropie, les zéros, les densités de zéros et d’ASCII, le RGB565, le RGBA8 et les surlignages sont disponibles. Les indicateurs quantitatifs proposent six palettes dont un dégradé personnalisable. Le RGB565 suit l’ordre des octets de l’onglet.

Le calcul en arrière-plan conserve les trous non mappés. En vue réduite, un point représente un échantillon de la plage indiquée au survol. L’entropie et les densités utilisent des blocs locaux de 128 à 256 octets, plus courts aux limites des régions. Pour une mesure exhaustive, utiliser **Ctrl+I**. La carte et ses réglages sont mémorisés avec la grille.

## Plages et adresses

**Ctrl+R** utilise la sélection comme plage initiale. On peut entrer l’adresse et la longueur ou la fin incluse, répéter un motif, générer des octets aléatoires ou importer le contenu d’un fichier. L’écrasement reste dans les limites du document. La taille d’une sélection se modifie par sa fin, celle du fichier par le dernier octet. La réduction supprime le surplus et l’agrandissement emploie le remplissage choisi. Chaque opération forme une seule entrée dans l’historique.

Un motif répété est conservé une seule fois, y compris dans le journal. Le cache des fichiers insérés et des blocs aléatoires est partagé entre les onglets et l’historique. Dans **Préférences de fichiers → Cache**, le budget par défaut de 64 Mio est réglable en Mio ou en pourcentage de la RAM si sa taille est disponible. Les blocs dépassant le budget sont préparés dans un fichier temporaire privé, dans le dossier choisi. Le journal de récupération possède ses propres limites.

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

La règle, la numérotation, la taille des tabulations et la longueur maximale se règlent dans **Affichage** au-dessus du texte. **Retour visuel** adapte la largeur à la fenêtre. **Espaces** matérialise les espaces, tabulations et fins de ligne. Aucune de ces options ne modifie les octets. Le champ **Ligne** rejoint une ligne logique. Dans la vue texte, le mode **Ligne** de **Ctrl+G** compte les lignes et colonnes depuis 1. La grille conserve ses indices depuis zéro.

La saisie commence en mode insertion si la source le permet. **Inser** bascule en écrasement. Entrée reprend la fin de ligne majoritaire, sauf si une autre fin est imposée dans la barre d’état. Les flèches, la suppression et la sélection tiennent compte de la largeur des caractères. Double-cliquez sur un mot pour le sélectionner. **Ctrl+C** place la sélection décodée et ses octets dans le presse-papiers. **Ctrl+V** écrit le texte dans l’encodage choisi. Les documents discontinus conservent la grille.

Dans les deux vues, **Ctrl+L** sélectionne une ligne et **Ctrl+Alt+J** duplique la sélection exacte ou la ligne courante. **Alt+Haut** et **Alt+Bas** déplacent les lignes touchées. Dans la vue texte, une ligne logique peut occuper plusieurs rangées. Le menu **Édition → Lignes et texte** rassemble ces commandes.

La vue texte donne aussi accès à **Édition → Transformer le texte**. Les commandes de casse portent sur la sélection exacte ou le mot sous le curseur. L’indentation et les commentaires de ligne agissent sur les lignes sélectionnées ou la ligne courante. Le nettoyage des espaces, des lignes blanches et des tabulations s’applique aux lignes sélectionnées ou au document entier sans sélection. Chaque transformation est annulable.

### Occurrences de la sélection

Sélectionnez un mot ou un nombre dans le texte. Un contour bleu indique ses autres occurrences visibles et suit le défilement. Les options **Affichage → Surligner les occurrences de la sélection**, **Respecter la casse** et **Mot entier** sont actives initialement. Le surlignage reste indépendant des résultats de recherche. Il reconnaît les caractères Unicode et les retours visuels. Une sélection rectangulaire, vide, entièrement blanche, sur plusieurs lignes logiques ou supérieure à 1 024 octets ne déclenche aucun calcul.

### Formatage avec aperçu

En vue texte, ouvrez **Édition → Formater le texte**. La sélection continue est prioritaire. Choisissez **Document** pour traiter l’ensemble. Le langage proposé suit la syntaxe de l’onglet. Modifiez l’indentation, les accolades ou la largeur et vérifiez le résultat coloré et sa taille avant de cliquer sur **Formater**. **Ctrl+Z** annule l’opération entière. **Édition → Réappliquer le formatage** utilise le dernier langage et ses réglages sur la nouvelle sélection ou le document, sans rouvrir l’aperçu. Ces deux commandes sont disponibles dans la palette, les raccourcis et les barres personnalisées.

- C, C++, C#, Java, JavaScript et Objective-C utilisent l’exécutable local `clang-format` disponible dans le `PATH`. Le moteur lui transmet le texte par l’entrée standard avec les réglages explicites du profil. Le délai maximal est de huit secondes. L’absence de cet outil laisse les trois autres formats disponibles.
- JSON accepte une seule valeur complète. Le mode compact et l’indentation conservent les clés répétées, leur ordre, les séquences d’échappement et la notation des nombres.
- XML exige un document bien formé sans DTD. HTML attend des balises explicitement appariées, sauf les éléments vides comme `img` ou `br`. Le moteur conserve le contenu mixte, les blocs préformatés, les scripts et les éléments marqués `xml:space`. Évitez de reformater des documents dont les espaces entre éléments ont une signification particulière.
- L’entrée est limitée à 1 Mio et la sortie à 8 Mio. Un aperçu partiel affiche jusqu’à 2 000 lignes de 512 caractères. Le traitement conserve le BOM et l’encodage, refuse les octets invalides et utilise la première fin de ligne rencontrée pour les nouveaux retours. Une source à taille fixe refuse les changements de longueur.

**Exporter** écrit les profils des neuf langages en JSON. **Importer** relit ce fichier ou adapte au langage de code choisi un fichier `.astylerc`. La traduction couvre notamment les styles Allman, Java, K&R, Linux, Stroustrup, Whitesmith et GNU, l’indentation, la largeur, les blocs courts et les espaces après les conditions. Les options sans équivalent sont signalées. **Réinitialiser** ne concerne que le langage affiché. Les profils et le dernier langage appliqué sont enregistrés dans `formatting.json` à la validation.

### Grammaires et arbre syntaxique

En vue texte, la barre d’état propose les [47 grammaires du catalogue local](docs/010-editor.md#catalogue), le texte brut et Pattern. **Automatique** tient compte du nom de fichier, de ses extensions et de certains masques. En l’absence de correspondance, les 4 premiers Kio servent à retrouver notamment les scripts avec une ligne d’interpréteur, les documents XML et HTML et certaines sources sans extension. Pour un fichier `.m`, le contenu aide à distinguer MATLAB et Objective-C.

**Arbre → Grammaires…** permet de choisir un dossier de bibliothèques Tree-sitter, par exemple `Data/tree-sitter` dans une installation locale compatible. Activez uniquement un dossier de confiance. Les bibliothèques exécutent du code natif avec vos droits dans un processus distinct. Le choix vaut pour la session. Les fichiers de grammaire restent à leur emplacement d’origine. **Désactiver** revient à la coloration intégrée.

- Chaque grammaire utilise sa description `.syntax010` ou `.scm` placée dans le dossier, ou le fichier `.syntax010` dans l’archive ZIP voisine de même nom. Les requêtes couvrent la couleur, les blocs repliables, les paires de balises et jusqu’à 16 injections à un niveau si la langue est indiquée par une propriété fixe.
- Dans l’arbre, cliquez sur un nœud pour sélectionner ses octets. **Étendre** sélectionne le parent qui englobe la sélection. **Sections** filtre les déclarations, les fonctions et les structures. Le champ de recherche accepte un type de nœud ou un nom. **Au curseur** recentre la liste. Les adresses de l’arbre sont physiques et commencent à zéro, même si les caractères occupent plusieurs octets.
- Les commandes de repli et de navigation entre paires sont celles du menu **Code**. Les blocs repérés par la grammaire participent à l’indentation lors de la saisie d’un retour à la ligne. Les modèles conservent leur analyse sémantique intégrée pour la navigation dans les déclarations.
- Le cache conserve une analyse par vue, invalidée lors d’une modification du texte, de la syntaxe ou de la disposition des lignes. L’analyse native se limite à 1 Mio source, 2 Mio après décodage, 50 000 nœuds, 100 000 captures et huit secondes par calcul. Au-delà, la vue dispose toujours de la coloration lexicale des lignes visibles.

### Coloration par modèle

**Arbre → Coloration par modèle** active une syntaxe pour la vue courante. Essayez **Exemple · journal** ou chargez le fichier [journal.bt](examples/syntax/journal.bt) et adaptez ses mots-clés. **Relire** charge les changements sur disque. **Retirer** désactive cette coloration. Elle se superpose à la coloration intégrée ou à Tree-sitter. Choisissez **Texte brut** pour afficher uniquement les couleurs du modèle.

Le [profil de coloration](docs/modeles.md) accepte un sous-ensemble de `HighlightLineRealtime`. Les règles travaillent sur les lignes logiques du texte décodé en arrière-plan, y compris si l’affichage replie un bloc ou coupe une ligne. Elles ne modifient aucun octet.

### Navigation dans les modèles

Dans un onglet de modèle, les icônes à droite de **Code** lancent le modèle courant, ouvrent le dépôt local, démarrent le débogueur ou basculent un point d’arrêt. **Ctrl+F5** démarre en pause. **Maj+F9** ajoute ou retire un point à la ligne courante. Le [guide des modèles](docs/modeles.md) explique le pas à pas et les conditions de conservation des points d’arrêt.

Les syntaxes **Pattern** et **Binary Template** ajoutent le menu **Code**. Les types, champs, fonctions, variables et espaces de noms reçoivent des couleurs distinctes. **F12** rejoint la déclaration locale reconnue sous le curseur. L’analyse suit les noms du document courant, sans résoudre les inclusions ou tous les types de champ. Elle est limitée à 1 Mio et à 131 072 éléments. Au-delà, la coloration lexicale reste disponible.

Placer le curseur sur un délimiteur ou juste après pour repérer son partenaire. **Ctrl+Alt+B** rejoint l’autre extrémité. **F9** ou un clic sur le chevron de marge plie et déplie un bloc. **Maj+clic** agit aussi sur les blocs imbriqués. **Ctrl+F9** plie tout et **Ctrl+Maj+F9** déplie tout. Le champ **Ligne** et les recherches révèlent une destination masquée. Les lignes repliées font toujours partie du document et des sélections qui les traversent. Une édition du document réouvre les blocs.

Dans **Fichier → Préférences de fichiers → Modèles**, choisir la limite de résultats, la reprise de l’indentation et le pas des tabulations converties en espaces. La recherche d’un modèle commence en mode texte. En option, l’enregistrement peut retirer les espaces et les tabulations finales, terminer la dernière ligne et imposer LF, CRLF ou CR. Le nettoyage est désactivé par défaut. Il s’applique uniquement depuis la vue texte d’un modèle de 1 Mio au plus et s’annule en une étape. Un encodage invalide interrompt ce traitement avant toute modification.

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

## Correctifs binaires

Dans **Fichier → Correctifs binaires**, **Ctrl+Alt+I** prépare un correctif [IPS](https://ipsy.readthedocs.io/en/latest/index.html) ou [IPS32](https://pkg.go.dev/github.com/olsonb97/RomPatcher.go). **Ctrl+Alt+D** compare un fichier modifié de même taille au document actif et prépare uniquement les plages différentes. Vérifiez le nom de la destination, les octets avant et après ainsi que la variation de taille. Le format IPS ne contient aucune empreinte permettant d’authentifier le fichier d’origine.

**Appliquer** modifie le document en mémoire. **Ctrl+Z** annule toutes les plages en une étape. Le fichier sur disque ne change qu’à l’enregistrement. Pour partager les modifications en cours, exportez un correctif avant d’enregistrer le document. Le point de départ est sa dernière version enregistrée, ou le contenu initial pour un document sans nom.

Le lecteur vérifie les signatures, les adresses, les longueurs et le marqueur final. Il accepte les répétitions, les écritures successives sur une même plage et une taille finale facultative. Les extensions sont complétées avec des zéros. Les données doivent être continues. Les enregistrements se limitent aux 16 premiers Mio en IPS et aux 4 premiers Gio en IPS32. La limite est de 250 000 enregistrements ou plages importées. Une erreur ou une annulation interrompt la préparation sans modifier le document.

## Sommes de contrôle et empreintes

**Ctrl+Alt+K** ouvre les calculs sur le document, la sélection, une région à bornes inclusives ou du texte UTF-8. **Exclure** accepte par exemple `0x10..0x13, 64, @82`. Les adresses suivent la base affichée, le préfixe `@` désigne un offset physique. Les octets restants sont lus dans l’ordre, en sautant les trous et sans compter deux fois les exclusions imbriquées. Un seul parcours alimente les calculs cochés. On peut annuler la lecture puis copier un résultat ou le tableau tabulé.

**Calculs** propose sept sommes de mots de 8 à 64 bits, CRC-16/ARC, CRC-16/CCITT-FALSE, CRC-32/ISO-HDLC, Adler-32, MD2, MD4, MD5, SHA-1, SHA-256, SHA-384, SHA-512, RIPEMD-160 et Tiger. Ces empreintes servent à identifier des fichiers. Les algorithmes historiques restent disponibles pour comparer des références anciennes.

Dans **Paramètres**, choisissez la précision des sommes, leur valeur initiale et le repli des retenues. Un dernier mot incomplet est complété par des zéros à droite dans le flux, avant prise en compte de l’ordre des octets, comme dans [010 Editor](https://www.sweetscape.com/010editor/manual/CheckSum.htm). Le CRC supplémentaire reprend 15 profils du [catalogue CRC RevEng](https://reveng.sourceforge.io/crc-catalogue/all.htm). Les paramètres sont modifiables de 1 à 64 bits. Entrez le polynôme direct sans son terme de plus haut degré, par exemple `0x1021` pour CCITT.

**Mémoriser** enregistre un profil nommé dans `checksums.json` avec les calculs, les paramètres, la portée et les exclusions. Le contenu du texte libre et les résultats restent en mémoire. Un changement de données ou de paramètres invalide le tableau.

## Tableaux de résultats

Les fréquences et les chaînes extraites partagent les mêmes commandes. Cliquer sur un en-tête pour changer le tri. **Colonnes** règle l’ordre, la largeur, la visibilité, les bases numériques et la précision des pourcentages. Le choix **Lignes** ou **Cellules** détermine comment sélectionner avec Maj et les flèches. Début, Fin et les touches de page déplacent la sélection. **Ctrl+A** sélectionne le tableau visible, **Ctrl+C** copie les valeurs séparées par des tabulations.

Le clic droit copie une cellule, une ligne, une colonne, la sélection ou le tableau. **Copier / CSV → Exporter en CSV** écrit les colonnes affichées et les lignes triées en UTF-8 dans un nouveau fichier. La limite est de 64 Mio. Les colonnes de texte des chaînes extraites contiennent les aperçus affichés.

**Importer des signets** accepte les résultats CSV de recherche avec `offset` et `length` en positions physiques. Pour les chaînes extraites, conserver **Adresse** et **Octets**. L’adresse tient compte de la base du document cible et le texte de la colonne **Aperçu** fournit le nom du signet. La limite d’import est de 16 Mio et 50 000 signets. Une plage invalide annule l’import entier.

## Fréquences et entropie

**Ctrl+I** ou **Affichage → Fréquences et entropie** ouvre l’analyse de l’onglet actif. On peut recalculer sur la sélection et annuler sans modifier le document. Une édition invalide les statistiques de la révision précédente. Dans les images discontinues, seuls les octets mappés sont comptés.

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

La vue texte donne accès à l’encodage, à la largeur de tabulation, à la syntaxe et aux fins de ligne. Le choix de **CRLF**, **LF**, **CR** ou **NEL** agit sur les prochaines saisies. **Convertir le texte existant** permet de transformer les données déjà présentes. Le menu de syntaxe permet de corriger la détection automatique. La coloration lexicale intégrée reste disponible sans grammaire native. Pour des raisons de réactivité, elle examine les lignes visibles et un contexte limité à 32 lignes visuelles et 65 536 colonnes. Un très long commentaire commencé en dehors de ce contexte peut être mal coloré.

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

Un clic sur l’adresse ou le texte sélectionne la chaîne dans le document. **Copier la chaîne entière** relit le texte complet dans la limite de 16 Mio. **Copier le symbole décodé** traite les noms Rust et C++ Itanium jusqu’à 4 096 octets. Une modification du document invalide les résultats.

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

**Affichage → Visualiser les octets** ouvre une vue indépendante de la mini-carte. Régler les colonnes, le mode de couleur, la palette, le contraste et la luminosité. La molette déplace la vue. Le défilement automatique accepte une vitesse positive ou négative en lignes par seconde. **Détacher** place la visualisation dans une fenêtre native. **Rattacher** ou fermer cette fenêtre la ramène dans l’éditeur. Un clic sur un point sélectionne ses octets, y compris les groupes RGB565 et RGBA8.

### Catalogues de constantes

**Recherche → Rechercher des constantes** reconnaît les en-têtes réunis dans [le catalogue intégré](examples/constantes/formats.json). **Catalogues…** permet de choisir plusieurs fichiers JSON. Chacun contient un groupe ou une liste de groupes. Voici un exemple de groupe.

```json
{"name":"Mesures","values":[{"name":"Vitesse","value":"u16le(513) 3?","desc":"Valeur suivie d’un indicateur"}]}
```

Le motif accepte des octets hexadécimaux, des jokers, du texte entre guillemets et des valeurs typées. Le champ `desc` est facultatif. L’alignement part de l’adresse physique zéro. La sélection cochée reste fixe pendant la navigation. Filtrer par groupe, nom, description ou octets effectivement lus, puis cliquer sur une ligne pour sélectionner la plage. L’export reprend les lignes filtrées.

Les catalogues sont limités à 4 Mio et 4 096 motifs au total. Le panneau signale toute liste partielle à la limite de 100 000 résultats ou de 8 Mio d’octets reconnus.

## Tâches en arrière-plan

**Ctrl+Maj+J**, **Fenêtre → Tâches en arrière-plan** ou le bouton **Tâches** dans la barre d’état affichent les travaux en cours et les 32 derniers résultats de la session. Le suivi indique la durée, la progression et les demandes d’annulation. Survolez un échec pour lire le diagnostic. Une opération longue signale sa fin dans la barre d’état. Effacer les résultats conserve les travaux en cours. Cet historique reste en mémoire.

La fermeture attend les écritures, l’enregistrement du projet et la préparation des modifications en cours. Une recherche ou une analyse en lecture seule peut être interrompue en quittant.

## Rapport Markdown

**Fichier → Exporter → Rapport Markdown** écrit un fichier `.md` à partir de la révision active. Le chemin complet est facultatif. On peut joindre les signets visibles avec leurs notes, les champs et diagnostics du modèle à jour, les régions mappées d’un import ou les différences depuis le dernier enregistrement. L’export en arrière-plan est annulable.

La comparaison avant/après porte sur les mêmes offsets physiques. Une insertion peut donc faire apparaître des différences jusqu’à la fin du fichier. Le rapport affiche de 1 à 64 octets par plage, les 10 000 premières plages et le total. Les valeurs sont écrites en clair. Les textes des signets et des champs sont échappés pour ne pas devenir des liens ou des balises.

## Fichiers et historique

**Ctrl+Alt+Y** ou **Fichier → Source → Suivre le fichier en direct** surveille un fichier local en lecture seule. La taille, la date de modification et, sous Unix, l’identité du fichier sont vérifiées chaque seconde. HexaForge rouvre le fichier après un changement détecté et signale les interruptions. Le suivi reprend si le chemin redevient disponible. Il s’active sur un onglet sans historique d’édition pour préserver les annulations et rétablissements. **Arrêter le suivi** rétablit les droits d’origine. Un changement conservant les mêmes métadonnées peut passer inaperçu.


**Fichier → Préférences de fichiers → Ouverture** choisit entre accès direct par pages, copie complète en mémoire ou chargement en mémoire sous un seuil de taille inclusif. L’accès direct est le réglage initial. La copie en mémoire est annulable et conserve l’accès direct en cas d’annulation. Le réglage indépendant des modifications à l’ouverture permet de démarrer en lecture seule. Les changements restent locaux jusqu’à l’enregistrement dans les deux modes. **Alt+Entrée** indique le mode effectif.

La même section règle les ouvertures en double. On peut activer l’onglet existant, créer une vue partageant le document ou refuser la seconde ouverture. Un chemin absent peut donner un brouillon en mémoire si son dossier existe. Le premier enregistrement propose le nom et le dossier dans le sélecteur. Les fichiers `.lnk` fournis à l’éditeur s’ouvrent comme des octets, éventuellement en lecture seule, ou sont refusés. HexaForge ne résout pas la cible des raccourcis Windows. Le réglage des alertes répétées permet de revoir l’avertissement après **Ignorer** si l’état sur disque change à nouveau. Le contrôle avant écriture reste actif.

Le menu contextuel d’un onglet et **Fichier → Source** permettent de choisir un nom temporaire dans la fenêtre, d’ouvrir le dossier ou de lancer l’application système sur le fichier enregistré. Cette dernière voit la version sur disque. Un nom d’onglet vide rétablit le nom du fichier.

Ces menus permettent aussi de copier le chemin et de renommer le fichier dans son dossier. Le renommage refuse les collisions, conserve les modifications en mémoire et met à jour les signets, les fichiers récents, les profils et le projet actif. Sous Linux, la mise à la corbeille exige un fichier sans modification en attente et une confirmation. Si le bureau refuse le déplacement (`gio trash`), le document reste ouvert. **Préparer un courriel** demande confirmation avant d’ouvrir la messagerie (`xdg-email`) avec le fichier enregistré en pièce jointe. HexaForge ne définit aucun destinataire et n’envoie rien.

**Alt+Entrée** ouvre les propriétés de la source. *Droits* affiche sous Unix le mode octal, les identifiants du propriétaire et du groupe, les droits de chaque classe et les bits spéciaux. Les ACL ou le montage peuvent restreindre les droits effectifs. *Attributs étendus* liste les noms accessibles sur les systèmes pris en charge, lit la valeur sélectionnée sur disque et propose une vue UTF-8 ou hexadécimale. **Actualiser** relit la liste. Une valeur ou une liste de noms est limitée à 1 Mio.

**Fichier → Exporter** écrit une copie du document ou de la sélection, sans déplacer le point de sauvegarde. La commande **Tout enregistrer** traite les onglets modifiés successivement. Un conflit ou une annulation interrompt la suite. Les onglets déjà enregistrés restent enregistrés.

**Fichier → Fichiers récents** conserve les douze dernières ouvertures, en distinguant les imports par régions. On peut retirer un chemin, vider la liste ou désactiver la mémorisation. Le mode **Lecture seule** bloque les modifications et les retours dans l’historique. Il reste possible d’enregistrer sous un autre nom.

Dans **Fichier → Préférences de fichiers**, on peut conserver la date de modification de la destination et activer une copie de sécurité avant remplacement. Ces deux options sont désactivées par défaut. La limite initiale de 256 Mio porte sur la taille de l’original. Au-dessus du seuil, l’enregistrement continue sans copie. Une limite de zéro autorise toutes les tailles. Le dossier et le traitement de l’extension sont réglables. Les collisions de noms entraînent une numérotation. Une erreur de copie interrompt l’enregistrement sans remplacer le fichier.

**Ctrl+Maj+H** ouvre l’historique. Un clic sur une ligne sélectionne la plage concernée, un double-clic restaure cette étape. Modifier une ancienne version remplace la branche suivante.

## Récupération

En cas de panique Rust, un diagnostic local remplace le précédent dans `recovery/last-incident.json` si le dossier est accessible. Il indique l’heure UTC, la version, le système, le fil d’exécution et la position dans le code. Il exclut le texte de la panique, les octets et les chemins des documents. Une tâche interceptée peut échouer sans arrêter l’éditeur. Au lancement suivant, la fenêtre de récupération indique l’incident une fois. **Fichier → Récupérer des documents** ou la palette permettent de le revoir et de le copier. Une coupure de courant ou un arrêt forcé du processus ne produit pas ce diagnostic.

Par défaut, trois secondes après la dernière modification, HexaForge écrit un journal local des changements dans le dossier utilisateur de données, sous `hexaforge/recovery`. Sous Linux, il se trouve dans `$XDG_DATA_HOME` ou `~/.local/share`. **Les données modifiées et les chemins y sont en clair.** Le statut indique quand la version courante est protégée. Une interruption avant cette indication peut faire perdre les dernières frappes. Un clic sur un échec relance la tentative.

Les fichiers conservés volontairement et les journaux automatiques disposent chacun de 40 emplacements et de 512 Mio par défaut. **Fichier → Préférences de fichiers → Récupération** règle le délai, l’activation, les deux quotas et le choix automatique de **Garder pour plus tard** à la fermeture. Une erreur de conservation laisse le document ouvert. Les anciens journaux ne sont jamais évincés pour respecter les quotas.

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

Dans **Dossier de modèles**, choisissez un répertoire local ou placez vos sources dans `models` sous la configuration d’HexaForge. **Actualiser** relit les en-têtes des fichiers directs, hors liens symboliques, dans la limite de 2 048 entrées et de 128 lignes ou 16 Kio par source. Les fichiers `.bt` peuvent combiner les [masques et signatures de 010 Editor](https://www.sweetscape.com/010editor/manual/OptionsTemplates.htm) avec `// File Mask:` et `// ID Bytes:`. Les motifs `.hexpat` et `.pat` acceptent `#pragma MIME`, `#pragma magic [42 4D] @ 0` ou `#pragma filename`. Les critères retenus sont visibles à côté de chaque proposition. Ouvrir un modèle externe le charge dans l’éditeur sans l’exécuter. Les deux exemples de [bitmap](examples/models) permettent d’essayer cette détection.

**Ctrl+Maj+P** ouvre le panneau des modèles. Les fichiers UTF-8 `.bt`, `.hexpat` et `.pat` s’éditent dans la vue texte. Sélectionnez une cible puis **F5** pour appliquer le modèle. **Auto** réévalue le résultat après modification. Un bouton rejoint la ligne en erreur. Les expressions entières, fonctions de calcul, boucles, conditions et variables locales permettent de lire des structures de longueur variable. Les inclusions exigent un accord par fichier et par exécution. Le [guide des deux langages](docs/modeles.md) présente les limites et deux exemples, un BMP et une série de mesures.

**Ctrl+T** bascule entre l’inspecteur et l’arbre de structure. Le mode automatique reconnaît les signatures [BMP](https://learn.microsoft.com/en-us/windows/win32/api/wingdi/ns-wingdi-bitmapfileheader), [RIFF/WAVE](https://www.mmsp.ece.mcgill.ca/Documents/AudioFormats/WAVE/WAVE.html) et [ZIP](https://pkware.cachefly.net/webdocs/casestudies/APPNOTE.TXT). Pour analyser un fichier embarqué, sélectionnez ses octets puis cliquez sur **Sélection**. Les adresses de l’arbre restent celles du document entier.

Un clic sélectionne le champ dans la grille. Déplacez le curseur pour retrouver le champ correspondant. Le survol affiche les bornes, le type et le commentaire. Le double-clic permet d’éditer les valeurs numériques dans l’ordre des octets du champ. Les modifications portent uniquement sur les octets du champ. Les tailles, sommes de contrôle et autres champs liés ne sont pas recalculés.

Dans **Structure**, le filtre recherche un chemin, un type, une valeur ou un commentaire. **Vue** permet d’afficher un arbre compact, la liste des chemins ou seulement les valeurs. Les pages comprennent 32, 128 ou 512 champs. Un clic droit copie les informations du champ et permet de garder un favori. Les chemins favoris sont enregistrés par famille de modèle dans `field-favorites.json`.

**Exporter** écrit l’ensemble du résultat en CSV, XML, JSON, YAML ou HTML, indépendamment du filtre et de la page. Les fichiers contiennent les adresses affichées et les positions physiques. Les champs de bits indiquent également leur origine et leur longueur en bits.

Le lecteur ZIP présente la structure des en-têtes sans décompresser les fichiers. ZIP64 et les archives multidisques ne sont pas pris en charge. La vue se limite aux 256 premiers blocs WAVE ou fichiers ZIP, avec un avertissement.

## Données discontinues

La grille affiche `00` pour une valeur nulle, `--` pour une plage non mappée, `XX` pour une plage à lecture interdite et `!!` pour un échec de lecture. Le survol et l’inspecteur indiquent la cause. Les lectures strictes refusent de compléter une zone manquante par des zéros.


**Fichier → Importer Intel HEX ou S-Record** ouvre une vue décodée en lecture seule. La commande `cargo run --release -- --records image.hex` fait de même. Par défaut, une ouverture ordinaire conserve le texte du fichier. Les lecteurs [Intel HEX](https://srecord.sourceforge.net/man/man5/srec_intel.5.html) et [Motorola S-Record](https://srecord.sourceforge.net/man/man5/srec_motorola.5.html) vérifient les longueurs et les sommes de contrôle. Ils rejettent les chevauchements.

**Préférences de fichiers → Intel / Motorola** règle l’import automatique pour les extensions `.hex`, `.ihex`, `.ihx`, `.srec`, `.s19`, `.s28`, `.s37` et `.mot`. La commande **Ouvrir sans import automatique** reste disponible lorsque cette option est active. Choisissez séparément l’unité des adresses de chaque famille, la valeur de remplissage éventuelle et le retrait du vide initial. Si la première adresse devient la base de l’onglet, le premier octet de données se retrouve à l’offset physique zéro.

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
- L’enregistrement écrit toute la version dans un fichier temporaire voisin, le synchronise, vérifie sa taille et contrôle les changements de la source et de la destination avant le remplacement. Il nécessite de la place pour la copie et le droit d’écrire dans le répertoire. Les permissions ordinaires de la destination sont reprises. Les liens physiques, attributs étendus et ACL ne sont pas préservés par le remplacement.
- Une écriture externe sur le même fichier peut rendre les pages en cache périmées. En cas d’alerte, vérifier la source avant de recharger. Le rechargement abandonne l’historique et les modifications locales.

## Validation

```sh
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
cargo test --locked -p hexaforge --test large_file -- --ignored
```

La dernière commande est volontairement séparée. Elle crée un fichier creux de 5 Gio dans le répertoire temporaire, recherche un motif qui traverse la borne de 4 Gio, effectue trois éditions, les annule puis rétablit la première. Elle rouvre la copie enregistrée et la compare intégralement à l’original en tenant compte des quatre octets modifiés. Un autre test recherche tous les octets nuls dans 5 Gio de zéros. Sur un système de fichiers sans prise en charge des fichiers creux, prévoir de la place pour les fichiers temporaires.

Les contrôles en fenêtre ont été réalisés sous Linux avec X11 dans un écran virtuel à 100 % et à 150 %. L’ouverture par dialogue, le dépôt de deux chemins avec espaces et le transfert binaire vers GTK ont été vérifiés sous X11. Le fonctionnement sous Wayland reste à vérifier.
