use super::*;
use crate::{interface::tr, locations, secondary, theme::*};
use eframe::egui::*;

impl Catalogue {
    fn sources(&mut self, ui: &mut Ui) {
        let mut source = None;
        ui.horizontal_wrapped(|ui| {
            if ui.button(tr("Exemples intégrés")).clicked() {
                source = Some(Source::BuiltIn);
            }
            let response = ui.add(
                TextEdit::singleline(&mut self.file)
                    .desired_width((ui.available_width() - 544.).max(122.))
                    .hint_text(tr("Paquet .hfpkg ou 010Repository.xml")),
            );
            if ui.button(tr("Parcourir…")).clicked()
                && let Some(path) = locations::CatalogueFile
                    .dialog()
                    .add_filter(tr("Catalogue"), &["hfpkg", "zip", "xml", "hflist"])
                    .pick_file()
            {
                self.file = path.to_string_lossy().into_owned();
                source = Some(Source::File(path));
            }
            if ui
                .add_enabled(!self.file.is_empty(), Button::new(tr("Charger")))
                .clicked()
                || response.lost_focus()
                    && ui.input(|i| i.key_pressed(eframe::egui::Key::Enter))
                    && !self.file.is_empty()
            {
                source = Some(Source::File(self.file.trim().into()));
            }
            if self.data.is_some() && self.loading.is_none() && ui.button(tr("Listes…")).clicked()
            {
                self.exchange.open = true;
            }
            if ui.button(tr("Suivi…")).clicked() {
                self.monitor.enter(&self.file);
            }
            if ui.button(tr("Actualiser")).clicked() {
                self.notice.clear();
                self.errors.clear();
                self.reload();
            }
        });
        if let Some(source) = source {
            self.notice.clear();
            self.errors.clear();
            self.load(source);
        }
    }

    fn filters(&mut self, ui: &mut Ui, rows: &[Row]) {
        let f = &mut self.filters;
        ui.horizontal_wrapped(|ui| {
            ui.add(
                TextEdit::singleline(&mut f.query)
                    .desired_width(172.)
                    .hint_text(tr("Nom, auteur, masque…")),
            );
            ComboBox::from_id_salt("family")
                .width(110.)
                .selected_text(tr(f.kind.map_or("Tous les types", Kind::label)))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut f.kind, None, tr("Tous les types"));
                    for kind in rows
                        .iter()
                        .map(|r| r.entry.key.kind)
                        .collect::<BTreeSet<_>>()
                    {
                        ui.selectable_value(&mut f.kind, Some(kind), tr(kind.label()));
                    }
                });
            for (id, field, title) in [
                (0, &mut f.category, tr("Catégories")),
                (1, &mut f.author, tr("Auteurs")),
            ] {
                ComboBox::from_id_salt(("criteria", id))
                    .width(118.)
                    .selected_text(if field.is_empty() {
                        tr(title)
                    } else {
                        field.as_str()
                    })
                    .truncate()
                    .show_ui(ui, |ui| {
                        ui.set_max_width(320.);
                        ui.selectable_value(field, String::new(), tr(title));
                        let values = rows
                            .iter()
                            .map(|row| {
                                let info = &row.entry.releases[0].info;
                                if id == 0 {
                                    &info.category
                                } else {
                                    &info.authors
                                }
                            })
                            .filter(|s| !s.is_empty())
                            .collect::<BTreeSet<_>>();
                        for value in values {
                            ui.selectable_value(field, value.clone(), value);
                        }
                    });
            }
            ui.checkbox(&mut f.installed, tr("Installés"));
            ComboBox::from_id_salt("sort")
                .width(97.)
                .selected_text(tr(if f.dated {
                    "Plus récents"
                } else {
                    "Nom A–Z"
                }))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut f.dated, false, tr("Nom A–Z"));
                    ui.selectable_value(&mut f.dated, true, tr("Plus récents"));
                });
            if ui.button(tr("Effacer")).clicked() {
                *f = Filters::default();
            }
        });
    }

    fn list(&mut self, ui: &mut Ui, rows: &[Row], ids: &[usize], height: f32) {
        let stride = ui.text_style_height(&TextStyle::Body).max(15.)
            + ui.text_style_height(&TextStyle::Small)
            + 12.;
        ScrollArea::vertical()
            .id_salt("resources")
            .max_height(height)
            .auto_shrink([false, false])
            .show_rows(ui, stride, ids.len(), |ui, range| {
                for n in range {
                    let index = ids[n];
                    let row = &rows[index];
                    let mut selected = false;
                    let (rect, response) =
                        ui.allocate_exact_size(vec2(ui.available_width(), stride), Sense::click());
                    if response.clicked() {
                        selected = true;
                    }
                    let color = if self.selected == index {
                        colors().selection
                    } else if response.hovered() {
                        colors().surface
                    } else {
                        colors().panel
                    };
                    ui.painter().rect_filled(rect, 4., color);
                    let info = &row.entry.releases[0].info;
                    let status = tr(row.local.status.label());
                    let tint = match row.local.status {
                        Status::Update | Status::Modified | Status::Error => colors().warning,
                        Status::Installed => colors().value,
                        _ => colors().muted,
                    };
                    let font = TextStyle::Small.resolve(ui.style());
                    let status_width = ui
                        .painter()
                        .layout_no_wrap(status.into(), font.clone(), tint)
                        .size()
                        .x;
                    let area = rect.shrink2(vec2(8., 4.));
                    ui.painter().with_clip_rect(area).text(
                        area.right_top(),
                        Align2::RIGHT_TOP,
                        status,
                        font.clone(),
                        tint,
                    );
                    let mut left = area;
                    left.max.x = (left.right() - status_width - 6.).max(left.left());
                    ui.painter().with_clip_rect(left).text(
                        area.left_top(),
                        Align2::LEFT_TOP,
                        &row.entry.key.filename,
                        TextStyle::Body.resolve(ui.style()),
                        colors().text,
                    );
                    let note = [
                        tr(row.entry.key.kind.label()),
                        &info.version,
                        &info.date,
                        &info.authors,
                    ]
                    .into_iter()
                    .filter(|s| !s.is_empty() && *s != "—")
                    .collect::<Vec<_>>()
                    .join("  ·  ");
                    ui.painter().with_clip_rect(area).text(
                        area.left_bottom(),
                        Align2::LEFT_BOTTOM,
                        note,
                        font,
                        colors().muted,
                    );
                    response.on_hover_text(&info.description);
                    if selected {
                        self.selected = index;
                        self.release = 0;
                    }
                }
            });
    }

    fn details(&mut self, ui: &mut Ui, row: &Row, root: &Path, height: f32) {
        let entry = &row.entry;
        let local = &row.local;
        let key = &entry.key;
        ScrollArea::vertical()
            .id_salt(("details", &key.filename))
            .max_height(height)
            .auto_shrink([false, false])
            .show(ui, |ui| self.detail_content(ui, entry, local, key, root));
    }

    fn detail_content(
        &mut self,
        ui: &mut Ui,
        entry: &Entry,
        local: &Local,
        key: &super::Key,
        root: &Path,
    ) {
        ui.heading(&key.filename);
        ui.horizontal_wrapped(|ui| {
            ui.label(small(tr(key.kind.label())));
            ui.label(tr(local.status.label()));
            if let Some(path) = &local.file
                && ui.button(tr("Ouvrir")).clicked()
            {
                self.open_file = Some(path.clone());
            }
        });
        if !local.detail.is_empty() {
            ui.add(Label::new(small(&local.detail)).truncate())
                .on_hover_text(&local.detail);
        }
        if let Some(sha) = &local.sha256 {
            ui.horizontal(|ui| {
                if ui.small_button(tr("Copier l’empreinte locale")).clicked() {
                    ui.ctx().copy_text(sha.clone());
                }
                ui.add(Label::new(small(format!("SHA-256 · {sha}"))).truncate())
                    .on_hover_text(sha);
            });
        }
        let dest = root.join(key.relative());
        let file = local.file.as_deref().unwrap_or(&dest).display().to_string();
        ui.add(Label::new(small(&file)).truncate())
            .on_hover_text(file);
        ui.separator();
        self.release = self.release.min(entry.releases.len() - 1);
        let line = |i: usize| {
            let r = &entry.releases[i];
            let mut line = r.info.version.clone();
            if !r.info.date.is_empty() {
                line.push_str(" · ");
                line.push_str(&r.info.date);
            }
            if matches!(r.payload, Payload::Delta(_)) {
                line.push_str(" · Δ");
            }
            line
        };
        if entry.releases.len() > 1 {
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("Historique"));
                ComboBox::from_id_salt("catalogue-history")
                    .selected_text(line(self.release))
                    .width(201.)
                    .show_ui(ui, |ui| {
                        for i in 0..entry.releases.len() {
                            ui.selectable_value(&mut self.release, i, line(i));
                        }
                    });
            });
        } else if line(0) != "—" {
            ui.label(format!("{} · {}", tr("Version"), line(0)));
        }
        let release = &entry.releases[self.release];
        let info = &release.info;
        if !info.description.is_empty() {
            ui.label(&info.description);
        }
        for (title, value) in [
            (tr("Auteurs"), &info.authors),
            (tr("Catégorie"), &info.category),
            (tr("Version requise"), &info.requires),
            (tr("Masques"), &info.masks),
            ("Signature", &info.signature),
            (tr("Modification"), &info.changes),
            (tr("Par"), &info.change_by),
        ] {
            if !value.is_empty() {
                ui.label(format!("{} · {value}", tr(title)));
            }
        }
        match &release.payload {
            Payload::Delta(from) => {
                ui.colored_label(
                    colors().warning,
                    format!(
                        "{} {from}. {}",
                        tr("Correctif différentiel depuis"),
                        tr("Choisissez une version complète dans l’historique.")
                    ),
                );
            }
            Payload::Unavailable => {
                ui.colored_label(
                    colors().warning,
                    tr("Archive ZIP absente. Consultation seule."),
                );
            }
            _ => {}
        }
        if release.digest.is_empty()
            && self
                .data
                .as_ref()
                .is_some_and(|d| d.source == Source::Inventory)
        {
            ui.label(small(tr("Informations lues sur ce poste.")));
        } else if release.digest.is_empty() {
            ui.label(small(tr("Fiche seule, sans fichier joint.")));
        } else {
            ui.horizontal(|ui| {
                if ui.small_button(tr("Copier l’empreinte")).clicked() {
                    ui.ctx().copy_text(release.digest.clone());
                }
                let digest = format!(
                    "{} · {}",
                    if release.digest.len() == 40 {
                        "SHA-1"
                    } else {
                        "SHA-256"
                    },
                    release.digest
                );
                ui.add(Label::new(small(&digest)).truncate())
                    .on_hover_text(digest);
            });
        }
        ui.label(format!(
            "{} · {}",
            tr("Permissions déclarées"),
            if info.permissions.is_empty() {
                tr("Aucune indication").into()
            } else {
                info.permissions.join(", ")
            }
        ));
        ui.label(small(tr("Installation locale uniquement. Aucun fichier n’est exécuté et aucun droit n’est accordé.")));
        if let Some(prev) = &local.receipt.previous {
            ui.label(small(format!(
                "{} · {}",
                tr("Version précédente"),
                prev.version
            )));
        }
        ui.horizontal_wrapped(|ui| {
            if local.allows(Action::Merge, release)
                && matches!(key.kind, Kind::Model | Kind::Script | Kind::Library)
                && ui.button(tr("Comparer…")).clicked()
                && let Some(data) = self.data.clone()
            {
                let (id, version) = (self.selected, self.release);
                self.errors.clear();
                self.comparing = Some(Job::named("Comparaison des versions", move |_| {
                    review::Review::load(&data, id, version)
                }));
            }
            for action in [
                Action::Install,
                Action::Update,
                Action::Remove,
                Action::Restore,
            ] {
                if local.allows(action, release)
                    && (action != Action::Update || self.release == 0)
                    && ui.button(tr(action.label())).clicked()
                {
                    self.plan = Some(Plan {
                        merged: None,
                        action,
                        items: vec![(self.selected, self.release)],
                    });
                }
            }
        });
    }

    fn browse(&mut self, ui: &mut Ui, d: &Contents) {
        self.filters(ui, &d.rows);
        let ids = self.filters.apply(&d.rows);
        if !ids.contains(&self.selected)
            && let Some(id) = ids.first()
        {
            self.selected = *id;
            self.release = 0;
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(mono(
                format!("{} / {}", ids.len(), d.rows.len()),
                colors().value,
            ));
            let items: Vec<_> = d
                .rows
                .iter()
                .enumerate()
                .filter(|(_, r)| r.local.allows(Action::Update, &r.entry.releases[0]))
                .map(|(i, _)| (i, 0))
                .collect();
            if !items.is_empty()
                && ui
                    .button(format!("{} ({})", tr("Tout mettre à jour"), items.len()))
                    .clicked()
            {
                self.plan = Some(Plan {
                    merged: None,
                    action: Action::Update,
                    items,
                });
            }
            self.preference(ui);
            if ui.button(tr("Préparer un paquet…")).clicked() {
                self.submission = Some(Box::default());
            }
            let source = match &d.source {
                Source::BuiltIn => tr("Exemples intégrés").to_owned(),
                Source::File(path) => path.display().to_string(),
                Source::Inventory => tr("Catalogue local").to_owned(),
                Source::Saved => tr("Copie hors ligne").to_owned(),
            };
            ui.add(Label::new(small(&source)).truncate())
                .on_hover_text(source);
        });
        ui.separator();
        if ids.is_empty() {
            ui.label(tr("Aucune ressource correspondante"));
            return;
        }
        let h = (ui.available_height() - 6.).max(195.);
        if ui.available_width() >= 575. {
            ui.columns(2, |cols| {
                self.list(&mut cols[0], &d.rows, &ids, h);
                self.details(&mut cols[1], &d.rows[self.selected], &d.roots.profile, h);
            });
        } else {
            self.list(ui, &d.rows, &ids, h * 0.4);
            self.details(ui, &d.rows[self.selected], &d.roots.profile, h * 0.6);
        }
    }

    fn confirm(&mut self, ui: &mut Ui, d: &Contents, plan: &Plan) -> bool {
        ui.heading(format!(
            "{} · {}",
            tr(plan.action.label()),
            plan.items.len()
        ));
        ui.label(tr("Vérifiez la destination et les permissions déclarées. Seuls les fichiers indiqués seront modifiés."));
        ui.label(small(tr("L’empreinte vérifie le contenu du fichier. Elle ne garantit pas l’identité de l’auteur du paquet.")));
        ScrollArea::vertical()
            .max_height((ui.available_height() - 60.).max(100.))
            .show(ui, |ui| {
                for &(id, index) in &plan.items {
                    let row = &d.rows[id];
                    let release = &row.entry.releases[index];
                    let version = match plan.action {
                        Action::Restore => row
                            .local
                            .receipt
                            .previous
                            .as_ref()
                            .map(|v| v.version.as_str()),
                        Action::Remove => row
                            .local
                            .receipt
                            .current
                            .as_ref()
                            .map(|v| v.version.as_str()),
                        _ => Some(release.info.version.as_str()),
                    };
                    ui.separator();
                    ui.label(mono(
                        format!(
                            "{}  ·  {}",
                            row.entry.key.filename,
                            version.unwrap_or_default()
                        ),
                        colors().accent,
                    ));
                    ui.label(small(
                        d.roots
                            .profile
                            .join(row.entry.key.relative())
                            .display()
                            .to_string(),
                    ));
                    if matches!(
                        plan.action,
                        Action::Install | Action::Update | Action::Merge | Action::Replace
                    ) {
                        let permissions = &release.info.permissions;
                        ui.label(format!(
                            "{} · {}",
                            tr("Permissions déclarées"),
                            if permissions.is_empty() {
                                tr("Aucune indication").into()
                            } else {
                                permissions.join(", ")
                            }
                        ));
                    }
                }
            });
        ui.separator();
        let mut confirm = false;
        ui.horizontal(|ui| {
            if ui.button(tr("Annuler")).clicked() {
                self.plan = None;
            }
            if ui.button(tr("Confirmer")).clicked() {
                confirm = true;
            }
        });
        confirm
    }

    pub(super) fn show(
        &mut self,
        ctx: &Context,
        enabled: bool,
        tabs: &[crate::Tab],
        settings: &crate::services::Settings,
    ) -> Option<Plan> {
        let mut open = self.open;
        let mut start = None;
        secondary::tool(
            ctx,
            Id::unique("catalogue"),
            "Catalogue de ressources",
            &mut open,
            enabled,
            |w| w.default_size([904., 528.]).resizable(true),
            |ui| {
                ui.set_min_width(ui.available_width().min(420.));
                ui.set_min_height(ui.available_height().min(342.));
                if let Some(job) = self.working.as_ref() {
                    ui.add(
                        ProgressBar::new(job.percent() as f32 / 100.)
                            .show_percentage()
                            .text(tr("Installation du catalogue")),
                    );
                    if ui.button(tr("Arrêter après ce fichier")).clicked() {
                        job.cancel();
                    }
                    return;
                }
                let data = self.data.clone();
                if let Some(plan) = self.plan.clone()
                    && let Some(d) = &data
                {
                    if self.confirm(ui, d, &plan) {
                        start = self.plan.take();
                    }
                    return;
                }
                if self.comparing.is_some() {
                    ui.spinner();
                    ui.label(tr("Comparaison des versions"));
                    if ui.button(tr("Annuler")).clicked() {
                        self.comparing = None;
                    }
                    return;
                }
                if let Some(review) = &mut self.review {
                    match review.show(ui) {
                        review::Response::Back => self.review = None,
                        review::Response::Stay => {}
                        review::Response::Prepare(plan) => self.plan = Some(plan),
                    }
                    return;
                }
                if (self.exchange.open || self.exchange.busy())
                    && let Some(d) = &data
                {
                    self.exchange.show(ui, d, &self.filters, tabs);
                    return;
                }
                if self.monitor.open {
                    if let Some(source) = self.monitor.show(ui, settings) {
                        self.errors.clear();
                        self.notice.clear();
                        self.load(source);
                    }
                    return;
                }
                if let Some(form) = self.submission.as_mut() {
                    match form.show(ui) {
                        submission::Response::Stay => {}
                        submission::Response::Close => self.submission = None,
                        submission::Response::Open(path) => {
                            self.file = path.display().to_string();
                            self.submission = None;
                            self.notice.clear();
                            self.errors.clear();
                            self.load(Source::File(path));
                        }
                    }
                    return;
                }
                self.sources(ui);
                if let Some(job) = self.loading.as_ref() {
                    ui.add(
                        ProgressBar::new(job.percent() as f32 / 100.)
                            .show_percentage()
                            .text(tr("Lecture du catalogue")),
                    );
                    if ui.button(tr("Annuler")).clicked() {
                        job.cancel();
                    }
                    return;
                }
                if !self.notice.is_empty() {
                    ui.label(&self.notice);
                }
                if !self.errors.is_empty() {
                    ScrollArea::vertical()
                        .id_salt("failures")
                        .max_height(66.)
                        .show(ui, |ui| {
                            for e in &self.errors {
                                ui.colored_label(colors().warning, e);
                            }
                        });
                }
                if let Some(d) = data {
                    self.browse(ui, &d);
                }
            },
        );
        self.open = open;
        if !open {
            self.exchange.close();
            self.monitor.open = false;
            self.comparing = None;
            self.review = None;
            self.plan = None;
        }
        start
    }
}
