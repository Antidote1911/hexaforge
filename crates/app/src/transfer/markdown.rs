use crate::interface::say;
use crate::interface::tr;
use crate::{App, Tab, addressing::Base, bookmarks::ReportMark, tab::hex_string, theme::*};
use eframe::egui::*;
use hexaforge_core::{Snapshot, patch};
use hexaforge_models::{Field, Report};
use std::{
    io::{self, Write},
    ops::Range,
    sync::Arc,
};

pub(super) struct Options {
    path: bool,
    changes: bool,
    marks: bool,
    fields: bool,
    width: u64,
    pub error: String,
}

impl Options {
    pub fn new(t: &Tab) -> Self {
        Self {
            path: false,
            changes: t.doc.dirty() || t.mapping.is_some(),
            marks: t.book.for_report(t.cursor.pos).next().is_some(),
            fields: t.structure.snapshot(t.doc.revision()).is_some(),
            width: 16,
            error: String::new(),
        }
    }
    pub fn show(&mut self, ui: &mut Ui, t: &Tab) -> bool {
        ui.heading(tr("Exporter un rapport Markdown"));
        ui.add_space(6.);
        ui.horizontal_wrapped(|ui| {
            ui.label(mono(t.title(), colors().accent));
            ui.label(small(say!(
                "{} octets   ·   Révision {}" => "{} bytes   ·   Revision {}",
                t.doc.len(),
                t.doc.revision()
            )));
        });
        ui.separator();
        ui.label(tr(
            "Le rapport indique la source, la taille et la base d’adresse.",
        ));
        ui.add_enabled(
            t.source_path().is_some(),
            Checkbox::new(&mut self.path, tr("Ajouter le chemin complet")),
        );
        let changes = t.doc.dirty() || t.mapping.is_some();
        let kind = if t.mapping.is_some() {
            tr("Régions de données mappées")
        } else {
            tr("Données superposées depuis l’enregistrement")
        };
        ui.add_enabled(changes, Checkbox::new(&mut self.changes, kind));
        ui.add_enabled_ui(self.changes && changes, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("Aperçu par plage"));
                ui.add(
                    DragValue::new(&mut self.width)
                        .range(1..=64)
                        .suffix(tr(" o")),
                );
                ui.label(small(tr("Jusqu’à 10 000 plages, puis bilan.")));
            });
        });
        let has_marks = t.book.for_report(t.cursor.pos).next().is_some();
        ui.add_enabled(
            has_marks,
            Checkbox::new(&mut self.marks, tr("Signets visibles et notes")),
        );
        let fields = t.structure.snapshot(t.doc.revision());
        ui.add_enabled(
            fields.is_some(),
            Checkbox::new(
                &mut self.fields,
                fields.map_or_else(
                    || tr("Analyse structurée · aucun résultat à jour").into(),
                    |r| say!("Champs, valeurs et commentaires · {}" => "Fields, values and comments · {}", tr(r.model.label())),
                ),
            ),
        );
        ui.add_space(5.);
        ui.label(small(tr(
            "Les octets et les valeurs sélectionnés seront écrits en clair dans le rapport.",
        )));
        if !self.error.is_empty() {
            ui.colored_label(colors().warning, &self.error);
        }
        ui.separator();
        ui.horizontal(|ui| {
            if ui.button(tr("Annuler")).clicked() {
                ui.close();
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add(Button::new(tr("Enregistrer le rapport…")).fill(colors().selection))
                    .clicked()
            })
            .inner
        })
        .inner
    }
}
impl App {
    pub(super) fn markdown(&mut self, options: &Options) -> io::Result<bool> {
        let t = &self.tabs[self.active];
        let name = format!("{}.md", t.source_name());
        let Some(path) = crate::locations::Report
            .dialog()
            .set_file_name(name)
            .add_filter("Markdown", &["md"])
            .save_file()
        else {
            return Ok(false);
        };
        let report = Plan::new(t, options);
        self.write_export(path, move |out, progress| report.write(out, progress))?;
        Ok(true)
    }
}

struct Plan {
    title: String,
    source: &'static str,
    path: Option<String>,
    base: Base,
    revision: u64,
    big: bool,
    dirty: bool,
    data: Snapshot,
    saved: Option<Snapshot>,
    regions: Option<Vec<Range<u64>>>,
    marks: Vec<ReportMark>,
    fields: Option<Arc<Report>>,
    width: u64,
}

fn escape(text: &str) -> String {
    use std::fmt::Write as _;
    let mut result = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\n' => result.push_str("<br>"),
            '\t' => result.push(' '),
            '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' => {}
            c if c.is_control() => {}
            '&' | '<' | '>' | '|' | '\\' | '[' | ']' | '*' | '_' | '~' | '!' | '`' => {
                let _ = write!(result, "&#{};", c as u32);
            }
            _ => result.push(c),
        }
    }
    result
}

fn preview(data: &Snapshot, span: &Range<u64>, width: u64) -> io::Result<String> {
    let end = span.end.min(data.len());
    if span.start >= end {
        return Ok("—".into());
    }
    let to = span.start.saturating_add(width).min(end);
    let mut s = hex_string(&data.slice(span.start..to)?);
    if to < end {
        s.push_str(" …");
    }
    Ok(s)
}
fn check(keep: bool) -> io::Result<()> {
    if keep {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::Interrupted,
            tr("Export annulé"),
        ))
    }
}

impl Plan {
    fn new(t: &Tab, o: &Options) -> Self {
        Self {
            title: t.title(),
            source: if let Some(m) = &t.mapping {
                tr(m.format.label())
            } else if t.section.is_some() {
                tr("Vue de plage")
            } else if t.doc.path().is_none() {
                tr("Document en mémoire")
            } else if t.doc.following() {
                tr("Fichier suivi en direct")
            } else {
                tr("Fichier local")
            },
            path: t
                .source_path()
                .filter(|_| o.path)
                .map(|p| p.display().to_string()),
            base: t.base,
            revision: t.doc.revision(),
            big: t.big,
            dirty: t.doc.dirty(),
            data: t.doc.snapshot().clone(),
            saved: (o.changes && t.doc.dirty() && t.mapping.is_none())
                .then(|| t.doc.saved().clone()),
            regions: t
                .mapping
                .as_ref()
                .filter(|_| o.changes)
                .map(|m| m.regions.clone()),
            marks: if o.marks {
                t.book.for_report(t.cursor.pos).collect()
            } else {
                vec![]
            },
            fields: if o.fields {
                t.structure.snapshot(t.doc.revision())
            } else {
                None
            },
            width: o.width.clamp(1, 64),
        }
    }
    fn write(
        &self,
        out: &mut dyn Write,
        progress: &mut dyn FnMut(u64, u64) -> bool,
    ) -> io::Result<()> {
        check(progress(0, 100))?;
        self.data.check_sources()?;
        writeln!(
            out,
            "{}",
            hexaforge_core::say!("# Rapport HexaForge · {}\n\n## Source\n" => "# HexaForge report · {}\n\n## Source\n",
                escape(&self.title)
            )
        )?;
        writeln!(out, "- Type · {}", self.source)?;
        if let Some(path) = &self.path {
            writeln!(
                out,
                "{}",
                hexaforge_core::say!("- Chemin · {}" => "- Path · {}", escape(path))
            )?;
        }
        writeln!(
            out,
            "{}",
            hexaforge_core::say!("- Taille · {} octets" => "- Size · {} bytes", self.data.len())
        )?;
        writeln!(
            out,
            "{}",
            hexaforge_core::say!("- Adresse de base · `0x{:X}`" => "- Base address · `0x{:X}`", self.base.0)
        )?;
        writeln!(
            out,
            "{}",
            hexaforge_core::say!("- Ordre des octets · {}" => "- Byte order · {}",
                if self.big {
                    "Big endian"
                } else {
                    "Little endian"
                }
            )
        )?;
        writeln!(
            out,
            "{}",
            hexaforge_core::say!("- Révision · {}{}" => "- Revision · {}{}",
                self.revision,
                if self.dirty {
                    tr(" (modifications en mémoire)")
                } else {
                    ""
                }
            )
        )?;
        if let Some(saved) = &self.saved {
            saved.check_sources()?;
            writeln!(
                out,
                "{}",
                hexaforge_core::say!("\n## Données superposées\n\nComparaison aux mêmes offsets physiques avec le dernier enregistrement. Les aperçus montrent au plus {} octets par plage.\n" => "\n## Overlaid data\n\nComparison with the last save at the same physical offsets. Previews show at most {} bytes per range.\n",
                    self.width
                )
            )?;
            writeln!(
                out,
                "{}",
                hexaforge_core::say!("| Adresse | Longueur | Avant | Maintenant |\n|---|---:|---|---|" => "| Address | Length | Before | Now |\n|---|---:|---|---|"
                )
            )?;
            let mut rows = 0u64;
            let mut bytes = 0u64;
            patch::changed_ranges(
                saved,
                &self.data,
                &mut |n, total| progress(((n as u128 * 85) / total.max(1) as u128) as u64, 100),
                |span| {
                    rows += 1;
                    bytes += span.end - span.start;
                    if rows <= 10000 {
                        writeln!(
                            out,
                            "| `0x{:X}` | {} | {} | {} |",
                            self.base.display(span.start),
                            span.end - span.start,
                            preview(saved, &span, self.width)?,
                            preview(&self.data, &span, self.width)?
                        )?;
                    }
                    Ok(())
                },
            )?;
            writeln!(
                out,
                "{}",
                hexaforge_core::say!("\n{rows} plage(s) différentes, {bytes} octet(s) concernés." => "\nDifferent ranges: {rows}, affected bytes: {bytes}."
                )
            )?;
            if rows > 10000 {
                writeln!(
                    out,
                    "{}",
                    hexaforge_core::say!("\nSeules les 10 000 premières plages sont affichées." => "\nOnly the first 10,000 ranges are shown.")
                )?;
            }
            saved.check_sources()?;
        }
        if let Some(regions) = &self.regions {
            writeln!(
                out,
                "{}",
                hexaforge_core::say!("\n## Régions mappées\n\n| Adresse | Longueur | Aperçu |\n|---|---:|---|" => "\n## Mapped regions\n\n| Address | Length | Preview |\n|---|---:|---|"
                )
            )?;
            for (i, span) in regions.iter().take(10000).enumerate() {
                if i.is_multiple_of(32) {
                    check(progress(i as u64 * 85 / regions.len() as u64, 100))?;
                }
                writeln!(
                    out,
                    "| `0x{:X}` | {} | {} |",
                    self.base.display(span.start),
                    span.end - span.start,
                    preview(&self.data, span, self.width)?
                )?;
            }
            writeln!(
                out,
                "{}",
                hexaforge_core::say!("\n{} régions, {} affichées." => "\n{} regions, {} shown.",
                    regions.len(),
                    regions.len().min(10000)
                )
            )?;
        }
        if !self.marks.is_empty() {
            writeln!(
                out,
                "{}",
                hexaforge_core::say!("\n## Signets\n\n| Adresse | Taille | Nom | Type | Couleur | Note |\n|---|---:|---|---|---|---|" => "\n## Bookmarks\n\n| Address | Size | Name | Type | Color | Note |\n|---|---:|---|---|---|---|"
                )
            )?;
            for (i, m) in self.marks.iter().enumerate() {
                if i.is_multiple_of(32) {
                    check(progress(86, 100))?;
                }
                let [r, g, b] = m.color;
                writeln!(
                    out,
                    "| `0x{:X}` | {} | {} | {} | #{r:02X}{g:02X}{b:02X} | {} |",
                    self.base.display(m.span.start),
                    m.span.end - m.span.start,
                    escape(&m.name),
                    escape(&m.kind),
                    escape(&m.note)
                )?;
            }
        }
        if let Some(report) = &self.fields {
            writeln!(
                out,
                "{}",
                hexaforge_core::say!("\n## Analyse structurée · {}\n\n| Adresse | Taille en bits | Champ | Type | Valeur | Commentaire | Diagnostic |\n|---|---:|---|---|---|---|---|" => "\n## Structured analysis · {}\n\n| Address | Size in bits | Field | Type | Value | Comment | Diagnostic |\n|---|---:|---|---|---|---|---|",
                    escape(tr(report.model.label()))
                )
            )?;
            self.field(&report.root, out, &mut 0, progress)?;
        }
        self.data.check_sources()?;
        check(progress(100, 100))
    }
    fn field(
        &self,
        f: &Field,
        out: &mut dyn Write,
        n: &mut usize,
        progress: &mut dyn FnMut(u64, u64) -> bool,
    ) -> io::Result<()> {
        if n.is_multiple_of(32) {
            check(progress(90, 100))?;
        }
        *n += 1;
        let bits = f.bits();
        let fine = if f.bit_range.is_some() {
            format!(" + {} b", bits.start % 8)
        } else {
            String::new()
        };
        writeln!(
            out,
            "| `0x{:X}{fine}` | {} | {} | {} | {} | {} | {} |",
            self.base.display(f.range.start),
            bits.end - bits.start,
            escape(if f.path.is_empty() { &f.name } else { &f.path }),
            escape(&f.type_name),
            escape(&f.value),
            escape(&f.comment),
            escape(f.diagnostic.as_deref().unwrap_or(""))
        )?;
        for child in &f.children {
            self.field(child, out, n, progress)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hexaforge_core::{Document, Output, records};
    use hexaforge_models::language::{Language, Request, evaluate};
    use std::fs;

    fn render(p: &Plan) -> io::Result<String> {
        let mut data = Vec::new();
        p.write(&mut data, &mut |_, _| true)?;
        Ok(String::from_utf8(data).unwrap())
    }
    #[test]
    fn report_uses_a_frozen_revision_and_escapes_user_markup() -> io::Result<()> {
        let d = tempfile::tempdir()?;
        let path = d.path().join("mesures.bin");
        fs::write(&path, [0u8, 14, 20])?;
        let mut t = Tab {
            doc: Document::open(&path)?,
            base: Base(0x1000),
            ..Default::default()
        };
        t.doc.replace(1..3, vec![255], "Test")?;
        t.toggle_mark()?;
        let mut request = Request::new(Language::Pattern, 0..2);
        request.revision = t.doc.revision();
        let mut r = evaluate(
            "struct H { u8 x; u8 y; }; H h @ 0;",
            t.doc.snapshot(),
            request,
            &mut |_, _| true,
        )
        .unwrap();
        r.root.children[0].comment = "<b>nul</b> | [lien](test)\ntexte".into();
        t.structure.apply(r);
        let mut o = Options::new(&t);
        let p = Plan::new(&t, &o);
        t.doc.replace(0..1, vec![9], "Test")?;
        let text = render(&p)?;
        assert!(
            text.contains("0E 14 | FF") && text.contains("0x1001") && text.contains("h.y"),
            "{text}"
        );
        assert!(
            text.contains("## Signets") && text.contains("&#124;") && text.contains("<br>texte")
        );
        assert!(
            !text.contains("<b>")
                && !text.contains("[lien]")
                && !text.contains(d.path().to_str().unwrap())
        );
        o.path = true;
        o.marks = false;
        o.changes = false;
        let newest = render(&Plan::new(&t, &o))?;
        assert!(newest.contains(d.path().to_str().unwrap()));
        assert!(
            !newest.contains("Signets")
                && !newest.contains("superposées")
                && !newest.contains("h.y")
        );
        Ok(())
    }
    #[test]
    fn sparse_report_uses_physical_spans_and_does_not_invent_zeroes() -> io::Result<()> {
        let raw = b":020000000102FB\n:01000A00AA4B\n:00000001FF\n";
        let image = records::parse(&raw[..], raw.len() as u64, |_, _| true)?;
        let t = Tab::from_image("test.hex".into(), image);
        let text = render(&Plan::new(&t, &Options::new(&t)))?;
        assert!(
            text.contains("0xA") && text.contains("01 02") && text.contains("| 1 | AA |"),
            "{text}"
        );
        assert!(!text.contains("00 00"));
        Ok(())
    }
    #[test]
    fn cancelled_report_leaves_an_existing_file_untouched() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("rapport.md");
        fs::write(&path, b"previous")?;
        let mut t = Tab::default();
        t.doc
            .replace_snapshot(0..0, Snapshot::repeated(vec![7], 5 << 30)?, "Test")?;
        let p = Plan::new(&t, &Options::new(&t));
        assert!(render(&p)?.contains("5368709120"));
        let err = Output::new(&path)?
            .write(
                None,
                false,
                |n, _| n == 0,
                |out, progress| p.write(out, progress),
            )
            .unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::Interrupted);
        assert_eq!(fs::read(path)?, b"previous");
        Ok(())
    }
}
