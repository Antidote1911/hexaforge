# Notes de version

## 0.2.0 · Report de modifications, recherche approximative et comparaison à trois

- **Outils → Reporter des modifications** retrouve dans un troisième fichier les changements entre deux versions, même à d’autres adresses, puis les applique un par un.
- **Outils → Comparer trois documents** compare trois versions aux mêmes adresses, avec leurs taux de ressemblance et leurs blocs communs.
- **Ctrl+F** propose un seuil de **Similitude** pour trouver des séquences proches et les classer par score.

## 0.1.1 · Interface et manuel en anglais

- L’interface, les messages, l’aide des commandes et le manuel intégré sont traduits en anglais. Choisissez **English** dans **Fenêtre → Réglages des fenêtres…**, ou lancez HexaForge avec `--language en`. Le français reste la langue par défaut.
- Les commandes sans interface suivent la langue enregistrée ou l’option `--language`.
- HexaForge est publié sous licence GPL v3.

## 0.1.0 · Première version publique

Cette première version regroupe l’édition de fichiers binaires, l’analyse de structures et la préparation de projets. Le manuel embarqué détaille les limites de chaque outil.

### Reprendre son travail

- Le nouveau menu **Outils** regroupe l’analyse, la comparaison, les modèles, les calculs et les extensions. **Affichage** se limite aux vues, à la grille et à la disposition. Des séparateurs structurent les menus.
- **Apparence** propose onze thèmes, dont quatre clairs et un gris neutre. Le dossier `themes` du profil accepte d’autres thèmes, un fichier JSON par thème. La loupe de la barre d’outils ferme aussi la recherche. Les cases à cocher et les réglettes restent visibles dans tous les thèmes. Une réglette et des boutons en bas à droite changent l’échelle de l’interface en direct.
- Le clic droit de l’éditeur reprend les commandes d’édition, de copie par format et de sélection, avec icônes et séparateurs. Un menu déjà personnalisé n’est pas modifié. La barre de menus affiche les mêmes icônes.
- Les fichiers texte s’ouvrent directement en mode texte, sauf si l’option est décochée dans **Fichiers et modèles → Ouverture**. La coloration suit les règles de chaque langage, dont celles du Markdown, du HTML, du CSS et du YAML.
- Le retour visuel du mode texte passe à la ligne entre les mots.
- Trente-trois grammaires Tree-sitter libres sont intégrées. Elles colorent le code d’après sa structure, sans dossier à choisir, et permettent de replier ses blocs.
- **Tout réinitialiser…**, dans les paramètres généraux, remet HexaForge à neuf au démarrage suivant et archive l’ancien profil.
- La largeur de la mini-carte et celle des colonnes hexadécimale et ASCII se règlent en faisant glisser la ligne qui les sépare.
- L’inspecteur affiche toutes les interprétations dans une seule liste, avec un aperçu des couleurs. La sélection de la grille est entourée d’un cadre.
- **Outils → Paramètres généraux…** (**Ctrl+Alt+G**) réunit dans une fenêtre les réglages auparavant répartis entre plusieurs dialogues.
- L’enregistrement vérifie désormais le contenu du fichier temporaire avant de remplacer l’original. Vous pouvez annuler pendant la relecture sans perdre vos modifications.
- Le premier démarrage présente les échanges réseau possibles et permet de garder le profil hors ligne. La rubrique Assistance prépare un signalement à relire et à copier.
- Le catalogue prépare un paquet local à partir d’une ressource choisie. Vous pouvez vérifier la fiche et le fichier joint avant de les exporter.
- Le suivi des versions stables et des préversions est facultatif. Les notes de la dernière vérification restent disponibles hors ligne.

- Le mode de secours utilise des préférences temporaires et désactive la relance automatique des modèles. Les commandes de réinitialisation archivent les réglages concernés.
- La version détaillée, le contrôle des grammaires et les essais d’interface sont accessibles sans écran. Une option règle le niveau minimal du journal de la fenêtre.
- L’aperçu détachable prépare un PDF du document ou de la sélection. Sous Linux, il permet aussi de choisir une file CUPS et d’y envoyer les pages demandées.
- Le mode simplifié affiche les commandes essentielles avec leur nom. La **Visite guidée**, proposée sur l’accueil, ouvre les vrais outils sur des exemples et explique chacun d’eux.
- **Source par commandes** propose un exemple à taille fixe et signale les écritures externes sans annulation. Le guide décrit deux essais sur une image de 512 octets et sur un tableau en mémoire de 16 octets.
- **Fichier → Source → GDB Server…** lit les registres d’une cible de développement suspendue sur un serveur local. La vue signale les octets modifiés. Une copie figée reste consultable après la déconnexion.
- **Fichier → Mémoire de test…** ouvre une capture `.hfproc` ou, sous Linux, une publication volontaire par PID ou par nom avec `--process`. Les filtres délimitent les plages lisibles à exporter avec ou sans leurs adresses. Sept fonctions 010 permettent aussi de consulter la carte depuis un modèle ou un script.
- Au lancement, on peut créer un onglet vide, choisir la langue et l’échelle, ouvrir un modèle ou consulter la fiche d’un fichier en plein écran.
- L’aide réunit les bibliothèques, les grammaires utilisées, les dossiers de ressources, les contributeurs et les révisions disponibles hors ligne.
- La fenêtre des programmes externes montre les arguments résolus avant le lancement manuel. Chaque ligne forme un argument.
- Sous Linux, `--wayland` et `--x11` permettent de choisir le système de fenêtres. Le journal de diagnostic indique le choix effectif. Le lanceur installé par `tools/installer-bureau.py` accepte plusieurs fichiers.
- Les commandes sans interface calculent des expressions et des empreintes, affichent les octets d’une plage, identifient un format, décodent un symbole et convertissent les données en hexadécimal ou Base64 dans les deux sens.
- Le mode `--portable` place le profil à côté de l’exécutable et retrouve les documents récents déplacés avec lui.
- L’accueil ouvre les fichiers et projets récents et propose des tutoriels hors ligne.
- Les projets enregistrent les sélections et les vues d’analyse. L’explorateur signale les fichiers à relocaliser.
- Les sections et les tris de l’explorateur sont réglables. Le mode manuel permet de réorganiser les sources par glissement. L’éditeur de définition XML vérifie les changements avant application ou copie au format `.1pj`.
- La migration des anciens projets ImHex crée un dossier autonome, applique les correctifs aux copies choisies et signale les éléments non repris dans un rapport.
- Une analyse peut rester dans le projet sans son fichier, puis être réutilisée sur une autre source ou une copie locale.
- Le gestionnaire de fichiers permet de créer, déplacer et copier des fichiers ou dossiers. La corbeille locale reste disponible après réouverture du projet.
- L’export autonome rassemble les sources et les fichiers des dossiers synchronisés avec un projet à chemins relatifs. Une liste filtrable permet de contrôler le contenu avant la copie.
- Les barres d’outils commencent en mode icônes. Elles sont personnalisables, comme les menus et les raccourcis.
- **Apparence → Éditeur** propose un aperçu des curseurs d’insertion et d’écrasement, deux interlignes indépendants et la composition de texte sous Linux. Les barres de recherche et de navigation peuvent se placer en bas et se masquer après un délai réglable.
- **Outils → Paramètres généraux → Dossiers et services** règle les dossiers de départ, d’inclusions et de ressources. Les préférences se transfèrent en JSON ou se réinitialisent par groupe ou en totalité.
- Les services en ligne démarrent hors ligne. Une connexion directe, un proxy manuel ou les variables d’environnement peuvent être testés à la demande.
- La fenêtre **Requêtes HTTP et TCP** permet d’examiner une réponse HTTP ou d’échanger des octets entre un client et un serveur TCP local. La source peut être une copie de la sélection ou du document.
- Les outils comme **Sélection décodée** et les dialogues s’ouvrent par défaut dans leurs propres fenêtres, déplaçables librement entre écrans. **Fenêtre → Panneaux détachés** déplace aussi les panneaux ancrés, dont l’inspecteur.
- Les réglages de fenêtres proposent une interface anglaise avec repli en français, un titre aléatoire par session, un accès à la palette et des options pour les onglets et le surlignage des menus.
- Le journal de diagnostic filtre les événements par gravité et par texte. Il affiche la consommation CPU et mémoire du processus sous Windows et Linux.

### Trier et lire du texte

- L’éditeur de texte insère une date, une heure ou une couleur avec un aperçu et un format au choix. L’insertion préserve l’encodage et s’annule en une étape.
- La vue texte encadre les occurrences de la sélection et respecte la casse et les mots entiers sur demande.
- Le formatage présente un aperçu coloré pour neuf langages, conserve les préférences par langage et peut réappliquer le dernier profil à une autre sélection.
- Le tri stable des enregistrements binaires, des lignes ou des champs CSV présente les clés et leur adresse avant application.
- La vue texte propose 38 encodages. La grille accepte des tables de caractères personnalisées importées ou exportées au format CSV.
- La coloration par modèle accepte les règles de mots, de commentaires et de chaînes de `HighlightLineRealtime`. Un exemple pour les journaux de mesures est intégré.
- Le sélecteur de syntaxe propose 47 grammaires. Le panneau **Arbre** permet d’activer des bibliothèques Tree-sitter locales de confiance et d’explorer les sections.

### Examiner un fichier

- Les modèles 010 et Pattern calculent des mesures en virgule flottante. Les exemples de vecteur lisent deux valeurs et affichent leur longueur dans la console.
- La fenêtre Désassemblage relie les instructions à la sélection dans la grille. Elle couvre 23 familles et exporte les plages décodées en assembleur.

- Un modèle compatible peut être proposé à l’ouverture. Vous pouvez reporter ou ignorer la proposition. En cas de modification locale, la comparaison à trois colonnes permet de résoudre les conflits avant une mise à jour.

- Le catalogue détachable propose les exemples intégrés, les paquets locaux et la consultation des versions de 010 Editor. Il vérifie les empreintes, regroupe les mises à jour et permet de restaurer la version précédente.
- Les listes `.hflist` regroupent les modèles et les scripts d’un filtre, avec ou sans les fichiers. L’aperçu d’import distingue les fiches en double des fichiers à conserver ou à remplacer.
- Le catalogue peut reconstruire la liste des ressources locales et garder une copie vérifiée d’un fichier ou d’une source HTTPS. Le contrôle quotidien s’active séparément et laisse les installations à votre initiative.

- Dans les modèles Pattern Language, les types Json, Bson, Cbor, Msgpack, Ubjson, Bjdata et EncodedString relient les valeurs décodées à la grille. Les modèles peuvent interroger les métadonnées de la cible.
- Les modèles peuvent décompresser un champ vers une section calculée avec zlib, bzip2, LZMA, Zstandard, LZ4, LZF ou PKWARE DCL. Un plafond par appel borne le volume obtenu et la section ne change qu’après réussite complète.
- La bibliothèque `hexaforge-extensions` expose sept interfaces Rust versionnées indépendantes d’egui. **Outils → Extensions → Extensions Rust** permet d’essayer un outil de chaque catégorie sur la plage active ou de générer un nouveau document.
- Les modèles Pattern Language choisissent un format avec `match`, reprennent une lecture facultative avec `try` et `catch` et transmettent une liste d’arguments à la console. Des directives règlent les limites, le décodage des caractères et l’ordre des bits.

- Chaque onglet dispose d’un graphe détachable avec des ports typés, des annotations, un exemple et un historique indépendant des modifications du fichier.
- Les modèles Pattern Language acceptent des entrées entières ou booléennes par onglet. Le graphe peut réutiliser leurs sorties nommées et se mettre à jour après chaque exécution.
- Le graphe peut inverser, extraire, répéter, assembler, modifier et décoder des tampons en une fois ou en continu. Les surcouches montrent les résultats dans la grille en préservant le fichier.
- Les calculs du graphe comprennent les statistiques, les opérations sur les bits, les comparaisons, les conditions et les boucles à accumulateur entier.
- Les 64 types de nœuds recensés ont un équivalent. Le déchiffrement AES utilise une clé fournie par l’utilisateur, exclue des fichiers de graphes et de leur historique.
- Les nœuds du graphe affichent aussi les images encodées ou RGBA, la fréquence des octets, les digrammes et la distribution en couches. Un double-clic agrandit la vue.
- Les graphes et les nœuds réutilisables se sauvegardent au format `.hexnode`. Une option d’export déplie les sous-graphes pour ImHex.
- Dans Structure, les champs peuvent afficher une jauge, une couleur ou un bouton. Une fenêtre détachable relie la courbe d’entropie aux pages hexadécimales du champ et à la sélection dans l’éditeur.
- Les séries numériques proposent une courbe, un nuage de points, un signal par bit et un tableau des valeurs avec leurs adresses et leurs octets.
- La vue multimédia décode les images et les bitmaps des champs, lit des extraits PCM sur demande et compare les formats d’horodatage.
- Le visualiseur 3D associe sommets, indices, normales, couleurs, coordonnées UV et texture. Cliquer sur une face sélectionne les octets correspondants dans l’éditeur.
- Les coordonnées se consultent hors ligne en degrés décimaux ou en degrés, minutes et secondes. La recherche d’adresse passe par le navigateur après confirmation de la paire à transmettre.
- Un fichier ou l’onglet actif peut être découpé en parties de taille libre ou prédéfinie. La recombinaison suit l’ordre affiché et conserve les destinations existantes.
- Les convertisseurs affichent le PGCD, le PPCM et les coefficients de Bézout. Le vérificateur de division par multiplication signale un exemple de résultat inexact lorsque les deux calculs diffèrent.
- **Ctrl+Maj+K** ouvre une calculatrice détachable qui réunit les entiers, les modes standard, scientifique et ingénieur, les courbes interactives, les expressions de style C et les conversions de flottants et de texte.
- **Outils → Convertisseurs** propose aussi des fenêtres indépendantes pour les droits UNIX, les flottants IEEE 754, la permutation d’octets, la table ASCII, les couleurs, les essais de remplacement par expression régulière et le décodage de symboles.
- **Ctrl+Alt+K** propose 90 calculs filtrables, dont SHA-3, BLAKE2, xxHash, Murmur, SipHash et HMAC. Les anciens profils gardent leurs choix. Les clés restent hors des profils.
- **Ctrl+Maj+I → Magic et YARA** applique des bases compilées et des règles locales au document ou à la sélection. Les plages reconnues se retrouvent dans la grille et dans la vue texte.
- La grille et la vue texte partagent un historique. Les substitutions et opérations par blocs s’annulent en une étape.
- Les cartes interactives montrent les paires d’octets et la distribution des valeurs au fil du fichier, sur un échantillon ou la plage complète.
- L’histogramme accepte les entiers et les flottants, avec bornes et nombre de classes réglables. La synthèse relie la répartition des octets et les extrêmes d’entropie à la grille.
- L’inspecteur décode nombres, dates, texte et couleurs. Les vues de fréquence, d’entropie et de comparaison permettent de naviguer dans les résultats.
- La barre des onglets associe à chaque fichier un modèle ouvert, récent ou installé. La liste propose le dernier choix lorsque la mémorisation des fichiers est active.
- **Modèles → Réglages** permet de choisir quand ouvrir la fenêtre de sortie, comment gérer les avertissements et quel onglet afficher après une exécution manuelle.
- **Modèles → Environnement** définit les entrées de chaque onglet Pattern Language. La console conserve les messages émis avant une erreur. Le débogueur distingue les portées globales et locales.
- Les modèles peuvent interroger la sélection et les signets, produire du texte dans la console, émettre un avertissement ou signaler une assertion à la ligne concernée.
- Les modèles 010 lisent des lignes à une adresse donnée et peuvent traiter des chaînes, copier des octets dans un tampon local ou rechercher un motif par expression régulière.
- **Modèles → Fonctions…** présente les 392 noms de référence par groupe. **F1** indique les limites des 321 fonctions disponibles et explique le refus des 71 autres.
- Les modèles peuvent compter les octets, calculer une empreinte et chercher des données typées. Le curseur, les signets et les dix presse-papiers restent privés pendant l’exécution. Les scripts proposent aussi le remplacement, les opérations numériques et le tri dans un aperçu annulable.
- La fenêtre **Scripts 010** exécute un sous-ensemble des scripts `.1sc` sur un document ou une sélection. Elle affiche les arguments, la sortie, les variables et le retour. Les écritures dans les champs entiers du modèle choisi passent par un aperçu et une confirmation unique.
- **Mes modèles et scripts** classe les sources installées, enregistre leurs raccourcis et gère les lancements volontaires à l’ouverture, au démarrage ou à la fermeture. Le journal signale les changements de source. La saisie d’un raccourci attend désormais la touche qui suit Ctrl, Maj ou Alt sous Wayland.
- Les modèles Binary Template peuvent renommer, colorer et positionner leurs champs. Les conversions d’écriture sur entiers se valident avant modification et s’annulent en une fois.
- Le préprocesseur 010 prend en compte les constantes et les branches conditionnelles lors de l’analyse et de l’export de projet. Les avertissements apparaissent dans la console du modèle.
- Les modèles Binary Template lisent les chaînes UTF-8 et UTF-16, les dates DOS, Unix et Windows et les GUID. Les champs `Opcode` montrent chaque instruction x86 ou ARM avec sa taille et son adresse.
- Les modèles Binary Template peuvent vérifier la présence d’un champ ou d’une fonction, lire les positions et les tailles et passer une structure du fichier à une fonction en lecture seule.
- Les déclarations Binary Template acceptent plusieurs variables par ligne, des structures paramétrées ou locales, des références à des entiers locaux et des valeurs par défaut.
- Les modèles Binary Template lisent les champs de bits dans les deux sens, avec ou sans bourrage. Les énumérations et les drapeaux acceptent une largeur en bits et les cases automatiques sont réglables.
- Les modèles Pattern Language peuvent construire des sections et organiser des fichiers virtuels. Le navigateur montre leurs octets bruts et ouvre les extraits en mémoire.
- Les structures à la demande et les tableaux paginés limitent les champs chargés. L’arbre regroupe les déclarations répétées et conserve les adresses de chaque occurrence.
- Le panneau **Structure** affiche les cases à cocher, les couleurs RVB et RVBA et les drapeaux d’énumération des modèles `.bt`. Il prend en compte les champs masqués et protégés.
- La table **Variables** affiche aussi les variables locales. Ses colonnes et ses formats sont réglables. La fenêtre détachable relie les champs au code, aux adresses et aux secteurs.
- Le débogueur des modèles permet de parcourir les instructions, de poser des points d’arrêt et de lire les variables et la pile d’appels. Il évalue les expressions entières, suit jusqu’à seize expressions par session et conserve la pile en cas d’erreur d’exécution. Un dépôt local conserve les copies des modèles.
- Les structures BMP, WAV et ZIP sont intégrées. Les fichiers de modèles acceptent un sous-ensemble déclaratif documenté dans l’onglet **Modèles binaires**.

### À savoir avant utilisation

Le journal local de récupération peut contenir des octets en clair. Vérifiez les préférences de fichiers avant de manipuler des documents confidentiels. Une copie de sécurité peut être activée séparément.
