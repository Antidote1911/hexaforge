use crate::language::tr;
use std::io;

/// Parameters use the normal (unreflected) polynomial, without the leading bit.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Crc {
    pub width: u8,
    pub polynomial: u64,
    pub initial: u64,
    pub reflect_in: bool,
    pub reflect_out: bool,
    pub xor_out: u64,
}

impl Crc {
    const fn new(
        width: u8,
        polynomial: u64,
        initial: u64,
        reflect_in: bool,
        reflect_out: bool,
        xor_out: u64,
    ) -> Self {
        Self {
            width,
            polynomial,
            initial,
            reflect_in,
            reflect_out,
            xor_out,
        }
    }
    pub const ARC: Self = Self::new(16, 0x8005, 0, true, true, 0);
    pub const CCITT: Self = Self::new(16, 0x1021, 0xffff, false, false, 0);
    pub const ISO: Self = Self::new(32, 0x04c11db7, 0xffffffff, true, true, 0xffffffff);
    /// Compute the numeric remainder using the same parameters as the file tool.
    pub fn checksum(self, bytes: &[u8]) -> io::Result<u64> {
        let mut register = Register::new(self)?;
        register.update(bytes);
        Ok(register.finish())
    }
    pub fn validate(self) -> io::Result<()> {
        if !(1..=64).contains(&self.width) {
            return Err(io::Error::other(tr(
                "Largeur du CRC attendue entre 1 et 64 bits",
            )));
        }
        let limit = u64::MAX >> (64 - self.width);
        if self.polynomial == 0 || (self.polynomial | self.initial | self.xor_out) > limit {
            return Err(io::Error::other(tr(
                "Polynôme nul ou paramètre hors largeur du CRC",
            )));
        }
        Ok(())
    }
}

pub const PROFILES: &[(&str, Crc)] = &[
    ("CRC-3/GSM", Crc::new(3, 3, 0, false, false, 7)),
    ("CRC-8/SMBUS", Crc::new(8, 7, 0, false, false, 0)),
    ("CRC-8/MAXIM-DOW", Crc::new(8, 0x31, 0, true, true, 0)),
    ("CRC-12/UMTS", Crc::new(12, 0x80f, 0, false, true, 0)),
    ("CRC-16/ARC", Crc::ARC),
    ("CRC-16/CCITT-FALSE", Crc::CCITT),
    (
        "CRC-16/IBM-SDLC",
        Crc::new(16, 0x1021, 0xffff, true, true, 0xffff),
    ),
    ("CRC-16/KERMIT", Crc::new(16, 0x1021, 0, true, true, 0)),
    ("CRC-16/MODBUS", Crc::new(16, 0x8005, 0xffff, true, true, 0)),
    ("CRC-16/XMODEM", Crc::new(16, 0x1021, 0, false, false, 0)),
    ("CRC-32/ISO-HDLC", Crc::ISO),
    (
        "CRC-32/ISCSI",
        Crc::new(32, 0x1edc6f41, 0xffffffff, true, true, 0xffffffff),
    ),
    (
        "CRC-32/MPEG-2",
        Crc::new(32, 0x04c11db7, 0xffffffff, false, false, 0),
    ),
    (
        "CRC-64/ECMA-182",
        Crc::new(64, 0x42f0e1eba9ea3693, 0, false, false, 0),
    ),
    (
        "CRC-64/XZ",
        Crc::new(64, 0x42f0e1eba9ea3693, u64::MAX, true, true, u64::MAX),
    ),
];

pub(super) struct Register {
    params: Crc,
    table: Box<[u64; 256]>,
    state: u64,
}

impl Register {
    pub(super) fn width(&self) -> u8 {
        self.params.width
    }
    pub(super) fn new(params: Crc) -> io::Result<Self> {
        params.validate()?;
        // Align the register to the most significant bit even for sub-byte CRCs.
        let shift = 64 - params.width;
        let poly = params.polynomial << shift;
        let table = Box::new(std::array::from_fn(|i| {
            let mut r = (i as u64) << 56;
            for _ in 0..8 {
                r = (r << 1) ^ if r >> 63 != 0 { poly } else { 0 };
            }
            r
        }));
        Ok(Self {
            params,
            table,
            state: params.initial << shift,
        })
    }
    pub(super) fn update(&mut self, data: &[u8]) {
        for &b in data {
            let byte = if self.params.reflect_in {
                b.reverse_bits()
            } else {
                b
            };
            self.state = (self.state << 8) ^ self.table[((self.state >> 56) as u8 ^ byte) as usize];
        }
    }
    pub(super) fn finish(self) -> u64 {
        let v = if self.params.reflect_out {
            self.state.reverse_bits()
        } else {
            self.state >> (64 - self.params.width)
        };
        v ^ self.params.xor_out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn published_checks() {
        // Check values for "123456789" from the CRC RevEng catalogue.
        let checks = [
            0x4,
            0xf4,
            0xa1,
            0xdaf,
            0xbb3d,
            0x29b1,
            0x906e,
            0x2189,
            0x4b37,
            0x31c3,
            0xcbf43926,
            0xe3069283,
            0x0376e6e7,
            0x6c40df5f0b497347,
            0x995dc9bbdf1939fa,
        ];
        assert_eq!(checks.len(), PROFILES.len());
        for (&(name, params), check) in PROFILES.iter().zip(checks) {
            let mut r = Register::new(params).unwrap();
            r.update(b"123");
            r.update(b"456789");
            assert_eq!(r.finish(), check, "{name}");
        }
    }
    #[test]
    fn reject_invalid_width_and_oversized_parameters() {
        for width in [0, 3, 65, 255] {
            assert!(Register::new(Crc { width, ..Crc::ISO }).is_err());
        }
        assert!(
            Register::new(Crc {
                xor_out: 65536,
                ..Crc::ARC
            })
            .is_err()
        );
    }
}
