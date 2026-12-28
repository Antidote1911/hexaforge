pub(crate) mod desk;
mod external;
use crate::interface::say;
use crate::interface::tr;
use crate::{Action, App, Tab, icons::Icon, tab::hex_string, theme::*, toolbar};
pub(crate) use desk::Calculator;
use eframe::egui::*;
use hexaforge_editor::calculator::{Variables, evaluate, representations};
use std::collections::VecDeque;

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Mode {
    #[default]
    Actions,
    Tabs,
    Jump,
    Calculate,
    Web,
    System,
}
impl Mode {
    fn hint(self) -> &'static str {
        match self {
            Self::Actions => tr("Commande, onglet ou raccourci…"),
            Self::Tabs => tr("Nom ou chemin du fichier…"),
            Self::Jump => tr("0x1000, +32, <16 ou @0x10"),
            Self::Calculate => tr("Exemple   (taille - offset) / 4"),
            Self::Web => "https://example.org/",
            Self::System if cfg!(windows) => r"C:\Windows\System32\notepad.exe",
            Self::System => "/usr/bin/gedit",
        }
    }
}
enum Target {
    Command(Action),
    Tab(usize),
    Jump(u64),
}
struct Entry {
    target: Target,
    title: String,
    detail: String,
    enabled: bool,
}
fn normalized(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'â' | 'à' => 'a',
            'û' | 'ù' => 'u',
            'ô' => 'o',
            'ç' => 'c',
            '’' => '\'',
            _ => c,
        })
        .collect()
}
fn matches(query: &str, label: &str) -> bool {
    let label = normalized(label);
    query.split_whitespace().all(|word| label.contains(word))
}
fn commands(app: &App, query: &str, mode: Mode) -> Vec<Entry> {
    let query = normalized(query);
    let mut list = Vec::new();
    let t = &app.tabs[app.active];
    if mode == Mode::Actions {
        for (command, original, shortcut) in app.keys.actions() {
            let label = crate::interface::command(original);
            if command == Action::Palette
                || !matches(&query, &format!("{label} {original} {shortcut}"))
            {
                continue;
            }
            let enabled = match command {
                Action::Back => app.timeline.back(),
                Action::Forward => app.timeline.forward(),
                Action::OpenExternal | Action::ShowFolder => t.source_path().is_some(),
                Action::Transfer => app.tabs.len() > 1,
                Action::PasteAs => t.save.is_none() && t.doc.capabilities().editable(),
                Action::Navigate(_) => !t.doc.is_empty(),
                _ => toolbar::available(command, t),
            };
            list.push(Entry {
                target: Target::Command(command),
                title: label.into(),
                detail: shortcut,
                enabled,
            });
        }
    }
    for (i, t) in app.tabs.iter().enumerate() {
        let title = t.title();
        let path = t
            .source_path()
            .map(|p| p.to_string_lossy())
            .unwrap_or_default();
        if matches(&query, &format!("{title} {path}")) {
            list.push(Entry {
                target: Target::Tab(i),
                title,
                detail: format!(
                    "{} {}   ·   {} {}",
                    tr("Onglet"),
                    i + 1,
                    t.doc.len(),
                    tr("o")
                ),
                enabled: true,
            });
        }
    }
    list.sort_by_key(|e| (!e.enabled, !normalized(&e.title).starts_with(&query)));
    list
}
#[derive(Clone)]
struct Record {
    expression: String,
    result: i128,
}
#[derive(Default)]
struct Line {
    query: String,
    focus: bool,
    seed: Option<i128>,
}
struct Integers {
    width: u32,
    history: VecDeque<Record>,
}
impl Default for Integers {
    fn default() -> Self {
        Self {
            width: 32,
            history: VecDeque::new(),
        }
    }
}
#[derive(Default)]
pub struct Palette {
    pub visible: bool,
    mode: Mode,
    line: Line,
    active: usize,
    reset_scroll: bool,
    integers: Integers,
    review: external::Review,
}
impl Palette {
    /// Open with a search already typed.
    pub(crate) fn propose(&mut self, query: &str) {
        self.open(false);
        self.line.query = query.into();
    }
    pub fn open(&mut self, calculate: bool) {
        self.switch(if calculate {
            Mode::Calculate
        } else {
            Mode::Actions
        });
        self.visible = true;
    }
    fn changed(&mut self) {
        self.review = Default::default();
        self.integers.changed(&mut self.line);
        self.active = 0;
        self.reset_scroll = true;
    }
    fn switch(&mut self, mode: Mode) {
        self.changed();
        self.mode = mode;
        self.active = 0;
        self.line.query.clear();
        self.line.focus = true;
    }
    pub fn desk(&mut self, calc: &mut Calculator, ctx: &Context, t: &Tab, enabled: bool) {
        calc.show(ctx, t, enabled, &mut self.integers);
    }
}
impl Integers {
    fn changed(&self, line: &mut Line) {
        line.seed = self.history.front().map(|r| r.result);
    }
    fn remember(&mut self, query: &str, value: i128) {
        let expression = query.trim().to_owned();
        self.history
            .retain(|r| r.expression != expression || r.result != value);
        self.history.push_front(Record {
            expression,
            result: value,
        });
        self.history.truncate(32);
    }
    fn variables(line: &Line, t: &Tab) -> Variables {
        Variables {
            offset: t.cursor.pos,
            address: t.base.display(t.cursor.pos),
            selection: t
                .cursor
                .selection(t.doc.len())
                .map_or(0, |r| r.end - r.start),
            length: t.doc.len(),
            previous: line.seed,
        }
    }
    fn calculate(&mut self, line: &mut Line, ui: &mut Ui, t: &Tab, enter: bool) {
        ui.horizontal_wrapped(|ui| {
            ui.label(small(tr("LARGEUR")));
            for n in [8, 16, 32, 64] {
                ui.selectable_value(&mut self.width, n, format!("{n} bits"));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(small(tr("Clic pour copier")));
            });
        });
        let result = (!line.query.trim().is_empty())
            .then(|| evaluate(&line.query, Self::variables(line, t)));
        match result {
            Some(Ok(value)) => {
                let mut save = enter;
                let values = representations(value, self.width);
                let mut labels = vec![(tr("Décimal"), value.to_string())];
                if let Ok([_, hex, oct, bin]) = &values {
                    labels.extend([
                        (tr("Hexadécimal"), hex.clone()),
                        ("Octal", oct.clone()),
                        (tr("Binaire"), bin.clone()),
                    ]);
                }
                Frame::new()
                    .fill(colors().background)
                    .corner_radius(6.)
                    .inner_margin(10.)
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        for (label, text) in labels {
                            let (r, response) = ui.allocate_exact_size(
                                vec2(ui.available_width(), 25.),
                                Sense::click(),
                            );
                            let p = ui.painter_at(r);
                            if response.hovered() {
                                p.rect_filled(r, 3., colors().surface);
                            }
                            p.text(
                                r.left_center() + vec2(4., 0.),
                                Align2::LEFT_CENTER,
                                label,
                                FontId::proportional(14.),
                                colors().muted,
                            );
                            let font =
                                ((r.width() - 110.) / (text.len() as f32 * 0.61)).clamp(10., 15.);
                            p.text(
                                r.right_center() - vec2(4., 0.),
                                Align2::RIGHT_CENTER,
                                &text,
                                FontId::monospace(font),
                                colors().value,
                            );
                            if response.on_hover_text(&text).clicked() {
                                ui.ctx().copy_text(text);
                                save = true;
                            }
                        }
                        if let Err(e) = values {
                            ui.colored_label(colors().warning, e.to_string());
                        }
                    });
                ui.horizontal_wrapped(|ui| {
                    if value >= 0 {
                        ui.label(mono(
                            say!(
                                "{:.3} Kio    {:.3} Mio    {:.3} Gio" => "{:.3} KiB    {:.3} MiB    {:.3} GiB",
                                value as f64 / 1024.,
                                value as f64 / 1048576.,
                                value as f64 / 1073741824.
                            ),
                            colors().accent,
                        ));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        save |= ui.button(tr("Mémoriser")).clicked();
                    });
                });
                if save {
                    self.remember(&line.query, value);
                    line.focus = true;
                }
            }
            Some(Err(e)) => {
                ui.colored_label(colors().warning, e.to_string());
            }
            None => {
                ui.label(small(tr(
                    "Saisissez un entier ou une expression. Exemple   1,5 Mio + 0x200",
                )));
            }
        }
        ui.label(small(tr("Variables   offset   adresse   taille   selection   ans     ·     +  −  *  /  %  <<  >>  &  |  ^  ~")));
        ui.separator();
        ui.horizontal(|ui| {
            ui.strong(tr("Calculs récents"));
            if !self.history.is_empty() && ui.small_button(tr("Effacer")).clicked() {
                self.history.clear();
                line.seed = None;
            }
        });
        if self.history.is_empty() {
            ui.label(small(tr(
                "Entrée mémorise le résultat. La variable ans le reprend dans le calcul suivant.",
            )));
        }
        let mut recall = None;
        ScrollArea::vertical().max_height(139.).show(ui, |ui| {
            for record in &self.history {
                ui.horizontal(|ui| {
                    if ui.small_button(tr("Copier")).clicked() {
                        ui.ctx().copy_text(record.result.to_string());
                    }
                    if ui
                        .button(mono(record.result.to_string(), colors().accent))
                        .on_hover_text(tr("Réutiliser le résultat"))
                        .clicked()
                    {
                        recall = Some(record.result.to_string());
                    }
                    if ui
                        .add(
                            Button::new(mono(&record.expression, colors().text))
                                .frame(false)
                                .truncate(),
                        )
                        .on_hover_text(tr("Reprendre l’expression"))
                        .clicked()
                    {
                        recall = Some(record.expression.clone());
                    }
                });
            }
        });
        if let Some(text) = recall {
            line.query = text;
            self.changed(line);
            line.focus = true;
        }
    }
}
impl Palette {
    fn list(&mut self, ui: &mut Ui, entries: &[Entry], enter: bool) -> Option<Target> {
        if entries.is_empty() {
            ui.label(small(tr("Aucune commande ni aucun onglet correspondant.")));
            return None;
        }
        self.active = self.active.min(entries.len() - 1);
        let dir =
            ui.input(|i| i.key_pressed(Key::ArrowDown) as i32 - i.key_pressed(Key::ArrowUp) as i32);
        if dir != 0 {
            for _ in 0..entries.len() {
                self.active = (self.active as i32 + dir).rem_euclid(entries.len() as i32) as usize;
                if entries[self.active].enabled {
                    break;
                }
            }
        }
        let mut selected = None;
        let shown = (ui.ctx().content_rect().height() - 224.).clamp(114., 342.);
        let mut scroll = ScrollArea::vertical().max_height(shown).id_salt("commands");
        if std::mem::take(&mut self.reset_scroll) || dir != 0 {
            scroll = scroll.vertical_scroll_offset(
                (self.active.saturating_sub((shown / 76.) as usize) * 38) as f32,
            );
        }
        ui.spacing_mut().item_spacing.y = 2.;
        scroll.show_rows(ui, 36., entries.len(), |ui, visible| {
            for i in visible {
                let row = &entries[i];
                let (r, response) = ui.allocate_exact_size(
                    vec2(ui.available_width(), 36.),
                    if row.enabled {
                        Sense::click()
                    } else {
                        Sense::hover()
                    },
                );
                let p = ui.painter_at(r);
                if i == self.active || response.hovered() {
                    p.rect_filled(
                        r,
                        4.,
                        if i == self.active {
                            colors().selection
                        } else {
                            colors().surface
                        },
                    );
                }
                let color = if row.enabled {
                    colors().text
                } else {
                    colors().muted.gamma_multiply(0.7)
                };
                let icon = if let Target::Command(a) = row.target {
                    Icon::Command(a)
                } else {
                    Icon::Command(Action::Jump)
                };
                icon.draw(
                    &p,
                    r.left_center() + vec2(18., 0.),
                    17.,
                    if row.enabled {
                        colors().accent
                    } else {
                        colors().muted
                    },
                );
                let side = (row.detail.chars().count() as f32 * 8. + 20.).min(r.width() * 0.55);
                let mut clip = r;
                clip.max.x -= side;
                p.with_clip_rect(clip.intersect(p.clip_rect())).text(
                    r.left_center() + vec2(39., 0.),
                    Align2::LEFT_CENTER,
                    &row.title,
                    FontId::proportional(15.),
                    color,
                );
                p.text(
                    r.right_center() - vec2(9., 0.),
                    Align2::RIGHT_CENTER,
                    &row.detail,
                    FontId::monospace(12.),
                    if i == self.active {
                        colors().text
                    } else {
                        colors().muted
                    },
                );
                if response.clicked() {
                    selected = Some(i);
                }
            }
        });
        let i = selected.or(enter.then_some(self.active))?;
        let row = &entries[i];
        if !row.enabled {
            return None;
        }
        Some(match row.target {
            Target::Tab(i) => Target::Tab(i),
            Target::Jump(pos) => Target::Jump(pos),
            Target::Command(a) => Target::Command(a),
        })
    }
}
impl App {
    pub fn palette_modal(&mut self, ctx: &Context) {
        if !self.palette.visible {
            return;
        }
        let mut state = std::mem::take(&mut self.palette);
        let mut action = None;
        let mut external = None;
        let modal = crate::secondary::modal(
            ctx,
            Id::unique("command-palette"),
            "Palette de commandes",
            |ui| {
                ui.set_width((ctx.content_rect().width() - 56.).clamp(340., 680.));
                ui.horizontal_wrapped(|ui| {
                    for (mode, label) in [
                        (Mode::Actions, tr("Commandes")),
                        (Mode::Tabs, tr("Onglets")),
                        (Mode::Jump, tr("Aller à")),
                        (Mode::Calculate, tr("Calculer")),
                        (Mode::Web, tr("Web")),
                        (Mode::System, tr("Système")),
                    ] {
                        if ui.selectable_label(state.mode == mode, label).clicked() {
                            state.switch(mode);
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("×").clicked() {
                            ui.close();
                        }
                    });
                });
                let input = ui.add(
                    TextEdit::singleline(&mut state.line.query)
                        .font(TextStyle::Monospace)
                        .desired_width(f32::INFINITY)
                        .hint_text(state.mode.hint()),
                );
                if std::mem::take(&mut state.line.focus) {
                    input.request_focus();
                }
                if input.changed() {
                    state.changed();
                    if state.mode == Mode::Actions
                        && let Some((mode, skip)) = external::prefix(&state.line.query)
                    {
                        state.mode = mode;
                        state.line.query.drain(..skip);
                    }
                }
                let enter = ui.input(|i| i.key_pressed(Key::Enter));
                let t = &self.tabs[self.active];
                ui.separator();
                match state.mode {
                    Mode::Web | Mode::System => {
                        external = state.review.show(
                            ui,
                            state.mode,
                            &state.line.query,
                            enter,
                            &self.services,
                        );
                    }
                    Mode::Calculate => state.integers.calculate(&mut state.line, ui, t, enter),
                    Mode::Jump => {
                        if state.line.query.trim().is_empty() {
                            ui.label(small(tr(
                                "Saisissez une adresse absolue ou relative au curseur.",
                            )));
                        } else {
                            match t.base.parse(&state.line.query, t.cursor.pos, t.doc.len()) {
                                Ok(pos) => {
                                    let preview = t
                                        .doc
                                        .snapshot()
                                        .preview(pos, 12)
                                        .map(|d| hex_string(&d))
                                        .unwrap_or_default();
                                    let row = Entry {
                                        target: Target::Jump(pos),
                                        title: say!("Aller à 0x{:08X}" => "Go to 0x{:08X}", t.base.display(pos)),
                                        detail: preview,
                                        enabled: true,
                                    };
                                    action = state.list(ui, &[row], enter);
                                }
                                Err(e) => {
                                    ui.colored_label(colors().warning, e.to_string());
                                }
                            }
                        }
                    }
                    mode => {
                        let rows = commands(self, &state.line.query, mode);
                        action = state.list(ui, &rows, enter);
                        ui.separator();
                        ui.label(small(tr("Entrée pour valider    ·    @ onglets    ·    > adresse    ·    = calcul    ·    /web adresse web    ·    $ programme")));
                    }
                }
            },
        );
        if modal.should_close() {
            action = None;
            external = None;
        }
        if action.is_some() || external.is_some() || modal.should_close() {
            state.visible = false;
            state.review = Default::default();
            state.line.query.clear();
            ctx.memory_mut(|m| m.stop_text_input());
        }
        self.palette = state;
        if let Some(request) = external {
            self.message = request
                .launch(&self.services, &mut self.programs)
                .unwrap_or_else(|e| e.to_string());
        }
        match action {
            Some(Target::Command(a)) => self.run(a, ctx),
            Some(Target::Tab(i)) => self.active = i,
            Some(Target::Jump(pos)) => {
                let t = &mut self.tabs[self.active];
                t.cursor.go(pos, false, t.doc.len());
                t.reason = Some("Palette");
            }
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn english_palette_matches_both_languages_and_preserves_tab_names() {
        let mut app = App::new(&Context::default());
        app.tabs[0].alias = "Ouvrir".into();
        let _en = crate::interface::Language::En.enter();
        for query in ["save as", "enregistrer sous"] {
            assert!(
                commands(&app, query, Mode::Actions)
                    .iter()
                    .any(|e| e.title == "Save as")
            );
        }
        assert_eq!(commands(&app, "ouvrir", Mode::Tabs)[0].title, "Ouvrir");
    }

    #[test]
    fn search_ignores_accents_and_keeps_actions_in_sync_with_active_tab() {
        let mut app = App::new(&Context::default());
        let items = commands(&app, "preferences fichiers", Mode::Actions);
        assert!(
            items
                .iter()
                .any(|e| matches!(e.target, Target::Command(Action::FileSettings)))
        );
        let has_transfer = |app: &App| {
            commands(app, "transferer", Mode::Actions)
                .iter()
                .any(|e| e.enabled && matches!(e.target, Target::Command(Action::Transfer)))
        };
        assert!(!has_transfer(&app));
        app.new_tab();
        assert!(has_transfer(&app));
        app.tabs[1].alias = "Répertoire de données".into();
        assert_eq!(commands(&app, "donnees", Mode::Tabs).len(), 1);
    }
    #[test]
    fn history_retains_exact_values_and_ans_is_stable_after_enter() {
        let tab = Tab::default();
        let mut p = Palette::default();
        p.open(true);
        p.line.query = "255".into();
        p.integers.remember(&p.line.query, 255);
        p.line.query = "ans + 1".into();
        p.changed();
        let value = evaluate(&p.line.query, Integers::variables(&p.line, &tab)).unwrap();
        p.integers.remember(&p.line.query, value);
        assert_eq!(
            evaluate(&p.line.query, Integers::variables(&p.line, &tab)).unwrap(),
            256
        );
        p.changed();
        assert_eq!(
            evaluate(&p.line.query, Integers::variables(&p.line, &tab)).unwrap(),
            257
        );
        for n in 0..40 {
            p.integers.remember(&p.line.query, n);
        }
        assert_eq!(p.integers.history.len(), 32);
    }
}
