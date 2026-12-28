use super::*;
use crate::interface::say;
use crate::interface::tr;
use hexaforge_editor::text::Decoder;
use language::api::{self, Entry, Group};

pub(super) struct Browser {
    script: bool,
    source: Option<TabId>,
    revision: u64,
    context: Option<Symbol>,
    search: String,
    group: Option<Group>,
    available: bool,
    name: &'static str,
    overload: usize,
    focus: bool,
    scroll: bool,
    notice: String,
}

struct Symbol {
    entry: &'static Entry,
    range: Range<u64>,
    has_args: bool,
}

fn is_source(tab: &Tab) -> bool {
    tab.language == Some(Language::Template) || tab.is_script()
}

// Read a bounded window even for a very large source. Decode according to the
// text view and retain byte offsets so a replacement preserves the encoding.
fn symbol(tab: &Tab) -> Option<Symbol> {
    let len = tab.doc.len();
    let selection = tab.cursor.selection(len);
    let at = selection.as_ref().map_or(tab.cursor.pos, |r| r.start);
    let width = tab.text.encoding.bytes("A").ok()?.len() as u64;
    let start = (at - at % width).saturating_sub(96 * width);
    let end = at.saturating_add(128 * width).min(len);
    let mut reader = Decoder::new(tab.doc.snapshot(), start..end, tab.text.encoding).ok()?;
    let mut text = String::new();
    let mut first = start;
    let mut last = start;
    loop {
        let c = reader.display_char().ok()?;
        if let Some(ch) = c.filter(|ch| ch.is_ascii_alphanumeric() || *ch == '_') {
            text.push(ch);
            last = reader.position();
        } else {
            if !text.is_empty() && first <= at && at <= last {
                if selection.is_some_and(|r| r != (first..last)) {
                    return None;
                }
                let entry = api::find(&text)?;
                let mut next = c;
                while next.is_some_and(char::is_whitespace) {
                    next = reader.display_char().ok()?;
                }
                return Some(Symbol {
                    entry,
                    range: first..last,
                    has_args: next == Some('('),
                });
            }
            if c.is_none() || reader.position() > at {
                return None;
            }
            text.clear();
            first = reader.position();
            last = first;
        }
    }
}

impl Browser {
    pub(super) fn new(tab: Option<&Tab>, contextual: bool) -> Self {
        let source = tab.filter(|t| is_source(t));
        let context = source.filter(|_| contextual).and_then(symbol);
        Self {
            script: source.is_some_and(Tab::is_script),
            source: source.map(|t| t.id),
            revision: source.map_or(0, |t| t.doc.revision()),
            name: context.as_ref().map_or("ReadUByte", |s| s.entry.name),
            context,
            search: String::new(),
            group: None,
            available: false,
            overload: 0,
            focus: true,
            scroll: true,
            notice: String::new(),
        }
    }
    fn target(&self, tabs: &[Tab]) -> io::Result<usize> {
        let i = find(tabs, self.source).ok_or_else(|| {
            io::Error::other(tr("Ouvrez une source .bt ou .1sc pour insérer un appel."))
        })?;
        let t = &tabs[i];
        if !is_source(t) || t.doc.revision() != self.revision {
            return Err(io::Error::other(tr(
                "Source modifiée. Rouvrez l’aide depuis cet onglet.",
            )));
        }
        if t.save.is_some() || !t.doc.capabilities().can_insert() {
            return Err(io::Error::other(tr(
                "Insertion indisponible dans cette source.",
            )));
        }
        Ok(i)
    }
    fn existing(&self) -> bool {
        self.context.as_ref().is_some_and(|s| s.has_args)
    }
    fn insert(&self, tabs: &mut [Tab], entry: &Entry) -> io::Result<usize> {
        let i = self.target(tabs)?;
        let tab = &mut tabs[i];
        let call = entry
            .call(self.overload)
            .ok_or_else(|| io::Error::other(tr("Signature indisponible")))?;
        let replace = self.existing();
        let text = if replace { entry.name } else { &call };
        let encoding = tab.text.encoding;
        let size = encoding.bytes(text)?.len() as u64;
        let placeholder = if replace {
            None
        } else {
            let from = entry.name.len() + 1;
            let to = from + call[from..].find([',', ')']).unwrap();
            let start = encoding.bytes(&call[..from])?.len() as u64;
            let end = encoding.bytes(&call[..to])?.len() as u64;
            Some(start..end)
        };
        if !tab.text.visible {
            tab.toggle_text()?;
        }
        let old = tab.cursor.clone();
        if let Some(s) = &self.context {
            tab.cursor.select(s.range.clone());
        }
        tab.cursor.insert = true;
        if let Err(e) = tab.write_text(text, tr("Insérer une fonction")) {
            tab.cursor = old;
            return Err(e);
        }
        tab.cursor.insert = old.insert;
        if let Some(range) = placeholder {
            let start = tab.cursor.pos - size;
            tab.cursor.select(start + range.start..start + range.end);
        }
        Ok(i)
    }
    fn select(&mut self, entry: &'static Entry) {
        if entry.name != self.name {
            self.name = entry.name;
            self.overload = 0;
            self.notice.clear();
        }
    }
    fn supports(&self, name: &str) -> bool {
        api::supported(name) || self.script && api::script_profile(name).is_some()
    }
    fn entries(&self) -> Vec<&'static Entry> {
        let query = self.search.trim().to_ascii_lowercase();
        api::FUNCTIONS
            .iter()
            .filter(|e| {
                self.group.is_none_or(|g| g == e.group)
                    && (!self.available || self.supports(e.name))
                    && (query.is_empty() || e.name.to_ascii_lowercase().contains(&query))
            })
            .collect()
    }
    fn filters(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            let field = ui.add(
                TextEdit::singleline(&mut self.search)
                    .hint_text(tr("Rechercher une fonction"))
                    .desired_width(218.),
            );
            if std::mem::take(&mut self.focus) {
                field.request_focus();
            }
            let old = (self.group, self.available);
            ComboBox::from_id_salt("function-group")
                .selected_text(self.group.map_or(tr("Toutes · A à Z"), Group::label))
                .width(176.)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.group, None, tr("Toutes · A à Z"));
                    for g in Group::ALL {
                        ui.selectable_value(&mut self.group, Some(g), g.label());
                    }
                });
            ui.checkbox(&mut self.available, tr("Disponibles dans HexaForge"));
            if field.changed() || old != (self.group, self.available) {
                self.scroll = true;
                self.notice.clear();
            }
        });
    }
    fn list(&mut self, ui: &mut Ui, entries: &[&'static Entry], height: f32) {
        let step =
            ui.input(|i| i.key_pressed(Key::ArrowDown) as i32 - i.key_pressed(Key::ArrowUp) as i32);
        let mut index = entries
            .iter()
            .position(|e| e.name == self.name)
            .unwrap_or_default();
        if step != 0 && !Popup::is_any_open(ui.ctx()) {
            index = (index as i32 + step).rem_euclid(entries.len() as i32) as usize;
            self.scroll = true;
        }
        self.select(entries[index]);
        let row = ui.spacing().interact_size.y;
        ui.spacing_mut().item_spacing.y = 2.;
        let mut scroll = ScrollArea::vertical()
            .id_salt("function-list")
            .max_height(height)
            .auto_shrink([false, false]);
        if std::mem::take(&mut self.scroll) {
            scroll =
                scroll.vertical_scroll_offset(((row + 2.) * index as f32 - height / 2.).max(0.));
        }
        scroll.show_rows(ui, row, entries.len(), |ui, rows| {
            for i in rows {
                let entry = entries[i];
                let color = if self.supports(entry.name) {
                    colors().accent
                } else {
                    colors().text
                };
                if ui
                    .add_sized(
                        [ui.available_width(), row],
                        Button::selectable(entry.name == self.name, mono(entry.name, color))
                            .truncate(),
                    )
                    .on_hover_text(entry.name)
                    .clicked()
                {
                    self.select(entry);
                }
            }
        });
    }
    fn details(&mut self, ui: &mut Ui, entry: &'static Entry, height: f32) {
        ScrollArea::vertical()
            .id_salt(("function-detail", entry.name))
            .max_height(height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_max_width(ui.available_width());
                ui.label(small(entry.group.label().to_uppercase()));
                ui.heading(entry.name);
                ui.label(entry.description());
                ui.add_space(7.);
                let supported = entry.profile().or_else(|| {
                    if self.script {
                        api::script_profile(entry.name)
                    } else {
                        None
                    }
                });
                ui.colored_label(
                    if supported.is_some() {
                        colors().accent
                    } else {
                        colors().warning
                    },
                    if supported.is_some() {
                        tr("Disponible dans HexaForge")
                    } else {
                        tr("Référence 010 Editor")
                    },
                );
                ui.label(
                    supported
                        .or_else(|| api::restriction(entry.name))
                        .unwrap_or(tr("Cet appel est réservé aux scripts .1sc dans HexaForge.")),
                );
                ui.separator();
                let multiple = entry.signatures().count() > 1;
                ui.label(small(if multiple {
                    tr("SIGNATURES · CHOISIR UNE VARIANTE")
                } else {
                    "SIGNATURE"
                }));
                for (i, s) in entry.signatures().enumerate() {
                    if multiple {
                        ui.radio_value(&mut self.overload, i, mono(s, colors().value));
                    } else {
                        ui.add(Label::new(mono(s, colors().value)).wrap().selectable(true));
                    }
                }
                ui.add_space(7.);
                ui.label(small(tr("APPEL · ARGUMENTS OBLIGATOIRES")));
                ui.add(
                    Label::new(mono(entry.call(self.overload).unwrap(), colors().text))
                        .wrap()
                        .selectable(true),
                );
            });
    }
}
impl Runner {
    pub fn browsing_functions(&self) -> bool {
        self.help.is_some()
    }
}

impl App {
    pub fn open_function_context(&mut self) -> bool {
        let t = &self.tabs[self.active];
        if !t.text.visible || !is_source(t) {
            return false;
        }
        let browser = Browser::new(Some(t), true);
        if browser.context.is_none() {
            return false;
        }
        self.models.help = Some(browser);
        true
    }

    pub fn function_modal(&mut self, ctx: &Context) {
        let Some(mut help) = self.models.help.take() else {
            return;
        };
        let mut close = false;
        let modal = crate::secondary::modal(
            ctx,
            Id::unique("function-reference"),
            tr("Fonctions · 010 Editor"),
            |ui| {
                let rect = ctx.content_rect();
                let width = (rect.width() - 56.).clamp(280., 846.);
                let height = (rect.height() - 250.).clamp(154., 378.);
                ui.set_width(width);
                ui.horizontal(|ui| {
                    ui.heading(tr("Fonctions · 010 Editor"));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        close = ui.button(tr("Fermer")).clicked();
                    });
                });
                help.filters(ui);
                let entries = help.entries();
                ui.separator();
                if entries.is_empty() {
                    ui.label(tr("Aucune fonction ne correspond aux filtres."));
                    ui.add_space(height);
                    return;
                }
                if width < 590. {
                    ui.scope(|ui| help.list(ui, &entries, height * 0.4));
                    ui.separator();
                    help.details(ui, api::find(help.name).unwrap(), height * 0.6);
                } else {
                    ui.allocate_ui_with_layout(
                        vec2(width, height),
                        Layout::left_to_right(Align::Min),
                        |ui| {
                            ui.set_height(height);
                            ui.vertical(|ui| {
                                ui.set_width((width * 0.36).min(300.));
                                help.list(ui, &entries, height);
                            });
                            ui.separator();
                            ui.vertical(|ui| {
                                help.details(ui, api::find(help.name).unwrap(), height)
                            });
                        },
                    );
                }
                ui.separator();
                let entry = api::find(help.name).unwrap();
                let target = help.target(&self.tabs);
                ui.horizontal_wrapped(|ui| {
                    ui.label(small(say!(
                        "{} / {} fonctions" => "{} / {} functions",
                        entries.len(),
                        api::FUNCTIONS.len()
                    )));
                    if ui.button(tr("Copier l’appel")).clicked() {
                        let call = entry.call(help.overload).unwrap();
                        help.notice = match self.clipboard.set_text(ctx, call) {
                            Ok(()) => tr("Appel copié").to_string(),
                            Err(e) => e.to_string(),
                        };
                    }
                    let label = if help.existing() {
                        tr("Remplacer le nom")
                    } else {
                        tr("Insérer l’appel")
                    };
                    if ui
                        .add_enabled(target.is_ok(), Button::new(label).fill(colors().selection))
                        .clicked()
                    {
                        match help.insert(&mut self.tabs, entry) {
                            Ok(i) => {
                                self.active = i;
                                close = true;
                            }
                            Err(e) => help.notice = e.to_string(),
                        }
                    }
                    if let Ok(i) = target.as_ref() {
                        ui.add(
                            Label::new(small(format!("→ {}", self.tabs[*i].title()))).truncate(),
                        );
                    }
                });
                if !help.notice.is_empty() {
                    ui.label(&help.notice);
                } else if let Err(e) = target {
                    ui.label(small(e.to_string()));
                }
            },
        );
        if close || modal.should_close() {
            ctx.memory_mut(|m| m.stop_text_input());
        } else {
            self.models.help = Some(help);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hexaforge_core::{Access, Document};
    use hexaforge_editor::text::Encoding;
    fn session() -> App {
        let ctx = Context::default();
        let mut app = App::new(&ctx);
        app.model_command(Command::New(Language::Template)).unwrap();
        app
    }
    #[test]
    fn context_preserves_arguments_and_undo_restores_the_original() {
        let mut app = session();
        let t = &mut app.tabs[1];
        t.doc = Document::from_bytes(b"ReadUByte (4)".to_vec(), Access::Resizable);
        t.cursor.pos = 4;
        t.cursor.insert = false;
        assert!(app.open_function_context());
        let help = app.models.help.take().unwrap();
        assert_eq!(help.name, "ReadUByte");
        assert!(help.existing());
        assert_eq!(
            help.insert(&mut app.tabs, api::find("ReadInt").unwrap())
                .unwrap(),
            1
        );
        let t = &mut app.tabs[1];
        assert!(!t.cursor.insert);
        assert_eq!(t.doc.snapshot().preview(0, 40).unwrap(), b"ReadInt (4)");
        t.doc.undo().unwrap();
        assert_eq!(t.doc.snapshot().preview(0, 40).unwrap(), b"ReadUByte (4)");
    }
    #[test]
    fn selection_in_a_wide_source_is_replaced_and_first_argument_selected() {
        let mut app = session();
        let t = &mut app.tabs[1];
        let enc = Encoding::Utf16Le;
        t.text.encoding = enc;
        t.doc = Document::from_bytes(enc.bytes("é Str fin").unwrap(), Access::Resizable);
        t.cursor.select(4..10);
        let help = Browser::new(Some(t), true);
        assert_eq!(help.name, "Str");
        help.insert(&mut app.tabs, api::find("FSeek").unwrap())
            .unwrap();
        let t = &app.tabs[1];
        assert_eq!(
            t.doc.snapshot().preview(0, 80).unwrap(),
            enc.bytes("é FSeek(pos); fin").unwrap()
        );
        assert_eq!(t.cursor.selection(t.doc.len()), Some(16..22));
    }
    #[test]
    fn closed_stale_locked_and_binary_tabs_are_never_written() {
        let mut app = session();
        let f = api::find("FTell").unwrap();
        let help = Browser::new(Some(&app.tabs[0]), false);
        assert!(help.insert(&mut app.tabs, f).is_err());
        let help = Browser::new(Some(&app.tabs[1]), false);
        app.tabs[1].doc.replace(0..0, vec![42], "test").unwrap();
        assert!(help.insert(&mut app.tabs, f).is_err());
        app.tabs[1].doc = Document::from_bytes(b"FTell".to_vec(), Access::ReadOnly);
        let help = Browser::new(Some(&app.tabs[1]), false);
        assert!(help.insert(&mut app.tabs, f).is_err());
        app.tabs.remove(1);
        assert!(help.insert(&mut app.tabs, f).is_err());
    }
    #[test]
    fn context_is_exact_and_filters_are_composable() {
        let mut app = session();
        let t = &mut app.tabs[1];
        t.doc = Document::from_bytes(b"fooStr Str".to_vec(), Access::Resizable);
        t.cursor.pos = 4;
        assert!(symbol(t).is_none());
        t.cursor.pos = t.doc.len();
        let mut help = Browser::new(Some(t), true);
        assert_eq!(help.name, "Str");
        help.search = "READUB".into();
        help.group = Some(Group::Io);
        help.available = true;
        assert_eq!(help.entries()[0].name, "ReadUByte");
        help.group = Some(Group::Math);
        assert!(help.entries().is_empty());
    }
}
