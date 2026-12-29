mod custom;
mod menus;
use crate::interface::command as translated;
use crate::interface::say;
use crate::interface::tr;
use crate::{
    Action::{self, *},
    grid::LayoutOptions,
    icons::Icon,
    range_edit::Task,
    tab::Tab,
    theme::*,
};
pub(crate) use custom::Configuration;
use custom::Draft;
use eframe::egui::*;
pub use menus::Place;
use serde::{Deserialize, Serialize};
use std::{
    io,
    path::{Path, PathBuf},
};

struct Tool {
    id: &'static str,
    label: &'static str,
    shortcut: &'static str,
    icon: Icon,
    group: u8,
    default: bool,
}
const fn command(
    id: &'static str,
    label: &'static str,
    shortcut: &'static str,
    a: Action,
    group: u8,
    default: bool,
) -> Tool {
    Tool {
        id,
        label,
        shortcut,
        icon: Icon::Command(a),
        group,
        default,
    }
}

const fn converter(id: &'static str, kind: crate::converters::Kind) -> Tool {
    command(id, kind.title(), "", Converter(kind), 0, false)
}

const CATALOG: &[Tool] = &[
    command("new", "Nouveau", "Ctrl+N", New, 0, true),
    command("open", "Ouvrir", "Ctrl+O", Open, 0, true),
    command("process-map", "Mémoire de test", "", ProcessMap, 0, false),
    command("devices", "Disques et volumes", "", Devices, 0, false),
    command(
        "remote",
        "Fichier distant SSH / SFTP",
        "",
        RemoteFile,
        0,
        false,
    ),
    command("gdb-server", "GDB Server", "", GdbServer, 0, false),
    command("udp", "Réception UDP", "", Udp, 0, false),
    command("serial", "Console série", "", SerialConsole, 0, false),
    command("local-api", "Interface locale", "", LocalApi, 0, false),
    command(
        "command-source",
        "Source par commandes",
        "",
        CommandSource,
        0,
        false,
    ),
    command("home", "Accueil", "", HomeScreen, 4, false),
    command("learning", "Visite guidée", "", Learning, 4, false),
    command(
        "manual",
        "Manuel",
        "F1",
        Help(crate::home::Page::Manual),
        4,
        false,
    ),
    command(
        "projects",
        "Explorateur de projets",
        "Ctrl+Alt+P",
        Projects,
        4,
        false,
    ),
    command(
        "new-project",
        "Créer un projet…",
        "Ctrl+Maj+N",
        NewProject,
        0,
        false,
    ),
    command(
        "open-project",
        "Ouvrir un projet…",
        "Ctrl+Maj+O",
        OpenProject,
        0,
        false,
    ),
    command("import", "Importer HEX ou S-Record", "", Import, 0, false),
    command(
        "export-image",
        "Exporter Intel HEX ou Motorola S-Record",
        "",
        ExportImage,
        0,
        false,
    ),
    command(
        "import-patch",
        "Appliquer un correctif IPS ou IPS32",
        "Ctrl+Alt+I",
        ImportPatch,
        0,
        false,
    ),
    command(
        "import-modified",
        "Importer un fichier modifié",
        "Ctrl+Alt+D",
        ImportModified,
        0,
        false,
    ),
    command(
        "export-ips",
        "Exporter un correctif IPS",
        "",
        ExportPatch(hexaforge_core::patch::Format::Ips),
        0,
        false,
    ),
    command(
        "export-ips32",
        "Exporter un correctif IPS32",
        "",
        ExportPatch(hexaforge_core::patch::Format::Ips32),
        0,
        false,
    ),
    command("save", "Enregistrer", "Ctrl+S", Save, 0, true),
    command(
        "save_as",
        "Enregistrer sous",
        "Ctrl+Maj+S",
        SaveAs,
        0,
        false,
    ),
    command(
        "save-all",
        "Tout enregistrer",
        "Ctrl+Alt+S",
        SaveAll,
        0,
        false,
    ),
    command("save-copy", "Enregistrer une copie", "", SaveCopy, 0, false),
    command(
        "save-selection",
        "Enregistrer la sélection",
        "",
        SaveSelection,
        0,
        false,
    ),
    command("print", "Impression et aperçu…", "", Print, 0, false),
    command(
        "file-parts",
        "Découper et recombiner…",
        "",
        FileParts,
        0,
        false,
    ),
    command(
        "erase-file",
        "Effacer un fichier par réécriture…",
        "",
        EraseFile,
        0,
        false,
    ),
    command(
        "external-programs",
        "Programmes externes…",
        "",
        Programs,
        0,
        false,
    ),
    command("copy-path", "Copier le chemin", "", CopyPath, 0, false),
    command(
        "rename-file",
        "Renommer le fichier sur disque…",
        "",
        DiskFile(crate::documents::FileAction::Rename),
        0,
        false,
    ),
    command(
        "trash-file",
        "Mettre le fichier à la corbeille…",
        "",
        DiskFile(crate::documents::FileAction::Trash),
        0,
        false,
    ),
    command(
        "compose-mail",
        "Préparer un courriel…",
        "",
        DiskFile(crate::documents::FileAction::Mail),
        0,
        false,
    ),
    command(
        "properties",
        "Propriétés",
        "Alt+Entrée",
        Properties,
        0,
        false,
    ),
    command("reload", "Recharger", "", Reload, 0, false),
    command(
        "follow-file",
        "Suivre le fichier en direct",
        "Ctrl+Alt+Y",
        FollowFile,
        0,
        false,
    ),
    command("close", "Fermer l’onglet", "Ctrl+W", Close, 0, false),
    command(
        "palette",
        "Palette de commandes",
        "Ctrl+P",
        Palette,
        0,
        false,
    ),
    command(
        "calculate",
        "Calculatrice",
        "Ctrl+Maj+K",
        Calculate,
        0,
        false,
    ),
    command("wikipedia", "Wikipédia", "", Wikipedia, 0, false),
    command("http-tcp", "Requêtes HTTP et TCP", "", Network, 0, false),
    command("data-graph", "Graphe de données", "", DataGraph, 0, false),
    converter("unix-permissions", crate::converters::Kind::Permissions),
    converter("ieee-754", crate::converters::Kind::Float),
    converter("byte-swap", crate::converters::Kind::Swap),
    converter("euclid", crate::converters::Kind::Euclid),
    converter("division-multiplier", crate::converters::Kind::Division),
    converter("demangle", crate::converters::Kind::Symbol),
    converter("ascii-table", crate::converters::Kind::Ascii),
    converter("color-picker", crate::converters::Kind::Color),
    converter("regex-tester", crate::converters::Kind::Regex),
    command("undo", "Annuler", "Ctrl+Z", Undo, 1, true),
    command("redo", "Rétablir", "Ctrl+Y", Redo, 1, true),
    command("history", "Historique", "Ctrl+Maj+H", History, 1, false),
    command("lock", "Lecture seule", "", Lock, 1, false),
    command("cut", "Couper", "Ctrl+X", Cut, 2, true),
    command(
        "rectangle",
        "Sélection rectangulaire",
        "Ctrl+Alt+R",
        Rectangle,
        2,
        false,
    ),
    command("copy", "Copier", "Ctrl+C", Copy, 2, true),
    command("paste", "Coller", "Ctrl+V", Paste, 2, true),
    command("select_all", "Tout sélectionner", "Ctrl+A", All, 2, false),
    command("reverse", "Permuter les extrémités", "", Reverse, 2, false),
    command(
        "range-edit",
        "Modifier une plage",
        "Ctrl+R",
        RangeEdit,
        2,
        false,
    ),
    command(
        "operations",
        "Opérations numériques",
        "Ctrl+M",
        TransformValues,
        2,
        false,
    ),
    command(
        "sort",
        "Trier les enregistrements, le texte ou le CSV",
        "",
        Sort,
        2,
        false,
    ),
    command(
        "insert-formatted",
        "Insérer une date, une heure ou une couleur",
        "",
        InsertFormatted,
        2,
        false,
    ),
    command("format-text", "Formater le texte", "", FormatText, 2, false),
    command(
        "format-again",
        "Réappliquer le formatage",
        "",
        FormatAgain,
        2,
        false,
    ),
    command(
        "convert-text",
        "Convertir le texte",
        "Ctrl+Maj+U",
        ConvertText,
        2,
        false,
    ),
    command("insert", "Mode insertion", "Inser", Insert, 2, false),
    command("back", "En arrière", "Alt+←", Back, 3, false),
    command("forward", "En avant", "Alt+→", Forward, 3, false),
    command(
        "search-files",
        "Rechercher dans les fichiers",
        "",
        FindFiles,
        3,
        false,
    ),
    command(
        "constants",
        "Rechercher des constantes",
        "",
        Constants,
        3,
        false,
    ),
    command(
        "strings",
        "Extraire des chaînes",
        "Ctrl+Maj+F",
        ExtractStrings,
        3,
        false,
    ),
    command(
        "expressions",
        "Expressions régulières",
        "Ctrl+Alt+F",
        Expressions,
        3,
        false,
    ),
    command(
        "wildcards",
        "Jokers de longueur variable",
        "",
        Wildcards,
        3,
        false,
    ),
    command("find", "Rechercher", "Ctrl+F", Find, 3, true),
    command("replace", "Remplacer", "Ctrl+H", Replace, 3, false),
    command(
        "base",
        "Adresses affichées",
        "Ctrl+Maj+B",
        SetBase,
        3,
        false,
    ),
    command("goto", "Aller à", "Ctrl+G", Jump, 3, true),
    command("prev", "Précédent", "Maj+F3", Prev, 3, false),
    command("next", "Suivant", "F3", Next, 3, false),
    command("bookmarks", "Signets", "Alt+B", Bookmarks, 3, false),
    command(
        "add-bookmark",
        "Ajouter un signet",
        "Ctrl+B",
        Bookmark,
        3,
        false,
    ),
    command(
        "quick-bookmark",
        "Signet rapide",
        "Ctrl+F2",
        QuickMark,
        3,
        false,
    ),
    command(
        "import-marks",
        "Importer des signets",
        "",
        ImportMarks,
        3,
        false,
    ),
    command(
        "export-marks-hexbm",
        "Exporter les signets ImHex",
        "",
        ExportMarks(crate::bookmarks::Format::ImHex),
        3,
        false,
    ),
    command(
        "export-marks-csv",
        "Exporter les signets CSV",
        "",
        ExportMarks(crate::bookmarks::Format::Csv),
        3,
        false,
    ),
    command("next-bookmark", "Signet suivant", "F2", NextMark, 3, false),
    command(
        "prev-bookmark",
        "Signet précédent",
        "Maj+F2",
        PrevMark,
        3,
        false,
    ),
    command("clear", "Effacer les résultats", "", Clear, 3, false),
    Tool {
        id: "grid",
        label: "Réglages de la grille",
        shortcut: "",
        icon: Icon::Grid,
        group: 4,
        default: true,
    },
    command(
        "analysis",
        "Fréquences et entropie",
        "Ctrl+I",
        Analyse,
        4,
        false,
    ),
    command(
        "comparison",
        "Comparaison binaire",
        "Ctrl+Maj+D",
        Compare,
        4,
        false,
    ),
    command(
        "prev-diff",
        "Écart précédent",
        "Alt+Maj+F8",
        PrevDiff,
        4,
        false,
    ),
    command("next-diff", "Écart suivant", "Alt+F8", NextDiff, 4, false),
    command(
        "relocate",
        "Reporter des modifications",
        "Ctrl+Alt+M",
        Relocate,
        4,
        false,
    ),
    command(
        "compare-three",
        "Comparer trois documents",
        "",
        CompareThree,
        4,
        false,
    ),
    command(
        "prev-change",
        "Changement précédent",
        "Maj+F6",
        PrevChange,
        4,
        false,
    ),
    command(
        "next-change",
        "Changement suivant",
        "F6",
        NextChange,
        4,
        false,
    ),
    command(
        "prev-place",
        "Position précédente dans C",
        "Maj+F4",
        PrevPlace,
        4,
        false,
    ),
    command(
        "next-place",
        "Position suivante dans C",
        "F4",
        NextPlace,
        4,
        false,
    ),
    command(
        "match-bracket",
        "Rejoindre le délimiteur associé",
        "Ctrl+Alt+B",
        CodeTool(crate::text_view::CodeCommand::Match),
        4,
        false,
    ),
    command(
        "code-definition",
        "Aller à la déclaration",
        "F12",
        CodeTool(crate::text_view::CodeCommand::Definition),
        4,
        false,
    ),
    command(
        "fold-code",
        "Plier ou déplier le bloc",
        "F9",
        CodeTool(crate::text_view::CodeCommand::Toggle),
        4,
        false,
    ),
    command(
        "collapse-code",
        "Tout plier",
        "Ctrl+F9",
        CodeTool(crate::text_view::CodeCommand::Collapse),
        4,
        false,
    ),
    command(
        "expand-code",
        "Tout déplier",
        "Ctrl+Maj+F9",
        CodeTool(crate::text_view::CodeCommand::Expand),
        4,
        false,
    ),
    command(
        "text-view",
        "Vue texte ou hexadécimale",
        "Ctrl+E",
        TextView,
        4,
        false,
    ),
    command(
        "decode-selection",
        "Sélection décodée",
        "Ctrl+Maj+T",
        DecodeSelection,
        4,
        false,
    ),
    command(
        "character-sets",
        "Tables de caractères",
        "",
        CharacterSets,
        4,
        false,
    ),
    command(
        "load-table",
        "Charger une table de décodage",
        "Ctrl+Alt+L",
        LoadTable,
        4,
        false,
    ),
    command(
        "range-view",
        "Ouvrir la sélection dans un onglet",
        "Ctrl+Maj+E",
        OpenRange,
        4,
        false,
    ),
    command("grid-pages", "Pagination de la grille", "", Pages, 4, false),
    command(
        "visualize",
        "Visualiser les octets",
        "",
        Visualize,
        4,
        false,
    ),
    command("mini-map", "Mini-carte", "Ctrl+Maj+M", MiniMap, 4, false),
    command(
        "profiles",
        "Éditer en tant que…",
        "Ctrl+Alt+E",
        ProfileSettings,
        4,
        false,
    ),
    command(
        "activity",
        "Tâches en arrière-plan",
        "Ctrl+Maj+J",
        Activity,
        4,
        false,
    ),
    command(
        "diagnostics",
        "Journal de diagnostic",
        "",
        Diagnostics,
        4,
        false,
    ),
    command(
        "window-settings",
        "Réglages des fenêtres…",
        "",
        View(crate::views::Command::Configure),
        4,
        false,
    ),
    command(
        "duplicate-view",
        "Dupliquer la vue",
        "Ctrl+Alt+T",
        View(crate::views::Command::Duplicate),
        4,
        false,
    ),
    command(
        "split-right",
        "Scinder à droite",
        "Ctrl+F7",
        View(crate::views::Command::Right),
        4,
        false,
    ),
    command(
        "split-below",
        "Scinder en bas",
        "Ctrl+F8",
        View(crate::views::Command::Below),
        4,
        false,
    ),
    command(
        "sync-views",
        "Synchroniser le défilement",
        "",
        View(crate::views::Command::Synchronize),
        4,
        false,
    ),
    command(
        "move-view",
        "Changer de groupe",
        "",
        View(crate::views::Command::Move),
        4,
        false,
    ),
    command(
        "detach-view",
        "Détacher la vue",
        "Ctrl+Alt+X",
        View(crate::views::Command::Detach),
        4,
        false,
    ),
    command(
        "merge-views",
        "Réunir les groupes",
        "Ctrl+F10",
        View(crate::views::Command::Merge),
        4,
        false,
    ),
    command(
        "next-view",
        "Vue suivante",
        "Ctrl+F6",
        View(crate::views::Command::Next),
        4,
        false,
    ),
    command(
        "previous-view",
        "Vue précédente",
        "Ctrl+Maj+F6",
        View(crate::views::Command::Previous),
        4,
        false,
    ),
    command(
        "workspaces",
        "Espaces de travail",
        "Ctrl+Alt+W",
        WorkspaceSettings,
        4,
        false,
    ),
    command("inspector", "Inspecteur", "", Inspector, 4, true),
    command("color-rules", "Règles de couleur", "", ColorRules, 4, false),
    command(
        "settings",
        "Paramètres généraux",
        "Ctrl+Alt+G",
        Settings,
        4,
        false,
    ),
    command(
        "appearance",
        "Apparence",
        "Maj+F11",
        AppearanceSettings,
        4,
        false,
    ),
    command("fullscreen", "Plein écran", "F11", Fullscreen, 4, false),
    command("instructions", "Désassemblage", "", Instructions, 4, false),
    command(
        "checksums",
        "Sommes de contrôle et empreintes",
        "Ctrl+Alt+K",
        Checksums,
        4,
        false,
    ),
    command(
        "identify",
        "Format et modèles suggérés",
        "Ctrl+Maj+I",
        Identify,
        4,
        false,
    ),
    command(
        "catalogue",
        "Catalogue de ressources",
        "",
        Catalogue,
        4,
        false,
    ),
    command(
        "launchers",
        "Mes modèles et scripts",
        "",
        Launchers,
        4,
        false,
    ),
    command("scripts", "Scripts 010", "", Scripts, 4, false),
    command("rust-modules", "Extensions Rust", "", RustModules, 4, false),
    command(
        "manage-extensions",
        "Gérer les extensions et scripts .NET",
        "",
        ManageExtensions,
        4,
        false,
    ),
    command("models", "Modèles binaires", "Ctrl+Maj+P", Models, 4, false),
    command("run-model", "Appliquer le modèle", "F5", RunModel, 4, false),
    command(
        "model-here",
        "Exécuter le modèle de cet onglet",
        "",
        ModelTool(crate::models::Tool::RunHere),
        4,
        false,
    ),
    command(
        "model-repo",
        "Dépôt local de modèles",
        "",
        ModelTool(crate::models::Tool::Repository),
        4,
        false,
    ),
    command(
        "model-debug",
        "Déboguer le modèle de cet onglet",
        "Ctrl+F5",
        ModelTool(crate::models::Tool::Debug),
        4,
        false,
    ),
    command(
        "model-break",
        "Basculer le point d’arrêt",
        "Maj+F9",
        ModelTool(crate::models::Tool::Toggle),
        4,
        false,
    ),
    command(
        "model-resume",
        "Reprendre le modèle",
        "Alt+F5",
        ModelTool(crate::models::Tool::Resume),
        4,
        false,
    ),
    command(
        "model-pause",
        "Interrompre à la prochaine instruction",
        "",
        ModelTool(crate::models::Tool::Pause),
        4,
        false,
    ),
    command(
        "model-into",
        "Entrer dans l’appel",
        "F8",
        ModelTool(crate::models::Tool::Into),
        4,
        false,
    ),
    command(
        "model-over",
        "Avancer sans entrer",
        "F10",
        ModelTool(crate::models::Tool::Over),
        4,
        false,
    ),
    command(
        "model-out",
        "Sortir de l’appel",
        "Maj+F10",
        ModelTool(crate::models::Tool::Out),
        4,
        false,
    ),
    command(
        "model-until",
        "Exécuter jusqu’au curseur",
        "Alt+F10",
        ModelTool(crate::models::Tool::Until),
        4,
        false,
    ),
    command(
        "model-stop",
        "Arrêter le débogage",
        "Maj+F5",
        ModelTool(crate::models::Tool::Stop),
        4,
        false,
    ),
    command(
        "structure",
        "Structure binaire",
        "Ctrl+T",
        Structure,
        4,
        true,
    ),
];
pub fn commands() -> impl Iterator<Item = (&'static str, &'static str, &'static str, Action)> {
    CATALOG.iter().filter_map(|tool| {
        if let Icon::Command(action) = tool.icon {
            Some((tool.id, tool.label, tool.shortcut, action))
        } else {
            None
        }
    })
}
pub fn available(a: Action, t: &Tab) -> bool {
    if matches!(a, Rewrite(_)) {
        return t.text.visible && t.doc.capabilities().overwrite && t.save.is_none();
    }
    let selected = || t.cursor.selection(t.doc.len()).is_some();
    let caps = t.doc.capabilities();
    let idle = t.save.is_none();
    match a {
        CopyFormat(_) => return !t.doc.is_empty() && !t.columns.active(),
        FindSelection => return selected() && !t.columns.active(),
        DeleteSelection => {
            return idle && caps.can_delete() && (selected() || t.columns.active());
        }
        RangeTask(Task::Fill) => return idle && caps.overwrite && !t.doc.is_empty(),
        RangeTask(Task::Insert) => return idle && caps.can_insert(),
        RangeTask(Task::Resize) => return idle && caps.resize,
        _ => {}
    }
    if let LineCommand(cmd) = a {
        return cmd.enabled(t) && t.save.is_none() && t.doc.capabilities().editable();
    }
    CATALOG
        .iter()
        .find(|spec| spec.icon == Icon::Command(a))
        .is_none_or(|spec| spec.enabled(t))
}
impl Tool {
    fn enabled(&self, t: &Tab) -> bool {
        let idle = t.save.is_none();
        let caps = t.doc.capabilities();
        let write = idle && caps.editable();
        match self.icon {
            Icon::Command(a) => match a {
                CopyPath => t.source_path().is_some(),
                DiskFile(op) => op.enabled(t),
                Analyse | Instructions => !t.doc.is_empty(),
                Save => idle && caps.save,
                Lock => idle && t.doc.can_lock(),
                Paste => idle && (caps.overwrite || caps.can_insert()),
                Insert => idle && caps.can_insert(),
                OpenRange => t.cursor.selection(t.doc.len()).is_some(),
                Pages => !t.text.visible,
                CodeTool(_) => t.code_tools(),
                ModelTool(
                    crate::models::Tool::RunHere
                    | crate::models::Tool::Debug
                    | crate::models::Tool::Toggle,
                ) => t.language.is_some() && t.text.visible,
                TextView => !t.doc.snapshot().has_gaps(),
                FormatText | FormatAgain => {
                    t.text.visible
                        && idle
                        && caps.overwrite
                        && !t.columns.active()
                        && !t.doc.is_empty()
                }
                InsertFormatted => crate::converters::insert::available(t),
                ConvertText => idle && caps.overwrite,
                Sort => idle && caps.overwrite && !t.columns.active() && !t.doc.is_empty(),
                TransformValues => idle && caps.overwrite && !t.doc.is_empty(),
                RangeEdit | ImportPatch | ImportModified => write,
                ExportImage => idle && !t.doc.is_empty(),
                ExportPatch(_) => idle && caps.save_as && t.doc.dirty(),
                ImportMarks => !t.doc.is_empty(),
                ExportMarks(_) => idle && !t.book.empty(),
                NextMark | PrevMark => !t.book.empty(),
                Bookmark | QuickMark => !t.cursor.selected_or_byte(t.doc.len()).is_empty(),
                Undo => {
                    write
                        && (t.doc.undo_edit().is_some()
                            || t.cursor.high.is_some()
                            || !t.cursor.digits.is_empty())
                }
                Redo => write && t.doc.redo_edit().is_some(),
                Cut => {
                    write
                        && caps.can_delete()
                        && (t.columns.active() || t.cursor.selection(t.doc.len()).is_some())
                }
                Copy => !t.cursor.selected_or_byte(t.doc.len()).is_empty(),
                Print | All => !t.doc.is_empty(),
                Reverse => t.cursor.anchor.is_some(),
                SaveAs | SaveCopy => idle && caps.save_as,
                SaveSelection => idle && caps.save_as && t.cursor.selection(t.doc.len()).is_some(),
                Close => idle,
                FollowFile => idle && t.doc.can_follow(),
                Reload => idle && t.doc.path().is_some(),
                Prev | Next => !t.search.hits.is_empty(),
                Clear => t.search.width != 0,
                _ => true,
            },
            _ => true,
        }
    }
    #[cfg(test)]
    fn tip(&self) -> String {
        if self.shortcut.is_empty() {
            translated(self.label).to_string()
        } else {
            format!("{}   ·   {}", translated(self.label), self.shortcut)
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
struct Entry {
    id: String,
    show: bool,
}
impl Entry {
    fn spec(&self) -> &'static Tool {
        CATALOG
            .iter()
            .find(|t| t.id == self.id)
            .expect("catalogue normalisé")
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
struct Preferences {
    name: String,
    visible: bool,
    labels: bool,
    size: u8,
    buttons: Vec<Entry>,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            name: "Principale".into(),
            visible: true,
            labels: false,
            size: 18,
            buttons: CATALOG
                .iter()
                .map(|t| Entry {
                    id: t.id.into(),
                    show: t.default,
                })
                .collect(),
        }
    }
}
impl Preferences {
    fn normalize(&mut self) {
        if ![16, 18, 22].contains(&self.size) {
            self.size = 18;
        }
        let mut ids = std::collections::HashSet::new();
        self.buttons
            .retain(|b| CATALOG.iter().any(|t| t.id == b.id) && ids.insert(b.id.clone()));
        for b in Self::default().buttons {
            if !ids.contains(&b.id) {
                self.buttons.push(b);
            }
        }
    }
    fn move_to(&mut self, from: usize, to: usize) {
        if from != to && from < self.buttons.len() && to < self.buttons.len() {
            let entry = self.buttons.remove(from);
            self.buttons.insert(to, entry);
        }
    }
    #[cfg(test)]
    fn load(path: &Path) -> io::Result<Self> {
        let mut prefs: Self = crate::config::load(path)?;
        prefs.normalize();
        Ok(prefs)
    }
    #[cfg(test)]
    fn save(&self, path: &Path) -> io::Result<()> {
        crate::config::save(path, self)
    }
}

#[derive(Default)]
pub struct Toolbar {
    settings: Configuration,
    draft: Option<Draft>,
    path: Option<PathBuf>,
    error: String,
}

impl Toolbar {
    pub fn load(&mut self) -> io::Result<()> {
        let path = crate::config::path("toolbar.json")?;
        self.path = Some(path.clone());
        self.settings = Configuration::load(&path)?;
        Ok(())
    }
    fn persist(&self) -> io::Result<()> {
        let path = self
            .path
            .as_ref()
            .ok_or_else(|| io::Error::other(tr("Dossier de configuration introuvable")))?;
        crate::config::save(path, &self.settings)
    }
    pub fn editing(&self) -> bool {
        self.draft.is_some()
    }
    pub fn discard(&mut self) {
        self.draft = None;
    }
    pub fn configure(&mut self) {
        self.configure_bar(0);
    }
    pub fn configure_bar(&mut self, index: usize) {
        self.error.clear();
        self.draft = Some(Draft::new(self.settings.clone(), index));
    }
    pub fn menu(&mut self, ui: &mut Ui, message: &mut String) {
        let single = self.settings.additional.is_empty();
        let mut changed = false;
        for bar in self.settings.bars_mut() {
            let label = if single {
                String::from("Barre d’outils")
            } else {
                say!("Barre · {}" => "Toolbar · {}", bar.name)
            };
            changed |= ui.checkbox(&mut bar.visible, label).changed();
        }
        if changed {
            if let Err(e) = self.persist() {
                *message = say!("Barres non enregistrées — {e}" => "Toolbars not saved — {e}");
            }
            ui.close();
        }
    }
    pub fn show(
        &mut self,
        ui: &mut Ui,
        t: &Tab,
        layout: &mut LayoutOptions,
        inspector: bool,
        search: bool,
        keys: &crate::shortcuts::Keys,
    ) -> Option<Action> {
        let mut action = None;
        let mut configure = None;
        for (index, prefs) in self.settings.bars().enumerate() {
            if !prefs.visible {
                continue;
            }
            let size = prefs.size as f32;
            let mut edit = false;
            let row = Panel::top(Id::unique(("tools", index)))
                .frame(strip(colors().panel))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.set_min_height(size + 12.);
                        ui.spacing_mut().item_spacing.x = 3.;
                        let mut last = None;
                        let visible: Vec<_> = prefs
                            .buttons
                            .iter()
                            .filter(|b| b.show)
                            .map(Entry::spec)
                            .collect();
                        for (i, spec) in visible.iter().enumerate() {
                            let label = if prefs.labels {
                                translated(spec.label)
                            } else {
                                ""
                            };
                            let width = if prefs.labels {
                                ui.painter()
                                    .layout_no_wrap(
                                        label.to_string(),
                                        FontId::proportional(ui_size()),
                                        colors().text,
                                    )
                                    .size()
                                    .x
                                    + 6.
                            } else {
                                0.
                            };
                            let separator = last.is_some_and(|group| group != spec.group);
                            let reserve = if i + 1 < visible.len() { 2. } else { 1. };
                            if ui.available_width()
                                < (1. + reserve) * (size + 16.)
                                    + width
                                    + if separator { 12. } else { 0. }
                            {
                                let more = Icon::More.button(
                                    ui,
                                    "",
                                    tr("Autres commandes"),
                                    size,
                                    true,
                                    false,
                                );
                                Popup::menu(&more).show(|ui| {
                                    for s in &visible[i..] {
                                        if let Icon::Command(a) = s.icon {
                                            if ui
                                                .add_enabled(
                                                    s.enabled(t),
                                                    Button::new(translated(s.label))
                                                        .shortcut_text(keys.label(a)),
                                                )
                                                .clicked()
                                            {
                                                action = Some(a);
                                                ui.close();
                                            }
                                        } else {
                                            ui.menu_button(translated(s.label), |ui| {
                                                grid_options(ui, layout)
                                            });
                                        }
                                    }
                                });
                                break;
                            }
                            if separator {
                                ui.separator();
                            }
                            last = Some(spec.group);
                            let enabled = spec.enabled(t);
                            let selected = match spec.icon {
                                Icon::Command(Rectangle) => t.columns.active(),
                                Icon::Command(TextView) => t.text.visible,
                                Icon::Command(Analyse) => t.analysis.visible,
                                Icon::Command(Inspector) => inspector && !t.structure.visible,
                                Icon::Command(Structure) => inspector && t.structure.visible,
                                Icon::Command(Insert) => t.cursor.insert,
                                Icon::Command(FollowFile) => t.doc.following(),
                                Icon::Command(Lock) => t.doc.locked(),
                                Icon::Command(Find) => search,
                                _ => false,
                            };
                            let tip = if spec.icon == Icon::Grid {
                                say!(
                                    "Grille  ·  {} octets par ligne  ·  Groupes de {}" => "Grid  ·  {} bytes per row  ·  Groups of {}",
                                    col_name(layout.columns),
                                    layout.group
                                )
                            } else {
                                if let Icon::Command(a) = spec.icon {
                                    keys.hint(a)
                                } else {
                                    translated(spec.label).into()
                                }
                            };
                            let button = spec.icon.button(ui, label, &tip, size, enabled, selected);
                            if let Icon::Command(a) = spec.icon {
                                if enabled && button.clicked() {
                                    action = Some(a);
                                }
                            } else {
                                Popup::menu(&button)
                                    .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
                                    .show(|ui| grid_options(ui, layout));
                            }
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if Icon::Settings
                                .button(
                                    ui,
                                    "",
                                    &say!("Personnaliser · {}" => "Customize · {}", prefs.name),
                                    size,
                                    true,
                                    false,
                                )
                                .clicked()
                            {
                                edit = true;
                            }
                        });
                    });
                })
                .response;
            if edit
                || (ui.is_enabled()
                    && ui.rect_contains_pointer(row.rect)
                    && ui.input(|i| i.pointer.secondary_clicked()))
            {
                configure = Some(index);
            }
        }
        if let Some(index) = configure {
            self.configure_bar(index);
        }
        action
    }
}
fn command_list(ui: &mut Ui, prefs: &mut Preferences, keys: &crate::shortcuts::Keys, filter: &str) {
    let filter = filter.trim().to_lowercase();
    let mut movement = None;
    let count = prefs.buttons.len();
    let mut drag = None;
    for (i, b) in prefs.buttons.iter_mut().enumerate() {
        let spec = b.spec();
        if !translated(spec.label).to_lowercase().contains(&filter) {
            continue;
        }
        let row = ui
            .push_id(spec.id, |ui| {
                ui.horizontal(|ui| {
                    let (r, response) = ui.allocate_exact_size(vec2(18., 26.), Sense::drag());
                    response.dnd_set_drag_payload(i);
                    let held = response.dragged();
                    response.on_hover_cursor(CursorIcon::Grab);
                    Icon::Grip.draw(
                        ui.painter(),
                        r.center(),
                        15.,
                        if held {
                            colors().accent
                        } else {
                            colors().muted
                        },
                    );
                    ui.checkbox(&mut b.show, "");
                    let (r, _) = ui.allocate_exact_size(vec2(20., 24.), Sense::hover());
                    spec.icon.draw(
                        ui.painter(),
                        r.center(),
                        18.,
                        if b.show {
                            colors().text
                        } else {
                            colors().muted
                        },
                    );
                    if ui
                        .add(
                            Label::new(RichText::new(translated(spec.label)).color(if b.show {
                                colors().text
                            } else {
                                colors().muted
                            }))
                            .sense(Sense::click()),
                        )
                        .clicked()
                    {
                        b.show = !b.show;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_space(5.);
                        for (a, tip, can, to) in [
                            (Next, tr("Descendre"), i + 1 < count, i + 1),
                            (Prev, tr("Monter"), i > 0, i.saturating_sub(1)),
                        ] {
                            if Icon::Command(a)
                                .button(ui, "", tip, 14., can, false)
                                .clicked()
                                && can
                            {
                                movement = Some((i, to));
                            }
                        }
                        ui.add_space(4.);
                        if let Icon::Command(a) = spec.icon {
                            ui.label(small(keys.label(a)));
                        }
                    });
                })
            })
            .response;
        if let Some(from) = row.dnd_hover_payload::<usize>() {
            drag = Some(*from);
            let y = if *from < i {
                row.rect.bottom()
            } else {
                row.rect.top()
            };
            ui.painter()
                .hline(row.rect.x_range(), y, (2., colors().accent));
        }
        if let Some(from) = row.dnd_release_payload::<usize>() {
            movement = Some((*from, i));
        }
    }
    if drag.is_some() {
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
    }
    if let Some((from, to)) = movement {
        prefs.move_to(from, to);
    }
}

fn col_name(n: usize) -> String {
    if n == 0 { "Auto".into() } else { n.to_string() }
}
pub fn grid_options(ui: &mut Ui, layout: &mut LayoutOptions) {
    layout.menu(ui);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    #[test]
    fn icons_only_and_unique_commands_by_default() {
        let prefs = Preferences::default();
        assert!(prefs.visible && !prefs.labels);
        for button in &prefs.buttons {
            assert_eq!(CATALOG.iter().filter(|t| t.id == button.id).count(), 1);
            assert!(!button.spec().tip().is_empty());
        }
    }

    #[test]
    fn toolbar_round_trip_and_reset() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("hexaforge/toolbar.json");
        let mut prefs = Preferences::load(&path).unwrap();
        prefs.labels = true;
        prefs.visible = false;
        prefs.size = 22;
        prefs.buttons[1].show = false;
        prefs.move_to(1, 4);
        prefs.save(&path).unwrap();
        assert_eq!(prefs, Preferences::load(&path).unwrap());
        assert_eq!(prefs.buttons[4].id, "open");
        Preferences::default().save(&path).unwrap();
        assert_eq!(Preferences::load(&path).unwrap(), Preferences::default());
    }

    #[test]
    fn invalid_or_old_settings_never_create_unknown_commands() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("toolbar.json");
        fs::write(&path,r#"{"size":246,"buttons":[{"id":"unknown","show":true},{"id":"save","show":false},{"id":"save","show":true}]}"#).unwrap();
        let prefs = Preferences::load(&path).unwrap();
        assert_eq!(prefs.buttons.len(), CATALOG.len());
        assert_eq!(prefs.size, 18);
        assert_eq!(prefs.buttons[0].id, "save");
        assert!(!prefs.buttons[0].show);
        fs::write(&path, "{").unwrap();
        assert!(Preferences::load(&path).is_err());
    }

    #[test]
    fn cancel_does_not_change_live_toolbar() {
        let mut toolbar = Toolbar::default();
        toolbar.configure();
        toolbar.draft.as_mut().unwrap().settings.primary.labels = true;
        let ctx = Context::default();
        for escape in [false, true] {
            let mut input = RawInput::default();
            if escape {
                input.events.push(Event::Key {
                    key: Key::Escape,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                });
            }
            ctx.run_ui(input, |ui| toolbar.modal(ui.ctx(), &Default::default()))
                .textures_delta
                .clear();
        }
        assert!(!toolbar.editing());
        assert_eq!(toolbar.settings, Configuration::default());
    }
}
