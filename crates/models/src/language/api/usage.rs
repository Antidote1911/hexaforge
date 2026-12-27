//! Short French descriptions of the reference API. Execution support and
//! restrictions are reported separately by Entry::profile.
pub(super) fn description(name: &str) -> &'static str {
    match name {
        "BigEndian" => "Lit les octets de poids fort en premier.",
        "LittleEndian" => "Lit les octets de poids faible en premier.",
        "IsBigEndian" => "Indique si les octets de poids fort sont lus en premier.",
        "IsLittleEndian" => "Indique si les octets de poids faible sont lus en premier.",
        "BitfieldDisablePadding" => "Enchaîne les champs de bits sans alignement intermédiaire.",
        "BitfieldEnablePadding" => "Aligne les champs de bits sur leur unité de stockage.",
        "BitfieldGetAutoCheckBox" => "Indique si les bits individuels reçoivent une case à cocher.",
        "BitfieldSetAutoCheckBox" => {
            "Active ou désactive les cases à cocher automatiques sur un bit."
        }
        "BitfieldGetCurrentShift" => "Renvoie le décalage actif dans l’unité de stockage des bits.",
        "BitfieldLeftToRight" => "Parcourt les bits du poids fort vers le poids faible.",
        "BitfieldRightToLeft" => "Parcourt les bits du poids faible vers le poids fort.",
        "IsBitfieldLeftToRight" => "Teste le sens des champs de bits.",
        "IsBitfieldPaddingEnabled" => "Teste l’alignement des champs de bits.",
        "ConvertBytesToDouble" | "ConvertBytesToFloat" | "ConvertBytesToHFloat" => {
            "Interprète les octets du tableau comme un nombre flottant."
        }
        "ConvertDataToBytes" => "Décompose la valeur dans un tableau d’octets.",
        "DeleteBytes" => "Retire une plage d’octets du document.",
        "DirectoryExists" => "Vérifie l’existence du dossier indiqué.",
        "DisasmGetMode" => "Renvoie le mode actif du désassembleur.",
        "DisasmNumOps" => "Compte les instructions décodées dans le tableau Opcode.",
        "DisasmOpSizeFromFile" => "Mesure en octets l’instruction à l’adresse indiquée.",
        "DisasmOpString" => "Renvoie le texte de l’instruction décodée dans le champ Opcode.",
        "DisasmOpStringFromFile" => "Désassemble l’instruction à l’adresse indiquée.",
        "DisasmSetMode" => "Choisit l’architecture des prochains champs Opcode.",
        "FEof" => "Indique si la position a atteint la fin de la plage de lecture.",
        "FileSize" => "Renvoie la taille en octets de la plage analysée.",
        "FindFiles" => "Énumère les fichiers correspondant au masque.",
        "FPrintf" => "Écrit un texte formaté dans le fichier désigné.",
        "FSeek" => "Déplace la prochaine lecture à la position indiquée.",
        "FSkip" => "Décale la prochaine lecture d’un nombre signé d’octets.",
        "FTell" => "Renvoie la position relative de la prochaine lecture.",
        "InsertBytes" => "Insère des octets et décale la suite du document.",
        "MakeDir" => "Crée un dossier.",
        "OverwriteBytes" => "Remplace les octets sur place.",
        "ReadByte" => "Lit un entier signé sur 8 bits.",
        "ReadUByte" => "Lit un entier non signé sur 8 bits.",
        "ReadShort" => "Lit un entier signé sur 16 bits.",
        "ReadUShort" => "Lit un entier non signé sur 16 bits.",
        "ReadInt" => "Lit un entier signé sur 32 bits.",
        "ReadUInt" => "Lit un entier non signé sur 32 bits.",
        "ReadInt64" | "ReadQuad" => "Lit un entier signé sur 64 bits.",
        "ReadUInt64" | "ReadUQuad" => "Lit un entier non signé sur 64 bits.",
        "ReadFloat" | "ReadDouble" | "ReadHFloat" => {
            "Lit un nombre flottant à la position indiquée."
        }
        "ReadBytes" => "Copie les octets lus à cette adresse dans le tableau fourni.",
        "ReadLine" | "ReadWLine" => "Lit une ligne à partir d’une adresse en octets.",
        "ReadString" | "ReadWString" => {
            "Lit une chaîne jusqu’au terminateur ou à la longueur maximale."
        }
        "ReadStringLength" | "ReadWStringLength" => {
            "Mesure la chaîne qui commence à cette adresse."
        }
        "TextAddressToColumn" => "Trouve la colonne de texte à une adresse.",
        "TextAddressToLine" => "Trouve la ligne de texte à une adresse.",
        "TextColumnToAddress" => "Convertit une colonne de texte en adresse.",
        "TextGetLineSize" => "Mesure la longueur de la ligne demandée.",
        "TextGetNumLines" => "Compte les lignes du document.",
        "TextLineToAddress" => "Renvoie l’adresse de début d’une ligne.",
        "TextReadLine" | "TextReadLineW" => "Lit une ligne à partir de son numéro.",
        "TextWriteLine" | "TextWriteLineW" => "Écrit une ligne à partir de son numéro.",
        "WriteBytes" => "Écrit les octets du tableau à l’adresse indiquée.",
        "WriteString" | "WriteWString" => "Écrit la chaîne à l’adresse indiquée.",
        "WriteDouble" | "WriteFloat" | "WriteHFloat" => {
            "Écrit un nombre flottant à l’adresse indiquée."
        }
        "WriteByte" | "WriteInt" | "WriteInt64" | "WriteQuad" | "WriteShort" => {
            "Écrit un entier signé à l’adresse indiquée."
        }
        "WriteUByte" | "WriteUInt" | "WriteUInt64" | "WriteUQuad" | "WriteUShort" => {
            "Écrit un entier non signé à l’adresse indiquée."
        }
        "Abs" => "Calcule la valeur absolue.",
        "Ceil" => "Arrondit vers l’entier supérieur ou égal.",
        "Floor" => "Arrondit vers l’entier inférieur ou égal.",
        "Cos" => "Calcule le cosinus d’un angle en degrés.",
        "Sin" => "Calcule le sinus d’un angle en degrés.",
        "Tan" => "Calcule la tangente d’un angle en degrés.",
        "Exp" => "Calcule l’exponentielle.",
        "Log" => "Calcule le logarithme naturel.",
        "Log10" => "Calcule le logarithme en base dix.",
        "Max" => "Renvoie la plus grande des deux valeurs.",
        "Min" => "Renvoie la plus petite des deux valeurs.",
        "Pow" => "Élève la base à la puissance indiquée.",
        "Random" => "Produit une valeur pseudo-aléatoire.",
        "Sqrt" => "Calcule la racine carrée.",
        "SRand" => "Initialise le générateur pseudo-aléatoire avec une graine.",
        "SwapBytes" => "Inverse l’ordre des octets d’une valeur.",
        "Atof" => "Convertit une chaîne en nombre flottant.",
        "Atoi" => "Convertit une chaîne de chiffres en entier.",
        "BinaryStrToInt" => "Interprète une suite de chiffres binaires comme un entier.",
        "ConvertString" => "Convertit une chaîne d’un jeu de caractères vers un autre.",
        "DosDateToString" | "DosTimeToString" => "Formate une date ou une heure DOS.",
        "EnumFlagsToString" => "Formate les drapeaux actifs d’une énumération.",
        "EnumStringToFlags" => "Reconstitue un masque à partir des noms de drapeaux.",
        "EnumToString" => "Renvoie le nom d’une valeur énumérée.",
        "FileNameGetBase" | "FileNameGetBaseW" => {
            "Extrait le nom du fichier, avec ou sans extension."
        }
        "FileNameGetExtension" | "FileNameGetExtensionW" => {
            "Extrait l’extension d’un nom de fichier."
        }
        "FileNameGetPath" | "FileNameGetPathW" => "Extrait le chemin du dossier parent.",
        "FileNameSetExtension" | "FileNameSetExtensionW" => {
            "Renvoie un chemin avec une nouvelle extension."
        }
        "FileTimeToString" => "Formate un horodatage FILETIME.",
        "GUIDToString" => "Renvoie la représentation textuelle du champ GUID.",
        "IntToBinaryStr" => "Écrit un entier en base deux avec un groupement facultatif.",
        "IsCharAlpha" | "IsCharAlphaW" => "Teste si le caractère est une lettre.",
        "IsCharAlphaNum" | "IsCharAlphaNumW" => {
            "Teste si le caractère est une lettre ou un chiffre."
        }
        "IsCharNum" | "IsCharNumW" => "Teste si le caractère est un chiffre.",
        "IsCharPunct" | "IsCharPunctW" => "Teste les signes de ponctuation.",
        "IsCharSymbol" | "IsCharSymbolW" => "Teste si le caractère est un symbole.",
        "IsCharWhitespace" | "IsCharWhitespaceW" => {
            "Détecte un espace, une tabulation ou un saut de ligne."
        }
        "Memcmp" | "WMemcmp" => "Compare deux zones sur le nombre d’éléments demandé.",
        "Memcpy" | "WMemcpy" => "Copie les éléments d’une zone vers une autre.",
        "Memset" | "WMemset" => "Remplit une zone avec une valeur répétée.",
        "OleTimeToString" => "Formate un horodatage OLE.",
        "RegExMatch" | "RegExMatchW" => "Teste la correspondance avec une expression régulière.",
        "RegExSearch" | "RegExSearchW" => {
            "Recherche un motif d’expression régulière dans une chaîne."
        }
        "SPrintf" => "Écrit le texte formaté dans le tampon fourni.",
        "SScanf" => "Extrait des valeurs d’une chaîne selon un format.",
        "Str" => "Construit une chaîne à partir d’un format et de ses arguments.",
        "Strcat" | "WStrcat" => "Ajoute une chaîne à la fin de la destination.",
        "Strchr" | "WStrchr" => "Recherche la première occurrence d’un caractère.",
        "Strcmp" | "WStrcmp" => "Compare deux chaînes en tenant compte de la casse.",
        "Strcpy" | "WStrcpy" => "Copie une chaîne dans la destination.",
        "StrDel" | "WStrDel" => "Renvoie la chaîne privée du segment demandé.",
        "Stricmp" | "WStricmp" => "Compare deux chaînes sans tenir compte de la casse.",
        "StringToDosDate" | "StringToDosTime" => "Interprète une date ou une heure au format DOS.",
        "StringToFileTime" => "Convertit un horodatage textuel en FILETIME.",
        "StringToGUID" => "Convertit un identifiant textuel en GUID.",
        "StringToOleTime" => "Convertit un horodatage textuel en date OLE.",
        "StringToTime64T" | "StringToTimeT" => "Convertit une date en horodatage Unix.",
        "StringToUTF8" | "WStringToUTF8" => "Encode la chaîne en UTF-8.",
        "StringToWString" => "Convertit une chaîne en chaîne large.",
        "WStringToString" => "Convertit une chaîne large en chaîne d’octets.",
        "Strlen" => "Compte les octets avant le premier caractère nul.",
        "WStrlen" => "Compte les unités UTF-16 avant le premier caractère nul.",
        "Strncmp" | "WStrncmp" => "Compare deux préfixes de longueur limitée.",
        "Strncpy" | "WStrncpy" => "Copie une chaîne avec une limite de longueur.",
        "Strnicmp" | "WStrnicmp" => "Compare deux préfixes en ignorant la casse.",
        "Strstr" | "WStrstr" => "Cherche la première occurrence d’une sous-chaîne.",
        "SubStr" | "WSubStr" => "Extrait une portion de chaîne à partir d’un indice.",
        "Time64TToString" | "TimeTToString" => "Formate un horodatage Unix.",
        "ToLower" | "ToLowerW" => "Convertit en minuscules.",
        "ToUpper" | "ToUpperW" => "Convertit en majuscules.",
        other => interface_and_tools(other),
    }
}
fn interface_and_tools(name: &str) -> &'static str {
    match name {
        "Checksum" => "Calcule une somme de contrôle sur une plage.",
        "ChecksumAlgArrayBytes" | "ChecksumAlgArrayStr" => {
            "Calcule l’empreinte d’un tableau et remplit le tampon de résultat."
        }
        "ChecksumAlgBytes" | "ChecksumAlgStr" => {
            "Calcule l’empreinte d’une plage et remplit le tampon de résultat."
        }
        "Compare" => "Compare deux fichiers ou deux plages et renvoie les écarts.",
        "ConvertASCIIToEBCDIC" | "ConvertEBCDICToASCII" => {
            "Convertit les caractères entre ASCII et EBCDIC."
        }
        "ConvertASCIIToUNICODE" | "ConvertASCIIToUNICODEW" => {
            "Convertit un tableau ASCII en caractères Unicode."
        }
        "ConvertUNICODEToASCII" | "ConvertUNICODEToASCIIW" => {
            "Convertit des caractères Unicode en ASCII."
        }
        "ExportFile" => "Exporte une plage du document dans le format demandé.",
        "FindAll" => "Recense les occurrences du motif dans la plage demandée.",
        "FindFirst" => "Commence une recherche et renvoie la première occurrence.",
        "FindInFiles" => "Recherche un motif dans les fichiers retenus par le masque.",
        "FindNext" => "Poursuit la recherche précédente.",
        "FindStrings" => "Repère les chaînes de caractères dans les données.",
        "GetSectorSize" => "Renvoie la taille d’un secteur en octets.",
        "HexOperation" => "Applique une opération aux valeurs d’une plage.",
        "Histogram" => "Compte les occurrences des 256 valeurs d’octet.",
        "ImportFile" => "Lit un fichier dans le format d’import choisi.",
        "IsDrive" | "IsLogicalDrive" | "IsPhysicalDrive" => {
            "Teste le type de lecteur associé au document."
        }
        "IsProcess" => "Indique si le document représente un processus.",
        "OpenLogicalDrive" | "OpenPhysicalDrive" => {
            "Ouvre un lecteur du type demandé dans l’éditeur."
        }
        "OpenProcessById" | "OpenProcessByName" => "Ouvre un processus comme document.",
        "ReplaceAll" => "Remplace toutes les occurrences qui satisfont les critères.",
        "SortLines" => "Trie les lignes de texte.",
        "SortRecords" => "Trie des enregistrements de longueur fixe selon une clé.",
        "AddBookmark" => "Pose un signet nommé et typé à l’adresse indiquée.",
        "AddressFileToLocal" => "Convertit une adresse du fichier en position locale.",
        "AddressLocalToFile" => "Convertit une position locale en adresse du fichier.",
        "Assert" => {
            "Interrompt l’exécution si la condition est fausse et signale le message éventuel."
        }
        "Beautify" | "BeautifyString" => "Reformate un texte structuré.",
        "ClearClipboard" => "Vide le presse-papiers.",
        "CopyBytesToClipboard" => "Copie les octets du tableau dans le presse-papiers.",
        "CopyStringToClipboard" => "Copie une chaîne dans le presse-papiers.",
        "CopyToClipboard" => "Copie la sélection dans le presse-papiers.",
        "CutToClipboard" => "Coupe la sélection vers le presse-papiers.",
        "PasteFromClipboard" => "Colle le contenu du presse-papiers dans le document.",
        "DeleteFile" => "Supprime le fichier désigné.",
        "DisableUndo" => "Désactive l’enregistrement des opérations d’annulation.",
        "EnableUndo" => "Rétablit l’enregistrement des opérations d’annulation.",
        "DisplayFormatBinary" => "Affiche les valeurs en binaire.",
        "DisplayFormatDecimal" => "Affiche les valeurs en décimal.",
        "DisplayFormatDecimalHex" => "Affiche les valeurs en décimal et en hexadécimal.",
        "DisplayFormatHex" => "Affiche les valeurs en hexadécimal.",
        "DisplayFormatOctal" => "Affiche les valeurs en octal.",
        "Exec" => "Lance un programme externe avec les arguments indiqués.",
        "Exit" => "Termine l’exécution courante avec un code de retour.",
        "ExpandAll" => "Développe les nœuds du résultat du modèle.",
        "ExportCSV" | "ExportXML" => "Exporte les résultats du modèle dans un fichier.",
        "FileClose" => "Ferme le document actif.",
        "FileCount" => "Compte les documents ouverts.",
        "FileExists" => "Teste l’existence du fichier désigné.",
        "FileNew" => "Crée un document vide.",
        "FileOpen" => "Ouvre le fichier indiqué dans l’éditeur.",
        "FileSave" => "Enregistre le document actif, éventuellement sous un autre nom.",
        "FileSaveRange" => "Enregistre une plage dans le fichier indiqué.",
        "FileSelect" => "Active un document par son numéro.",
        "FindOpenFile" | "FindOpenFileW" => "Cherche un chemin parmi les documents ouverts.",
        "GetArg" | "GetArgW" => "Lit un argument par son indice.",
        "GetBackColor" => "Renvoie la couleur de fond courante.",
        "GetBookmarkArraySize" => "Lit le nombre d’éléments du signet.",
        "GetBookmarkBackColor" => "Lit la couleur de fond du signet.",
        "GetBookmarkForeColor" => "Lit la couleur du texte du signet.",
        "GetBookmarkMoveWithCursor" => "Indique si le signet suit le curseur.",
        "GetBookmarkName" => "Lit le nom du signet.",
        "GetBookmarkPos" => "Lit la position du signet.",
        "GetBookmarkType" => "Lit le type du signet.",
        "GetBytesPerLine" => "Renvoie le nombre d’octets affichés par ligne.",
        "GetClipboardBytes" => "Lit les octets du presse-papiers.",
        "GetClipboardIndex" => "Renvoie le numéro du presse-papiers actif.",
        "GetClipboardString" => "Lit le texte du presse-papiers.",
        "GetCurrentDate" | "GetCurrentDateTime" | "GetCurrentTime" => {
            "Formate la date ou l’heure actuelle."
        }
        "GetCursorPos" => "Renvoie la position du curseur d’édition.",
        "GetDefaultDateFormat" | "GetDefaultDateTimeFormat" | "GetDefaultTimeFormat" => {
            "Lit le format de date ou d’heure par défaut."
        }
        "GetDisplayFormat" => "Lit le format d’affichage des valeurs.",
        "GetEnv" => "Lit une variable d’environnement.",
        "GetFileAttributesUnix" | "GetFileAttributesWin" => {
            "Consulte les attributs du fichier sur la plateforme indiquée."
        }
        "GetFileCharSet" => "Lit le jeu de caractères du document.",
        "GetFileInterface" => "Renvoie le nom de l’interface de fichier active.",
        "GetFileName" | "GetFileNameW" => "Renvoie le nom du fichier actif.",
        "GetFileNum" => "Renvoie le numéro du document actif.",
        "GetForeColor" => "Renvoie la couleur de texte courante.",
        "GetKeepFileTime" => "Teste la conservation de la date de modification à l’enregistrement.",
        "GetMouseWheelScrollSpeed" => "Lit la vitesse de défilement à la molette.",
        "GetNumArgs" => "Compte les arguments fournis.",
        "GetNumBookmarks" => "Compte les signets du document.",
        "GetReadOnly" => "Teste le mode lecture seule du document.",
        "GetScriptFileName" | "GetScriptFileNameW" => "Renvoie le chemin du script en cours.",
        "GetScriptName" | "GetScriptNameW" => "Renvoie le nom du script en cours.",
        "GetSelSize" => "Renvoie le nombre d’octets sélectionnés.",
        "GetSelStart" => "Renvoie l’adresse du premier octet sélectionné.",
        "GetStartingAddress" => "Lit l’adresse de départ du document.",
        "GetStyle" => "Renvoie le style courant.",
        "GetStyleBackColor" | "HighlightGetStyleBackColor" => "Lit la couleur de fond du style.",
        "GetStyleForeColor" | "HighlightGetStyleForeColor" => "Lit la couleur du texte du style.",
        "GetTempDirectory" => "Renvoie le chemin du dossier temporaire.",
        "GetTempFileName" => "Obtient un nom de fichier temporaire.",
        "GetTemplateFileName" | "GetTemplateFileNameW" => "Renvoie le chemin du modèle en cours.",
        "GetTemplateName" | "GetTemplateNameW" => "Renvoie le nom du modèle en cours.",
        "GetUnoptimizedArraysCollapsible" => {
            "Indique si les tableaux non optimisés peuvent se replier."
        }
        "GetWorkingDirectory" | "GetWorkingDirectoryW" => "Renvoie le dossier de travail courant.",
        "HighlightAllowInstanceSharing" => "Règle le partage d’instances du moteur de coloration.",
        "HighlightApplyColor" => "Applique des couleurs de texte et de fond à une plage.",
        "HighlightApplyStyle" => "Applique un style de coloration à une plage.",
        "HighlightBuildKeywordList" => "Construit une liste de mots-clés pour la coloration.",
        "HighlightBytesRealtime" => "Point d’entrée de la coloration des octets à l’écran.",
        "HighlightCheckCommentRule" => "Applique une règle de coloration de commentaire.",
        "HighlightCheckKeywordRule" => "Applique une règle de coloration de mots-clés.",
        "HighlightCheckMultiLineRule" => {
            "Vérifie une règle qui peut s’étendre sur plusieurs lignes."
        }
        "HighlightCheckSingleLineRule" => "Vérifie une règle limitée à une ligne.",
        "HighlightCheckTagRule" | "HighlightCheckTagTokenRule" => {
            "Vérifie une règle de coloration de balises."
        }
        "HighlightColorPattern" => "Répète un motif de couleurs sur une plage.",
        "HighlightFindString" => "Cherche le texte à colorer et mesure la correspondance.",
        "HighlightFindStyle" => "Recherche un style de coloration par son nom.",
        "HighlightGetNextToken" => "Repère le prochain élément lexical.",
        "HighlightLineRealtime" => "Point d’entrée de la coloration d’une ligne à l’écran.",
        "HighlightMatchKeyword" | "HighlightMatchString" => {
            "Teste la présence du motif de coloration à une position."
        }
        "InputDirectory" => "Affiche un sélecteur de dossier.",
        "InputFloat" | "InputNumber" => "Demande la saisie d’un nombre.",
        "InputOpenFileName" | "InputOpenFileNames" => {
            "Affiche une boîte de choix de fichiers à ouvrir."
        }
        "InputRadioButtonBox" => "Demande un choix parmi plusieurs options exclusives.",
        "InputSaveFileName" => "Demande un chemin d’enregistrement.",
        "InputString" | "InputWString" => "Demande la saisie d’un texte.",
        "InsertFile" => "Insère le contenu d’un fichier dans le document.",
        "IsEditorFocused" => "Teste si l’éditeur a le focus.",
        "IsModified" => "Détecte les modifications non enregistrées.",
        "IsNoUIMode" => "Teste le mode d’exécution sans interface.",
        "IsUndoEnabled" => "Indique si l’annulation est active.",
        "MessageBox" => "Affiche un message et renvoie le choix effectué.",
        "OffsetClear" => "Réinitialise la plage d’adressage locale.",
        "OffsetGetLimitSize" => "Lit la taille limite de la plage locale.",
        "OffsetGetStart" => "Lit l’origine de la plage locale.",
        "OffsetSetLimitSize" => "Limite la taille de la plage locale.",
        "OffsetSetStart" => "Définit l’origine de la plage locale.",
        "OutputPaneClear" => "Efface le panneau de sortie.",
        "OutputPaneCopy" => "Copie le contenu du panneau de sortie.",
        "OutputPaneSave" => "Enregistre le contenu du panneau de sortie.",
        "Printf" => "Affiche le texte formaté dans le panneau de sortie.",
        "ProcessGetHeapLocalAddress" | "ProcessGetHeapStartAddress" => {
            "Renvoie l’adresse de début du segment mémoire."
        }
        "ProcessGetHeapModule" => "Renvoie le module associé au segment mémoire.",
        "ProcessGetHeapSize" => "Renvoie la taille du segment mémoire.",
        "ProcessGetNumHeaps" => "Compte les segments mémoire.",
        "ProcessHeapToLocalAddress" | "ProcessLocalToHeapAddress" => {
            "Convertit une adresse entre le segment et le document."
        }
        "ProjectClose" => "Ferme le projet actif.",
        "ProjectOpen" => "Ouvre le projet indiqué.",
        "RemoveBookmark" => "Supprime un signet par son indice.",
        "RenameFile" => "Renomme un fichier.",
        "RequiresFile" => "Vérifie que le document satisfait les conditions du modèle.",
        "RequiresVersion" => "Vérifie la version requise de l’éditeur.",
        "RunTemplate" => "Exécute le modèle désigné.",
        "SetBackColor" => "Change la couleur de fond courante.",
        "SetBytesPerLine" => "Choisit le nombre d’octets affichés par ligne.",
        "SetClipboardIndex" => "Sélectionne le presse-papiers actif.",
        "SetColor" => "Change les couleurs de texte et de fond.",
        "SetCursorPos" => "Déplace le curseur d’édition.",
        "SetDisplayFormat" => "Choisit le format d’affichage des valeurs.",
        "SetEnv" => "Modifie une variable d’environnement.",
        "SetFileAttributesUnix" | "SetFileAttributesWin" => {
            "Modifie les attributs du fichier sur la plateforme indiquée."
        }
        "SetFileCharSet" => "Choisit le jeu de caractères du document.",
        "SetFileInterface" => "Change l’interface associée au fichier.",
        "SetForeColor" => "Change la couleur courante du texte.",
        "SetKeepFileTime" => "Règle la conservation de la date de modification.",
        "SetMouseWheelScrollSpeed" => "Règle le défilement à la molette.",
        "SetReadOnly" => "Active ou désactive le mode lecture seule.",
        "SetSelection" => "Sélectionne une plage d’octets dans l’éditeur.",
        "SetStartingAddress" => "Change l’adresse de départ du document.",
        "SetStyle" => "Choisit le style des prochains champs.",
        "SetUnoptimizedArraysCollapsible" => "Règle le repli des tableaux non optimisés.",
        "SetWorkingDirectory" | "SetWorkingDirectoryW" => "Change le dossier de travail courant.",
        "Sleep" => "Suspend l’exécution pendant la durée indiquée.",
        "StatusMessage" => "Affiche un message dans la barre d’état.",
        "Terminate" => "Demande l’arrêt de l’application.",
        "ThemeAutoScaleColors" => "Adapte les couleurs au thème.",
        "ThemeIsDark" => "Détecte le thème sombre.",
        "Warning" => "Signale un avertissement avec un texte formaté.",
        _ => "",
    }
}
