use super::*;
use hexaforge_core::language::tr;
use hexaforge_core::say;
use hexaforge_editor::inspector::instruction::{Cpu, Decoder};

const ATT: u64 = 1 << 8;
const THUMB: u64 = 1 << 9;

#[derive(Default)]
pub(super) struct State {
    mode: Option<u64>,
    decoder: Option<(u64, bool, Decoder)>,
    pub counts: BTreeMap<String, usize>,
    pub strings: BTreeMap<String, formats::Rendered>,
}

pub(super) fn constant(name: &str) -> Option<i128> {
    Some(match name {
        "DISASM_X86_16" => 1,
        "DISASM_X86_32" => 2,
        "DISASM_X86_64" => 4,
        "DISASM_ARM_32" => 8,
        "DISASM_ARM_64" => 16,
        "DISASM_OPTION_ATT" => ATT.into(),
        "DISASM_OPTION_ARM_THUMB" => THUMB.into(),
        _ => return None,
    })
}

fn cpu(mode: u64, line: usize) -> Result<Cpu> {
    match mode {
        8 => Ok(Cpu::Arm),
        16 => Ok(Cpu::Arm64),
        n if n == 8 | THUMB => Ok(Cpu::Thumb),
        n if matches!(n & !ATT, 1 | 2 | 4) => Ok(match n & !ATT {
            1 => Cpu::X16,
            2 => Cpu::X86,
            _ => Cpu::X64,
        }),
        _ => Err(Error::new(
            line,
            tr("Architecture ou options de décodage incompatibles"),
        )),
    }
}

impl Engine<'_, '_> {
    pub(super) fn disasm_call(
        &mut self,
        name: &str,
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<i128> {
        match (name, args) {
            ("DisasmGetMode", []) => Ok(i128::from(self.formats.mode.unwrap_or_default())),
            ("DisasmOpSizeFromFile", _) => self.opcode_at(args, parent, at).map(|(n, _)| n as i128),
            ("DisasmOpSizeFromBuffer", _) if self.script.is_some() => {
                self.opcode_buffer(args, parent, at).map(|(n, _)| n as i128)
            }
            ("DisasmSetMode", [value]) => {
                let mode = self.value(value, parent, at)?;
                cpu(mode, at.line)?;
                self.formats.mode = Some(mode);
                Ok(0)
            }
            ("DisasmNumOps", [value]) => {
                let key = self.object_path(value, parent, at)?;
                self.formats
                    .counts
                    .get(&key)
                    .map(|&v| v as i128)
                    .ok_or_else(|| Error::new(at.line, tr("Tableau d’Opcode attendu")))
            }
            ("FEof", []) => Ok(i128::from(at.pos == at.upper)),
            _ => Err(Error::new(
                at.line,
                say!("Arguments incorrects pour {name}" => "Invalid arguments for {name}"),
            )),
        }
    }

    fn decoder(&mut self, mode: u64, at: Place) -> Result<Cpu> {
        let arch = cpu(mode, at.line)?;
        if !matches!(&self.formats.decoder, Some((m,b,_)) if *m == mode && *b == at.big) {
            let decoder = arch
                .decoder(at.big, mode & ATT != 0)
                .ok_or_else(|| Error::new(at.line, tr("Décodeur indisponible")))?;
            self.formats.decoder = Some((mode, at.big, decoder));
        }
        Ok(arch)
    }

    pub(super) fn opcode_at(
        &mut self,
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<(usize, String)> {
        let [address] = args else {
            return Err(Error::new(
                at.line,
                tr("Une adresse d’instruction attendue"),
            ));
        };
        let loc = self.read_location(address, parent, at)?;
        let mode = self
            .formats
            .mode
            .ok_or_else(|| Error::new(at.line, tr("Définissez d’abord DisasmSetMode")))?;
        self.decoder(mode, at)?;
        let data = self.bytes(loc, (loc.upper - loc.pos).min(15))?;
        let decoder = &self.formats.decoder.as_ref().unwrap().2;
        Ok(decoder
            .decode(&data, loc.pos - self.base(at))
            .filter(|(len, _)| *len > 0 && *len <= data.len())
            .unwrap_or_default())
    }

    pub(super) fn opcode_buffer(
        &mut self,
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<(usize, String)> {
        let [buffer, rest @ ..] = args else {
            return Err(Error::new(at.line, tr("Tampon d’instructions attendu")));
        };
        if rest.len() > 2 {
            return Err(Error::new(
                at.line,
                tr("Tampon, décalage et adresse attendus"),
            ));
        }
        let bytes = self.string_value(buffer, parent, at)?;
        if bytes.wide {
            return Err(Error::new(
                at.line,
                tr("Le décodage exige un tampon d’octets"),
            ));
        }
        let offset = rest
            .first()
            .map(|v| self.value(v, parent, at))
            .transpose()?
            .unwrap_or(0);
        let address = rest
            .get(1)
            .map(|v| self.value(v, parent, at))
            .transpose()?
            .unwrap_or(offset);
        let start = usize::try_from(offset)
            .ok()
            .filter(|&n| n <= bytes.data.len())
            .ok_or_else(|| Error::new(at.line, tr("Décalage hors du tampon d’instructions")))?;
        // Binary buffers may contain zero bytes, even inside a single instruction.
        let data = bytes.data[start..]
            .iter()
            .take(15)
            .map(|&v| v as u8)
            .collect::<Vec<_>>();
        let mode = self
            .formats
            .mode
            .ok_or_else(|| Error::new(at.line, tr("Définissez d’abord DisasmSetMode")))?;
        self.decoder(mode, at)?;
        Ok(self
            .formats
            .decoder
            .as_ref()
            .unwrap()
            .2
            .decode(&data, address)
            .unwrap_or_default())
    }

    pub(super) fn instructions(
        &mut self,
        f: &mut Field,
        at: Place,
        count: Option<u64>,
        style: &Attributes,
        parent: &str,
    ) -> Result<()> {
        let mode = if let Some(expr) = &style.disasm {
            self.value(expr, parent, at)?
        } else {
            self.formats.mode.ok_or_else(|| {
                Error::new(
                    at.line,
                    tr("Opcode exige DisasmSetMode ou l’attribut disasm"),
                )
            })?
        };
        let arch = self.decoder(mode, at)?;
        let end = match count {
            Some(n) => self.checked(at, n)?,
            None => at.upper,
        };
        let mut pos = at.pos;
        while pos < end || count.is_none() {
            let loc = Place {
                pos,
                upper: end,
                ..at
            };
            let data = self.bytes(loc, (end - pos).min(15))?;
            let decoder = &self.formats.decoder.as_ref().unwrap().2;
            let (width, text) = decoder
                .decode(&data, pos - self.base(at))
                .filter(|(n, _)| *n > 0 && *n <= data.len())
                .ok_or_else(|| {
                    Error::new(
                        at.line,
                        say!(
                            "Instruction {} invalide ou tronquée à 0x{pos:X}" => "Instruction {} invalid or truncated at 0x{pos:X}",
                            arch.name()
                        ),
                    )
                })?;
            let mut child = None;
            let out = if count.is_some() {
                child.insert(self.new_field(
                    &format!("[{}]", f.children.len()),
                    "Opcode",
                    &f.path,
                    Place {
                        depth: at.depth + 1,
                        ..loc
                    },
                )?)
            } else {
                &mut *f
            };
            pos += width as u64;
            out.range.end = pos;
            out.color = [202, 166, 255];
            out.read_only = true;
            self.budget
                .charge(at.line, 128 + out.path.len() + text.len() * 2)?;
            self.formats
                .strings
                .insert(out.path.clone(), formats::Rendered::Opcode(text.clone()));
            out.value = text;
            let Some(child) = child else { break };
            self.remember(&child)?;
            f.children.push(child);
        }
        if let Some(n) = count {
            let total = f.children.len();
            self.formats.counts.insert(f.path.clone(), total);
            f.type_name = format!("Opcode[{n}]");
            f.range.end = end;
            f.value = format!(
                "{total} instruction{} · {}",
                if total == 1 { "" } else { "s" },
                arch.name()
            );
        }
        Ok(())
    }
}
