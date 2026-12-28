//! Short French descriptions of the reference API. Execution support and
//! restrictions are reported separately by Entry::profile.
use hexaforge_core::language::tr;
pub(super) fn description(name: &str) -> &'static str {
    match name {
        "BigEndian" => tr("Lit les octets de poids fort en premier."),
        "LittleEndian" => tr("Lit les octets de poids faible en premier."),
        "IsBigEndian" => tr("Indique si les octets de poids fort sont lus en premier."),
        "IsLittleEndian" => tr("Indique si les octets de poids faible sont lus en premier."),
        "BitfieldDisablePadding" => {
            tr("Enchaîne les champs de bits sans alignement intermédiaire.")
        }
        "BitfieldEnablePadding" => tr("Aligne les champs de bits sur leur unité de stockage."),
        "BitfieldGetAutoCheckBox" => {
            tr("Indique si les bits individuels reçoivent une case à cocher.")
        }
        "BitfieldSetAutoCheckBox" => {
            tr("Active ou désactive les cases à cocher automatiques sur un bit.")
        }
        "BitfieldGetCurrentShift" => {
            tr("Renvoie le décalage actif dans l’unité de stockage des bits.")
        }
        "BitfieldLeftToRight" => tr("Parcourt les bits du poids fort vers le poids faible."),
        "BitfieldRightToLeft" => tr("Parcourt les bits du poids faible vers le poids fort."),
        "IsBitfieldLeftToRight" => tr("Teste le sens des champs de bits."),
        "IsBitfieldPaddingEnabled" => tr("Teste l’alignement des champs de bits."),
        "ConvertBytesToDouble" | "ConvertBytesToFloat" | "ConvertBytesToHFloat" => {
            tr("Interprète les octets du tableau comme un nombre flottant.")
        }
        "ConvertDataToBytes" => tr("Décompose la valeur dans un tableau d’octets."),
        "DeleteBytes" => tr("Retire une plage d’octets du document."),
        "DirectoryExists" => tr("Vérifie l’existence du dossier indiqué."),
        "DisasmGetMode" => tr("Renvoie le mode actif du désassembleur."),
        "DisasmNumOps" => tr("Compte les instructions décodées dans le tableau Opcode."),
        "DisasmOpSizeFromFile" => tr("Mesure en octets l’instruction à l’adresse indiquée."),
        "DisasmOpString" => tr("Renvoie le texte de l’instruction décodée dans le champ Opcode."),
        "DisasmOpStringFromFile" => tr("Désassemble l’instruction à l’adresse indiquée."),
        "DisasmSetMode" => tr("Choisit l’architecture des prochains champs Opcode."),
        "FEof" => tr("Indique si la position a atteint la fin de la plage de lecture."),
        "FileSize" => tr("Renvoie la taille en octets de la plage analysée."),
        "FindFiles" => tr("Énumère les fichiers correspondant au masque."),
        "FPrintf" => tr("Écrit un texte formaté dans le fichier désigné."),
        "FSeek" => tr("Déplace la prochaine lecture à la position indiquée."),
        "FSkip" => tr("Décale la prochaine lecture d’un nombre signé d’octets."),
        "FTell" => tr("Renvoie la position relative de la prochaine lecture."),
        "InsertBytes" => tr("Insère des octets et décale la suite du document."),
        "MakeDir" => tr("Crée un dossier."),
        "OverwriteBytes" => tr("Remplace les octets sur place."),
        "ReadByte" => tr("Lit un entier signé sur 8 bits."),
        "ReadUByte" => tr("Lit un entier non signé sur 8 bits."),
        "ReadShort" => tr("Lit un entier signé sur 16 bits."),
        "ReadUShort" => tr("Lit un entier non signé sur 16 bits."),
        "ReadInt" => tr("Lit un entier signé sur 32 bits."),
        "ReadUInt" => tr("Lit un entier non signé sur 32 bits."),
        "ReadInt64" | "ReadQuad" => tr("Lit un entier signé sur 64 bits."),
        "ReadUInt64" | "ReadUQuad" => tr("Lit un entier non signé sur 64 bits."),
        "ReadFloat" | "ReadDouble" | "ReadHFloat" => {
            tr("Lit un nombre flottant à la position indiquée.")
        }
        "ReadBytes" => tr("Copie les octets lus à cette adresse dans le tableau fourni."),
        "ReadLine" | "ReadWLine" => tr("Lit une ligne à partir d’une adresse en octets."),
        "ReadString" | "ReadWString" => {
            tr("Lit une chaîne jusqu’au terminateur ou à la longueur maximale.")
        }
        "ReadStringLength" | "ReadWStringLength" => {
            tr("Mesure la chaîne qui commence à cette adresse.")
        }
        "TextAddressToColumn" => tr("Trouve la colonne de texte à une adresse."),
        "TextAddressToLine" => tr("Trouve la ligne de texte à une adresse."),
        "TextColumnToAddress" => tr("Convertit une colonne de texte en adresse."),
        "TextGetLineSize" => tr("Mesure la longueur de la ligne demandée."),
        "TextGetNumLines" => tr("Compte les lignes du document."),
        "TextLineToAddress" => tr("Renvoie l’adresse de début d’une ligne."),
        "TextReadLine" | "TextReadLineW" => tr("Lit une ligne à partir de son numéro."),
        "TextWriteLine" | "TextWriteLineW" => tr("Écrit une ligne à partir de son numéro."),
        "WriteBytes" => tr("Écrit les octets du tableau à l’adresse indiquée."),
        "WriteString" | "WriteWString" => tr("Écrit la chaîne à l’adresse indiquée."),
        "WriteDouble" | "WriteFloat" | "WriteHFloat" => {
            tr("Écrit un nombre flottant à l’adresse indiquée.")
        }
        "WriteByte" | "WriteInt" | "WriteInt64" | "WriteQuad" | "WriteShort" => {
            tr("Écrit un entier signé à l’adresse indiquée.")
        }
        "WriteUByte" | "WriteUInt" | "WriteUInt64" | "WriteUQuad" | "WriteUShort" => {
            tr("Écrit un entier non signé à l’adresse indiquée.")
        }
        "Abs" => tr("Calcule la valeur absolue."),
        "Ceil" => tr("Arrondit vers l’entier supérieur ou égal."),
        "Floor" => tr("Arrondit vers l’entier inférieur ou égal."),
        "Cos" => tr("Calcule le cosinus d’un angle en degrés."),
        "Sin" => tr("Calcule le sinus d’un angle en degrés."),
        "Tan" => tr("Calcule la tangente d’un angle en degrés."),
        "Exp" => tr("Calcule l’exponentielle."),
        "Log" => tr("Calcule le logarithme naturel."),
        "Log10" => tr("Calcule le logarithme en base dix."),
        "Max" => tr("Renvoie la plus grande des deux valeurs."),
        "Min" => tr("Renvoie la plus petite des deux valeurs."),
        "Pow" => tr("Élève la base à la puissance indiquée."),
        "Random" => tr("Produit une valeur pseudo-aléatoire."),
        "Sqrt" => tr("Calcule la racine carrée."),
        "SRand" => tr("Initialise le générateur pseudo-aléatoire avec une graine."),
        "SwapBytes" => tr("Inverse l’ordre des octets d’une valeur."),
        "Atof" => tr("Convertit une chaîne en nombre flottant."),
        "Atoi" => tr("Convertit une chaîne de chiffres en entier."),
        "BinaryStrToInt" => tr("Interprète une suite de chiffres binaires comme un entier."),
        "ConvertString" => tr("Convertit une chaîne d’un jeu de caractères vers un autre."),
        "DosDateToString" | "DosTimeToString" => tr("Formate une date ou une heure DOS."),
        "EnumFlagsToString" => tr("Formate les drapeaux actifs d’une énumération."),
        "EnumStringToFlags" => tr("Reconstitue un masque à partir des noms de drapeaux."),
        "EnumToString" => tr("Renvoie le nom d’une valeur énumérée."),
        "FileNameGetBase" | "FileNameGetBaseW" => {
            tr("Extrait le nom du fichier, avec ou sans extension.")
        }
        "FileNameGetExtension" | "FileNameGetExtensionW" => {
            tr("Extrait l’extension d’un nom de fichier.")
        }
        "FileNameGetPath" | "FileNameGetPathW" => tr("Extrait le chemin du dossier parent."),
        "FileNameSetExtension" | "FileNameSetExtensionW" => {
            tr("Renvoie un chemin avec une nouvelle extension.")
        }
        "FileTimeToString" => tr("Formate un horodatage FILETIME."),
        "GUIDToString" => tr("Renvoie la représentation textuelle du champ GUID."),
        "IntToBinaryStr" => tr("Écrit un entier en base deux avec un groupement facultatif."),
        "IsCharAlpha" | "IsCharAlphaW" => tr("Teste si le caractère est une lettre."),
        "IsCharAlphaNum" | "IsCharAlphaNumW" => {
            tr("Teste si le caractère est une lettre ou un chiffre.")
        }
        "IsCharNum" | "IsCharNumW" => tr("Teste si le caractère est un chiffre."),
        "IsCharPunct" | "IsCharPunctW" => tr("Teste les signes de ponctuation."),
        "IsCharSymbol" | "IsCharSymbolW" => tr("Teste si le caractère est un symbole."),
        "IsCharWhitespace" | "IsCharWhitespaceW" => {
            tr("Détecte un espace, une tabulation ou un saut de ligne.")
        }
        "Memcmp" | "WMemcmp" => tr("Compare deux zones sur le nombre d’éléments demandé."),
        "Memcpy" | "WMemcpy" => tr("Copie les éléments d’une zone vers une autre."),
        "Memset" | "WMemset" => tr("Remplit une zone avec une valeur répétée."),
        "OleTimeToString" => tr("Formate un horodatage OLE."),
        "RegExMatch" | "RegExMatchW" => {
            tr("Teste la correspondance avec une expression régulière.")
        }
        "RegExSearch" | "RegExSearchW" => {
            tr("Recherche un motif d’expression régulière dans une chaîne.")
        }
        "SPrintf" => tr("Écrit le texte formaté dans le tampon fourni."),
        "SScanf" => tr("Extrait des valeurs d’une chaîne selon un format."),
        "Str" => tr("Construit une chaîne à partir d’un format et de ses arguments."),
        "Strcat" | "WStrcat" => tr("Ajoute une chaîne à la fin de la destination."),
        "Strchr" | "WStrchr" => tr("Recherche la première occurrence d’un caractère."),
        "Strcmp" | "WStrcmp" => tr("Compare deux chaînes en tenant compte de la casse."),
        "Strcpy" | "WStrcpy" => tr("Copie une chaîne dans la destination."),
        "StrDel" | "WStrDel" => tr("Renvoie la chaîne privée du segment demandé."),
        "Stricmp" | "WStricmp" => tr("Compare deux chaînes sans tenir compte de la casse."),
        "StringToDosDate" | "StringToDosTime" => {
            tr("Interprète une date ou une heure au format DOS.")
        }
        "StringToFileTime" => tr("Convertit un horodatage textuel en FILETIME."),
        "StringToGUID" => tr("Convertit un identifiant textuel en GUID."),
        "StringToOleTime" => tr("Convertit un horodatage textuel en date OLE."),
        "StringToTime64T" | "StringToTimeT" => tr("Convertit une date en horodatage Unix."),
        "StringToUTF8" | "WStringToUTF8" => tr("Encode la chaîne en UTF-8."),
        "StringToWString" => tr("Convertit une chaîne en chaîne large."),
        "WStringToString" => tr("Convertit une chaîne large en chaîne d’octets."),
        "Strlen" => tr("Compte les octets avant le premier caractère nul."),
        "WStrlen" => tr("Compte les unités UTF-16 avant le premier caractère nul."),
        "Strncmp" | "WStrncmp" => tr("Compare deux préfixes de longueur limitée."),
        "Strncpy" | "WStrncpy" => tr("Copie une chaîne avec une limite de longueur."),
        "Strnicmp" | "WStrnicmp" => tr("Compare deux préfixes en ignorant la casse."),
        "Strstr" | "WStrstr" => tr("Cherche la première occurrence d’une sous-chaîne."),
        "SubStr" | "WSubStr" => tr("Extrait une portion de chaîne à partir d’un indice."),
        "Time64TToString" | "TimeTToString" => tr("Formate un horodatage Unix."),
        "ToLower" | "ToLowerW" => tr("Convertit en minuscules."),
        "ToUpper" | "ToUpperW" => tr("Convertit en majuscules."),
        other => interface_and_tools(other),
    }
}
fn interface_and_tools(name: &str) -> &'static str {
    match name {
        "Checksum" => tr("Calcule une somme de contrôle sur une plage."),
        "ChecksumAlgArrayBytes" | "ChecksumAlgArrayStr" => {
            tr("Calcule l’empreinte d’un tableau et remplit le tampon de résultat.")
        }
        "ChecksumAlgBytes" | "ChecksumAlgStr" => {
            tr("Calcule l’empreinte d’une plage et remplit le tampon de résultat.")
        }
        "Compare" => tr("Compare deux fichiers ou deux plages et renvoie les écarts."),
        "ConvertASCIIToEBCDIC" | "ConvertEBCDICToASCII" => {
            tr("Convertit les caractères entre ASCII et EBCDIC.")
        }
        "ConvertASCIIToUNICODE" | "ConvertASCIIToUNICODEW" => {
            tr("Convertit un tableau ASCII en caractères Unicode.")
        }
        "ConvertUNICODEToASCII" | "ConvertUNICODEToASCIIW" => {
            tr("Convertit des caractères Unicode en ASCII.")
        }
        "ExportFile" => tr("Exporte une plage du document dans le format demandé."),
        "FindAll" => tr("Recense les occurrences du motif dans la plage demandée."),
        "FindFirst" => tr("Commence une recherche et renvoie la première occurrence."),
        "FindInFiles" => tr("Recherche un motif dans les fichiers retenus par le masque."),
        "FindNext" => tr("Poursuit la recherche précédente."),
        "FindStrings" => tr("Repère les chaînes de caractères dans les données."),
        "GetSectorSize" => tr("Renvoie la taille d’un secteur en octets."),
        "HexOperation" => tr("Applique une opération aux valeurs d’une plage."),
        "Histogram" => tr("Compte les occurrences des 256 valeurs d’octet."),
        "ImportFile" => tr("Lit un fichier dans le format d’import choisi."),
        "IsDrive" | "IsLogicalDrive" | "IsPhysicalDrive" => {
            tr("Teste le type de lecteur associé au document.")
        }
        "IsProcess" => tr("Indique si le document représente un processus."),
        "OpenLogicalDrive" | "OpenPhysicalDrive" => {
            tr("Ouvre un lecteur du type demandé dans l’éditeur.")
        }
        "OpenProcessById" | "OpenProcessByName" => tr("Ouvre un processus comme document."),
        "ReplaceAll" => tr("Remplace toutes les occurrences qui satisfont les critères."),
        "SortLines" => tr("Trie les lignes de texte."),
        "SortRecords" => tr("Trie des enregistrements de longueur fixe selon une clé."),
        "AddBookmark" => tr("Pose un signet nommé et typé à l’adresse indiquée."),
        "AddressFileToLocal" => tr("Convertit une adresse du fichier en position locale."),
        "AddressLocalToFile" => tr("Convertit une position locale en adresse du fichier."),
        "Assert" => {
            tr("Interrompt l’exécution si la condition est fausse et signale le message éventuel.")
        }
        "Beautify" | "BeautifyString" => tr("Reformate un texte structuré."),
        "ClearClipboard" => tr("Vide le presse-papiers."),
        "CopyBytesToClipboard" => tr("Copie les octets du tableau dans le presse-papiers."),
        "CopyStringToClipboard" => tr("Copie une chaîne dans le presse-papiers."),
        "CopyToClipboard" => tr("Copie la sélection dans le presse-papiers."),
        "CutToClipboard" => tr("Coupe la sélection vers le presse-papiers."),
        "PasteFromClipboard" => tr("Colle le contenu du presse-papiers dans le document."),
        "DeleteFile" => tr("Supprime le fichier désigné."),
        "DisableUndo" => tr("Désactive l’enregistrement des opérations d’annulation."),
        "EnableUndo" => tr("Rétablit l’enregistrement des opérations d’annulation."),
        "DisplayFormatBinary" => tr("Affiche les valeurs en binaire."),
        "DisplayFormatDecimal" => tr("Affiche les valeurs en décimal."),
        "DisplayFormatDecimalHex" => tr("Affiche les valeurs en décimal et en hexadécimal."),
        "DisplayFormatHex" => tr("Affiche les valeurs en hexadécimal."),
        "DisplayFormatOctal" => tr("Affiche les valeurs en octal."),
        "Exec" => tr("Lance un programme externe avec les arguments indiqués."),
        "Exit" => tr("Termine l’exécution courante avec un code de retour."),
        "ExpandAll" => tr("Développe les nœuds du résultat du modèle."),
        "ExportCSV" | "ExportXML" => tr("Exporte les résultats du modèle dans un fichier."),
        "FileClose" => tr("Ferme le document actif."),
        "FileCount" => tr("Compte les documents ouverts."),
        "FileExists" => tr("Teste l’existence du fichier désigné."),
        "FileNew" => tr("Crée un document vide."),
        "FileOpen" => tr("Ouvre le fichier indiqué dans l’éditeur."),
        "FileSave" => tr("Enregistre le document actif, éventuellement sous un autre nom."),
        "FileSaveRange" => tr("Enregistre une plage dans le fichier indiqué."),
        "FileSelect" => tr("Active un document par son numéro."),
        "FindOpenFile" | "FindOpenFileW" => tr("Cherche un chemin parmi les documents ouverts."),
        "GetArg" | "GetArgW" => tr("Lit un argument par son indice."),
        "GetBackColor" => tr("Renvoie la couleur de fond courante."),
        "GetBookmarkArraySize" => tr("Lit le nombre d’éléments du signet."),
        "GetBookmarkBackColor" => tr("Lit la couleur de fond du signet."),
        "GetBookmarkForeColor" => tr("Lit la couleur du texte du signet."),
        "GetBookmarkMoveWithCursor" => tr("Indique si le signet suit le curseur."),
        "GetBookmarkName" => tr("Lit le nom du signet."),
        "GetBookmarkPos" => tr("Lit la position du signet."),
        "GetBookmarkType" => tr("Lit le type du signet."),
        "GetBytesPerLine" => tr("Renvoie le nombre d’octets affichés par ligne."),
        "GetClipboardBytes" => tr("Lit les octets du presse-papiers."),
        "GetClipboardIndex" => tr("Renvoie le numéro du presse-papiers actif."),
        "GetClipboardString" => tr("Lit le texte du presse-papiers."),
        "GetCurrentDate" | "GetCurrentDateTime" | "GetCurrentTime" => {
            tr("Formate la date ou l’heure actuelle.")
        }
        "GetCursorPos" => tr("Renvoie la position du curseur d’édition."),
        "GetDefaultDateFormat" | "GetDefaultDateTimeFormat" | "GetDefaultTimeFormat" => {
            tr("Lit le format de date ou d’heure par défaut.")
        }
        "GetDisplayFormat" => tr("Lit le format d’affichage des valeurs."),
        "GetEnv" => tr("Lit une variable d’environnement."),
        "GetFileAttributesUnix" | "GetFileAttributesWin" => {
            tr("Consulte les attributs du fichier sur la plateforme indiquée.")
        }
        "GetFileCharSet" => tr("Lit le jeu de caractères du document."),
        "GetFileInterface" => tr("Renvoie le nom de l’interface de fichier active."),
        "GetFileName" | "GetFileNameW" => tr("Renvoie le nom du fichier actif."),
        "GetFileNum" => tr("Renvoie le numéro du document actif."),
        "GetForeColor" => tr("Renvoie la couleur de texte courante."),
        "GetKeepFileTime" => {
            tr("Teste la conservation de la date de modification à l’enregistrement.")
        }
        "GetMouseWheelScrollSpeed" => tr("Lit la vitesse de défilement à la molette."),
        "GetNumArgs" => tr("Compte les arguments fournis."),
        "GetNumBookmarks" => tr("Compte les signets du document."),
        "GetReadOnly" => tr("Teste le mode lecture seule du document."),
        "GetScriptFileName" | "GetScriptFileNameW" => tr("Renvoie le chemin du script en cours."),
        "GetScriptName" | "GetScriptNameW" => tr("Renvoie le nom du script en cours."),
        "GetSelSize" => tr("Renvoie le nombre d’octets sélectionnés."),
        "GetSelStart" => tr("Renvoie l’adresse du premier octet sélectionné."),
        "GetStartingAddress" => tr("Lit l’adresse de départ du document."),
        "GetStyle" => tr("Renvoie le style courant."),
        "GetStyleBackColor" | "HighlightGetStyleBackColor" => {
            tr("Lit la couleur de fond du style.")
        }
        "GetStyleForeColor" | "HighlightGetStyleForeColor" => {
            tr("Lit la couleur du texte du style.")
        }
        "GetTempDirectory" => tr("Renvoie le chemin du dossier temporaire."),
        "GetTempFileName" => tr("Obtient un nom de fichier temporaire."),
        "GetTemplateFileName" | "GetTemplateFileNameW" => {
            tr("Renvoie le chemin du modèle en cours.")
        }
        "GetTemplateName" | "GetTemplateNameW" => tr("Renvoie le nom du modèle en cours."),
        "GetUnoptimizedArraysCollapsible" => {
            tr("Indique si les tableaux non optimisés peuvent se replier.")
        }
        "GetWorkingDirectory" | "GetWorkingDirectoryW" => {
            tr("Renvoie le dossier de travail courant.")
        }
        "HighlightAllowInstanceSharing" => {
            tr("Règle le partage d’instances du moteur de coloration.")
        }
        "HighlightApplyColor" => tr("Applique des couleurs de texte et de fond à une plage."),
        "HighlightApplyStyle" => tr("Applique un style de coloration à une plage."),
        "HighlightBuildKeywordList" => tr("Construit une liste de mots-clés pour la coloration."),
        "HighlightBytesRealtime" => tr("Point d’entrée de la coloration des octets à l’écran."),
        "HighlightCheckCommentRule" => tr("Applique une règle de coloration de commentaire."),
        "HighlightCheckKeywordRule" => tr("Applique une règle de coloration de mots-clés."),
        "HighlightCheckMultiLineRule" => {
            tr("Vérifie une règle qui peut s’étendre sur plusieurs lignes.")
        }
        "HighlightCheckSingleLineRule" => tr("Vérifie une règle limitée à une ligne."),
        "HighlightCheckTagRule" | "HighlightCheckTagTokenRule" => {
            tr("Vérifie une règle de coloration de balises.")
        }
        "HighlightColorPattern" => tr("Répète un motif de couleurs sur une plage."),
        "HighlightFindString" => tr("Cherche le texte à colorer et mesure la correspondance."),
        "HighlightFindStyle" => tr("Recherche un style de coloration par son nom."),
        "HighlightGetNextToken" => tr("Repère le prochain élément lexical."),
        "HighlightLineRealtime" => tr("Point d’entrée de la coloration d’une ligne à l’écran."),
        "HighlightMatchKeyword" | "HighlightMatchString" => {
            tr("Teste la présence du motif de coloration à une position.")
        }
        "InputDirectory" => tr("Affiche un sélecteur de dossier."),
        "InputFloat" | "InputNumber" => tr("Demande la saisie d’un nombre."),
        "InputOpenFileName" | "InputOpenFileNames" => {
            tr("Affiche une boîte de choix de fichiers à ouvrir.")
        }
        "InputRadioButtonBox" => tr("Demande un choix parmi plusieurs options exclusives."),
        "InputSaveFileName" => tr("Demande un chemin d’enregistrement."),
        "InputString" | "InputWString" => tr("Demande la saisie d’un texte."),
        "InsertFile" => tr("Insère le contenu d’un fichier dans le document."),
        "IsEditorFocused" => tr("Teste si l’éditeur a le focus."),
        "IsModified" => tr("Détecte les modifications non enregistrées."),
        "IsNoUIMode" => tr("Teste le mode d’exécution sans interface."),
        "IsUndoEnabled" => tr("Indique si l’annulation est active."),
        "MessageBox" => tr("Affiche un message et renvoie le choix effectué."),
        "OffsetClear" => tr("Réinitialise la plage d’adressage locale."),
        "OffsetGetLimitSize" => tr("Lit la taille limite de la plage locale."),
        "OffsetGetStart" => tr("Lit l’origine de la plage locale."),
        "OffsetSetLimitSize" => tr("Limite la taille de la plage locale."),
        "OffsetSetStart" => tr("Définit l’origine de la plage locale."),
        "OutputPaneClear" => tr("Efface le panneau de sortie."),
        "OutputPaneCopy" => tr("Copie le contenu du panneau de sortie."),
        "OutputPaneSave" => tr("Enregistre le contenu du panneau de sortie."),
        "Printf" => tr("Affiche le texte formaté dans le panneau de sortie."),
        "ProcessGetHeapLocalAddress" | "ProcessGetHeapStartAddress" => {
            tr("Renvoie l’adresse de début du segment mémoire.")
        }
        "ProcessGetHeapModule" => tr("Renvoie le module associé au segment mémoire."),
        "ProcessGetHeapSize" => tr("Renvoie la taille du segment mémoire."),
        "ProcessGetNumHeaps" => tr("Compte les segments mémoire."),
        "ProcessHeapToLocalAddress" | "ProcessLocalToHeapAddress" => {
            tr("Convertit une adresse entre le segment et le document.")
        }
        "ProjectClose" => tr("Ferme le projet actif."),
        "ProjectOpen" => tr("Ouvre le projet indiqué."),
        "RemoveBookmark" => tr("Supprime un signet par son indice."),
        "RenameFile" => tr("Renomme un fichier."),
        "RequiresFile" => tr("Vérifie que le document satisfait les conditions du modèle."),
        "RequiresVersion" => tr("Vérifie la version requise de l’éditeur."),
        "RunTemplate" => tr("Exécute le modèle désigné."),
        "SetBackColor" => tr("Change la couleur de fond courante."),
        "SetBytesPerLine" => tr("Choisit le nombre d’octets affichés par ligne."),
        "SetClipboardIndex" => tr("Sélectionne le presse-papiers actif."),
        "SetColor" => tr("Change les couleurs de texte et de fond."),
        "SetCursorPos" => tr("Déplace le curseur d’édition."),
        "SetDisplayFormat" => tr("Choisit le format d’affichage des valeurs."),
        "SetEnv" => tr("Modifie une variable d’environnement."),
        "SetFileAttributesUnix" | "SetFileAttributesWin" => {
            tr("Modifie les attributs du fichier sur la plateforme indiquée.")
        }
        "SetFileCharSet" => tr("Choisit le jeu de caractères du document."),
        "SetFileInterface" => tr("Change l’interface associée au fichier."),
        "SetForeColor" => tr("Change la couleur courante du texte."),
        "SetKeepFileTime" => tr("Règle la conservation de la date de modification."),
        "SetMouseWheelScrollSpeed" => tr("Règle le défilement à la molette."),
        "SetReadOnly" => tr("Active ou désactive le mode lecture seule."),
        "SetSelection" => tr("Sélectionne une plage d’octets dans l’éditeur."),
        "SetStartingAddress" => tr("Change l’adresse de départ du document."),
        "SetStyle" => tr("Choisit le style des prochains champs."),
        "SetUnoptimizedArraysCollapsible" => tr("Règle le repli des tableaux non optimisés."),
        "SetWorkingDirectory" | "SetWorkingDirectoryW" => {
            tr("Change le dossier de travail courant.")
        }
        "Sleep" => tr("Suspend l’exécution pendant la durée indiquée."),
        "StatusMessage" => tr("Affiche un message dans la barre d’état."),
        "Terminate" => tr("Demande l’arrêt de l’application."),
        "ThemeAutoScaleColors" => tr("Adapte les couleurs au thème."),
        "ThemeIsDark" => tr("Détecte le thème sombre."),
        "Warning" => tr("Signale un avertissement avec un texte formaté."),
        _ => "",
    }
}
