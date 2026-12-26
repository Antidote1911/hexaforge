# Notes de version

## 0.1.0 · Version de travail

Cette première version regroupe l’édition de fichiers binaires, l’analyse de structures et la préparation de projets. Le manuel embarqué détaille les limites de chaque outil.

### Reprendre son travail

- L’accueil ouvre les fichiers et projets récents et propose des tutoriels hors ligne.
- Les projets enregistrent les sélections et les vues d’analyse. L’explorateur signale les fichiers à relocaliser.
- Les sections et les tris de l’explorateur sont réglables. Le mode manuel permet de réorganiser les sources par glissement. L’éditeur de définition XML vérifie les changements avant application ou copie au format `.1pj`.
- La migration des anciens projets ImHex crée un dossier autonome, applique les correctifs aux copies choisies et signale les éléments non repris dans un rapport.
- Une analyse peut rester dans le projet sans son fichier, puis être réutilisée sur une autre source ou une copie locale.
- Le gestionnaire de fichiers permet de créer, déplacer et copier des fichiers ou dossiers. La corbeille locale reste disponible après réouverture du projet.
- L’export autonome rassemble les sources et les fichiers des dossiers synchronisés avec un projet à chemins relatifs. Une liste filtrable permet de contrôler le contenu avant la copie.
- Les barres d’outils commencent en mode icônes. Elles sont personnalisables, comme les menus et les raccourcis.

### Trier et lire du texte

- La vue texte encadre les occurrences de la sélection et respecte la casse et les mots entiers sur demande.
- Le formatage présente un aperçu coloré pour neuf langages, conserve les préférences par langage et peut réappliquer le dernier profil à une autre sélection.
- Le tri stable des enregistrements binaires, des lignes ou des champs CSV présente les clés et leur adresse avant application.
- La vue texte propose 38 encodages. La grille accepte des tables de caractères personnalisées importées ou exportées au format CSV.
- La coloration par modèle accepte les règles de mots, de commentaires et de chaînes de `HighlightLineRealtime`. Un exemple pour les journaux de mesures est intégré.
- Le sélecteur de syntaxe propose 47 grammaires. Le panneau **Arbre** permet d’activer des bibliothèques Tree-sitter locales de confiance et d’explorer les sections.

### Examiner un fichier

- La grille et la vue texte partagent un historique. Les substitutions et opérations par blocs s’annulent en une étape.
- Les cartes interactives montrent les paires d’octets et la distribution des valeurs au fil du fichier, sur un échantillon ou la plage complète.
- L’histogramme accepte les entiers et les flottants, avec bornes et nombre de classes réglables. La synthèse relie la répartition des octets et les extrêmes d’entropie à la grille.
- L’inspecteur décode nombres, dates, texte et couleurs. Les vues de fréquence, d’entropie et de comparaison permettent de naviguer dans les résultats.
- Le débogueur des modèles permet de parcourir les instructions, de poser des points d’arrêt et de lire les variables et la pile d’appels. Un dépôt local conserve les copies des modèles.
- Les structures BMP, WAV et ZIP sont intégrées. Les fichiers de modèles acceptent un sous-ensemble déclaratif documenté dans l’onglet **Modèles binaires**.

### À savoir avant utilisation

Le journal local de récupération peut contenir des octets en clair. Vérifiez les préférences de fichiers avant de manipuler des documents confidentiels. Une copie de sécurité peut être activée séparément.
