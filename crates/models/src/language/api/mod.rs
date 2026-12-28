//! Offline index of the 010 Editor 17 API. The index never triggers execution.
mod restrictions;
pub use restrictions::restriction;
mod usage;
use hexaforge_core::language::tr;
use std::sync::LazyLock;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    Interface,
    Io,
    Math,
    Strings,
    Tools,
}
impl Group {
    pub const ALL: [Self; 5] = [
        Self::Interface,
        Self::Io,
        Self::Math,
        Self::Strings,
        Self::Tools,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Interface => "Interface",
            Self::Io => tr("Entrées et sorties"),
            Self::Math => tr("Mathématiques"),
            Self::Strings => tr("Chaînes"),
            Self::Tools => "Outils",
        }
    }
}

pub struct Entry {
    pub name: &'static str,
    pub group: Group,
    declarations: &'static str,
}

pub static FUNCTIONS: LazyLock<Vec<Entry>> = LazyLock::new(|| {
    include_str!("signatures.tsv")
        .lines()
        .map(|line| {
            let mut parts = line.splitn(3, '\t');
            let name = parts.next().unwrap();
            let group = match parts.next().unwrap() {
                "Interface" => Group::Interface,
                "IO" => Group::Io,
                "Math" => Group::Math,
                "String" => Group::Strings,
                "Tools" => Group::Tools,
                _ => unreachable!("Unknown 010 API group"),
            };
            Entry {
                name,
                group,
                declarations: parts.next().unwrap(),
            }
        })
        .collect()
});

pub fn find(name: &str) -> Option<&'static Entry> {
    FUNCTIONS.iter().find(|f| f.name == name)
}

pub(super) fn calendar_output(name: &str) -> bool {
    matches!(
        name,
        "DosDateToString"
            | "DosTimeToString"
            | "TimeTToString"
            | "Time64TToString"
            | "FileTimeToString"
            | "OleTimeToString"
            | "GetCurrentDate"
            | "GetCurrentTime"
            | "GetCurrentDateTime"
            | "GetDefaultDateFormat"
            | "GetDefaultTimeFormat"
            | "GetDefaultDateTimeFormat"
    )
}
pub(super) fn calendar_input(name: &str) -> bool {
    matches!(
        name,
        "StringToDosDate"
            | "StringToDosTime"
            | "StringToTimeT"
            | "StringToTime64T"
            | "StringToFileTime"
            | "StringToOleTime"
    )
}
pub(super) fn editor_text(name: &str) -> bool {
    matches!(
        name,
        "GetArg"
            | "ProcessGetHeapModule"
            | "GetClipboardString"
            | "GetArgW"
            | "GetBookmarkName"
            | "GetBookmarkType"
            | "GetFileName"
            | "GetFileInterface"
            | "GetEnv"
            | "GetWorkingDirectory"
            | "GetWorkingDirectoryW"
            | "GetTempDirectory"
            | "GetTempFileName"
            | "GetFileNameW"
            | "GetScriptName"
            | "GetScriptNameW"
            | "GetScriptFileName"
            | "GetScriptFileNameW"
            | "GetTemplateFileName"
            | "GetTemplateFileNameW"
            | "GetTemplateName"
            | "GetTemplateNameW"
    )
}
pub(super) fn checksum(name: &str) -> bool {
    matches!(
        name,
        "Checksum"
            | "ChecksumAlgArrayBytes"
            | "ChecksumAlgArrayStr"
            | "ChecksumAlgBytes"
            | "ChecksumAlgStr"
    )
}
pub(super) fn clipboard(name: &str) -> bool {
    matches!(
        name,
        "ClearClipboard"
            | "CopyBytesToClipboard"
            | "CopyStringToClipboard"
            | "CopyToClipboard"
            | "GetClipboardBytes"
            | "GetClipboardIndex"
            | "SetClipboardIndex"
            | "OutputPaneCopy"
    )
}
pub(super) fn editor_control(name: &str) -> bool {
    matches!(
        name,
        "AddBookmark"
            | "RemoveBookmark"
            | "SetCursorPos"
            | "SetSelection"
            | "SetBytesPerLine"
            | "SetStartingAddress"
            | "SetReadOnly"
            | "FindOpenFile"
            | "FindOpenFileW"
            | "SetFileInterface"
            | "SetFileCharSet"
    )
}
pub(super) fn editor_number(name: &str) -> bool {
    matches!(
        name,
        "AddressFileToLocal"
            | "AddressLocalToFile"
            | "Assert"
            | "FileCount"
            | "GetBookmarkArraySize"
            | "GetBookmarkBackColor"
            | "GetBookmarkForeColor"
            | "GetBookmarkMoveWithCursor"
            | "GetBookmarkPos"
            | "GetBytesPerLine"
            | "GetCursorPos"
            | "GetFileNum"
            | "GetFileCharSet"
            | "GetFileAttributesUnix"
            | "GetFileAttributesWin"
            | "IsDrive"
            | "IsLogicalDrive"
            | "IsPhysicalDrive"
            | "IsProcess"
            | "ProcessGetHeapLocalAddress"
            | "ProcessGetHeapSize"
            | "ProcessGetHeapStartAddress"
            | "ProcessGetNumHeaps"
            | "ProcessHeapToLocalAddress"
            | "ProcessLocalToHeapAddress"
            | "RequiresFile"
            | "RequiresVersion"
            | "OffsetGetStart"
            | "OffsetGetLimitSize"
            | "SetEnv"
            | "DirectoryExists"
            | "FileExists"
            | "SetWorkingDirectory"
            | "SetWorkingDirectoryW"
            | "MakeDir"
            | "RenameFile"
            | "DeleteFile"
            | "GetNumArgs"
            | "GetNumBookmarks"
            | "GetReadOnly"
            | "GetSectorSize"
            | "GetSelSize"
            | "GetSelStart"
            | "GetStartingAddress"
            | "IsModified"
            | "IsNoUIMode"
            | "OutputPaneClear"
            | "FPrintf"
            | "Printf"
            | "StatusMessage"
            | "Warning"
    )
}
pub(super) fn display_function(name: &str) -> bool {
    matches!(
        name,
        "DisplayFormatBinary"
            | "DisplayFormatDecimal"
            | "DisplayFormatDecimalHex"
            | "DisplayFormatHex"
            | "DisplayFormatOctal"
            | "GetDisplayFormat"
            | "SetDisplayFormat"
            | "GetBackColor"
            | "GetForeColor"
            | "GetStyle"
            | "GetStyleBackColor"
            | "GetStyleForeColor"
            | "SetBackColor"
            | "SetColor"
            | "SetForeColor"
            | "SetStyle"
            | "ThemeIsDark"
            | "ThemeAutoScaleColors"
    )
}

pub(super) fn returns_text(name: &str) -> bool {
    matches!(
        name,
        "SubStr"
            | "EnumFlagsToString"
            | "ConvertString"
            | "EnumToString"
            | "WSubStr"
            | "StrDel"
            | "WStrDel"
            | "FileNameGetBase"
            | "FileNameGetBaseW"
            | "FileNameGetPath"
            | "FileNameGetPathW"
            | "FileNameGetExtension"
            | "FileNameGetExtensionW"
            | "FileNameSetExtension"
            | "FileNameSetExtensionW"
            | "IntToBinaryStr"
            | "WStringToUTF8"
            | "StringToUTF8"
    )
}
pub(super) fn examines_text(name: &str) -> bool {
    matches!(
        name,
        "BinaryStrToInt"
            | "EnumStringToFlags"
            | "StringToGUID"
            | "SScanf"
            | "ConvertASCIIToEBCDIC"
            | "ConvertEBCDICToASCII"
            | "ConvertASCIIToUNICODE"
            | "ConvertASCIIToUNICODEW"
            | "ConvertUNICODEToASCII"
            | "ConvertUNICODEToASCIIW"
            | "Strcmp"
            | "Stricmp"
            | "Strncmp"
            | "Strnicmp"
            | "Strstr"
            | "Strchr"
            | "WStrcmp"
            | "WStricmp"
            | "WStrncmp"
            | "WStrnicmp"
            | "WStrstr"
            | "WStrchr"
            | "Memcmp"
            | "WMemcmp"
            | "ToLower"
            | "ToLowerW"
            | "ToUpper"
            | "ToUpperW"
            | "IsCharAlpha"
            | "IsCharAlphaW"
            | "IsCharAlphaNum"
            | "IsCharAlphaNumW"
            | "IsCharNum"
            | "IsCharNumW"
            | "IsCharPunct"
            | "IsCharPunctW"
            | "IsCharSymbol"
            | "IsCharSymbolW"
            | "IsCharWhitespace"
            | "IsCharWhitespaceW"
            | "RegExMatch"
            | "RegExMatchW"
            | "RegExSearch"
            | "RegExSearchW"
    )
}
pub(super) fn writes_buffer(name: &str) -> bool {
    matches!(
        name,
        "Strcat"
            | "WStrcat"
            | "Strcpy"
            | "WStrcpy"
            | "Strncpy"
            | "WStrncpy"
            | "Memcpy"
            | "WMemcpy"
            | "Memset"
            | "WMemset"
            | "SPrintf"
            | "ReadBytes"
            | "ConvertDataToBytes"
            | "TextReadLine"
            | "TextReadLineW"
    )
}
pub(super) fn text_query(name: &str) -> bool {
    matches!(
        name,
        "TextAddressToColumn"
            | "TextAddressToLine"
            | "TextColumnToAddress"
            | "TextGetLineSize"
            | "TextGetNumLines"
            | "TextLineToAddress"
    )
}

pub(super) fn real_function(name: &str) -> bool {
    matches!(
        name,
        "Abs"
            | "Ceil"
            | "Cos"
            | "Exp"
            | "Floor"
            | "Log"
            | "Log10"
            | "Max"
            | "Min"
            | "Pow"
            | "Sin"
            | "Sqrt"
            | "Tan"
            | "Atof"
            | "ReadDouble"
            | "ReadFloat"
            | "ReadHFloat"
            | "ConvertBytesToHFloat"
            | "ConvertBytesToFloat"
            | "ConvertBytesToDouble"
    )
}

// Keep function_exists cheap even inside a template loop. Atoi64 is an
// additional spelling accepted by our evaluator, outside the 010 index.
pub fn supported(name: &str) -> bool {
    editor_number(name)
        || checksum(name)
        || clipboard(name)
        || editor_control(name)
        || display_function(name)
        || calendar_output(name)
        || calendar_input(name)
        || text_query(name)
        || real_function(name)
        || matches!(name, "SRand" | "Random" | "SwapBytes")
        || editor_text(name)
        || returns_text(name)
        || examines_text(name)
        || writes_buffer(name)
        || matches!(
            name,
            "FTell"
                | "Histogram"
                | "FindFirst"
                | "FindNext"
                | "FindAll"
                | "FindStrings"
                | "FindFiles"
                | "FileSize"
                | "FSeek"
                | "FSkip"
                | "IsBigEndian"
                | "IsLittleEndian"
                | "IsBitfieldPaddingEnabled"
                | "IsBitfieldLeftToRight"
                | "BitfieldGetCurrentShift"
                | "ReadQuad"
                | "ReadUQuad"
                | "ReadString"
                | "ReadWString"
                | "ReadLine"
                | "ReadWLine"
                | "ReadStringLength"
                | "ReadWStringLength"
                | "DisasmGetMode"
                | "DisasmOpSizeFromFile"
                | "DisasmOpStringFromFile"
                | "FEof"
                | "ReadByte"
                | "ReadUByte"
                | "ReadShort"
                | "ReadUShort"
                | "ReadInt"
                | "ReadUInt"
                | "ReadInt64"
                | "ReadUInt64"
                | "Str"
                | "Atoi"
                | "Atoi64"
                | "DisasmSetMode"
                | "DisasmNumOps"
                | "DisasmOpString"
                | "GUIDToString"
                | "Strlen"
                | "WStrlen"
                | "StringToWString"
                | "WStringToString"
                | "BigEndian"
                | "LittleEndian"
                | "BitfieldLeftToRight"
                | "BitfieldRightToLeft"
                | "BitfieldDisablePadding"
                | "BitfieldEnablePadding"
                | "BitfieldSetAutoCheckBox"
                | "BitfieldGetAutoCheckBox"
        )
}
pub fn script_profile(name: &str) -> Option<&'static str> {
    Some(match name {
        "ReplaceAll" => tr(
            "Remplace dans l’aperçu du script. Entrée et résultat limités à 64 Kio. Le remplacement est littéral et le remplissage par zéros est facultatif.",
        ),
        "HexOperation" => tr(
            "Opérations HEXOP_* sur 64 Kio au plus dans l’aperçu du script. Le type de l’opérande fixe la largeur et le signe.",
        ),
        "SortLines" | "SortRecords" => tr(
            "Tri stable de 64 Kio au plus dans la plage du script. Les lignes suivent l’encodage de la vue texte et les clés numériques l’ordre des octets courant.",
        ),
        "CutToClipboard" | "PasteFromClipboard" => tr(
            "Coupe ou colle dans l’aperçu du script avec le presse-papiers privé. Un changement de taille exige une cible redimensionnable.",
        ),
        "DisasmOpSizeFromBuffer" | "DisasmOpStringFromBuffer" => tr(
            "Extension HexaForge · tampon d’octets, décalage et adresse d’instruction facultatifs.",
        ),
        "RunTemplate" => tr(
            "Évalue uniquement le modèle .bt choisi dans la fenêtre du script. Le nom vide désigne le même modèle.",
        ),
        "Exit" => {
            tr("Termine le script, y compris depuis une fonction, et indique le code de sortie.")
        }
        "TextWriteLine" | "TextWriteLineW" => tr(
            "Vue texte uniquement. Le dernier argument vaut true pour remplacer la fin de ligne avec le texte, false pour la conserver.",
        ),
        "InsertBytes" | "DeleteBytes" => tr(
            "Insertion ou suppression dans la plage autorisée sur une cible redimensionnable, au plus 64 Kio par appel. Relancez RunTemplate après un changement de taille.",
        ),
        "WriteString" | "WriteWString" => tr(
            "Écriture jusqu’au premier zéro, sans le terminateur. La variante large utilise UTF-16 dans l’ordre courant.",
        ),
        "OverwriteBytes" | "WriteBytes" => tr(
            "Remplacement dans la plage du script, au plus 64 Kio par appel. Les zéros du tampon sont conservés.",
        ),
        "WriteByte" | "WriteUByte" | "WriteShort" | "WriteUShort" | "WriteInt" | "WriteUInt"
        | "WriteInt64" | "WriteUInt64" | "WriteQuad" | "WriteUQuad" | "WriteHFloat"
        | "WriteFloat" | "WriteDouble" => tr(
            "Adresse relative à la plage du script. L’écriture reste dans l’aperçu jusqu’à confirmation.",
        ),
        _ => return None,
    })
}

impl Entry {
    pub fn signatures(&self) -> impl Iterator<Item = &'static str> {
        self.declarations.split('\t')
    }

    pub fn description(&self) -> &'static str {
        usage::description(self.name)
    }

    pub fn profile(&self) -> Option<&'static str> {
        if !supported(self.name) {
            return None;
        }
        Some(match self.name {
            "FindFirst" | "FindNext" | "FindAll" => tr(
                "Plage locale de 4 Mio au plus. Recherche de texte, d’octets ou de nombres typés. Jokers et expressions régulières sur chaînes étroites. Une écriture invalide FindNext.",
            ),
            "FindStrings" => tr(
                "Chaînes ASCII ou UTF-16 selon l’ordre courant, alignées sur le début de la plage. Renvoie un TFindStringsResults local de 100 000 résultats au plus.",
            ),
            "Histogram" => tr(
                "Comptage des octets lisibles dans les 256 premières cases d’un tableau int64 local modifiable. Une taille nulle met les compteurs à zéro.",
            ),
            n if n.starts_with("Process") => tr(
                "Régions lisibles de la capture dans la plage analysée, indexées à partir de zéro. Une adresse ou un indice invalide donne −1, ou une chaîne large vide pour le module.",
            ),
            n if checksum(n) => tr(
                "Plage locale ou tableau d’octets. Constantes CHECKSUM_*, exclusions inclusives et paramètres CRC facultatifs. Résultat dans un tampon local ou une chaîne hexadécimale.",
            ),
            n if clipboard(n) || n == "GetClipboardString" => tr(
                "Dix emplacements privés par exécution, initialement vides. Aucun accès au presse-papiers du système. OutputPaneCopy remplit l’emplacement 0.",
            ),
            "FindOpenFile" | "FindOpenFileW" => tr(
                "Compare le chemin exact de la cible. Les chemins des autres onglets restent privés.",
            ),
            "SetReadOnly" => {
                tr("Verrou local à l’exécution. Une cible fournie en lecture seule reste protégée.")
            }
            n if editor_control(n) => tr(
                "La modification concerne uniquement la vue privée du modèle ou du script. Elle ne modifie ni l’onglet ni les préférences de l’application.",
            ),
            "GetEnv" | "SetEnv" => tr(
                "Variables privées du modèle. Seules les valeurs fournies à l’onglet sont accessibles et une modification disparaît à la fin de l’exécution.",
            ),
            "RequiresVersion" => tr(
                "Compare la version demandée à celle du catalogue de référence 010 Editor 17.0.3. Vérifiez séparément chaque fonction avec function_exists.",
            ),
            "RequiresFile" => tr(
                "Un script sans document cible s’arrête avec un diagnostic. Un onglet vide explicitement créé compte comme un document.",
            ),
            "GetFileAttributesUnix" | "GetFileAttributesWin" => tr(
                "Métadonnées enregistrées avec le document au lancement. FILEATTR_INVALID si le système ou les attributs ne correspondent pas.",
            ),
            "OffsetGetStart" | "OffsetGetLimitSize" => tr(
                "Début de la plage dans le fichier et longueur en octets. La limite vaut zéro si la plage va jusqu’à la fin du document.",
            ),
            "Assert" => {
                tr("Si le test échoue, l’analyse s’arrête avec le message et le numéro de ligne.")
            }
            "FPrintf" => tr(
                "Modèle manuel uniquement. Propose du texte UTF-8 dans un autre onglet de données, à son curseur. Une destination, 64 Kio et aucune sauvegarde sur disque.",
            ),
            "Printf" | "OutputPaneClear" => tr(
                "Sortie de l’exécution courante, limitée à 64 Kio. Les messages sont visibles après une analyse réussie.",
            ),
            "Warning" | "StatusMessage" => tr(
                "La console du modèle présente les avertissements et le dernier état à la fin de l’analyse.",
            ),
            "FindFiles" => tr(
                "Initialise une variable locale TFileList. Les masques * et ? filtrent les fichiers du dossier virtuel. Les sous-dossiers sont listés séparément.",
            ),
            "DirectoryExists"
            | "MakeDir"
            | "FileExists"
            | "GetWorkingDirectory"
            | "GetWorkingDirectoryW"
            | "SetWorkingDirectory"
            | "SetWorkingDirectoryW"
            | "GetTempDirectory"
            | "GetTempFileName"
            | "RenameFile"
            | "DeleteFile" => tr(
                "Dossier virtuel privé de cette exécution. Le mode lot peut fournir une liste de noms par --list-directory. Aucun changement sur le disque.",
            ),
            n if display_function(n) => tr(
                "Réglages propres aux champs du modèle courant. Les attributs explicites du champ ont priorité. Les couleurs utilisent la notation 0xBBGGRR.",
            ),
            n if calendar_input(n) => tr(
                "Date ou heure dans le format indiqué. Renvoie zéro si la variable locale a été remplie, -1 si la conversion échoue. Les horodatages stockés sont en UTC.",
            ),
            n if calendar_output(n) => tr(
                "Horloge locale pour GetCurrent, UTC pour les horodatages enregistrés. Les formats par défaut sont MM/dd/yyyy et hh:mm:ss. Les noms de jours et de mois sont en anglais.",
            ),
            "SScanf" => tr(
                "Variables locales modifiables sans &. Entiers, réels, caractères, mots et ensembles %[…]. Renvoie le nombre de valeurs affectées avant la première différence.",
            ),
            "EnumFlagsToString" | "EnumStringToFlags" => tr(
                "Les drapeaux sont séparés par |. Les bits sans nom restent en hexadécimal. Les noms inconnus sont signalés.",
            ),
            "StringToGUID" | "GUIDToString" => tr(
                "GUID entre accolades. La lecture accepte aussi un champ du document. La destination doit être un GUID local ou un tableau local de seize octets.",
            ),
            "ConvertString" => tr(
                "Jeux de caractères de la vue texte, nommés par CHARSET_*. Utilisez StringToWString pour UTF-16. Johab et les jeux personnalisés sont indisponibles.",
            ),
            "ConvertASCIIToUNICODE"
            | "ConvertASCIIToUNICODEW"
            | "ConvertUNICODEToASCII"
            | "ConvertUNICODEToASCIIW" => tr(
                "Longueur en caractères, zéros compris. Tableau de destination local. W utilise des mots de seize bits, les autres variantes des octets en petit-boutiste par défaut.",
            ),
            "GetFileCharSet" | "GetFileInterface" => tr(
                "Vue et jeu de caractères au lancement du modèle. En mode hexadécimal, les résultats sont Hex et CHARSET_ASCII.",
            ),
            n if editor_text(n) || editor_number(n) => tr(
                "Valeur figée au lancement du modèle. Les positions sont relatives à la plage analysée.",
            ),
            n if text_query(n) => tr(
                "Vue texte de la plage analysée. Les lignes et les colonnes commencent à zéro. Une position invalide ou la vue hexadécimale donne -1.",
            ),
            "TextReadLine" | "TextReadLineW" => tr(
                "Tampon local. Limite en octets ou unités UTF-16 pour W. Les fins de ligne sont incluses par défaut.",
            ),
            "ConvertDataToBytes" => tr(
                "Valeur numérique simple et tableau local d’octets. La largeur suit le type et l’ordre des octets suit BigEndian ou LittleEndian.",
            ),
            "ConvertBytesToDouble" | "ConvertBytesToFloat" | "ConvertBytesToHFloat" => tr(
                "Lit 8, 4 ou 2 octets du tampon dans l’ordre courant. Le résultat doit être fini.",
            ),
            n if writes_buffer(n) => tr(
                "Destination locale modifiable uniquement. Le modèle ne peut pas écrire dans les octets du document.",
            ),
            "WMemcmp" => tr(
                "Le moteur renvoie un entier de comparaison, comme Memcmp. Le prototype 010 indique void.",
            ),
            n if n.starts_with("IsChar")
                || n.starts_with("ToLower")
                || n.starts_with("ToUpper") =>
            {
                tr(
                    "ASCII sur un octet ou un caractère représentable sur une unité UTF-16 pour le suffixe W.",
                )
            }
            "RegExMatch" | "RegExMatchW" | "RegExSearch" | "RegExSearchW" => tr(
                "Syntaxe du moteur regex de Rust. Les positions comptent les octets ou les unités UTF-16.",
            ),
            "StringToUTF8" | "WStringToUTF8" => {
                tr("Un seul argument. Les chaînes étroites du modèle sont en UTF-8.")
            }
            "IntToBinaryStr" => {
                tr("Un à huit groupes de huit bits. Les groupes sont séparés par défaut.")
            }
            "FSkip" => tr(
                "Instruction au niveau principal. Un déplacement hors de la plage interrompt le modèle.",
            ),
            "FSeek" => tr(
                "Instruction au niveau principal. Adresse relative au début de la plage analysée.",
            ),
            "BigEndian" | "LittleEndian" => tr("Instruction dans le modèle ou dans une structure."),
            "StringToWString" | "WStringToString" => {
                tr("Un argument. Conversion entre UTF-8 et UTF-16.")
            }
            "Str" => tr(
                "Entiers, réels (%f, %e, %E), caractères et chaînes. La limite du modèle s’applique, avec un maximum de 64 Kio.",
            ),
            "Atoi" => tr("Entier décimal. Une chaîne invalide interrompt le modèle."),
            "Random" => tr(
                "Entier de zéro inclus au maximum exclu. La borne doit être strictement positive.",
            ),
            "SRand" => tr("Répète une suite de tirages au sein de cette version d’HexaForge."),
            "SwapBytes" => tr(
                "Inverse les octets selon la largeur de la variable ou du type indiqué par une conversion.",
            ),
            "Atof" => tr("Nombre réel décimal, zéro si la chaîne ne représente pas un nombre."),
            n if real_function(n) && !n.starts_with("Read") => tr(
                "Calcul en double précision. Un résultat non fini produit une erreur à la ligne de l’appel.",
            ),
            "DisasmSetMode" => tr("Modes x86 16, 32 et 64 bits, ARM, Thumb et AArch64."),
            "ReadStringLength" | "ReadWStringLength" => tr(
                "Compte aussi le terminateur si présent. La lecture respecte la limite de taille des chaînes.",
            ),
            "ReadLine" | "ReadWLine" | "ReadString" | "ReadWString" => tr(
                "Adresse relative à la plage. La limite de taille des chaînes s’applique aussi sans longueur explicite.",
            ),
            "DisasmOpSizeFromFile" | "DisasmOpStringFromFile" => tr(
                "Requiert DisasmSetMode. Une instruction invalide donne zéro ou une chaîne vide.",
            ),
            n if n.starts_with("Read") => tr(
                "Adresse relative à la plage, par défaut FTell(). La lecture conserve la position.",
            ),
            _ => tr("Disponible dans les Binary Templates d’HexaForge."),
        })
    }

    /// Build a call for the selected overload. Omit optional and variadic
    /// arguments, keeping the names of the mandatory ones as placeholders.
    pub fn call(&self, overload: usize) -> Option<String> {
        let signature = self.signatures().nth(overload)?;
        let (_, args) = signature.split_once('(')?;
        let args = args.strip_suffix(')')?.split("[,").next()?;
        let names = args
            .split(',')
            .map(str::trim)
            .take_while(|a| !a.is_empty() && *a != "..." && !a.contains('='))
            .filter_map(|a| a.split_whitespace().next_back())
            .map(|s| s.trim_start_matches(['&', '*']).split('[').next().unwrap())
            .collect::<Vec<_>>();
        let end = if (signature.starts_with("void ")
            || signature.starts_with("virtual void ")
            || matches!(self.name, "FSeek" | "FSkip"))
            && self.name != "WMemcmp"
        {
            ";"
        } else {
            ""
        };
        Some(format!("{}({}){end}", self.name, names.join(", ")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::{Language, Request, evaluate};
    use hexaforge_core::Snapshot;
    #[test]
    fn index_is_sorted_complete_and_callable() {
        assert_eq!(FUNCTIONS.len(), 392);
        assert!(
            FUNCTIONS
                .windows(2)
                .all(|p| p[0].name.to_ascii_lowercase() < p[1].name.to_ascii_lowercase())
        );
        assert_eq!(
            Group::ALL.map(|g| FUNCTIONS.iter().filter(|e| e.group == g).count()),
            [175, 81, 16, 87, 33]
        );
        let mut signatures = 0;
        for e in FUNCTIONS.iter() {
            assert!(!e.description().is_empty(), "{}", e.name);
            for (i, s) in e.signatures().enumerate() {
                signatures += 1;
                assert!(s.contains(&format!(" {}(", e.name)), "{s}");
                let call = e.call(i).unwrap();
                assert!(
                    call.chars()
                        .all(|c| c.is_ascii_alphanumeric() || "_, ();".contains(c)),
                    "{call}"
                );
            }
        }
        assert_eq!(signatures, 396);
        for (f, i, want) in [
            ("ReadUByte", 0, "ReadUByte()"),
            ("Printf", 0, "Printf(format)"),
            ("FSeek", 0, "FSeek(pos);"),
            ("Exec", 1, "Exec(program, arguments, wait, errorCode)"),
            ("FileSave", 2, "FileSave(filename)"),
            ("BigEndian", 0, "BigEndian();"),
            ("Str", 0, "Str(format)"),
        ] {
            assert_eq!(find(f).unwrap().call(i).as_deref(), Some(want));
        }
    }
    #[test]
    fn strings_and_math_are_callables_and_script_only_entries_are_distinct() {
        for entry in FUNCTIONS.iter() {
            if matches!(entry.group, Group::Strings | Group::Math) {
                assert!(entry.profile().is_some(), "{}", entry.name);
            }
            if script_profile(entry.name).is_some() {
                assert!(entry.profile().is_none(), "{}", entry.name);
            }
        }
    }

    #[test]
    fn all_catalogue_statuses_match_function_exists() {
        use crate::language::{include, script};
        for batch in FUNCTIONS.chunks(50) {
            let mut code = String::new();
            for (i, e) in batch.iter().enumerate() {
                code.push_str(&format!("local int f{i}=function_exists({});\n", e.name));
            }
            let script = include::prepare_script(&code, &include::Sources::new()).unwrap();
            let output = script::run(
                script::Input {
                    filename: "index.1sc",
                    script: &script,
                    template: None,
                    run_before: false,
                },
                &Snapshot::bytes(vec![0]),
                Request::new(Language::Template, 0..1),
                &mut |_, _| true,
            )
            .unwrap();
            assert!(output.changes.is_empty());
            code.push_str("ubyte v;");
            let report = evaluate(
                &code,
                &Snapshot::bytes(vec![0]),
                Request::new(Language::Template, 0..1),
                &mut |_, _| true,
            )
            .unwrap();
            for (i, e) in batch.iter().enumerate() {
                let key = format!("f{i}");
                let value = report
                    .variables
                    .locals
                    .iter()
                    .find(|v| v.path == key)
                    .unwrap();
                assert_eq!(value.value, i128::from(e.profile().is_some()), "{}", e.name);
                let value = output.locals.iter().find(|v| v.path == key).unwrap();
                assert_eq!(
                    value.value,
                    i128::from(e.profile().is_some() || script_profile(e.name).is_some()),
                    "{} in scripts",
                    e.name
                );
            }
        }
        for group in Group::ALL {
            let entries = FUNCTIONS.iter().filter(|e| e.group == group);
            let total = entries.clone().count();
            let count = entries
                .filter(|entry| entry.profile().is_some() || script_profile(entry.name).is_some())
                .count();
            eprintln!("{} · {count} / {total}", group.label());
            if matches!(group, Group::Io | Group::Math | Group::Strings) {
                assert_eq!(count, total);
            }
        }
    }
}
