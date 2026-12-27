# ImHex · index de couverture

[Retour au TODO](../TODO.md) · [Modules](#modules) · [Sources](#sources) · [Commandes](#commandes) · [Grille](#grille) · [Graphes](#graphes) · [Pattern Language](#pl) · [Analyse](#analyse) · [Intégrations](#interfaces)

**ImHex 1.39.0.WIP**, révision `d07e366506766f095d0313b354ee2645e8c9dd53`. Racine locale `../ImHex/`. Le sous-module `lib/external/pattern_language` est à la révision `f4db6c0214abbe84064272541dacf2008b08d46c`. Les noms anglais facilitent la recherche dans les sources. Les listes privilégient les déclarations dans le code. Les libellés de traduction servent à nommer les entrées.

<a id="modules"></a>

## Modules et disponibilité

Le dossier `plugins/` contient douze modules. Dans `build/CMakeCache.txt`, la valeur de `IMHEX_INCLUDE_PLUGINS` et les trois bibliothèques de `build/plugins/` confirment la sélection locale. « Non compilé » signifie que le code existe dans cette révision et que la compilation fournie ne le charge pas. Des conditions de plateforme ou de compilation peuvent aussi concerner une fonction individuelle.

| Module | Ici | Rôle | Lots du TODO |
|---|---|---|---|
| `builtin` | Inclus | Socle, fichiers, édition, analyse, projets, modèles, graphes, intégrations et outils. | [SOC](../TODO.md#soc) · [DOC](../TODO.md#doc) · [REC](../TODO.md#rec) · [HEX](../TODO.md#hex) · [NAV](../TODO.md#nav) · [COP](../TODO.md#cop) · [INS](../TODO.md#ins) · [FND](../TODO.md#fnd) · [REP](../TODO.md#rep) · [DIF](../TODO.md#dif) · [PRJ](../TODO.md#prj) · [UI](../TODO.md#ui) · [ANA](../TODO.md#ana) · [MOD](../TODO.md#mod) · [LNG](../TODO.md#lng) · [AUT](../TODO.md#aut) · [VIS](../TODO.md#vis) · [SRC](../TODO.md#src) · [OUT](../TODO.md#out) · [CLI](../TODO.md#cli) · [CAT](../TODO.md#cat) · [AID](../TODO.md#aid) |
| `ui` | Inclus | Grille, widgets, tableaux des modèles, éditeur de code, visualisations et Markdown. | [HEX](../TODO.md#hex) · [NAV](../TODO.md#nav) · [TXT](../TODO.md#txt) · [UI](../TODO.md#ui) · [MOD](../TODO.md#mod) · [VIS](../TODO.md#vis) |
| `fonts` | Inclus | Polices de la grille, du code et de l’interface. | [UI](../TODO.md#ui) |
| `decompress` | Non compilé | Fonctions de décompression pour le Pattern Language. | [LNG](../TODO.md#lng) |
| `diffing` | Non compilé | Comparaison de deux sources, navigation et export. | [DIF](../TODO.md#dif) |
| `disassembler` | Non compilé | Architectures, désassembleur, types et visualisation des instructions. | [ASM](../TODO.md#asm) · [VIS](../TODO.md#vis) |
| `hashes` | Non compilé | Sommes de contrôle et empreintes configurables. | [ANA](../TODO.md#ana) |
| `remote` | Non compilé | Fichier distant sur SSH ou SFTP. | [SRC](../TODO.md#src) |
| `script_loader` | Non compilé | Scripts .NET selon compilation et interface C v1. | [AUT](../TODO.md#aut) |
| `visualizers` | Non compilé | Rendus graphiques, audio et contrôles intégrés aux champs. | [VIS](../TODO.md#vis) |
| `windows` | Non compilé | Console série, intégration système et consommation de ressources sous Windows. | [SRC](../TODO.md#src) · [UI](../TODO.md#ui) |
| `yara_rules` | Non compilé | Règles de classification et enrichissement des informations. | [ANA](../TODO.md#ana) |

<a id="sources"></a>

## Fichiers sources par domaine

Les chemins partent de la racine d’ImHex. La notation `…/` abrège `plugins/builtin/source/content/`. Un dossier indique que les fonctions sont réparties entre plusieurs fichiers. Pour [OPS](../TODO.md#ops), les traitements d’ImHex se font principalement dans un graphe ou un outil séparé. La commande directe sur une plage est documentée dans 010 Editor.

| Lot | Points d’entrée |
|---|---|
| [SOC](../TODO.md#soc) | `lib/libimhex/source/providers/` · `…/providers.cpp` · `…/providers/file_provider.cpp` |
| [DOC](../TODO.md#doc) | `…/global_actions.cpp` · `…/events.cpp` · `…/recent.cpp` · `…/popups/popup_unsaved_changes.cpp` |
| [REC](../TODO.md#rec) | `lib/libimhex/source/providers/undo/` · `…/views/view_patches.cpp` · `…/settings_entries.cpp` |
| [HEX](../TODO.md#hex) | `…/views/view_hex_editor.cpp` · `…/popups/hex_editor/` · `…/data_visualizers.cpp` · `plugins/ui/source/ui/hex_editor.cpp` |
| [NAV](../TODO.md#nav) | `…/differing_byte_searcher.cpp` · `…/popups/hex_editor/popup_hex_editor_goto.cpp` · `…/popups/hex_editor/popup_hex_editor_select.cpp` |
| [COP](../TODO.md#cop) | `…/data_formatters.cpp` · `…/main_menu_items.cpp` · `…/report_generators.cpp` · `…/popups/hex_editor/popup_hex_editor_paste_from_source.cpp` |
| [INS](../TODO.md#ins) | `…/data_inspector.cpp` · `…/views/view_data_inspector.cpp` |
| [FND](../TODO.md#fnd) | `…/views/view_find.cpp` · `…/helpers/constants.cpp` · `lib/libimhex/source/helpers/binary_pattern.cpp` |
| [REP](../TODO.md#rep) | `…/views/view_bookmarks.cpp` · `…/views/view_highlight_rules.cpp` · `…/minimap_visualizers.cpp` |
| [DIF](../TODO.md#dif) | `plugins/diffing/source/content/` · `…/main_menu_items.cpp` · `…/views/view_patches.cpp` |
| [OPS](../TODO.md#ops) | `…/data_processor_nodes/` · `…/tools/byte_swapper.cpp` |
| [TXT](../TODO.md#txt) | `plugins/ui/source/ui/text_editor/` · `…/text_highlighting/` · `…/helpers/encoding_chooser.cpp` |
| [PRJ](../TODO.md#prj) | `…/project/` · `…/legacy_project_importer.cpp` |
| [UI](../TODO.md#ui) | `…/views.cpp` · `…/workspaces.cpp` · `…/settings_entries.cpp` · `…/command_palette_commands.cpp` · `…/themes.cpp` · `plugins/fonts/source/` |
| [ANA](../TODO.md#ana) | `…/data_information_sections.cpp` · `plugins/hashes/source/content/` · `plugins/yara_rules/source/content/` |
| [MOD](../TODO.md#mod) | `…/views/view_pattern_editor.cpp` · `…/views/view_pattern_data.cpp` · `plugins/ui/source/ui/pattern_drawer.cpp` |
| [LNG](../TODO.md#lng) | `…/pl_builtin_functions.cpp` · `…/pl_builtin_types.cpp` · `…/pl_pragmas.cpp` · `lib/external/pattern_language/lib/source/pl/` · `plugins/decompress/source/content/` |
| [AUT](../TODO.md#aut) | `plugins/script_loader/` · `…/views/view_pattern_editor.cpp` · `lib/libimhex/include/hex/api/content_registry/` |
| [VIS](../TODO.md#vis) | `…/views/view_data_processor.cpp` · `…/data_processor_nodes/` · `…/pl_visualizers.cpp` · `plugins/visualizers/source/content/` |
| [ASM](../TODO.md#asm) | `plugins/disassembler/source/content/` |
| [SRC](../TODO.md#src) | `…/providers/` · `plugins/remote/source/content/` · `plugins/windows/source/views/view_tty_console.cpp` |
| [OUT](../TODO.md#out) | `…/tools_entries.cpp` · `…/tools/` |
| [CLI](../TODO.md#cli) | `plugins/builtin/source/plugin_builtin.cpp` · `…/command_line_interface.cpp` · `…/mcp_tools.cpp` · `…/views/view_pattern_editor.cpp` · `…/communication_interface.cpp` |
| [CAT](../TODO.md#cat) | `…/views/view_store.cpp` · `…/file_handlers.cpp` · `…/main_menu_items.cpp` |
| [AID](../TODO.md#aid) | `…/welcome_screen.cpp` · `…/out_of_box_experience.cpp` · `…/tutorials/` · `…/achievements.cpp` · `…/views/view_about.cpp` |

### Vues et fournisseurs

Les noms de classes proviennent de `Views::add` et `Provider::add` dans `plugins/*/source/`. Les modes plein écran d’information et d’édition de sauvegardes sont lancés à part. La mémoire temporaire peut aussi être créée directement par le code. Le fournisseur nul est interne.

**Vues enregistrées** (25)

- `ViewHexEditor` · `ViewPatternEditor` · `ViewPatternData` · `ViewDataInspector` · `ViewInformation`
- `ViewBookmarks` · `ViewPatches` · `ViewTools` · `ViewCommandPalette` · `ViewAbout`
- `ViewSettings` · `ViewDataProcessor` · `ViewStore` · `ViewProviderSettings` · `ViewFind`
- `ViewThemeManager` · `ViewLogs` · `ViewAchievements` · `ViewHighlightRules` · `ViewTutorials`
- `ViewDiff` · `ViewDisassembler` · `ViewHashes` · `ViewTTYConsole` · `ViewYara`

**Fournisseurs enregistrés** (12)

- `FileProvider` · `NullProvider` · `UDPProvider` · `GDBProvider` · `DiskProvider`
- `CommandProvider` · `ProcessMemoryProvider` · `IntelHexProvider` · `MotorolaSRECProvider` · `Base64Provider`
- `ViewProvider` · `SSHProvider`

Dans HexaForge, [GDB Server](../README.md#gdb-server) se limite au motif d’arrêt et aux registres d’une cible locale en lecture seule. La vue en direct et l’onglet figé sont indépendants. Les [captures de mémoire de test](../README.md#mémoire-de-test) passent par une publication distincte du programme de démonstration ou par un fichier `.hfproc`.

Dans `plugins/builtin/source/content/providers/command_provider.cpp`, le fournisseur par commandes d’ImHex utilise `{address}` et `{size}` pour les plages de lecture et d’écriture. Les octets passent par les flux standards du programme. Une taille non définie peut y prendre une valeur de repli, et une lecture courte peut être complétée par des zéros. La [source par commandes d’HexaForge](../README.md#source-par-commandes) exige une longueur explicite et des lectures exactes. Elle conserve une copie locale, demande confirmation pour écrire, puis relit la source. Une commande de redimensionnement active les insertions et suppressions dans cette copie.

**Outils enregistrés** (16)

- `LLVM Demangler` · `ASCII table` · `Regex replacer` · `Color picker` · `Calculator`
- `Graphing Calculator` · `Base converter` · `Byte Swapper` · `UNIX Permissions Calculator` · `Wikipedia term definitions`
- `File Tools` · `IEEE 754 Floating Point Explorer` · `Division by invariant Multiplication` · `TCP Client/Server` · `Euclidean Algorithm`
- `HTTP Requests`

Dans `builtin/source/content/tools_entries.cpp`, File Tools regroupe trois utilitaires. L’inscription de File Uploader est commentée. L’envoi de fichiers n’est donc pas compté dans les outils disponibles.

<a id="commandes"></a>

## Commandes et préférences

Chemins de menus regroupés par fichier source. Les clés littérales sont complétées pour les listes de fichiers récents et de scripts. Le même chemin peut lancer une action différente selon la vue active. Les menus dynamiques, les raccourcis et les menus contextuels sont traités aussi dans le TODO.

**legacy_project_importer** (1)

- `File › Import › Legacy Project…`

**main_menu_items** (34)

- `File › Create new File` · `File › Open File…` · `File › Open Other`
- `File › Reload Current Data` · `File › Project` · `File › Project › Open Project…`
- `File › Project › New Project…` · `File › Project › Save Session as Project…` · `File › Project › Open Folder…`
- `File › Project › Export Project Copy…` · `File › Project › Close Project` · `File › Import`
- `File › Import › IPS Patch` · `File › Import › IPS32 Patch` · `File › Import › Modified File`
- `File › Export` · `File › Export › Selection to File…` · `File › Export › Base64`
- `File › Export › Text Formatted Bytes` · `File › Export › Report` · `File › Export › IPS Patch`
- `File › Export › IPS32 Patch` · `File › Close` · `File › Quit ImHex`
- `View › Always on Top` · `View › Full Screen Mode` · `View`
- `Workspace › Layout` · `Workspace › Layout › Save Layout…` · `Workspace › New Workspace…`
- `Workspace` · `Extras › Check for Updates` · `Extras › Downgrade to Release`
- `Extras › Update to Nightly`

**recent** (1)

- `File › Open Recent` (liste dynamique)

**view_about** (2)

- `Help › About` · `Help › ImHex Documentation`

**view_achievements** (1)

- `Extras › Achievements`

**view_bookmarks** (3)

- `Edit › Create Bookmark` · `File › Import › Bookmark` · `File › Export › Bookmark`

**view_data_processor** (2)

- `File › Import › Data Processor Workspace` · `File › Export › Data Processor Workspace`

**view_find** (1)

- `Edit › Find occurrences`

**view_hex_editor** (33)

- `Edit › Undo` · `Edit › Redo` · `File › Save`
- `File › Save As…` · `File › Import › Custom Encoding File` · `File › Search…`
- `File › Go to address…` · `File › Skip Until` · `File › Skip Until › Previous Differing Byte`
- `File › Skip Until › Next Differing Byte` · `Edit › Copy` · `Edit › Copy as`
- `Edit › Copy as › ASCII String` · `Edit › Copy as › Address` · `Edit › Copy as › Custom Encoding`
- `Edit › Paste` · `Edit › Paste as` · `Edit › Paste as › Paste all`
- `Edit › Paste as › Paste all as string` · `Edit › Paste from Source…` · `Edit › Select…`
- `Edit › Select all` · `Edit › Swap selection Cursor` · `Edit › Set Base Address…`
- `Edit › Resize…` · `Edit › Insert…` · `Edit › Remove…`
- `Edit › Fill…` · `Edit › Insert Mode` · `Edit › Follow selection`
- `Edit › Set Page Size…` · `Edit › Open Selection View` · `Edit › Decode as Encoding`

**view_highlight_rules** (1)

- `Edit › Highlighting Rules…`

**view_logs** (1)

- `Extras › Log Console`

**view_pattern_editor** (25)

- `File › Open Pattern…` · `File › Save Pattern` · `File › Save Pattern As…`
- `File › Find…` · `File › Find Next` · `File › Find Previous`
- `File › Replace…` · `File › Replace` · `File › Replace All`
- `File › Go to line…` · `File › Import › Pattern File` · `File › Export › Pattern File`
- `Edit › Undo` · `Edit › Redo` · `Edit › Cut`
- `Edit › Copy` · `Edit › Paste` · `Edit › Select All`
- `Edit › Convert Indentation to Spaces` · `Edit › Convert Indentation to Tabs` · `Edit › Add Breakpoint`
- `Edit › Run Pattern` · `Edit › Continue Debugger` · `Edit › Step Debugger`
- `Edit › Place pattern`

**view_settings** (1)

- `Extras › Settings`

**view_store** (1)

- `Extras › Content Store`

**view_theme_manager** (1)

- `Extras › Theme Manager`

**view_tutorials** (1)

- `Help › Interactive Tutorials`

**view_diff** (3)

- `File › Jump Between Differences` · `File › Jump Between Differences › Jump to Previous Difference` · `File › Jump Between Differences › Jump to Next Difference`

**view_disassembler** (1)

- `Edit › Disassemble selection`

**plugin_script_loader** (1)

- `Extras › Run Script…` (liste dynamique)

### Préférences déclarées

Repères des pages de réglages de `builtin`, `fonts` et `windows`, complétés par les réglages dynamiques de dossiers, raccourcis, extensions et expériences. Les couleurs, polices, options du menu contextuel et paramètres par source ont également leurs propres sélecteurs.

**General** (16)

- `Show tips on startup` · `Save recently used data sources` · `Max file size to load into RAM` · `Max filtered pattern items shown`
- `Only show data inspector rows that match selection size` · `Suggest patterns based on loaded data` · `Search for matching patterns online` · `Auto-load supported pattern`
- `Enable network interface` · `MCP Server` · `Enable update checks and usage statistics` · `Upload crash reports`
- `Backup data sources before modification if possible` · `Max file size for file backups` · `Backup file extension` · `Windows context menu entry`

**Interface** (19)

- `Color theme` · `Accent color` · `Show titlebar backdrop color` · `Scaling`
- `Enable crisp scaling` · `Enable colored pattern background` · `Always show Data Source Tabs` · `Show Command Palette in Window Header`
- `Highlight menu when using shortcuts` · `Language` · `Wikipedia Language` · `FPS Limit`
- `Enable Multi Window support` · `Use OS Window decorations` · `Use native menu bar` · `Use a randomized Window Title`
- `Restore window position` · `Show task completion notifications` · `Show resource usage in footer`

**Hex Editor** (8)

- `Selection highlight color` · `Synchronize editor scroll position` · `Move selection display to hex editor footer` · `Show colorful highlightings`
- `Extra byte cell padding` · `Extra character cell padding` · `Highlight pattern parents on hover` · `Single-Byte Paste behaviour`

**Pattern Editor** (12)

- `Tab size` · `Syntactic highlighting` · `Semantic highlighting` · `Auto-indent`
- `Disable code folds` · `Show white spaces` · `Auto-complete delimiters` · `Use spaces for tabs`
- `Max find count` · `Convert space indentation to tabs` · `Trim end of line whitespace` · `Insert final newline`

**Proxy** (2)

- `Enable Proxy` · `Proxy URL`

**Shortcuts** (1)

- `Global Shortcuts`

**Toolbar** (1)

- `Toolbar Icons`

**Plugins** (1)

- `Plugins to be loaded`

**Font** (1)

- `Font`

### Langues déclarées dans le module de base

- `en-US` · `es-ES` · `fr-FR` · `de-DE` · `it-IT` · `hu-HU` · `pt-BR` · `ru-RU` · `pl-PL`
- `zh-CN` · `zh-TW` · `ja-JP` · `ko-KR` · `uk-UA`

<a id="grille"></a>

## Grille, inspecteur et échanges

[HEX](../TODO.md#hex) · [COP](../TODO.md#cop) · [INS](../TODO.md#ins) · [REP](../TODO.md#rep) · [FND](../TODO.md#fnd) · [DIF](../TODO.md#dif)

Sources principales dans `plugins/builtin/source/content/` avec `data_visualizers.cpp`, `minimap_visualizers.cpp`, `data_inspector.cpp` et `data_formatters.cpp`. Les noms de l’inspecteur incluent les variantes créées en boucle. Les copies directes d’adresse, de texte et d’octets sont gérées séparément dans `views/view_hex_editor.cpp`.

**Rendus de cellule** (18)

- `Binary` · `Decimal Signed (16 bits)` · `Decimal Signed (32 bits)` · `Decimal Signed (64 bits)` · `Decimal Signed (8 bits)`
- `Decimal Unsigned (16 bits)` · `Decimal Unsigned (32 bits)` · `Decimal Unsigned (64 bits)` · `Decimal Unsigned (8 bits)` · `Floating Point (16 bits)`
- `Floating Point (32 bits)` · `Floating Point (64 bits)` · `Hexadecimal (16 bits)` · `Hexadecimal (32 bits)` · `Hexadecimal (64 bits)`
- `Hexadecimal (8 bits)` · `HexII` · `RGBA8 Color`

**Mini-carte** (9)

- `Highlights` · `Local Entropy` · `Zeros Count` · `Zeros` · `ASCII Count`
- `Byte Type` · `Byte Magnitude` · `RGBA8 Colors` · `RGB565 Colors`

**Interprétations de l’inspecteur** (45)

- `bfloat16` · `Binary` · `bool` · `char` · `char16_t`
- `char32_t` · `Custom Encoding` · `DOS Date` · `DOS Time` · `double`
- `Fixed Point` · `float` · `fp24` · `GUID` · `half float`
- `int16_t` · `int24_t` · `int32_t` · `int48_t` · `int64_t`
- `int8_t` · `long double` · `RGB565 Color` · `RGBA8 Color` · `sLEB128`
- `time32_t` · `time64_t` · `uint16_t` · `uint24_t` · `uint32_t`
- `uint48_t` · `uint64_t` · `uint8_t` · `uLEB128` · `UTF-16BE Code Point`
- `UTF-16BE String` · `UTF-16LE Code Point` · `UTF-16LE String` · `UTF-32BE Code Point` · `UTF-32BE String`
- `UTF-32LE Code Point` · `UTF-32LE String` · `UTF-8 Code Point` · `UTF-8 String` · `wchar_t`

**Formats d’export des octets** (16)

- `C Array` · `C++ Array` · `Java Array` · `C# Array` · `Rust Array`
- `Python Array` · `JavaScript Array` · `Lua Array` · `Go Array` · `Crystal Array`
- `Swift Array` · `Pascal Array` · `Base64` · `Hex View` · `HTML`
- `Escaped String`

**Formats d’export tabulaire** (3)

- `CSV` · `TSV` · `JSON`

<a id="graphes"></a>

## Traitement de données par graphe

[VIS](../TODO.md#vis) · **64 types de nœuds** déclarés dans `builtin/source/content/data_processor_nodes/*.cpp` et `views/view_data_processor.cpp`, y compris les nœuds personnalisés et leurs ports.

**Arithmetic** (10)

- `Addition` · `Subtraction` · `Multiplication` · `Division` · `Modulus` · `Average`
- `Median` · `Ceil` · `Floor` · `Round`

**Bitwise operations** (8)

- `ADD` · `AND` · `OR` · `XOR` · `NOT` · `Shift Left`
- `Shift Right` · `Reverse`

**Buffer** (6)

- `Combine` · `Slice` · `Repeat` · `Patch` · `Buffer Size` · `Reverse`

**Constants** (7)

- `Integer` · `Float` · `Nullptr` · `Buffer` · `String` · `RGBA8 color`
- `Comment`

**Control flow** (8)

- `If` · `Equals` · `Not` · `Greater than` · `Less than` · `AND`
- `OR` · `Loop`

**Cryptography** (1)

- `AES Decrypter`

**Custom** (3)

- `New Node` · `Custom Node Input` · `Custom Node Output`

**Data access** (4)

- `Read` · `Write` · `Data Size` · `Selected Region`

**Data conversion** (4)

- `Integer to Buffer` · `Buffer to Integer` · `Float to Buffer` · `Buffer to Float`

**Decoding** (2)

- `Base64` · `Hexadecimal`

**Display** (5)

- `Integer` · `Float` · `Buffer` · `String` · `Bits`

**Pattern Language** (1)

- `Out Variable`

**Visualizers** (5)

- `Digram` · `Layered Distribution` · `Image` · `RGBA8 Image` · `Byte Distribution`

<a id="pl"></a>

## Pattern Language et API de script

[LNG](../TODO.md#lng) · [MOD](../TODO.md#mod) · [AUT](../TODO.md#aut) · [VIS](../TODO.md#vis)

**103 fonctions** provenant des appels `addFunction` et `addDangerousFunction` avec nom littéral. Les bibliothèques standards se trouvent dans `lib/external/pattern_language/lib/source/pl/lib/std/`. Les ajouts de l’application proviennent des fichiers `pl_*.cpp` des modules. Les fonctions de décompression dépendent de `decompress`. Les accès aux fichiers et la requête HTTP sont déclarés sensibles. Les bibliothèques externes téléchargeables sont hors de ce décompte.

**builtin::hex::core** (2)

- `get_selection` · `add_virtual_file`

**builtin::hex::dec** (10)

- `demangle` · `decode` · `encode` · `zlib_decompress` · `bzip_decompress` · `lzma_decompress`
- `zstd_decompress` · `lz4_decompress` · `lzf_decompress` · `dcl_decompress`

**builtin::hex::http** (1)

- `get`

**builtin::hex::prv** (1)

- `get_information`

**builtin::std** (6)

- `print` · `format` · `env` · `sizeof_pack` · `error` · `warning`

**builtin::std::core** (16)

- `has_attribute` · `get_attribute_argument` · `set_pattern_color` · `set_display_name` · `set_pattern_comment` · `set_endian`
- `get_endian` · `array_index` · `member_count` · `has_member` · `formatted_value` · `is_valid_enum`
- `execute_function` · `insert_pattern` · `set_pattern_palette_colors` · `reset_pattern_palette`

**builtin::std::file** (10)

- `open` · `close` · `read` · `write` · `seek` · `size`
- `resize` · `flush` · `remove` · `create_directories`

**builtin::std::hash** (4)

- `crc8` · `crc16` · `crc32` · `crc64`

**builtin::std::math** (26)

- `floor` · `ceil` · `round` · `trunc` · `log10` · `log2`
- `ln` · `fmod` · `pow` · `exp` · `sqrt` · `cbrt`
- `sin` · `cos` · `tan` · `asin` · `acos` · `atan`
- `atan2` · `sinh` · `cosh` · `tanh` · `asinh` · `acosh`
- `atanh` · `accumulate`

**builtin::std::mem** (15)

- `base_address` · `size` · `find_sequence_in_range` · `find_string_in_range` · `read_unsigned` · `read_signed`
- `read_string` · `current_bit_offset` · `read_bits` · `create_section` · `delete_section` · `get_section_size`
- `set_section_size` · `copy_to_section` · `copy_value_to_section`

**builtin::std::random** (2)

- `set_seed` · `generate`

**builtin::std::string** (5)

- `length` · `at` · `substr` · `parse_int` · `parse_float`

**builtin::std::time** (5)

- `epoch` · `to_local` · `to_utc` · `to_epoch` · `format`

### Types, directives et rendus

**Types builtin::hex::dec** (8)

- `Json` · `Bson` · `Cbor` · `Bjdata` · `Msgpack` · `Ubjson`
- `EncodedString` · `Instruction`

**Pragmas standard et application** (12)

- `endian` · `encoding` · `eval_depth` · `array_limit` · `pattern_limit` · `loop_limit`
- `bitfield_order` · `debug` · `allow_edits` · `base_address` · `MIME` · `magic`

**Visualiseurs** (13)

- `hex_viewer` · `chunk_entropy` · `disassembler` · `line_plot` · `scatter_plot` · `image`
- `bitmap` · `3d` · `sound` · `coordinates` · `timestamp` · `table`
- `digital_signal`

**Visualiseurs intégrés** (3)

- `color` · `gauge` · `button`

Le type `Instruction` et le rendu `disassembler` dépendent de `disassembler`. Les rendus `hex_viewer` et `chunk_entropy` viennent de `builtin`. Le reste vient de `visualizers`. Le mode dédié aux sauvegardes lit aussi `name`, `author` et `description`.

<a id="api-c-v1"></a>

### Interface C v1 du module de scripts

Le [relevé des 21 symboles](imhex-c-v1.tsv) indique les types d’entrée et de retour, les 19 imports du modèle C# et la dépendance graphique de chaque fonction. Dans `plugins/script_loader/support/c/include/script_api.hpp`, la macro `SCRIPT_API` donne aux fonctions une liaison C et ajoute le suffixe `V1`. Les listes ci-dessous reprennent les noms avant expansion. Le module est absent de la compilation locale étudiée. Le contrôle porte sur les déclarations et leurs implémentations dans les sources.

Depuis la racine d’HexaForge, `python3 tools/api_imhex.py ../ImHex --check` vérifie les quatre fichiers sous `plugins/script_loader/support/c/source/script_api/v1/`, les trois signatures de rappel du fournisseur et les imports sous `templates/CSharp/ImHexLibrary/`. Sans `--check`, la commande imprime le tableau pour examiner une autre révision. Elle ne compile ni ne charge de module.

**bookmarks** (1)

- `createBookmark`

**logger** (7)

- `logPrint` · `logPrintln` · `logDebug` · `logInfo` · `logWarn` · `logError`
- `logFatal`

**mem** (6)

- `readMemory` · `writeMemory` · `getBaseAddress` · `getDataSize` · `getSelection` · `registerProvider`

**ui** (7)

- `showMessageBox` · `showInputTextBox` · `showYesNoQuestionBox` · `showToast` · `getImGuiContext` · `registerView`
- `addMenuItem`

#### Conséquences pour HexaForge

| Groupe | Comportement observé | Adaptation envisageable |
|---|---|---|
| Signet | Adresse et taille sur 64 bits, couleur sur 32 bits, nom et description. | Vérifier la plage dans le document d’origine. Copier les textes avant de proposer le signet. |
| Journal | Les sept appels transmettent un message au journal d’ImHex. Les deux premiers distinguent le saut de ligne. | Conserver la sévérité et l’identité du module. Traiter le texte comme une donnée et réserver la décision de fermeture à l’hôte. |
| Données | Lecture et écriture portent sur le fournisseur actif. Les appels sans résultat ne précisent pas la quantité transférée. Les fonctions de base et de taille existent côté C et sont absentes du modèle C# examiné. | Lier la requête à une révision et travailler sur une plage explicite. Exiger une lecture complète ou une erreur. Faire confirmer une proposition d’édition avant application. |
| Sélection | `getSelectionV1` fournit deux adresses et un booléen de validité. La fin de `Region` est inclusive pour une région non vide. | Tester la validité, soustraire la base du fournisseur puis convertir la fin en borne exclusive avec contrôle de dépassement. |
| Fournisseur | `registerProviderV1` conserve un nom et trois rappels de lecture, d’écriture et de taille. Le contrat ne fournit pas de rappel de redimensionnement ou de sauvegarde. | Le [contrat Rust](../crates/extensions/src/v1.rs) peut ouvrir une source en lecture seule. Déclarer séparément les opérations d’édition réalisables et conserver le propriétaire des rappels tant que la source est ouverte. |
| Dialogues | Les fenêtres de saisie et de confirmation dessinent directement des contrôles ImGui. Le code appelant attend la réponse. Le message et les trois niveaux de notification passent par les composants de l’hôte. | Utiliser les fenêtres secondaires d’HexaForge et une réponse associée à chaque demande, avec annulation explicite à la fermeture. Ne pas bloquer le fil graphique. |
| Menu et vue | Le menu appelle une action sans argument. La vue appelle une fonction de dessin pendant chaque rendu. `getImGuiContextV1` renvoie le contexte ImGui courant. | Une action peut devenir une commande Rust. Les vues Rust renvoient des tableaux ou des images. Le dessin ImGui et son contexte exigent une réécriture spécifique. |

Une liaison C commune ne garantit pas la compatibilité des types. La taille des transferts est un `size_t` côté C++ et un `UInt64` dans le modèle C#. Le résultat de sélection est un `bool` côté C++ et un `int` dans ce modèle. Il faut vérifier ces représentations pour la cible choisie, ainsi que l’encodage, la terminaison et la durée de vie des chaînes et des pointeurs de fonction. HexaForge ne publie pas ces symboles et n’exécute aucun rappel ImGui.

<a id="analyse"></a>

## Analyse et désassemblage

[ANA](../TODO.md#ana) · [ASM](../TODO.md#asm)

Les **74 entrées** de `plugins/hashes/source/content/hashes.cpp` sont des familles configurables ou des variantes fixes. Les noms ci-dessous reprennent les fabriques du code. Sum, CRC et HMAC ont leurs propres classes.

- `Sum` · `CRC` · `Adler32` · `MD2` · `MD4` · `MD5` · `SHA0`
- `SHA1` · `SHA2_224` · `SHA2_256` · `SHA2_384` · `SHA2_512` · `SHA2_512_224` · `SHA2_512_256`
- `SHA3_224` · `SHA3_256` · `SHA3_384` · `SHA3_512` · `Keccak_224` · `Keccak_256` · `Keccak_288`
- `Keccak_384` · `Keccak_512` · `Grindahl256` · `Grindahl512` · `Panama` · `WhirlPool` · `RadioGatun32`
- `RadioGatun64` · `Gost` · `GOST3411_2012_256` · `GOST3411_2012_512` · `HAS160` · `RIPEMD` · `RIPEMD128`
- `RIPEMD160` · `RIPEMD256` · `RIPEMD320` · `Snefru` · `Haval` · `Tiger` · `Tiger2`
- `Blake2B` · `Blake2S` · `AP` · `BKDR` · `Bernstein` · `Bernstein1` · `DEK`
- `DJB` · `ELF` · `FNV1a_32` · `FNV32` · `JS` · `OneAtTime` · `PJW`
- `Rotating` · `RS` · `SDBM` · `ShiftAndXor` · `SuperFast` · `Murmur2_32` · `MurmurHash3_x86_32`
- `XXHash32` · `Jenkins3` · `FNV64` · `FNV1a_64` · `Murmur2_64` · `SipHash64_2_4` · `XXHash64`
- `SipHash128_2_4` · `MurmurHash3_x86_128` · `MurmurHash3_x64_128` · `HMAC`

Les **23 familles** de `plugins/disassembler/source/content/disassemblers/capstone_architectures.cpp` sont complétées par le chargement de descriptions personnalisées. Les cinq dernières dépendent de la condition `CS_API_MAJOR >= 6`. Les modes et syntaxes dépendent de la famille.

- `ARM` · `ARM64` · `MIPS` · `X86` · `PowerPC` · `SPARC`
- `SystemZ` · `XCore` · `M68K` · `TMS320C64X` · `M680X` · `EVM`
- `WASM` · `RISCV` · `MOS65XX` · `BPF` · `SuperH` · `Tricore`
- `Alpha` · `HPPA` · `LoongArch` · `Xtensa` · `Arc`

### Modes et variantes nommés dans l’interface

**arm** (5)

- `ARM` · `ARMv8` · `Cortex-M` · `Default` · `Thumb`

**arm64** (1)

- `Proprietary Apple Extensions`

**bpf** (2)

- `Classic` · `Extended`

**hppa** (3)

- `HP/PA 1.1` · `HP/PA 2.0` · `HP/PA 2.0 wide`

**m680x** (10)

- `6301` · `6309` · `6800` · `6801` · `6805` · `6808`
- `6809` · `6811` · `CPU12` · `HCS08`

**m68k** (6)

- `000` · `010` · `020` · `030` · `040` · `060`

**mips** (22)

- `microMIPS` · `MIPS I` · `MIPS II` · `MIPS III` · `MIPS IV` · `MIPS V`
- `MIPS32` · `MIPS32R2` · `MIPS32R3` · `MIPS32R5` · `MIPS64R2` · `MIPS64R3`
- `MIPS64R5` · `MIPS64R6` · `MIPS64` · `Octeon cnMIPS` · `Octeon+ cnMIPS` · `Generic nanoMIPS`
- `nanoMIPS NMS1` · `nanoMIPS I7200` · `No Floating Point` · `64-bit pointers`

**mos65xx** (7)

- `6502` · `65816` · `65816 Long M` · `65816 Long MX` · `65816 Long X` · `65C02`
- `W65C02`

**sh** (7)

- `SH2` · `SH2A` · `SH3` · `SH4` · `SH4A` · `FPU`
- `DSP`

**tricore** (7)

- `110` · `120` · `130` · `131` · `160` · `161`
- `162`

**ppc** (11)

- `BookE` · `Quad Processing Extensions` · `Signal Processing Engine` · `Power 7` · `Power 8` · `Power 9`
- `Power 10` · `Power ISA Future` · `PowerPC AIX-OS` · `PowerPC AIX-OS with modern assembly` · `msync Instruction + BookE`

**riscv** (22)

- `Compressed` · `Extensions` · `c` · `fd` · `v` · `zfinx`
- `zcmp-zcmt-zce` · `zicfiss` · `e` · `a` · `corev` · `thead`
- `sifive` · `bitmanip` · `zba` · `zbb` · `zbc` · `zbkb`
- `zbkc` · `zbkx` · `zbs` · `ventana`

**sparc** (1)

- `Sparc V9`

**xtensa** (3)

- `ESP32` · `ESP32-S2` · `ESP8266`

**systemz** (15)

- `ARCH8` · `ARCH9` · `ARCH10` · `ARCH11` · `ARCH12` · `ARCH13`
- `ARCH14` · `Z10` · `Z196` · `ZEC12` · `Z13` · `Z14`
- `Z15` · `Z16` · `Generic`

**settings** (6)

- `Syntax` · `Architecture Default` · `Intel` · `AT&T` · `MASM` · `Motorola`

<a id="interfaces"></a>

## Ligne de commande et intégrations

[CLI](../TODO.md#cli) · [UI](../TODO.md#ui)

Dans `plugins/builtin/source/plugin_builtin.cpp`, les commandes suivantes sont déclarées, dont `--run-ui-tests` sous option de compilation. Les alias courts sont `-h`, `-v`, `-o`, `-n`, `-s`, `-p` et `-i`.

- `--help` · `--version` · `--version-short` · `--plugins` · `--language`
- `--verbose` · `--open` · `--new` · `--select` · `--pattern`
- `--calc` · `--hash` · `--encode` · `--decode` · `--magic`
- `--pl` · `--hexdump` · `--demangle` · `--reset-settings` · `--debug-mode`
- `--validate-plugin` · `--save-editor` · `--file-info` · `--mcp` · `--run-ui-tests`
- `--scaling`

**Palette de commandes** (9)

- `=` · `@` · `/web` · `$` · `>` · `.`
- `%` · `+` · `/tool`

### Outils MCP

L’inventaire d’ImHex croise les déclarations de `plugins/builtin/romfs/mcp/tools/`, leurs traitements dans `plugins/builtin/source/content/mcp_tools.cpp` et l’initialisation dans `lib/libimhex/source/mcp/server.cpp`. La dernière colonne décrit les choix d’HexaForge.

| Outil | Arguments | Fonction et limites dans HexaForge |
|---|---|---|
| `list_open_data_sources` | Aucun | Noms, identifiants à partir de 1, tailles et droits des sources explicitement partagées. |
| `open_file` | `file_path` | Active la source déjà ouverte sous ce nom exact au lancement. Le client ne peut pas ouvrir d’autre chemin. |
| `select_data_source` | `handle` | Change la source active sans effacer les résultats des autres sources. |
| `read_data` | `address`, `size` | Adresse en octets à partir de zéro, 64 Kio au maximum. Renvoie les octets disponibles en Base64 et leur nombre réel. |
| `execute_pattern_code` | `source_code` | Exige `--allow-patterns` pour la source active. Langage Pattern autonome, 1 Mio de source et 4 096 champs au maximum. Le code de résultat vaut 0 en cas de succès et 1 pour une erreur du modèle. |
| `get_pattern_console_content` | Aucun | Affiche la console de la dernière évaluation de cette source, diagnostic compris en cas d’erreur. Le texte est limité à 128 Kio avec indication de coupure. |
| `get_patterns` | Aucun | Renvoie les champs en JSON jusqu’à 1 Mio. Les résultats différés sont refusés. Une erreur d’exécution invalide les champs précédents. |

Le [serveur en ligne de commande](../README.md#serveur-mcp-en-ligne-de-commande) accepte les versions `2025-06-18` et `2025-11-25` du protocole. Après `initialize`, le client confirme par `notifications/initialized`, puis utilise `tools/list` et `tools/call`. Une requête occupe une ligne JSON de 2 Mio au maximum. Les réponses aux appels réussis comprennent du texte et `structuredContent`. Seuls les messages du protocole passent par la sortie standard. Le client annoncé et la version négociée s’affichent sur la sortie d’erreur.

Références de mise en œuvre du protocole MCP · [initialisation](https://modelcontextprotocol.io/specification/2025-11-25/basic/lifecycle), [transport standard](https://modelcontextprotocol.io/specification/2025-11-25/basic/transports), [outils](https://modelcontextprotocol.io/specification/2025-11-25/server/tools) et [JSON-RPC 2.0](https://www.jsonrpc.org/specification).

### Interface réseau

Dans `plugins/builtin/source/content/background_services.cpp`, ImHex reçoit sur le port 31337 des objets JSON contenant `endpoint` et `data`. Dans `communication_interface.cpp`, `imhex/capabilities` décrit la version, la révision, la branche et les commandes disponibles. `pattern_editor/set_code` transmet `data.code` à l’éditeur de modèles.

HexaForge réutilise ces deux noms dans une [fenêtre de réception locale](../README.md#réception-locale-de-modèles). Chaque activation ouvre un port temporaire sur `127.0.0.1`. Une connexion transporte une seule ligne JSON UTF-8 de 2 Mio au maximum, avec le champ supplémentaire `token` fourni par la fenêtre. La réponse contient `status` (`success` ou `error`) et `data`. Le [client Python](../tools/envoyer-modele.py) montre les deux échanges.

- `imhex/capabilities` accepte un objet vide et fournit le nom, la version, les commandes, `maximum_code_bytes` et `manual_review`.
- `pattern_editor/set_code` accepte uniquement du texte UTF-8 dans `data.code`, jusqu’à 1 Mio. Une seule proposition peut attendre une décision. L’accusé de réception indique `pending: true` et `executed: false`. Cette interface ne peut ni consulter les onglets ni exécuter un modèle.

### Modules et scripts .NET

Le module optionnel `plugins/script_loader` d’ImHex recherche des sous-dossiers contenant `Main.dll`. Dans `source/loaders/dotnet/dotnet_loader.cpp`, une seule entrée parmi `Main` et `OnLoad` est admise. La première correspond à un lancement depuis le menu des scripts. La seconde est chargée en arrière-plan et reste active. Les fonctionnalités du module sont assemblées dans `source/plugin_script_loader.cpp`.

Le [gestionnaire d’HexaForge](../README.md#gestion-des-extensions-et-scripts-net) distingue l’activation du chargeur au démarrage et le lancement manuel d’une application console. Il utilise un processus `dotnet exec` avec une entrée interactive ou un argument `--background`. Les programmes doivent respecter cette convention. La bibliothèque de scripts d’ImHex et ses appels directs à l’interface C ne sont pas chargés dans l’éditeur.

### Points d’extension du registre

Familles d’interfaces déclarées dans `lib/libimhex/include/hex/api/content_registry/`. Il s’agit d’un repère pour concevoir les extensions d’HexaForge, sans promesse de compatibilité binaire.

- `background_services` · `command_palette` · `communication_interface` · `data_formatter` · `data_information`
- `data_inspector` · `data_processor` · `diffing` · `disassemblers` · `experiments`
- `file_type_handler` · `hashes` · `hex_editor` · `pattern_language` · `provider`
- `reports` · `settings` · `tools` · `user_interface` · `views`
