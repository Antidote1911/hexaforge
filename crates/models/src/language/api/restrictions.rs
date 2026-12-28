//! Shared by the function browser and evaluator. Explicit names ensure that a
//! newly indexed function cannot silently inherit another function's status.
use hexaforge_core::language::tr;
pub fn restriction(name: &str) -> Option<&'static str> {
    Some(match name {
        "Beautify" | "BeautifyString" => {
            tr("Le moteur 010 ne lance pas les outils de mise en forme de l’éditeur.")
        }
        "Compare" | "FindInFiles" => tr(
            "Le moteur 010 peut analyser les octets de sa cible. Il ne peut pas lire les autres fichiers du dossier.",
        ),
        "DisableUndo" | "EnableUndo" | "IsUndoEnabled" => tr(
            "L’historique appartient à l’onglet. Les modifications d’un script sont proposées en une seule opération annulable.",
        ),
        "Exec" | "Sleep" | "Terminate" => tr(
            "Cette commande de contrôle du système ou de l’application est exclue de l’exécution des modèles et scripts.",
        ),
        "ExpandAll" | "GetUnoptimizedArraysCollapsible" | "SetUnoptimizedArraysCollapsible" => {
            tr("L’ouverture des nœuds de l’arbre reste sous le contrôle de l’utilisateur.")
        }
        "ExportCSV" | "ExportFile" | "ExportXML" | "ImportFile" | "InsertFile"
        | "OutputPaneSave" => tr(
            "L’import et l’export vers le système de fichiers nécessitent une commande explicite hors du moteur 010.",
        ),
        "FileClose" | "FileNew" | "FileOpen" | "FileSave" | "FileSaveRange" | "FileSelect"
        | "ProjectClose" | "ProjectOpen" => tr(
            "Le moteur 010 ne peut pas ouvrir, fermer, sélectionner ou enregistrer un document ou un projet.",
        ),
        "GetKeepFileTime"
        | "SetKeepFileTime"
        | "SetFileAttributesUnix"
        | "SetFileAttributesWin" => tr(
            "Le moteur 010 ne peut pas modifier les attributs ou les options d’enregistrement des fichiers.",
        ),
        "GetMouseWheelScrollSpeed" | "SetMouseWheelScrollSpeed" | "IsEditorFocused" => {
            tr("Le moteur 010 n’a pas accès aux périphériques ni à l’état de la fenêtre.")
        }
        "HighlightAllowInstanceSharing"
        | "HighlightApplyColor"
        | "HighlightApplyStyle"
        | "HighlightBuildKeywordList"
        | "HighlightBytesRealtime"
        | "HighlightCheckCommentRule"
        | "HighlightCheckKeywordRule"
        | "HighlightCheckMultiLineRule"
        | "HighlightCheckSingleLineRule"
        | "HighlightCheckTagRule"
        | "HighlightCheckTagTokenRule"
        | "HighlightColorPattern"
        | "HighlightFindString"
        | "HighlightFindStyle"
        | "HighlightGetNextToken"
        | "HighlightGetStyleBackColor"
        | "HighlightGetStyleForeColor"
        | "HighlightLineRealtime"
        | "HighlightMatchKeyword"
        | "HighlightMatchString" => tr(
            "Les règles de coloration de 010 Editor ne sont pas exécutées par le moteur de modèles.",
        ),
        "InputDirectory"
        | "InputFloat"
        | "InputNumber"
        | "InputOpenFileName"
        | "InputOpenFileNames"
        | "InputRadioButtonBox"
        | "InputSaveFileName"
        | "InputString"
        | "InputWString"
        | "MessageBox" => tr(
            "Le moteur 010 n’ouvre pas de dialogue. Les arguments sont fournis au lancement et consultables avec GetArg.",
        ),
        "OffsetClear" | "OffsetSetLimitSize" | "OffsetSetStart" => tr(
            "Les limites de la plage sont fixées avant l’exécution et restent sous le contrôle de l’hôte.",
        ),
        "OpenLogicalDrive" | "OpenPhysicalDrive" | "OpenProcessById" | "OpenProcessByName" => {
            tr("Le moteur 010 ne peut pas ouvrir de support ou de processus.")
        }
        _ => return None,
    })
}
