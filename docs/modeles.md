# Modèles binaires

[Guide de l’éditeur](../README.md) · [Liste des tâches](../TODO.md)

Les deux profils interprètent un sous-ensemble des deux langages. Ils construisent le même arbre de champs et ne modifient jamais la cible pendant l’analyse. Les écritures passent par les commandes normales de l’éditeur. L’ouverture d’un fichier de modèle ne lance aucune analyse.

## Essai sur une image BMP

1. Ouvrez un fichier BMP comportant un en-tête DIB de 40 octets ou plus.
2. Affichez **Modèles binaires** avec **Ctrl+Maj+P**. Ouvrez [bitmap.bt](../examples/models/bitmap.bt) ou [bitmap.hexpat](../examples/models/bitmap.hexpat). Les fichiers sont éditables en vue texte, avec la recherche, le remplacement et l’historique habituels.
3. Choisissez le BMP comme **Cible**, puis **Document** et **Appliquer** ou **F5**. Dans les deux profils, le champ `image.largeur` se trouve à l’offset 18 et occupe quatre octets signés en petit-boutiste. Les exemples décrivent les 30 premiers octets. Ils ne valident pas la signature.
4. Cliquez sur un champ pour retrouver ses octets, ou double-cliquez sur un nombre pour le modifier. **Ctrl+Z** annule l’écriture. **Auto** relance l’analyse après une courte pause lors de la modification du modèle ou des données, tant que le panneau reste ouvert.
5. Le bouton **Éditer** ramène à la source. **Ctrl+S** enregistre l’onglet actif. En cas d’erreur, **Ligne** retrouve la déclaration et **Console** affiche les 40 derniers messages.

**Sélection** fige la plage sélectionnée au moment du clic. Toutes les adresses utilisées dans le code partent du début de cette plage, y compris les décalages absolus du modèle. La grille affiche les adresses du document. Cliquez à nouveau sur **Sélection** pour actualiser les bornes.

**Placer au curseur** mémorise l’offset physique de la cible. Saisissez un nom de type, par exemple `u16`, `uint` ou `Entete`. Le sélecteur **Tableau** ajoute un nombre d’éléments. Le lecteur utilise les définitions de la source éventuelle et l’ordre des octets de la cible, puis applique les indications locales de chaque champ. Il ignore les instructions de placement au niveau global. **Sans modèle** autorise les types intégrés du profil sélectionné.

## Déboguer un modèle

Ouvrez une cible puis le modèle à examiner. La flèche de la barre de texte exécute le modèle de cet onglet. Le bouton du débogueur ou **Ctrl+F5** ouvre le même modèle en pause avant sa première instruction exécutable. Le débogage désactive la réévaluation automatique.

- Cliquez entre la flèche de repli et le numéro de ligne pour poser ou enlever un point rouge. **Maj+F9** agit sur la ligne courante. Un arrêt ne se produit que si le lecteur passe par une instruction de cette ligne. Les lignes vides et les commentaires ne déclenchent rien.
- **Alt+F5** reprend jusqu’au prochain point ou jusqu’à la fin. Le bouton de pause interrompt le lecteur à la prochaine instruction. **Maj+F5** ou la fermeture du débogueur interrompt le calcul et abandonne les résultats en attente.
- **F8** entre dans un appel. **F10** avance sans entrer. **Maj+F10** sort de l’appel ou de la structure. Placez le curseur sur une autre instruction puis utilisez **Alt+F10** pour la rejoindre lors de l’exécution. Les points d’arrêt restent prioritaires.
- Le fond jaune marque la prochaine instruction. La fenêtre indique la position de lecture, la pile des fonctions et les variables entières accessibles. Filtrez les noms ou affichez les valeurs en hexadécimal. Les deux groupes sont limités à 512 valeurs chacun. Une instruction incluse renvoie à la ligne de la directive du fichier principal.
- Les points posés sur un modèle enregistré conservent le chemin du fichier et les numéros de ligne en clair dans `model-breakpoints.json`. Ils restent attachés aux numéros de ligne après modification du texte. Retirez le dernier point pour supprimer cette entrée. Les points d’un onglet sans chemin restent en mémoire.

Pour un essai, créez un document contenant `03 01 12 00 34 12 01 24` et ouvrez [mesures.bt](../examples/models/mesures.bt). Posez un point ligne 20, puis utilisez **Ctrl+F5**, **Alt+F5** et **F8**. Dans `borner`, les arguments valent 3 et 32. **Maj+F10** revient à la boucle. Reprenez pour afficher les trois mesures dans l’arbre. Une modification de la cible ou du modèle invalide la session. Le temps d’attente en pause ne compte pas dans le budget d’exécution.

## Dépôt local

L’icône du tiroir ouvre le dossier `models` de la configuration, ou un dossier choisi pour la session. **Ajouter une copie** y enregistre le texte UTF-8 courant, y compris les modifications non enregistrées de l’onglet. Choisissez un nom de fichier simple avec une extension `.bt`, `.hexpat` ou `.pat`. Un nom existant est refusé. Les fichiers inclus sont à gérer séparément. Filtrez les modèles par nom et cliquez pour en ouvrir un sans exécution automatique. Cette liste locale accepte jusqu’à 4 096 fichiers.

## Accès aux fichiers inclus

Un modèle déjà enregistré peut utiliser `#include "types.bt"` ou `#include <types/entete.hexpat>` sur une ligne séparée. Le chemin part du dossier du fichier qui contient la directive. Les chemins absolus, la remontée avec `..` et les liens symboliques dans le chemin inclus sont refusés. Les sources doivent être en UTF-8. La limite cumulée est de 1 Mio, avec 32 directives au maximum et jusqu’à 12 niveaux d’imbrication.

Lancez l’évaluation avec **F5**. Avant la lecture sur disque, le dialogue indique le modèle, la ligne et le chemin demandé. **Échap** ou **Refuser** arrête le traitement. **Autoriser cette lecture** charge seulement ce fichier pour cette évaluation. Aucune décision ne persiste. Un changement de modèle ou de cible invalide une demande en attente. L’analyse automatique s’arrête si elle rencontre une inclusion.

La restauration d’un projet ou d’une session interrompt l’évaluation automatique. Les modèles associés restent à vérifier et à lancer à la main. Le moteur ne lance aucun programme externe et n’exécute aucun script ou module natif.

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
| Partiel | Les champs `ushort mode : 3;` se partagent des unités de même taille, avec bourrage. Le premier bit est celui de poids faible en petit-boutiste, de poids fort en grand-boutiste. Les fonctions de changement de sens et le compactage sans bourrage sont absents. |
| Refusé | Appels système, bibliothèques externes et attributs de présentation. |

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
| Pris en charge | `#pragma endian big` ou `little`, `le`, `be`, placement global explicite avec `@ 0x10` ou `@ $` pour poursuivre à la position courante. `u8`, `s8` et largeurs 16, 24, 32, 48, 64. `float`, `double`, `char`. |
| Pris en charge | `using Mot = u16;`, structures, unions, `enum Mode : u8 { A, B };`, tableaux à une dimension, `char nom[] @ 0;` terminé par zéro, `padding[4];` dans une structure. |
| Partiel | `bitfield F { signed n : 3; reste : 5; };` accepte les champs nommés de 1 à 64 bits, sans imbrication. Les groupes sont arrondis à l’octet. Les attributs et plages de valeurs dans une énumération sont absents. |
| Refusé | `u8 v[while(true)] @ 0;`, imports de modules, sections calculées et appels externes. |

## Expressions, fonctions et conditions

Les deux exemples [mesures.bt](../examples/models/mesures.bt) et [mesures.hexpat](../examples/models/mesures.hexpat) lisent une série de valeurs de largeur variable. Dans un nouveau document, collez `03 01 20 02 34 12 01 7F` sous forme d’octets. Ouvrez un des exemples et appliquez-le au document. Vous obtenez trois structures. Le champ `mesure[1].valeur` vaut 4 660 et occupe les octets 4 et 5. Le compteur de boucle et la limite locale n’occupent aucun octet.

- Dans un [Binary Template](https://www.sweetscape.com/010editor/manual/Functions.htm), utilisez `local int i = 0;`, une constante `const uint maximum = 32;`, une fonction avec un type de retour et des points-virgules dans la boucle `for`.
- En [Pattern Language](https://docs.werwolv.net/pattern-language/core-language/functions), utilisez `u32 i = 0;` pour un temporaire et `u32 i @ $;` pour un champ. Une fonction commence par `fn`. Les parties de la boucle `for` sont séparées par des virgules.
- Les instructions `if`, `else`, `while`, `for`, `continue`, `break` et `return` sont disponibles. La lecture d’un champ dépend de la branche choisie. Les champs lus plusieurs fois dans une boucle reçoivent des indices successifs. Les expressions peuvent référencer `tableau[i].taille`.
- Les calculs entiers acceptent les opérateurs arithmétiques, logiques, binaires, les comparaisons et la condition ternaire. Les branches inutiles de `&&`, `||` et `?:` sont ignorées. Les calculs intermédiaires utilisent 128 bits signés avec contrôle du débordement. Une conversion explicite réduit la valeur à la largeur du type, par exemple `(ubyte)257` ou `u8(257)`.
- Les fonctions reçoivent jusqu’à 16 paramètres entiers par valeur. Les variables locales respectent la portée des blocs. Seules les variables temporaires modifiables acceptent une affectation. Les fonctions de calcul ne déclarent aucun champ lié à la cible.

## Limites communes

- Les longueurs et positions utilisent un entier constant, une position ou un champ entier non négatif déjà lu, par exemple `entete.nombre`. Les pointeurs, le calcul flottant, les appels par référence et les arguments facultatifs restent à ajouter. Les commentaires `//` et `/* … */` sont acceptés.
- Les caractères et chaînes sont affichés en UTF-8 avec substitution des séquences invalides. Les tableaux de caractères s’arrêtent visuellement au premier zéro. Un tableau de taille fixe occupe toute la taille déclarée. Les champs de bits, chaînes et énumérations restent en lecture seule dans l’arbre.
- Le texte source est limité à 1 Mio et 65 536 jetons. L’exécution est limitée à 250 000 opérations, 20 niveaux de blocs et 48 niveaux imbriqués de calcul et d’appel. Par défaut, une analyse dispose de 3 secondes, de 20 000 champs, d’une profondeur de 24 niveaux, de 4 096 octets par chaîne et d’un budget estimé de 16 Mio pour le lecteur. Cette estimation couvre les jetons, les variables locales et les champs. Elle ne limite pas la mémoire totale du processus.
- Une lecture hors de la plage, un trou dans les données lues, une interruption ou le dépassement d’une limite annule le résultat. Une boucle non reconnue est rejetée dès l’analyse syntaxique. Les résultats d’une ancienne révision sont écartés.
- Les [tests des deux profils](../crates/models/tests/language.rs) vérifient les adresses, les valeurs, le double ordre des octets, les écritures et les erreurs sur des données synthétiques.
