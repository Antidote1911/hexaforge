use super::Row;
use capstone::{Endian, prelude::*};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cpu {
    X86,
    X64,
    Arm,
    Thumb,
    Arm64,
}
use Cpu::*;

impl Cpu {
    const ALL: [Self; 5] = [X86, X64, Arm, Thumb, Arm64];
    fn name(self) -> &'static str {
        match self {
            X86 => "x86 32 bits",
            X64 => "x86 64 bits",
            Arm => "ARM 32 bits",
            Thumb => "Thumb",
            Arm64 => "ARM 64 bits",
        }
    }
    fn engine(self, big: bool, att: bool) -> capstone::CsResult<Capstone> {
        let endian = if big { Endian::Big } else { Endian::Little };
        match self {
            X86 | X64 => Capstone::new()
                .x86()
                .mode(if self == X64 {
                    arch::x86::ArchMode::Mode64
                } else {
                    arch::x86::ArchMode::Mode32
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
    fn decode(self, bytes: &[u8], address: u64, big: bool, att: bool) -> Option<(usize, String)> {
        if bytes.is_empty() {
            return None;
        }
        let cs = self.engine(big, att).ok()?;
        let decoded = cs.disasm_count(bytes, address, 1).ok()?;
        let ins = decoded.iter().next()?;
        let mut text = ins.mnemonic()?.to_owned();
        if let Some(args) = ins.op_str().filter(|s| !s.is_empty()) {
            text.push(' ');
            text.push_str(args);
        }
        Some((ins.bytes().len(), text))
    }
}
#[derive(Default)]
pub(super) struct Preview {
    key: Option<(Vec<u8>, u64, bool, bool)>,
    decoded: Vec<Row>,
    pub att: bool,
}
impl Preview {
    pub fn rows(&mut self, bytes: &[u8], address: u64, big: bool) -> Vec<Row> {
        let bytes = &bytes[..bytes.len().min(15)];
        if !self.key.as_ref().is_some_and(|(data, addr, b, a)| {
            data == bytes && *addr == address && *b == big && *a == self.att
        }) {
            self.decoded = Cpu::ALL
                .into_iter()
                .map(|cpu| {
                    let result = cpu.decode(bytes, address, big, self.att);
                    let width = result.as_ref().map_or(0, |(n, _)| *n);
                    Row::new(cpu.name(), width, result.map(|(_, v)| v))
                })
                .collect();
            self.key = Some((bytes.to_vec(), address, big, self.att));
        }
        self.decoded.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_instruction_only_even_with_trailing_bytes_or_unavailable_data() {
        let bytes = [0x89, 0xd8, 0x90];
        assert_eq!(
            X86.decode(&bytes, 0, false, false),
            Some((2, "mov eax, ebx".into()))
        );
        assert_eq!(
            X64.decode(&bytes, 0, true, false),
            Some((2, "mov eax, ebx".into()))
        );
        assert_eq!(
            X64.decode(&[0x90, 0x90], 0, false, false),
            Some((1, "nop".into()))
        );
        assert!(X64.decode(&[0x0F], 0, false, false).is_none());
        for cpu in Cpu::ALL {
            assert!(cpu.decode(&[], 0, false, false).is_none());
        }
    }
    #[test]
    fn thumb_and_arm_read_different_widths_and_both_endian_orders() {
        for (cpu, bytes) in [
            (Thumb, vec![0, 0xbf]),
            (Arm, vec![0, 0xf0, 0x20, 0xe3]),
            (Arm64, vec![0x1f, 0x20, 3, 0xd5]),
        ] {
            let expected = Some((bytes.len(), "nop".to_owned()));
            assert_eq!(cpu.decode(&bytes, 0, false, false), expected);
            assert_eq!(
                cpu.decode(
                    &bytes.iter().copied().rev().collect::<Vec<_>>(),
                    0,
                    true,
                    false
                ),
                expected
            );
            assert!(cpu.decode(&bytes[..1], 0, false, false).is_none());
        }
    }
    #[test]
    fn changes_to_syntax_and_bytes_invalidate_the_preview() {
        let mut p = Preview::default();
        let data = [0x89, 0xd8];
        assert_eq!(
            p.rows(&data, 0, false)[0].value.as_deref(),
            Some("mov eax, ebx")
        );
        p.att = true;
        assert_eq!(
            p.rows(&data, 0, false)[0].value.as_deref(),
            Some("movl %ebx, %eax")
        );
        assert_eq!(p.rows(&[0x90], 0, false)[0].width, 1);
        assert!(
            p.rows(&[], 0, false)
                .iter()
                .all(|r| r.value.is_none() && r.width == 0)
        );
    }
}
