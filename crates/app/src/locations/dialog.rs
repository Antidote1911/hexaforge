use super::*;
use crate::interface::say;
use crate::interface::tr;

macro_rules! dialogs {
    ($($kind:ident => $name:literal),+ $(,)?) => {
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub(crate) enum Kind { $($kind),+ }
        impl Kind {
            pub const ALL: &'static [Self] = &[$(Self::$kind),+];
            pub fn label(self) -> &'static str {
                match self { $(Self::$kind => tr($name)),+ }
            }
        }
    };
}

dialogs! {
    Open => "Ouvrir des fichiers",
    EraseFile => "Choisir un fichier à effacer",
    ProgramFile => "Choisir un programme externe",
    DotnetScript => "Choisir un script .NET",
    ProgramDirectory => "Choisir le dossier de travail d’un programme",
    OpenRaw => "Ouvrir sans import automatique",
    Save => "Enregistrer sous",
    Copy => "Enregistrer une copie",
    Selection => "Enregistrer la sélection",
    Insert => "Insérer un fichier",
    ImportImage => "Importer Intel HEX ou Motorola",
    ExportImage => "Exporter Intel HEX ou Motorola",
    ImportText => "Importer du texte",
    ExportText => "Exporter dans un autre format",
    Report => "Exporter un rapport Markdown",
    Pdf => "Créer un PDF",
    Results => "Exporter des résultats",
    Table => "Exporter le tableau de valeurs",
    Bookmarks => "Importer des signets",
    Patch => "Importer un correctif",
    Modified => "Importer les différences",
    ExportPatch => "Exporter un correctif",
    Search => "Rechercher dans un dossier",
    ReadGraph => "Importer un graphe de données",
    WriteGraph => "Exporter un graphe de données",
    ReadHits => "Importer des résultats CSV",
    SaveHits => "Exporter des résultats multifichiers",
    Constants => "Charger un catalogue de constantes",
    Charset => "Importer une table de caractères",
    Thingy => "Charger une table Thingy",
    ReadList => "Importer une liste de ressources",
    WriteList => "Exporter une liste de ressources",
    ListFolder => "Choisir le dossier de la liste",
    CatalogueFile => "Ouvrir un catalogue ou un paquet",
    ResourceFile => "Choisir une ressource à partager",
    WritePackage => "Exporter un paquet de ressources",
    Model => "Ouvrir un modèle",
    MagicBase => "Charger des bases Magic",
    YaraRules => "Charger des règles YARA",
    ModelLibrary => "Choisir le dossier de modèles",
    Repository => "Choisir le dépôt de modèles",
    Syntax => "Charger un modèle de coloration",
    Architecture => "Charger une architecture JSON",
    Grammars => "Choisir les grammaires Tree-sitter",
    ReadProject => "Ouvrir un projet",
    SaveProject => "Enregistrer un projet",
    FolderProject => "Ouvrir un dossier comme projet",
    ProjectFiles => "Ajouter des fichiers au projet",
    ReplaceSource => "Remplacer une source",
    Target => "Réassocier une analyse",
    Sync => "Ajouter un dossier synchronisé",
    Root => "Changer la racine de l’explorateur",
    Bundle => "Exporter une copie autonome",
    Xml => "Copier la définition XML",
    ProjectExport => "Exporter vers 010 Editor",
    Legacy => "Charger un ancien projet ImHex",
    Migration => "Choisir le dossier de migration",
    Locate => "Relocaliser une ancienne source",
    ImportSpace => "Importer un espace de travail",
    ExportSpace => "Exporter un espace de travail",
    ThemeIn => "Importer un thème",
    ThemeOut => "Exporter un thème",
    Font => "Choisir une police",
    ProfileFont => "Choisir la police d’un profil",
    Association => "Associer un fichier au profil",
    StyleIn => "Importer des profils de formatage",
    StyleOut => "Exporter des profils de formatage",
    Backup => "Choisir le dossier des sauvegardes",
    Cache => "Choisir le dossier du cache",
    PreferencesIn => "Importer des préférences",
    PreferencesOut => "Exporter des préférences",
    Directory => "Choisir un dossier de préférences",
}

pub(crate) struct Dialog {
    kind: Kind,
    inner: rfd::FileDialog,
    suggested: Option<PathBuf>,
}

impl Kind {
    pub fn dialog(self) -> Dialog {
        Dialog {
            kind: self,
            inner: rfd::FileDialog::new(),
            suggested: None,
        }
    }

    fn remember(self, folder: Option<&Path>) {
        let Some(folder) = folder else { return };
        STATE.with_borrow_mut(|s| {
            if s.settings
                .dialogs
                .get(&self)
                .is_some_and(|r| r.start == Start::Last)
                && s.context.last.get(&self).is_none_or(|old| old != folder)
            {
                s.context.last.insert(self, folder.to_owned());
                if let Err(e) = super::save_last(&s.context.last) {
                    s.context.error = Some(say!("Dernier dossier non enregistré — {e}" => "Last folder not saved — {e}"));
                }
            }
        });
    }
}

impl Dialog {
    pub fn add_filter(mut self, name: impl Into<String>, extensions: &[impl ToString]) -> Self {
        self.inner = self.inner.add_filter(name, extensions);
        self
    }
    pub fn set_file_name(mut self, name: impl Into<String>) -> Self {
        self.inner = self.inner.set_file_name(name);
        self
    }
    pub fn set_directory(mut self, path: impl AsRef<Path>) -> Self {
        self.suggested = Some(path.as_ref().to_owned());
        self
    }
    pub fn set_title(mut self, name: impl Into<String>) -> Self {
        self.inner = self.inner.set_title(name);
        self
    }
    fn build(self) -> rfd::FileDialog {
        let folder = STATE.with_borrow(|s| {
            s.settings
                .initial(self.kind, &s.context, self.suggested.as_deref())
        });
        if let Some(dir) = folder {
            self.inner.set_directory(dir)
        } else {
            self.inner
        }
    }
    pub fn pick_folder(self) -> Option<PathBuf> {
        let kind = self.kind;
        let path = self.build().pick_folder()?;
        kind.remember(Some(&path));
        Some(path)
    }
    pub fn pick_file(self) -> Option<PathBuf> {
        let kind = self.kind;
        let path = self.build().pick_file()?;
        kind.remember(path.parent());
        Some(path)
    }
    pub fn pick_files(self) -> Option<Vec<PathBuf>> {
        let kind = self.kind;
        let paths = self.build().pick_files()?;
        kind.remember(paths.first().and_then(|p| p.parent()));
        Some(paths)
    }
    pub fn save_file(self) -> Option<PathBuf> {
        let kind = self.kind;
        let path = self.build().save_file()?;
        kind.remember(path.parent());
        Some(path)
    }
}
