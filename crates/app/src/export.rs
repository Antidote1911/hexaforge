use crate::interface::tr;
use crate::{App, documents::Completion, job::Job};
use hexaforge_core::Output;
use hexaforge_search::Matches;
use std::io::{self, Write};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Csv,
    Tsv,
    Json,
}
impl Format {
    pub const ALL: [Self; 3] = [Self::Csv, Self::Tsv, Self::Json];
    pub fn label(self) -> &'static str {
        match self {
            Self::Csv => "CSV",
            Self::Tsv => "TSV",
            Self::Json => "JSON",
        }
    }
    fn write(
        self,
        out: &mut dyn Write,
        hits: &Matches,
        width: u64,
        progress: &mut dyn FnMut(u64, u64) -> bool,
    ) -> io::Result<()> {
        let sep = if self == Self::Tsv { '\t' } else { ',' };
        if self == Self::Json {
            writeln!(out, "[")?;
        } else {
            writeln!(out, "index{sep}offset{sep}offset_hex{sep}length")?;
        }
        for i in 0..hits.len() {
            if i % 1024 == 0 && !progress(i, hits.len()) {
                return Err(io::Error::new(
                    io::ErrorKind::Interrupted,
                    tr("Export annulé"),
                ));
            }
            let pos = hits.get(i).unwrap();
            let rank = i + 1;
            if self == Self::Json {
                let delimiter = if rank == hits.len() { "" } else { "," };
                writeln!(
                    out,
                    r#"  {{"index":{rank},"offset":{pos},"offset_hex":"0x{pos:X}","length":{width}}}{delimiter}"#
                )?;
            } else {
                writeln!(out, "{rank}{sep}{pos}{sep}0x{pos:X}{sep}{width}")?;
            }
        }
        if self == Self::Json {
            writeln!(out, "]")?;
        }
        Ok(())
    }
}
impl App {
    pub fn export_results(&mut self, format: Format) -> io::Result<()> {
        let t = &self.tabs[self.active];
        if t.save.is_some() || t.search.hits.is_empty() {
            return Ok(());
        }
        let hits = t.search.hits.clone();
        let width = t.search.width;
        self.export_table("occurrences", format, move |out, progress| {
            format.write(out, &hits, width, progress)
        })
    }
    pub fn export_diff(&mut self, format: Format) -> io::Result<()> {
        let Some(report) = self.comparison.report.clone() else {
            return Ok(());
        };
        let matches = self.comparison.matches;
        self.export_table("comparaison", format, move |out, progress| {
            format.write_diff(out, &report, matches, progress)
        })
    }
    fn export_table(
        &mut self,
        name: &str,
        format: Format,
        write: impl FnOnce(&mut dyn Write, &mut dyn FnMut(u64, u64) -> bool) -> io::Result<()>
        + Send
        + 'static,
    ) -> io::Result<()> {
        self.export_file(name, format.label(), &format.label().to_lowercase(), write)
    }
    pub(super) fn export_file(
        &mut self,
        name: &str,
        label: &str,
        ext: &str,
        write: impl FnOnce(&mut dyn Write, &mut dyn FnMut(u64, u64) -> bool) -> io::Result<()>
        + Send
        + 'static,
    ) -> io::Result<()> {
        if self.tabs[self.active].save.is_some() {
            return Err(io::Error::other(tr("Opération en cours")));
        }
        let Some(path) = crate::locations::Results
            .dialog()
            .set_file_name(format!("{name}.{ext}"))
            .add_filter(label, &[ext])
            .save_file()
        else {
            return Ok(());
        };
        if let Ok(p) = path.canonicalize()
            && self.tabs.iter().any(|t| t.source_path() == Some(&p))
        {
            return Err(io::Error::other(tr(
                "Choisissez une destination qui n’est pas déjà ouverte",
            )));
        }
        let output = Output::new(&path)?;
        let backup = self.files.options().backup();
        let preserve = self.files.options().preserve_time;
        self.tabs[self.active].save =
            Some(Job::blocking(tr("Export des résultats"), move |progress| {
                let backup = output.write(backup.as_ref(), preserve, progress, write)?;
                Ok(Completion::Exported { path, backup })
            }));
        Ok(())
    }
}

impl Format {
    fn write_diff(
        self,
        out: &mut dyn Write,
        report: &hexaforge_core::comparison::Report,
        matches: bool,
        progress: &mut dyn FnMut(u64, u64) -> bool,
    ) -> io::Result<()> {
        use hexaforge_core::comparison::Kind;
        let sep = if self == Self::Tsv { '\t' } else { ',' };
        if self == Self::Json {
            writeln!(out, "[")?;
        } else {
            writeln!(
                out,
                "kind{sep}a_offset{sep}a_length{sep}b_offset{sep}b_length"
            )?;
        }
        let total = if matches {
            report.rows.len()
        } else {
            report.differences.len()
        };
        for i in 0..total {
            if i % 1024 == 0 && !progress(i as u64, total as u64) {
                return Err(io::Error::new(
                    io::ErrorKind::Interrupted,
                    tr("Export annulé"),
                ));
            }
            let row = &report.rows[if matches { i } else { report.differences[i] }];
            let kind = match row.kind {
                Kind::Added => "added",
                Kind::Removed => "removed",
                Kind::Changed => "changed",
                Kind::Equal => "equal",
            };
            let (a, b) = (row.a.start, row.b.start);
            let (n, m) = (row.a.end - a, row.b.end - b);
            if self == Self::Json {
                let delimiter = if i + 1 == total { "" } else { "," };
                writeln!(
                    out,
                    r#"  {{"kind":"{kind}","a_offset":{a},"a_length":{n},"b_offset":{b},"b_length":{m}}}{delimiter}"#
                )?;
            } else {
                writeln!(out, "{kind}{sep}{a}{sep}{n}{sep}{b}{sep}{m}")?;
            }
        }
        if self == Self::Json {
            writeln!(out, "]")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hexaforge_core::Snapshot;
    use std::fs;
    #[test]
    fn all_formats_cover_the_complete_index_and_preserve_64_bit_addresses() -> io::Result<()> {
        let start = 1u64 << 54;
        let snapshot = Snapshot::from_regions(vec![(start, vec![0; 2052])])?;
        let hits = hexaforge_search::scan(&snapshot, 0..snapshot.len(), &[0, 0], |_, _| true)?;
        for format in Format::ALL {
            let mut data = vec![];
            format.write(&mut data, &hits, 2, &mut |_, _| true)?;
            if format == Format::Json {
                let v: Vec<serde_json::Value> = serde_json::from_slice(&data)?;
                assert_eq!(v.len(), 2051);
                assert_eq!(v[2050]["offset"], start + 2050);
                assert_eq!(v[2050]["length"], 2);
            } else {
                let text = String::from_utf8(data).unwrap();
                assert_eq!(text.lines().count(), 2052);
                let sep = if format == Format::Csv { ',' } else { '\t' };
                let fields: Vec<_> = text.lines().last().unwrap().split(sep).collect();
                assert_eq!(fields[0], "2051");
                assert_eq!(fields[1], (start + 2050).to_string());
                assert_eq!(fields[2], format!("0x{:X}", start + 2050));
            }
        }
        let dir = tempfile::tempdir()?;
        let dest = dir.path().join("results.csv");
        fs::write(&dest, b"old")?;
        let plan = Output::new(&dest)?;
        assert!(
            plan.write(
                None,
                false,
                |n, _| n < 1024,
                |out, p| Format::Csv.write(out, &hits, 2, p)
            )
            .is_err()
        );
        assert_eq!(fs::read(&dest)?, b"old");
        let plan = Output::new(&dest)?;
        fs::write(&dest, b"changed")?;
        assert!(
            plan.write(
                None,
                false,
                |_, _| true,
                |out, p| Format::Csv.write(out, &hits, 2, p)
            )
            .is_err()
        );
        assert_eq!(fs::read(&dest)?, b"changed");
        Ok(())
    }

    #[test]
    fn diff_table_preserves_empty_ranges_and_filters_matches() -> io::Result<()> {
        use hexaforge_core::comparison::{Kind, Report, Row};
        let off = 1u64 << 54;
        let report = Report {
            rows: vec![
                Row {
                    a: 0..off,
                    b: 0..off,
                    kind: Kind::Equal,
                },
                Row {
                    a: off..off,
                    b: off..off + 30,
                    kind: Kind::Added,
                },
            ],
            differences: vec![1],
        };
        for format in Format::ALL {
            for matches in [false, true] {
                let mut out = vec![];
                format.write_diff(&mut out, &report, matches, &mut |_, _| true)?;
                let n = 1 + usize::from(matches);
                if format == Format::Json {
                    let rows: Vec<serde_json::Value> = serde_json::from_slice(&out)?;
                    assert_eq!(rows.len(), n);
                    assert_eq!(rows[n - 1]["a_offset"], off);
                    assert_eq!(rows[n - 1]["a_length"], 0);
                    assert_eq!(rows[n - 1]["b_length"], 30);
                } else {
                    let content = String::from_utf8_lossy(&out);
                    assert_eq!(content.lines().count(), n + 1);
                    assert!(content.contains("equal") == matches);
                    let sep = if format == Format::Csv { ',' } else { '\t' };
                    assert!(content.contains(&format!("added{sep}{off}{sep}0{sep}{off}{sep}30")));
                }
            }
        }
        Ok(())
    }
}
