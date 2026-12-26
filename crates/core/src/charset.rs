//! Jeux de caractères partagés entre lecture, écriture et recherche.
use encoding_rs::{self as rs, DecoderResult, EncoderResult};

enum Codec {
    Ibm037,
    Oem(&'static [u16; 128]),
    Turkish,
    Tis,
    Standard(&'static rs::Encoding),
}
use Codec::*;

macro_rules! pages {
    ($($id:ident, $name:literal, $codec:expr;)*) => {
        #[derive(Clone,Copy,Debug,PartialEq,Eq)]
        pub enum Page { $($id,)* }
        impl Page {
            pub const ALL: &'static [Page]=&[$(Self::$id,)*];
            pub fn name(self)->&'static str {
                match self {$(Self::$id=>$name,)*}
            }
            fn codec(self)->Codec{
                match self {$(Self::$id=>$codec,)*}
            }
        }
    }
}

pages! {
    Ansi, "ANSI · Windows-1252", Standard(rs::WINDOWS_1252);
    Dos, "OEM · IBM 437", Oem(&DOS);
    DosLatin, "OEM · IBM 850", Oem(&DOS_LATIN);
    Ebcdic, "EBCDIC 037", Ibm037;
    Mac, "Macintosh", Standard(rs::MACINTOSH);
    Arabic, "Windows-1256 · Arabe", Standard(rs::WINDOWS_1256);
    ArabicIso, "ISO-8859-6 · Arabe", Standard(rs::ISO_8859_6);
    Baltic, "Windows-1257 · Balte", Standard(rs::WINDOWS_1257);
    BalticIso, "ISO-8859-13 · Balte", Standard(rs::ISO_8859_13);
    Baltic4, "ISO-8859-4 · Balte", Standard(rs::ISO_8859_4);
    Gb18030, "GB18030 · Chinois simplifié", Standard(rs::GB18030);
    Gbk, "GBK · Chinois simplifié", Standard(rs::GBK);
    Big5, "Big5 · Chinois traditionnel", Standard(rs::BIG5);
    Cyrillic, "Windows-1251 · Cyrillique", Standard(rs::WINDOWS_1251);
    Koi8R, "KOI8-R · Russe", Standard(rs::KOI8_R);
    Koi8U, "KOI8-U · Ukrainien", Standard(rs::KOI8_U);
    CyrillicIso, "ISO-8859-5 · Cyrillique", Standard(rs::ISO_8859_5);
    Central, "Windows-1250 · Europe centrale", Standard(rs::WINDOWS_1250);
    CentralIso, "ISO-8859-2 · Europe centrale", Standard(rs::ISO_8859_2);
    Greek, "Windows-1253 · Grec", Standard(rs::WINDOWS_1253);
    GreekIso, "ISO-8859-7 · Grec", Standard(rs::ISO_8859_7);
    Hebrew, "Windows-1255 · Hébreu", Standard(rs::WINDOWS_1255);
    HebrewIso, "ISO-8859-8 · Hébreu", Standard(rs::ISO_8859_8);
    ShiftJis, "Shift_JIS · Japonais", Standard(rs::SHIFT_JIS);
    EucJp, "EUC-JP · Japonais", Standard(rs::EUC_JP);
    Korean, "EUC-KR · Coréen", Standard(rs::EUC_KR);
    Tis620, "TIS-620 · Thaï", Tis;
    Thai, "Windows-874 · Thaï", Standard(rs::WINDOWS_874);
    TurkishWin, "Windows-1254 · Turc", Standard(rs::WINDOWS_1254);
    TurkishIso, "ISO-8859-9 · Turc", Turkish;
    Vietnamese, "Windows-1258 · Vietnamien", Standard(rs::WINDOWS_1258);
}

impl Page {
    pub fn multibyte(self) -> bool {
        matches!(
            self,
            Self::Gb18030 | Self::Gbk | Self::Big5 | Self::ShiftJis | Self::EucJp | Self::Korean
        )
    }
    pub fn width(self, lead: u8, next: Option<u8>) -> usize {
        if self == Self::Gb18030
            && matches!(lead, 0x81..=0xFE)
            && next.is_some_and(|b| b.is_ascii_digit())
        {
            return 4;
        }
        match (self, lead) {
            (Self::EucJp, 0x8F) => 3,
            (Self::EucJp, 0x8E | 0xA1..=0xFE)
            | (Self::ShiftJis, 0x81..=0x9F | 0xE0..=0xFC)
            | (Self::Gb18030 | Self::Gbk | Self::Big5 | Self::Korean, 0x81..=0xFE) => 2,
            _ => 1,
        }
    }
    pub fn decode(self, bytes: &[u8]) -> Option<char> {
        let b = *bytes.first()?;
        if bytes.len() != self.width(b, bytes.get(1).copied()) {
            return None;
        }
        if b < 128 && self != Self::Ebcdic {
            return Some(b as char);
        }
        match self.codec() {
            Tis => match b {
                0x80..=0x9F => Some(b as char),
                0xA1..=0xDA | 0xDF..=0xFB => char::from_u32(0xE01 + (b - 0xA1) as u32),
                _ => None,
            },
            Ibm037 => Some(crate::ebcdic::decode(b)),
            Oem(page) => char::from_u32(page[(b - 128) as usize] as u32),
            Turkish => Some(match b {
                0xD0 => 'Ğ',
                0xDD => 'İ',
                0xDE => 'Ş',
                0xF0 => 'ğ',
                0xFD => 'ı',
                0xFE => 'ş',
                _ => b as char,
            }),
            Standard(codec) => {
                let mut out = [0; 12];
                let (result, n, written) = codec
                    .new_decoder_without_bom_handling()
                    .decode_to_utf8_without_replacement(bytes, &mut out, true);
                if n != bytes.len() || result != DecoderResult::InputEmpty {
                    return None;
                }
                let mut it = std::str::from_utf8(&out[..written]).ok()?.chars();
                let c = it.next()?;
                it.next().is_none().then_some(c)
            }
        }
    }
    pub fn encode(self, c: char, buf: &mut [u8; 4]) -> Option<usize> {
        if self != Self::Ebcdic && c.is_ascii() {
            buf[0] = c as u8;
            return Some(1);
        }
        buf[0] = match self.codec() {
            Tis => match c as u32 {
                0x80..=0x9F => c as u8,
                0xE01..=0xE3A | 0xE3F..=0xE5B => 0xA1 + (c as u32 - 0xE01) as u8,
                _ => return None,
            },
            Ibm037 => crate::ebcdic::encode(c)?,
            Oem(page) => (page.iter().position(|&n| n as u32 == c as u32)? + 128) as u8,
            Turkish => match c {
                'Ğ' => 0xD0,
                'İ' => 0xDD,
                'Ş' => 0xDE,
                'ğ' => 0xF0,
                'ı' => 0xFD,
                'ş' => 0xFE,
                'Ð' | 'Ý' | 'Þ' | 'ð' | 'ý' | 'þ' => return None,
                _ => u8::try_from(c as u32).ok()?,
            },
            Standard(codec) => {
                let mut input = [0; 4];
                let text = c.encode_utf8(&mut input);
                let (result, read, written) = codec
                    .new_encoder()
                    .encode_from_utf8_without_replacement(text, buf, true);
                if read != text.len()
                    || result != EncoderResult::InputEmpty
                    || self.decode(&buf[..written]) != Some(c)
                {
                    return None;
                }
                return Some(written);
            }
        };
        Some(1)
    }
}
const DOS: [u16; 128] = [
    0x00C7, 0x00FC, 0x00E9, 0x00E2, 0x00E4, 0x00E0, 0x00E5, 0x00E7, 0x00EA, 0x00EB, 0x00E8, 0x00EF,
    0x00EE, 0x00EC, 0x00C4, 0x00C5, 0x00C9, 0x00E6, 0x00C6, 0x00F4, 0x00F6, 0x00F2, 0x00FB, 0x00F9,
    0x00FF, 0x00D6, 0x00DC, 0x00A2, 0x00A3, 0x00A5, 0x20A7, 0x0192, 0x00E1, 0x00ED, 0x00F3, 0x00FA,
    0x00F1, 0x00D1, 0x00AA, 0x00BA, 0x00BF, 0x2310, 0x00AC, 0x00BD, 0x00BC, 0x00A1, 0x00AB, 0x00BB,
    0x2591, 0x2592, 0x2593, 0x2502, 0x2524, 0x2561, 0x2562, 0x2556, 0x2555, 0x2563, 0x2551, 0x2557,
    0x255D, 0x255C, 0x255B, 0x2510, 0x2514, 0x2534, 0x252C, 0x251C, 0x2500, 0x253C, 0x255E, 0x255F,
    0x255A, 0x2554, 0x2569, 0x2566, 0x2560, 0x2550, 0x256C, 0x2567, 0x2568, 0x2564, 0x2565, 0x2559,
    0x2558, 0x2552, 0x2553, 0x256B, 0x256A, 0x2518, 0x250C, 0x2588, 0x2584, 0x258C, 0x2590, 0x2580,
    0x03B1, 0x00DF, 0x0393, 0x03C0, 0x03A3, 0x03C3, 0x00B5, 0x03C4, 0x03A6, 0x0398, 0x03A9, 0x03B4,
    0x221E, 0x03C6, 0x03B5, 0x2229, 0x2261, 0x00B1, 0x2265, 0x2264, 0x2320, 0x2321, 0x00F7, 0x2248,
    0x00B0, 0x2219, 0x00B7, 0x221A, 0x207F, 0x00B2, 0x25A0, 0x00A0,
];
const DOS_LATIN: [u16; 128] = [
    0x00C7, 0x00FC, 0x00E9, 0x00E2, 0x00E4, 0x00E0, 0x00E5, 0x00E7, 0x00EA, 0x00EB, 0x00E8, 0x00EF,
    0x00EE, 0x00EC, 0x00C4, 0x00C5, 0x00C9, 0x00E6, 0x00C6, 0x00F4, 0x00F6, 0x00F2, 0x00FB, 0x00F9,
    0x00FF, 0x00D6, 0x00DC, 0x00F8, 0x00A3, 0x00D8, 0x00D7, 0x0192, 0x00E1, 0x00ED, 0x00F3, 0x00FA,
    0x00F1, 0x00D1, 0x00AA, 0x00BA, 0x00BF, 0x00AE, 0x00AC, 0x00BD, 0x00BC, 0x00A1, 0x00AB, 0x00BB,
    0x2591, 0x2592, 0x2593, 0x2502, 0x2524, 0x00C1, 0x00C2, 0x00C0, 0x00A9, 0x2563, 0x2551, 0x2557,
    0x255D, 0x00A2, 0x00A5, 0x2510, 0x2514, 0x2534, 0x252C, 0x251C, 0x2500, 0x253C, 0x00E3, 0x00C3,
    0x255A, 0x2554, 0x2569, 0x2566, 0x2560, 0x2550, 0x256C, 0x00A4, 0x00F0, 0x00D0, 0x00CA, 0x00CB,
    0x00C8, 0x0131, 0x00CD, 0x00CE, 0x00CF, 0x2518, 0x250C, 0x2588, 0x2584, 0x00A6, 0x00CC, 0x2580,
    0x00D3, 0x00DF, 0x00D4, 0x00D2, 0x00F5, 0x00D5, 0x00B5, 0x00FE, 0x00DE, 0x00DA, 0x00DB, 0x00D9,
    0x00FD, 0x00DD, 0x00AF, 0x00B4, 0x00AD, 0x00B1, 0x2017, 0x00BE, 0x00B6, 0x00A7, 0x00F7, 0x00B8,
    0x00B0, 0x00A8, 0x00B7, 0x00B9, 0x00B3, 0x00B2, 0x25A0, 0x00A0,
];

#[cfg(test)]
mod tests {
    use super::Page::{self, *};
    #[test]
    fn known_codes_and_return_to_original_bytes() {
        let cases: &[(Page, char, &[u8])] = &[
            (Ansi, '€', &[0x80]),
            (Dos, '░', &[0xB0]),
            (DosLatin, 'ø', &[0x9B]),
            (Ebcdic, 'é', &[0x51]),
            (Mac, 'Ω', &[0xBD]),
            (Arabic, 'ش', &[0xD4]),
            (ArabicIso, 'ش', &[0xD4]),
            (Baltic, 'ž', &[0xFE]),
            (BalticIso, 'ž', &[0xFE]),
            (Baltic4, 'ž', &[0xBE]),
            (Gb18030, '𠀀', &[0x95, 0x32, 0x82, 0x36]),
            (Gbk, '简', &[0xBC, 0xF2]),
            (Big5, '體', &[0xC5, 0xE9]),
            (Cyrillic, 'Я', &[0xDF]),
            (Koi8R, 'Я', &[0xF1]),
            (Koi8U, 'ї', &[0xA7]),
            (CyrillicIso, 'Я', &[0xCF]),
            (Central, 'č', &[0xE8]),
            (CentralIso, 'č', &[0xE8]),
            (Greek, 'Ω', &[0xD9]),
            (GreekIso, 'Ω', &[0xD9]),
            (Hebrew, 'ת', &[0xFA]),
            (HebrewIso, 'ת', &[0xFA]),
            (ShiftJis, '本', &[0x96, 0x7B]),
            (EucJp, '本', &[0xCB, 0xDC]),
            (Korean, '한', &[0xC7, 0xD1]),
            (Tis620, 'ก', &[0xA1]),
            (Thai, 'ก', &[0xA1]),
            (TurkishWin, 'ğ', &[0xF0]),
            (TurkishIso, 'ğ', &[0xF0]),
            (Vietnamese, 'Đ', &[0xD0]),
        ];
        assert_eq!(cases.len(), Page::ALL.len());
        for &(page, c, bytes) in cases {
            assert_eq!(page.decode(bytes), Some(c), "{}", page.name());
            let mut out = [0; 4];
            let n = page.encode(c, &mut out).unwrap();
            assert_eq!(&out[..n], bytes, "{}", page.name());
            assert_eq!(page.encode('🛰', &mut out).is_some(), page == Gb18030);
        }
    }
    #[test]
    fn incomplete_multibyte_sequences_are_rejected() {
        for p in [ShiftJis, Big5, Gbk, EucJp, Korean] {
            assert_eq!(p.decode(&[0xE2]), None);
            assert_eq!(p.decode(&[0xE2, 0x20]), None);
        }
        assert_eq!(EucJp.decode(&[0x8F, 0xB0]), None);
        assert_eq!(ShiftJis.decode(&[0xB6]), Some('ｶ'));
    }
}
