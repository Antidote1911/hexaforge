use super::*;
use crate::{
    App,
    interface::tr,
    locations, secondary,
    theme::{colors, mono, small},
    timeline::TabId,
};
use eframe::egui::*;
use std::time::Duration;

#[derive(Default)]
pub(crate) struct Tool {
    pub(crate) open: bool,
    current: Option<TabId>,
    pid: String,
    filter: Filter,
    jump: String,
    loading: Option<Job<Imported>>,
    saving: Option<Job<String>>,
    notice: String,
    error: String,
}

impl Kind {
    fn label(self) -> &'static str {
        tr(match self {
            Self::Heap => "Tas",
            Self::Module => "Module",
            Self::Stack => "Pile",
            Self::Data => "Données",
        })
    }
}

impl Tool {
    pub(crate) fn toggle(&mut self) {
        self.open = !self.open;
    }

    fn load(&mut self, target: Process) {
        self.error.clear();
        self.notice.clear();
        self.loading = Some(open(target));
    }

    fn source(&mut self, ui: &mut Ui, map: Option<&Map>) {
        ui.horizontal_wrapped(|ui| {
            if cfg!(target_os = "linux") {
                ui.label(tr("PID ou nom"));
                let field = ui.add(
                    TextEdit::singleline(&mut self.pid)
                        .desired_width(128.)
                        .hint_text("12345"),
                );
                if ui.button(tr("Lire la carte")).clicked()
                    || (field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)))
                {
                    match Process::parse(self.pid.trim().into()) {
                        Ok(target @ (Process::Pid(_) | Process::Name(_))) => self.load(target),
                        _ => self.error = tr("PID positif ou nom publié attendu").into(),
                    }
                }
                ui.separator();
            }
            if ui.button(tr("Ouvrir une capture…")).clicked()
                && let Some(path) = locations::Open
                    .dialog()
                    .add_filter("HexaForge", &["hfproc"])
                    .pick_file()
            {
                self.load(Process::Capture(path));
            }
            if let Some(map) = map
                && ui
                    .button(tr(if matches!(map.source, Process::Capture(_)) {
                        "Relire le fichier"
                    } else {
                        "Nouvelle capture"
                    }))
                    .on_hover_text(tr("Relire la source dans un nouvel onglet"))
                    .clicked()
            {
                self.load(map.source.clone());
            }
        });
        if map.is_none() {
            ui.add_space(12.);
            ui.heading(tr("Carte mémoire en lecture seule"));
            ui.label(tr("Le processus de test choisit les régions qu’il publie. Les autres applications restent inaccessibles."));
            ui.label(tr("Sous Linux, indiquez son PID ou son nom publié. Sur tout système, ouvrez un fichier .hfproc."));
            ui.add_space(10.);
            ui.label(small(tr("Exemple fourni dans le dépôt")));
            ui.monospace(if cfg!(target_os = "linux") {
                "cargo run -p hexaforge --example processus -- --publish"
            } else {
                "cargo run -p hexaforge --example processus -- --output test.hfproc"
            });
        }
    }

    fn filters(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.filter.kind, None, tr("Toutes"));
            for kind in [Kind::Heap, Kind::Module, Kind::Stack, Kind::Data] {
                ui.selectable_value(&mut self.filter.kind, Some(kind), kind.label());
            }
            ui.separator();
            ui.add(
                TextEdit::singleline(&mut self.filter.module)
                    .hint_text(tr("Filtrer par module"))
                    .desired_width(162.),
            );
            ui.checkbox(&mut self.filter.readable, tr("Lisibles"));
            if ui.button(tr("Réinitialiser")).clicked() {
                self.filter = Filter::default();
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(small(tr("ADRESSES")));
            let was_local = self.filter.local;
            ui.selectable_value(&mut self.filter.local, false, tr("Processus"));
            ui.selectable_value(&mut self.filter.local, true, tr("Locales"));
            if self.filter.local != was_local {
                self.filter.start.clear();
                self.filter.end.clear();
                self.jump.clear();
            }
            ui.add(
                TextEdit::singleline(&mut self.filter.start)
                    .desired_width(146.)
                    .hint_text(tr("Début")),
            );
            ui.label("→");
            ui.add(
                TextEdit::singleline(&mut self.filter.end)
                    .desired_width(146.)
                    .hint_text(tr("Fin incluse")),
            );
        });
    }

    fn locate(&mut self, ui: &mut Ui, tab: &mut Tab, map: &Map) {
        ui.horizontal_wrapped(|ui| {
            let pos = tab.cursor.pos;
            ui.label(small(tr("CURSEUR")));
            ui.label(mono(format!("{} 0x{pos:X}", tr("Local")), colors().value));
            ui.label("↔");
            let address = map
                .translate(pos, true)
                .map_or_else(|| "—".into(), |a| format!("0x{a:X}"));
            ui.label(mono(
                format!("{} {address}", tr("Processus")),
                colors().accent,
            ));
            ui.separator();
            let input = ui.add(
                TextEdit::singleline(&mut self.jump)
                    .desired_width(152.)
                    .hint_text(tr(if self.filter.local {
                        "Adresse locale"
                    } else {
                        "Adresse du processus"
                    })),
            );
            if ui.button(tr("Aller à")).clicked()
                || input.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
            {
                let position = hexaforge_editor::number(self.jump.trim())
                    .ok()
                    .and_then(|n| {
                        if self.filter.local {
                            map.translate(n, true).map(|_| n)
                        } else {
                            map.translate(n, false)
                        }
                    });
                if let Some(pos) = position {
                    tab.cursor.go(pos, false, tab.doc.len());
                    tab.reason = Some("Carte mémoire");
                    self.error.clear();
                } else {
                    self.error = tr("Adresse absente de la carte").into();
                }
            }
        });
    }

    fn save(&mut self, tab: &Tab, map: Arc<Map>, rows: Vec<Piece>, raw: bool) {
        let extension = if raw { "bin" } else { "hfproc" };
        let filename = format!("processus-{}.{}", map.pid(), extension);
        let Some(path) = locations::Copy
            .dialog()
            .set_file_name(filename)
            .add_filter("Image", &[extension])
            .save_file()
        else {
            return;
        };
        self.notice.clear();
        self.error.clear();
        let data = tab.doc.snapshot().clone();
        self.saving = Some(Job::blocking(
            tr("Export des régions lisibles"),
            move |progress| {
                let written = export(&map, &data, &rows, &path, raw, progress)?;
                Ok(format!(
                    "{} · {written} {} · {}",
                    tr("Export terminé"),
                    tr("octets"),
                    path.display()
                ))
            },
        ));
    }

    fn details(&mut self, ui: &mut Ui, tab: &mut Tab, map: &Arc<Map>) {
        ui.add_space(6.);
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.heading(map.description());
            match &map.source {
                Process::Capture(path) => {
                    ui.label(small(tr("Capture enregistrée")))
                        .on_hover_text(path.display().to_string());
                }
                _ => {
                    ui.label(small(tr("Instantané du processus")));
                }
            }
            ui.colored_label(colors().accent, tr("Lecture seule"));
        });
        ui.label(small(tr("Les adresses locales partent de zéro. Un octet non mappé sépare les régions distantes.")));
        ui.add_space(5.);
        self.filters(ui);
        self.locate(ui, tab, map);
        let rows = match self.filter.pieces(map) {
            Ok(rows) => rows,
            Err(e) => {
                ui.colored_label(colors().warning, e.to_string());
                return;
            }
        };
        let found = rows
            .iter()
            .filter(|p| map.header.regions[p.index].state == State::Data)
            .map(Piece::len)
            .sum::<u64>();
        ui.add_space(6.);
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!(
                "{} / {} {}   ·   {found} {}",
                rows.len(),
                map.count(),
                tr("régions"),
                tr("octets lisibles")
            ));
            ui.separator();
            ui.add_enabled_ui(found > 0 && self.saving.is_none(), |ui| {
                if ui
                    .button(tr("Capture filtrée…"))
                    .on_hover_text(tr(
                        "Conserver les adresses et les propriétés des plages lisibles",
                    ))
                    .clicked()
                {
                    self.save(tab, map.clone(), rows.clone(), false);
                }
                if ui
                    .button(tr("Image brute…"))
                    .on_hover_text(tr(
                        "Concaténer les plages lisibles sans les trous ni les métadonnées",
                    ))
                    .clicked()
                {
                    self.save(tab, map.clone(), rows.clone(), true);
                }
            });
        });
        ui.separator();
        if rows.is_empty() {
            ui.label(tr("Aucune région pour ces filtres."));
            return;
        }
        let height = (crate::theme::ui_size() * 2. + 21.).max(47.);
        ScrollArea::vertical()
            .id_salt(("regions", tab.id))
            .auto_shrink([false, false])
            .show_rows(ui, height, rows.len(), |ui, visible| {
                for p in &rows[visible] {
                    let r = &map.header.regions[p.index];
                    let selected = p.local.contains(&tab.cursor.pos);
                    let bg = if selected {
                        colors().selection
                    } else {
                        colors().surface
                    };
                    let rect = ui.allocate_space(vec2(ui.available_width(), height));
                    let response = ui.interact(rect.1, rect.0, Sense::click());
                    let area = rect.1;
                    ui.painter().rect_filled(
                        area,
                        4.,
                        if response.hovered() && !selected {
                            colors().border
                        } else {
                            bg
                        },
                    );
                    let mut row = ui.new_child(
                        UiBuilder::new()
                            .max_rect(area.shrink2(vec2(9., 4.)))
                            .layout(Layout::top_down(Align::Min))
                            .sense(Sense::hover()),
                    );
                    row.spacing_mut().item_spacing.y = 1.;
                    let (state, color) = match r.state {
                        State::Data => (tr("Lisible"), colors().accent),
                        State::Denied => (tr("Lecture interdite"), colors().warning),
                        State::Error => (tr("Erreur de lecture"), colors().warning),
                    };
                    row.horizontal(|ui| {
                        ui.label(mono(&r.rights, color));
                        ui.label(small(r.kind.label()));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.colored_label(color, tr(state));
                            ui.label(mono(format!("{} o", p.len()), colors().value));
                            let title = if r.module.is_empty() {
                                r.name.clone()
                            } else {
                                format!("{}  ·  {}", r.name, r.module)
                            };
                            ui.add(
                                Label::new(RichText::new(title).strong())
                                    .truncate()
                                    .selectable(false),
                            );
                        });
                    });
                    row.add(
                        Label::new(mono(
                            format!(
                                "{} 0x{:X} → 0x{:X}    ·    {} 0x{:X} → 0x{:X}",
                                tr("Processus"),
                                p.address,
                                p.address + p.len() - 1,
                                tr("Local"),
                                p.local.start,
                                p.local.end - 1
                            ),
                            colors().text,
                        ))
                        .truncate()
                        .selectable(false),
                    );
                    if response
                        .on_hover_text(format!(
                            "{} · {}\n{} 0x{:X} → 0x{:X} · {} {}",
                            r.name,
                            r.module,
                            tr("Région"),
                            r.address,
                            r.address + r.size - 1,
                            r.size,
                            tr("octets")
                        ))
                        .clicked()
                    {
                        tab.cursor.select(p.local.clone());
                        tab.reason = Some("Carte mémoire");
                        self.error.clear();
                    }
                }
            });
    }

    fn show(&mut self, ui: &mut Ui, tab: &mut Tab) {
        ui.set_min_width(ui.available_width().min(560.));
        if self.current != Some(tab.id) {
            self.current = Some(tab.id);
            self.filter = Filter::default();
            self.jump.clear();
            if let Some(map) = &tab.process_map {
                self.pid = match &map.source {
                    Process::Capture(_) => String::new(),
                    Process::Pid(pid) => pid.to_string(),
                    Process::Name(name) => name.clone(),
                };
                self.error.clear();
                self.notice.clear();
            }
        }
        let map = tab.process_map.clone();
        ui.add_enabled_ui(self.loading.is_none(), |ui| self.source(ui, map.as_deref()));
        if !self.error.is_empty() {
            ui.colored_label(colors().warning, &self.error);
        }
        if !self.notice.is_empty() {
            ui.label(small(&self.notice));
        }
        if self.loading.is_some() || self.saving.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                if ui.button(tr("Annuler")).clicked() {
                    if let Some(job) = &self.loading {
                        job.cancel()
                    }
                    if let Some(job) = &self.saving {
                        job.cancel()
                    }
                }
            });
        }
        if let Some(map) = map {
            self.details(ui, tab, &map);
        }
    }
}

impl App {
    pub(crate) fn show_process_map(&mut self, ctx: &Context, enabled: bool) {
        if let Some(outcome) = Job::poll(&mut self.process_map.loading) {
            match outcome {
                Ok(imported) => {
                    self.comparison.close();
                    self.add_tab(imported.tab());
                }
                Err(e) => self.process_map.error = e.to_string(),
            }
        }
        let tool = &mut self.process_map;
        if let Some(outcome) = Job::poll(&mut tool.saving) {
            match outcome {
                Ok(s) => {
                    self.message.clone_from(&s);
                    tool.notice = s;
                }
                Err(e) => {
                    tool.error = e.to_string();
                    self.message.clone_from(&tool.error);
                }
            }
        }
        if tool.loading.is_some() || tool.saving.is_some() {
            ctx.request_repaint_after(Duration::from_millis(32));
        }
        if !tool.open {
            return;
        }
        let mut open = true;
        secondary::tool(
            ctx,
            Id::unique("process-map"),
            tr("Mémoire de test"),
            &mut open,
            enabled,
            |window| window.default_size([824., 510.]).resizable(true),
            |ui| tool.show(ui, &mut self.tabs[self.active]),
        );
        if !open && let Some(job) = &tool.loading {
            job.cancel();
        }
        tool.open = open;
    }
}
