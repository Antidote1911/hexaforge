//! Play only a user-selected, bounded span of PCM, on explicit request.
mod output;

use super::*;
use hexaforge_editor::inspector::{Kind, Number};

const FORMATS: &[(&str, Kind)] = &[
    ("UInt8", Kind::Uint(1)),
    ("Int8", Kind::Int(1)),
    ("Int16", Kind::Int(2)),
    ("Int24", Kind::Int(3)),
    ("Int32", Kind::Int(4)),
    ("Float32", Kind::Float(4)),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Pcm {
    kind: Kind,
    big: bool,
    stereo: bool,
    rate: u32,
    start: u64,
    seconds: u32,
    volume: u8,
}

impl Pcm {
    fn stride(self) -> u64 {
        self.kind.width(&[]) as u64 * if self.stereo { 2 } else { 1 }
    }

    fn span(self, range: &Range<u64>) -> io::Result<Range<u64>> {
        if !(1000..=192000).contains(&self.rate)
            || !(1..=30).contains(&self.seconds)
            || self.volume > 100
            || !FORMATS.iter().any(|(_, k)| *k == self.kind)
        {
            return Err(io::Error::other(tr("Réglages audio hors limites.")));
        }
        let stride = self.stride();
        if range.is_empty() || !(range.end - range.start).is_multiple_of(stride) {
            return Err(io::Error::other(tr(
                "Trame PCM incomplète. Vérifiez le type et le nombre de canaux.",
            )));
        }
        let start = self
            .start
            .checked_mul(stride)
            .and_then(|v| range.start.checked_add(v))
            .filter(|&p| p < range.end)
            .ok_or_else(|| io::Error::other(tr("Début de lecture hors du champ.")))?;
        let limit = (self.rate as u64 * self.seconds as u64).min(2_000_000);
        Ok(start..start.saturating_add(limit * stride).min(range.end))
    }

    fn value(self, bytes: &[u8]) -> io::Result<f32> {
        let v = match self.kind.number(bytes, self.big) {
            Some(Number::Integer(v)) if self.kind == Kind::Uint(1) => (v - 128) as f32 / 128.,
            Some(Number::Integer(v)) => v as f32 / (1u64 << (self.kind.width(&[]) * 8 - 1)) as f32,
            Some(Number::Single(f)) if f.is_finite() => f.clamp(-1., 1.),
            _ => {
                return Err(io::Error::other(tr(
                    "Échantillon audio invalide ou non fini.",
                )));
            }
        };
        Ok(v * (self.volume as f32 / 100.))
    }

    fn frames(self, bytes: &[u8]) -> io::Result<Vec<[f32; 2]>> {
        let w = self.kind.width(&[]);
        bytes
            .chunks_exact(self.stride() as usize)
            .map(|frame| {
                let l = self.value(&frame[..w])?;
                let r = if self.stereo {
                    self.value(&frame[w..])?
                } else {
                    l
                };
                Ok([l, r])
            })
            .collect()
    }
}

pub(super) struct Audio {
    format: Pcm,
    player: Option<Job<()>>,
    status: String,
}

impl Audio {
    pub fn new(big: bool) -> Self {
        Self {
            format: Pcm {
                kind: Kind::Int(2),
                big,
                stereo: false,
                rate: 44100,
                start: 0,
                seconds: 10,
                volume: 10,
            },
            player: None,
            status: String::new(),
        }
    }

    pub fn stop(&mut self) {
        if self.player.take().is_some() {
            self.status.clear();
        }
    }

    fn controls(&mut self, ui: &mut Ui, range: &Range<u64>) {
        let f = &mut self.format;
        let old = *f;
        ui.horizontal_wrapped(|ui| {
            let name = FORMATS.iter().find(|(_, k)| *k == f.kind).unwrap().0;
            ComboBox::from_id_salt("pcm-format")
                .width(97.)
                .selected_text(name)
                .show_ui(ui, |ui| {
                    for &(name, kind) in FORMATS {
                        ui.selectable_value(&mut f.kind, kind, name);
                    }
                });
            if f.kind.width(&[]) > 1 {
                order(ui, &mut f.big);
            }
            ui.selectable_value(&mut f.stereo, false, "Mono");
            ui.selectable_value(&mut f.stereo, true, tr("Stéréo"));
            ui.add(
                DragValue::new(&mut f.rate)
                    .range(1000..=192000)
                    .speed(100)
                    .suffix(" Hz"),
            );
        });
        let total = range.end.saturating_sub(range.start) / f.stride();
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Première trame"));
            ui.add(DragValue::new(&mut f.start).range(0..=total.saturating_sub(1)));
            ui.label(tr("Durée maximale"));
            ui.add(DragValue::new(&mut f.seconds).range(1..=30).suffix(" s"));
            ui.label(tr("Volume"));
            ui.add(slider(Slider::new(&mut f.volume, 0..=100).suffix(" %")));
        });
        if old != *f {
            self.status.clear();
        }
    }

    pub fn draw(
        &mut self,
        ui: &mut Ui,
        source: &Snapshot,
        range: &Range<u64>,
        base: Base,
    ) -> Option<Range<u64>> {
        if let Some(result) = Job::poll(&mut self.player) {
            self.status = match result {
                Ok(()) => tr("Lecture terminée.").into(),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => tr("Lecture arrêtée.").into(),
                Err(e) => e.to_string(),
            };
        }
        ui.add_enabled_ui(self.player.is_none(), |ui| self.controls(ui, range));
        let f = self.format;
        let span = match f.span(range) {
            Ok(r) => r,
            Err(e) => {
                ui.colored_label(colors().warning, e.to_string());
                return None;
            }
        };
        let frames = (span.end - span.start) / f.stride();
        ui.separator();
        ui.label(mono(
            format!(
                "0x{:X} – 0x{:X}    ·    {} {}    ·    {:.3} s",
                base.display(span.start),
                base.display(span.end - 1),
                frames,
                tr("trames"),
                frames as f64 / f.rate as f64
            ),
            colors().value,
        ));
        ui.label(small(tr(
            "Commencez à faible volume. Des octets arbitraires peuvent produire un bruit fort.",
        )));
        let mut select = false;
        ui.horizontal_wrapped(|ui| {
            if let Some(job) = &self.player {
                crate::widgets::progress(ui, tr("Lecture PCM"), job);
                ui.ctx().request_repaint_after(Duration::from_millis(32));
            } else if ui.button(tr("Écouter")).clicked() {
                let src = source.clone();
                let input = span.clone();
                self.status.clear();
                self.player = Some(Job::named(tr("Lecture PCM"), move |check| {
                    let data = f.frames(&src.slice(input)?)?;
                    output::play(data, f.rate, check)
                }));
                ui.ctx().request_repaint();
            }
            select = ui.button(tr("Sélectionner l’extrait")).clicked();
        });
        if !self.status.is_empty() {
            ui.label(&self.status);
        }
        select.then_some(span)
    }
}

#[cfg(test)]
mod tests;
