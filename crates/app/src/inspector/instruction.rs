use super::Row;
#[cfg(test)]
use Cpu::*;
use hexaforge_editor::inspector::instruction::Cpu;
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
            self.decoded = Cpu::PREVIEWS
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
        for cpu in Cpu::PREVIEWS {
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
