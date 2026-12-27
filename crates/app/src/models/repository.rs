use super::*;
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

#[derive(Default)]
pub struct Repository {
    source: Option<TabId>,
    folder: PathBuf,
    pub(super) entries: Vec<PathBuf>,
    query: String,
    name: String,
    status: String,
}
fn collect(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut list = Vec::new();
    if !dir.try_exists()? {
        return Ok(list);
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_file() && Language::from_path(&path).is_some() {
            list.push(path);
            if list.len() > 4096 {
                return Err(io::Error::other("Dépôt limité à 4 096 modèles"));
            }
        }
    }
    list.sort();
    Ok(list)
}
fn install(dir: &Path, name: &str, tab: &Tab) -> io::Result<()> {
    let path = Path::new(name);
    if path.file_name() != Some(path.as_os_str()) || Language::from_path(path).is_none() {
        return Err(io::Error::other(
            "Nom de fichier attendu avec extension .bt, .hexpat ou .pat",
        ));
    }
    if tab.doc.len() > language::MAX_SOURCE as u64 || tab.doc.is_empty() {
        return Err(io::Error::other("Modèle vide ou supérieur à 1 Mio"));
    }
    let bytes = tab.doc.snapshot().slice(0..tab.doc.len())?;
    std::str::from_utf8(&bytes)
        .map_err(|_| io::Error::other("Le modèle doit être encodé en UTF-8"))?;
    fs::create_dir_all(dir)?;
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    file.write_all(&bytes)?;
    file.as_file().sync_all()?;
    file.persist_noclobber(dir.join(path))
        .map_err(|e| e.error)?;
    Ok(())
}
impl Repository {
    pub(super) fn open(&mut self, tab: &Tab) {
        self.source = Some(tab.id);
        self.name = tab.title();
        self.query.clear();
        if self.folder.as_os_str().is_empty() {
            match crate::config::path("models") {
                Ok(folder) => self.folder = folder,
                Err(e) => {
                    self.status = e.to_string();
                    return;
                }
            }
        }
        self.refresh();
    }
    pub(crate) fn refresh(&mut self) {
        if self.folder.as_os_str().is_empty() {
            return;
        }
        self.entries.clear();
        self.status.clear();
        match collect(&self.folder) {
            Ok(files) => self.entries = files,
            Err(e) => self.status = e.to_string(),
        }
    }
    pub fn show(&mut self, ctx: &Context, enabled: bool, tabs: &[Tab]) -> Option<PathBuf> {
        let index = find(tabs, self.source)?;
        let tab = &tabs[index];
        let mut open = true;
        let mut selected = None;
        crate::secondary::tool(
            ctx,
            Id::unique("local-model-repository"),
            "Dépôt local de modèles",
            &mut open,
            enabled,
            |window| {
                window
                    .collapsible(false)
                    .default_width(510.)
                    .default_pos(pos2((ctx.content_rect().right() - 580.).max(20.), 170.))
            },
            |ui| {
                ui.horizontal(|ui| {
                    if ui.button("Dossier…").clicked()
                        && let Some(path) = crate::locations::Repository.dialog().pick_folder()
                    {
                        self.folder = path;
                        self.refresh();
                    }
                    if ui.button("Actualiser").clicked() {
                        self.refresh();
                    }
                    ui.add(Label::new(small(self.folder.display().to_string())).truncate())
                        .on_hover_text(self.folder.display().to_string());
                });
                ui.separator();
                ui.label(small(format!(
                    "COPIER LE MODÈLE OUVERT   ·   {}",
                    tab.title()
                )));
                ui.horizontal(|ui| {
                    ui.add(
                        TextEdit::singleline(&mut self.name)
                            .char_limit(180)
                            .desired_width(295.),
                    );
                    if ui
                        .add_enabled(
                            !self.folder.as_os_str().is_empty(),
                            Button::new("Ajouter une copie"),
                        )
                        .clicked()
                    {
                        match install(&self.folder, self.name.trim(), tab) {
                            Ok(()) => {
                                self.refresh();
                                self.status = "Copie ajoutée au dépôt local".into();
                            }
                            Err(e) => self.status = e.to_string(),
                        }
                    }
                });
                ui.label(small(
                    "Les fichiers existants sont conservés. Les inclusions restent séparées.",
                ));
                if !self.status.is_empty() {
                    ui.label(&self.status);
                }
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(small(format!("{} MODÈLE(S)", self.entries.len())));
                    ui.add(
                        TextEdit::singleline(&mut self.query)
                            .hint_text("Filtrer par nom")
                            .char_limit(80),
                    );
                });
                let query = self.query.to_lowercase();
                ScrollArea::vertical().max_height(280.).show(ui, |ui| {
                    for path in &self.entries {
                        let name = path.file_name().unwrap_or_default().to_string_lossy();
                        if name.to_lowercase().contains(&query)
                            && ui
                                .selectable_label(tab.doc.path() == Some(path), name.as_ref())
                                .on_hover_text("Ouvrir sans exécuter")
                                .clicked()
                        {
                            selected = Some(path.clone());
                        }
                    }
                });
            },
        );
        if !open || selected.is_some() {
            self.source = None;
        }
        selected
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_models_and_never_overwrite_an_entry() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let mut tab = Tab::default();
        tab.doc.replace(0..0, b"ubyte n;".to_vec(), "Modèle")?;
        install(dir.path(), "test.bt", &tab)?;
        tab.doc.replace(0..1, b"x".to_vec(), "Modification")?;
        for name in ["test.bt", "../x.bt", "sub/name.bt", "script.sh"] {
            assert!(install(dir.path(), name, &tab).is_err());
        }
        fs::write(dir.path().join("data.bin"), b"abc")?;
        assert_eq!(collect(dir.path())?, [dir.path().join("test.bt")]);
        assert_eq!(fs::read(dir.path().join("test.bt"))?, b"ubyte n;");
        Ok(())
    }
}
