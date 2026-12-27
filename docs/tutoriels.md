# Premiers pas

Ces exercices utilisent un document temporaire. Les raccourcis indiqués sont ceux de la configuration initiale. La palette de commandes permet de retrouver une action après personnalisation.

## Lire le même fichier en texte et en hexadécimal

1. Dans **Aide → Prise en main…**, gardez *Exemple capteurs.cpp · lecture seule* et choisissez **Lire du code C++**.
2. Appuyez sur **Ctrl+E**. La première ligne commence par `#include` et la barre d’état indique **C / C++**.
3. Appuyez sur **Ctrl+A**, puis sur **Ctrl+E**. La sélection couvre les mêmes 268 octets. Les quatre premiers sont `23 69 6E 63`, soit `#inc`.
4. Pour lire le texte à côté de la grille, ouvrez **Toutes les visites → Utiliser plusieurs écrans**. Utilisez **Ctrl+Maj+T** puis déplacez *Sélection décodée* par sa barre de titre. Une fois la visite terminée, sélectionnez les quatre premiers octets et vérifiez que la fenêtre affiche `#inc`.

## Modifier deux octets

1. Créez un document avec **Ctrl+N** et entrez `48 65 78 61` dans la grille, sans les espaces. La colonne de droite indique **Hexa**.
2. Appuyez sur **Début**, puis sur **→** pour viser le deuxième octet. La barre d’état doit indiquer `0x01`.
3. Vérifiez le mode écrasement **ÉCR**. La touche **Inser** bascule entre les deux modes. Tapez `45` pour obtenir **HExa**.
4. Appuyez sur **Ctrl+Z**. La colonne de droite indique de nouveau **Hexa**.
5. Avec **Ctrl+Maj+S**, choisissez un nouveau nom et vérifiez que le fichier fait quatre octets.

## Vérifier l’ordre des octets

1. Dans un nouvel onglet, entrez `01 02 03 04`.
2. Revenez au début du document. Affichez l’inspecteur par le menu **Affichage**.
3. En petit-boutiste **LE**, l’entier non signé de 16 bits vaut **513**. Les deux premiers octets représentent 1 + 2 × 256.
4. Passez en grand-boutiste **BE**. La valeur devient **258**. Cette présentation laisse le contenu inchangé.
5. Sélectionnez les deux premiers octets puis ouvrez **Analyse**. Choisissez **Sélection** et vérifiez la présence d’un exemplaire de chaque valeur.

## Retrouver un motif avec un joker

1. Dans un nouvel onglet, entrez `AA 10 FF 00 AA 11 FF`.
2. Avec **Ctrl+F**, choisissez la recherche hexadécimale. Entrez `AA ?? FF` et lancez la recherche.
3. Les résultats se trouvent aux positions **0** et **4**. Parcourez-les avec **F3**.
4. Sélectionnez un résultat puis utilisez **Ctrl+B** pour lui donner un nom. Pour retrouver les signets après fermeture, enregistrez le fichier sur disque.

## Reprendre une analyse

1. Ouvrez un fichier ZIP sur disque et affichez sa structure avec **Ctrl+T**.
2. Sélectionnez un champ pour retrouver ses octets dans la grille.
3. Choisissez **Projet → Créer depuis la session**. Donnez au projet un nom inédit dans le dossier du fichier.
4. Fermez le projet, puis l’onglet du ZIP. Retrouvez le projet dans **Projet → Projets récents**.
5. Vérifiez que la sélection et la structure sont restaurées. Les modèles externes attendent une action explicite avec **F5**.
