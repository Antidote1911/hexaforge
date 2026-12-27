//! Documents shown by the tour. They live in memory and are discarded with it.
use super::*;
use hexaforge_models::language::Language;

pub(super) const CODE: &str = include_str!("../../../../examples/formatting/capteurs.cpp");
const TEMPLATE: &str = include_str!("../../../../examples/models/bitmap.bt");
const SCRIPT: &str = include_str!("../../../../examples/scripts/ligne.1sc");
const PROGRAM: &[u8] = include_bytes!("../../../../examples/instructions/somme.bin");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Sample {
    Code,
    /// The same code, open for editing.
    Draft,
    /// The same code after a few changes, to be compared.
    Revised,
    /// Text, empty bytes, a gradient, a drawing and noise, one after the other.
    Memory,
    Bitmap,
    Template,
    Program,
    Script,
}

/// Inside a regular hexagon of the given height, centered on the origin.
fn hexagon(x: f32, y: f32, radius: f32) -> bool {
    let (x, y) = (x.abs(), y.abs());
    x <= radius * 0.866 && y + x * 0.577 <= radius
}

fn memory() -> Vec<u8> {
    const ROW: usize = 96;
    let mut data: Vec<u8> = CODE.bytes().cycle().take(ROW * 24).collect();
    data.resize(data.len() + ROW * 10, 0);
    for y in 0..16 {
        data.extend((0..ROW).map(|x| ((x + y) * 255 / (ROW + 16)) as u8));
    }
    for y in 0..64 {
        data.extend((0..ROW).map(|x| {
            let (x, y) = (x as f32 - 47.5, y as f32 - 31.5);
            match (hexagon(x, y, 29.), hexagon(x, y, 18.)) {
                (true, false) => 235,
                (_, true) => 120,
                _ => 16,
            }
        }));
    }
    // Reproducible noise, as in compressed or encrypted data.
    let mut state = 0x9E37_79B9_u32;
    data.extend((0..ROW * 40).map(|_| {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        (state >> 11) as u8
    }));
    data
}

fn bitmap() -> Vec<u8> {
    const SIDE: u32 = 64;
    let size = SIDE * SIDE * 3;
    let mut data = b"BM".to_vec();
    for value in [54 + size, 0, 54, 40, SIDE, SIDE] {
        data.extend(value.to_le_bytes());
    }
    data.extend(1_u16.to_le_bytes());
    data.extend(24_u16.to_le_bytes());
    for value in [0, size, 2835, 2835, 0, 0] {
        data.extend(value.to_le_bytes());
    }
    for y in 0..SIDE {
        for x in 0..SIDE {
            let inside = hexagon(x as f32 - 31.5, y as f32 - 31.5, 28.);
            data.extend(if inside { [40, 170, 250] } else { [60, 40, 30] });
        }
    }
    data
}

impl Sample {
    fn name(self) -> &'static str {
        match self {
            Self::Code | Self::Draft => "capteurs.cpp",
            Self::Revised => "capteurs-v2.cpp",
            Self::Memory => "memoire.bin",
            Self::Bitmap => "hexagone.bmp",
            Self::Template => "bitmap.bt",
            Self::Program => "somme.bin",
            Self::Script => "ligne.1sc",
        }
    }
    pub fn tab(self) -> Tab {
        let bytes = match self {
            Self::Code | Self::Draft => CODE.into(),
            Self::Revised => CODE
                .replacen("uint32_t", "uint16_t", 1)
                .replacen("valeur", "mesure", 1)
                .into(),
            Self::Memory => memory(),
            Self::Bitmap => bitmap(),
            Self::Template => TEMPLATE.into(),
            Self::Program => PROGRAM.to_vec(),
            Self::Script => SCRIPT.into(),
        };
        let access = if self == Self::Draft {
            Access::Resizable
        } else {
            Access::ReadOnly
        };
        let mut tab = Tab {
            doc: Document::from_bytes(bytes, access),
            alias: self.name().into(),
            language: (self == Self::Template).then_some(Language::Template),
            ..Default::default()
        };
        if matches!(self, Self::Code | Self::Draft | Self::Revised) {
            tab.text.set_syntax(Syntax::Cpp);
            tab.cursor.select(WORD);
        }
        tab
    }
}
