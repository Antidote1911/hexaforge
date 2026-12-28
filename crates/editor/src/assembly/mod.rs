//! Offline instruction listings for bounded regions of an immutable document.
mod custom;
mod extra;
pub use custom::Description;
mod target;
#[cfg(test)]
mod tests;

use hexaforge_core::Snapshot;
use hexaforge_core::language::tr;
use std::{
    io::{self, Write},
    ops::Range,
};
pub use target::{FAMILIES, Order, Target};

enum Engine {
    Custom(Description),
    Native(capstone::Capstone),
    Extra(extra::Decoder),
}

fn join(name: &str, operands: &str) -> String {
    if operands.is_empty() {
        name.to_owned()
    } else {
        format!("{name} {operands}")
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub range: Range<u64>,
    pub image: u64,
    pub load: u64,
    pub target: Target,
    pub custom: Option<Description>,
}

#[derive(Debug)]
pub struct Row {
    pub range: Range<u64>,
    pub address: u64,
    pub text: String,
    pub destination: Option<u64>,
    pub data: bool,
}

#[derive(Debug)]
pub struct Page {
    pub range: Range<u64>,
    pub rows: Vec<Row>,
    bytes: Vec<u8>,
}
impl Page {
    pub fn bytes(&self, row: &Row) -> &[u8] {
        let start = (row.range.start - self.range.start) as usize;
        &self.bytes[start..start + (row.range.end - row.range.start) as usize]
    }
    pub fn index(&self, pos: u64) -> Option<usize> {
        self.range
            .contains(&pos)
            .then(|| self.rows.partition_point(|r| r.range.end <= pos))
    }
}

const PAGE_BYTES: u64 = 64 << 10;
const PAGE_ROWS: usize = 2048;

impl Plan {
    pub fn label(&self) -> String {
        self.custom
            .as_ref()
            .map_or_else(|| self.target.label(), |desc| desc.name().into())
    }

    pub fn address(&self, offset: u64) -> Option<u64> {
        self.load.checked_add(offset.checked_sub(self.image)?)
    }
    pub fn offset(&self, address: u64) -> Option<u64> {
        self.image
            .checked_add(address.checked_sub(self.load)?)
            .filter(|offset| self.range.contains(offset))
    }
    pub fn reader(&self, source: &Snapshot) -> io::Result<Reader> {
        if self.range.is_empty() || self.range.end > source.len() || self.image > self.range.start {
            return Err(io::Error::other(tr(
                "L’image doit commencer au plus tard au début de la plage à décoder",
            )));
        }
        if self.address(self.range.end - 1).is_none() {
            return Err(io::Error::other(tr("Adresse de chargement hors limites")));
        }
        source.check_sources()?;
        Ok(Reader {
            source: source.clone(),
            plan: self.clone(),
            engine: match &self.custom {
                Some(desc) => Engine::Custom(desc.clone()),
                None => self.target.open()?,
            },
        })
    }
}

pub struct Reader {
    source: Snapshot,
    plan: Plan,
    engine: Engine,
}

impl Reader {
    pub fn page(&mut self, start: u64) -> io::Result<Page> {
        if !self.plan.range.contains(&start) {
            return Err(io::Error::other(tr("Position hors de la plage à décoder")));
        }
        let end = self.plan.range.end.min(start.saturating_add(PAGE_BYTES));
        // An instruction may span the page boundary. Keep lookahead inside the
        // requested range and count consumed bytes, not Capstone's preview size.
        let look = if matches!(self.engine, Engine::Extra(_)) {
            u16::MAX as u64
        } else {
            64
        };
        let limit = self.plan.range.end.min(end.saturating_add(look));
        let mut bytes = self.source.slice(start..limit)?;
        let mut rows = Vec::new();
        let mut pos = start;
        while pos < end && rows.len() < PAGE_ROWS {
            let buffer = &bytes[(pos - start) as usize..];
            let address = self.plan.address(pos).unwrap();
            let before = pos;
            match &mut self.engine {
                Engine::Custom(spec) => {
                    if let Some(row) = spec.decode(buffer, pos, address)? {
                        pos = row.range.end;
                        rows.push(row);
                    }
                }
                Engine::Native(cs) => {
                    let mut iter = cs
                        .disasm_iter(buffer, address)
                        .map_err(|e| io::Error::other(e.to_string()))?;
                    while pos < end && rows.len() < PAGE_ROWS {
                        let remaining = iter.code().len();
                        let Some(insn) = iter.next() else {
                            break;
                        };
                        let text = join(
                            insn.mnemonic().unwrap_or_default(),
                            insn.op_str().unwrap_or_default(),
                        );
                        let width = remaining.saturating_sub(iter.code().len());
                        if width == 0 || text.is_empty() {
                            break;
                        }
                        let address = self.plan.address(pos).unwrap();
                        let dest = direct_target(&text, self.plan.target);
                        rows.push(Row {
                            range: pos..pos + width as u64,
                            address,
                            text,
                            destination: dest,
                            data: false,
                        });
                        pos += width as u64;
                    }
                }
                Engine::Extra(decoder) => {
                    if let Some((width, text)) = decoder.next(buffer, address)
                        && width > 0
                        && width <= buffer.len()
                    {
                        rows.push(Row {
                            range: pos..pos + width as u64,
                            address,
                            text,
                            destination: None,
                            data: false,
                        });
                        pos += width as u64;
                    }
                }
            }
            if before == pos {
                rows.push(Row {
                    range: pos..pos + 1,
                    address,
                    text: format!(".byte 0x{:02X}", buffer[0]),
                    destination: None,
                    data: true,
                });
                pos += 1;
            }
        }
        bytes.truncate((pos - start) as usize);
        self.source.check_sources()?;
        Ok(Page {
            range: start..pos,
            rows,
            bytes,
        })
    }

    pub fn export(
        &mut self,
        out: &mut dyn Write,
        progress: &mut dyn FnMut(u64, u64) -> bool,
    ) -> io::Result<u64> {
        let range = self.plan.range.clone();
        let mut pos = range.start;
        let mut n = 0;
        writeln!(
            out,
            "; {}\n; image 0x{:X} · base 0x{:X}",
            self.plan.label(),
            self.plan.image,
            self.plan.load
        )?;
        while pos < range.end {
            if !progress(pos - range.start, range.end - range.start) {
                return Err(io::Error::other(tr("Export annulé")));
            }
            let page = self.page(pos)?;
            for row in &page.rows {
                writeln!(
                    out,
                    "{}  ; 0x{:X} · +0x{:X}",
                    row.text, row.address, row.range.start
                )?;
            }
            pos = page.range.end;
            n += page.rows.len() as u64;
        }
        self.source.check_sources()?;
        Ok(n)
    }
}

// Limit navigation to explicit absolute operands printed by these backends.
// Never interpret register names, memory operands or relative expressions as addresses.
fn direct_target(text: &str, target: Target) -> Option<u64> {
    let (op, args) = text.split_once(' ')?;
    let branch = match target.architecture().label {
        "x86" => {
            op.starts_with('j') || matches!(op, "call" | "callq" | "loop" | "loope" | "loopne")
        }
        "ARM" | "AArch64" => {
            matches!(
                op,
                "b" | "bl"
                    | "blx"
                    | "cbz"
                    | "cbnz"
                    | "tbz"
                    | "tbnz"
                    | "bne"
                    | "beq"
                    | "bgt"
                    | "bge"
                    | "blt"
                    | "ble"
                    | "bhi"
                    | "blo"
                    | "bhs"
                    | "bls"
            ) || op.starts_with("b.")
        }
        "MIPS" | "PowerPC" => matches!(
            op,
            "b" | "bl" | "beq" | "bne" | "bnezero" | "bnez" | "beqz" | "j" | "jal"
        ),
        _ => false,
    };
    if !branch {
        return None;
    }
    let raw = args.rsplit(',').next()?.trim().trim_start_matches('#');
    if let Some(hex) = raw.strip_prefix("0x").or_else(|| raw.strip_suffix('h')) {
        u64::from_str_radix(hex, 16).ok()
    } else {
        raw.parse().ok()
    }
}
