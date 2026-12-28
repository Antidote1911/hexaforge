use super::*;
use crate::interface::tr;
use crate::{
    locations, secondary,
    theme::{colors, mono, small},
};
use eframe::egui::*;

fn info(ui: &mut Ui, label: &str, value: impl ToString) {
    let text = value.to_string();
    if !text.trim().is_empty() {
        ui.label(small(tr(label)));
        ui.add(
            Label::new(mono(text, colors().text))
                .wrap()
                .selectable(true),
        );
        ui.end_row();
    }
}

fn bytes(n: u64) -> String {
    format!("{n} {}", tr(if n == 1 { "octet" } else { "octets" }))
}

fn physical(ui: &mut Ui, d: &Device) {
    for (name, value) in [
        ("Périphérique", Some(d.path.as_str())),
        ("Parent", d.pkname.as_deref()),
        ("Modèle", d.model.as_deref()),
        ("N° de série du disque", d.serial.as_deref()),
        ("Système de fichiers", d.fstype.as_deref()),
        ("Étiquette", d.label.as_deref()),
        ("Identifiant du volume", d.uuid.as_deref()),
        ("Montage", d.mountpoint.as_deref()),
        ("Droits", d.mode.as_deref()),
    ] {
        if let Some(value) = value {
            info(ui, name, value);
        }
    }
    info(ui, "Taille", bytes(d.size));
    if let Some(start) = d.first_byte() {
        info(ui, "Début sur le disque", bytes(start));
    }
    info(ui, "Secteur logique", bytes(d.log_sec));
    if d.phy_sec > 0 {
        info(ui, "Secteur physique", bytes(d.phy_sec));
    }
    info(ui, "Secteurs", d.size / d.log_sec);
    if let Some(cluster) = d.cluster.filter(|&n| n > 0) {
        info(ui, "Taille de grappe", bytes(cluster));
    }
    for (name, value) in [
        ("Pistes", d.tracks),
        ("Cylindres", d.cylinders),
        ("Secteurs par piste", d.sectors_per_track),
    ] {
        if let Some(n) = value.filter(|&n| n > 0) {
            info(ui, name, n);
        }
    }
    info(ui, tr("Accès"), tr(d.access.label()));
    if d.ro {
        info(ui, "Support", tr("Lecture seule"));
    }
}

fn geometry(ui: &mut Ui, tab: &Tab, boot: Option<&boot::Boot>, unit: u64) {
    ui.label(RichText::new(tab.title()).strong().size(19.))
        .on_hover_text(tab.source_name());
    ui.label(small(bytes(tab.doc.len())));
    ui.add_space(10.);
    Grid::new("disk-summary")
        .num_columns(2)
        .max_col_width((ui.available_width() - 150.).max(90.))
        .spacing([16., 6.])
        .show(ui, |ui| {
            if let Some(device) = &tab.device {
                physical(ui, device);
            } else {
                info(ui, "Taille de secteur", bytes(unit));
                info(ui, "Secteurs entiers", tab.doc.len() / unit);
                if !tab.doc.len().is_multiple_of(unit) {
                    info(ui, "Octets restants", tab.doc.len() % unit);
                }
            }
        });
    if let Some(b) = boot {
        ui.add_space(8.);
        ui.separator();
        ui.strong(tr("Secteur de démarrage"));
        Grid::new("boot-summary")
            .num_columns(2)
            .spacing([16., 6.])
            .show(ui, |ui| {
                info(ui, "Système de fichiers", b.fs);
                info(ui, "N° de série du volume", &b.serial);
                info(ui, "Secteur déclaré", bytes(b.sector));
                info(ui, "Secteurs déclarés", b.sectors);
                info(ui, "Taille de grappe", bytes(b.cluster));
                info(ui, "Grappes", b.clusters);
                if b.per_track > 0 {
                    info(ui, "Secteurs par piste", b.per_track);
                    let tracks = b.sectors / b.per_track;
                    info(ui, "Pistes complètes", tracks);
                    if b.heads > 0 {
                        info(ui, "Têtes", b.heads);
                        info(ui, "Cylindres complets", tracks / b.heads);
                    }
                }
            });
        if b.sectors.saturating_mul(b.sector) > tab.doc.len() {
            ui.colored_label(
                colors().warning,
                tr("Le volume déclaré dépasse la taille disponible."),
            );
        }
    }
}

impl Tool {
    pub(super) fn show(&mut self, ctx: &Context, tab: &Tab, enabled: bool) {
        if self.current.as_ref().is_none_or(|c| {
            c.id != tab.id
                || c.revision != tab.doc.revision()
                || !c.source.same_root(tab.doc.snapshot())
        }) {
            self.set_current(tab);
        }
        let mut open = self.open;
        let current = self.current.as_mut().unwrap();
        if let Some(result) = Job::poll(&mut current.inspection) {
            match result {
                Ok(boot) => current.boot = boot,
                Err(error) => self.error = error.to_string(),
            }
        }
        let inspecting = current.inspection.is_some();
        if inspecting {
            ctx.request_repaint_after(Duration::from_millis(32));
        }
        secondary::tool(
            ctx,
            Id::unique("disk-volumes"),
            "Disques et volumes",
            &mut open,
            enabled,
            |window| window.default_size([825., 548.]).resizable(true),
            |ui| {
                ui.set_min_width(ui.available_width().min(540.));
                ui.set_min_height(ui.available_height().min(350.));
                ui.horizontal_wrapped(|ui| {
                    ui.selectable_value(&mut self.inventory, false, tr("Document actif"));
                    ui.selectable_value(&mut self.inventory, true, tr("Périphériques"));
                    if self.inventory
                        && ui
                            .add_enabled(
                                self.task.is_none(),
                                Button::new(tr(if self.listed {
                                    "Actualiser"
                                } else {
                                    "Lister les périphériques"
                                })),
                            )
                            .clicked()
                    {
                        self.list();
                    }
                    if self.inventory {
                        ui.separator();
                        ui.label(tr(privileges::session()));
                        ui.toggle_value(&mut self.show_permissions, tr("Droits d’accès"));
                    }
                });
                ui.separator();
                if self.inventory && self.show_permissions {
                    ui.label(tr(privileges::REQUIRED));
                    ui.label(small(tr(privileges::REFERENCE)));
                    ui.label(small(tr("HexaForge conserve les droits de la session et n’écrit jamais sur les supports physiques.")));
                    ui.separator();
                }
                if let Some(task) = &self.task {
                    ui.horizontal(|ui| {
                        ui.add(
                            ProgressBar::new(task.percent() as f32 / 100.)
                                .desired_width(240.)
                                .show_percentage(),
                        );
                        if ui.button(tr("Annuler")).clicked() {
                            task.cancel();
                        }
                    });
                }
                if !self.error.is_empty() {
                    ui.colored_label(colors().warning, &self.error);
                } else if !self.notice.is_empty() {
                    ui.colored_label(colors().value, &self.notice);
                }
                ui.add_space(6.);
                ui.add_enabled_ui(self.task.is_none(), |ui| {
                    if self.inventory {
                        self.list_ui(ui);
                    } else if inspecting {
                        ui.spinner();
                    } else if tab.doc.is_empty() {
                        ui.label(tr("Ouvrez une image ou choisissez un périphérique."));
                    } else {
                        self.image_ui(ui, tab);
                    }
                });
            },
        );
        self.open = open;
        if !open {
            self.release_source();
        }
    }
    fn list_ui(&mut self, ui: &mut Ui) {
        if self.devices.is_empty() {
            ui.label(tr(if self.listed {
                "Aucun périphérique disponible."
            } else {
                "Lancez l’inventaire pour consulter les disques, volumes et partitions."
            }));
            ui.label(small(tr(
                "La lecture des secteurs commence à l’ouverture du support.",
            )));
            return;
        }
        let mut open = None;
        ui.columns(2, |cols| {
            ScrollArea::vertical()
                .id_salt("drives")
                .show(&mut cols[0], |ui| {
                    for (i, d) in self.devices.iter().enumerate() {
                        let kind = match d.kind.as_str() {
                            "disk" => tr("Disque"),
                            "part" => tr("Partition"),
                            _ => tr("Volume"),
                        };
                        let name = format!(
                            "{kind}  ·  {}   {}\n{}  ·  {}",
                            d.name,
                            d.label.as_deref().unwrap_or(""),
                            bytes(d.size),
                            tr(d.access.label())
                        );
                        if ui
                            .add_sized(
                                [ui.available_width(), 45.],
                                Button::selectable(self.selected == i, name),
                            )
                            .clicked()
                        {
                            self.selected = i;
                        }
                    }
                });
            ScrollArea::vertical()
                .id_salt("drive-details")
                .show(&mut cols[1], |ui| {
                    let d = &self.devices[self.selected];
                    ui.heading(&d.name);
                    ui.add_space(6.);
                    if ui
                        .add_enabled(
                            !d.access.blocked(),
                            Button::new(tr("Ouvrir en lecture seule")),
                        )
                        .clicked()
                    {
                        open = Some(d.clone());
                    }
                    if d.access.blocked() {
                        ui.colored_label(colors().warning, tr(d.access.label()));
                        ui.label(small(tr(if d.access == inventory::ReadAccess::Unavailable {
                            "Le système ne retrouve pas ce support ou son identité a changé. Actualisez la liste."
                        } else {
                            "La session ne permet pas cette lecture. Consultez les droits d’accès ou ouvrez une image autorisée."
                        })));
                    } else {
                        ui.label(small(tr(
                            "Les données d’un support actif peuvent changer pendant la lecture.",
                        )));
                    }
                    ui.add_space(8.);
                    Grid::new("drive-info")
                        .num_columns(2)
                        .max_col_width((ui.available_width() - 150.).max(90.))
                        .spacing([14., 6.])
                        .show(ui, |ui| physical(ui, d));
                });
        });
        if let Some(device) = open {
            self.open_read_only(device);
        }
    }
    fn units(&mut self, ui: &mut Ui, unit: u64, size: u64) {
        let previous = self.sectors;
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.sectors, false, tr("Octets"));
            ui.selectable_value(&mut self.sectors, true, tr("Secteurs"));
            if self.sectors {
                ui.label(small(bytes(unit)));
            }
        });
        if previous == self.sectors {
            return;
        }
        let range = parse_range(
            &self.start,
            &self.count,
            if previous { unit } else { 1 },
            size,
        );
        let divisor = if self.sectors { unit } else { 1 };
        if let Ok(r) = range
            && r.start.is_multiple_of(divisor)
            && r.end.is_multiple_of(divisor)
        {
            self.start = (r.start / divisor).to_string();
            self.count = ((r.end - r.start) / divisor).to_string();
            self.error.clear();
        } else {
            // Never round a user selection to neighbouring sectors silently.
            self.start.clear();
            self.count.clear();
            self.error = tr("La plage doit correspondre à des secteurs entiers.").into();
        }
    }

    fn destination(&mut self, ui: &mut Ui) {
        ui.add_space(12.);
        ui.label(tr("Nouveau fichier image"));
        ui.horizontal(|ui| {
            let input = TextEdit::singleline(&mut self.output)
                .desired_width((ui.available_width() - 100.).max(95.))
                .hint_text("volume.img");
            if ui.add(input).changed() {
                self.notice.clear();
                self.error.clear();
            }
            if ui.button(tr("Parcourir…")).clicked()
                && let Some(path) = locations::Copy
                    .dialog()
                    .set_file_name("volume.img")
                    .save_file()
            {
                match path.into_os_string().into_string() {
                    Ok(name) => self.output = name,
                    Err(_) => self.error = tr("Chemin UTF-8 attendu").into(),
                }
            }
        });
    }

    fn choose_range(&mut self, ui: &mut Ui, tab: &Tab, unit: u64) -> io::Result<Range<u64>> {
        let size = tab.doc.len();
        ui.horizontal_wrapped(|ui| {
            let selection = tab.cursor.selection(size);
            let all = ui.button(tr("Tout le document")).clicked();
            let selected = ui
                .add_enabled(selection.is_some(), Button::new(tr("Sélection")))
                .clicked();
            if let Some(r) = if all {
                Some(0..size)
            } else {
                selection.filter(|_| selected)
            } {
                self.sectors = false;
                self.start = r.start.to_string();
                self.count = (r.end - r.start).to_string();
                self.error.clear();
                self.notice.clear();
            }
        });
        ui.add_space(8.);
        self.units(ui, unit, size);
        for (label, value) in [("Début", &mut self.start), ("Longueur", &mut self.count)] {
            ui.horizontal(|ui| {
                ui.add_sized([85., 24.], Label::new(tr(label)).halign(Align::Min));
                let width = ui.available_width().min(245.);
                let input = TextEdit::singleline(value)
                    .desired_width(width)
                    .font(TextStyle::Monospace);
                if ui.add(input).changed() {
                    self.error.clear();
                    self.notice.clear();
                }
            });
        }
        let range = parse_range(
            &self.start,
            &self.count,
            if self.sectors { unit } else { 1 },
            size,
        );
        match &range {
            Ok(r) => {
                ui.label(mono(
                    format!(
                        "0x{:X} → 0x{:X}   ·   {}",
                        r.start,
                        r.end - 1,
                        bytes(r.end - r.start)
                    ),
                    colors().value,
                ));
            }
            Err(e) => {
                ui.colored_label(colors().warning, e.to_string());
            }
        }
        range
    }

    fn image_ui(&mut self, ui: &mut Ui, tab: &Tab) {
        ui.columns(2, |cols| {
            let current=self.current.as_ref().unwrap();
            let boot=current.boot.as_ref();
            let unit=sector(tab,boot);
            ScrollArea::vertical().id_salt("geometry").show(&mut cols[0],|ui|geometry(ui,tab,boot,unit));
            ScrollArea::vertical().id_salt("image-plan").show(&mut cols[1],|ui|{
                ui.heading(tr("Créer une image"));
                ui.add_space(6.);
                let range=self.choose_range(ui,tab,unit);
                self.destination(ui);
                ui.add_space(8.);
                let valid=range.is_ok() && !self.output.trim().is_empty();
                if ui.add_enabled(valid,Button::new(tr("Créer l’image"))).clicked() && let Ok(range)=range {
                    self.write(tab.doc.snapshot().clone(),range,PathBuf::from(&self.output));
                }
                ui.label(small(tr("Copie brute sans en-tête. Les fichiers existants sont préservés.")));
                if tab.device.is_some() {
                    ui.colored_label(colors().warning,tr("Utilisez un autre support pour la destination. Les données en cours de modification peuvent produire une image incohérente."));
                }
            });
        });
    }
}
