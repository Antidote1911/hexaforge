# 010 Editor · index de couverture

[Retour au TODO](../TODO.md) · [Rubriques](#rubriques) · [Menus](#menus) · [Préférences](#options) · [API](#api) · [Ressources locales](#catalogue)

**010 Editor 17.0.3, 64 bits, aide Linux.** Source locale `../010editor/010Editor.qch`, consultée en lecture seule. Les noms anglais servent à retrouver une entrée dans l’application. Les listes recensent des capacités de référence, sans présumer leur disponibilité sous Linux ni leur future compatibilité avec HexaForge.

Le contrôle porte sur **145 pages HTML**, **13 menus**, **27 rubriques de réglages** et **392 noms de fonctions**. Les pages, options, commandes et fonctions se recoupent. Ces totaux ne s’additionnent pas.

<a id="rubriques"></a>

## Rubriques du manuel

Chaque page est affectée à une rubrique principale du TODO. Pour retrouver une page, chercher `html/<nom>.htm` dans le fichier d’aide. Les menus transversaux ont aussi des renvois dans les lots concernés. `Blank` est une page vide. Les notes de version et la licence apportent du contexte.

| Lot | Pages de l’aide |
|---|---|
| [SOC](../TODO.md#soc) · Socle Rust, affichage sombre et grands fichiers | `DataEngine` · `IntroEditing` · `Introduction` |
| [DOC](../TODO.md#doc) · Documents, ouverture et enregistrement | `MenuFile` · `OpeningFiles` · `OptionsOpening` · `Properties` · `SavingFiles` |
| [REC](../TODO.md#rec) · Historique, sauvegardes et récupération | `OptionsBackups` · `OptionsCache` · `Recovery` |
| [HEX](../TODO.md#hex) · Grille hexadécimale et saisie | `UsingHexEditor` · `OptionsHexEditor` · `InsertBytes` · `InsertFiles` · `SetFileSize` · `ByteOrdering` |
| [NAV](../TODO.md#nav) · Navigation et sélection | `MenuSelect` · `Goto` · `SelectRange` · `SelectingBytes` · `ColumnMode` · `Navigation` · `NumberSystems` |
| [COP](../TODO.md#cop) · Presse-papiers, import et export | `UsingClipboard` · `PasteSpecial` · `ImportExport` · `OptionsImporting` |
| [INS](../TODO.md#ins) · Inspecteur et tableaux de valeurs | `Inspector` · `OptionsInspector` · `Tables` |
| [FND](../TODO.md#fnd) · Recherche, extraction et remplacement | `MenuSearch` · `Find` · `FindStrings` · `FindInFiles` · `RegularExpressions` · `Replace` · `ReplaceInFiles` |
| [REP](../TODO.md#rep) · Signets, couleurs et mini-carte | `Bookmarks` · `OptionsHighlights` · `MiniMap` |
| [DIF](../TODO.md#dif) · Comparaison, fusion et correctifs | `Compare` |
| [OPS](../TODO.md#ops) · Opérations par blocs, conversions et tri | `Operations` · `Convert` · `Sort` |
| [TXT](../TODO.md#txt) · Texte, encodages et édition de code | `UsingTextEditor` · `OptionsTextEditor` · `OptionsCharSets` · `MenuFormat` · `Beautify` · `Syntax` · `Treesitter` · `WritingSyntaxes` · `WritingTreesitter` · `OptionsSyntax` |
| [PRJ](../TODO.md#prj) · Projets, sessions et explorateur | `MenuProject` · `Project` · `Workspace` · `OptionsWorkspace` |
| [UI](../TODO.md#ui) · Fenêtres, commandes et personnalisation | `MenuEdit` · `MenuView` · `MenuWindow` · `DockWindows` · `UsingFileTabs` · `StatusBar` · `ToolBars` · `Interfaces` · `OptionsInterfaces` · `OptionsEditor` · `OptionsGeneral` · `OptionsColors` · `OptionsFonts` · `OptionsKeyboard` · `OptionsMenus` · `OptionsToolbars` · `OptionsDirectories` · `OptionsFileDialogs` |
| [ANA](../TODO.md#ana) · Identification, statistiques et empreintes | `CheckSum` · `Histograms` |
| [MOD](../TODO.md#mod) · Modèles binaires et résultats structurés | `IntroTemplates` · `IntroTempScripts` · `MenuTemplates` · `OptionsTemplates` · `Running` · `TemplateResults` · `TemplateVariables` · `TemplateLimitations` · `OnDemand` · `CustomVariables` |
| [LNG](../TODO.md#lng) · Langages de description et bibliothèques | `ArraysDuplicates` · `ArraysStrings` · `Bitfields` · `ControlStatements` · `DataTypes` · `Expressions` · `Functions` · `Includes` · `Preprocessor` · `Sizeof` · `Structs` · `FuncIO` · `FuncMath` · `FuncString` |
| [AUT](../TODO.md#aut) · Scripts, débogage et extensions | `MenuScripts` · `IntroScripts` · `EditingWithScripts` · `ScriptVariables` · `ScriptDLL` · `Debug` · `MenuDebug` · `OptionsCompiling` · `OptionsPermissions` · `OptionsScripts` · `FuncInterface` · `FuncTools` |
| [ASM](../TODO.md#asm) · Désassemblage et architectures | `Disassembler` · `DisassemblerTemplates` |
| [SRC](../TODO.md#src) · Disques, mémoire et sources distantes | `EditingDrives` · `EditingProcesses` |
| [OUT](../TODO.md#out) · Calculatrices et outils annexes | `MenuTools` · `Calculator` · `BaseConverter` · `OptionsPrograms` |
| [CLI](../TODO.md#cli) · Ligne de commande et intégrations | `CommandLine` · `Portable` |
| [CAT](../TODO.md#cat) · Catalogue, installation et mises à jour | `RepositoryDialog` · `RepositoryIntro` · `RepositoryMenu` · `RepositoryMerge` · `RepositoryOpen` · `RepositorySubmit` · `RepositoryUpdate` · `OptionsRepository` |
| [AID](../TODO.md#aid) · Accueil, aide, impression et support | `MenuHelp` · `StartupPage` · `Printing` · `PrintPreview` · `PageSetup` · `Support` · `BuyNow` · `License` · `PreviousVersions` · `ReleaseNotes` · `WhatsNew` · `Blank` |

<a id="menus"></a>

## Menus documentés

Les **218 libellés** ci-dessous sont les entrées en gras des pages `Menu*.htm`. Une liste dynamique occupe une entrée. Les sous-commandes, raccourcis et commandes contextuelles sont répartis dans le TODO. Les pages `Beautify`, `Sort` et `WhatsNew` ajoutent notamment **Beautify**, **Beautify Again** et **Sort**, absents des récapitulatifs Format et Tools.

### Debug Menu · [AUT](../TODO.md#aut)

- `Debugging Enabled` · `Start Debugging` · `Continue` · `Pause`
- `Stop Script/Template` · `Step Over` · `Step Into` · `Step Out`
- `Toggle Breakpoint` · `View Breakpoints` · `Delete All Breakpoints` · `Quick Watch`
- `View Watches` · `View Call Stack`

### Edit Menu · [UI](../TODO.md#ui)

- `Undo` · `Redo` · `Cut` · `Copy`
- `Copy As > Copy as Hex Text` · `Copy As > Copy As (export_type)` · `Paste` · `Paste Special`
- `Paste From > Paste from Hex Text` · `Paste From > Paste from (import_type)` · `Delete` · `Go Back`
- `Go Forward` · `Clipboard > (Clipboard List)` · `Clipboard > Clear All Clipboards` · `Select All`
- `Select Range` · `Insert/Overwrite > Insert File` · `Insert/Overwrite > Insert Bytes` · `Insert/Overwrite > Overwrite File`
- `Insert/Overwrite > Overwrite Bytes` · `Insert Color` · `Insert Date/Time` · `Set File Size`
- `Read Only` · `Keep File Time` · `Properties`

### File Menu · [DOC](../TODO.md#doc)

- `New` · `Open File` · `Open Drive` · `Open Process`
- `Open Recent` · `Save` · `Save As` · `Save a Copy`
- `Save Selection` · `Save All` · `Close` · `Close All`
- `Revert/Refresh` · `Special > Rename File` · `Special > Delete File` · `Special > E-mail File`
- `Special > Restart as Administrator` · `Special > Manage Recovery Files` · `Import Hex` · `Export Hex`
- `Print` · `Print Preview` · `Page Setup` · `Exit`

L’aide locale 17.0.3 (`EditingProcesses`) signale que la vue des processus est indisponible sous Linux dans 010 Editor. La rubrique `CommandLine` décrit la forme `-process:` avec un PID ou un nom. Dans HexaForge, [Mémoire de test](../README.md#mémoire-de-test) lit les régions publiées volontairement sous Linux et les captures enregistrées sur tous les systèmes.

### Format Menu · [TXT](../TODO.md#txt)

- `Uppercase` · `Lowercase` · `Capitalize` · `Duplicate`
- `Move Lines Up` · `Move Lines Down` · `Tabify` · `Untabify`
- `Comment Selection` · `Uncomment Selection` · `Increase Line Indent` · `Decrease Line Indent`
- `Delete Line` · `Delete Blank Lines` · `Delete Left Word` · `Delete Right Word`
- `Delete to End of Line` · `Trim Trailing Whitespace`

### Help Menu · [AID](../TODO.md#aid)

- `Help Topics` · `SweetScape Homepage` · `010 Editor Homepage` · `Buy Now`
- `Tutorials > Introduction to Binary Templates` · `Tutorials > Writing Binary Templates` · `Tutorials > Using the Repository` · `Check for Updates`
- `View Release Notes` · `View Shortcut List` · `View Repository Status` · `View Repository History`
- `Support on the Web` · `Support by E-mail` · `Support Forum` · `About`

### Project Menu · [PRJ](../TODO.md#prj)

- `New Project/Workspace` · `Open Project/Workspace` · `Open Recent Projects` · `Save Project`
- `Save Project As` · `Close Project` · `Save Workspace As` · `Add to Project`
- `Project Options` · `Refresh Folders`

### Scripts Menu · [AUT](../TODO.md#aut)

- `New Script` · `Open Script` · `Edit Script` · `Run Script`
- `Continue Script or Template` · `Stop Script` · `(Installed Script List)` · `View Installed Scripts`
- `Script Repository`

### Find Menu · [FND](../TODO.md#fnd)

- `Find` · `Find Next` · `Find Previous` · `Replace`
- `Replace Next` · `Replace Previous` · `Find Strings` · `Find in Files`
- `Replace in Files` · `Count Occurrences` · `Goto` · `Goto Again`
- `Add/Edit Bookmark` · `Toggle Bookmark` · `Next Bookmark` · `Previous Bookmark`
- `Clear All Bookmarks` · `Jump to Template Variable` · `Previous Sector` · `Next Sector`

### Select Menu · [NAV](../TODO.md#nav)

- `Select All` · `Select Word` · `Select Line` · `Select Range`
- `Expand Selection` · `Reverse Selection` · `Mark Selection Start` · `Mark Selection End`
- `Column Mode` · `Move Selection Back` · `Move Selection Forward`

### Templates Menu · [MOD](../TODO.md#mod)

- `New Template` · `Open Template` · `Edit Template` · `Run Template`
- `Continue Script or Template` · `Stop Template` · `(Installed Template List)` · `View Installed Templates`
- `Template Repository`

### Tools Menu · [OUT](../TODO.md#out)

- `Calculator` · `Compare Files` · `Hex Operations` · `Convert`
- `Histogram/Entropy` · `Check Sum` · `Disassembler` · `Base Converter`
- `(Custom Tool List)` · `Licensing` · `Options`

### View Menu · [UI](../TODO.md#ui)

- `Edit As > (Edit As List)` · `Edit As > Toggle Hex Edit As` · `Edit As > Create New Edit As` · `Edit As > View Edit As List`
- `Font` · `Character Set` · `Line Numbers/Addresses` · `Tabs/Whitespace (text only)`
- `Syntax (text only)` · `Linefeeds (text only)` · `Line Width (hex only)` · `Group By (hex only)`
- `Division Lines (hex only)` · `Left Area (hex only)` · `Right Area (hex only)` · `Highlighting`
- `Ruler` · `Mini Map` · `Status Bar > File Position Format` · `Status Bar > File Size Format`
- `Status Bar > Selection Size Format` · `Status Bar > Byte Value Format` · `Endian` · `Workspace Windows`
- `Inspector Windows` · `Output Windows` · `Template Results` · `Floating Tab Groups`
- `Tool Bars` · `File Bar` · `Theme` · `Other Windows`
- `Enter Full Screen`

### Window Menu · [UI](../TODO.md#ui)

- `Duplicate Window` · `Split Window` · `Synchronize Scrolling` · `Synchronize Template Results Scrolling`
- `Next Window` · `Previous Window` · `Move to Main Tab Group` · `Move to New Horizontal Tab Group`
- `Move to New Vertical Tab Group` · `Move to Floating Tab Group` · `Move to New Floating Tab Group` · `Move to Next Tab Group`
- `Move to Previous Tab Group` · `Merge All Tab Groups` · `Reset All Docking` · `Window List`

<a id="options"></a>

## Les 27 rubriques de préférences

| Page | Réglages à couvrir |
|---|---|
| `OptionsBackups` | Sauvegarde complète, limites, suffixe, emplacement, récupération et délai après la dernière saisie. |
| `OptionsCache` | Plafonds mémoire et swap, cache Tree-sitter, taille et nombre de fichiers par catégorie de récupération. |
| `OptionsCharSets` | Jeux simples et multioctets, visibilité, ordre, police, symboles, import et export. |
| `OptionsColors` | Thèmes, couleurs globales et états des composants, éditeurs, tables, graphiques et mini-cartes. |
| `OptionsCompiling` | Avertissements, panneau de sortie, fichier cible, tableaux, débogueur, chemins des inclusions. |
| `OptionsDirectories` | Répertoires de travail, échange sur disque, fichiers temporaires, modèles, scripts, dépôts, syntaxes et récupération. |
| `OptionsEditor` | Types de nouveaux documents, fermeture, accueil, animation, vitesse, forme des curseurs et IME Linux. |
| `OptionsFileDialogs` | Choix du dossier initial par boîte de dialogue et mémorisation des emplacements. |
| `OptionsFonts` | Polices de chaque zone, interligne, retour aux polices antérieures ou par défaut. |
| `OptionsGeneral` | Action au lancement, instance unique, presse-papiers, actualités, historique, barres, échelle et profils de réglages. |
| `OptionsHexEditor` | Casse, collage, suppression, surlignage, adresses, séparateurs, contours, infobulles et largeur des caractères. |
| `OptionsHighlights` | Règles pour octets, mots, plages ou recherches, couleurs et portée par fichier ou profil. |
| `OptionsImporting` | Octet de remplissage, adressage, import automatique par dépôt et présentation du texte hexadécimal. |
| `OptionsInspector` | Inspecteur automatique ou modèle choisi, nombres, formats de date et heure. |
| `OptionsInterfaces` | Création de profils Edit As, masques, visibilité, valeurs héritées, paramètres texte et hexadécimaux. |
| `OptionsKeyboard` | Actions globales ou contextuelles, plusieurs touches, conflits, liste, remise à zéro. |
| `OptionsMenus` | Menus principaux et contextuels, actions, sous-menus, séparateurs, réinitialisation. |
| `OptionsOpening` | Détection du profil, doublons, liens, création, lecture seule, mémorisation, onglets et groupes flottants. |
| `OptionsPermissions` | Permissions globales et individuelles des modèles, demande, autorisation, refus et révocation. |
| `OptionsPrograms` | Programmes externes, arguments substitués, adresses, dossier de travail. |
| `OptionsRepository` | Statut, périodicité des mises à jour, proposition à l’ouverture et conditions du catalogue. |
| `OptionsScripts` | Liste, catégorie, filtre, signature, exécution automatique, affichage, raccourcis et échange de listes. |
| `OptionsSyntax` | Syntaxes, grammaires, masques, expression de détection, injections, profil et activation de Tree-sitter. |
| `OptionsTemplates` | Fichiers, masques, signatures, dépendances, lancement, raccourcis et échange de listes avec ou sans fichiers. |
| `OptionsTextEditor` | Touche Début, numérotation, insertion de dates et couleurs, espaces, retours, ligne courante et longueur maximale. |
| `OptionsToolbars` | Création, ordre, renommage, contenu, suppression et restauration des barres. |
| `OptionsWorkspace` | Sections, en-têtes, fichiers modifiés, favoris, tris des fichiers et projets récents. |

### Paramètres spécialisés

Les variantes suivantes détaillent les lots [TXT](../TODO.md#txt), [OPS](../TODO.md#ops), [CLI](../TODO.md#cli) et [UI](../TODO.md#ui). Les noms proviennent des listes et intertitres du manuel. Un nom de groupe ne correspond pas nécessairement à un réglage indépendant.

#### Jeux de caractères

- `ASCII` · `ASCII+ANSI` · `ASCII+OEM` · `EBCDIC` · `Unicode` · `UTF-8`
- `Macintosh` · `Arabic (Windows)` · `Arabic (ISO)` · `Baltic (Windows)` · `Baltic (ISO)` · `Chinese (Simplified)`
- `Chinese (Traditional)` · `Cyrillic (Windows)` · `Cyrillic (KOI8-R)` · `Cyrillic (KOI8-U)` · `Cyrillic (ISO)` · `Eastern Europe (Windows)`
- `Eastern Europe (ISO)` · `Greek (Windows)` · `Greek (ISO)` · `Hebrew (Windows)` · `Hebrew (ISO)` · `Japanese (Shift_JIS)`
- `Japanese (EUC-JP)` · `Korean` · `Thai` · `Turkish (Windows)` · `Turkish (ISO)` · `Vietnamese`

#### Opérations binaires

- `Assign` · `Add` · `Subtract` · `Multiply` · `Divide` · `Negate`
- `Modulus` · `Set Minimum` · `Set Maximum` · `Swap Bytes` · `Binary And` · `Binary Or`
- `Binary Xor` · `Binary Invert` · `Shift Left` · `Shift Right` · `Block Shift Left` · `Block Shift Right`
- `Rotate Left` · `Rotate Right`

#### Champs d’impression

- `File Name (%f)` · `File Path (%F)` · `Current Page (%p)` · `Total Pages (%P)` · `File Time - AM/PM (%t)` · `File Time - 24 Hour (%T)`
- `File Date - Short (%d)` · `File Date - Long (%D)` · `Current Time - AM/PM (%ct)` · `Current Time - 24 Hour (%cT)` · `Current Date - Short (%cd)` · `Current Date - Long (%cD)`

#### Styles et réglages de formatage

- `Brace Styles` · `Allman (BSD/break)` · `Java (attach)` · `Kernighan & Ritchie` · `Stroustrup` · `Whitesmith`
- `VTK` · `Ratliff` · `GNU` · `Linux` · `Horstmann` · `One True Brace Style`
- `Google` · `Mozilla` · `WebKit` · `Pico` · `Lisp` · `No Change`
- `Brace Modify Options` · `attach-namespaces` · `attach-classes` · `attach-inlines` · `attach-extern-c` · `attach-closing-while`
- `Indentation Options` · `indent-classes` · `indent-modifiers` · `indent-switches` · `indent-cases` · `indent-namespaces`
- `indent-after-parens` · `indent-continuation` · `indent-labels` · `indent-preproc-block` · `indent-preproc-define` · `indent-preproc-cond`
- `indent-col1-comments` · `min-conditional-indent` · `max-continuation-indent` · `indent-lambda` · `Padding Options` · `break-blocks`
- `pad-oper` · `pad-comma` · `pad-include` · `pad-negation` · `pad-paren` · `pad-first-paren-out`
- `pad-header` · `pad-empty-paren` · `pad-brackets` · `delete-empty-lines` · `fill-empty-lines` · `squeeze-lines`
- `squeeze-ws` · `align-pointer` · `align-reference` · `Formatting Options` · `break-closing-braces` · `break-elseifs`
- `break-one-line-headers` · `add-braces` · `add-one-line-braces` · `remove-braces` · `break-return-type` · `attach-return-type`
- `keep-one-line-blocks` · `keep-one-line-statements` · `convert-tabs` · `close-templates` · `remove-comment-prefix` · `max-code-length`
- `break-after-logical` · `Objective-C Options` · `pad-method-prefix` · `pad-return-type` · `pad-param-type` · `align-method-colon`
- `pad-method-colon` · `Cleanup Options` · `bare` · `clean` · `drop-empty-elements` · `drop-empty-paras`
- `drop-proprietary-attributes` · `logical-emphasis` · `merge-divs` · `merge-spans` · `word-2000` · `Entities Options`
- `ascii-chars` · `ncr` · `numeric-entities` · `preserve-entities` · `quote-ampersand` · `quote-marks`
- `quote-nbsp` · `Repair Options` · `alt-text` · `anchor-as-name` · `assume-xml-procins` · `coerce-endtags`
- `css-prefix` · `custom-tags` · `enclose-block-text` · `enclose-text` · `escape-scripts` · `fix-backslash`
- `fix-bad-comments` · `fix-style-tags` · `fix-uri` · `literal-attributes` · `lower-literals` · `repeated-attributes`
- `skip-nested` · `strict-tags-attributes` · `uppercase-attributes` · `uppercase-tags` · `Transformation Options` · `decorate-inferred-ul`
- `escape-cdata` · `hide-comments` · `join-classes` · `join-styles` · `merge-emphasis` · `replace-color`
- `Pretty Print Options` · `break-before-br` · `indent-attributes` · `indent-cdata` · `indent-with-tabs` · `keep-tabs`
- `omit-optional-tags` · `punctuation-wrap` · `sort-attributes` · `tab-size` · `tidy-mark` · `vertical-space`
- `wrap` · `wrap-asp` · `wrap-attributes` · `wrap-jste` · `wrap-php` · `wrap-script-literals`
- `wrap-sections` · `Document Display Options` · `show-body-only` · `Document In and Out Options` · `add-xml-decl` · `doctype`
- `force-xml-declaration` · `single-quotes` · `no-empty-tags`

#### Thèmes et éléments colorables

- `Sunset Sky` · `Starry Sky` · `Bright Sky` · `Morning Sky` · `Evening Sky` · `Blue Sky`
- `Rain Cloud` · `Day & Night` · `Midnight` · `Classic` · `Application` · `Dock Header`
- `Dock Header Highlighted` · `Title Bar` · `Icons` · `Icon Hover` · `Close Hover` · `Disabled Text`
- `Menu/Right Click Menu (Windows only)` · `Menu Item Disabled` · `Menu Item Highlighted` · `Menu Separator` · `Menu Outline` · `Menu Checked`
- `Menu Bar` · `Menu Bar Selected` · `Menu Bar Highlighted` · `Dialogs` · `Entry Field` · `Entry Field Outline`
- `Entry Field Focus` · `Entry Field Highlight` · `Tool Tip` · `Tool Tip Outline` · `Button` · `Button Outline`
- `Button Focus` · `Button Highlight` · `Highlight` · `Link` · `Message Box` · `Group Box`
- `Lines` · `Item Selected` · `Item Inactive Selected` · `Item Highlight` · `Item Header` · `Tool Bar`
- `Tool Bar Handle` · `Button Highlighted` · `Button Selected` · `Button Down` · `Text` · `Text Disabled`
- `Status Bar` · `Status Bar Highlighted` · `Status Bar Line` · `Status Warning` · `Startup Page` · `Highlighted Row`
- `Fade` · `Paths` · `File Tabs` · `Selected Tabs` · `Highlighted Tabs` · `Division Line`
- `Accent Line` · `Tear Line` · `Close Icon` · `Close Icon Disabled` · `Close Icon Hover` · `Dock Window Tabs`
- `Dock Windows` · `Workspace` · `Explorer` · `Explorer Fields` · `Functions` · `Output`
- `Output Warning` · `Output Error` · `Tables` · `Header` · `Header Outline` · `Header Highlight`
- `Grid Lines` · `Alternating Rows` · `Selected Row` · `Selected Cell` · `Inactive Selected Row` · `Group Heading Row`
- `Group Heading Outline` · `Edit` · `Indicator Closed` · `Indicator Open` · `Node Open Text` · `Graphs`
- `Find Item` · `Find Selected` · `Find Marker` · `Compare Difference` · `Compare Only In` · `Compare Selected`
- `Histogram Item` · `Histogram Alt Item` · `Histogram Selected` · `Process Read` · `Process Read/Write` · `Process Selected`
- `Labels` · `Empty Graph` · `App Bars` · `App Bar Line` · `App Bar Arrows` · `App Bar Info Text`
- `App Bar Resizer` · `Editor` · `Selected` · `Highlight Line` · `Line Numbers/Addresses` · `Address Separator Line`
- `Address Hover Marker` · `Address End Marker` · `Address Highlight` · `Ruler/File Bar` · `Ruler Line` · `Ruler Marker`
- `Input Method Editor` · `Caret` · `Inactive Caret` · `Highlighting (Text)` · `Highlighting (Hex)` · `Bookmarks`
- `Show Whitespace` · `Wrap Line` · `Breakpoint` · `Debug Active Line` · `Scroll Indicator Line` · `Middle-Click Scroller`
- `Word Wrap Indicator` · `Match Brace/Tag` · `Auto-Highlight Selection` · `Section Lines` · `Modified` · `Alternating Hex Lines`
- `Addresses` · `Highlight Byte` · `Highlight Struct` · `Highlight Variable` · `Highlight Variable Brackets` · `Empty Area`
- `Area Separator` · `Division Lines` · `Sector Lines` · `Template Results Header` · `Template Results Line` · `Scroll Bars`
- `Button Pressed` · `Slider` · `Slider Highlighted` · `Slider Pressed` · `Disabled` · `Splitter Button`
- `Splitter Button Highlighted` · `Splitter Button Line` · `Mini Map` · `Separator Line` · `Text Selection Box` · `Text Selection Box Highlight`
- `Hex Selection Box` · `Hex Selection Box Highlight` · `Hex Highlight Line` · `Hex Highlight Struct` · `Find Results` · `Find Selection Lock`
- `Difference` · `Only In`

#### Options de lancement

Le chapitre `CommandLine` décrit également le choix spécifique à Qt `-platform wayland` sur Linux.

- `-close` · `-compare` · `-drive` · `-exit` · `-exitnoerrors` · `-goto`
- `-h` · `-import` · `-install` · `-line` · `-noui` · `-nowarnings`
- `-process` · `-project` · `-readonly` · `-readonlyall` · `-replace` · `-resetall`
- `-resetdocks` · `-safe` · `-save` · `-saveall` · `-script` · `-select`
- `-startaddress` · `-template`

<a id="fonctions-natives"></a>

## Fonctions natives de 010 Editor

Les prototypes entre `#link` et `#endlink` sont déclarés par le fichier analysé. Ils se comptent séparément des 392 fonctions intégrées. L’étude s’appuie sur la page locale `ScriptDLL` de la version 17.0.3 et sur le [manuel de SweetScape consacré aux fonctions externes](https://www.sweetscape.com/010editor/manual/ScriptDLL.htm).

### Contrat de plateforme

| Cible de l’éditeur | Suffixe habituel | Convention indiquée pour x86 32 bits | Convention indiquée pour x86-64 |
|---|---|---|---|
| Windows | `.dll` | `cdecl` | Microsoft x64 |
| Linux | `.so` | `cdecl` | System V AMD64 |
| macOS | `.dylib` | `cdecl` | System V AMD64 |

Cette table décrit les conventions du manuel. La disponibilité d’une distribution 32 bits sur chaque système reste à vérifier. Le module et le processus qui l’héberge doivent avoir une architecture et une largeur de pointeur compatibles. Le prototype seul ne prouve ni la présence du symbole exporté ni la convention employée par le compilateur. En C++, la liaison C évite la décoration C++ du nom. L’export du symbole dépend de la plateforme. Une cible non couverte, par exemple ARM64, donne `null` pour la convention dans le relevé.

### Inspection reproductible dans HexaForge

Exécutez `target/release/hexaforge --inspect-native examples/models/prototypes.bt`. Le résultat contient les quatre déclarations de [prototypes.bt](../examples/models/prototypes.bt), dans l’ordre du fichier, et la cible du binaire HexaForge utilisé. Le préprocesseur applique les conditions actives, dont `_010_SCRIPT` pour les fichiers `.1sc`. La commande accepte une source autonome en UTF-8 de 1 Mio au maximum. Toute inclusion externe non fournie interrompt l’inspection. Le moteur peut aussi analyser des inclusions déjà approuvées et conserver leurs lignes d’origine.

- Les types numériques simples, les références et les tableaux sont distingués. Pour un tableau, la signature indique les crochets et l’éventuel nombre d’éléments. Une liaison devrait également préciser la taille réellement disponible, la durée de vie et le sens des transferts.
- Une chaîne large exige de vérifier la largeur des unités. 010 emploie des unités de 16 bits pour `wstring`, alors que la largeur native de `wchar_t` dépend du compilateur. Un retour textuel de bibliothèque exige une copie bornée jusqu’au terminateur.
- Un type de structure ou un type non reconnu produit une note. Un pointeur C explicite, un corps de fonction, un tableau multidimensionnel ou un bloc incomplet provoquent une erreur. La présence d’une valeur par défaut apparaît sous la forme `= …`. L’expression reste sans évaluation.
- La commande ne résout aucun chemin de bibliothèque et n’appelle aucun symbole. Le champ `execution` vaut toujours `false`. Le nom de bibliothèque et la ligne proviennent de la source. Une extension étrangère provoque un avertissement, sans déduction sur le contenu d’un binaire.

**Décision pour HexaForge.** Le nom fourni par le modèle ne sert jamais à charger une bibliothèque. L’éditeur reconnaît deux signatures de Zstandard déjà liées au programme. Après [autorisation explicite](modeles.md#autorisations-des-modèles), le moteur les appelle au moyen des interfaces typées de `zstd`. Une permission de lecture ne donne aucun droit d’appel. Les autres prototypes restent des métadonnées. Les [tests des autorisations natives](../crates/models/tests/native_consent.rs) couvrent les signatures, les refus et les bornes. Les [tests du préprocesseur](../crates/models/tests/preprocessor.rs) contrôlent les diagnostics, l’origine des déclarations et l’absence d’évaluation. Les [tests du terminal](../crates/app/tests/terminal.rs) vérifient le résultat JSON avec un script qui échouerait s’il était exécuté.

<a id="api"></a>

## API des modèles et scripts

Pour chaque groupe, les ancres HTML, les noms associés à une ancre homonyme dans l’index et les déclarations de fonctions ont été comparés. Les trois listes concordent sur 392 identifiants distincts. Chaque nom compte une fois, quel que soit le nombre de signatures. Pour consulter une signature, utiliser le chapitre indiqué et l’ancre portant le nom de la fonction. Voir [LNG](../TODO.md#lng) et [AUT](../TODO.md#aut).

Le [bilan des cinq groupes](modeles.md#vérification-des-fonctions-010) distingue 292 appels reconnus dans un modèle, 29 appels supplémentaires réservés aux scripts et 71 noms de référence avec un motif de refus. Le [navigateur de fonctions](modeles.md#aide-des-fonctions-010) affiche ce statut selon la source ouverte. Le test suivant interroge `function_exists` pour chaque nom dans un modèle puis dans un script. Il affiche les comptes par groupe, chaque nom comptant une seule fois s’il est disponible dans au moins un contexte. Les cas de lecture, d’écriture, d’arguments facultatifs et d’erreurs se trouvent dans les [tests du moteur](../crates/models/tests).

```sh
cargo test --locked -p hexaforge-models --lib all_catalogue_statuses -- --nocapture
cargo test --locked -p hexaforge-models --test api_catalogue --test api_interface --test api_tools
```

Le [dossier virtuel](modeles.md#dossier-virtuel-des-modèles-010), les [variables du modèle](modeles.md#environnement-des-modèles-010) et les [formats des champs](modeles.md#présentation-et-placement) sont propres à HexaForge. La disponibilité d’un nom ne garantit pas que son effet s’étende au système ou aux autres onglets.

### Interface Functions · 175 (`FuncInterface`)

- `AddBookmark` · `AddressFileToLocal` · `AddressLocalToFile` · `Assert` · `Beautify` · `BeautifyString`
- `ClearClipboard` · `CopyBytesToClipboard` · `CopyStringToClipboard` · `CopyToClipboard` · `CutToClipboard` · `DeleteFile`
- `DisableUndo` · `DisplayFormatBinary` · `DisplayFormatDecimal` · `DisplayFormatDecimalHex` · `DisplayFormatHex` · `DisplayFormatOctal`
- `EnableUndo` · `Exec` · `Exit` · `ExpandAll` · `ExportCSV` · `ExportXML`
- `FileClose` · `FileCount` · `FileExists` · `FileNew` · `FileOpen` · `FileSave`
- `FileSaveRange` · `FileSelect` · `FindOpenFile` · `FindOpenFileW` · `GetArg` · `GetArgW`
- `GetBackColor` · `GetBookmarkArraySize` · `GetBookmarkBackColor` · `GetBookmarkForeColor` · `GetBookmarkMoveWithCursor` · `GetBookmarkName`
- `GetBookmarkPos` · `GetBookmarkType` · `GetBytesPerLine` · `GetClipboardBytes` · `GetClipboardIndex` · `GetClipboardString`
- `GetCurrentDate` · `GetCurrentDateTime` · `GetCurrentTime` · `GetCursorPos` · `GetDefaultDateFormat` · `GetDefaultDateTimeFormat`
- `GetDefaultTimeFormat` · `GetDisplayFormat` · `GetEnv` · `GetFileAttributesUnix` · `GetFileAttributesWin` · `GetFileCharSet`
- `GetFileInterface` · `GetFileName` · `GetFileNameW` · `GetFileNum` · `GetForeColor` · `GetKeepFileTime`
- `GetMouseWheelScrollSpeed` · `GetNumArgs` · `GetNumBookmarks` · `GetReadOnly` · `GetScriptFileName` · `GetScriptFileNameW`
- `GetScriptName` · `GetScriptNameW` · `GetSelSize` · `GetSelStart` · `GetStartingAddress` · `GetStyle`
- `GetStyleBackColor` · `GetStyleForeColor` · `GetTempDirectory` · `GetTempFileName` · `GetTemplateFileName` · `GetTemplateFileNameW`
- `GetTemplateName` · `GetTemplateNameW` · `GetUnoptimizedArraysCollapsible` · `GetWorkingDirectory` · `GetWorkingDirectoryW` · `HighlightAllowInstanceSharing`
- `HighlightApplyColor` · `HighlightApplyStyle` · `HighlightBuildKeywordList` · `HighlightBytesRealtime` · `HighlightCheckCommentRule` · `HighlightCheckKeywordRule`
- `HighlightCheckMultiLineRule` · `HighlightCheckSingleLineRule` · `HighlightCheckTagRule` · `HighlightCheckTagTokenRule` · `HighlightColorPattern` · `HighlightFindString`
- `HighlightFindStyle` · `HighlightGetNextToken` · `HighlightGetStyleBackColor` · `HighlightGetStyleForeColor` · `HighlightLineRealtime` · `HighlightMatchKeyword`
- `HighlightMatchString` · `InputDirectory` · `InputFloat` · `InputNumber` · `InputOpenFileName` · `InputOpenFileNames`
- `InputRadioButtonBox` · `InputSaveFileName` · `InputString` · `InputWString` · `InsertFile` · `IsEditorFocused`
- `IsModified` · `IsNoUIMode` · `IsUndoEnabled` · `MessageBox` · `OffsetClear` · `OffsetGetLimitSize`
- `OffsetGetStart` · `OffsetSetLimitSize` · `OffsetSetStart` · `OutputPaneClear` · `OutputPaneCopy` · `OutputPaneSave`
- `PasteFromClipboard` · `Printf` · `ProcessGetHeapLocalAddress` · `ProcessGetHeapModule` · `ProcessGetHeapSize` · `ProcessGetHeapStartAddress`
- `ProcessGetNumHeaps` · `ProcessHeapToLocalAddress` · `ProcessLocalToHeapAddress` · `ProjectClose` · `ProjectOpen` · `RemoveBookmark`
- `RenameFile` · `RequiresFile` · `RequiresVersion` · `RunTemplate` · `SetBackColor` · `SetBytesPerLine`
- `SetClipboardIndex` · `SetColor` · `SetCursorPos` · `SetDisplayFormat` · `SetEnv` · `SetFileAttributesUnix`
- `SetFileAttributesWin` · `SetFileCharSet` · `SetFileInterface` · `SetForeColor` · `SetKeepFileTime` · `SetMouseWheelScrollSpeed`
- `SetReadOnly` · `SetSelection` · `SetStartingAddress` · `SetStyle` · `SetUnoptimizedArraysCollapsible` · `SetWorkingDirectory`
- `SetWorkingDirectoryW` · `Sleep` · `StatusMessage` · `Terminate` · `ThemeAutoScaleColors` · `ThemeIsDark`
- `Warning`

### I/O Functions · 81 (`FuncIO`)

- `BigEndian` · `BitfieldDisablePadding` · `BitfieldEnablePadding` · `BitfieldGetAutoCheckBox` · `BitfieldGetCurrentShift` · `BitfieldLeftToRight`
- `BitfieldRightToLeft` · `BitfieldSetAutoCheckBox` · `ConvertBytesToDouble` · `ConvertBytesToFloat` · `ConvertBytesToHFloat` · `ConvertDataToBytes`
- `DeleteBytes` · `DirectoryExists` · `DisasmGetMode` · `DisasmNumOps` · `DisasmOpSizeFromFile` · `DisasmOpString`
- `DisasmOpStringFromFile` · `DisasmSetMode` · `FEof` · `FileSize` · `FindFiles` · `FPrintf`
- `FSeek` · `FSkip` · `FTell` · `InsertBytes` · `IsBigEndian` · `IsBitfieldLeftToRight`
- `IsBitfieldPaddingEnabled` · `IsLittleEndian` · `LittleEndian` · `MakeDir` · `OverwriteBytes` · `ReadByte`
- `ReadBytes` · `ReadDouble` · `ReadFloat` · `ReadHFloat` · `ReadInt` · `ReadInt64`
- `ReadLine` · `ReadQuad` · `ReadShort` · `ReadString` · `ReadStringLength` · `ReadUByte`
- `ReadUInt` · `ReadUInt64` · `ReadUQuad` · `ReadUShort` · `ReadWLine` · `ReadWString`
- `ReadWStringLength` · `TextAddressToColumn` · `TextAddressToLine` · `TextColumnToAddress` · `TextGetLineSize` · `TextGetNumLines`
- `TextLineToAddress` · `TextReadLine` · `TextReadLineW` · `TextWriteLine` · `TextWriteLineW` · `WriteByte`
- `WriteBytes` · `WriteDouble` · `WriteFloat` · `WriteHFloat` · `WriteInt` · `WriteInt64`
- `WriteQuad` · `WriteShort` · `WriteString` · `WriteUByte` · `WriteUInt` · `WriteUInt64`
- `WriteUQuad` · `WriteUShort` · `WriteWString`

### Math Functions · 16 (`FuncMath`)

- `Abs` · `Ceil` · `Cos` · `Exp` · `Floor` · `Log`
- `Log10` · `Max` · `Min` · `Pow` · `Random` · `Sin`
- `Sqrt` · `SRand` · `SwapBytes` · `Tan`

### String Functions · 87 (`FuncString`)

- `Atof` · `Atoi` · `BinaryStrToInt` · `ConvertString` · `DosDateToString` · `DosTimeToString`
- `EnumFlagsToString` · `EnumStringToFlags` · `EnumToString` · `FileNameGetBase` · `FileNameGetBaseW` · `FileNameGetExtension`
- `FileNameGetExtensionW` · `FileNameGetPath` · `FileNameGetPathW` · `FileNameSetExtension` · `FileNameSetExtensionW` · `FileTimeToString`
- `GUIDToString` · `IntToBinaryStr` · `IsCharAlpha` · `IsCharAlphaNum` · `IsCharAlphaNumW` · `IsCharAlphaW`
- `IsCharNum` · `IsCharNumW` · `IsCharPunct` · `IsCharPunctW` · `IsCharSymbol` · `IsCharSymbolW`
- `IsCharWhitespace` · `IsCharWhitespaceW` · `Memcmp` · `Memcpy` · `Memset` · `OleTimeToString`
- `RegExMatch` · `RegExMatchW` · `RegExSearch` · `RegExSearchW` · `SPrintf` · `SScanf`
- `Str` · `Strcat` · `Strchr` · `Strcmp` · `Strcpy` · `StrDel`
- `Stricmp` · `StringToDosDate` · `StringToDosTime` · `StringToFileTime` · `StringToGUID` · `StringToOleTime`
- `StringToTime64T` · `StringToTimeT` · `StringToUTF8` · `StringToWString` · `Strlen` · `Strncmp`
- `Strncpy` · `Strnicmp` · `Strstr` · `SubStr` · `Time64TToString` · `TimeTToString`
- `ToLower` · `ToLowerW` · `ToUpper` · `ToUpperW` · `WMemcmp` · `WMemcpy`
- `WMemset` · `WStrcat` · `WStrchr` · `WStrcmp` · `WStrcpy` · `WStrDel`
- `WStricmp` · `WStringToString` · `WStringToUTF8` · `WStrlen` · `WStrncmp` · `WStrncpy`
- `WStrnicmp` · `WStrstr` · `WSubStr`

### Tool Functions · 33 (`FuncTools`)

- `Checksum` · `ChecksumAlgArrayBytes` · `ChecksumAlgArrayStr` · `ChecksumAlgBytes` · `ChecksumAlgStr` · `Compare`
- `ConvertASCIIToEBCDIC` · `ConvertASCIIToUNICODE` · `ConvertASCIIToUNICODEW` · `ConvertEBCDICToASCII` · `ConvertUNICODEToASCII` · `ConvertUNICODEToASCIIW`
- `ExportFile` · `FindAll` · `FindFirst` · `FindInFiles` · `FindNext` · `FindStrings`
- `GetSectorSize` · `HexOperation` · `Histogram` · `ImportFile` · `IsDrive` · `IsLogicalDrive`
- `IsPhysicalDrive` · `IsProcess` · `OpenLogicalDrive` · `OpenPhysicalDrive` · `OpenProcessById` · `OpenProcessByName`
- `ReplaceAll` · `SortLines` · `SortRecords`

<a id="catalogue"></a>

## Ressources du catalogue local

Le manifeste `Data/010Repository.xml` daté du 8 décembre 2026 contient 690 versions de modèles, 116 versions de scripts et un retrait. Après regroupement par nom de fichier et prise en compte du retrait, il reste **343 modèles et 97 scripts**. Les entrées de `Data/010Repository.zip` incluent aussi des mises à jour différentielles. Ces ressources constituent un corpus potentiel pour vérifier la compatibilité des formats. Leur présence dans le catalogue ne signifie pas qu’elles sont toutes installées ou exécutables dans HexaForge. Voir [CAT](../TODO.md#cat).

### Modèles binaires

**Archive** (22)

- `7ZIP.bt` · `APF.bt` · `AR.bt` · `ARC.bt` · `CAB.bt` · `CFB.bt` · `GZip.bt`
- `LZ4.bt` · `ME01.bt` · `MSPY_UDP.bt` · `Nus3Audio.bt` · `OrochiDAT.bt` · `PAK.bt` · `RAR.bt`
- `SeqBox.bt` · `ShpcAnim.bt` · `SquashFS.bt` · `TAR.bt` · `U8.bt` · `ZIP.bt` · `ZIPAdv.bt`
- `ZSTD.bt`

**Audio** (13)

- `ADTS.bt` · `AUD.bt` · `CDA.bt` · `FLAC.bt` · `MIDI.bt` · `MP3.bt` · `OGG.bt`
- `SF2.bt` · `SID.bt` · `SKPSilk.bt` · `Surge_Wavetable.bt` · `WAV.bt` · `WAVAdv.bt`

**CAD** (13)

- `3DS.bt` · `Blend.bt` · `FBX.bt` · `GLB.bt` · `LAS.bt` · `Modo.bt` · `MS3D.bt`
- `OrCAD_BRD.bt` · `OrCAD_LIB.bt` · `OrCAD_SCH.bt` · `PCAD45.bt` · `Realflow_Bin_Particles.bt` · `STL.bt`

**Database** (7)

- `BoltDB.bt` · `DBF.bt` · `Foxpro_memo.bt` · `Foxpro_tables.bt` · `fpa_dataset.bt` · `MongoDBWireProtocol.bt` · `SQLite.bt`

**Document** (5)

- `DjVu.bt` · `DOC.bt` · `MOBI.bt` · `ONE.bt` · `PDF.bt`

**Drives** (33)

- `ADF.bt` · `APFS.bt` · `D64.bt` · `Drive.bt` · `ElTorito.bt` · `Es65_floppy.bt` · `Ext4.bt`
- `FLEX.bt` · `GPTHeader.bt` · `Imagedisk.bt` · `ISO.bt` · `LittleFS.bt` · `LogFile.bt` · `LUKS.bt`
- `MBR.bt` · `MDS.bt` · `MFT.bt` · `PSV.bt` · `QCOW2.bt` · `ReFS.bt` · `Retrodrive.bt`
- `ROMFS.bt` · `Samdisk.bt` · `SinclairMicrodrive.bt` · `SytosPlus.bt` · `UImage.bt` · `Uniflex.bt` · `VDI.bt`
- `VHD.bt` · `VHDX.bt` · `VMDK.bt` · `VOL_VOL.bt` · `WOZ.bt`

**Electronics** (14)

- `DynamixelProtocol.bt` · `EatonAPR48.bt` · `EDID.bt` · `EVSB.bt` · `EZTap_EZVIEW2.bt` · `Goclever.bt` · `Mifare1k.bt`
- `Mifare4k.bt` · `MifareClassic1K.bt` · `MifareUltralight.bt` · `NTAG215.bt` · `OscarItem.bt` · `Picolog_PLW.bt` · `SRec.bt`

**Executable** (10)

- `3DSX.bt` · `bpf_elf.bt` · `CLI.bt` · `COFF.bt` · `DOL.bt` · `ELF.bt` · `EXE.bt`
- `MachO.bt` · `XBE.bt` · `XEX.bt`

**Financial** (1)

- `MT4-HST.bt`

**Font** (4)

- `EOT.bt` · `FNT.bt` · `OpenType.bt` · `TTF.bt`

**GIS** (4)

- `ntv2-gsb.bt` · `SCW.bt` · `SHP.bt` · `SHX.bt`

**Game** (67)

- `ANIM.bt` · `ANM.bt` · `Anno2070_RDM.bt` · `Bioware_Aurora_Module.bt` · `BLP.bt` · `BPS.bt` · `CoH3Rec.bt`
- `CP77_CR2W.bt` · `CZProfile.bt` · `Doom_WAD.bt` · `Earth2150_MSH.bt` · `FDS.bt` · `GBS.bt` · `Gemfire_SNES.bt`
- `GFS_RevergeLabs.bt` · `GGPK.bt` · `GNF.bt` · `GODEATER_RES.bt` · `IGI1_BIT.bt` · `IGI2_RES.bt` · `IGI2_SPR.bt`
- `IGI2_TEX.bt` · `IGI2_THM.bt` · `IGI2_TLM.bt` · `IGI2_TMM.bt` · `IGI2_WAV.bt` · `iNes.bt` · `IPS.bt`
- `KeeperFX_SAV.bt` · `KnyttStoriesWorld.bt` · `LEVEL.bt` · `Lineage2Replay.bt` · `LithTech_DAT.bt` · `LoL_WAD.bt` · `M2.bt`
- `M3DT.bt` · `Mesh.bt` · `MW2REG-GBL-DOS.bt` · `NDS.bt` · `O3D.bt` · `P5R_TBL.bt` · `PCESAV.bt`
- `PCFXSAV.bt` · `PIG.bt` · `PPF.bt` · `Psychonauts_DFF.bt` · `Quake3Arena_BSP.bt` · `Quake3Arena_MD3.bt` · `SBM.bt`
- `SCcom.bt` · `SCTX.bt` · `SGA.MSB.bt` · `SGI.MSB.bt` · `SGM.MSB.bt` · `SGS.MSB.bt` · `SKIN.bt`
- `SND-WAV.bt` · `SPR.MSB.bt` · `TazWantedDat.bt` · `TazWantedSav.bt` · `TGR.bt` · `UE4Pak.bt` · `UnityMetadata.bt`
- `UPS.bt` · `WIME_RES.bt` · `WMO.bt` · `Wwise_SoundBank.bt`

**Image** (18)

- `ASE.bt` · `BMP.bt` · `CRN.bt` · `DDS.bt` · `EMF.bt` · `GIF.bt` · `ICNS.bt`
- `ICO.bt` · `JPG.bt` · `PAL.bt` · `PCX.bt` · `PNG.bt` · `PSD.bt` · `QOI.bt`
- `TGA.bt` · `TIF.bt` · `Webp.bt` · `WMF.bt`

**Inspector** (5)

- `Inspector.bt` · `InspectorDates.bt` · `InspectorGUID.bt` · `InspectorVarint.bt` · `InspectorWithMP4DateTime.bt`

**Internet** (3)

- `SWF.bt` · `Torrent.bt` · `WASM.bt`

**Machine Learning** (1)

- `msgpack.bt`

**Medical** (3)

- `2bit.bt` · `DICOM.bt` · `SCF.bt`

**Misc** (17)

- `BTCBlock.bt` · `FTS.bt` · `GnomeKeyring.bt` · `KMX.bt` · `KryoFlux.bt` · `Notepad-TabState.bt` · `Notepad-WindowState.bt`
- `PB.bt` · `RDB.bt` · `RIFF.bt` · `SC.bt` · `SC2.bt` · `SCP.bt` · `Tacx.bt`
- `TradeActivityLog.bt` · `TXD.bt` · `UMSE.bt`

**Network** (7)

- `ASTERIX.bt` · `NetflowVersion5.bt` · `PCAP.bt` · `PCAPNG.bt` · `SSP.bt` · `TLS_ClientHello.bt` · `TNEF.bt`

**Object File** (1)

- `OMF51.bt`

**Operating System** (40)

- `Abc.bt` · `Abc12.bt` · `AndroidBoot.bt` · `AndroidManifest.bt` · `AndroidOtaPayload.bt` · `AndroidPersistentProperties.bt` · `AndroidResource.bt`
- `AndroidTrace.bt` · `AndroidVBMeta.bt` · `BPlist.bt` · `Cryptfs.bt` · `DEX.bt` · `DHTB.bt` · `DMP.bt`
- `DS_Store.bt` · `DTB.bt` · `FUTX.bt` · `HFSJournal.bt` · `Hisi_Sec.bt` · `IconCache.bt` · `IntelFramebuffer.bt`
- `JL_Auto.bt` · `JL_Custom.bt` · `LNK.bt` · `MIBIB.bt` · `MiniDump.bt` · `MTK_MCLF.bt` · `MTK_TEE.bt`
- `NLS.bt` · `OpenWRT-BIN.bt` · `PF.bt` · `PSF.bt` · `RegistryDhcpInterfaceOptions.bt` · `RegistryHive.bt` · `RegistryPolicyFile.bt`
- `Samsung_PIT.bt` · `SonyXperiaSINv3.bt` · `ThumbCache.bt` · `UF2.bt` · `UTMP.bt`

**Programming** (12)

- `BSON.bt` · `BTF.bt` · `CAP.bt` · `CLASS.bt` · `CLASSAdv.bt` · `JavaSerializationStream.bt` · `JSC.bt`
- `Luac.bt` · `LuaJIT.bt` · `OPCache.bt` · `PYC.bt` · `RES.bt`

**Scientific** (2)

- `nt_mdt.bt` · `specpr.bt`

**Security** (1)

- `PAC.bt`

**Software** (5)

- `010Theme.bt` · `CRX.bt` · `HiewCMarkers.bt` · `TOC.bt` · `WinhexPos.bt`

**Syntax** (25)

- `010.bt` · `Bash.bt` · `Batch.bt` · `CPP.bt` · `CSharp.bt` · `CSS.bt` · `CSV.bt`
- `Diff.bt` · `FlatBuffers.bt` · `G.bt` · `Gcode.bt` · `GO.bt` · `HTML.bt` · `Java.bt`
- `JavaScript.bt` · `PAS.bt` · `PHP.bt` · `PowerShell.bt` · `Python.bt` · `QBDI.bt` · `SQL.bt`
- `ULP.bt` · `VB.bt` · `XML.bt` · `Yara.bt`

**Video** (10)

- `ASF.bt` · `AVI.bt` · `BaseMedia.bt` · `EBML.bt` · `FLV.bt` · `H264.bt` · `MP4.bt`
- `MXF.bt` · `RM.bt` · `TS.bt`

### Scripts

**Binary** (23)

- `CountBlocks.1sc` · `DecodeBase64.1sc` · `EncodeBase64.1sc` · `Entropy.1sc` · `Fuzzer.1sc` · `Imagedisk_Export.1sc` · `Interleave.1sc`
- `JoinFile.1sc` · `NibblesReverse.1sc` · `Randomize.1sc` · `RemoveFromStartToCurrentPosition.1sc` · `ReverseBytes.1sc` · `Rot-13.1sc` · `Samdisk_Export.1sc`
- `ShowProcessAddress.1sc` · `SimpleEncoder.1sc` · `SplitFile.1sc` · `StringPlus.1sc` · `TruncateFileFromCurrentPosition.1sc` · `Uninterleave.1sc` · `UnSkew_Image.1sc`
- `XORSelection.1sc` · `XORSelectionHex.1sc`

**Bookmarks** (3)

- `BookmarksToStruct.1sc` · `FindBookmarksNearCursor.1sc` · `ImportBookmarksCSV.1sc`

**Checksum** (6)

- `ADLATUS_CRC.1sc` · `BatchChecksum.1sc` · `CZCheckSum.1sc` · `DexFixer.1sc` · `Ext-CRC16.1sc` · `TazWantedSavCRC.1sc`

**Clipboard** (7)

- `CopyAsAsm.1sc` · `CopyAsBinary.1sc` · `CopyAsCpp.1sc` · `CopyAsHex.1sc` · `CopyAsPascal.1sc` · `CopyAsPython.1sc` · `MultiplePaste.1sc`

**Compare** (2)

- `CmpLines.1sc` · `Patchmaker.1sc`

**Format Specific** (5)

- `AlpineAPN.1sc` · `ExtractME01.1sc` · `InsertTiffTag.1sc` · `RDM_to_OBJ.1sc` · `SplitMiffHeaders.1sc`

**Game** (1)

- `Wallcraft_M2_Workshop.1sc`

**Internet** (3)

- `Js-unicode-escape.1sc` · `Js-unicode-unescape.1sc` · `URLDecoder.1sc`

**Object File** (1)

- `OMF51_Outline.1sc`

**Search** (18)

- `DumpStrings.1sc` · `Find_and_Bookmark.1sc` · `Find_Diff_Down.1sc` · `Find_Diff_Down_RE.1sc` · `Find_Diff_Up.1sc` · `Find_Diff_Up_RE.1sc` · `FindAllClipboardBytes.1sc`
- `FindClipboardBytes.1sc` · `FindLongestLine.1sc` · `FindLongLines.1sc` · `FindPE.1sc` · `FindShortestLine.1sc` · `ImportFindAllCSV.1sc` · `RateStrings.1sc`
- `RecordSearch.1sc` · `SectorSearch.1sc` · `StringReplace.1sc` · `XORStringBruteForce.1sc`

**Text** (18)

- `BracketMatch.1sc` · `CreateInputPattern.1sc` · `CreateMassData.1sc` · `CSVDeleteColumn.1sc` · `DelColumn.1sc` · `DeleteEmptyLines.1sc` · `DeleteLinesContaining.1sc`
- `EbookClean.1sc` · `IsASCII.1sc` · `OpenURL.1sc` · `PostfixLines.1sc` · `PrefixLines.1sc` · `SelToLowerASCII.1sc` · `SelToULowerASCII.1sc`
- `SelToUpperASCII.1sc` · `SortLines.1sc` · `StringReverse.1sc` · `sWeEtSCApE.1sc`

**Utility** (10)

- `ArrayOfStrings.1sc` · `BinToI_IToBin.1sc` · `ConvertBytesToInts.1sc` · `GetFileIndexOrName.1sc` · `GUID.1sc` · `HexToAsciiString.1sc` · `ParseCSV.1sc`
- `QuickSort.1sc` · `QuickSort2.1sc` · `VTContentSearch.1sc`

### Grammaires et syntaxes

Les **47** noms du fichier `Data/tree-sitter.zip` ont chacun une bibliothèque correspondante dans `Data/tree-sitter/`. Ces noms désignent les composants distribués. Plusieurs langages peuvent partager une grammaire. Voir [TXT](../TODO.md#txt).

- `010` · `ada` · `asm` · `bash` · `c-sharp` · `commonlisp` · `cpp` · `css`
- `d` · `dart` · `elixir` · `fortran` · `glsl` · `go` · `haskell` · `html`
- `java` · `javascript` · `json` · `json5` · `julia` · `kotlin` · `latex` · `llvm`
- `lua` · `make` · `markdown` · `matlab` · `objc` · `ocaml` · `pascal` · `perl`
- `php` · `powershell` · `python` · `r` · `ruby` · `rust` · `scala` · `scheme`
- `sql` · `swift` · `syntax010` · `typescript` · `xml` · `yaml` · `zig`
