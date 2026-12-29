use super::*;
use crate::interface::say;
use crate::interface::tr;
mod status;
use Action::*;
use icons::Icon;
use tab::hex_string;

fn item(
    ui: &mut Ui,
    a: &mut Option<Action>,
    action: Action,
    title: impl Into<String>,
    keys: &shortcuts::Keys,
    enabled: bool,
) {
    if ui
        .add_enabled(
            enabled,
            Button::new((Icon::Command(action).atom(), tr(&title.into())))
                .shortcut_text(keys.label(action)),
        )
        .clicked()
    {
        *a = Some(action);
        ui.close();
    }
}
fn source_menu(ui: &mut Ui, a: &mut Option<Action>, keys: &shortcuts::Keys, t: &Tab) {
    let named = t.source_path().is_some();
    item(ui, a, GdbServer, "GDB Server…", keys, true);
    item(ui, a, Udp, "Réception UDP…", keys, true);
    item(ui, a, SerialConsole, "Console série…", keys, true);
    item(ui, a, LocalApi, "Interface locale…", keys, true);
    item(ui, a, CommandSource, "Source par commandes…", keys, true);
    item(ui, a, RenameTab, "Renommer l’onglet…", keys, true);
    item(
        ui,
        a,
        FollowFile,
        if t.doc.following() {
            "Arrêter le suivi"
        } else {
            "Suivre le fichier en direct"
        },
        keys,
        t.doc.can_follow() && t.save.is_none(),
    );
    if t.doc.path().is_some() && !t.doc.can_follow() {
        ui.label(small(tr(
            "Le suivi exige un fichier sans historique d’édition.",
        )));
    }
    item(ui, a, CopyPath, "Copier le chemin", keys, named);
    for (op, label) in [
        (
            documents::FileAction::Rename,
            "Renommer le fichier sur disque…",
        ),
        (
            documents::FileAction::Trash,
            "Mettre le fichier à la corbeille…",
        ),
        (documents::FileAction::Mail, "Préparer un courriel…"),
    ] {
        item(ui, a, DiskFile(op), label, keys, op.enabled(t));
    }
    item(ui, a, ShowFolder, "Ouvrir le dossier", keys, named);
    item(
        ui,
        a,
        OpenExternal,
        "Ouvrir avec l’application système",
        keys,
        named,
    );
    if t.doc.dirty() && named {
        ui.label(small(tr(
            "L’application externe lit la version sur disque.",
        )));
    }
}
impl App {
    pub(super) fn panels(&mut self, ui: &mut Ui) {
        self.reconcile_views();
        let panels = self.visible_panels();
        let keys = &self.keys;
        let mut project_command = None;
        let header = self.header;
        let mut action = None;
        let mut recent = None;
        let mut raw = Vec::new();
        let ctx = ui.ctx().clone();
        let t = &self.tabs[self.active];
        let caps = t.doc.capabilities();
        let writable = caps.editable() && t.save.is_none();
        let undo = t.doc.undo_edit();
        let redo = t.doc.redo_edit();
        Panel::top("menu")
            .frame(strip(colors().panel))
            .show(ui, |ui| {
                MenuBar::new().ui(ui, |ui| {
                    logo(ui);
                    ui.label(
                        RichText::new("HexaForge")
                            .size(17.)
                            .strong()
                            .color(colors().text),
                    );
                    ui.add_space(13.);
                    header.menu(ui, "Fichier", |ui| {
                        self.toolbar
                            .menu_at(toolbar::Place::File, ui, keys, t, &mut action);
                        item(ui, &mut action, New, "Nouveau", keys, true);
                        item(ui, &mut action, Open, "Ouvrir…", keys, true);
                        item(ui, &mut action, Devices, "Disques et volumes…", keys, true);
                        item(ui, &mut action, ProcessMap, "Mémoire de test…", keys, true);
                        item(
                            ui,
                            &mut action,
                            RemoteFile,
                            "Fichier distant SSH / SFTP…",
                            keys,
                            true,
                        );
                        if self.files.options().records.automatic
                            && ui
                                .button((
                                    Icon::Command(Open).atom(),
                                    tr("Ouvrir sans import automatique…"),
                                ))
                                .clicked()
                        {
                            ui.close();
                            if let Some(paths) = crate::locations::OpenRaw.dialog().pick_files() {
                                raw = paths;
                            }
                        }
                        recent = self.files.menu(ui, &mut self.message);
                        ui.separator();
                        ui.menu_button((Icon::Command(RangeSource).atom(), tr("Source")), |ui| {
                            source_menu(ui, &mut action, keys, t)
                        });
                        item(
                            ui,
                            &mut action,
                            ImportText,
                            "Importer des données textuelles…",
                            keys,
                            true,
                        );
                        ui.menu_button(
                            (Icon::Command(ImportPatch).atom(), tr("Correctifs binaires")),
                            |ui| {
                                item(
                                    ui,
                                    &mut action,
                                    ImportPatch,
                                    "Appliquer un correctif IPS ou IPS32…",
                                    keys,
                                    t.save.is_none() && caps.editable(),
                                );
                                item(
                                    ui,
                                    &mut action,
                                    ImportModified,
                                    "Importer un fichier modifié…",
                                    keys,
                                    t.save.is_none() && caps.editable(),
                                );
                                ui.separator();
                                ui.label(small(tr("Depuis le dernier enregistrement")));
                                for f in [
                                    hexaforge_core::patch::Format::Ips,
                                    hexaforge_core::patch::Format::Ips32,
                                ] {
                                    item(
                                        ui,
                                        &mut action,
                                        ExportPatch(f),
                                        say!("Exporter un correctif {}…" => "Export {} patch…", f.name()),
                                        keys,
                                        t.save.is_none() && caps.save_as && t.doc.dirty(),
                                    );
                                }
                            },
                        );
                        item(
                            ui,
                            &mut action,
                            Recover,
                            "Récupérer des documents…",
                            keys,
                            self.recovery.root.is_some(),
                        );
                        item(
                            ui,
                            &mut action,
                            Import,
                            "Importer Intel HEX ou S-Record…",
                            keys,
                            self.import.is_none(),
                        );
                        ui.separator();
                        item(
                            ui,
                            &mut action,
                            Save,
                            "Enregistrer",
                            keys,
                            caps.save && t.save.is_none(),
                        );
                        item(
                            ui,
                            &mut action,
                            SaveAs,
                            "Enregistrer sous…",
                            keys,
                            caps.save_as && t.save.is_none(),
                        );
                        item(
                            ui,
                            &mut action,
                            SaveAll,
                            "Tout enregistrer",
                            keys,
                            self.tabs.iter().any(|t| t.doc.dirty()),
                        );
                        ui.menu_button((Icon::Command(ExportAs).atom(), tr("Exporter")), |ui| {
                            let exportable = caps.save_as && t.save.is_none();
                            item(
                                ui,
                                &mut action,
                                ExportImage,
                                tr("Intel HEX ou Motorola S-Record…"),
                                keys,
                                t.save.is_none() && !t.doc.is_empty(),
                            );
                            item(
                                ui,
                                &mut action,
                                MarkdownReport,
                                "Rapport Markdown…",
                                keys,
                                t.save.is_none(),
                            );
                            item(
                                ui,
                                &mut action,
                                ExportAs,
                                "Exporter avec un format…",
                                keys,
                                t.save.is_none(),
                            );
                            item(
                                ui,
                                &mut action,
                                SaveCopy,
                                "Enregistrer une copie…",
                                keys,
                                exportable,
                            );
                            item(
                                ui,
                                &mut action,
                                SaveSelection,
                                "Enregistrer la sélection…",
                                keys,
                                exportable && t.cursor.selection(t.doc.len()).is_some(),
                            );
                        });
                        ui.separator();
                        item(
                            ui,
                            &mut action,
                            Print,
                            "Impression et aperçu…",
                            keys,
                            !t.doc.is_empty(),
                        );
                        item(
                            ui,
                            &mut action,
                            FileParts,
                            "Découper et recombiner…",
                            keys,
                            true,
                        );
                        item(
                            ui,
                            &mut action,
                            EraseFile,
                            "Effacer un fichier par réécriture…",
                            keys,
                            true,
                        );
                        item(
                            ui,
                            &mut action,
                            Reload,
                            "Recharger…",
                            keys,
                            t.doc.path().is_some() && t.save.is_none(),
                        );
                        ui.separator();
                        let mut locked = t.doc.locked() || !caps.editable();
                        if ui
                            .add_enabled(
                                t.doc.can_lock() && t.save.is_none(),
                                Checkbox::new(&mut locked, tr("Lecture seule")),
                            )
                            .changed()
                        {
                            action = Some(Lock);
                            ui.close();
                        }
                        item(ui, &mut action, Properties, "Propriétés…", keys, true);
                        ui.separator();
                        item(ui, &mut action, Close, "Fermer l’onglet", keys, true);
                        item(
                            ui,
                            &mut action,
                            CloseOthers,
                            "Fermer les autres onglets",
                            keys,
                            self.tabs.len() > 1,
                        );
                        item(ui, &mut action, CloseAll, "Tout fermer", keys, true);
                        item(ui, &mut action, Exit, "Quitter", keys, true);
                    });
                    header.menu(ui, "Édition", |ui| {
                        self.toolbar
                            .menu_at(toolbar::Place::Edit, ui, keys, t, &mut action);
                        item(
                            ui,
                            &mut action,
                            Undo,
                            format!(
                                "{}  {}",
                                interface::command("Annuler"),
                                undo.map_or("", |e| tr(e.label))
                            ),
                            keys,
                            undo.is_some() && writable,
                        );
                        item(
                            ui,
                            &mut action,
                            Redo,
                            format!(
                                "{}  {}",
                                interface::command("Rétablir"),
                                redo.map_or("", |e| tr(e.label))
                            ),
                            keys,
                            redo.is_some() && writable,
                        );
                        item(
                            ui,
                            &mut action,
                            History,
                            "Historique des opérations",
                            keys,
                            true,
                        );
                        ui.separator();
                        item(
                            ui,
                            &mut action,
                            Cut,
                            "Couper",
                            keys,
                            writable
                                && caps.can_delete()
                                && (t.columns.active()
                                    || t.cursor.selection(t.doc.len()).is_some()),
                        );
                        item(ui, &mut action, Copy, "Copier", keys, true);
                        item(ui, &mut action, CopyAs, "Copier sous…", keys, true);
                        item(ui, &mut action, Paste, "Coller", keys, writable);
                        item(ui, &mut action, PasteAs, "Collage spécial…", keys, writable);
                        item(
                            ui,
                            &mut action,
                            PasteText,
                            "Coller comme texte UTF-8",
                            keys,
                            writable,
                        );
                        ui.menu_button((Icon::Command(Paste).atom(), tr("Presse-papiers")), |ui| {
                            self.clipboard.menu(ui, &mut self.message)
                        });
                        ui.separator();
                        item(
                            ui,
                            &mut action,
                            Transfer,
                            "Transférer une plage…",
                            keys,
                            self.tabs.len() > 1,
                        );
                        item(
                            ui,
                            &mut action,
                            RangeEdit,
                            "Modifier une plage…",
                            keys,
                            writable,
                        );
                        item(
                            ui,
                            &mut action,
                            TransformValues,
                            "Opérations numériques…",
                            keys,
                            writable && caps.overwrite && !t.doc.is_empty(),
                        );
                        item(
                            ui,
                            &mut action,
                            Sort,
                            "Trier…",
                            keys,
                            writable && caps.overwrite && !t.columns.active() && !t.doc.is_empty(),
                        );
                        ui.separator();
                        item(
                            ui,
                            &mut action,
                            ConvertText,
                            "Convertir le texte…",
                            keys,
                            writable && caps.overwrite,
                        );
                        item(
                            ui,
                            &mut action,
                            InsertFormatted,
                            "Insérer une date, une heure ou une couleur…",
                            keys,
                            converters::insert::available(t),
                        );
                        let format = t.text.visible
                            && writable
                            && caps.overwrite
                            && !t.columns.active()
                            && !t.doc.is_empty();
                        item(
                            ui,
                            &mut action,
                            FormatText,
                            "Formater le texte…",
                            keys,
                            format,
                        );
                        item(
                            ui,
                            &mut action,
                            FormatAgain,
                            "Réappliquer le formatage",
                            keys,
                            format,
                        );
                        ui.menu_button(
                            (Icon::Command(FormatText).atom(), tr("Lignes et texte")),
                            |ui| {
                                for &(_, label, _, a) in text_view::COMMANDS {
                                    if let LineCommand(cmd) = a {
                                        item(
                                            ui,
                                            &mut action,
                                            a,
                                            label,
                                            keys,
                                            writable && cmd.enabled(t),
                                        );
                                    }
                                }
                            },
                        );
                        ui.menu_button(
                            (
                                Icon::Command(ConvertText).atom(),
                                tr("Transformer le texte"),
                            ),
                            |ui| {
                                if !t.text.visible {
                                    ui.label(small(say!(
                                        "Disponible en vue texte   {}" => "Available in text view   {}",
                                        keys.label(TextView)
                                    )));
                                }
                                for (i, &(_, label, _, a)) in
                                    text_view::TRANSFORMS.iter().enumerate()
                                {
                                    if matches!(i, 3 | 7 | 9) {
                                        ui.separator();
                                    }
                                    item(
                                        ui,
                                        &mut action,
                                        a,
                                        label,
                                        keys,
                                        writable && t.text.visible && caps.overwrite,
                                    );
                                }
                            },
                        );
                        ui.separator();
                        item(ui, &mut action, All, "Tout sélectionner", keys, true);
                        item(
                            ui,
                            &mut action,
                            Rectangle,
                            if t.columns.active() {
                                "Quitter le mode colonnes"
                            } else {
                                "Sélection rectangulaire"
                            },
                            keys,
                            true,
                        );
                        item(
                            ui,
                            &mut action,
                            Reverse,
                            "Permuter les extrémités",
                            keys,
                            t.cursor.anchor.is_some(),
                        );
                        ui.separator();
                        item(
                            ui,
                            &mut action,
                            Insert,
                            "Insertion / écrasement",
                            keys,
                            caps.can_insert() && writable,
                        );
                    });
                    header.menu(ui, "Recherche", |ui| {
                        self.toolbar
                            .menu_at(toolbar::Place::Search, ui, keys, t, &mut action);
                        item(ui, &mut action, Find, "Rechercher…", keys, true);
                        item(ui, &mut action, Replace, "Remplacer…", keys, true);
                        item(ui, &mut action, Next, "Suivant", keys, true);
                        item(ui, &mut action, Prev, "Précédent", keys, true);
                        item(ui, &mut action, Clear, "Effacer les résultats", keys, true);
                        ui.separator();
                        item(
                            ui,
                            &mut action,
                            FindFiles,
                            "Rechercher dans les fichiers…",
                            keys,
                            true,
                        );
                        item(
                            ui,
                            &mut action,
                            Constants,
                            "Rechercher des constantes…",
                            keys,
                            true,
                        );
                        item(
                            ui,
                            &mut action,
                            ExtractStrings,
                            "Extraire des chaînes…",
                            keys,
                            true,
                        );
                        item(
                            ui,
                            &mut action,
                            Expressions,
                            "Expressions régulières…",
                            keys,
                            true,
                        );
                        ui.separator();
                        item(ui, &mut action, Jump, "Aller à / sélectionner…", keys, true);
                        item(
                            ui,
                            &mut action,
                            Back,
                            "En arrière",
                            keys,
                            self.timeline.back(),
                        );
                        item(
                            ui,
                            &mut action,
                            Forward,
                            "En avant",
                            keys,
                            self.timeline.forward(),
                        );
                        ui.menu_button(
                            (Icon::Command(History).atom(), tr("Historique des sauts")),
                            |ui| self.timeline.menu(ui, &self.tabs, &mut action),
                        );
                        ui.menu_button((Icon::Command(Jump).atom(), tr("Navigation")), |ui| {
                            for &(id, label, _, command) in navigation::COMMANDS {
                                if matches!(
                                    id,
                                    "pointer-le" | "previous-run" | "select-word" | "pin-start"
                                ) {
                                    ui.separator();
                                }
                                item(ui, &mut action, command, label, keys, !t.doc.is_empty());
                            }
                        });
                    });
                    header.menu(ui, "Signets", |ui| {
                        self.toolbar
                            .menu_at(toolbar::Place::Marks, ui, keys, t, &mut action);
                        let valid = !t.cursor.selected_or_byte(t.doc.len()).is_empty();
                        item(ui, &mut action, Bookmark, "Ajouter un signet…", keys, valid);
                        item(
                            ui,
                            &mut action,
                            QuickMark,
                            "Basculer un signet rapide",
                            keys,
                            valid,
                        );
                        item(
                            ui,
                            &mut action,
                            NextMark,
                            "Signet suivant",
                            keys,
                            !t.book.empty(),
                        );
                        item(
                            ui,
                            &mut action,
                            PrevMark,
                            "Signet précédent",
                            keys,
                            !t.book.empty(),
                        );
                        ui.separator();
                        item(ui, &mut action, Bookmarks, "Liste des signets", keys, true);
                        item(
                            ui,
                            &mut action,
                            ImportMarks,
                            "Importer des signets…",
                            keys,
                            !t.doc.is_empty(),
                        );
                        for format in bookmarks::Format::ALL {
                            item(
                                ui,
                                &mut action,
                                ExportMarks(format),
                                format.title(),
                                keys,
                                !t.book.empty() && t.save.is_none(),
                            );
                        }
                        ui.separator();
                        if let Some(entry) = self.books.menu(ui) {
                            recent = Some(entry);
                            self.show_marks = true;
                            self.history = false;
                        }
                    });
                    header.menu(ui, "Affichage", |ui| {
                        self.toolbar
                            .menu_at(toolbar::Place::Display, ui, keys, t, &mut action);
                        item(
                            ui,
                            &mut action,
                            TextView,
                            if t.text.visible {
                                "Vue hexadécimale"
                            } else {
                                "Vue texte"
                            },
                            keys,
                            !t.doc.snapshot().has_gaps(),
                        );
                        item(
                            ui,
                            &mut action,
                            DecodeSelection,
                            "Sélection décodée",
                            keys,
                            true,
                        );
                        item(
                            ui,
                            &mut action,
                            OpenRange,
                            "Ouvrir la sélection dans un onglet",
                            keys,
                            t.cursor.selection(t.doc.len()).is_some(),
                        );
                        ui.separator();
                        item(ui, &mut action, Inspector, "Inspecteur", keys, true);
                        item(ui, &mut action, Structure, "Structure binaire", keys, true);
                        item(
                            ui,
                            &mut action,
                            MiniMap,
                            if self.layout.map.enabled {
                                "Masquer la mini-carte"
                            } else {
                                "Afficher la mini-carte"
                            },
                            keys,
                            true,
                        );
                        self.toolbar.menu(ui, &mut self.message);
                        ui.separator();
                        ui.menu_button((Icon::Grid.atom(), tr("Grille")), |ui| {
                            toolbar::grid_options(ui, &mut self.layout)
                        });
                        item(
                            ui,
                            &mut action,
                            Pages,
                            if t.grid.pages.enabled {
                                "Masquer la pagination"
                            } else {
                                "Pagination de la grille…"
                            },
                            keys,
                            !t.text.visible,
                        );
                        item(ui, &mut action, SetBase, "Adresses affichées…", keys, true);
                        item(
                            ui,
                            &mut action,
                            CharacterSets,
                            "Tables de caractères…",
                            keys,
                            true,
                        );
                        item(
                            ui,
                            &mut action,
                            LoadTable,
                            "Charger une table de décodage…",
                            keys,
                            true,
                        );
                        ui.separator();
                        let title = self.profiles.label(t).map_or_else(
                            || "Éditer en tant que…".into(),
                            |name| say!("Éditer en tant que · {name}…" => "Edit as · {name}…"),
                        );
                        item(ui, &mut action, ProfileSettings, title, keys, true);
                        item(
                            ui,
                            &mut action,
                            ColorRules,
                            "Règles de couleur…",
                            keys,
                            true,
                        );
                        item(
                            ui,
                            &mut action,
                            AppearanceSettings,
                            "Apparence…",
                            keys,
                            true,
                        );
                        ui.separator();
                        self.spaces.menu(ui);
                        item(
                            ui,
                            &mut action,
                            WorkspaceSettings,
                            "Espaces de travail…",
                            keys,
                            true,
                        );
                        item(
                            ui,
                            &mut action,
                            Fullscreen,
                            if self.appearance.is_fullscreen() {
                                "Quitter le plein écran"
                            } else {
                                "Plein écran"
                            },
                            keys,
                            true,
                        );
                    });
                    header.menu(ui, "Outils", |ui| {
                        self.toolbar
                            .menu_at(toolbar::Place::Tools, ui, keys, t, &mut action);
                        item(
                            ui,
                            &mut action,
                            Palette,
                            "Palette de commandes…",
                            keys,
                            true,
                        );
                        ui.separator();
                        item(ui, &mut action, Compare, "Comparaison binaire", keys, true);
                        item(
                            ui,
                            &mut action,
                            PrevDiff,
                            "Écart précédent",
                            keys,
                            self.comparison.visible(),
                        );
                        item(
                            ui,
                            &mut action,
                            NextDiff,
                            "Écart suivant",
                            keys,
                            self.comparison.visible(),
                        );
                        item(
                            ui,
                            &mut action,
                            CompareThree,
                            "Comparer trois documents",
                            keys,
                            true,
                        );
                        item(
                            ui,
                            &mut action,
                            Relocate,
                            "Reporter des modifications",
                            keys,
                            true,
                        );
                        for (command, label) in [
                            (PrevChange, "Changement précédent"),
                            (NextChange, "Changement suivant"),
                            (PrevPlace, "Position précédente dans C"),
                            (NextPlace, "Position suivante dans C"),
                        ] {
                            let enabled = self.relocation.visible();
                            item(ui, &mut action, command, label, keys, enabled);
                        }
                        ui.separator();
                        item(
                            ui,
                            &mut action,
                            Identify,
                            "Format et modèles suggérés",
                            keys,
                            true,
                        );
                        item(
                            ui,
                            &mut action,
                            Analyse,
                            "Fréquences et entropie",
                            keys,
                            !t.doc.is_empty(),
                        );
                        item(
                            ui,
                            &mut action,
                            Checksums,
                            "Sommes de contrôle et empreintes",
                            keys,
                            true,
                        );
                        item(
                            ui,
                            &mut action,
                            Instructions,
                            "Désassemblage…",
                            keys,
                            !t.doc.is_empty(),
                        );
                        item(
                            ui,
                            &mut action,
                            Visualize,
                            "Visualiser les octets…",
                            keys,
                            true,
                        );
                        ui.separator();
                        ui.menu_button(
                            (Icon::Command(Models).atom(), tr("Modèles et scripts")),
                            |ui| {
                                item(ui, &mut action, Models, "Modèles binaires", keys, true);
                                item(ui, &mut action, RunModel, "Appliquer le modèle", keys, true);
                                item(ui, &mut action, Scripts, "Scripts 010", keys, true);
                                item(
                                    ui,
                                    &mut action,
                                    Launchers,
                                    "Mes modèles et scripts",
                                    keys,
                                    true,
                                );
                                item(
                                    ui,
                                    &mut action,
                                    Catalogue,
                                    "Catalogue de ressources",
                                    keys,
                                    true,
                                );
                            },
                        );
                        ui.separator();
                        item(ui, &mut action, Calculate, "Calculatrice…", keys, true);
                        ui.menu_button(
                            (
                                Icon::Command(Converter(converters::Kind::ALL[0])).atom(),
                                tr("Convertisseurs"),
                            ),
                            |ui| {
                                for kind in converters::Kind::ALL {
                                    item(
                                        ui,
                                        &mut action,
                                        Converter(kind),
                                        kind.title(),
                                        keys,
                                        true,
                                    );
                                }
                            },
                        );
                        item(ui, &mut action, DataGraph, "Graphe de données", keys, true);
                        ui.separator();
                        item(
                            ui,
                            &mut action,
                            Network,
                            "Requêtes HTTP et TCP…",
                            keys,
                            true,
                        );
                        item(ui, &mut action, Wikipedia, "Wikipédia…", keys, true);
                        ui.separator();
                        item(
                            ui,
                            &mut action,
                            Programs,
                            "Programmes externes…",
                            keys,
                            true,
                        );
                        ui.menu_button(
                            (Icon::Command(RustModules).atom(), tr("Extensions")),
                            |ui| {
                                item(ui, &mut action, RustModules, "Extensions Rust", keys, true);
                                item(
                                    ui,
                                    &mut action,
                                    ManageExtensions,
                                    "Gérer les extensions…",
                                    keys,
                                    true,
                                );
                            },
                        );
                        ui.separator();
                        item(
                            ui,
                            &mut action,
                            Settings,
                            "Paramètres généraux…",
                            keys,
                            true,
                        );
                    });
                    header.menu(ui, "Projet", |ui| {
                        let ready = !self.projects.busy();
                        item(ui, &mut action, Projects, "Explorateur", keys, true);
                        ui.separator();
                        item(
                            ui,
                            &mut action,
                            NewProject,
                            "Créer depuis la session…",
                            keys,
                            ready,
                        );
                        item(
                            ui,
                            &mut action,
                            OpenProject,
                            "Ouvrir un projet…",
                            keys,
                            ready,
                        );
                        self.projects
                            .menu(ui, &mut project_command, t.source_path().is_some());
                    });
                    header.menu(ui, "Fenêtre", |ui| {
                        item(
                            ui,
                            &mut action,
                            Activity,
                            "Tâches en arrière-plan",
                            keys,
                            true,
                        );
                        item(
                            ui,
                            &mut action,
                            Diagnostics,
                            "Journal de diagnostic",
                            keys,
                            true,
                        );
                        if !self.home.visible() {
                            self.spaces.panel_windows(ui, &panels);
                        }
                        ui.separator();
                        self.views
                            .menu(ui, &self.tabs, self.active, keys, &mut action)
                    });
                    header.menu(ui, "Aide", |ui| {
                        item(ui, &mut action, Learning, "Visite guidée", keys, true);
                        self.learning.mode(ui);
                        ui.separator();
                        self.home.menu(ui, keys, &mut action);
                    });
                    self.toolbar
                        .menu_at(toolbar::Place::Main, ui, keys, t, &mut action);
                    if self.views.palette_in_title() {
                        interface::Header::palette(ui, keys, &mut action);
                    }
                });
            });
        let area = ctx.content_rect();
        let top = ui.available_rect_before_wrap().top();
        crate::learning::mark(
            &ctx,
            crate::learning::Spot::MenuBar,
            Rect::from_min_max(area.min, pos2(area.right(), top)),
        );
        let mut clicked = None;
        if self.learning.simple() {
            self.learning.toolbar(ui, t, keys, &mut clicked);
        } else if let Some(selected) =
            self.toolbar
                .show(ui, t, &mut self.layout, self.inspector, self.search, keys)
        {
            clicked = Some(selected);
        }
        // The highlighted search button also closes the bar. The keyboard
        // shortcut keeps moving the focus back to the query.
        if clicked == Some(Find) && self.search && !self.search_timer.hidden() {
            self.search = false;
        } else if clicked.is_some() {
            action = clicked;
        }
        if self.startup.safe_profile.is_some() {
            Panel::top("safe-mode").frame(strip(colors().row)).show(ui,|ui|{
                ui.horizontal_wrapped(|ui|{
                    ui.colored_label(colors().warning,tr("Mode de secours"));
                    ui.label(tr("Préférences temporaires · Exécution automatique des modèles désactivée"));
                });
            });
        }
        let bottom = ui.available_rect_before_wrap().top();
        crate::learning::mark(
            &ctx,
            crate::learning::Spot::Toolbar,
            Rect::from_min_max(pos2(area.left(), top), pos2(area.right(), bottom)),
        );
        self.services_notice(ui);
        if self.home.visible() {
            if let Some(reserved) = self.appearance.scale_width() {
                let mut zoom = None;
                Panel::bottom("home-scale")
                    .frame(strip(colors().panel))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let gap = ui.spacing().item_spacing.x;
                            ui.add_space((ui.available_width() - reserved + gap).max(0.));
                            zoom = self.appearance.scale(ui);
                        });
                    });
                if let Some(zoom) = zoom
                    && let Err(e) = self.appearance.set_zoom(ui.ctx(), zoom)
                {
                    self.message = e.to_string();
                }
            }
            self.welcome(ui, &mut action, &mut project_command);
            if let Some(command) = project_command {
                if let Err(e) = self.project_command(command) {
                    self.message = e.to_string();
                }
                ctx.request_repaint();
            }
            self.panel_actions(&ctx, raw, recent, action);
            return;
        }
        self.main_tabs(ui, &mut action);
        let keys = &self.keys;
        let mut identification = None;
        let mut model_command = None;
        let t = &mut self.tabs[self.active];
        self.catalogue.suggest(ui, t, &mut self.message);
        if let Some(source) = &t.section {
            Panel::top("range-source")
                .frame(strip(colors().panel))
                .show(ui, |ui| {
                    if source.show(ui) {
                        action = Some(RangeSource);
                    }
                });
        }
        if t.grid.pages.enabled && !t.text.visible {
            Panel::top("grid-pages")
                .frame(strip(colors().panel))
                .show(ui, |ui| {
                    t.grid
                        .pages
                        .show(ui, &mut t.cursor, t.doc.len(), t.base, &mut self.message);
                });
        }
        if let Some(map) = &t.mapping {
            Panel::top("mapping")
                .frame(strip(colors().panel))
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.colored_label(colors().accent, map.format.label());
                        ui.separator();
                        ui.label(mono(format!("{} o", map.byte_count), colors().text));
                        ui.label(small(tr("mappés")));
                        ui.separator();
                        let n = map.regions.len();
                        let idx = map.regions.partition_point(|r| r.end <= t.cursor.pos);
                        let current = map.regions.get(idx).filter(|r| r.contains(&t.cursor.pos));
                        let name = if let Some(r) = current {
                            say!(
                                "Région {} / {n}     0x{:08X} – 0x{:08X}" => "Region {} / {n}     0x{:08X} – 0x{:08X}",
                                idx + 1,
                                t.base.display(r.start),
                                t.base.display(r.end - 1)
                            )
                        } else {
                            say!("Hors région  ·  {n} régions" => "Outside regions  ·  {n} regions")
                        };
                        let mut jump = None;
                        ComboBox::from_id_salt("region")
                            .selected_text(mono(name, colors().text))
                            .width(340.)
                            .show_ui(ui, |ui| {
                                ui.set_min_width(328.);
                                ScrollArea::vertical().max_height(240.).show_rows(
                                    ui,
                                    25.,
                                    n,
                                    |ui, range| {
                                        for i in range {
                                            let r = &map.regions[i];
                                            let text = format!(
                                                "{:>3}   0x{:08X} – 0x{:08X}   {} o",
                                                i + 1,
                                                t.base.display(r.start),
                                                t.base.display(r.end - 1),
                                                r.end - r.start
                                            );
                                            if ui
                                                .selectable_label(
                                                    current.is_some() && idx == i,
                                                    mono(text, colors().text),
                                                )
                                                .clicked()
                                            {
                                                jump = Some(i);
                                                ui.close();
                                            }
                                        }
                                    },
                                );
                            });
                        for (a, tip, target) in [
                            (Prev, tr("Région précédente"), idx.checked_sub(1)),
                            (
                                Next,
                                tr("Région suivante"),
                                Some(idx + usize::from(current.is_some())).filter(|&i| i < n),
                            ),
                        ] {
                            if icons::Icon::Command(a)
                                .button(ui, "", tip, 14., target.is_some(), false)
                                .clicked()
                            {
                                jump = target;
                            }
                        }
                        if let Some(i) = jump {
                            t.cursor.go(map.regions[i].start, false, t.doc.len());
                            t.reason = Some("Région");
                        }
                        ui.label(small(tr("--  adresse non mappée")));
                    });
                });
        }
        if t.doc.following() {
            Panel::top("live-file")
                .frame(strip(colors().surface))
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.colored_label(colors().value, tr("Suivi en direct"));
                        ui.separator();
                        if let Some(message) = &t.follow_error {
                            ui.colored_label(
                                colors().warning,
                                say!("Dernière version connue · {message}" => "Last known version · {message}"),
                            );
                        } else {
                            ui.label(small(tr("Lecture seule · vérification chaque seconde")));
                            ui.label(mono(say!("{} octets" => "{} bytes", t.doc.len()), colors().text));
                        }
                        if ui.button(tr("Arrêter le suivi")).clicked() {
                            action = Some(FollowFile);
                        }
                    });
                });
        }
        if t.external && !t.doc.following() && !t.ignored && t.save.is_none() {
            Panel::top("changed").frame(strip(colors().surface)).show(ui,|ui|{
                ui.horizontal_wrapped(|ui|{
                    ui.colored_label(colors().warning,tr("Le fichier sur disque a changé. Les données affichées peuvent être périmées."));
                    if ui.button(tr("Recharger…")).clicked(){action=Some(Reload);}
                    if ui.button(tr("Ignorer")).clicked(){t.ignored=true;}
                });
            });
        }
        if !self.message.is_empty() {
            Panel::top("message")
                .frame(strip(colors().surface))
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("×").clicked() {
                            self.message.clear();
                        }
                        ui.colored_label(colors().warning, &self.message);
                    });
                });
        }
        if t.search.job.is_some()
            || t.save.is_some()
            || self.import.is_some()
            || t.nav.job.is_some()
        {
            Panel::top("progress")
                .frame(strip(colors().panel))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if let Some(j) = &self.import {
                            progress(ui, "Import", j);
                        }
                        if let Some(j) = &t.save {
                            progress(
                                ui,
                                if t.loading {
                                    tr("Chargement en mémoire")
                                } else {
                                    "Écriture"
                                },
                                j,
                            );
                        }
                        if let Some(j) = &t.nav.job {
                            progress(ui, "Navigation", j);
                        }
                        if let Some(j) = &t.search.job {
                            progress(ui, "Recherche", j);
                        }
                    });
                });
        }
        let mut zoom = None;
        let status = Panel::bottom("status")
            .frame(strip(colors().panel))
            .show(ui, |ui| {
                let reserved = self.appearance.scale_width();
                let mut bar = status::Bar {
                    tasks: &mut self.tasks,
                    keys,
                    clipboard: &mut self.clipboard,
                    layout: &mut self.layout,
                    message: &mut self.message,
                    files: &mut self.files,
                    journal_available: self.recovery.root.is_some(),
                };
                let Some(reserved) = reserved else {
                    return bar.show(ui, t, &mut action);
                };
                ui.horizontal_top(|ui| {
                    let width = (ui.available_width() - reserved).max(0.);
                    ui.allocate_ui_with_layout(
                        vec2(width, 0.),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.set_width(width);
                            bar.show(ui, t, &mut action);
                        },
                    );
                    let left = ui.cursor().min;
                    zoom = self.appearance.scale(ui);
                    crate::learning::mark(
                        ui.ctx(),
                        crate::learning::Spot::Scale,
                        Rect::from_min_max(left, ui.min_rect().right_bottom()),
                    );
                });
            });
        crate::learning::mark(
            ui.ctx(),
            crate::learning::Spot::Status,
            status.response.rect,
        );
        if let Some(zoom) = zoom
            && let Err(e) = self.appearance.set_zoom(ui.ctx(), zoom)
        {
            self.message = e.to_string();
        }
        if t.columns.active() {
            Panel::bottom("columns")
                .frame(strip(colors().surface))
                .show(ui, |ui| {
                    t.columns.show(
                        ui,
                        &mut action,
                        t.save.is_none() && t.doc.capabilities().editable(),
                    );
                });
        }
        let editor = self.appearance.editor();
        if t.nav.visible {
            let bar = editor
                .bar("navigate")
                .show(ui, |ui| navigation::panel(ui, t, &mut self.message));
            crate::learning::mark(ui.ctx(), crate::learning::Spot::Jump, bar.response.rect);
            if t.nav
                .timer
                .update(&bar.response, editor, t.nav.pinned || t.nav.job.is_some())
            {
                t.nav.visible = false;
            }
        }
        t.search.sync(&t.cursor);
        if self.search_timer.visible(
            editor,
            self.search,
            self.focus_search || t.search.pending.is_some(),
        ) {
            let bar = editor.bar("search").show(ui, |ui| {
                if let Some(a) = find::controls(
                    keys,
                    ui,
                    t,
                    &mut self.search,
                    &mut self.focus_search,
                    &mut self.message,
                ) {
                    action = Some(a);
                }
            });
            crate::learning::mark(ui.ctx(), crate::learning::Spot::Search, bar.response.rect);
            self.search_timer.update(
                &bar.response,
                editor,
                t.search.job.is_some() || t.search.pending.is_some(),
            );
        }
        {
            let t = &mut self.tabs[self.active];
            t.structure.focus = None;
            t.structure.parent = None;
            t.expressions.active = self.text_search == Some(Expressions);
        }
        for slot in panels {
            use workspace::Kind as K;
            self.spaces.draw(ui, slot, |ui| match slot.kind {
                K::Identification => {
                    identification = self.tabs[self.active].detection.show(ui, &self.library)
                }
                K::Models => {
                    model_command = self.models.show(
                        ui,
                        &self.tabs,
                        &self.files,
                        &self.library,
                        &keys.label(RunModel),
                    )
                }
                K::Comparison => self.comparison.panel(
                    ui,
                    &mut self.tabs,
                    &mut self.active,
                    &mut action,
                    &mut self.message,
                ),
                K::Relocation => self.relocation.panel(
                    ui,
                    &mut self.tabs,
                    &mut self.active,
                    &mut action,
                    &mut self.message,
                ),
                K::Explorer => {
                    if let Some(c) = self.projects.panel(
                        ui,
                        &self.tabs,
                        self.active,
                        &self.files,
                        &self.books,
                        &mut action,
                    ) {
                        project_command = Some(c);
                    }
                }
                K::Inspector => {
                    let t = &mut self.tabs[self.active];
                    if let Some(origin) = &t.structure.origin
                        && let Some(cmd) = origin.show(ui, t.structure.visible)
                    {
                        model_command = Some(cmd);
                    }
                    let result = if t.structure.visible {
                        Ok(structure::show(
                            ui,
                            t,
                            &mut self.favorites,
                            &mut action,
                            &mut self.message,
                        ))
                    } else {
                        inspector::show(ui, t)
                    };
                    match result {
                        Ok(Some(dialog)) => self.prompt = Some(dialog.into()),
                        Ok(None) => {}
                        Err(e) => self.message = e.to_string(),
                    }
                }
                K::Analysis => analysis::show(ui, &mut self.tabs[self.active], &mut self.message),
                K::TextSearch => {
                    let t = &mut self.tabs[self.active];
                    let mut visible = true;
                    if self.text_search == Some(Expressions) {
                        expressions::show(ui, t, &mut visible, &mut self.message);
                    } else if self.text_search == Some(Constants) {
                        crate::constants::show(ui, t, &mut visible);
                    } else {
                        strings::show(ui, t, &mut visible, &mut self.message);
                    }
                    if !visible {
                        self.text_search = None;
                    }
                }
                K::Bookmarks => {
                    if let Some(dialog) = bookmarks::panel(
                        ui,
                        &mut self.tabs[self.active],
                        &mut self.show_marks,
                        &mut self.message,
                        &mut action,
                    ) {
                        self.prompt = Some(dialog.into());
                    }
                }
                K::History => {
                    if history(ui, &mut self.tabs[self.active]) {
                        self.history = false;
                    }
                }
                K::Results => {
                    let t = &mut self.tabs[self.active];
                    if t.search.report.is_some() {
                        substitution::show(ui, t)
                    } else {
                        results(ui, t, &mut action, keys, &mut self.message)
                    }
                }
            });
        }
        let t = &mut self.tabs[self.active];
        t.rules.show(ui, t.id, t.base);
        self.mini.panel(ui, t, &mut self.layout.map);
        self.editors(ui, &mut action);
        self.mini.edge(ui, &mut self.layout.map);
        if let Some(a) = self
            .models
            .debug_window(&ctx, ui.is_enabled(), &self.keys, &self.tabs)
        {
            action = Some(a);
        }
        if let Some(path) = self
            .models
            .repository
            .show(&ctx, ui.is_enabled(), &self.tabs)
        {
            self.open_with(path, self.files.options().opening);
        }
        let t = &mut self.tabs[self.active];
        #[cfg(target_os = "linux")]
        if let Some(event) = t.primary.take()
            && let Err(e) = self
                .clipboard
                .primary(event, t, &mut self.transfer, &self.layout)
        {
            self.message = e.to_string();
        }
        if let Some(text) = t.structure.copy.take()
            && let Err(e) = self.clipboard.set_text(&ctx, text)
        {
            self.message = e.to_string();
        }
        if let Some(command) = project_command {
            if let Err(e) = self.project_command(command) {
                self.message = say!("Projet — {e}" => "Project — {e}");
            }
            ctx.request_repaint();
        }
        if let Err(e) = self.apply_model_pick() {
            self.message = e.to_string();
        }
        if let Some(command) = model_command {
            if let Err(e) = self.model_command(command) {
                self.message = e.to_string();
            }
            ctx.request_repaint();
        }
        if let Some(choice) = identification {
            if let Err(e) = self.choose_model(choice) {
                self.message = e.to_string();
            }
            ctx.request_repaint();
        }
        self.panel_actions(&ctx, raw, recent, action);
    }
    fn panel_actions(
        &mut self,
        ctx: &Context,
        raw: Vec<PathBuf>,
        recent: Option<preferences::Recent>,
        action: Option<Action>,
    ) {
        for path in raw {
            self.open_with(path, self.files.options().opening);
        }
        if let Some(entry) = recent {
            if entry.mapped {
                self.import_file(entry.path);
            } else {
                self.open_with(entry.path, self.files.options().opening);
            }
            ctx.request_repaint();
        }
        if let Some(a) = action {
            self.run(a, ctx);
        }
    }
}
pub(super) fn progress<T: Send + 'static>(ui: &mut Ui, title: &str, j: &Job<T>) {
    if let Some(label) = &j.finishing_label {
        ui.spinner();
        ui.label(tr(label));
        return;
    }
    ui.label(tr(title));
    ui.add(
        ProgressBar::new(j.percent() as f32 / 100.)
            .desired_width(150.)
            .show_percentage(),
    );
    if ui.button(tr("Annuler")).clicked() {
        j.cancel();
    }
}
fn results(
    ui: &mut Ui,
    t: &mut Tab,
    action: &mut Option<Action>,
    keys: &shortcuts::Keys,
    message: &mut String,
) {
    use crate::find::actions;
    let mut command = None;
    use tab::Search;
    const PAGE: u64 = Search::ROWS_PER_PAGE;
    let search = &mut t.search;
    let total = search.hits.len();
    let pages = total.div_ceil(PAGE);
    ui.horizontal_wrapped(|ui| {
        ui.strong("Occurrences");
        search.keep_button(ui);
        let encoding = actions::fixed_encoding(
            search.settings.resolve(&search.query, search.big).0,
            t.text.encoding,
        );
        command = actions::menu(
            ui,
            t.save.is_none() && t.doc.capabilities().can_delete(),
            total < search.hits.total(),
            search.scope.is_some(),
            encoding,
        );
        if search.replace {
            crate::substitution::pick_all(ui, &mut search.included, total);
        }
        if let Some(ranking) = &search.hits.ranking {
            let n = ranking.best.len() as u64;
            let label = if n < search.hits.total() {
                say!("{n} meilleurs scores" => "{n} best scores")
            } else {
                tr("Par score").to_owned()
            };
            for (by_address, label) in [(false, label.as_str()), (true, tr("Par adresse"))] {
                if ui
                    .selectable_value(&mut search.by_address, by_address, label)
                    .changed()
                {
                    search.scroll = true;
                }
            }
        }
        if total < search.hits.total() {
            ui.colored_label(
                colors().warning,
                say!("{} sur {} · export limité" => "{} of {} · limited export", total, search.hits.total()),
            );
        }
        ui.label(small(say!(
            "{} {} par résultat" => "{} {} per result",
            search.width,
            if search.width == 1 { tr("octet") } else { tr("octets") }
        )));
        if pages > 1 && search.ranking().is_none() {
            ui.separator();
            let mut page = search.page + 1;
            if ui
                .add_enabled(page > 1, Button::new("‹"))
                .on_hover_text(tr("Page précédente"))
                .clicked()
            {
                page -= 1;
            }
            ui.label(small(tr("Page")));
            ui.add(
                DragValue::new(&mut page)
                    .range(1..=pages)
                    .update_while_editing(false),
            );
            ui.label(small(format!("/ {pages}")));
            if ui
                .add_enabled(page < pages, Button::new("›"))
                .on_hover_text(tr("Page suivante"))
                .clicked()
            {
                page += 1;
            }
            if page != search.page + 1 {
                search.jump(&mut t.cursor, (page - 1) * PAGE);
                t.reason = Some(tr("Page de résultats"));
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_enabled_ui(t.save.is_none(), |ui| {
                ui.menu_button(tr("Exporter…"), |ui| {
                    for format in export::Format::ALL {
                        item(
                            ui,
                            action,
                            ExportResults(format),
                            format.label(),
                            keys,
                            true,
                        );
                    }
                });
            });
        });
    });
    let ranked = search.ranking().map(|r| r.best.len());
    let base = search.page * PAGE;
    let count = ranked.unwrap_or((total - base).min(PAGE) as usize);
    let height = ui.spacing().interact_size.y;
    let mut list = ScrollArea::vertical().id_salt(("results", search.page, ranked.is_some()));
    let current = search.ranked_at(&t.cursor);
    if std::mem::take(&mut search.scroll)
        && let Some(row) = if ranked.is_some() {
            current
        } else {
            search.index.map(|i| (i % PAGE) as usize)
        }
    {
        list = list.vertical_scroll_offset(
            row.saturating_sub(1) as f32 * (height + ui.spacing().item_spacing.y),
        );
    }
    let digits = format!("{:08X}", t.base.max(t.doc.len())).len();
    let row_digits = total.to_string().len().max(3);
    let columns = ((ui.available_width() / 8.7) as usize).saturating_sub(
        digits + row_digits + 14 + if search.hits.ranking.is_some() { 9 } else { 0 },
    ) / 4;
    let columns = columns.clamp(1, 16) as u64;
    list.show_rows(ui, height, count, |ui, range| {
        for row in range {
            // Un résultat classé au-delà d’une liste limitée n’a pas de rang par adresse.
            let (i, pos, score) = if let Some(ranking) = search.ranking() {
                let (pos, errors) = ranking.best[row];
                let rank = search.hits.predecessor(pos).filter(|r| r.1 == pos);
                (rank.map(|r| r.0), pos, Some(ranking.percent(errors)))
            } else {
                let i = base + row as u64;
                let Some(pos) = search.hits.get(i) else {
                    continue;
                };
                let score = search.hits.ranking.as_ref().and_then(|r| {
                    let found = r.best.iter().find(|b| b.0 == pos)?;
                    Some(r.percent(found.1))
                });
                (Some(i), pos, score)
            };
            let score = if search.hits.ranking.is_some() {
                score.map_or_else(
                    || format!("{:>9}", ""),
                    |s| format!("   {:>4.0} %", s.floor()),
                )
            } else {
                String::new()
            };

            let preview = t
                .doc
                .snapshot()
                .preview(pos, columns)
                .map(|data| {
                    let ascii: String = data
                        .iter()
                        .map(|&v| {
                            if (32..=126).contains(&v) {
                                v as char
                            } else {
                                '·'
                            }
                        })
                        .collect();
                    format!(
                        "{:<width$}    {ascii}",
                        hex_string(&data),
                        width = columns as usize * 3 - 1
                    )
                })
                .unwrap_or_else(|_| tr("Lecture impossible").into());
            let entry = format!(
                "{:>row_digits$}{score}   0x{:0digits$X}    {preview}",
                if ranked.is_some() {
                    row as u64 + 1
                } else {
                    base + row as u64 + 1
                },
                t.base.display(pos)
            );
            let selected = if ranked.is_some() {
                current == Some(row)
            } else {
                search.index == i
            };
            let (r, response) = ui
                .horizontal(|ui| {
                    if search.replace
                        && let Some(i) = i
                    {
                        crate::substitution::pick(ui, &mut search.included, i);
                    }
                    ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click())
                })
                .inner;
            let p = ui.painter_at(r);
            if selected || response.hovered() {
                p.rect_filled(
                    r,
                    4.,
                    if selected {
                        colors().selection
                    } else {
                        colors().surface
                    },
                );
            }
            p.text(
                r.left_center() + vec2(8., 0.),
                Align2::LEFT_CENTER,
                entry,
                FontId::monospace(14.),
                if selected {
                    colors().accent
                } else {
                    colors().text
                },
            );
            if response.clicked() {
                match i {
                    Some(i) if ranked.is_none() => search.jump(&mut t.cursor, i),
                    _ => search.jump_ranked(&mut t.cursor, row),
                }
                t.reason = Some(tr("Résultat"));
                search.scroll = false;
            }
        }
    });
    if let Some(cmd) = command {
        let list = actions::Results::fixed(&t.search);
        cmd.execute(t, list, message);
    }
}

fn history(ui: &mut Ui, tab: &mut Tab) -> bool {
    let mut close = false;
    let current = tab.doc.history_index();
    let count = tab.doc.history_len();
    let mut target = None;
    ui.horizontal(|ui| {
        ui.strong(tr("Historique"));
        ui.label(small(
            say!("Étape {current} sur {}" => "Step {current} of {}", count - 1),
        ));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            close = ui
                .button("×")
                .on_hover_text(tr("Fermer l’historique"))
                .clicked();
            ui.label(small(tr(
                "Clic pour localiser  ·  Double-clic pour revenir à une étape",
            )));
        });
    });
    let row = ui.spacing().interact_size.y;
    let id = ui.scope_id().with("current-history");
    let last = ui.data_mut(|d| d.get_temp::<usize>(id));
    let mut list = ScrollArea::vertical().id_salt("versions");
    if last != Some(current) {
        ui.data_mut(|d| d.insert_temp(id, current));
        list = list.vertical_scroll_offset(
            (current.saturating_sub(2)) as f32 * (row + ui.spacing().item_spacing.y),
        );
    }
    list.show_rows(ui, row, count, |ui, range| {
        for i in range {
            let step = tab.doc.history_step(i).unwrap();
            let status = if step.saved {
                tr("Enregistré")
            } else if i > current {
                tr("Annulé")
            } else {
                ""
            };
            let (name, addr, details) = if let Some(edit) = step.edit {
                (
                    tr(edit.label),
                    format!("0x{:08X}", tab.base.display(edit.offset)),
                    say!(
                        "{} octets retirés, {} octets ajoutés" => "{} bytes removed, {} bytes added",
                        edit.removed, edit.added
                    ),
                )
            } else {
                (
                    tr("État initial"),
                    String::new(),
                    tr("Avant la première modification").to_owned(),
                )
            };
            let text = format!("{i:>4}    {addr:12}  {name:<27} {status}");
            let color = if i == current {
                colors().accent
            } else if i > current {
                colors().muted
            } else {
                colors().text
            };
            let response = ui
                .selectable_label(i == current, mono(text, color))
                .on_hover_text(details);
            if response.clicked() {
                target = Some((i, response.double_clicked()));
            }
        }
    });
    if let Some((i, restore)) = target {
        if restore && tab.save.is_none() && !tab.doc.locked() {
            let _ = tab.doc.restore(i);
        }
        let len = tab.doc.len();
        if let Some(edit) = tab.doc.history_step(i).and_then(|s| s.edit) {
            let width = if i <= tab.doc.history_index() {
                edit.added
            } else {
                edit.removed
            };
            let start = edit.offset.min(len);
            tab.cursor
                .select(start..start.saturating_add(width).min(len));
        } else {
            tab.cursor.go(0, false, len);
        }
        tab.invalidate();
        ui.ctx().request_repaint();
    }
    close
}
