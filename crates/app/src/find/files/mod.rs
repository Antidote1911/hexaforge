use crate::interface::say;
use crate::interface::tr;
mod batch;
mod exchange;
use std::sync::Arc;
mod scan;
use crate::{
    App, Tab,
    job::Job,
    query::{Mode, NUMBERS},
    theme::*,
};
use eframe::egui::*;
use hexaforge_core::{Document, records};
pub(crate) use scan::Project;
use scan::{Report, Scope, Source, Spec};
use std::{io, time::Duration};

enum Finished {
    Search(Report),
    Exported(String),
    Preview(batch::Preview),
}
#[derive(Default)]
pub(crate) struct WindowState {
    visible: bool,
    focus: bool,
    spec: Spec,
    job: Option<Job<Finished>>,
    report: Option<Arc<Report>>,
    replace: bool,
    replacement: String,
    preview: Option<batch::Preview>,
    log: Option<batch::Log>,
    current: usize,
    index: Option<usize>,
    message: String,
}

impl WindowState {
    pub fn open(&mut self, tab: &Tab) {
        self.visible = true;
        self.focus = true;
        if self.spec.input.is_empty() {
            self.spec.input.clone_from(&tab.search.query);
            self.spec.settings = tab.search.settings;
            self.spec.big = tab.big;
            if let Some(dir) = tab
                .source_path()
                .and_then(|p| p.parent())
                .map(std::path::PathBuf::from)
                .or_else(crate::locations::working)
            {
                self.spec.directory = dir;
            }
        }
    }
    fn start(&mut self, tabs: &[Tab], project: Option<Project>) {
        let inputs = tabs.iter().map(Source::from_tab).collect();
        let spec = self.spec.clone();
        self.message.clear();
        self.report = None;
        self.current = 0;
        self.index = None;
        self.job = Some(Job::named(
            tr("Recherche dans les fichiers"),
            move |progress| scan::run(spec, inputs, project, progress).map(Finished::Search),
        ));
    }
    fn poll(&mut self, ctx: &Context) {
        if let Some(result) = Job::poll(&mut self.job) {
            match result {
                Ok(Finished::Preview(preview)) => self.preview = Some(preview),
                Ok(Finished::Exported(msg)) => self.message = msg,
                Ok(Finished::Search(report)) => {
                    self.index = None;
                    self.message.clear();
                    self.current = report
                        .rows
                        .iter()
                        .position(|r| !r.hits.is_empty())
                        .unwrap_or_default();
                    self.report = Some(Arc::new(report));
                }
                Err(e) => self.message = e.to_string(),
            }
        }
        if self.job.is_some() {
            ctx.request_repaint_after(Duration::from_millis(45));
        }
    }
    fn controls(&mut self, ui: &mut Ui, project: bool) -> bool {
        let s = &mut self.spec;
        let mut launch = false;
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut s.settings.mode, Mode::Hex, "Hex");
            ui.selectable_value(&mut s.settings.mode, Mode::Text, tr("Texte"));
            ui.selectable_value(&mut s.settings.mode, Mode::Number, tr("Nombre"));
            let input = ui.add(
                TextEdit::singleline(&mut s.input)
                    .font(TextStyle::Monospace)
                    .desired_width(255.)
                    .hint_text(match s.settings.mode {
                        Mode::Hex => "50 4B ?? 04",
                        Mode::Text => tr("Texte à trouver"),
                        Mode::Number => tr("42 ou 0..10"),
                    }),
            );
            if std::mem::take(&mut self.focus) {
                input.request_focus();
            }
            launch = input.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            match s.settings.mode {
                Mode::Hex => {}
                Mode::Number => {
                    let kind = NUMBERS
                        .iter()
                        .find(|(_, k)| *k == s.settings.kind)
                        .unwrap()
                        .0;
                    ComboBox::from_id_salt("file-number")
                        .width(88.)
                        .selected_text(kind)
                        .show_ui(ui, |ui| {
                            for &(name, k) in NUMBERS {
                                ui.selectable_value(&mut s.settings.kind, k, name);
                            }
                        });
                    let order = if s.big { "BE" } else { "LE" };
                    ui.toggle_value(&mut s.big, order);
                }
                Mode::Text => {
                    crate::encodings::search(ui, "file-encoding", 125., &mut s.settings.encoding);
                    ui.checkbox(&mut s.settings.ignore_case, tr("Ignorer la casse"));
                }
            }
            if ui
                .add(Button::new(tr("Rechercher")).fill(colors().selection))
                .clicked()
            {
                launch = true;
            }
        });
        ui.horizontal_wrapped(|ui|{
            ui.label(small(tr("PÉRIMÈTRE")));
            ui.selectable_value(&mut s.scope,Scope::Open,tr("Onglets ouverts"));
            ui.add_enabled_ui(project,|ui|ui.selectable_value(&mut s.scope,Scope::Project,tr("Projet")));
            ui.selectable_value(&mut s.scope,Scope::Directory,tr("Dossier"));
            ui.separator();
            ui.label(tr("Masques"));
            ui.add(TextEdit::singleline(&mut s.masks).desired_width(176.).char_limit(1024)
                .hint_text("*.bin;*.dat;!copie*"))
                .on_hover_text(tr("Séparer par des points-virgules. Utiliser * ou ? et le préfixe ! pour exclure un masque."));
            ui.label(tr("Alignement"));
            ui.add(DragValue::new(&mut s.settings.alignment).range(1..=1<<30).suffix(tr(" o")));
            crate::query::similarity(ui,&mut s.settings);
        });
        if s.scope == Scope::Directory {
            ui.horizontal(|ui| {
                if ui.button(tr("Parcourir…")).clicked()
                    && let Some(path) = crate::locations::Search.dialog().pick_folder()
                {
                    s.directory = path;
                }
                let mut dir = s.directory.to_string_lossy().into_owned();
                if ui
                    .add(
                        TextEdit::singleline(&mut dir)
                            .desired_width(ui.available_width())
                            .hint_text(tr("Chemin du dossier")),
                    )
                    .changed()
                {
                    s.directory = dir.into();
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut s.empty, tr("Inclure les fichiers sans résultat"));
            ui.checkbox(&mut s.count, tr("Compter seulement"));
            if s.scope != Scope::Open {
                ui.checkbox(&mut s.recursive, tr("Sous-dossiers"));
                ui.checkbox(&mut s.follow, tr("Suivre les liens symboliques"));
            }
        });
        launch
    }
    fn exchange_buttons(&mut self, ui: &mut Ui) -> bool {
        let mut prepare = false;
        ui.horizontal_wrapped(|ui| {
            if ui.button(tr("Importer CSV…")).clicked()
                && let Some(path) = crate::locations::ReadHits
                    .dialog()
                    .add_filter(tr("Résultats CSV"), &["csv"])
                    .pick_file()
            {
                self.message.clear();
                self.job = Some(Job::named(tr("Import des résultats"), move |progress| {
                    exchange::import(&path, progress).map(Finished::Search)
                }));
            }
            if let Some(report) = &self.report {
                if ui
                    .add_enabled(!report.rows.is_empty(), Button::new(tr("Exporter CSV…")))
                    .clicked()
                    && let Some(path) = crate::locations::SaveHits
                        .dialog()
                        .set_file_name("recherches.csv")
                        .save_file()
                {
                    let data = report.clone();
                    self.message.clear();
                    self.job = Some(Job::blocking(tr("Export des résultats"), move |progress| {
                        exchange::export(&data, &path, progress)?;
                        Ok(Finished::Exported(say!(
                            "Export terminé — {}" => "Export complete — {}",
                            path.display()
                        )))
                    }));
                }
                let changed = !report.imported && self.spec != report.spec;
                let allowed = !changed
                    && !report.imported
                    && report.listed > 0
                    && report.total == u128::from(report.listed);
                ui.add_enabled_ui(allowed, |ui| {
                    ui.toggle_value(&mut self.replace, tr("Remplacer"));
                })
                .response
                .on_disabled_hover_text(tr(
                    "Effectuez une recherche complète avec adresses pour préparer un remplacement",
                ));
                if changed {
                    ui.colored_label(
                        colors().warning,
                        tr("Paramètres modifiés · Relancer la recherche"),
                    );
                }
                if report.imported {
                    ui.label(small(tr("CSV · navigation seule, adresses non vérifiées")));
                }
                if self.replace && allowed {
                    ui.add(
                        TextEdit::singleline(&mut self.replacement)
                            .font(TextStyle::Monospace)
                            .desired_width(200.)
                            .char_limit(1 << 20)
                            .hint_text(tr("Vide pour supprimer")),
                    );
                    prepare = ui.button(tr("Prévisualiser le lot…")).clicked();
                }
            }
        });
        prepare
    }
    fn list(&mut self, ui: &mut Ui) -> Option<(usize, usize)> {
        let Some(report) = &self.report else {
            if self.job.is_none() {
                ui.label(small(tr("Les onglets ouverts sont lus avec leurs modifications en cours. Les masques s’appliquent aux noms des fichiers.")));
            }
            return None;
        };
        let mut jump = None;
        ui.horizontal_wrapped(|ui| {
            ui.label(mono(
                format!("{} occurrences", report.total),
                colors().accent,
            ));
            ui.label(say!("{} / {} fichiers" => "{} / {} files", report.found, report.examined));
            if report.errors > 0 {
                ui.colored_label(colors().warning, say!("{} erreurs" => "{} errors", report.errors));
            }
            if report.spec.count {
                ui.label(small(tr("Comptage seul")));
            } else if report.total > u128::from(report.listed) {
                ui.colored_label(
                    colors().warning,
                    say!("Liste limitée à {} adresses" => "List limited to {} addresses", report.listed),
                );
            }
            ui.separator();
            ui.add(
                Label::new(small(
                    report.spec.input.chars().take(80).collect::<String>(),
                ))
                .truncate(),
            );
        });
        if report.rows.is_empty() {
            ui.label(tr("Aucun fichier à afficher."));
            return None;
        }
        ui.columns(2, |cols| {
            let ui = &mut cols[0];
            ui.label(small(tr("FICHIERS")));
            let height = ui.available_height().max(120.);
            ScrollArea::vertical()
                .id_salt("files-list")
                .max_height(height)
                .show_rows(ui, 25., report.rows.len(), |ui, range| {
                    for i in range {
                        let row = &report.rows[i];
                        let count = if row.error.is_some() {
                            tr("Erreur").into()
                        } else {
                            row.hits.total().to_string()
                        };
                        let label = format!(
                            "{}{}{}",
                            row.source.name,
                            if row.source.live.is_some() {
                                tr(" · ouvert")
                            } else {
                                ""
                            },
                            if row.source.mapped.is_some() {
                                tr(" · mappé")
                            } else {
                                ""
                            }
                        );
                        ui.horizontal(|ui| {
                            ui.add_sized(
                                [75., 25.],
                                Label::new(mono(
                                    count,
                                    if row.error.is_some() {
                                        colors().warning
                                    } else {
                                        colors().accent
                                    },
                                ))
                                .truncate(),
                            );
                            let select = ui
                                .add_sized(
                                    [ui.available_width(), 25.],
                                    Button::selectable(i == self.current, label).truncate(),
                                )
                                .on_hover_text(row.source.label());
                            if select.clicked() {
                                self.current = i;
                                self.index = None;
                            }
                            if select.double_clicked() && !row.hits.is_empty() {
                                jump = Some((i, 0));
                            }
                        });
                    }
                });
            let row = &report.rows[self.current];
            let ui = &mut cols[1];
            let label = row.source.label();
            ui.add(Label::new(small(&label)).truncate())
                .on_hover_text(label);
            if let Some(e) = &row.error {
                ui.colored_label(colors().warning, e);
                return;
            }
            if row.hits.is_empty() {
                ui.label(small(if row.hits.total() == 0 {
                    tr("Aucune occurrence")
                } else {
                    tr("Adresses non conservées")
                }));
                return;
            }
            ScrollArea::vertical()
                .id_salt(("file-offsets", self.current))
                .max_height(height)
                .show_rows(ui, 25., row.hits.len() as usize, |ui, range| {
                    for i in range {
                        let at = row.hits.get(i as u64).unwrap();
                        let text = format!("{:>6}     0x{at:08X}      {} o", i + 1, report.width);
                        if ui
                            .add_sized(
                                [ui.available_width(), 25.],
                                Button::selectable(
                                    self.index == Some(i),
                                    RichText::new(text).monospace(),
                                )
                                .truncate(),
                            )
                            .on_hover_text(tr("Ouvrir à cette adresse"))
                            .clicked()
                        {
                            jump = Some((self.current, i));
                        }
                    }
                });
        });
        jump
    }
}

impl App {
    pub(crate) fn show_file_search(&mut self, ctx: &Context, enabled: bool) {
        let project = self.projects.active();
        let state = &mut self.file_search;
        state.poll(ctx);
        let mut open = state.visible;
        if !open {
            return;
        }
        let mut launch = false;
        let mut prepare = false;
        let mut apply = false;
        let mut jump = None;
        crate::secondary::tool(
            ctx,
            Id::unique("file-search"),
            tr("Rechercher dans les fichiers"),
            &mut open,
            enabled,
            |window| {
                window
                    .default_size(vec2(850., 448.))
                    .min_width(580.)
                    .default_pos(ctx.content_rect().center() - vec2(425., 225.))
            },
            |ui| {
                if let Some(log) = &mut state.log {
                    if log.show(ui, &mut self.tabs) {
                        state.log = None;
                    }
                    return;
                }
                if let Some(preview) = &mut state.preview {
                    let (commit, cancel) = preview.show(ui);
                    apply = commit;
                    if cancel {
                        state.preview = None;
                    }
                    return;
                }
                ui.add_enabled_ui(state.job.is_none(), |ui| {
                    launch = state.controls(ui, project);
                    prepare = state.exchange_buttons(ui);
                });
                ui.separator();
                if let Some(job) = &state.job {
                    ui.horizontal(|ui| crate::widgets::progress(ui, tr("Traitement"), job));
                }
                if !state.message.is_empty() {
                    ui.colored_label(colors().warning, &state.message);
                }
                jump = state.list(ui);
            },
        );
        state.visible = open;
        if apply {
            let preview = state.preview.take().unwrap();
            state.report = None;
            let log = preview.apply(self);
            self.file_search.log = Some(log);
        } else if prepare && state.job.is_none() {
            let report = state.report.as_ref().unwrap().clone();
            let options = batch::Options {
                cache: self.cache.clone(),
                settings: self.files.options().cache.clone(),
                opening: self.files.options().opening,
                replacement: state.replacement.clone(),
            };
            state.message.clear();
            state.job = Some(Job::named(
                tr("Aperçu du remplacement multifichier"),
                move |progress| options.prepare(&report, progress).map(Finished::Preview),
            ));
        } else if launch && state.job.is_none() {
            state.start(&self.tabs, self.projects.search_inputs());
        } else if let Some((file, rank)) = jump {
            let report = state.report.as_ref().unwrap();
            let row = &report.rows[file];
            let at = row.hits.get(rank as u64).unwrap();
            let range = at..at + report.width;
            let source = row.source.clone();
            state.index = Some(rank);
            state.message.clear();
            if let Err(e) = self.open_search_hit(source, range) {
                self.file_search.message = e.to_string();
            }
        }
    }
    fn open_search_hit(&mut self, source: Source, range: std::ops::Range<u64>) -> io::Result<()> {
        source.check_disk()?;
        let i = if let Some(live) = source.live {
            self.tabs
                .iter()
                .position(|t| {
                    t.id == live.id
                        && t.doc.revision() == live.revision
                        && t.doc.snapshot().same_root(&live.data)
                })
                .ok_or_else(|| {
                    io::Error::other(tr(
                        "L’onglet a changé ou a été fermé. Relancez la recherche.",
                    ))
                })?
        } else {
            let path = source
                .path
                .ok_or_else(|| io::Error::other(tr("Chemin absent")))?;
            scan::Stamp::read(&path)?;
            if let Some(i) = self.tabs.iter().position(|t| {
                t.source_path() == Some(&path)
                    && t.mapping.as_ref().map(|m| m.options) == source.mapped
            }) {
                if self.tabs[i].doc.dirty() || self.tabs[i].doc.changed_on_disk() {
                    return Err(io::Error::other(tr(
                        "Le document a changé. Relancez la recherche.",
                    )));
                }
                i
            } else {
                let opening = self.files.options().opening;
                let locked = opening.locked_for(&path)?;
                let mut tab = if let Some(options) = source.mapped {
                    Tab::from_image(
                        path.clone(),
                        records::open_with(&path, options, |_, _| true)?,
                    )
                } else {
                    let mut doc = Document::open(&path)?;
                    doc.set_locked(locked);
                    Tab {
                        doc,
                        opening,
                        ..Tab::default()
                    }
                };
                if tab.mapping.is_none() {
                    tab.prepare_open()?;
                }
                self.add_tab(tab);
                self.active
            }
        };
        let t = &mut self.tabs[i];
        if range.end > t.doc.len() {
            return Err(io::Error::other(tr("Résultat hors du document")));
        }
        t.clear_columns();
        t.cursor.select(range);
        t.reason = Some(tr("Recherche dans les fichiers"));
        self.home.hide();
        self.active = i;
        Ok(())
    }
}
