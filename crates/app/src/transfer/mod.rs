mod arrays;
mod between;
pub(crate) mod code;
pub(crate) mod format;
pub mod image;
mod markdown;
mod uu;
use crate::interface::say;
use crate::interface::tr;
use crate::{Action, App, Tab, config, documents::Completion, job::Job, tab::hex_string, theme::*};
use code::Language;
use eframe::egui::*;
pub use format::Format;
use format::{Render, Style};
use hexaforge_core::{Output, Snapshot};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    io::{self, Read},
    ops::Range,
    path::PathBuf,
};

const MAX_TEXT: usize = 32 << 20;
pub(crate) fn read_input(path: &std::path::Path) -> io::Result<String> {
    let mut data = String::new();
    let f = std::fs::File::open(path)?;
    if !f.metadata()?.is_file() {
        return Err(io::Error::other(tr("Fichier texte ordinaire attendu")));
    }
    f.take(MAX_TEXT as u64 + 1).read_to_string(&mut data)?;
    if data.len() > MAX_TEXT {
        return Err(io::Error::other(tr("Entrée textuelle limitée à 32 Mio")));
    }
    Ok(data)
}
#[derive(Clone, Copy, Serialize, Deserialize, Default, PartialEq, Eq)]
enum Single {
    #[default]
    Ask,
    Once,
    Fill,
}
#[derive(Default, Serialize, Deserialize, Clone)]
#[serde(default)]
pub(crate) struct Preferences {
    records: hexaforge_core::records::ExportOptions,
    styles: BTreeMap<String, Style>,
    format: Format,
    input: Format,
    single: Single,
    limit: bool,
}
#[derive(Default)]
pub struct Transfer {
    prefs: Preferences,
    path: Option<PathBuf>,
    form: Option<Form>,
}
/// Formats offered directly in the context menu.
pub const COPIES: &[(&str, &str, &str, Action)] = &[
    copy("copy-hex", "Copier · Hexadécimal", Format::Hex),
    copy("copy-dump", "Copier · Vue hexadécimale", Format::Dump),
    copy("copy-ascii", "Copier · Chaîne ASCII", Format::Ascii),
    copy("copy-utf8", "Copier · Texte UTF-8", Format::Utf8),
    copy("copy-escaped", "Copier · Chaîne échappée", Format::Escaped),
    copy("copy-base64", "Copier · Base64", Format::Base64),
    copy("copy-address", "Copier · Adresse", Format::Address),
    copy("copy-html", "Copier · HTML", Format::Html),
    copy("copy-c", "Copier · Tableau C", Format::Code(Language::C)),
    copy(
        "copy-cpp",
        "Copier · Tableau C++",
        Format::Code(Language::Cpp),
    ),
    copy(
        "copy-csharp",
        "Copier · Tableau C#",
        Format::Code(Language::CSharp),
    ),
    copy(
        "copy-rust",
        "Copier · Tableau Rust",
        Format::Code(Language::Rust),
    ),
    copy(
        "copy-python",
        "Copier · Tableau Python",
        Format::Code(Language::Python),
    ),
    copy(
        "copy-java",
        "Copier · Tableau Java",
        Format::Code(Language::Java),
    ),
    copy(
        "copy-javascript",
        "Copier · Tableau JavaScript",
        Format::Code(Language::JavaScript),
    ),
    copy("copy-go", "Copier · Tableau Go", Format::Code(Language::Go)),
    copy(
        "copy-swift",
        "Copier · Tableau Swift",
        Format::Code(Language::Swift),
    ),
    copy(
        "copy-pascal",
        "Copier · Tableau Pascal",
        Format::Code(Language::Pascal),
    ),
    copy(
        "copy-lua",
        "Copier · Tableau Lua",
        Format::Code(Language::Lua),
    ),
    copy(
        "copy-crystal",
        "Copier · Tableau Crystal",
        Format::Code(Language::Crystal),
    ),
];
const fn copy(
    id: &'static str,
    label: &'static str,
    format: Format,
) -> (&'static str, &'static str, &'static str, Action) {
    (id, label, "", Action::CopyFormat(format))
}
enum Form {
    Report(markdown::Options),
    Image(image::Form),
    Between(between::Between),
    Output(Export),
    Input(Import),
    Single {
        value: u8,
        remember: bool,
        limit: bool,
    },
}
struct Export {
    whole: bool,
    file: bool,
    address: String,
    format: Format,
    styles: BTreeMap<String, Style>,
    error: String,
}
struct Import {
    new: bool,
    limit: bool,
    format: Format,
    source: String,
    decoded: io::Result<Vec<u8>>,
    detected: Option<Language>,
    error: String,
    single: Single,
}
impl Transfer {
    pub fn load(&mut self) -> io::Result<()> {
        let path = config::path("transfer.json")?;
        self.prefs = config::load(&path)?;
        self.path = Some(path);
        Ok(())
    }
    pub fn editing(&self) -> bool {
        self.form.is_some()
    }
    fn save(&self, message: &mut String) {
        if let Some(path) = &self.path
            && let Err(e) = config::save(path, &self.prefs)
        {
            *message = say!("Paramètres de transfert non enregistrés — {e}" => "Transfer settings not saved — {e}");
        }
    }
    pub fn paste(
        &mut self,
        t: &mut Tab,
        bytes: Vec<u8>,
        limit: bool,
        single: Option<bool>,
    ) -> io::Result<()> {
        if t.save.is_some() || !t.doc.capabilities().editable() {
            return Err(io::Error::other(tr("Collage indisponible")));
        }
        if let Some(r) = t.cursor.selection(t.doc.len()) {
            let n = r.end - r.start;
            if bytes.len() == 1 && n > 1 {
                let choice = match single {
                    Some(true) => Single::Fill,
                    Some(false) => Single::Once,
                    None => self.prefs.single,
                };
                match choice {
                    Single::Ask => {
                        self.form = Some(Form::Single {
                            value: bytes[0],
                            remember: false,
                            limit,
                        });
                        return Ok(());
                    }
                    Single::Fill => {
                        t.doc.replace_snapshot(
                            r.clone(),
                            Snapshot::repeated(bytes, n)?,
                            tr("Remplir la sélection"),
                        )?;
                        t.cursor.select(r);
                        return Ok(());
                    }
                    Single::Once => {}
                }
            }
            if limit {
                let count = n.min(bytes.len() as u64);
                t.doc.replace(
                    r.start..r.start + count,
                    bytes.into_iter().take(count as usize).collect(),
                    tr("Collage limité"),
                )?;
                t.cursor.select(r.start..r.start + count);
                return Ok(());
            }
        } else if limit {
            return Err(io::Error::other(tr(
                "Sélectionnez une plage pour limiter le collage",
            )));
        }
        t.cursor.write(&mut t.doc, bytes, "Collage")
    }
}

impl Export {
    fn range(&self, t: &Tab) -> Range<u64> {
        if self.whole {
            0..t.doc.len()
        } else {
            t.cursor.selected_or_byte(t.doc.len())
        }
    }
    fn render(&self, t: &Tab) -> io::Result<Render> {
        let start = if self.format.address() && !self.address.trim().is_empty() {
            hexaforge_editor::number(&self.address)?
        } else {
            t.base.display(self.range(t).start)
        };
        Ok(Render {
            format: self.format,
            style: self
                .styles
                .get(self.format.label())
                .copied()
                .unwrap_or_default(),
            start,
        })
    }
    fn show(&mut self, ui: &mut Ui, t: &Tab) -> bool {
        ui.heading(tr("Copier et exporter"));
        ui.add_space(5.);
        ui.horizontal(|ui| {
            ui.selectable_value(
                &mut self.whole,
                false,
                if t.cursor.selection(t.doc.len()).is_some() {
                    tr("Sélection")
                } else {
                    tr("Octet actif")
                },
            );
            ui.selectable_value(&mut self.whole, true, tr("Document entier"));
            let r = self.range(t);
            ui.label(mono(
                say!(
                    "0x{:08X}   ·   {} octets" => "0x{:08X}   ·   {} bytes",
                    t.base.display(r.start),
                    r.end - r.start
                ),
                colors().accent,
            ));
        });
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Format"));
            ComboBox::from_id_salt("transfer-format")
                .width(176.)
                .height(345.)
                .selected_text(tr(self.format.label()))
                .show_ui(ui, |ui| {
                    for fmt in Format::DATA.into_iter().chain(Format::VIEWS) {
                        ui.selectable_value(&mut self.format, fmt, tr(fmt.label()));
                    }
                    ui.separator();
                    ui.label(small(tr("TABLEAUX D’OCTETS")));
                    for lang in Language::ALL {
                        ui.selectable_value(&mut self.format, Format::Code(lang), lang.label());
                    }
                });
            for fmt in [
                Format::Hex,
                Format::Dump,
                Format::Base64,
                Format::Code(Language::Rust),
            ] {
                ui.selectable_value(&mut self.format, fmt, tr(fmt.label()));
            }
        });
        let r = self.range(t);
        let style = self.styles.entry(self.format.label().into()).or_default();
        if self.format.rows() || self.format == Format::Uu {
            ui.horizontal_wrapped(|ui| {
                if self.format.rows() {
                    ui.add(
                        DragValue::new(&mut style.width)
                            .range(1..=256)
                            .suffix(tr(" octets / ligne")),
                    );
                    ui.add(
                        DragValue::new(&mut style.spaces)
                            .range(0..=8)
                            .prefix(tr("Espaces ")),
                    );
                    if !matches!(self.format, Format::Decimal | Format::Binary) {
                        ui.checkbox(&mut style.upper, tr("Majuscules"));
                    }
                }
                ui.selectable_value(&mut style.crlf, false, "LF");
                ui.selectable_value(&mut style.crlf, true, "CRLF");
            });
        }
        if self.format.address() {
            ui.horizontal(|ui| {
                ui.label(tr("Adresse de départ"));
                ui.add(
                    TextEdit::singleline(&mut self.address)
                        .font(TextStyle::Monospace)
                        .desired_width(191.)
                        .hint_text(format!("0x{:08X}", t.base.display(r.start))),
                );
                if ui.button(tr("Automatique")).clicked() {
                    self.address.clear();
                }
            });
        }
        ui.add_space(4.);
        let shown = r.start..r.end.min(r.start.saturating_add(384));
        let preview = self
            .render(t)
            .and_then(|render| render.text(&t.doc.snapshot().subrange(shown.clone())?));
        ui.label(small(if shown.end < r.end {
            tr("APERÇU  ·  384 PREMIERS OCTETS")
        } else {
            tr("APERÇU")
        }));
        let valid = preview.is_ok();
        Frame::new()
            .fill(colors().background)
            .corner_radius(5.)
            .inner_margin(10.)
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ScrollArea::both()
                    .max_height(172.)
                    .min_scrolled_height(132.)
                    .auto_shrink([false, false])
                    .show(ui, |ui| match preview {
                        Err(e) => {
                            ui.colored_label(colors().warning, e.to_string());
                        }
                        Ok(s) => {
                            ui.add(Label::new(mono(s.replace('\0', "␀"), colors().value)).extend());
                        }
                    });
            });
        if !self.error.is_empty() {
            ui.colored_label(colors().warning, &self.error);
        }
        ui.separator();
        let mut run = false;
        ui.horizontal(|ui| {
            if ui.button(tr("Annuler")).clicked() {
                ui.close();
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add_enabled(
                        valid && t.save.is_none(),
                        Button::new(tr("Exporter…")).fill(if self.file {
                            colors().selection
                        } else {
                            colors().surface
                        }),
                    )
                    .clicked()
                {
                    self.file = true;
                    run = true;
                }
                if ui
                    .add_enabled(
                        valid,
                        Button::new(tr("Copier")).fill(if self.file {
                            colors().surface
                        } else {
                            colors().selection
                        }),
                    )
                    .clicked()
                {
                    self.file = false;
                    run = true;
                }
            });
        });
        run
    }
}

impl Import {
    fn new(source: String, prefs: &Preferences, new: bool) -> Self {
        let detected = arrays::detect(&source);
        let format = if let Some(lang) = detected {
            Format::Code(lang)
        } else if Format::INPUT.contains(&prefs.input) && !matches!(prefs.input, Format::Code(_)) {
            prefs.input
        } else {
            Format::Hex
        };
        let decoded = format.decode(&source);
        Self {
            source,
            format,
            decoded,
            detected,
            new,
            limit: prefs.limit,
            error: String::new(),
            single: prefs.single,
        }
    }
    fn show(&mut self, ui: &mut Ui, t: &Tab) -> bool {
        ui.heading(if self.new {
            tr("Importer des données textuelles")
        } else {
            tr("Collage spécial")
        });
        let old = self.format;
        ui.horizontal_wrapped(|ui| {
            for format in Format::INPUT {
                if !matches!(format, Format::Code(_)) {
                    ui.selectable_value(&mut self.format, format, tr(format.label()));
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            for lang in [Language::C, Language::Java] {
                ui.selectable_value(
                    &mut self.format,
                    Format::Code(lang),
                    say!("Tableau {}" => "{} array", lang.label()),
                );
            }
            if let Some(lang) = self.detected {
                ui.label(small(say!(
                    "Tableau {} détecté automatiquement" => "{} array detected automatically",
                    lang.label()
                )));
            }
        });
        if self.format != old {
            self.decoded = self.format.decode(&self.source);
            self.error.clear();
        }
        ui.separator();
        ui.label(small(tr("OCTETS DÉCODÉS")));
        let mut valid = false;
        match &self.decoded {
            Ok(data) if !data.is_empty() => {
                valid = true;
                ui.label(mono(
                    hex_string(&data[..data.len().min(64)]),
                    colors().value,
                ));
                ui.label(small(say!("{} octets" => "{} bytes", data.len())));
            }
            Ok(_) => {
                ui.colored_label(colors().warning, tr("Aucun octet à importer"));
            }
            Err(e) => {
                ui.colored_label(colors().warning, e.to_string());
            }
        }
        if !self.new {
            let sel = t.cursor.selection(t.doc.len());
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut self.limit, false, tr("Coller tout"));
                ui.selectable_value(&mut self.limit, true, tr("Limiter à la sélection"));
                if let Some(r) = sel.as_ref() {
                    ui.label(small(
                        say!("{} octets sélectionnés" => "{} bytes selected", r.end - r.start),
                    ));
                }
            });
            if self.limit && sel.is_none() {
                ui.colored_label(colors().warning, tr("La sélection est vide."));
                valid = false;
            }
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("Octet unique"));
                ui.selectable_value(&mut self.single, Single::Ask, tr("Demander"));
                ui.selectable_value(&mut self.single, Single::Once, tr("Une fois"));
                ui.selectable_value(&mut self.single, Single::Fill, tr("Remplir la sélection"));
            });
            ui.label(small(tr(
                "Ce choix est mémorisé pour les collages suivants.",
            )));
        }
        if !self.error.is_empty() {
            ui.colored_label(colors().warning, &self.error);
        }
        ui.separator();
        ui.horizontal(|ui| {
            if ui.button(tr("Annuler")).clicked() {
                ui.close();
            }
            ui.add_enabled(
                valid,
                Button::new(if self.new {
                    tr("Ouvrir dans un nouvel onglet")
                } else {
                    tr("Coller")
                })
                .fill(colors().selection),
            )
            .clicked()
        })
        .inner
    }
}

impl App {
    pub fn transfer_command(&mut self, action: Action) -> io::Result<()> {
        let t = &self.tabs[self.active];
        let prefs = &self.transfer.prefs;
        let form = match action {
            Action::MarkdownReport => Form::Report(markdown::Options::new(t)),
            Action::ExportImage => Form::Image(image::Form::new(t, prefs.records)),
            Action::Transfer => Form::Between(between::Between::new(&self.tabs, self.active)?),
            Action::CopyAs | Action::ExportAs => Form::Output(Export {
                whole: action == Action::ExportAs && t.cursor.selection(t.doc.len()).is_none(),
                file: action == Action::ExportAs,
                address: String::new(),
                format: prefs.format,
                styles: prefs.styles.clone(),
                error: String::new(),
            }),
            Action::ImportText | Action::PasteAs => {
                let new = action == Action::ImportText;
                let source = if new {
                    let Some(path) = crate::locations::ImportText.dialog().pick_file() else {
                        return Ok(());
                    };
                    read_input(&path)?
                } else {
                    self.clipboard.text()?
                };
                if source.len() > MAX_TEXT {
                    return Err(io::Error::other(tr("Entrée textuelle limitée à 32 Mio")));
                }
                Form::Input(Import::new(source, prefs, new))
            }
            _ => unreachable!(),
        };
        self.transfer.form = Some(form);
        Ok(())
    }
    /// Copies the selection in one step, with the layout last chosen for this
    /// format in the dialog.
    pub fn copy_format(&mut self, format: Format, ctx: &Context) -> io::Result<()> {
        let form = Export {
            whole: false,
            file: false,
            address: String::new(),
            format,
            styles: self.transfer.prefs.styles.clone(),
            error: String::new(),
        };
        self.output(&form, ctx).map(drop)
    }
    fn output(&mut self, form: &Export, ctx: &Context) -> io::Result<bool> {
        let t = &self.tabs[self.active];
        let renderer = form.render(t)?;
        let source = t.doc.snapshot().subrange(form.range(t))?;
        if form.file {
            let ext = form.format.extension();
            let Some(path) = crate::locations::ExportText
                .dialog()
                .set_file_name(format!("export.{ext}"))
                .add_filter(tr(form.format.label()), &[ext])
                .save_file()
            else {
                return Ok(false);
            };
            self.export_format(renderer, source, path)?;
        } else {
            if source.len() > self.clipboard.source_limit() && renderer.format != Format::Address {
                return Err(io::Error::other(tr(
                    "Limite de copie dépassée. Utilisez Exporter.",
                )));
            }
            let mut out = TextBuffer(Vec::new());
            renderer.write(&source, &mut out, &mut |_, _| true)?;
            let text = String::from_utf8(out.0).map_err(io::Error::other)?;
            if text.contains('\0') {
                return Err(io::Error::other(tr(
                    "Le texte contient un caractère nul. Choisissez la chaîne échappée ou exportez un fichier.",
                )));
            }
            self.clipboard.set_text(ctx, text)?;
            self.message = tr("Texte copié").into();
        }
        self.transfer.prefs.format = form.format;
        self.transfer.prefs.styles = form.styles.clone();
        Ok(true)
    }
    fn export_format(
        &mut self,
        renderer: Render,
        source: Snapshot,
        path: PathBuf,
    ) -> io::Result<()> {
        self.write_export(path, move |out, progress| {
            source.check_sources()?;
            renderer.write(&source, out, progress)?;
            source.check_sources()
        })
    }

    fn write_export(
        &mut self,
        path: PathBuf,
        produce: impl FnOnce(&mut dyn io::Write, &mut dyn FnMut(u64, u64) -> bool) -> io::Result<()>
        + Send
        + 'static,
    ) -> io::Result<()> {
        if self.tabs[self.active].save.is_some() {
            return Err(io::Error::other(tr("Écriture en cours")));
        }
        if let Ok(p) = path.canonicalize()
            && self.tabs.iter().any(|t| t.source_path() == Some(&p))
        {
            return Err(io::Error::other(tr(
                "Choisissez une destination qui n’est pas déjà ouverte",
            )));
        }
        let dest = Output::new(&path)?;
        let backup = self.files.options().backup();
        let preserve = self.files.options().preserve_time;
        self.tabs[self.active].save =
            Some(Job::blocking(tr("Export des données"), move |progress| {
                let backup = dest.write(backup.as_ref(), preserve, progress, produce)?;
                Ok(Completion::Exported { path, backup })
            }));
        Ok(())
    }
    fn import_format(&mut self, form: &mut Import) -> io::Result<()> {
        let bytes = std::mem::replace(&mut form.decoded, Ok(vec![]))?;
        if form.new {
            self.new_tab();
            let t = &mut self.tabs[self.active];
            t.doc.replace(0..0, bytes, tr("Import de texte"))?;
            t.cursor.go(0, false, t.doc.len());
        } else {
            let t = &mut self.tabs[self.active];
            self.transfer.prefs.single = form.single;
            self.transfer.prefs.limit = form.limit;
            self.transfer.paste(t, bytes, form.limit, None)?;
        }
        if !matches!(form.format, Format::Code(_)) {
            self.transfer.prefs.input = form.format;
        }
        Ok(())
    }
    pub fn transfer_modal(&mut self, ctx: &Context) {
        let Some(mut form) = self.transfer.form.take() else {
            return;
        };
        let mut done = false;
        let modal = crate::secondary::modal(
            ctx,
            Id::unique("transfer"),
            tr("Copier, coller et exporter"),
            |ui| {
                ui.set_width((ctx.content_rect().width() - 70.).clamp(300., 644.));
                match &mut form {
                    Form::Report(f) => {
                        if f.show(ui, &self.tabs[self.active]) {
                            match self.markdown(f) {
                                Ok(finished) => done = finished,
                                Err(e) => f.error = e.to_string(),
                            }
                        }
                    }
                    Form::Image(f) => {
                        if f.show(ui, &self.tabs[self.active]) {
                            match self.export_image(f) {
                                Ok(finished) => done = finished,
                                Err(e) => f.error = e.to_string(),
                            }
                        }
                    }
                    Form::Output(f) => {
                        if f.show(ui, &self.tabs[self.active]) {
                            match self.output(f, ctx) {
                                Ok(finished) => done = finished,
                                Err(e) => f.error = e.to_string(),
                            }
                        }
                    }
                    Form::Between(f) => {
                        if f.show(ui, &self.tabs) {
                            match f.apply(&mut self.tabs) {
                                Ok(i) => {
                                    self.active = i;
                                    done = true;
                                }
                                Err(e) => f.error = e.to_string(),
                            }
                        }
                    }
                    Form::Input(f) => {
                        if f.show(ui, &self.tabs[self.active]) {
                            match self.import_format(f) {
                                Ok(()) => done = true,
                                Err(e) => {
                                    f.error = e.to_string();
                                    f.decoded = f.format.decode(&f.source);
                                }
                            }
                        }
                    }
                    Form::Single {
                        value,
                        remember,
                        limit,
                    } => {
                        ui.heading(tr("Coller un octet"));
                        let t = &mut self.tabs[self.active];
                        let n = t
                            .cursor
                            .selection(t.doc.len())
                            .map_or(0, |r| r.end - r.start);
                        ui.label(say!("La sélection contient {n} octets. Comment utiliser la valeur 0x{value:02X} ?" => "The selection contains {n} bytes. How should the value 0x{value:02X} be used?"));
                        ui.checkbox(remember, tr("Mémoriser ce choix"));
                        ui.separator();
                        ui.horizontal(|ui| {
                            if ui.button(tr("Annuler")).clicked() {
                                ui.close();
                            }
                            for (fill, label) in [
                                (false, tr("Coller une fois")),
                                (true, tr("Remplir toute la sélection")),
                            ] {
                                if ui.button(label).clicked() {
                                    if *remember {
                                        self.transfer.prefs.single =
                                            if fill { Single::Fill } else { Single::Once };
                                    }
                                    if let Err(e) =
                                        self.transfer.paste(t, vec![*value], *limit, Some(fill))
                                    {
                                        self.message = e.to_string();
                                    }
                                    done = true;
                                }
                            }
                        });
                    }
                }
            },
        );
        if done {
            self.transfer.save(&mut self.message);
            ctx.request_repaint();
        } else if !modal.should_close() {
            self.transfer.form = Some(form);
        }
    }
}
struct TextBuffer(Vec<u8>);
impl io::Write for TextBuffer {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        if self.0.len() + data.len() > MAX_TEXT {
            return Err(io::Error::other(tr(
                "Représentation supérieure à 32 Mio. Utilisez Exporter.",
            )));
        }
        self.0.extend_from_slice(data);
        Ok(data.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hexaforge_core::{Access, Document};
    fn render(format: Format) -> Render {
        Render {
            format,
            style: Style {
                width: 24,
                spaces: 2,
                upper: true,
                crlf: true,
            },
            start: 0x400000,
        }
    }
    #[test]
    fn text_transfers_round_trip_across_stream_boundaries() -> io::Result<()> {
        let mut bytes = Vec::new();
        for n in 0..143_008 {
            bytes.push((n % 256) as u8);
        }
        let s = Snapshot::bytes(bytes.clone());
        for fmt in [
            Format::Hex,
            Format::Binary,
            Format::Decimal,
            Format::Base64,
            Format::Uu,
            Format::Code(Language::C),
            Format::Code(Language::Java),
        ] {
            let spec = render(fmt);
            let text = spec.text(&s)?;
            let result = fmt.decode(&text)?;
            assert_eq!(result.len(), bytes.len());
            assert!(result == bytes, "{fmt:?}");
            let mut out = Vec::new();
            assert_eq!(
                spec.write(&s, &mut out, &mut |pos, _| pos == 0)
                    .unwrap_err()
                    .kind(),
                io::ErrorKind::Interrupted
            );
        }
        assert_eq!(
            Format::Uu.decode("begin 644 file\n#0V%T\n \nend\n")?,
            b"Cat"
        );
        assert_eq!(Format::Base64.decode("AAEC\r\n/w==")?, [0, 1, 2, 255]);
        for (fmt, bad) in [
            (Format::Hex, "0x12 G0"),
            (Format::Decimal, "256"),
            (Format::Base64, "dGV!"),
            (Format::Uu, "begin 644 test\n#0V%T\nend"),
            (Format::Binary, "1111111"),
        ] {
            assert!(fmt.decode(bad).is_err());
        }
        Ok(())
    }
    #[test]
    fn text_encodings_cross_chunks_and_export_escapes_markup() -> io::Result<()> {
        let text = format!("{}😀{}", "x".repeat(65535), "λ".repeat(5000));
        for format in [Format::Utf8, Format::Utf16Le, Format::Utf16Be] {
            let bytes = match format {
                Format::Utf16Le => text.encode_utf16().flat_map(u16::to_le_bytes).collect(),
                Format::Utf16Be => text.encode_utf16().flat_map(u16::to_be_bytes).collect(),
                _ => text.as_bytes().to_vec(),
            };
            assert!(render(format).text(&Snapshot::bytes(bytes))? == text);
        }
        let s = Snapshot::bytes(b"<a>&{\\}\x00\xff".to_vec());
        assert_eq!(render(Format::Ascii).text(&s)?, "<a>&{\\}..");
        assert_eq!(render(Format::Address).text(&s)?, "0x00400000");
        assert!(render(Format::Escaped).text(&s)?.ends_with("\\x00\\xFF\""));
        let html = render(Format::Html).text(&s)?;
        assert!(
            html.contains("&lt;a&gt;&amp;") && html.contains("00400000") && !html.contains("<a>")
        );
        let rtf = render(Format::Rtf).text(&s)?;
        assert!(rtf.contains(r"\{\\\}"));
        let dump = render(Format::Dump).text(&Snapshot::bytes(vec![0; 25]))?;
        assert!(dump.contains("00  00") && dump.contains("\r\n00400018"));
        Ok(())
    }
    #[test]
    fn generated_arrays_include_ordered_bytes_and_correct_delimiters() -> io::Result<()> {
        let s = Snapshot::bytes(vec![0, 15, 128, 255, 37]);
        for lang in Language::ALL {
            let mut spec = render(Format::Code(lang));
            spec.style.width = 2;
            let source = spec.text(&s)?;
            let (start, end) = lang.wrapper(5);
            assert!(source.starts_with(&start) && source.ends_with(&format!("{end}\r\n")));
            let values = source
                .lines()
                .skip(1)
                .take(3)
                .flat_map(|line| line.split(','))
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .map(|v| {
                    u8::from_str_radix(
                        v.strip_prefix(lang.prefix())
                            .unwrap()
                            .strip_suffix(lang.suffix())
                            .unwrap(),
                        16,
                    )
                    .unwrap()
                })
                .collect::<Vec<_>>();
            assert_eq!(values, [0, 15, 128, 255, 37]);
        }
        Ok(())
    }
    #[test]
    fn limit_and_repeat_are_distinct_undoable_edits() -> io::Result<()> {
        let mut t = Tab {
            doc: Document::from_bytes(b"abcdef".to_vec(), Access::Resizable),
            ..Default::default()
        };
        let mut transfer = Transfer::default();
        t.cursor.select(1..5);
        transfer.paste(&mut t, vec![42], false, None)?;
        assert!(transfer.editing() && !t.doc.dirty());
        transfer.form = None;
        transfer.paste(&mut t, vec![42], false, Some(true))?;
        assert_eq!(t.doc.snapshot().slice(0..6)?, b"a****f");
        t.doc.undo();
        t.cursor.select(1..5);
        transfer.paste(&mut t, b"AB".to_vec(), true, None)?;
        assert_eq!(t.doc.snapshot().slice(0..6)?, b"aABdef");
        t.cursor.select(2..4);
        transfer.paste(&mut t, b"LONG".to_vec(), true, None)?;
        assert_eq!(t.doc.snapshot().slice(0..6)?, b"aALOef");
        t.cursor.select(1..5);
        transfer.paste(&mut t, b"Q".to_vec(), false, Some(false))?;
        assert_eq!(t.doc.snapshot().slice(0..3)?, b"aQf");
        Ok(())
    }
    #[test]
    fn file_export_is_atomic_and_uses_same_renderer_as_preview() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("view.html");
        let ctx = Context::default();
        let mut app = App::new(&ctx);
        let source = Snapshot::bytes((0..=255).collect());
        let renderer = render(Format::Html);
        app.export_format(renderer, source.clone(), path.clone())?;
        let start = std::time::Instant::now();
        while app.tabs[0].save.is_some() {
            assert!(start.elapsed() < std::time::Duration::from_secs(3));
            app.poll(&ctx);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert_eq!(std::fs::read_to_string(&path)?, renderer.text(&source)?);
        app.open(path.clone());
        assert!(app.export_format(renderer, source, path).is_err());
        Ok(())
    }
}
