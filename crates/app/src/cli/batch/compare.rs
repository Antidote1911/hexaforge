use super::*;
use crate::interface::say;
use crate::interface::tr;
use hexaforge_core::comparison::{self, Options};
use std::ops::Range;

#[derive(Default)]
pub(super) struct Pair {
    pub first: Option<PathBuf>,
    pub second: PathBuf,
    pub options: Options,
    regions: [Region; 2],
}
#[derive(Default)]
struct Region {
    start: u64,
    len: Option<u64>,
}

impl Region {
    fn range(&self, len: u64) -> io::Result<Range<u64>> {
        let end = if let Some(size) = self.len {
            self.start.checked_add(size)
        } else {
            Some(len)
        };
        let end = end
            .filter(|&n| n >= self.start && n <= len)
            .ok_or_else(|| io::Error::other(tr("Plage de comparaison hors limites")))?;
        Ok(self.start..end)
    }
}

impl Pair {
    pub(super) fn new(first: Option<PathBuf>, second: PathBuf) -> Self {
        Self {
            first,
            second,
            ..Self::default()
        }
    }
    pub(super) fn legacy(raw: &str) -> io::Result<Self> {
        let mut parts = raw.splitn(3, "::");
        let a = parts.next().unwrap();
        let b = parts.next().unwrap_or_default();
        if a.is_empty() || b.is_empty() {
            return Err(io::Error::other(tr("Comparaison attendue · -compare:A::B")));
        }
        let mut pair = Self::new(Some(a.into()), b.into());
        for arg in parts
            .next()
            .unwrap_or_default()
            .split('\\')
            .filter(|s| !s.is_empty())
        {
            match arg {
                "b" => pair.options.myers = false,
                "i" => pair.options.ignore_case = true,
                _ => {
                    let key = arg.trim_end_matches(|c: char| c.is_ascii_digit());
                    let value = hexaforge_editor::number(&arg[key.len()..])?;
                    let param = || usize::try_from(value).map_err(io::Error::other);
                    match key {
                        "x" => pair.options.window = param()?,
                        "n" => pair.options.min_match = param()?,
                        "q" => pair.options.quick_match = param()?,
                        "sa" | "sb" => pair.regions[usize::from(key == "sb")].start = value,
                        "za" | "zb" => pair.regions[usize::from(key == "zb")].len = Some(value),
                        _ => {
                            return Err(io::Error::other(say!(
                                "Option de comparaison inconnue · {key}" => "Unknown comparison option · {key}"
                            )));
                        }
                    }
                }
            }
        }
        Ok(pair)
    }
}

impl Batch {
    pub(super) fn compare(&self, pair: Pair, out: &mut dyn Write) -> io::Result<bool> {
        let (a, b) = if let Some(first) = pair.first {
            (self.source(&first)?, self.source(&pair.second)?)
        } else {
            (
                self.current()?.snapshot().clone(),
                Snapshot::open_read_only(&pair.second)?,
            )
        };
        let report = comparison::compare(
            (&a, pair.regions[0].range(a.len())?),
            (&b, pair.regions[1].range(b.len())?),
            pair.options,
            &mut |_, _| true,
        )?;
        a.check_sources()?;
        b.check_sources()?;
        writeln!(
            out,
            "{}",
            hexaforge_core::say!("Comparaison · {} différences" => "Comparison · {} differences",
                report.differences.len()
            )
        )?;
        for &i in report.differences.iter().take(16) {
            let row = &report.rows[i];
            writeln!(
                out,
                "  0x{:X}..0x{:X}  →  0x{:X}..0x{:X}",
                row.a.start, row.a.end, row.b.start, row.b.end
            )?;
        }
        if report.differences.len() > 16 {
            writeln!(out, "  …")?;
        }
        Ok(report.differences.is_empty())
    }
}
