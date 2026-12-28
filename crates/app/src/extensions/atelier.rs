//! One example module built entirely against the public interface.
use crate::interface::tr;
use hexaforge_extensions::v1::*;
use std::{fmt::Write, io, sync::Arc};

fn error(message: &'static str) -> io::Error {
    io::Error::other(message)
}

pub(super) fn module() -> Module {
    Module {
        id: "hexaforge.atelier",
        api: API,
        entries: vec![
            Entry {
                id: "atelier.q8",
                label: "Virgule fixe signée",
                description: "Lit les deux octets au curseur aux formats Q8.8 et Q1.15.",
                argument: None,
                feature: Feature::Inspector(Arc::new(Fixed)),
            },
            Entry {
                id: "atelier.serie",
                label: "Plus longue répétition",
                description: "Repère la première série maximale d’octets identiques.",
                argument: None,
                feature: Feature::Command(Arc::new(Longest)),
            },
            Entry {
                id: "atelier.bits",
                label: "Plan de bits",
                description: "Une ligne par bloc de 32 octets. Le bit de poids fort apparaît à gauche.",
                argument: None,
                feature: Feature::Renderer(Arc::new(Bits)),
            },
            Entry {
                id: "atelier.repartition",
                label: "Répartition par préfixe",
                description: "Regroupe les octets selon leur premier chiffre hexadécimal.",
                argument: None,
                feature: Feature::View(Arc::new(Distribution)),
            },
            Entry {
                id: "atelier.transitions",
                label: "Changements de valeur",
                description: "Calcule la proportion de voisins dont les valeurs diffèrent.",
                argument: None,
                feature: Feature::Calculation(Arc::new(Transitions)),
            },
            Entry {
                id: "atelier.rust",
                label: "Tableau Rust",
                description: "Convertit les octets en une expression &[0x00, 0xFF] ou relit cette syntaxe.",
                argument: None,
                feature: Feature::Format(Arc::new(RustBytes)),
            },
            Entry {
                id: "atelier.rampe",
                label: "Rampe de 00 à FF",
                description: "Produit une séquence cyclique. Indiquez sa taille en octets ou laissez vide pour 256.",
                argument: Some("Taille en octets"),
                feature: Feature::Source(Arc::new(Ramp)),
            },
        ],
    }
}

struct Ramp;
struct Sequence(u64);
impl Provider for Ramp {
    fn open(&self, argument: &str) -> io::Result<Box<dyn Source>> {
        let n = if argument.trim().is_empty() {
            256
        } else {
            argument
                .trim()
                .parse::<u64>()
                .map_err(|_| error("Nombre d’octets attendu"))?
        };
        Ok(Box::new(Sequence(n)))
    }
}
impl Source for Sequence {
    fn size(&self) -> u64 {
        self.0
    }
    fn read_at(&self, offset: u64, dest: &mut [u8]) -> io::Result<()> {
        if offset
            .checked_add(dest.len() as u64)
            .is_none_or(|end| end > self.0)
        {
            return Err(error(tr("Lecture au-delà de la rampe")));
        }
        for (i, b) in dest.iter_mut().enumerate() {
            *b = (offset + i as u64) as u8;
        }
        Ok(())
    }
}

struct Fixed;
impl Inspector for Fixed {
    fn width(&self) -> usize {
        2
    }
    fn inspect(&self, input: &mut Input<'_>) -> io::Result<Vec<Reading>> {
        let pair = input
            .bytes
            .try_into()
            .map_err(|_| error("Deux octets nécessaires au curseur"))?;
        let n = if input.big_endian {
            i16::from_be_bytes(pair)
        } else {
            i16::from_le_bytes(pair)
        };
        Ok([("Q8.8", 256.), ("Q1.15", 32768.)]
            .into_iter()
            .map(|(name, scale)| Reading {
                label: name.into(),
                value: (f64::from(n) / scale).to_string(),
                range: 0..2,
            })
            .collect())
    }
}
struct Longest;
impl Command for Longest {
    fn execute(&self, input: &mut Input<'_>) -> io::Result<Effect> {
        if input.bytes.is_empty() {
            return Err(error(tr("Plage vide")));
        }
        let mut best = 0..1;
        let mut start = 0;
        for i in 1..input.bytes.len() {
            if i.is_multiple_of(65536) {
                input.checkpoint(i as u64, input.bytes.len() as u64)?;
            }
            if input.bytes[i] != input.bytes[start] {
                start = i;
            }
            if i + 1 - start > best.len() {
                best = start..i + 1;
            }
        }
        Ok(Effect::Select(best))
    }
}
struct Bits;
impl Renderer for Bits {
    fn render(&self, input: &mut Input<'_>) -> io::Result<Image> {
        if !(1..=65536).contains(&input.bytes.len()) {
            return Err(error("Sélectionnez entre 1 octet et 64 Kio"));
        }
        let width = input.bytes.len().min(32) * 8;
        let height = input.bytes.len().div_ceil(32);
        let mut rgba = vec![0; 4 * width * height];
        for (value, pixels) in input.bytes.iter().zip(rgba.as_chunks_mut::<32>().0) {
            for (bit, pixel) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let on = value & (0x80 >> bit) != 0;
                pixel.copy_from_slice(if on {
                    &[101, 216, 195, 255]
                } else {
                    &[23, 42, 63, 255]
                });
            }
        }
        Ok(Image {
            width,
            height,
            rgba,
        })
    }
}
struct Distribution;
impl View for Distribution {
    fn build(&self, input: &mut Input<'_>) -> io::Result<Table> {
        let mut groups = [0u64; 16];
        for b in input.bytes {
            groups[usize::from(b >> 4)] += 1;
        }
        Ok(Table {
            columns: vec!["Intervalle".into(), "Octets".into(), "%".into()],
            rows: groups
                .into_iter()
                .enumerate()
                .map(|(i, n)| {
                    vec![
                        format!("{i:X}0 – {i:X}F"),
                        n.to_string(),
                        format!("{:.2}", n as f64 * 100. / input.bytes.len().max(1) as f64),
                    ]
                })
                .collect(),
        })
    }
}
struct Transitions;
impl Calculation for Transitions {
    fn compute(&self, input: &mut Input<'_>) -> io::Result<Measurement> {
        let pairs = input.bytes.windows(2);
        let total = pairs.len();
        if total == 0 {
            return Err(error("Deux octets nécessaires au calcul"));
        }
        let changes = pairs.filter(|pair| pair[0] != pair[1]).count();
        Ok(Measurement {
            value: format!("{:.3}", 100. * changes as f64 / total as f64),
            unit: "%".into(),
        })
    }
}

struct RustBytes;
impl Format for RustBytes {
    fn encode(&self, input: &mut Input<'_>) -> io::Result<String> {
        let mut s = String::from("&[");
        for (i, b) in input.bytes.iter().enumerate() {
            if i.is_multiple_of(65536) {
                input.checkpoint(i as u64, input.bytes.len() as u64)?;
            }
            if i > 0 {
                s.push_str(if i % 16 == 0 { ",\n  " } else { ", " });
            }
            let _ = write!(s, "0x{b:02X}");
        }
        s.push(']');
        Ok(s)
    }
    fn decode(&self, input: &mut Input<'_>) -> io::Result<Vec<u8>> {
        let bad = || error("Tableau attendu sous la forme &[0x00, 0xFF]");
        let raw = std::str::from_utf8(input.bytes).map_err(|_| bad())?.trim();
        let body = raw
            .strip_prefix("&[")
            .and_then(|v| v.strip_suffix(']'))
            .ok_or_else(bad)?
            .trim();
        if body.is_empty() {
            return Ok(vec![]);
        }
        body.strip_suffix(',')
            .unwrap_or(body)
            .split(',')
            .map(|word| {
                let hex = word
                    .trim()
                    .strip_prefix("0x")
                    .filter(|h| h.len() == 2 && h.bytes().all(|b| b.is_ascii_hexdigit()))
                    .ok_or_else(bad)?;
                u8::from_str_radix(hex, 16).map_err(|_| bad())
            })
            .collect()
    }
}

pub(super) fn pairs() -> Entry {
    Entry {
        id: "atelier.paires",
        label: "Paires d’octets fréquentes",
        description: "Les 16 paires consécutives les plus fréquentes, avec chevauchements. Les égalités sont départagées par ordre des octets.",
        argument: None,
        feature: Feature::View(Arc::new(Pairs)),
    }
}

struct Pairs;
impl View for Pairs {
    fn build(&self, input: &mut Input<'_>) -> io::Result<Table> {
        if input.bytes.len() < 2 {
            return Err(error("Deux octets nécessaires au calcul"));
        }
        let mut counts = vec![0u32; 1 << 16];
        for (i, pair) in input.bytes.windows(2).enumerate() {
            if i.is_multiple_of(65536) {
                input.checkpoint(i as u64, input.bytes.len() as u64)?;
            }
            counts[u16::from_be_bytes([pair[0], pair[1]]) as usize] += 1;
        }
        let mut sorted: Vec<_> = counts
            .into_iter()
            .enumerate()
            .filter(|(_, count)| *count > 0)
            .collect();
        sorted.sort_unstable_by_key(|&(key, count)| (std::cmp::Reverse(count), key));
        let rows = sorted
            .into_iter()
            .take(16)
            .map(|(key, n)| {
                vec![
                    format!("{:02X} {:02X}", key >> 8, key & 255),
                    n.to_string(),
                    format!("{:.2}", 100. * n as f64 / (input.bytes.len() - 1) as f64),
                ]
            })
            .collect();
        Ok(Table {
            columns: vec!["Octets".into(), "Occurrences".into(), "%".into()],
            rows,
        })
    }
}
