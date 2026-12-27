use super::*;

#[derive(Default)]
pub(super) struct Form {
    pub selected: usize,
    pub input: String,
    initial: String,
    filter: String,
}

fn name(field: &Field) -> &str {
    if field.label().starts_with('[') {
        &field.path
    } else {
        field.label()
    }
}

impl Form {
    pub fn changed(&self) -> bool {
        self.input != self.initial
    }
    pub fn refresh(&mut self, s: &Session) {
        self.selected = self.selected.min(s.table.fields.len() - 1);
        let field = &s.table.fields[self.selected];
        self.initial = field
            .integer
            .map_or_else(|| field.value.clone(), |n| n.to_string());
        self.input.clone_from(&self.initial);
    }
    fn list(&mut self, ui: &mut Ui, s: &Session) {
        let w = ui.available_width();
        ui.add_enabled(
            !self.changed(),
            TextEdit::singleline(&mut self.filter)
                .hint_text(tr("Filtrer les champs…"))
                .desired_width(w),
        );
        let query = self.filter.to_lowercase();
        let indices: Vec<_> = s
            .table
            .fields
            .iter()
            .enumerate()
            .filter(|(_, f)| {
                query.is_empty()
                    || f.path.to_lowercase().contains(&query)
                    || f.label().to_lowercase().contains(&query)
            })
            .map(|(i, _)| i)
            .collect();
        ui.add_space(6.);
        if indices.is_empty() {
            ui.label(small(tr("Aucun champ trouvé")));
            return;
        }
        let stride =
            ui.text_style_height(&TextStyle::Body) + ui.text_style_height(&TextStyle::Small) + 14.;
        ScrollArea::vertical()
            .id_salt(("save-fields", &self.filter))
            .auto_shrink([false, false])
            .show_rows(ui, stride, indices.len(), |ui, range| {
                for &i in &indices[range] {
                    let field = &s.table.fields[i];
                    let (rect, response) = ui.allocate_exact_size(
                        vec2(ui.available_width(), stride),
                        if self.changed() {
                            Sense::hover()
                        } else {
                            Sense::click()
                        },
                    );
                    if response.clicked() {
                        self.selected = i;
                        self.refresh(s);
                    }
                    let bg = if i == self.selected {
                        colors().selection
                    } else if response.hovered() {
                        colors().surface
                    } else {
                        colors().panel
                    };
                    let p = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
                    p.rect_filled(rect, 4., bg);
                    let mut left = rect.shrink2(vec2(10., 4.));
                    let mut right = left;
                    left.max.x = rect.left() + rect.width() * 0.65;
                    right.min.x = left.right() + 6.;
                    let pl = p.with_clip_rect(left.intersect(p.clip_rect()));
                    pl.text(
                        left.left_top(),
                        Align2::LEFT_TOP,
                        name(field),
                        TextStyle::Body.resolve(ui.style()),
                        colors().text,
                    );
                    pl.text(
                        left.left_bottom(),
                        Align2::LEFT_BOTTOM,
                        &field.path,
                        TextStyle::Small.resolve(ui.style()),
                        colors().muted,
                    );
                    p.with_clip_rect(right.intersect(p.clip_rect())).text(
                        right.right_center(),
                        Align2::RIGHT_CENTER,
                        field.value.chars().take(64).collect::<String>(),
                        TextStyle::Monospace.resolve(ui.style()),
                        colors().value,
                    );
                    response.on_hover_text(&field.path);
                }
            });
    }
    pub fn show(&mut self, ui: &mut Ui, s: &Session, model: &Model) -> bool {
        let path = s.doc.path().unwrap();
        ui.horizontal_wrapped(|ui| {
            ui.heading(path.file_name().unwrap_or_default().to_string_lossy())
                .on_hover_text(path.to_string_lossy());
            ui.label(small(format!(
                "{} {}   ·   {} {}",
                s.doc.len(),
                tr("octets"),
                s.table.fields.len(),
                tr("champs")
            )));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add(
                    Label::new(mono(
                        model.path.file_name().unwrap_or_default().to_string_lossy(),
                        colors().accent,
                    ))
                    .truncate(),
                )
                .on_hover_text(model.path.to_string_lossy());
            });
        });
        ui.add_space(12.);
        let mut apply = false;
        ui.columns(2, |cols| {
            self.list(&mut cols[0],s);
            let ui=&mut cols[1];
            ScrollArea::vertical().id_salt("save-form").auto_shrink([false,false]).show(ui,|ui|{
                let field=&s.table.fields[self.selected];
                Frame::new().fill(colors().panel).corner_radius(6.).inner_margin(16).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.heading(name(field));
                    ui.label(mono(&field.path,colors().accent));
                    ui.add_space(4.);
                    let width=field.range.end-field.range.start;
                    ui.label(small(format!("{}   ·   0x{:X}   ·   {width} {}   ·   {}",field.type_name,field.range.start,tr(if width==1 {"octet"}else{"octets"}),if field.big {"BE"}else{"LE"})));
                    if !field.comment.is_empty(){ui.label(&field.comment);}
                    ui.add_space(14.);
                    ui.label(small(tr("Valeur actuelle")));
                    ui.label(mono(&field.value,colors().value).size(22.));
                    ui.add_space(12.);
                    if editable(field).is_some() && s.doc.capabilities().overwrite {
                        ui.label(tr("Nouvelle valeur"));
                        let input=ui.add(TextEdit::singleline(&mut self.input).font(TextStyle::Monospace).char_limit(64).desired_width(f32::INFINITY).id_salt(("field",self.selected,s.doc.revision())));
                        apply |= self.changed() && input.lost_focus() && ui.input(|i|i.key_pressed(Key::Enter));
                        ui.add_space(6.);
                        ui.horizontal_wrapped(|ui|{
                            apply |= ui.add_enabled(self.changed(),Button::new(tr("Appliquer"))).clicked();
                            if ui.add_enabled(self.changed(),Button::new(tr("Abandonner la saisie"))).clicked() {
                                self.input.clone_from(&self.initial);
                            }
                        });
                        ui.add_space(10.);
                        ui.label(small(tr("Appliquer vérifie le modèle. Enregistrer écrit les changements sur disque.")));
                    } else {ui.label(small(tr("Champ en lecture seule")));}
                });
                if !s.table.console.trim().is_empty(){
                    ui.add_space(14.);
                    ui.label(small(tr("Console du modèle")));
                    ui.label(mono(s.table.console.trim(),colors().text));
                }
            });
        });
        apply
    }
}
