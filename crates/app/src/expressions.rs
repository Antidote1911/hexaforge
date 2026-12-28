use crate::interface::say;
use crate::interface::tr;
use crate::{Tab, documents::Completion, job::Job, theme::*, widgets::progress};
use eframe::egui::*;
use hexaforge_editor::{
    Cursor,
    text::{
        Encoding,
        expressions::{Plan, Prepared, Request, literal},
    },
};
use std::{io, ops::Range, sync::Arc, time::Duration};

#[derive(Default)]
pub struct Expressions {
    pub active: bool,
    pub focus: bool,
    maximum: u16,
    included: hexaforge_search::Selection,
    request: Request,
    replace: bool,
    replacement: String,
    scope: Option<Range<u64>>,
    previous_scope: Option<Range<u64>>,
    revision: Option<u64>,
    job: Option<Job<Plan>>,
    plan: Option<Arc<Plan>>,
    current: Option<usize>,
    scroll: bool,
    status: String,
}
impl Expressions {
    pub fn code_options(&mut self, limit: Option<u64>, enc: Encoding) {
        self.request.limit = limit.map(|n| n.min(100_000) as usize);
        if self.request.pattern.is_empty() {
            self.request.encoding = Some(enc);
        }
    }
    pub fn use_wildcards(&mut self, pattern: &str) {
        self.maximum = self.maximum.max(32);
        self.request.wildcards = Some(self.maximum);
        self.request.encoding = None;
        self.request.pattern = pattern.to_owned();
        self.focus = true;
    }
    pub fn invalidate(&mut self, revision: u64) {
        if self.revision.is_some_and(|r| r != revision) {
            self.reset();
            self.status = tr("Le document a changé. Relancez la recherche.").into();
        }
    }
    fn reset(&mut self) {
        self.job = None;
        self.plan = None;
        self.included.all(true);
        self.revision = None;
        self.current = None;
        self.scope = None;
        self.previous_scope = None;
    }
    pub fn highlight(&self, at: u64) -> bool {
        if !self.active {
            return false;
        }
        let Some(p) = &self.plan else {
            return false;
        };
        let i = p.hits.partition_point(|h| h.range.start <= at);
        i > 0 && p.hits[i - 1].range.contains(&at)
    }
    fn jump(&mut self, cursor: &mut Cursor, index: usize) {
        if let Some(hit) = self.plan.as_ref().and_then(|p| p.hits.get(index)) {
            cursor.select(hit.range.clone());
            self.current = Some(index);
        }
    }
    pub fn navigate(&mut self, cursor: &mut Cursor, back: bool) {
        let Some(n) = self.plan.as_ref().map(|p| p.hits.len()).filter(|&n| n > 0) else {
            return;
        };
        let index = match (self.current, back) {
            (None, false) => 0,
            (None, true) | (Some(0), true) => n - 1,
            (Some(i), true) => i - 1,
            (Some(i), false) => (i + 1) % n,
        };
        self.jump(cursor, index);
        self.scroll = true;
    }
    fn scan(&mut self, doc: &hexaforge_core::Document) {
        self.included.all(true);
        let source = doc.snapshot().clone();
        let range = self.scope.clone().unwrap_or(0..source.len());
        let request = self.request.clone();
        self.status.clear();
        self.revision = Some(doc.revision());
        self.previous_scope = self.scope.clone();
        self.job = Some(Job::named(
            tr("Recherche par expression"),
            move |progress| request.scan(source, range, progress),
        ));
        self.plan = None;
        self.included.all(true);
        self.current = None;
    }
    fn poll(&mut self, ui: &Ui, cursor: &mut Cursor) {
        if let Some(result) = Job::poll(&mut self.job) {
            match result {
                Ok(p) => {
                    self.plan = Some(Arc::new(p));
                    self.jump(cursor, 0);
                    self.scroll = true;
                }
                Err(e) => self.status = e.to_string(),
            }
        }
        if self.job.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(32));
        }
    }
    fn parameters(&mut self, ui: &mut Ui) {
        let b = ui.button("Options");
        Popup::menu(&b)
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.set_width(270.);
                ui.checkbox(&mut self.request.ignore_case, tr("Ignorer la casse"));
                ui.checkbox(&mut self.request.multiline, tr("^ et $ à chaque ligne"));
                ui.checkbox(
                    &mut self.request.dot_all,
                    tr("Le point accepte aussi les retours"),
                );
                ui.separator();
                ui.strong(tr("Modèle de remplacement"));
                for (code, label) in [
                    (r"$0", tr("Occurrence entière")),
                    (r"$1  \1", tr("Capture numérotée")),
                    (tr(r"${nom}"), tr("Capture nommée")),
                    (r"\U…\E", tr("Majuscules")),
                    (r"\L…\E", tr("Minuscules")),
                    (r"\u  \l", tr("Une lettre")),
                    (r"\n  \r  \t", tr("Retours, tabulation")),
                    (r"\x00", tr("Valeur hexadécimale")),
                    (r"$$", tr("Signe dollar")),
                ] {
                    ui.horizontal(|ui| {
                        ui.add_sized([78., 18.], Label::new(mono(code, colors().accent)));
                        ui.label(label);
                    });
                }
            });
    }
}
pub fn show(ui: &mut Ui, t: &mut Tab, visible: &mut bool, message: &mut String) {
    use crate::find::actions;
    let mut command = None;
    ui.set_min_height(ui.available_height());
    let state = &mut t.expressions;
    state.poll(ui, &mut t.cursor);
    let len = t.doc.len();
    let selection = t.cursor.selection(len);
    let mut launch = false;
    ui.horizontal_wrapped(|ui| {
        ui.strong(if state.request.wildcards.is_some() {
            tr("Motif")
        } else {
            "Expression"
        });
        let input = ui.add(
            TextEdit::singleline(&mut state.request.pattern)
                .font(TextStyle::Monospace)
                .desired_width(277.)
                .hint_text(if state.request.wildcards.is_some() {
                    tr(r"Capteur * - ?")
                } else {
                    tr(r"(?P<nom>\w+)=(\d+)")
                }),
        );
        if std::mem::take(&mut state.focus) {
            input.request_focus();
        }
        launch = input.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        crate::encodings::chooser(
            "expression-encoding",
            133.,
            state.request.encoding.map_or(tr("Octets"), Encoding::name),
        )
        .show_ui(ui, |ui| {
            if ui
                .selectable_value(&mut state.request.encoding, None, tr("Octets"))
                .clicked()
            {
                ui.close();
            }
            if let Some(e) = crate::encodings::menu(ui, state.request.encoding, &Encoding::ALL) {
                state.request.encoding = Some(e);
            }
        });
        if ui
            .add_enabled(selection.is_some(), Button::new(tr("Depuis sélection")))
            .on_hover_text(tr(
                "Utiliser littéralement les données sélectionnées comme motif",
            ))
            .clicked()
            && let Some(r) = selection.clone()
        {
            match literal(t.doc.snapshot(), r, state.request.encoding) {
                Ok(s) => {
                    state.request.pattern = s;
                    state.status.clear();
                }
                Err(e) => state.status = e.to_string(),
            }
        }
        let mut wild = state.request.wildcards.is_some();
        if ui.toggle_value(&mut wild, tr("Jokers")).changed() {
            if state.maximum == 0 {
                state.maximum = 32;
            }
            state.request.wildcards = wild.then_some(state.maximum);
        }
        state.parameters(ui);
        ui.toggle_value(&mut state.replace, tr("Remplacer"));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.button("×").on_hover_text(tr("Fermer")).clicked() {
                *visible = false;
                state.job = None;
            }
        });
    });
    if state.request.wildcards.is_some() {
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Longueur maximale de *"));
            ui.add(DragValue::new(&mut state.maximum).range(1..=4096));
            let unit = if state.request.encoding.is_some() {
                tr("caractère")
            } else {
                tr("octet")
            };
            ui.label(small(say!(
                "? pour un {unit} · * pour zéro à {} · \\? et \\* pour les signes littéraux" => "? for one {unit} · * for zero to {} · \\? and \\* for literal characters",
                state.maximum
            )));
            state.request.wildcards = Some(state.maximum);
        });
    }
    if state.replace {
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Remplacer par"));
            let input = ui.add(
                TextEdit::singleline(&mut state.replacement)
                    .font(TextStyle::Monospace)
                    .desired_width(342.)
                    .hint_text(tr("Vide pour supprimer")),
            );
            launch |= input.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            ui.label(small(tr(r"$1   ${nom}   \U…\E   \L…\E")));
        });
    }
    state.request.replace = state.replace.then(|| state.replacement.clone());
    let mut apply = None;
    let mut step = None;
    ui.horizontal_wrapped(|ui| {
        let mut within = state.scope.is_some();
        if ui
            .add_enabled(
                within || selection.is_some(),
                Checkbox::new(&mut within, tr("Dans la sélection")),
            )
            .changed()
        {
            state.scope = selection.filter(|_| within);
            state.revision = Some(t.doc.revision());
        }
        if let Some(span) = &state.scope {
            ui.label(mono(
                format!(
                    "0x{:X} – 0x{:X}",
                    t.base.display(span.start),
                    t.base.display(span.end - 1)
                ),
                colors().accent,
            ));
        }
        if let Some(j) = &state.job {
            progress(ui, "Recherche", j);
        } else {
            launch |= ui
                .add(
                    Button::new(if state.replace {
                        tr("Prévisualiser")
                    } else {
                        tr("Rechercher")
                    })
                    .fill(colors().selection),
                )
                .clicked();
        }
        if let Some(p) = &state.plan {
            let outdated = p.request != state.request || state.previous_scope != state.scope;
            let n = p.hits.len();
            if p.limited {
                ui.colored_label(
                    colors().warning,
                    say!("Aperçu limité à {n} résultats" => "Preview limited to {n} results"),
                );
            } else if n == 0 {
                ui.label(small(tr("Aucun résultat")));
            } else {
                ui.colored_label(
                    colors().value,
                    format!("{} / {n}", state.current.map_or(0, |i| i + 1)),
                );
            }
            if n > 0 {
                if !outdated {
                    command = actions::menu(
                        ui,
                        t.save.is_none() && t.doc.capabilities().can_delete(),
                        p.limited,
                        state.previous_scope.is_some(),
                        Some(p.request.encoding.unwrap_or(t.text.encoding)),
                    );
                }
                if ui.button(tr("Précédent")).clicked() {
                    step = Some(true);
                }
                if ui.button(tr("Suivant")).clicked() {
                    step = Some(false);
                }
            }
            if outdated {
                ui.colored_label(colors().warning, tr("Relancer pour actualiser"));
            } else if state.replace && n > 0 {
                let editable = t.doc.capabilities().editable() && t.save.is_none();
                if ui
                    .add_enabled(
                        editable
                            && state
                                .current
                                .is_some_and(|i| state.included.contains(i as u64)),
                        Button::new(tr("Remplacer")),
                    )
                    .clicked()
                {
                    apply = Some(state.current);
                }
                let k = state.included.count(n as u64);
                if ui
                    .add_enabled(
                        editable && !p.limited && k > 0,
                        Button::new(if k == n as u64 {
                            tr("Tout remplacer")
                        } else {
                            tr("Remplacer les lignes cochées")
                        }),
                    )
                    .clicked()
                {
                    apply = Some(None);
                }
            }
        }
    });
    if let Some(back) = step {
        state.navigate(&mut t.cursor, back);
    }
    if launch {
        state.scan(&t.doc);
    }
    if !state.status.is_empty() {
        ui.colored_label(colors().warning, &state.status);
    }
    let Some(plan) = &state.plan else {
        if state.job.is_none() && state.status.is_empty() {
            ui.label(small(tr("Octets pour les données binaires, encodage pour le texte. Plage continue de 64 Mio maximum.")));
        }
        return;
    };
    if let Some(which) = apply {
        let plan = plan.clone();
        let choice = state.included.clone();
        t.save = Some(Job::blocking(
            tr("Remplacement par expression"),
            move |progress| {
                plan.prepare_where(which, |i| choice.contains(i as u64), progress)
                    .map(Completion::Expression)
            },
        ));
    }
    if plan.hits.is_empty() {
        return;
    }
    let replace = plan.request.replace.is_some();
    if replace {
        ui.horizontal_wrapped(|ui| {
            crate::substitution::pick_all(ui, &mut state.included, plan.hits.len() as u64)
        });
    }
    let cols = if replace { 2. } else { 1. };
    let width = ((ui.available_width() - 282.) / cols).max(170.);
    ui.separator();
    ui.horizontal(|ui| {
        if replace {
            ui.add_space(24.);
        }
        for (size, title) in [
            (154., tr("ADRESSE")),
            (65., tr("OCTETS")),
            (width, "OCCURRENCE"),
        ] {
            ui.add_sized([size, 16.], Label::new(small(title)));
        }
        if replace {
            ui.add_sized([width, 16.], Label::new(small(tr("REMPLACEMENT"))));
        }
    });
    let mut scroll = ScrollArea::both().id_salt("expr-rows").auto_shrink(false);
    if std::mem::take(&mut state.scroll)
        && let Some(index) = state.current
    {
        scroll = scroll.vertical_scroll_offset(index as f32 * (25. + ui.spacing().item_spacing.y));
    }
    let mut select = None;
    scroll.show_rows(ui, 25., plan.hits.len(), |ui, range| {
        for i in range {
            let hit = &plan.hits[i];
            let selected = Some(i) == state.current;
            ui.push_id(i, |ui| {
                ui.horizontal(|ui| {
                    if replace {
                        crate::substitution::pick(ui, &mut state.included, i as u64);
                    }
                    let address = mono(
                        format!("0x{:08X}", t.base.display(hit.range.start)),
                        colors().accent,
                    );
                    if ui
                        .add_sized(
                            [154., 24.],
                            Button::new(address).selected(selected).frame(selected),
                        )
                        .clicked()
                    {
                        select = Some(i);
                    }
                    ui.add_sized(
                        [65., 24.],
                        Label::new(small((hit.range.end - hit.range.start).to_string())),
                    );
                    for (s, color) in [
                        (
                            &hit.before,
                            if selected {
                                colors().accent
                            } else {
                                colors().text
                            },
                        ),
                        (&hit.after, colors().value),
                    ]
                    .into_iter()
                    .take(cols as usize)
                    {
                        if ui
                            .add_sized(
                                [width, 24.],
                                Label::new(mono(s, color)).sense(Sense::click()).truncate(),
                            )
                            .on_hover_text(s)
                            .clicked()
                        {
                            select = Some(i);
                        }
                    }
                });
            });
        }
    });
    if let Some(cmd) = command {
        let list = actions::Results::expression(plan, state.previous_scope.clone());
        cmd.execute(t, list, message);
        return;
    }
    if let Some(i) = select {
        state.jump(&mut t.cursor, i);
        t.reason = Some(tr("Expression régulière"));
    }
}
pub fn commit(t: &mut Tab, prepared: Prepared) -> io::Result<()> {
    let (n, span) = prepared.apply(&mut t.doc)?;
    t.cursor.select(span);
    t.invalidate();
    t.expressions.reset();
    t.expressions.status = if n == 1 {
        tr("Une occurrence remplacée").into()
    } else {
        say!("{n} occurrences remplacées" => "{n} matches replaced")
    };
    Ok(())
}
