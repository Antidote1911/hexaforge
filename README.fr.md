# HexaForge

[English](README.md) | **Français**

[![version](https://img.shields.io/github/v/release/Antidote1911/hexaforge?label=version&color=35a8c8)](https://github.com/Antidote1911/hexaforge/releases/latest)
[![téléchargements](https://img.shields.io/github/downloads/Antidote1911/hexaforge/total?label=t%C3%A9l%C3%A9chargements&color=2fae8f)](https://github.com/Antidote1911/hexaforge/releases)
[![Build](https://github.com/Antidote1911/hexaforge/actions/workflows/linux-appimage.yml/badge.svg)](https://github.com/Antidote1911/hexaforge/actions/workflows/linux-appimage.yml)
![système](https://img.shields.io/badge/syst%C3%A8me-Linux%20x86--64-6f5bd6)
[![licence](https://img.shields.io/badge/licence-GPL%20v3-blue)](LICENSE)

**Voyez ce que contient vraiment un fichier, et modifiez-le.**

Tout fichier est une suite de nombres appelés octets. HexaForge est un éditeur hexadécimal pour Linux : il affiche ces octets à côté du texte qu'ils représentent.
Regardez dans une sauvegarde de jeu, comparez deux versions d'un fichier, ou découvrez ce que contient un fichier mystérieux.

![HexaForge avec un fichier ouvert : ses octets et son texte, la mini-carte du fichier entier, l'inspecteur, et la courbe d'entropie en bas](docs/images/hexaforge.fr.png)

## Ce que vous pouvez faire

- **Lire et modifier** n'importe quel fichier, sous forme d'octets ou de texte, et annuler vos changements.
- **Voir tout le fichier d'un coup d'œil** : la mini-carte colore chaque type de contenu. Le texte, les zones vides et les données compactées sautent aux yeux.
- **Repérer les données compressées** : la courbe d'entropie monte là où les octets semblent aléatoires, et descend là où ils se répètent.
- **Chercher** un mot ou une suite d'octets, et **comparer** deux fichiers.
- **Comprendre** ce que vous sélectionnez : l'inspecteur l'affiche sous forme de nombre, de date, etc. Les fichiers ZIP, BMP et WAV sont découpés en parties nommées.
- **Rester chez vous** : HexaForge fonctionne hors ligne tant que vous n'activez pas ses services en ligne.

## Télécharger

Prenez la dernière version sur la **[page de téléchargement](https://github.com/Antidote1911/hexaforge/releases/latest)**. Il faut Linux sur un ordinateur Intel ou AMD 64 bits.

1. Téléchargez le fichier qui finit par `.AppImage`.
2. Dans votre gestionnaire de fichiers, faites un clic droit dessus, ouvrez **Propriétés → Permissions**, et autorisez son exécution comme programme.
3. Double-cliquez dessus pour lancer HexaForge. Il n'y a rien à installer.

Sur **Packarch**, cherchez `hexaforge` dans votre gestionnaire de paquets, installez-le, puis ouvrez **HexaForge** depuis le menu des applications.

## Essayer sans ouvrir de fichier

Appuyez sur **Ctrl+N** et tapez `48656C6C6F` sans espaces. La colonne de droite affiche **Hello**. Chaque paire de chiffres à gauche représente une lettre. **Ctrl+E** passe d'une vue à l'autre.

Pour une découverte pas à pas avec des fichiers d'exemple, choisissez **Aide → Visite guidée**.

## Explorer vos fichiers

| Raccourci | Effet |
|---|---|
| **Ctrl+O** | ouvrir un fichier ; vous pouvez aussi le glisser dans HexaForge |
| **Ctrl+F** | chercher un texte ou une suite d'octets |
| **Ctrl+Maj+M** | afficher la mini-carte |
| **Ctrl+I** | afficher la fréquence des octets et l'entropie |
| **Ctrl+Z** | annuler une modification |
| **Ctrl+Maj+S** | enregistrer une copie ; donnez-lui un autre nom pour garder l'original intact |

## Besoin d'aide ?

Quelque chose ne marche pas, ou vous avez une idée ? [Ouvrez un ticket](https://github.com/Antidote1911/hexaforge/issues). Indiquez votre numéro de version, affiché dans **Aide → À propos**.

## Pour aller plus loin

**[Documentation technique](README.technical.md)** : tous les outils, la ligne de commande, les modèles de fichiers, la compilation.

HexaForge est un logiciel libre, sous licence [GPL v3](LICENSE). Il utilise aussi [d'autres bibliothèques](docs/licences.tsv), chacune sous sa propre licence.
