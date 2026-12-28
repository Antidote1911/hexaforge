use crate::interface::tr;
use crate::{App, addressing::Base};
use hexaforge_models::{Field, Report};
use serde::Serialize;
use std::io::{self, Write};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Format {
    Csv,
    Xml,
    Json,
    Yaml,
    Html,
}
impl Format {
    pub const ALL: [Self; 5] = [Self::Csv, Self::Xml, Self::Json, Self::Yaml, Self::Html];
    pub fn label(self) -> &'static str {
        match self {
            Self::Csv => "CSV",
            Self::Xml => "XML",
            Self::Json => "JSON",
            Self::Yaml => "YAML",
            Self::Html => "HTML",
        }
    }
}
#[derive(Serialize)]
struct Record<'a> {
    path: &'a str,
    parent: &'a str,
    name: &'a str,
    type_name: &'a str,
    value: &'a str,
    address: String,
    offset: u64,
    length: u64,
    bit_offset: String,
    bit_length: String,
    endian: &'static str,
    color: String,
    comment: &'a str,
    diagnostic: &'a str,
    line: Option<usize>,
}
impl<'a> Record<'a> {
    fn of(f: &'a Field, parent: &'a str, base: Base) -> Self {
        let bits = f.bits();
        let [r, g, b] = f.color;
        Self {
            path: &f.path,
            parent,
            name: &f.name,
            type_name: &f.type_name,
            value: &f.value,
            address: format!("0x{:X}", base.display(f.range.start)),
            offset: f.range.start,
            length: f.range.end - f.range.start,
            bit_offset: bits.start.to_string(),
            bit_length: (bits.end - bits.start).to_string(),
            endian: if f.big { "BE" } else { "LE" },
            color: format!("#{r:02X}{g:02X}{b:02X}"),
            comment: &f.comment,
            diagnostic: f.diagnostic.as_deref().unwrap_or_default(),
            line: f.line,
        }
    }
}
fn escaped(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => result.push_str("&amp;"),
            '<' => result.push_str("&lt;"),
            '>' => result.push_str("&gt;"),
            '"' => result.push_str("&quot;"),
            '\'' => result.push_str("&apos;"),
            '\t' | '\n' | '\r' => result.push(c),
            '\u{0}'..='\u{1f}' | '\u{fffe}' | '\u{ffff}' => result.push('�'),
            _ => result.push(c),
        }
    }
    result
}
fn walk<'a>(f: &'a Field, fields: &mut Vec<(&'a Field, &'a str)>) {
    for child in &f.children {
        fields.push((child, &f.path));
        walk(child, fields);
    }
}
impl Format {
    pub(crate) fn write(
        self,
        out: &mut dyn Write,
        report: &Report,
        base: Base,
        progress: &mut dyn FnMut(u64, u64) -> bool,
    ) -> io::Result<()> {
        use Format::*;
        let mut fields = Vec::new();
        walk(&report.root, &mut fields);
        let total = fields.len() as u64;
        let mut check = |i: u64| {
            if i.is_multiple_of(128) && !progress(i, total) {
                Err(io::Error::new(
                    io::ErrorKind::Interrupted,
                    tr("Export des champs annulé"),
                ))
            } else {
                Ok(())
            }
        };
        if self == Csv {
            let mut writer = csv::Writer::from_writer(out);
            for (i, (field, parent)) in fields.iter().enumerate() {
                check(i as u64)?;
                writer.serialize(Record::of(field, parent, base))?;
            }
            return writer.flush();
        }
        match self {
            Json => writeln!(out, "[")?,
            Yaml => writeln!(out, "---")?,
            Xml => writeln!(out, "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<fields>")?,
            Html => writeln!(
                out,
                "{}",
                hexaforge_core::say!(r#"<!doctype html><html lang="fr"><meta charset="utf-8"><title>Structure binaire</title>
<style>body{{margin:2em;background:#101319;color:#dce3ee;font:14px system-ui}}table{{border-collapse:collapse}}td,th{{border:1px solid #364153;padding:.5em .8em;white-space:pre-wrap;text-align:left}}th{{color:#66c4ff}}td:first-child{{font-family:monospace}}tr:nth-child(even){{background:#171b23}}</style>
<h1>Structure binaire</h1><p>{} · {total} champs</p>
<table><thead><tr><th>Chemin</th><th>Type</th><th>Valeur</th><th>Adresse</th><th>Octets</th><th>Bit initial</th><th>Bits</th><th>Ordre</th><th>Ligne</th><th>Commentaire</th><th>Diagnostic</th></tr></thead><tbody>"# => "<!doctype html><html lang=\"en\"><meta charset=\"utf-8\"><title>Binary structure</title>\n<style>body{{margin:2em;background:#101319;color:#dce3ee;font:14px system-ui}}table{{border-collapse:collapse}}td,th{{border:1px solid #364153;padding:.5em .8em;white-space:pre-wrap;text-align:left}}th{{color:#66c4ff}}td:first-child{{font-family:monospace}}tr:nth-child(even){{background:#171b23}}</style>\n<h1>Binary structure</h1><p>{} · {total} fields</p>\n<table><thead><tr><th>Path</th><th>Type</th><th>Value</th><th>Address</th><th>Bytes</th><th>Start bit</th><th>Bits</th><th>Order</th><th>Line</th><th>Comment</th><th>Diagnostics</th></tr></thead><tbody>",
                    report.model.label()
                )
            )?,
            Csv => unreachable!(),
        }
        for (i, (field, parent)) in fields.iter().enumerate() {
            check(i as u64)?;
            let record = Record::of(field, parent, base);
            match self {
                Json | Yaml => {
                    if self == Yaml {
                        write!(out, "- ")?;
                    }
                    serde_json::to_writer(&mut *out, &record)?;
                    if self == Json && i + 1 < fields.len() {
                        write!(out, ",")?;
                    }
                    writeln!(out)?;
                }
                Xml => {
                    write!(out, "  <field>")?;
                    let data = serde_json::to_value(record)?;
                    for (key, value) in data.as_object().unwrap() {
                        if value.is_null() {
                            continue;
                        }
                        let text = value.as_str().map_or_else(|| value.to_string(), escaped);
                        write!(out, "<{key}>{text}</{key}>")?;
                    }
                    writeln!(out, "</field>")?;
                }
                Html => {
                    write!(
                        out,
                        "<tr><td style=\"color:{}\">{}</td>",
                        record.color,
                        escaped(record.path)
                    )?;
                    let length = record.length.to_string();
                    let line = record.line.map(|n| n.to_string()).unwrap_or_default();
                    for value in [
                        record.type_name,
                        record.value,
                        &record.address,
                        &length,
                        &record.bit_offset,
                        &record.bit_length,
                        record.endian,
                        &line,
                        record.comment,
                        record.diagnostic,
                    ] {
                        write!(out, "<td>{}</td>", escaped(value))?;
                    }
                    writeln!(out, "</tr>")?;
                }
                Csv => unreachable!(),
            }
        }
        writeln!(
            out,
            "{}",
            match self {
                Json => "]",
                Yaml => "...",
                Xml => "</fields>",
                Html => "</tbody></table></html>",
                Csv => unreachable!(),
            }
        )
    }
}
impl App {
    pub fn export_fields(&mut self, format: Format) -> io::Result<()> {
        let t = &self.tabs[self.active];
        let report = t
            .structure
            .analysis
            .as_ref()
            .and_then(|a| a.result.as_ref().ok())
            .cloned()
            .ok_or_else(|| io::Error::other(tr("Aucun résultat de modèle à exporter")))?;
        let base = t.base;
        self.export_file(
            "structure",
            format.label(),
            &format.label().to_lowercase(),
            move |out, progress| format.write(out, &report, base, progress),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hexaforge_core::Snapshot;
    use hexaforge_models::language::{Language, Request, evaluate};
    #[test]
    fn all_fields_are_escaped_and_preserve_offsets() -> io::Result<()> {
        let mut report = evaluate(
            "struct H { u8 x; u8 y; }; H h @ 0;",
            &Snapshot::bytes(vec![0, 255]),
            Request::new(Language::Pattern, 0..2),
            &mut |_, _| true,
        )
        .unwrap();
        report.root.children[0].comment = "<script>&,\"\n".into();
        for f in Format::ALL {
            let mut buf = Vec::new();
            f.write(&mut buf, &report, Base(0x1000), &mut |_, _| true)?;
            let s = String::from_utf8(buf).unwrap();
            assert!(s.contains("0x1001") && s.contains("h.y"));
            match f {
                Format::Csv => assert_eq!(
                    csv::Reader::from_reader(s.as_bytes())
                        .records()
                        .collect::<Result<Vec<_>, _>>()?
                        .len(),
                    3
                ),
                Format::Json => {
                    let rows: Vec<serde_json::Value> = serde_json::from_str(&s)?;
                    assert_eq!(rows[2]["offset"], 1);
                    assert_eq!(rows[2]["bit_offset"], "8");
                    assert_eq!(rows[0]["comment"], "<script>&,\"\n");
                }
                Format::Yaml => assert_eq!(s.lines().filter(|l| l.starts_with("- ")).count(), 3),
                Format::Xml | Format::Html => {
                    assert!(s.contains("&lt;script&gt;&amp;"));
                    assert!(!s.contains("<script>"));
                }
            }
            assert!(
                f.write(&mut io::sink(), &report, Base(0), &mut |_, _| false)
                    .is_err()
            );
        }
        Ok(())
    }
}
