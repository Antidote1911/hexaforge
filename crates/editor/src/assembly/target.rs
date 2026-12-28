use super::{Engine, extra};
use capstone::{Arch, Capstone, Endian, ExtraMode, Mode, Syntax};
use hexaforge_core::language::tr;
use std::io;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Order {
    Little,
    Big,
    Both,
}

#[derive(Clone, Copy)]
enum Backend {
    Native(Arch),
    Extra(u32),
}

pub struct Family {
    pub label: &'static str,
    arch: Backend,
    pub order: Order,
    variants: &'static [(&'static str, Mode, Option<ExtraMode>)],
}

impl Family {
    pub fn modes(&self) -> impl Iterator<Item = &'static str> {
        self.variants.iter().map(|m| m.0)
    }
    pub fn syntaxes(&self) -> &'static [&'static str] {
        match self.arch {
            Backend::Native(Arch::X86) => &["Intel", "AT&T", "MASM"],
            Backend::Native(Arch::ARM | Arch::PPC) => &["Standard", "Numérique"],
            _ => &["Standard"],
        }
    }
}

macro_rules! family {
    ($label:literal, $arch:ident, $order:ident, $($name:literal : $mode:ident $(+ $extra:ident)?),+ $(,)?) => {
        Family {
            label: $label, arch: Backend::Native(Arch::$arch), order: Order::$order,
            variants: &[$(($name, Mode::$mode, family!(@extra $($extra)?))),+],
        }
    };
    (@extra $extra:ident) => { Some(ExtraMode::$extra) };
    (@extra) => { None };
}

macro_rules! additional {
    ($label:literal, $id:literal, $order:ident, $($name:literal),+ ) => {
        Family { label:$label, arch:Backend::Extra($id), order:Order::$order,
            variants:&[$(($name, Mode::Default, None)),+] }
    };
}

pub const FAMILIES: &[Family] = &[
    family!("x86", X86, Little, "64 bits": Mode64, "32 bits": Mode32, "16 bits": Mode16),
    family!("ARM", ARM, Both, "ARM": Arm, "Thumb": Thumb, "ARMv8": Arm + V8,
        "Thumb v8": Thumb + V8, "Cortex-M": Thumb + MClass),
    family!("AArch64", ARM64, Both, "64 bits": Arm),
    family!("MIPS", MIPS, Both, "32 bits": Mips32, "64 bits": Mips64, "MIPS II": Mips2,
        "MIPS III": Mips3, "MIPS32r6": Mips32R6, "microMIPS": Mips32 + Micro),
    family!("PowerPC", PPC, Both, "32 bits": Mode32, "64 bits": Mode64, "QPX": Qpx),
    family!("SPARC", SPARC, Big, "Standard": Default, "V9": V9),
    family!("SystemZ", SYSZ, Big, "Standard": Default),
    family!("XCore", XCORE, Little, "Standard": Default),
    family!("M68K", M68K, Big, "68000": M68k000, "68010": M68k010, "68020": M68k020,
        "68030": M68k030, "68040": M68k040),
    family!("TMS320C64x", TMS320C64X, Big, "Standard": Default),
    family!("M680X", M680X, Big, "6301": M680x6301, "6309": M680x6309,
        "6800": M680x6800, "6801": M680x6801, "6805": M680x6805, "6808": M680x6808,
        "6809": M680x6809, "6811": M680x6811, "CPU12": M680xCpu12, "HCS08": M680xHcs08),
    family!("EVM", EVM, Big, "EVM": Default),
    additional!("WebAssembly", 0, Little, "WASM"),
    family!("RISC-V", RISCV, Little, "RV32": RiscV32, "RV64": RiscV64,
        "RV32C": RiscV32 + RiscVC, "RV64C": RiscV64 + RiscVC),
    family!("MOS 65xx", MOS65XX, Little, "6502": Mos65xx6502, "65C02": Mos65xx65c02,
        "W65C02": Mos65xxW65c02, "65816 M": Mos65xx65816LongM,
        "65816 X": Mos65xx65816LongX, "65816 MX": Mos65xx65816LongMx),
    family!("BPF", BPF, Both, "Classic": Cbpf, "Extended": Ebpf),
    family!("SuperH", SH, Both, "SH2": Sh2, "SH2A": Sh2a, "SH3": Sh3, "SH4": Sh4, "SH4A": Sh4a),
    family!("TriCore", TRICORE, Little, "1.1.0": TriCore110, "1.2.0": TriCore120, "1.3.0": TriCore130,
        "1.3.1": TriCore131, "1.6.0": TriCore160, "1.6.1": TriCore161, "1.6.2": TriCore162),
    additional!("Alpha", 1, Both, "Alpha"),
    additional!("HPPA", 2, Both, "HP/PA 1.1", "HP/PA 2.0", "HP/PA 2.0 wide"),
    additional!("LoongArch", 3, Little, "64 bits", "32 bits"),
    additional!("Xtensa", 4, Little, "ESP32", "ESP32-S2", "ESP8266"),
    additional!("ARC", 5, Little, "ARC"),
];

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Target {
    pub family: usize,
    pub mode: usize,
    pub syntax: usize,
    pub big: bool,
}

impl Target {
    pub fn architecture(self) -> &'static Family {
        &FAMILIES[self.family]
    }
    pub fn label(self) -> String {
        let f = self.architecture();
        let order = if self.is_big() { "BE" } else { "LE" };
        format!(
            "{} · {} · {} · {order}",
            f.label,
            f.variants[self.mode].0,
            f.syntaxes()[self.syntax]
        )
    }
    pub fn is_big(self) -> bool {
        match self.architecture().order {
            Order::Big => true,
            Order::Little => false,
            Order::Both => self.big,
        }
    }
    pub(super) fn open(self) -> io::Result<Engine> {
        let invalid =
            || io::Error::other(tr("Combinaison d’architecture, mode ou syntaxe inconnue"));
        let f = FAMILIES.get(self.family).ok_or_else(invalid)?;
        let &(_, mode, extra) = f.variants.get(self.mode).ok_or_else(invalid)?;
        if self.syntax >= f.syntaxes().len() {
            return Err(invalid());
        }
        let arch = match f.arch {
            Backend::Native(arch) => arch,
            Backend::Extra(id) => {
                return extra::Decoder::new(id, self.mode, self.is_big()).map(Engine::Extra);
            }
        };
        let endian = (f.order == Order::Both).then_some(if self.big {
            Endian::Big
        } else {
            Endian::Little
        });
        let error = |e| io::Error::other(format!("{} · {e}", self.label()));
        let mut cs = Capstone::new_raw(arch, mode, extra.into_iter(), endian).map_err(error)?;
        if self.syntax != 0 {
            let syntax = match (arch, self.syntax) {
                (Arch::X86, 1) => Syntax::Att,
                (Arch::X86, 2) => Syntax::Masm,
                _ => Syntax::NoRegName,
            };
            cs.set_syntax(syntax).map_err(error)?;
        }
        Ok(Engine::Native(cs))
    }
}
