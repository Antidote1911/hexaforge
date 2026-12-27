# HexaForge · TODO fonctionnel

**Premier jalon** — Ouvrir un fichier de plus de 4 Gio, trouver une suite d’octets, la modifier dans la grille ou l’inspecteur, annuler puis enregistrer une copie vérifiable. L’interface native en Rust et egui démarre en thème sombre.

[Feuille de route](#route) · [Sommaire par domaine](#sommaire) · [Test du premier jalon](#test) · [Index 010 Editor](docs/010-editor.md) · [Index ImHex](docs/imhex.md) · [Périmètre et limites](#perimetre)

**339 tâches dans 25 domaines.** Chaque case décrit un comportement à réaliser et à vérifier. Les variantes d’une même commande restent ensemble. Les annexes donnent le détail des noms, options, langages, formats et ressources. Une case cochée correspond à un comportement implémenté et vérifié. Les fonctions partielles restent ouvertes.

| Origine | Tâches | Comment lire la mention |
|---|---:|---|
| Commun | 80 | Les deux éditeurs répondent au même besoin, parfois par des commandes différentes. |
| 010 | 128 | Fonction ou détail relevé dans 010 Editor 17.0.3. |
| ImHex | 109 | Fonction ou détail relevé dans les sources d’ImHex 1.39.0.WIP, modules optionnels compris. |
| HF | 22 | Exigence d’HexaForge ou choix de conception proposé pour réunir les deux approches. |

Les mentions de provenance indiquent où le comportement a été identifié. Une mention unique ne prouve pas l’absence d’un équivalent ailleurs.

| Priorité proposée | Tâches | Résultat visé |
|---|---:|---|
| P0 | 35 | Éditer un fichier local de bout en bout avec navigation, recherche et enregistrement fiable. |
| P1 | 144 | Travailler au quotidien avec récupération, comparaison, correctifs, signets et première lecture structurée. |
| P2 | 135 | Approfondir les analyses, les langages, les projets, l’automatisation et les formats d’échange. |
| P3 | 25 | Évaluer les fonctions spécialisées, les intégrations système et les services facultatifs. |

Pour isoler un jalon dans le fichier, rechercher `[ ] P0`, `[ ] P1`, `[ ] P2` ou `[ ] P3`. Les identifiants comme `HEX-02` servent à citer une tâche.

<a id="route"></a>

## Feuille de route

**État du 27 décembre 2026** — [Version de travail](README.md) en Rust et egui. Les 339 tâches sont cochées sur le périmètre décrit dans le guide, dont 35 en P0, 144 en P1, 135 en P2 et 25 en P3.

- L’[enregistrement](README.md#fichiers-et-historique) vérifie le contenu du fichier temporaire avant de remplacer la destination. Les [tests de sauvegarde](crates/core/tests/verified_saves.rs) couvrent notamment une altération sans changement de taille et l’annulation pendant la relecture.
- La fenêtre [Disques et volumes](README.md#disques-et-volumes) consulte les supports en lecture seule et exporte le document ou une plage en image brute.
- Les [options du terminal](README.md#options-du-terminal) ouvrent la vue texte à la ligne voulue, un projet, un import, un support en lecture seule ou une capture de processus.
- La [mémoire de test](README.md#mémoire-de-test) accepte les captures enregistrées sur chaque système et les publications volontaires par PID ou par nom sous Linux. Les filtres, les conversions d’adresses et les exports suivent les plages de la carte.
- Les [essais à taille fixe](README.md#écritures-à-taille-fixe) distinguent une image de support et un tableau en mémoire. Les écritures externes confirmées persistent après une annulation locale.
- [GDB Server](README.md#gdb-server) consulte en lecture seule le motif d’arrêt et les registres d’une cible de développement locale. La copie figée s’ouvre dans un onglet indépendant.
- Le [désassemblage personnalisé](README.md#architecture-json) lit les descriptions JSON statiques et désigne les champs non pris en charge.
- La [recherche Wikipédia](README.md#wikipédia) consulte une introduction dans la langue choisie et copie le texte avec sa source.
- L’[effacement par réécriture](README.md#effacer-un-fichier-par-réécriture) exige le nom exact du fichier et vérifie les zéros écrits, sauf en mode rapide.
- La [réception UDP](README.md#réception-udp) horodate les datagrammes et ouvre le message choisi dans un onglet indépendant.
- Les [requêtes HTTP et TCP](README.md#requêtes-http-et-tcp) envoient du texte, des octets hexadécimaux ou une copie d’un onglet. Le serveur TCP local permet de vérifier les deux sens de l’échange.
- L’ouverture de [fichiers distants](README.md#fichiers-distants) permet de parcourir un dossier en SFTP ou de lire une copie via SSH.
- Le [traitement par lots](README.md#traitement-par-lots) enchaîne modèles, scripts, remplacements, comparaisons et enregistrements explicites.
- Les [commandes du Pattern Language](docs/modeles.md#pattern-language-sans-fenêtre) produisent des informations, une documentation ou un export sans fenêtre. L’[éditeur de sauvegardes](docs/modeles.md#éditeur-de-sauvegardes) valide les valeurs avec le modèle avant de les appliquer.
- Le [catalogue](README.md#catalogue-de-ressources) lit les paquets locaux, les exemples intégrés et les historiques 010 Editor. Il échange des listes, reconstruit l’inventaire et conserve une copie hors ligne de la source suivie. La mise à jour par lot garde une version restaurable de chaque ressource.
- Les [directives de modèle](docs/modeles.md#directives-du-modèle) règlent les budgets, le décodage des caractères et l’ordre des bits. Les exemples montrent aussi le choix entre formats et la reprise d’une lecture facultative.
- La vue [Coordonnées](docs/modeles.md#coordonnées-géographiques) affiche les points hors ligne. La recherche dans le navigateur nécessite une confirmation.
- Le [maillage 3D](docs/modeles.md#maillage-3d) relie les triangles visibles aux indices du fichier. La vue permet de régler les arêtes, la texture et la lumière.
- L’[exemple multimédia](docs/modeles.md#images-audio-et-horodatages) présente une image encodée, un bitmap RVB, des trames PCM et un horodatage.
- Les [séries numériques](docs/modeles.md#séries-numériques) relient la courbe, le nuage de points, le signal et le tableau aux octets du modèle.
- Les [rendus de champ](docs/modeles.md#rendus-de-champ) ajoutent une jauge, une couleur ou un bouton dans Structure. Un clic sur la courbe d’entropie sélectionne les octets du bloc dans l’éditeur.
- Le [mode de secours](README.md#mode-de-secours-et-réinitialisation) utilise un profil temporaire. Les commandes de réinitialisation archivent les réglages avant le retour aux valeurs par défaut.
- Les [diagnostics du terminal](README.md#diagnostics-de-la-version-installée) contrôlent les grammaires, le niveau du journal et trois comportements de l’interface sans écran.
- L’[aperçu détachable](README.md#impression-et-aperçu) prépare les pages du document ou de la sélection, avec export PDF et envoi à CUPS sous Linux.
- La [prise en main](README.md#accueil-et-démarrage) propose une barre simplifiée et deux visites interactives sur la vue C++ et les fenêtres indépendantes.
- [À propos](README.md#accueil-et-démarrage) liste les bibliothèques, les grammaires utilisées, les dossiers de ressources, les contributeurs et les révisions.
- Les [programmes externes](README.md#programmes-externes) disposent d’un aperçu des arguments, avec substitution du chemin et des positions avant le lancement manuel.
- Le [découpage et la recombinaison](README.md#découpage-et-recombinaison) gèrent les tailles libres ou prédéfinies, l’ordre des parties et l’annulation sans écrasement.
- Le [démarrage](README.md#documents-et-modèles-au-démarrage) permet de créer un onglet, de choisir la langue et l’échelle, de charger un modèle ou d’afficher la fiche d’un fichier en plein écran.
- Les [outils sans interface](README.md#outils-sans-interface) reprennent la calculatrice entière, le rendu des octets, l’identification, les empreintes sans clé et les conversions de texte ou de symboles.
- La [vue texte](README.md#édition) insère une date, une heure ou une couleur dans le format choisi, avec aperçu et annulation.
- Les [convertisseurs](README.md#convertisseurs) affichent les droits UNIX, les champs IEEE 754, la permutation d’octets, la table ASCII, les couleurs, les essais de remplacement, le décodage de symboles, les calculs de Bézout et les divisions par multiplication dans des fenêtres indépendantes.
- Le [lanceur Linux](README.md#wayland-et-lanceur-linux) gère les associations et le choix de Wayland ou X11. Le [profil portable](README.md#profil-portable) suit le déplacement de l’exécutable avec ses dossiers.
- Les [réglages d’exécution](docs/modeles.md#réglages-dexécution) des modèles contrôlent les avertissements, la fenêtre de sortie, le retour à la cible et la navigation vers les erreurs. Chaque onglet Pattern Language dispose de son propre [environnement](docs/modeles.md#environnement-et-console).
- La [vérification des fonctions 010](docs/modeles.md#vérification-des-fonctions-010) couvre les 392 noms des cinq groupes. Les essais exécutent 292 fonctions de modèle et 29 fonctions propres aux scripts. Ils contrôlent aussi les 71 refus expliqués dans l’aide **F1**.
- Les [attributs Binary Template](docs/modeles.md#présentation-et-placement) contrôlent le placement des champs et leur présentation. Les fonctions de taille et les conversions de lecture et d’écriture sont évaluées avec des limites de ressources.
- Le [préprocesseur 010](docs/modeles.md#préprocesseur-010) traite les définitions et conditions avant les demandes d’inclusion. Les prototypes externes sont enregistrés sans charger les bibliothèques.
- Les [chaînes, dates et instructions](docs/modeles.md#chaînes-dates-et-instructions) des modèles Binary Template comprennent les chaînes locales, UTF-16, les dates DOS, Unix et Windows, les GUID et les tableaux d’instructions x86 et ARM.
- Les modèles Binary Template peuvent [mesurer un champ et retrouver sa structure parente](docs/modeles.md#taille-et-position-des-champs) ou vérifier qu’une variable ou une fonction existe.
- Les [déclarations et paramètres](docs/modeles.md#déclarations-et-paramètres) couvrent les arguments facultatifs, les références aux entiers locaux et les structures paramétrées, locales et récursives.
- Les [champs de bits](docs/modeles.md#ordre-et-bourrage-des-bits) des modèles Binary Template acceptent les deux sens de lecture, les flux sans bourrage, les énumérations et les cases automatiques.
- Les [sections et fichiers virtuels](docs/modeles.md#sections-et-fichiers-virtuels) séparent les octets calculés de la cible et ouvrent les extraits en mémoire.
- Les [structures à la demande](docs/modeles.md#structures-à-la-demande) et les tableaux réguliers paginés limitent les lectures. L’arbre regroupe les déclarations répétées.
- Les [contrôles des modèles](docs/modeles.md#contrôles-de-champ) permettent de modifier les cases, les couleurs et les drapeaux tout en respectant les champs masqués et protégés.
- La [vue Variables](docs/modeles.md#variables-du-modèle) se détache dans une fenêtre indépendante et donne accès aux déclarations, aux types et aux valeurs locales.
- La [barre des fichiers](README.md#détection-et-choix-des-modèles) associe un modèle ouvert, récent ou installé à une cible et retient le dernier choix.
- La [classification locale](README.md#classification-locale) utilise des bases Magic et des règles YARA sur la révision ouverte. Les correspondances sont navigables depuis la grille et la vue texte.
- Les [sommes et empreintes](README.md#sommes-de-contrôle-et-empreintes) couvrent les 74 entrées du catalogue avec 90 choix filtrables et des clés de session.
- Le [journal de diagnostic](README.md#journal-de-diagnostic) filtre les événements de la session et affiche les ressources du processus sous Windows et Linux.
- Les [réglages des fenêtres](README.md#langue-titre-et-onglets) permettent de changer de langue avec repli en français et de personnaliser le titre, les onglets et le repérage des menus.
- Les [services en ligne](README.md#services-en-ligne) proposent un proxy facultatif et un test de connexion explicite. Le mode hors ligne est actif par défaut.
- Les [dossiers et préférences](README.md#dossiers-et-préférences) regroupent les chemins de départ des dialogues, les ressources et le transfert des réglages par groupe.
- Les [réglages de l’éditeur](README.md#curseurs-et-barres-de-recherche) personnalisent les curseurs, l’interligne, la saisie Linux et la position des barres de recherche et de navigation.
- L’[explorateur](README.md#organiser-lexplorateur) mémorise les sections et les tris. L’ordre manuel et l’[édition XML](README.md#éditer-la-définition-xml) conservent les vues des sources communes.
- La [migration des anciens projets ImHex](README.md#migrer-un-ancien-projet-imhex) applique les correctifs sur les copies choisies et détaille les éléments non repris.
- Les [analyses détachées](README.md#réutiliser-une-analyse) se réassocient à une cible ou s’appliquent à plusieurs fichiers, avec copie locale facultative.
- Le [gestionnaire de fichiers](README.md#fichiers-du-projet) propose les opérations sur disque et la restauration depuis la corbeille du projet.
- Les [cartes des octets](README.md#cartes-des-octets) relient les paires et la distribution des valeurs à leur première occurrence observée dans la grille.
- Les [fréquences et l’entropie](README.md#fréquences-et-entropie) proposent dix types numériques, des classes réglables et une synthèse avec repères cliquables sur la courbe.
- La [copie autonome](README.md#copie-autonome) inventorie les fichiers, vérifie les sources et conserve les vues du projet dans un dossier déplaçable.
- Les règles de coloration `HighlightLineRealtime` du [profil de coloration](docs/modeles.md) complètent les descriptions Tree-sitter.
- La vue texte suit les occurrences sélectionnées. Les onglets de modèle donnent accès au dépôt local et au [débogueur](docs/modeles.md#déboguer-un-modèle) avec points d’arrêt persistants, infobulles, expressions surveillées et pause sur erreur.
- Le formatage des neuf langages présente le résultat coloré et sa taille avant application. Les profils par langage acceptent les réglages Artistic Style documentés dans le guide.
- Les [fenêtres secondaires](README.md#fenêtres-détachées) se détachent sur le bureau et se rattachent avec leur contenu. Les outils et les groupes flottants acceptent aussi un glissement par la barre de titre.
- Les vues scindées et détachées partagent les données. Le menu Fenêtre choisit les groupes et les règles d’ouverture. Le menu du bureau est proposé sur X11 avec AppMenu.
- Les expressions et les blocs conditionnels lisent des structures variables dans les deux langages. Les lectures externes par inclusion nécessitent une autorisation distincte. Les scripts 010 travaillent sur un aperçu isolé. Les fonctions natives des déclarations `#link` restent désactivées.
- Les [calculs sur les réels](docs/modeles.md#mesures-et-fonctions-mathématiques) couvrent les 16 fonctions du groupe Math de 010 et les 26 fonctions du groupe math de Pattern.
- En Pattern, les [lectures et recherches](docs/modeles.md#lire-la-mémoire-et-la-sélection) couvrent les 15 fonctions de mémoire et les 5 fonctions de chaînes. Le modèle `piste.hexpat` lit la sélection et la température du fichier `thermo.hfm`.
- Les [cinq fonctions de date](docs/modeles.md#convertir-une-date-unix) de Pattern distinguent l’heure UTC, le fuseau local et les deux passages à la même heure lors du retour à l’heure d’hiver.
- Les [16 fonctions du groupe core de Pattern](docs/modeles.md#examiner-et-présenter-les-champs) examinent les champs et adaptent leur présentation. La vue Structure distingue les champs superposés lors d’un clic.
- Les [conversions des modèles](docs/modeles.md#convertir-et-contrôler-un-message) partagent les encodages, le décodeur de symboles et les CRC de l’éditeur. Le modèle `cafe.hexpat` vérifie le passage par une table contenant des octets nuls et non UTF-8.
- La fenêtre [Désassemblage](README.md#désassemblage) suit la sélection de la grille, propose 23 familles et exporte les instructions et leurs adresses en `.asm`.
- Les [modèles Pattern Language](docs/modeles.md#profil-pattern-language) lisent les entiers de 96 et 128 bits, les pointeurs typés et les types paramétrés importés.
- Le suivi en direct surveille les fichiers locaux en lecture seule. La grille distingue octets nuls, trous, refus de lecture et erreurs.
- Les profils par masque et la mémoire facultative des documents complètent les espaces de travail. L’éditeur de modèles propose navigation, pliage et remplacement sélectif.
- Les espaces de travail proposent dix panneaux déplaçables et une disposition minimale. L’échange .hexlyt est vérifié sur les vues communes avec ImHex.
- L’accueil et le manuel F1 donnent accès aux projets récents, aux tutoriels et aux paramètres de reprise. Les documents passés en argument restent prioritaires.
- Les projets natifs conservent les sources, les sélections et l’état d’analyse. L’explorateur réunit les dossiers synchronisés, les groupes virtuels et les favoris. Les projets et espaces XML de 010 Editor se relisent et s’exportent vers de nouveaux fichiers. Les originaux restent intacts.
- Les [deux profils de modèles](docs/modeles.md) partagent un lecteur borné. Les modèles s’éditent dans les onglets texte, avec application sur une cible, diagnostics par ligne, placement de types et réévaluation automatique.
- Les expressions régulières travaillent sur des octets ou des caractères décodés et prévisualisent les substitutions avec captures. Le lot complet s’annule en une étape.
- L’extraction de chaînes ASCII et Unicode filtre les classes et l’expression complète. Le presse-papiers reçoit le texte brut ou un nom Rust ou C++ Itanium décodé.
- La mini-carte navigable propose neuf modes, six palettes et un échantillonnage borné pour les grands fichiers.
- La pagination de la grille suit les sauts. La sélection ou un signet peut s’ouvrir dans un onglet en lecture seule aux adresses d’origine. Les annotations disposent d’un aperçu Markdown.
- Les vues texte et hexadécimale partagent curseur, sélection et historique. La vue texte indexe les lignes par repères espacés et actualise les blocs touchés par une saisie.
- La conversion ASCII, Latin-1 et Unicode contrôle les fins de ligne et le BOM. Elle vérifie la plage complète et annonce la taille avant édition.
- Les opérations numériques traitent les groupes entiers et flottants ou décalent un bloc entier. Les contrôles et la préparation précèdent l’unique entrée dans l’historique.
- Les correctifs IPS et IPS32 et les différences importées depuis un fichier de même taille passent par un aperçu avant application. Le lot complet s’annule en une étape.
- La comparaison travaille par position ou avec Myers sur deux documents ou plages. Elle synchronise les sélections et propose la fusion dans les deux sens et l’export des écarts.
- La palette retrouve commandes, outils et onglets. La calculatrice mémorise les résultats de la session et convertit adresses, tailles et bases numériques.
- L’inspecteur regroupe nombres, dates, texte, formats, instructions et champs de modèle. Il filtre les tailles, applique les transformations de bits et permet de suivre une adresse ou un secteur.
- Intel HEX 8/16/32 et S19/S28/S37 s’exportent avec aperçu, traitement des trous et adresses en octets ou mots. Les six sorties ont été relues avec GNU objcopy.
- Neuf presse-papiers internes conservent les blocs sans conversion. La sélection primaire Linux est disponible sur demande. Les limites du presse-papiers système sont réglables.
- La copie et l’export partagent un aperçu, les vues texte, HTML et RTF, les encodages et douze langages de tableaux d’octets. Le transfert entre onglets réutilise les plages du document source.
- La barre de navigation accepte les adresses, lignes, secteurs et mots. L’historique des sauts traverse les onglets et restaure les sélections. Les deux bornes indépendantes suivent les révisions.
- Les signets nommés, rapides et typés ont une liste filtrable, un index des fichiers annotés et des échanges CSV 010 Editor et ImHex .hexbm. Le survol de la grille ou de l’arbre indique le champ et sa structure parente.
- La grille conserve ses réglages de présentation, deux formats de cellules indépendants, une colonne UTF-8 et l’inversion visuelle des groupes en petit-boutiste.
- Le remplissage par motif est différé et son journal conserve le motif. Les insertions de fichiers et les octets aléatoires utilisent un cache partagé configurable. La base d’adresse est réglable par document.
- La reprise après interruption est vérifiée avec un fichier et un document sans nom. Le journal enregistre les modifications en arrière-plan et la reprise restaure la pile d’annulation depuis le dernier enregistrement.
- Les fichiers récents, la lecture seule, les copies de sécurité et la conservation des dates sont paramétrables dans le menu Fichier. L’historique permet de revenir à une étape par double-clic.
- Les modèles BMP, WAVE et ZIP exploitent les mêmes plages et le même historique que la grille. Leur arbre est reconstruit quand la révision change.
- Le moteur distingue les droits de lecture, modification, insertion, suppression, redimensionnement et sauvegarde. L’import Intel HEX et S-Record sépare les trous des octets nuls.
- Le remplacement en lot est annulable en une opération. Les résultats peuvent être comptés seuls ou limités avec indication du total. La recherche directe par mot entier respecte les frontières de caractères.
- La recherche gère les jokers par demi-octet, les nombres, les intervalles, l’alignement et les expressions mixtes. Les résultats s’exportent en CSV, TSV ou JSON.
- La recherche indexe toutes les occurrences par blocs et présente des pages de 1 024 résultats. La grille et la liste se suivent dans les deux sens.
- La barre d’outils propose des icônes seules par défaut, des libellés facultatifs, trois tailles et un ordre personnalisable. Les raccourcis globaux et propres à la grille sont personnalisables, avec détection des conflits.
- Les contrôles sous X11 couvrent l’ouverture par dialogue, le dépôt simultané de plusieurs fichiers et les transferts de données binaires avec GTK.

Pour chaque évolution visuelle significative, conserver une capture de la fenêtre dans `screenshot/`, exclu de Git. Les petits ajustements ne demandent pas de nouvelle capture.

Les phases fixent l’ordre de construction. Les priorités à l’intérieur des domaines indiquent jusqu’où aller à chaque passage. Le premier jalon traverse les trois premières phases.

| Phase | Livrable et critère de sortie | Domaines |
|---|---|---|
| 1 · Moteur | Lire un fichier par pages, insérer et supprimer sans recopier la source, annuler, restaurer et sauvegarder sans perte. Ajouter ensuite le journal de récupération. | [SOC](#soc) · [DOC](#doc) · [REC](#rec) |
| 2 · Éditeur | Parcourir et modifier une grille sombre virtualisée au clavier et à la souris. Conserver la précision au-delà de 4 Gio et gérer plusieurs documents. | [HEX](#hex) · [NAV](#nav) · [UI](#ui) |
| 3 · Travail quotidien | Réussir le [test du premier jalon](#test), puis ajouter signets, remplacements, encodages, opérations typées et profils d’édition. | [COP](#cop) · [INS](#ins) · [FND](#fnd) · [REP](#rep) · [OPS](#ops) · [TXT](#txt) |
| 4 · Comparaison et analyse | Comparer deux versions, fusionner un écart, exporter un correctif et vérifier les résultats par les statistiques et empreintes. | [DIF](#dif) · [ANA](#ana) |
| 5 · Modèles et scripts | Produire un arbre commun depuis les dialectes de 010 et d’ImHex. Vérifier BMP, WAV et ZIP avant d’étendre les API et le débogueur. | [MOD](#mod) · [LNG](#lng) · [AUT](#aut) |
| 6 · Extensions | Ouvrir les sources spécialisées, relier les visualisations et le graphe aux documents, puis gérer les extensions et les projets complets. | [VIS](#vis) · [ASM](#asm) · [SRC](#src) · [PRJ](#prj) · [OUT](#out) · [CLI](#cli) · [CAT](#cat) · [AID](#aid) |

<a id="sommaire"></a>

## Sommaire par domaine

| Domaine | P0 | P1 | P2 | P3 | Total |
|---|---:|---:|---:|---:|---:|
| [SOC · Socle Rust, affichage sombre et grands fichiers](#soc) | 8 | 3 | 1 | – | 12 |
| [DOC · Documents, ouverture et enregistrement](#doc) | 6 | 7 | 4 | – | 17 |
| [REC · Historique, sauvegardes et récupération](#rec) | 2 | 7 | 1 | – | 10 |
| [HEX · Grille hexadécimale et saisie](#hex) | 4 | 10 | 2 | – | 16 |
| [NAV · Navigation et sélection](#nav) | 4 | 9 | 1 | – | 14 |
| [COP · Presse-papiers, import et export](#cop) | 2 | 13 | 2 | – | 17 |
| [INS · Inspecteur et tableaux de valeurs](#ins) | 3 | 8 | 2 | – | 13 |
| [FND · Recherche, extraction et remplacement](#fnd) | 3 | 13 | 7 | – | 23 |
| [REP · Signets, couleurs et mini-carte](#rep) | – | 9 | 3 | – | 12 |
| [DIF · Comparaison, fusion et correctifs](#dif) | – | 7 | 4 | – | 11 |
| [OPS · Opérations par blocs, conversions et tri](#ops) | – | 6 | 3 | – | 9 |
| [TXT · Texte, encodages et édition de code](#txt) | – | 9 | 8 | – | 17 |
| [PRJ · Projets, sessions et explorateur](#prj) | – | 6 | 5 | – | 11 |
| [UI · Fenêtres, commandes et personnalisation](#ui) | 3 | 11 | 5 | – | 19 |
| [ANA · Identification, statistiques et empreintes](#ana) | – | 6 | 5 | – | 11 |
| [MOD · Modèles binaires et résultats structurés](#mod) | – | 8 | 8 | – | 16 |
| [LNG · Langages de description et bibliothèques](#lng) | – | 4 | 12 | – | 16 |
| [AUT · Scripts, débogage et extensions](#aut) | – | 1 | 10 | 3 | 14 |
| [VIS · Visualisations et traitement par graphe](#vis) | – | – | 12 | 1 | 13 |
| [ASM · Désassemblage et architectures](#asm) | – | – | 6 | 1 | 7 |
| [SRC · Disques, mémoire et sources distantes](#src) | – | 1 | 3 | 8 | 12 |
| [OUT · Calculatrices et outils annexes](#out) | – | 2 | 10 | 3 | 15 |
| [CLI · Ligne de commande et intégrations](#cli) | – | 1 | 8 | 4 | 13 |
| [CAT · Catalogue, installation et mises à jour](#cat) | – | – | 9 | 3 | 12 |
| [AID · Accueil, aide, impression et support](#aid) | – | 3 | 4 | 2 | 9 |

<a id="test"></a>

## Test du premier jalon

Le [test de bout en bout](crates/app/tests/large_file.rs) vérifie la lecture, les deux ordres d’octets, la modification, l’historique et la comparaison intégrale de la copie. Les [tests du moteur](crates/core/tests/documents.rs) contrôlent les conflits, l’annulation de la sauvegarde et la lecture seule. Les [tests de l’application](crates/app/src/tests.rs) couvrent notamment le focus et la recherche par sélection. Voir les [commandes de validation](README.md#validation).

Le parcours suivant sert aussi à la vérification manuelle de la fenêtre.

1. Ouvrir un fichier vide puis un fichier creux de 5 Gio contenant la séquence `DE AD BE EF` à l’adresse `0xFFFF_FFFE`. Aller à cette adresse et retrouver la séquence par recherche.
2. Sélectionner les quatre octets. Vérifier que l’inspecteur montre `0xDEADBEEF` en grand-boutiste et `0xEFBEADDE` en petit-boutiste. Les deux derniers octets sont au-delà de la frontière des 4 Gio.
3. Éditer une valeur dans l’inspecteur, puis insérer et supprimer un octet dans la grille. Annuler les trois actions, retrouver le contenu initial et vérifier que l’indicateur de modification disparaît.
4. Rétablir la seule modification de valeur, enregistrer sous un nouveau nom, rouvrir et comparer avec l’original. Seule la plage visée doit différer. Tester aussi le refus d’écriture et une sauvegarde interrompue.
5. Contrôler que le défilement, le focus et la sélection restent cohérents à deux échelles d’affichage. Vérifier que la consommation mémoire à l’ouverture ne suit pas la taille du fichier.

<a id="soc"></a>

## SOC · Socle Rust, affichage sombre et grands fichiers

- [x] P0 · `SOC-01` · **HF** · Créer l’application native en Rust avec egui. Ouvrir directement une grille sombre, avec adresses à gauche, octets au centre, texte à droite et inspecteur repliable.
- [x] P0 · `SOC-02` · **HF** · Définir les couleurs du thème sombre pour le fond, les séparateurs, le focus, la sélection, les résultats et les modifications. Distinguer aussi les états par des contours ou des symboles.
- [x] P0 · `SOC-03` · **HF** · Séparer le moteur de documents des vues egui. Partager la même révision, le même historique et les mêmes plages entre grille, inspecteur, recherche et modèles.
- [x] P0 · `SOC-04` · **Commun** · Ouvrir un fichier de plusieurs Gio à la demande. Accéder au début, au milieu et à la fin sans charger tout le fichier en mémoire.
- [x] P0 · `SOC-05` · **HF** · Utiliser des adresses sur 64 bits, vérifier les débordements et définir les plages internes sous la forme `[début, fin[`. Distinguer position physique, adresse affichée et indice de ligne.
- [x] P0 · `SOC-06` · **HF** · Dessiner uniquement les lignes visibles. Préserver la précision du défilement et du clic à une adresse supérieure à 4 Gio, y compris après redimensionnement.
- [x] P0 · `SOC-07` · **ImHex** · Décrire les capacités de chaque source pour activer séparément lecture, modification, insertion, suppression, redimensionnement et enregistrement.
- [x] P0 · `SOC-08` · **Commun** · Afficher progression, erreurs et annulation pendant les tâches longues. Garder la navigation utilisable pendant une lecture en arrière-plan.
- [x] P1 · `SOC-09` · **010** · Représenter les gros blocs insérés ou répétés de façon différée. Fixer la taille du cache en mémoire ou en pourcentage de la RAM et choisir son dossier sur disque.
- [x] P1 · `SOC-10` · **ImHex** · Proposer le choix entre fichier en mémoire et accès direct, avec seuil de chargement en mémoire et autorisation d’écriture distincte.
- [x] P1 · `SOC-11` · **HF** · Identifier la révision analysée et invalider les résultats obsolètes après une modification, un rechargement ou une fermeture.
- [x] P2 · `SOC-12` · **ImHex** · Signaler la fin des tâches en arrière-plan et attendre les tâches bloquantes avant de quitter.

<a id="doc"></a>

## DOC · Documents, ouverture et enregistrement

- [x] P0 · `DOC-01` · **Commun** · Créer un document vide, ouvrir un ou plusieurs fichiers par dialogue ou glisser-déposer et passer d’un onglet à l’autre.
- [x] P0 · `DOC-02` · **Commun** · Enregistrer et enregistrer sous un autre nom. Afficher le chemin, le nom et l’état modifié dans l’onglet ou le titre.
- [x] P0 · `DOC-03` · **Commun** · Fermer un fichier ou quitter en proposant d’enregistrer, d’abandonner ou d’annuler la fermeture si des modifications subsistent.
- [x] P0 · `DOC-04` · **Commun** · Ouvrir en lecture seule lorsque l’écriture est impossible. Signaler le verrou et empêcher les changements depuis toutes les vues.
- [x] P0 · `DOC-05` · **HF** · Écrire dans un fichier temporaire, vérifier sa taille et son contenu par relecture puis remplacer la destination pour les fichiers ordinaires. En cas d’échec, garder l’original et les changements en mémoire.
- [x] P0 · `DOC-06` · **Commun** · Détecter les changements sur disque et proposer de recharger ou d’ignorer. Avertir avant de perdre des modifications locales.
- [x] P1 · `DOC-07` · **Commun** · Rouvrir les fichiers récents, retirer des entrées, vider la liste et désactiver la mémorisation.
- [x] P1 · `DOC-08` · **010** · Enregistrer une copie sans changer la cible, enregistrer tous les fichiers, fermer tous les onglets ou tous sauf l’actif.
- [x] P1 · `DOC-09` · **Commun** · Enregistrer la sélection comme fichier et recharger explicitement la source pour revenir au dernier état enregistré.
- [x] P1 · `DOC-10` · **Commun** · Afficher chemin, taille, dates d’accès et de modification, création si disponible et propriétés propres au type de source.
- [x] P1 · `DOC-11` · **010** · Activer la lecture seule à la demande et conserver l’horodatage original lors d’une sauvegarde.
- [x] P1 · `DOC-12` · **010** · Mémoriser au choix curseur, sélection, profil, syntaxe, projet, modèle et script par document.
- [x] P1 · `DOC-13` · **ImHex** · Renommer une source dans l’interface, révéler son dossier et ouvrir le fichier avec l’application système.
- [x] P2 · `DOC-14` · **010** · Renommer ou supprimer le fichier sur disque, copier son chemin et préparer un courriel avec le fichier en pièce jointe.
- [x] P2 · `DOC-15` · **010** · Définir le comportement en cas de doublon, fichier absent, raccourci Windows, ouverture forcée en lecture seule ou changement externe répété.
- [x] P2 · `DOC-16` · **010** · Afficher les droits de lecture, d’écriture et d’exécution par utilisateur, groupe et autres.
- [x] P2 · `DOC-17` · **ImHex** · Consulter les attributs étendus du fichier quand le système les expose.

<a id="rec"></a>

## REC · Historique, sauvegardes et récupération

- [x] P0 · `REC-01` · **Commun** · Annuler et rétablir les modifications par document sans plafond fixe d’étapes, y compris les changements de taille. Regrouper les opérations multiples et nommer l’action à annuler.
- [x] P0 · `REC-02` · **Commun** · Suivre le point de sauvegarde et distinguer les octets modifiés. Revenir à l’état propre quand l’historique rejoint ce point.
- [x] P1 · `REC-03` · **Commun** · Sauvegarder l’original avant d’écrire les changements, avec limite de taille et extension paramétrables.
- [x] P1 · `REC-04` · **010** · Choisir le répertoire de sauvegarde et conserver, remplacer ou compléter l’extension d’origine.
- [x] P1 · `REC-05` · **010** · Journaliser en arrière-plan les opérations depuis le dernier enregistrement après un délai d’inactivité réglable. Indiquer « en attente », « protégé » ou « échec ».
- [x] P1 · `REC-06` · **010** · Après un arrêt imprévu, proposer de restaurer les modifications et leur pile d’annulation. Détecter si l’original a changé entre-temps.
- [x] P1 · `REC-07` · **010** · Proposer « Garder pour plus tard » à la fermeture, y compris pour un document sans nom. Rouvrir les changements à la prochaine session et permettre ce choix par défaut.
- [x] P1 · `REC-08` · **010** · Lister, ouvrir, restaurer ou supprimer les récupérations individuellement ou en lot. Régler séparément le volume et le nombre de fichiers de chaque catégorie. Signaler les échecs par manque de place.
- [x] P1 · `REC-09` · **ImHex** · Afficher le journal des opérations appliquées et annulées, leur adresse, une description et le détail au survol. Sauter à la plage ou revenir à une étape.
- [x] P2 · `REC-10` · **ImHex** · Intercepter les erreurs récupérables et indiquer les diagnostics disponibles lors du redémarrage.

<a id="hex"></a>

## HEX · Grille hexadécimale et saisie

- [x] P0 · `HEX-01` · **Commun** · Aligner adresses, en-têtes, octets en hexadécimal et caractères. Traiter le fichier vide, la dernière ligne incomplète et la position de fin de fichier.
- [x] P0 · `HEX-02` · **Commun** · Modifier un octet chiffre hexadécimal par chiffre ou saisir du texte dans la colonne de caractères. Synchroniser les deux curseurs et basculer au clavier.
- [x] P0 · `HEX-03` · **Commun** · Basculer entre insertion et écrasement. Supprimer l’octet courant ou la sélection et signaler les opérations interdites sur une source de taille fixe.
- [x] P0 · `HEX-04` · **Commun** · Choisir la largeur de ligne, l’adapter à la fenêtre et grouper les octets. Garder les adresses et la sélection stables pendant ces changements.
- [x] P1 · `HEX-05` · **Commun** · Changer la base d’adresse sans déplacer les données. Afficher et réinitialiser le décalage. Choisir l’ordre des octets par document.
- [x] P1 · `HEX-06` · **Commun** · Régler la casse des lettres hexadécimales, l’espacement, les séparateurs et le surlignage du curseur, de la ligne active et des modifications.
- [x] P1 · `HEX-07` · **Commun** · Insérer ou écraser une plage définie par adresse et taille ou borne de fin. Tronquer ou agrandir le document.
- [x] P1 · `HEX-08` · **ImHex** · Remplir avec un motif répété ou des octets aléatoires. Dimensionner la région sélectionnée et fixer l’adresse affichée d’un octet choisi.
- [x] P1 · `HEX-09` · **010** · Insérer ou écraser à partir du curseur avec le contenu d’un fichier. Choisir l’octet à répéter lors d’un agrandissement.
- [x] P1 · `HEX-10` · **ImHex** · Régler la taille des pages et naviguer entre elles. Ouvrir une vue de la plage sélectionnée.
- [x] P1 · `HEX-11` · **010** · Choisir indépendamment le rendu des deux zones en hexadécimal, caractères, octal, binaire ou décimal. Masquer la zone droite.
- [x] P1 · `HEX-12` · **ImHex** · Afficher des cellules hexadécimales ou décimales de 8, 16, 32 ou 64 bits avec signe au choix en décimal, des flottants de 16/32/64 bits, du binaire, du HexII ou du RGBA8.
- [x] P1 · `HEX-13` · **ImHex** · Griser les zéros, rendre visibles les codes de contrôle et ajouter une colonne de décodage avancé.
- [x] P1 · `HEX-14` · **010** · Inverser visuellement les octets d’un groupe en petit-boutiste tout en conservant la sélection des adresses physiques.
- [x] P2 · `HEX-15` · **010** · Configurer la règle, les unités d’adresse (octet, ligne, secteur, mot), les chiffres et séparateurs, les divisions et les limites de secteurs.
- [x] P2 · `HEX-16` · **010** · Régler l’avertissement d’insertion, la suppression en écrasement et l’ajustement automatique de la zone de caractères larges.

<a id="nav"></a>

## NAV · Navigation et sélection

- [x] P0 · `NAV-01` · **Commun** · Se déplacer au clavier ou à la souris par octet, groupe, ligne, page et extrémités du document. Défiler sans déplacer le curseur.
- [x] P0 · `NAV-02` · **Commun** · Étendre ou réduire la sélection avec Maj ou par glissement, sélectionner tout, désélectionner et permuter l’extrémité active.
- [x] P0 · `NAV-03` · **Commun** · Aller à une adresse décimale ou hexadécimale absolue ou relative au début, au curseur ou à la fin. Signaler une cible hors limites.
- [x] P0 · `NAV-04` · **Commun** · Sélectionner par début et longueur ou par début et fin. Afficher les deux bornes et la taille, avec une convention explicite pour la dernière adresse incluse.
- [x] P1 · `NAV-05` · **010** · Accepter les préfixes ou suffixes numériques binaires, octaux, décimaux et hexadécimaux dans les champs compatibles.
- [x] P1 · `NAV-06` · **010** · Répéter le dernier déplacement relatif, retrouver les sauts récents et choisir si la barre de navigation garde le focus.
- [x] P1 · `NAV-07` · **010** · Aller à une ligne et colonne, à un secteur avec décalage ou à un mot de deux octets. Passer au secteur précédent ou suivant.
- [x] P1 · `NAV-08` · **010** · Parcourir l’historique avant et arrière entre fichiers, recherches, signets et champs de modèle. Afficher aperçu, ligne et motif du saut.
- [x] P1 · `NAV-09` · **ImHex** · Interpréter la sélection comme une adresse dans les deux ordres d’octets ou rejoindre le champ du modèle qui la contient.
- [x] P1 · `NAV-10` · **ImHex** · Passer directement à l’octet différent précédent ou suivant dans une suite de valeurs identiques.
- [x] P1 · `NAV-11` · **010** · Marquer séparément les deux bornes, les recalculer après insertion ou suppression et décaler une sélection de sa propre longueur.
- [x] P1 · `NAV-12` · **010** · Sélectionner un mot ou une ligne puis étendre jusqu’au nœud syntaxique ou à la structure binaire parente.
- [x] P1 · `NAV-13` · **010** · Sélectionner un rectangle en texte ou en hexadécimal. Copier les colonnes, coller ligne par ligne et saisir simultanément dans les lignes ciblées.
- [x] P2 · `NAV-14` · **010** · Faire défiler au clic central ou à vitesse variable, ajuster la molette, l’animation et le défilement horizontal.

<a id="cop"></a>

## COP · Presse-papiers, import et export

- [x] P0 · `COP-01` · **Commun** · Copier et coller des octets ou une chaîne hexadécimale avec ou sans espaces. Décider entre insertion, remplacement et écrasement selon le mode et la sélection.
- [x] P0 · `COP-02` · **010** · Couper la sélection, sauf sur une source de taille fixe. Annuler la coupe et le collage comme des opérations distinctes.
- [x] P1 · `COP-03` · **ImHex** · Copier l’adresse, la chaîne ASCII, le texte décodé ou une chaîne échappée et prévisualiser le résultat avant copie.
- [x] P1 · `COP-04` · **ImHex** · Coller tout, limiter à la sélection ou coller comme texte. Proposer le comportement pour un octet unique et mémoriser le choix.
- [x] P1 · `COP-05` · **ImHex** · Coller depuis une autre source ouverte. Choisir les plages, permuter les rôles, insérer avant ou après, remplacer ou écraser et signaler les limites d’annulation.
- [x] P1 · `COP-06` · **010** · Choisir entre le presse-papiers système et neuf internes, les vider et sélectionner un format par collage spécial. Gérer la sélection primaire et le collage au clic central sous Linux.
- [x] P1 · `COP-07` · **010** · Différer la matérialisation des gros blocs copiés. Prévenir lors de la fermeture ou de la modification de la source et régler les limites d’échange avec d’autres applications.
- [x] P1 · `COP-08` · **Commun** · Réutiliser les formats de copie pour exporter tout le document ou la sélection vers un fichier.
- [x] P1 · `COP-09` · **010** · Régler la largeur des lignes, les espaces, les retours et l’adresse de départ lors d’un export.
- [x] P1 · `COP-10` · **Commun** · Lire et produire du texte hexadécimal ou du Base64. Exporter la vue avec ses adresses en texte et en HTML coloré.
- [x] P1 · `COP-11` · **010** · Importer et exporter du texte décimal ou binaire et de l’UUencode. Exporter en RTF et réutiliser les derniers paramètres par format.
- [x] P1 · `COP-12` · **Commun** · Ouvrir les données Intel HEX et Motorola S-Record avec leurs adresses discontinues. Signaler les erreurs de format et de somme de contrôle.
- [x] P1 · `COP-13` · **010** · Produire les variantes Intel 8/16/32 et S19/S28/S37. Régler les trous, le premier décalage, l’adressage en mots ou octets et l’import automatique.
- [x] P1 · `COP-14` · **Commun** · Exporter des tableaux d’octets en C, C++, Java ou Python.
- [x] P1 · `COP-15` · **ImHex** · Ajouter C#, JavaScript, Rust, Lua, Go, Crystal, Swift et Pascal aux formats de copie et d’export.
- [x] P2 · `COP-16` · **010** · Relire les tableaux de code source C ou Java avec détection du langage.
- [x] P2 · `COP-17` · **ImHex** · Générer un rapport Markdown avec informations de source, données superposées, signets et résultats d’analyse structurée.

<a id="ins"></a>

## INS · Inspecteur et tableaux de valeurs

- [x] P0 · `INS-01` · **Commun** · Interpréter la position courante en binaire, entiers signés et non signés de 8/16/32/64 bits, flottants 16/32/64 et chaînes. Basculer entre petit et grand-boutiste.
- [x] P0 · `INS-02` · **Commun** · Copier ou modifier une valeur depuis l’inspecteur. Valider sa représentation, écrire les seuls octets concernés et permettre l’annulation.
- [x] P0 · `INS-03` · **HF** · Indiquer les valeurs tronquées ou indisponibles en fin de source. Éviter toute lecture hors plage, y compris sur une source discontinue.
- [x] P1 · `INS-04` · **Commun** · Afficher en décimal, hexadécimal ou octal. Décoder GUID, date et heure DOS, temps Unix 32 et 64 bits.
- [x] P1 · `INS-05` · **010** · Ajouter FILETIME, OLETIME, formats de date et heure personnalisés et décodage d’une instruction x86 ou ARM 32/64.
- [x] P1 · `INS-06` · **ImHex** · Ajouter booléens, entiers 24 et 48 bits, LEB128 signé ou non, bfloat16, fp24, long double, virgule fixe paramétrée, RGB565 et RGBA8.
- [x] P1 · `INS-07` · **ImHex** · Distinguer caractères, points de code et chaînes UTF-8/16/32 LE ou BE, caractères larges et encodage personnalisé.
- [x] P1 · `INS-08` · **ImHex** · Inverser les bits ou leur ordre et filtrer les interprétations de même taille que la sélection.
- [x] P1 · `INS-09` · **Commun** · Suivre une valeur interprétable comme adresse. Masquer, rétablir ou personnaliser les lignes et étendre les types via des modèles.
- [x] P1 · `INS-10` · **010** · Réordonner les lignes, accéder au secteur désigné par une valeur et remplacer l’inspecteur automatique par un modèle choisi.
- [x] P1 · `INS-11` · **010** · Mutualiser tri, ordre et visibilité des colonnes, formats par colonne, sélection de lignes ou cellules, navigation clavier et copie de cellule, colonne, ligne ou table.
- [x] P2 · `INS-12` · **010** · Exporter les tableaux en CSV et réimporter les données dans les vues qui l’acceptent.
- [x] P2 · `INS-13` · **ImHex** · Ouvrir le fichier source d’un inspecteur personnalisé et localiser ses erreurs d’évaluation.

<a id="fnd"></a>

## FND · Recherche, extraction et remplacement

- [x] P0 · `FND-01` · **Commun** · Rechercher du texte ou une séquence hexadécimale dans le document ou la sélection. Sauter au résultat précédent ou suivant et surligner la plage trouvée.
- [x] P0 · `FND-02` · **Commun** · Lister toutes les occurrences avec adresse, longueur et aperçu. Synchroniser sélection du tableau et vue hexadécimale, puis effacer les résultats.
- [x] P0 · `FND-03` · **HF** · Chercher par blocs sans rater un motif à cheval sur deux lectures. Interrompre la recherche sans bloquer la grille.
- [x] P1 · `FND-04` · **Commun** · Rechercher les octets et demi-octets avec jokers, par exemple `DE AD ?? ?F 3?`. Distinguer une expression incorrecte de l’absence de résultat.
- [x] P1 · `FND-05` · **Commun** · Trouver les entiers signés ou non sur 8/16/32/64 bits et les flottants simple ou double précision en respectant l’ordre des octets.
- [x] P1 · `FND-06` · **Commun** · Rechercher des chaînes avec choix d’encodage et de casse ou une expression régulière. Utiliser directement la sélection comme requête.
- [x] P1 · `FND-07` · **Commun** · Extraire des chaînes ASCII et Unicode en réglant longueur minimale, terminaison nulle et classes admises, dont lettres, chiffres, ponctuation, espaces et retours.
- [x] P1 · `FND-08` · **Commun** · Remplacer une occurrence par du texte ou des octets et afficher la plage modifiée.
- [x] P1 · `FND-09` · **010** · Rechercher au fil de la frappe, par mot entier, vers le haut ou le bas, avec retour en boucle facultatif. Verrouiller le périmètre sur la sélection d’origine.
- [x] P1 · `FND-10` · **010** · Interpréter les suffixes de type, prévisualiser les octets recherchés, gérer EBCDIC, tolérance des flottants, joker de longueur variable bornée et échappement des jokers.
- [x] P1 · `FND-11` · **010** · Remplacer vers l’avant ou l’arrière, tout remplacer, compléter par des zéros pour conserver la taille et lister les substitutions.
- [x] P1 · `FND-12` · **010** · Gérer captures nommées ou numérotées, références et conversions de casse dans les remplacements par expression régulière.
- [x] P1 · `FND-13` · **010** · Compter sans matérialiser tous les résultats. Limiter les lignes affichées et signaler explicitement la troncature.
- [x] P1 · `FND-14` · **ImHex** · Chercher par intervalle numérique et alignement. Combiner des octets, du texte entre guillemets et des valeurs typées comme `u16be(42)`.
- [x] P1 · `FND-15` · **ImHex** · Filtrer les chaînes par correspondance complète d’expression régulière. Sélectionner les occurrences et copier le texte ou le nom de symbole décodé.
- [x] P1 · `FND-16` · **ImHex** · Exporter les occurrences en CSV, TSV ou JSON.
- [x] P2 · `FND-17` · **ImHex** · Rechercher les constantes de catalogues JSON avec alignement réglable. Afficher leur groupe et filtrer les valeurs des résultats.
- [x] P2 · `FND-18` · **010** · Conserver plusieurs requêtes dans des groupes repliables avec couleur propre, carte des positions et index courant. Réutiliser ou purger les historiques.
- [x] P2 · `FND-19` · **010** · Transformer une requête en règle de surlignage, créer un signet par résultat ou supprimer les lignes de texte avec ou sans correspondance.
- [x] P2 · `FND-20` · **010** · Rechercher dans les noms, valeurs et commentaires des variables d’un modèle, y compris par la condition `nom=valeur`.
- [x] P2 · `FND-21` · **010** · Chercher et compter dans les fichiers ouverts, le projet ou un répertoire. Régler masques, récursivité, liens symboliques et inclusion des fichiers sans résultat.
- [x] P2 · `FND-22` · **010** · Grouper les résultats par fichier, ouvrir à l’adresse trouvée, importer ou exporter en CSV et remplacer dans plusieurs fichiers avec bilan par fichier.
- [x] P2 · `FND-23` · **HF** · Prévisualiser les changements par fichier et prévoir une restauration avant les remplacements en lot. La commande de 010 Editor ne dispose pas d’une annulation globale.

<a id="rep"></a>

## REP · Signets, couleurs et mini-carte

- [x] P1 · `REP-01` · **Commun** · Créer, nommer, colorer, modifier ou supprimer un signet sur une position ou une plage. Le retrouver depuis une liste et rejoindre ses octets.
- [x] P1 · `REP-02` · **010** · Basculer un signet rapide, parcourir les signets précédent et suivant, tout effacer et retrouver les fichiers annotés.
- [x] P1 · `REP-03` · **010** · Typer un signet comme valeur ou tableau, choisir l’ordre des octets et les couleurs de fond et de texte, afficher sa valeur ou lui faire suivre le curseur.
- [x] P1 · `REP-04` · **ImHex** · Annoter en Markdown, filtrer, réordonner les signets par glissement, masquer le surlignage, verrouiller un signet et ouvrir sa plage dans une nouvelle vue.
- [x] P1 · `REP-05` · **Commun** · Importer et exporter les signets en conservant les attributs possibles de chaque format, CSV pour 010 et `.hexbm` pour ImHex.
- [x] P1 · `REP-06` · **Commun** · Afficher une mini-carte navigable des octets et des surlignages, déplacer la fenêtre visible par glissement et régler la largeur.
- [x] P1 · `REP-07` · **ImHex** · Choisir une carte d’entropie locale, de zéros, de comptage des zéros ou de l’ASCII, de classe ou valeur d’octet, de couleurs RGB565/RGBA8 ou des surlignages.
- [x] P1 · `REP-08` · **010** · Régler position, zoom, contraste, luminosité, colonnes et pas d’ajustement. Proposer palettes ASCII, arc-en-ciel, chaleur, océan, gris et dégradé personnalisé.
- [x] P1 · `REP-09` · **Commun** · Surligner les résultats, plages annotées et champs structurés en gardant la sélection lisible. Mettre en évidence la structure parente au survol.
- [x] P2 · `REP-10` · **ImHex** · Définir des règles nommées et activables avec plusieurs expressions de couleur dépendant de `value` et `offset`.
- [x] P2 · `REP-11` · **010** · Définir des règles pour octets, mots, intervalles, texte ou regex par fichier ou profil. Fournir des règles pour zéros, contrôles, non-ASCII, alphanumériques et fins de ligne.
- [x] P2 · `REP-12` · **010** · Montrer une mini-carte du texte coloré et une vue Visualize détachable avec réglages indépendants et défilement à vitesse variable.

<a id="dif"></a>

## DIF · Comparaison, fusion et correctifs

- [x] P1 · `DIF-01` · **Commun** · Comparer deux fichiers octet par octet ou en réalignant les blocs. Distinguer ajouts, suppressions et modifications à l’écran et dans une table.
- [x] P1 · `DIF-02` · **Commun** · Parcourir les écarts dans les deux sens et synchroniser chaque plage avec les vues des deux documents.
- [x] P1 · `DIF-03` · **ImHex** · Comparer des sources de natures différentes, sélectionner l’algorithme de Myers et régler la fenêtre de comparaison.
- [x] P1 · `DIF-04` · **010** · Comparer deux plages indépendantes, y compris dans le même fichier. Ignorer éventuellement la casse ASCII et afficher aussi les correspondances.
- [x] P1 · `DIF-05` · **010** · Fusionner la différence courante de A vers B ou de B vers A et recalculer la comparaison après édition.
- [x] P1 · `DIF-06` · **ImHex** · Importer et exporter des patchs IPS et IPS32. Vérifier format, bornes et marqueur final, puis grouper l’application en une seule annulation.
- [x] P1 · `DIF-07` · **ImHex** · Importer un fichier modifié de même taille comme une série de différences sur la source active.
- [x] P2 · `DIF-08` · **010** · Régler anticipation, longueur de correspondance minimale, seuil de correspondance rapide et nombre maximal de lignes.
- [x] P2 · `DIF-09` · **010** · Afficher un graphe comparatif, choisir la disposition horizontale ou verticale et synchroniser séparément le défilement des fichiers et des résultats de modèles.
- [x] P2 · `DIF-10` · **ImHex** · Copier les bornes d’un écart et exporter la table des différences en CSV, TSV ou JSON.
- [x] P2 · `DIF-11` · **HF** · Afficher avant validation les plages et le changement de taille d’un patch, puis vérifier que l’annulation restitue exactement les octets initiaux.

<a id="ops"></a>

## OPS · Opérations par blocs, conversions et tri

- [x] P1 · `OPS-01` · **010** · Appliquer une opération typée à tout le document ou à la sélection. Choisir la largeur, le signe, l’ordre des octets et la base de l’opérande.
- [x] P1 · `OPS-02` · **010** · Affecter, additionner, soustraire, multiplier, diviser, changer le signe, prendre le reste ou imposer une borne minimale ou maximale.
- [x] P1 · `OPS-03` · **010** · Exécuter ET, OU, XOR, complément, rotations et décalages à gauche ou à droite, par valeur ou sur tout un bloc lorsque prévu.
- [x] P1 · `OPS-04` · **010** · Permuter physiquement les octets par groupe. Incrémenter l’opérande à chaque étape et sauter un nombre fixe d’octets entre deux valeurs.
- [x] P1 · `OPS-05` · **010** · Convertir l’encodage et les fins de ligne de la sélection ou du fichier. Ajouter ou retirer le BOM et choisir le remplacement des caractères non représentables.
- [x] P1 · `OPS-06` · **HF** · Afficher un aperçu avant transformation, refuser les paramètres invalides et définir le traitement des groupes incomplets et des dépassements numériques.
- [x] P2 · `OPS-07` · **010** · Trier des enregistrements binaires de taille fixe par clé décalée, entière, flottante, chaîne fixe ou terminée par zéro. Respecter les limites de la sélection.
- [x] P2 · `OPS-08` · **010** · Trier des lignes de texte par ordre croissant ou décroissant, casse, valeur numérique et colonne initiale. Ignorer les espaces de tête, retirer doublons ou lignes vides.
- [x] P2 · `OPS-09` · **010** · Trier par champ CSV, accepter les délimiteurs prédéfinis ou personnalisés et les champs entre guillemets.

<a id="txt"></a>

## TXT · Texte, encodages et édition de code

- [x] P1 · `TXT-01` · **010** · Basculer entre texte et hexadécimal sur les mêmes octets. Conserver la position et le lien entre numéro de ligne, colonne et adresse.
- [x] P1 · `TXT-02` · **Commun** · Afficher et décoder ASCII, UTF-8 et UTF-16 dans les deux ordres. Gérer les caractères larges et les séquences coupées par une frontière de lecture.
- [x] P1 · `TXT-03` · **ImHex** · Décoder UTF-32 LE/BE, charger une table personnalisée `.tbl` à séquences de longueur variable et afficher la sélection décodée dans une fenêtre.
- [x] P1 · `TXT-04` · **010** · Détecter le BOM et les fins de ligne. Gérer CR, LF, CRLF et NEL, numéros, règle, longueur maximale, retour visuel et symboles d’espacement.
- [x] P1 · `TXT-05` · **010** · Dupliquer une sélection ou une ligne et monter ou descendre un ensemble de lignes dans les deux éditeurs.
- [x] P1 · `TXT-06` · **Commun** · Gérer indentation, conversion tabulations et espaces, commentaires, sélection par mot, recherche et remplacement dans le code des modèles.
- [x] P1 · `TXT-07` · **010** · Appliquer majuscules, minuscules ou capitales initiales. Effacer mots, fin de ligne, ligne entière, lignes blanches ou espaces finaux.
- [x] P1 · `TXT-08` · **ImHex** · Proposer coloration syntaxique et sémantique du Pattern Language, paires de délimiteurs, navigation entre crochets, pliage récursif et saut de ligne par numéro.
- [x] P1 · `TXT-09` · **ImHex** · Inclure ou exclure des occurrences du remplacement dans l’éditeur de modèles. Régler les limites de recherche, l’indentation, le nettoyage et la fin de ligne à l’enregistrement.
- [x] P2 · `TXT-10` · **010** · Prendre en charge les [jeux de caractères répertoriés](docs/010-editor.md#options), dont ANSI, OEM, EBCDIC, Macintosh, ISO, Windows, KOI8, Shift_JIS et EUC-JP.
- [x] P2 · `TXT-11` · **010** · Créer, importer et exporter des tables de caractères. Régler police, symboles, visibilité des valeurs hautes, indicateur, favoris et liste récente.
- [x] P2 · `TXT-12` · **010** · Détecter la syntaxe par nom, masque ou contenu et proposer les [47 grammaires locales](docs/010-editor.md#catalogue). Limiter le cache d’analyse syntaxique des grands fichiers.
- [x] P2 · `TXT-13` · **010** · Tirer de Tree-sitter la coloration, l’indentation, les sections, les replis, les paires de balises et l’extension de sélection. Afficher l’arbre syntaxique.
- [x] P2 · `TXT-14` · **010** · Gérer les descriptions `.syntax010`, les grammaires associées, les requêtes de coloration et les injections de langage. Accepter aussi les syntaxes définies par modèle.
- [x] P2 · `TXT-15` · **010** · Surligner automatiquement les occurrences de la sélection avec réglage de casse et de mot entier. Afficher les actions de dépôt, d’exécution et de débogage dans l’éditeur.
- [x] P2 · `TXT-16` · **010** · Formater C, C++, C#, Java, JavaScript, Objective-C, HTML, JSON et XML avec prévisualisation, puis réappliquer le dernier formatage.
- [x] P2 · `TXT-17` · **010** · Choisir styles d’accolades et options de formatage par langage. Importer ou exporter une configuration, lire les profils Artistic Style et restaurer les valeurs initiales.

<a id="prj"></a>

## PRJ · Projets, sessions et explorateur

- [x] P1 · `PRJ-01` · **Commun** · Créer, ouvrir, retrouver et fermer un projet. Restaurer les sources ouvertes et leur état d’analyse, indépendamment de la disposition des fenêtres.
- [x] P1 · `PRJ-02` · **ImHex** · Démarrer en session temporaire, la convertir en projet ou ouvrir un dossier comme projet. Sauvegarder automatiquement les métadonnées séparément des modifications binaires.
- [x] P1 · `PRJ-03` · **ImHex** · Identifier les éléments manquants, distinguer enregistrement en cours et en échec, réessayer et permettre de relocaliser ou remplacer une source.
- [x] P1 · `PRJ-04` · **010** · Gérer les projets `.1pj` et les espaces de travail `.1wk`, liés ou autonomes. Choisir les chemins relatifs, la sauvegarde automatique, « Enregistrer sous » et la réouverture au démarrage.
- [x] P1 · `PRJ-05` · **010** · Ajouter des fichiers existants, le fichier courant ou tous les fichiers ouverts. Organiser dossiers virtuels et dossiers synchronisés avec filtre, récursivité et actualisation.
- [x] P1 · `PRJ-06` · **010** · Parcourir fichiers ouverts, favoris, projets, récents et fichiers annotés. Trier par nom ou date, afficher les chemins et filtrer l’explorateur depuis une racine choisie.
- [x] P2 · `PRJ-07` · **ImHex** · Créer, renommer, copier, couper, coller et supprimer des entrées dans le dossier du projet. Restaurer la dernière entrée supprimée.
- [x] P2 · `PRJ-08` · **ImHex** · Détacher une source en conservant son analyse, réassocier ou appliquer une analyse à une autre source et copier le fichier dans le projet.
- [x] P2 · `PRJ-09` · **ImHex** · Exporter une copie autonome dans un dossier vide en vérifiant les fichiers manquants et les changements binaires en attente.
- [x] P2 · `PRJ-10` · **ImHex** · Migrer les anciens projets `.hexproj` vers un dossier. Rapporter les sources inaccessibles et correctifs impossibles à reprendre.
- [x] P2 · `PRJ-11` · **010** · Éditer la définition XML du projet, réorganiser les éléments par glissement et régler les sections, en-têtes, icônes et tris de l’espace de travail.

<a id="ui"></a>

## UI · Fenêtres, commandes et personnalisation

- [x] P0 · `UI-01` · **Commun** · Afficher plusieurs documents en onglets avec menus, raccourcis et panneaux redimensionnables. Rendre visibles la source active et la vue qui reçoit les commandes.
- [x] P0 · `UI-02` · **Commun** · Afficher position, taille du document et de la sélection, valeur courante, mode d’édition et ordre des octets dans la barre d’état ou le pied de la grille.
- [x] P0 · `UI-03` · **HF** · Utiliser une police monospace pour les données et le code. Tester contraste, haute densité de pixels, navigation au clavier et maintien de l’alignement au zoom.
- [x] P1 · `UI-04` · **Commun** · Détacher, ancrer, réordonner, masquer et réinitialiser les panneaux. Restaurer géométrie et visibilité au prochain démarrage.
- [x] P1 · `UI-05` · **010** · Dupliquer une vue du même document, la scinder, synchroniser le défilement et déplacer les onglets entre groupes horizontaux, verticaux ou flottants. Réunir les groupes.
- [x] P1 · `UI-06` · **010** · Parcourir la liste des fenêtres, détacher un onglet par glissement et configurer barre de titre, position d’ouverture, visibilité dans la barre des tâches et groupe cible par type de fichier.
- [x] P1 · `UI-07` · **ImHex** · Créer des espaces de travail nommés, changer, sauvegarder, verrouiller ou rétablir leur disposition. Prévoir une disposition minimale et l’échange de fichiers `.hexlyt`.
- [x] P1 · `UI-08` · **ImHex** · Ouvrir une palette contextuelle pour appeler un menu, changer de source, activer une vue, ouvrir un outil, calculer, convertir bases et unités de taille ou aller à une adresse.
- [x] P1 · `UI-09` · **Commun** · Personnaliser les raccourcis globaux et contextuels et l’ordre des actions de la barre d’outils. Restaurer les valeurs initiales.
- [x] P1 · `UI-10` · **010** · Lister les raccourcis et signaler ceux qui ont changé, autoriser plusieurs raccourcis par action, modifier menus et sous-menus contextuels, créer et nommer plusieurs barres.
- [x] P1 · `UI-11` · **Commun** · Configurer thèmes, couleurs, polices et tailles par zone. Fournir un mode plein écran et mémoriser les réglages.
- [x] P1 · `UI-12` · **ImHex** · Éditer et partager un thème, régler accent, styles, lissage, mise à l’échelle nette, décorations natives, barre de menus système, fenêtres multiples, premier plan et limite d’images par seconde.
- [x] P1 · `UI-13` · **010** · Créer des profils « Éditer en tant que » par type de fichier avec masques, héritage, police, largeur, couleurs, encodage, règles, mini-carte et valeurs initiales des nouveaux documents.
- [x] P1 · `UI-14` · **010** · Cliquer sur les champs d’état pour copier une taille, naviguer ou changer un réglage. Afficher aussi syntaxe, fins de ligne, tabulations, presse-papiers, base et récupération.
- [x] P2 · `UI-15` · **010** · Régler curseurs actif et inactif, forme et animation par mode, interligne, méthode de saisie Linux et barres de recherche au-dessus ou au-dessous de la grille avec masquage différé.
- [x] P2 · `UI-16` · **010** · Choisir les répertoires de sauvegarde, de travail, d’inclusions et de ressources et le dossier initial de chaque dialogue. Importer, exporter et réinitialiser les préférences par groupe ou globalement.
- [x] P2 · `UI-17` · **ImHex** · Configurer un proxy pour les services en ligne et ajouter ou retirer des dossiers de ressources.
- [x] P2 · `UI-18` · **ImHex** · Changer de langue avec repli pour les traductions absentes. Régler la palette dans le titre, le titre aléatoire, les onglets toujours visibles et l’indication du menu lors d’un raccourci.
- [x] P2 · `UI-19` · **ImHex** · Filtrer le journal par niveau de gravité et afficher le composant et le message. Afficher la consommation de ressources sous Windows.

<a id="ana"></a>

## ANA · Identification, statistiques et empreintes

- [x] P1 · `ANA-01` · **ImHex** · Reconnaître le format à partir des octets caractéristiques et de la base Magic. Afficher description, type MIME, extension, codes Apple et modèle associé, avec la raison de la correspondance.
- [x] P1 · `ANA-02` · **Commun** · Produire un histogramme et une table de fréquences sur tout le document ou une sélection. Relier classe, nombre, proportion et représentation de la valeur.
- [x] P1 · `ANA-03` · **Commun** · Mesurer l’entropie de Shannon globale et locale par blocs. Afficher la courbe et rejoindre les zones correspondantes depuis le graphique.
- [x] P1 · `ANA-04` · **Commun** · Calculer plusieurs sommes ou empreintes et copier les résultats depuis un tableau. Couvrir les sommes simples, CRC-16, CRC-16/CCITT, CRC-32, Adler-32, MD2/4/5, SHA-1, SHA-256/384/512, RIPEMD-160 et Tiger pour l’identification de fichiers.
- [x] P1 · `ANA-05` · **010** · Exclure certaines plages du calcul, choisir la largeur 8/16/32/64 et l’ordre des octets, régler la précision du résultat et les paramètres CRC.
- [x] P1 · `ANA-06` · **ImHex** · Calculer une empreinte sur du texte libre ou une région. Nommer et mémoriser les calculs. Régler les sommes repliées et choisir un profil CRC ou configurer taille, polynôme, valeur initiale, réflexions et XOR final.
- [x] P2 · `ANA-07` · **010** · Configurer le type des valeurs, le nombre de classes, les bornes d’histogramme et le nombre maximal de blocs d’entropie.
- [x] P2 · `ANA-08` · **ImHex** · Afficher la répartition des types d’octets, la part de texte lisible, les entropies minimale et maximale, les pics et creux annotés. Signaler qu’une entropie élevée reste un indice ambigu.
- [x] P2 · `ANA-09` · **ImHex** · Tracer les paires d’octets et distributions superposées, avec échantillonnage, filtre et luminosité réglables.
- [x] P2 · `ANA-10` · **ImHex** · Couvrir les autres entrées de la [liste des 74 calculs](docs/imhex.md#analyse), dont SHA-2/3, BLAKE2, xxHash, Murmur, SipHash et HMAC, via des bibliothèques éprouvées.
- [x] P2 · `ANA-11` · **ImHex** · Importer des bases `.mgc` et appliquer plusieurs règles locales YARA de classification. Lister les règles, variables et plages correspondantes, les surligner et compléter les informations de fichier.

<a id="mod"></a>

## MOD · Modèles binaires et résultats structurés

- [x] P1 · `MOD-01` · **HF** · Définir un arbre de résultats commun aux deux langages avec chemin, type, valeur, plage en bits et en octets, couleur, commentaire et diagnostic par nœud.
- [x] P1 · `MOD-02` · **Commun** · Ouvrir, éditer, enregistrer et appliquer un modèle au document choisi. Relancer, interrompre et présenter les erreurs avec ligne source et console.
- [x] P1 · `MOD-03` · **Commun** · Proposer les modèles adaptés à l’ouverture. Exploiter les masques de nom et signatures de 010, le type MIME et les octets caractéristiques d’ImHex.
- [x] P1 · `MOD-04` · **Commun** · Parcourir l’arbre de valeurs, développer ou réduire les branches, afficher nom, type, début, taille, valeur et commentaire et sélectionner les octets d’un champ.
- [x] P1 · `MOD-05` · **Commun** · Suivre le lien inverse de l’octet vers la variable. Colorer les plages, montrer leurs parents et afficher des infobulles pour les champs imbriqués.
- [x] P1 · `MOD-06` · **Commun** · Modifier un champ adressable depuis ses résultats, mettre à jour les octets et permettre l’annulation depuis la grille.
- [x] P1 · `MOD-07` · **ImHex** · Placer directement au curseur un type intégré ou défini par l’utilisateur, seul ou en tableau. Proposer l’évaluation automatique et indiquer sa progression.
- [x] P1 · `MOD-08` · **010** · Exécuter un modèle à un décalage, limiter la taille puis changer ou effacer ces paramètres. Afficher les adresses globales, locales ou relatives à l’origine du modèle.
- [x] P2 · `MOD-09` · **010** · Choisir parmi les modèles ouverts, récents et installés, mémoriser le dernier choix et associer un modèle à un fichier cible depuis la barre de fichier.
- [x] P2 · `MOD-10` · **010** · Afficher les variables locales, détacher la vue Variables, choisir colonnes et formats, rejoindre la déclaration ou la définition du type et suivre une valeur vers son adresse ou secteur.
- [x] P2 · `MOD-11` · **010** · Présenter cases à cocher, sélecteurs de couleur et drapeaux d’énumération. Respecter les champs masqués et la désactivation de l’édition.
- [x] P2 · `MOD-12` · **010** · Charger les grandes structures sur demande, optimiser les tableaux réguliers, regrouper les déclarations répétées et gérer les éléments de taille variable.
- [x] P2 · `MOD-13` · **ImHex** · Filtrer les champs, mémoriser les favoris et choisir arbre compact, dépliage automatique, liste aplatie ou mode simplifié. Paginer les résultats volumineux.
- [x] P2 · `MOD-14` · **ImHex** · Séparer les sections calculées et principales, inspecter leurs octets bruts, parcourir un système de fichiers virtuel et ouvrir les éléments extraits en mémoire.
- [x] P2 · `MOD-15` · **Commun** · Copier noms, valeurs, adresses et commentaires. Exporter les résultats en CSV/XML pour 010 et JSON/YAML/HTML pour ImHex.
- [x] P2 · `MOD-16` · **HF** · Vérifier les deux lecteurs sur une même structure BMP ou ZIP. Vérifier les positions, les tailles et les octets modifiés depuis l’arbre.

<a id="lng"></a>

## LNG · Langages de description et bibliothèques

- [x] P1 · `LNG-01` · **HF** · Définir deux profils de compatibilité testables pour `.bt` et `.hexpat` ou `.pat`. Documenter les constructions reconnues, partielles et refusées avec un exemple minimal pour chacune.
- [x] P1 · `LNG-02` · **Commun** · Décoder types scalaires signés et non signés, flottants, caractères, chaînes, tableaux, structures, unions, énumérations et champs de bits dans l’ordre d’octets demandé.
- [x] P1 · `LNG-03` · **Commun** · Prendre en charge alias, fonctions, expressions, conversions, conditions, boucles, retours, inclusions, constantes et variables locales. Distinguer stockage temporaire et champ lié au fichier.
- [x] P1 · `LNG-04` · **HF** · Arrêter proprement une lecture tronquée, une récursion excessive ou une boucle sans fin. Limiter temps, mémoire, profondeur, éléments et taille des valeurs affichées.
- [x] P2 · `LNG-05` · **010** · Couvrir les règles de déclaration de 010, arguments par défaut, passages par référence, structures paramétrées, locales et récursives, énumérations de drapeaux et tableaux de doublons.
- [x] P2 · `LNG-06` · **010** · Choisir le sens de lecture et le remplissage des champs de bits. Interpréter les énumérations et proposer des cases à cocher pour les champs d’un bit.
- [x] P2 · `LNG-07` · **010** · Gérer chaînes étroites et larges, séquences d’échappement, terminaison nulle, types de date, GUID, demi-précision et Opcode.
- [x] P2 · `LNG-08` · **010** · Prendre en charge `sizeof`, `startof`, `exists`, `function_exists`, `this` et `parentof`. Signaler les limites du dialecte 010, notamment les pointeurs C et les tableaux multidimensionnels directs.
- [x] P2 · `LNG-09` · **010** · Interpréter le préprocesseur 010, ses constantes d’environnement, inclusions, définitions conditionnelles, avertissements, erreurs et déclarations de fonctions externes.
- [x] P2 · `LNG-10` · **010** · Gérer les attributs de présentation et de placement, expressions en ligne, styles de titres, sections, marqueurs et données, fonctions personnalisées de lecture, d’écriture et de taille.
- [x] P2 · `LNG-11` · **010** · Vérifier les [392 fonctions documentées](docs/010-editor.md#api) par groupe. Couvrir interface, E/S, mathématiques, chaînes et outils avec arguments par défaut, erreurs et effets de bord. [Tests des 321 appels disponibles et des 71 refus](docs/modeles.md#vérification-des-fonctions-010).
- [x] P2 · `LNG-12` · **ImHex** · Gérer les largeurs d’entier spécifiques au Pattern Language, pointeurs typés, placements explicites, sections, espaces de noms, types paramétrés, imports et attributs de rendu.
- [x] P2 · `LNG-13` · **ImHex** · Gérer `match`, `try/catch`, arguments variadiques, paramètres d’entrée et sortie, variables d’environnement et directives de limites, d’encodage et d’ordre des bits.
- [x] P2 · `LNG-14` · **ImHex** · Vérifier les [103 fonctions enregistrées](docs/imhex.md#pl) des espaces `builtin::std` et `builtin::hex`, y compris mémoire, sections, introspection, chaînes, calculs, temps, fichiers et sélection. [Tests par groupe et limites des accès externes](docs/modeles.md#vérification-des-fonctions-pattern).
- [x] P2 · `LNG-15` · **ImHex** · Décoder JSON, BSON, CBOR, BJData, MessagePack, UBJSON et chaînes encodées comme types de modèle. Utiliser les métadonnées de la source.
- [x] P2 · `LNG-16` · **ImHex** · Proposer les décompresseurs zlib, bzip, LZMA, Zstandard, LZ4, LZF et DCL du module `decompress`, avec limite explicite sur le volume produit.

<a id="aut"></a>

## AUT · Scripts, débogage et extensions

- [x] P1 · `AUT-01` · **HF** · Demander une autorisation distincte pour les effets externes des modèles, scripts et extensions. Ouvrir un projet inconnu sans exécuter automatiquement son code.
- [x] P2 · `AUT-02` · **010** · Créer, ouvrir, éditer et exécuter des scripts `.1sc` sur la cible choisie, avec arguments, variables, sortie et valeur de retour. Lancer un modèle depuis un script et modifier ses variables.
- [x] P2 · `AUT-03` · **010** · Installer, classer et masquer les modèles ou scripts, leur attribuer un raccourci et régler leur affichage ou leur exécution à l’ouverture. Prévoir aussi lancement et arrêt de l’application pour les scripts.
- [x] P2 · `AUT-04` · **010** · Afficher l’aide des fonctions par groupe ou par ordre alphabétique, insérer un appel depuis la liste et accéder à la documentation contextuelle.
- [x] P2 · `AUT-05` · **Commun** · Poser des points d’arrêt, exécuter, interrompre, reprendre, avancer pas à pas et examiner les variables accessibles au point d’arrêt.
- [x] P2 · `AUT-06` · **010** · Activer le débogueur à la demande, gérer et persister les points d’arrêt, avancer sans entrer, entrer, sortir ou exécuter jusqu’au curseur.
- [x] P2 · `AUT-07` · **010** · Examiner pile d’appels, variables locales, infobulles, expressions surveillées et évaluation rapide. Déboguer erreurs d’exécution, structures différées et fonctions de coloration.
- [x] P2 · `AUT-08` · **010** · Régler les avertissements de compilation, dossiers d’inclusion, sortie automatique, retour au fichier cible et réaction aux erreurs d’exécution.
- [x] P2 · `AUT-09` · **010** · Gérer les décisions globales et individuelles de lecture et écriture sur d’autres fichiers et d’appel à des bibliothèques externes, avec demande, refus, autorisation et révocation.
- [x] P2 · `AUT-10` · **ImHex** · Éditer les variables d’environnement du modèle, afficher sorties et erreurs dans la console, explorer la portée globale et les portées locales du débogueur.
- [x] P2 · `AUT-11` · **HF** · Définir des interfaces Rust versionnées pour ajouter une source, un inspecteur, une commande, une vue, un rendu, un calcul ou un format sans dépendre de l’état interne d’egui.
- [x] P3 · `AUT-12` · **ImHex** · Inventorier et gérer les extensions actives au démarrage, leurs fonctions expérimentales et le chargement de scripts .NET interactifs ou en arrière-plan.
- [x] P3 · `AUT-13` · **ImHex** · Étudier les [points d’entrée C v1](docs/imhex.md#api-c-v1) pour les signets, lectures, modifications, journaux, dialogues, fournisseurs, menus et vues. Identifier les dépendances directes à ImGui.
- [x] P3 · `AUT-14` · **010** · [Évaluer séparément les fonctions natives](docs/010-editor.md#fonctions-natives) déclarées par `#link` et `#endlink`, les conventions d’appel et les restrictions de plateforme.

<a id="vis"></a>

## VIS · Visualisations et traitement par graphe

- [x] P2 · `VIS-01` · **ImHex** · Associer aux champs les rendus intégrés couleur, jauge et bouton, et ouvrir une grille hexadécimale ou une courbe d’entropie par blocs.
- [x] P2 · `VIS-02` · **ImHex** · Tracer courbes, nuages de points, signaux numériques et tableaux à partir des données d’un modèle. Identifier les paramètres manquants ou incompatibles.
- [x] P2 · `VIS-03` · **ImHex** · Afficher image encodée ou bitmap brut avec dimensions, lire des échantillons audio et interpréter un horodatage.
- [x] P2 · `VIS-04` · **ImHex** · Afficher un maillage 3D avec indices, normales, couleurs, coordonnées de texture, texture et réglages d’éclairage. Valider les dimensions des tableaux.
- [x] P2 · `VIS-05` · **ImHex** · Afficher latitude et longitude et proposer une recherche d’adresse en ligne sur demande.
- [x] P2 · `VIS-06` · **ImHex** · Créer un graphe visuel, relier des ports typés, déplacer, sélectionner, supprimer des nœuds ou des connexions et annoter le graphe.
- [x] P2 · `VIS-07` · **ImHex** · Évaluer le graphe une fois ou en continu. Présenter les résultats en surcouche, isoler les erreurs par nœud et préserver la source originale.
- [x] P2 · `VIS-08` · **ImHex** · Importer et exporter les graphes `.hexnode`. Encapsuler un sous-graphe avec entrées et sorties, puis le sauvegarder comme nœud réutilisable.
- [x] P2 · `VIS-09` · **ImHex** · Couvrir les [64 types de nœuds](docs/imhex.md#graphes), dont constantes, accès aux plages et à la sélection, conversions, sorties du modèle et affichage des valeurs.
- [x] P2 · `VIS-10` · **ImHex** · Combiner, extraire, répéter, inverser ou modifier des tampons et mesurer leur taille. Décoder hexadécimal et Base64.
- [x] P2 · `VIS-11` · **ImHex** · Relier opérations arithmétiques, statistiques, opérations sur les bits, conditions, comparaisons, opérateurs booléens et boucles.
- [x] P2 · `VIS-12` · **ImHex** · Visualiser dans le graphe des images, les fréquences d’octets, les digrammes et les distributions superposées.
- [x] P3 · `VIS-13` · **ImHex** · Évaluer le nœud de déchiffrement AES avec clé fournie par l’utilisateur pour ses propres données, via une implémentation standard.

<a id="asm"></a>

## ASM · Désassemblage et architectures

- [x] P2 · `ASM-01` · **Commun** · Désassembler la sélection ou le document. Afficher adresse, taille, octets et instruction et synchroniser chaque ligne avec la grille.
- [x] P2 · `ASM-02` · **Commun** · Choisir famille, largeur, ordre des octets et syntaxe. Couvrir x86 16/32/64, ARM et AArch64, MIPS, PowerPC, SPARC, SystemZ, XCore et M68K.
- [x] P2 · `ASM-03` · **Commun** · Présenter les instructions comme champs de modèle. Gérer les tableaux d’opcodes de taille variable et les paramètres de décodage.
- [x] P2 · `ASM-04` · **ImHex** · Distinguer adresse de début de l’image dans la source et adresse de chargement, visualiser les liens entre instructions et exporter en `.asm`.
- [x] P2 · `ASM-05` · **ImHex** · Compléter les [23 familles et variantes](docs/imhex.md#analyse) disponibles selon Capstone, dont RISC-V, WASM, MOS65XX, BPF, SuperH, TriCore, EVM, M680X et TMS320C64X.
- [x] P2 · `ASM-06` · **010** · Exposer au script le choix du mode, le texte et la longueur de l’instruction depuis un tampon ou le fichier.
- [x] P3 · `ASM-07` · **ImHex** · Charger les descriptions d’architectures personnalisées et rapporter précisément les définitions non prises en charge.

<a id="src"></a>

## SRC · Disques, mémoire et sources distantes

- [x] P1 · `SRC-01` · **HF** · Distinguer les sources persistantes, temporaires, discontinues et en direct. Représenter les trous, erreurs et plages interdites séparément des octets de valeur zéro.
- [x] P2 · `SRC-02` · **Commun** · Afficher disques, volumes et partitions disponibles avec taille, secteurs et droits d’accès. Ouvrir les périphériques autorisés en lecture seule par défaut.
- [x] P2 · `SRC-03` · **010** · Créer une image de disque ou de plage. Afficher système de fichiers, numéro de série, secteurs, grappes, pistes et cylindres lorsque disponibles.
- [x] P2 · `SRC-04` · **ImHex** · Parcourir des fichiers distants en SFTP ou les lire en mode SSH direct. Gérer le choix du fichier, la connexion et les erreurs.
- [x] P3 · `SRC-05` · **Commun** · Examiner la carte mémoire d’un processus de test autorisé, ses régions et leurs droits. Distinguer capacités par système, notamment l’absence de cette vue dans 010 Editor sous Linux.
- [x] P3 · `SRC-06` · **010** · Filtrer par tas, module ou plage, distinguer adresses locales et adresses du processus, lire les propriétés et exporter une image des plages accessibles.
- [x] P3 · `SRC-07` · **Commun** · Évaluer séparément l’écriture sur supports à taille fixe et mémoire de test. Respecter les permissions, interdire les changements de taille et indiquer les écritures sans annulation. [Essais sur image et tableau de mesures](README.md#écritures-à-taille-fixe).
- [x] P3 · `SRC-08` · **010** · Identifier le niveau de privilèges requis pour un disque et présenter l’option de redémarrage avec privilèges de 010 selon la plateforme.
- [x] P3 · `SRC-09` · **ImHex** · Connecter une cible de développement autorisée via [GDB Server](README.md#gdb-server) et distinguer l’accès en direct d’un fichier à enregistrer.
- [x] P3 · `SRC-10` · **ImHex** · Recevoir des datagrammes UDP et sélectionner un message dans une liste horodatée avec sa taille.
- [x] P3 · `SRC-11` · **ImHex** · Exposer une source personnalisée par commandes de lecture, taille, écriture, redimensionnement et sauvegarde configurées explicitement.
- [x] P3 · `SRC-12` · **ImHex** · Sur Windows, gérer une console série avec port, débit, parité, bits de données et d’arrêt, contrôle CTS, défilement, effacement et caractères EOT, ETX et SUB.

<a id="out"></a>

## OUT · Calculatrices et outils annexes

- [x] P1 · `OUT-01` · **Commun** · Évaluer des expressions dans plusieurs bases, retrouver et copier les derniers résultats et réutiliser les calculs précédents.
- [x] P1 · `OUT-02` · **Commun** · Convertir entre binaire, octal, décimal et hexadécimal. Choisir la largeur de représentation et contrôler la valeur obtenue.
- [x] P2 · `OUT-03` · **010** · Évaluer des variables, fonctions et blocs d’expressions de style C. Convertir aussi flottants, caractères ASCII, EBCDIC et Unicode dans les deux ordres.
- [x] P2 · `OUT-04` · **ImHex** · Ajouter les modes standard, ingénieur, scientifique et programmeur, et une calculatrice graphique pour tracer des fonctions.
- [x] P2 · `OUT-05` · **ImHex** · Explorer les champs IEEE 754, ajuster exposant et mantisse et basculer entre rendu simple et détaillé. Proposer une permutation d’octets autonome.
- [x] P2 · `OUT-06` · **ImHex** · Afficher la table ASCII avec octal facultatif, un sélecteur de couleur en hexadécimal, vecteur, pourcentage ou nom, et un testeur de remplacement regex.
- [x] P2 · `OUT-07` · **010** · Insérer date, heure et couleur dans le texte selon un format choisi.
- [x] P2 · `OUT-08` · **ImHex** · Décoder les noms de symboles Itanium, MSVC, Rust et D avec un outil dédié.
- [x] P2 · `OUT-09` · **ImHex** · Calculer PGCD, PPCM et coefficients de Bézout, signaler les dépassements et examiner les divisions représentées par une multiplication constante.
- [x] P2 · `OUT-10` · **ImHex** · Convertir les droits UNIX entre bits et notation numérique, y compris les bits spéciaux.
- [x] P2 · `OUT-11` · **ImHex** · Découper un fichier selon une taille libre ou un préréglage et recombiner les parties dans l’ordre choisi.
- [x] P2 · `OUT-12` · **010** · Définir des programmes externes et leur répertoire de travail. Substituer fichier, curseur, début et longueur de sélection dans les arguments.
- [x] P3 · `OUT-13` · **ImHex** · Proposer l’effacement d’un fichier par réécriture, avec mode rapide, avertissement et confirmation. Préciser les limites sur SSD et systèmes à instantanés.
- [x] P3 · `OUT-14` · **ImHex** · Proposer des requêtes HTTP avec méthode, en-têtes, corps et réponse, ainsi qu’un client et serveur TCP de test avec historique des messages et envoi depuis une source choisie.
- [x] P3 · `OUT-15` · **ImHex** · Consulter la définition d’un terme dans Wikipédia avec langue réglable.

<a id="cli"></a>

## CLI · Ligne de commande et intégrations

- [x] P1 · `CLI-01` · **Commun** · Ouvrir des fichiers, positionner la sélection et afficher l’aide depuis la ligne de commande. Transmettre les requêtes à une instance déjà ouverte lorsque ce mode est actif.
- [x] P2 · `CLI-02` · **010** · Indiquer au lancement projet, disque, processus, import, ligne, décalage, base et lecture seule par fichier ou pour tous les fichiers.
- [x] P2 · `CLI-03` · **010** · Enchaîner modèle ou script avec arguments, remplacement, comparaison, enregistrement simple ou global, fermeture et sortie conditionnelle en traitement par lots.
- [x] P2 · `CLI-04` · **010** · Démarrer sans interface, sans avertissements ou en mode de secours sans exécution automatique. Réinitialiser la disposition ou tous les réglages.
- [x] P2 · `CLI-05` · **ImHex** · Créer un document, choisir la langue et l’échelle, charger un modèle depuis son texte ou son chemin et lancer le mode d’information plein écran.
- [x] P2 · `CLI-06` · **ImHex** · Calculer une expression, afficher une plage en hexadécimal, identifier un fichier, décoder un symbole, calculer une empreinte et encoder ou décoder hexadécimal et Base64.
- [x] P2 · `CLI-07` · **ImHex** · Exposer les commandes du Pattern Language pour exécution, documentation, informations et export formaté des résultats. Ouvrir un éditeur simplifié de fichiers de sauvegarde à partir d’un modèle local ou d’un Gist.
- [x] P2 · `CLI-08` · **ImHex** · Afficher version courte ou longue et extensions installées, valider une extension, régler la verbosité, réinitialiser les paramètres et lancer les tests d’interface si compilés.
- [x] P2 · `CLI-09` · **010** · Prévoir le mode portable à chemins relatifs, la reprise des étapes d’installation, les associations de fichiers, le lanceur du bureau et le choix de Wayland sous Linux.
- [x] P3 · `CLI-10` · **ImHex** · Déclarer une entrée dans le menu contextuel Windows. Proposer dans la palette une adresse web ou une commande système explicitement validée.
- [x] P3 · `CLI-11` · **ImHex** · Étudier l’interface réseau pour découvrir les capacités et transférer du texte à l’éditeur de modèles. Rendre visibles son activation et son état.
- [x] P3 · `CLI-12` · **ImHex** · Inventorier les [sept outils MCP](docs/imhex.md#interfaces) de gestion des sources, lecture, exécution de modèles, consultation de la console et récupération des résultats. Afficher le client et la version du protocole.
- [x] P3 · `CLI-13` · **HF** · Désactiver les services de contrôle à distance par défaut et limiter les actions aux fichiers explicitement partagés. Distinguer autorisation de lecture et autorisation d’exécution.

<a id="cat"></a>

## CAT · Catalogue, installation et mises à jour

- [x] P2 · `CAT-01` · **Commun** · Parcourir un catalogue par catégorie et auteur, distinguer contenu disponible et installé, installer, mettre à jour, désinstaller et actualiser la liste.
- [x] P2 · `CAT-02` · **ImHex** · Classer les modèles, bibliothèques, encodages, nœuds, thèmes, constantes, désassembleurs, bases Magic et règles YARA. Signaler les éléments gérés par le système.
- [x] P2 · `CAT-03` · **ImHex** · Mettre à jour un élément ou l’ensemble, montrer progression et échecs.
- [x] P2 · `CAT-04` · **010** · Gérer le [catalogue de modèles et scripts](docs/010-editor.md#catalogue), ses versions, prérequis, masques, signatures, historique, statut et tri chronologique ou alphabétique.
- [x] P2 · `CAT-05` · **010** · Proposer un modèle à l’ouverture d’un fichier compatible. Permettre l’installation, le report, le refus ponctuel ou la désactivation des suggestions.
- [x] P2 · `CAT-06` · **010** · Comparer version locale, version du dépôt et version précédente. Détecter les changements locaux, conserver, écraser, fusionner, résoudre les conflits ou revenir en arrière.
- [x] P2 · `CAT-07` · **010** · Importer et exporter les listes de scripts ou modèles avec ou sans fichiers, choisir le dossier cible et gérer les doublons séparément pour les enregistrements et les fichiers.
- [x] P2 · `CAT-08` · **010** · Consulter les informations locales et distantes, surveiller les mises à jour et reconstruire le catalogue local. Conserver un état consultable hors ligne.
- [x] P2 · `CAT-09` · **HF** · Tester l’installation depuis un paquet local, afficher les permissions demandées, vérifier l’intégrité et prévoir un retour à la version précédente.
- [x] P3 · `CAT-10` · **010** · Préparer la soumission d’une ressource avec auteur, version, objet, catégorie, critères de reconnaissance et historique. Exiger une action volontaire avant publication.
- [x] P3 · `CAT-11` · **Commun** · Vérifier les mises à jour de l’application à la demande ou périodiquement et afficher les notes de version.
- [x] P3 · `CAT-12` · **ImHex** · Distinguer canal stable et versions de développement, proposer la mise à jour ou le retour au canal stable.

<a id="aid"></a>

## AID · Accueil, aide, impression et support

- [x] P1 · `AID-01` · **Commun** · Afficher au démarrage les actions rapides, les fichiers et projets récents, les astuces et l’accès à l’aide. Accepter le dépôt d’un fichier sur l’accueil.
- [x] P1 · `AID-02` · **010** · Choisir entre accueil, restauration des fichiers, document neuf ou interface vide. Régler l’écran de lancement, les actualités et le retour à l’accueil après la dernière fermeture.
- [x] P1 · `AID-03` · **Commun** · Donner accès au manuel, aux tutoriels, aux notes de version et à une boîte « À propos » avec version et licences.
- [x] P2 · `AID-04` · **ImHex** · Proposer un mode simplifié, des visites guidées interactives avec annulation, une aide au survol et un suivi des fonctions découvertes.
- [x] P2 · `AID-05` · **ImHex** · Afficher les extensions chargées, bibliothèques, contributeurs, dossiers de ressources et historique des révisions.
- [x] P2 · `AID-06` · **010** · Configurer l’impression du fichier, d’une sélection ou de pages, police, octets par ligne, marges, unités, orientation, imprimante, copies et assemblage.
- [x] P2 · `AID-07` · **010** · Définir en-têtes et pieds avec chemin, pagination, dates et heures. Prévisualiser, changer de page et revenir aux réglages avant impression.
- [x] P3 · `AID-08` · **Commun** · Donner accès à l’assistance et aux forums. Proposer un signalement de problème sans joindre automatiquement le document ouvert.
- [x] P3 · `AID-09` · **ImHex** · Présenter les échanges réseau au premier lancement. Distinguer mises à jour, statistiques d’usage et rapports de plantage, fournir un aperçu et permettre le refus.

<a id="perimetre"></a>

## Périmètre et limites

Inventaire du 26 décembre 2026 établi à partir des deux répertoires fournis. Le classement couvre les capacités utilisateur, les interfaces de script et les extensions livrées ou documentées. Il ne garantit pas la parité de chaque raccourci, dialogue, combinaison de réglages ou fonction non documentée. La vérification a porté sur les fichiers et les déclarations, sans exécution comparative des deux applications.

- **010 Editor** — L’[index local](docs/010-editor.md) rattache les 145 rubriques de l’aide Linux à un domaine. Il croise menus, chapitres spécialisés, nouveautés et API. Les 343 modèles et 97 scripts du manifeste sont listés séparément des fonctions natives. La gestion commerciale de la licence, l’achat, le renouvellement et l’assistance de l’éditeur restent des références produit. Aucune donnée personnelle de licence n’est nécessaire.
- **ImHex** — L’[index des sources](docs/imhex.md) inclut les douze modules du dépôt. La compilation locale contient seulement `builtin`, `fonts` et `ui`. Les [fichiers sources par domaine](docs/imhex.md#sources) permettent de retrouver les déclarations. Les extensions téléchargeables hors de ces répertoires ne sont pas inventoriées individuellement. Les fonctionnalités de la version de développement pourront évoluer.
- **Disponibilité à confirmer** — L’inscription de l’outil d’envoi de fichiers est commentée dans `tools_entries.cpp`. Le dialogue de questions assistées existe dans `popup_docs_question.hpp`, sans point d’ouverture retrouvé. Ils ne sont pas comptés comme commandes actives. L’utilitaire d’injection de DLL du fournisseur de processus Windows est relevé pour mémoire et laissé hors du périmètre de réalisation proposé.
- **Compatibilité** — Les noms de formats et d’API servent de cibles de vérification. Pour chaque famille, tenir une liste des cas pris en charge, des différences et des limites avant d’annoncer une compatibilité. Les annexes ne contiennent ni code des produits ni contenu des modèles de référence.

[Revenir au sommaire](#sommaire)
