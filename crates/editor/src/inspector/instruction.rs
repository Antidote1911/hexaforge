use capstone::{Endian, prelude::*};
use hexaforge_core::language::tr;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cpu {
    X16,
    X86,
    X64,
    Arm,
    Thumb,
    Arm64,
}
use Cpu::*;

impl Cpu {
    pub const PREVIEWS: [Self; 5] = [X86, X64, Arm, Thumb, Arm64];
    pub fn name(self) -> &'static str {
        match self {
            X16 => tr("x86 16 bits"),
            X86 => tr("x86 32 bits"),
            X64 => tr("x86 64 bits"),
            Arm => tr("ARM 32 bits"),
            Thumb => "Thumb",
            Arm64 => tr("ARM 64 bits"),
        }
    }
    fn engine(self, big: bool, att: bool) -> capstone::CsResult<Capstone> {
        let endian = if big { Endian::Big } else { Endian::Little };
        match self {
            X16 | X86 | X64 => Capstone::new()
                .x86()
                .mode(match self {
                    X16 => arch::x86::ArchMode::Mode16,
                    X64 => arch::x86::ArchMode::Mode64,
                    _ => arch::x86::ArchMode::Mode32,
                })
                .syntax(if att {
                    arch::x86::ArchSyntax::Att
                } else {
                    arch::x86::ArchSyntax::Intel
                })
                .build(),
            Arm | Thumb => Capstone::new()
                .arm()
                .mode(if self == Arm {
                    arch::arm::ArchMode::Arm
                } else {
                    arch::arm::ArchMode::Thumb
                })
                .endian(endian)
                .build(),
            Arm64 => Capstone::new()
                .arm64()
                .mode(arch::arm64::ArchMode::Arm)
                .endian(endian)
                .build(),
        }
    }
    pub fn decoder(self, big: bool, att: bool) -> Option<Decoder> {
        self.engine(big, att).ok().map(Decoder)
    }
    pub fn decode(
        self,
        bytes: &[u8],
        address: u64,
        big: bool,
        att: bool,
    ) -> Option<(usize, String)> {
        self.decoder(big, att)?.decode(bytes, address)
    }
}

/// A reusable decoder for a single architecture and syntax.
pub struct Decoder(Capstone);
impl Decoder {
    pub fn decode(&self, bytes: &[u8], address: u64) -> Option<(usize, String)> {
        if bytes.is_empty() {
            return None;
        }
        let decoded = self.0.disasm_count(bytes, address, 1).ok()?;
        let ins = decoded.iter().next()?;
        let mut text = ins.mnemonic()?.to_owned();
        if let Some(args) = ins.op_str().filter(|s| !s.is_empty()) {
            text.push(' ');
            text.push_str(args);
        }
        Some((ins.bytes().len(), text))
    }
}
