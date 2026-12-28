use super::*;
use hexaforge_core::language::tr;
use hexaforge_core::say;
use hexaforge_core::{Access, Document, scratch::Cache};
use hexaforge_editor::{
    sort::{Binary, Delimited, KeyType, Lines, Mode, Plan, Settings},
    text::Encoding,
};

impl Engine<'_, '_> {
    pub(super) fn sort_call(
        &mut self,
        name: &str,
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<i128> {
        let bad = || {
            Error::new(
                at.line,
                say!("Arguments incorrects pour {name}" => "Invalid arguments for {name}"),
            )
        };
        let (mode, start, size, ascending) = match name {
            "SortRecords" if (2..=7).contains(&args.len()) => {
                let record = self.value(&args[0], parent, at)?;
                let ty = self.string_value(&args[1], parent, at)?.string();
                let mut options = [0, 0, 0, 0, 1];
                for (dst, expr) in options.iter_mut().zip(&args[2..]) {
                    *dst = self.value(expr, parent, at)?;
                }
                let [units, offset, start, size, ascending] = options;
                let key = match scalar(self.resolve(&ty, at.line)?, Language::Template) {
                    Some(Scalar::Num(kind)) => KeyType::Numeric(kind),
                    Some(Scalar::Char) => KeyType::Numeric(Kind::Int(1)),
                    Some(key @ (Scalar::String | Scalar::WideString)) => KeyType::String {
                        wide: matches!(key, Scalar::WideString),
                        terminated: units == 0,
                        units: usize::try_from(units).map_err(|_| bad())?,
                    },
                    _ => return Err(Error::new(at.line, tr("Type de clé de tri inconnu"))),
                };
                (
                    Mode::Records(Binary {
                        size: record,
                        offset,
                        key,
                        big: at.big,
                    }),
                    start,
                    size,
                    ascending,
                )
            }
            "SortLines" if args.len() <= 12 => {
                let mut options = [0, 0, 1, 1, 0, 0, 0, 0, 1, 0, 0, 0];
                let mut separator = String::new();
                for (i, expr) in args.iter().enumerate() {
                    if i == 9 {
                        separator = self.string_value(expr, parent, at)?.string();
                    } else {
                        options[i] = self.value(expr, parent, at)?;
                    }
                }
                let [
                    start,
                    size,
                    ascending,
                    case,
                    dedup,
                    skip_empty,
                    trim,
                    numeric,
                    column,
                    _,
                    field,
                    quotes,
                ] = options;
                let csv = if separator.is_empty() {
                    None
                } else {
                    Some(Delimited {
                        separator,
                        field: usize::try_from(field)
                            .ok()
                            .and_then(|f| f.checked_add(1))
                            .ok_or_else(bad)?,
                        quotes: quotes != 0,
                    })
                };
                let layout = self.request.editor.text;
                let lines = Lines {
                    encoding: layout.map_or(Encoding::Utf8, |l| l.encoding),
                    column: usize::try_from(column).map_err(|_| bad())?,
                    csv,
                    header: false,
                    trim: trim != 0,
                    match_case: case != 0,
                    numeric: numeric != 0,
                    dedup: dedup != 0,
                    skip_empty: skip_empty != 0,
                };
                (Mode::Text(lines), start, size, ascending)
            }
            _ => return Err(bad()),
        };
        let range = self.tool_range(start, size, at)?;
        let n = range.end - range.start;
        if n > 65536 {
            return Err(Error::new(at.line, tr("Tri limité à 64 Kio par appel")));
        }
        if n == 0 {
            return Ok(0);
        }
        // Give the editor sorter a private document. It cannot inspect bytes
        // before or after this range, even when detecting a BOM or a line end.
        let location = Place {
            pos: range.start,
            ..at
        };
        self.budget.charge(at.line, n as usize * 192)?;
        let mut doc = Document::from_bytes(self.bytes(location, n)?, Access::Resizable);
        let settings = Settings {
            mode,
            descending: ascending == 0,
        };
        let bytes = self.budget.operation(at.line, |progress| {
            let plan = Plan::prepare(doc.snapshot().clone(), 0..n, settings, progress)?;
            plan.stage(&Cache::default(), n, None, progress)?
                .apply(&mut doc)?;
            doc.snapshot().slice(0..doc.len())
        })?;
        self.script_replace(location, n, bytes)?;
        Ok(0)
    }
}
