use super::*;
use crate::interface::{say, tr};

pub(super) fn category(c: Category) -> (&'static str, Color32) {
    match c {
        Category::Null => (tr("Nul"), colors().muted),
        Category::Control => (tr("Contrôle"), colors().warning),
        Category::Space => (tr("Espace"), crate::theme::readable(143, 191, 117)),
        Category::Digit => (tr("Chiffre"), crate::theme::readable(196, 156, 255)),
        Category::Letter => (tr("Lettre"), colors().value),
        Category::Symbol => (tr("Symbole"), crate::theme::readable(241, 145, 143)),
        Category::Extended => (tr("Étendu"), colors().accent),
    }
}

pub(super) fn distribution(ui: &mut Ui, s: &Statistics) {
    ui.horizontal_wrapped(|ui| {
        ui.strong(tr("Types d’octets"));
        let text = percentage(s.profile.printable, s.total);
        ui.label(mono(
            say!("{text:.2} % d’ASCII imprimable" => "{text:.2} % printable ASCII"),
            colors().value,
        ))
        .on_hover_text(say!(
            "{} octets de 0x20 à 0x7E, espace compris" => "{} bytes from 0x20 to 0x7E, space included",
            s.profile.printable
        ));
    });
    let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), 18.), Sense::hover());
    let mut x = r.left();
    let mut start = 0;
    for c in Category::ALL {
        let n = s.profile.counts[c as usize];
        if n == 0 {
            continue;
        }
        start += n;
        let end = r.left() + r.width() * (start as f64 / s.total as f64) as f32;
        let segment = Rect::from_min_max(pos2(x, r.top()), pos2(end, r.bottom()));
        let (name, color) = category(c);
        ui.painter().rect_filled(segment, 0., color);
        if response.hover_pos().is_some_and(|p| segment.contains(p)) {
            response.clone().on_hover_text(say!(
                "{name}    {n} octets   ·   {:.3} %" => "{name}    {n} bytes   ·   {:.3} %",
                percentage(n, s.total)
            ));
        }
        x = end;
    }
    ui.horizontal_wrapped(|ui| {
        for c in Category::ALL {
            let (name, color) = category(c);
            let n = s.profile.counts[c as usize];
            ui.label(small(format!("{name}  {:.1} %", percentage(n, s.total))).color(color))
                .on_hover_text(say!("{n} octets" => "{n} bytes"));
        }
    });
}

fn marker(peak: bool) -> Color32 {
    if peak {
        colors().accent
    } else {
        colors().warning
    }
}
pub(super) fn markers(p: &Painter, r: Rect, s: &Statistics) {
    for turn in &s.profile.turns {
        let value = s.blocks[turn.index].entropy;
        let x = r.left() + r.width() * (turn.index as f32 + 0.5) / s.blocks.len() as f32;
        let y = r.bottom() - r.height() * (value as f32 / 8.);
        let y = y.clamp(r.top() + 3., r.bottom() - 3.);
        let d = if turn.peak { 1. } else { -1. };
        p.add(Shape::convex_polygon(
            vec![
                pos2(x, y - 3. * d),
                pos2(x - 4., y + 3. * d),
                pos2(x + 4., y + 3. * d),
            ],
            marker(turn.peak),
            Stroke::new(0.7, colors().background),
        ));
    }
}

pub(super) fn turns(
    ui: &mut Ui,
    s: &Statistics,
    base: Base,
    cursor: &mut Option<usize>,
) -> Option<Range<u64>> {
    let mut target = None;
    ui.strong(tr("Repères d’entropie"));
    ui.label(small(tr("Une entropie élevée peut aussi venir de la compression, du bruit ou du type de données. Elle ne prouve pas un chiffrement.")));
    ui.separator();
    ScrollArea::vertical()
        .id_salt("entropy-turns")
        .show(ui, |ui| {
            let mut link = |ui: &mut Ui, label: &str, i: usize, color| {
                let sample = &s.blocks[i];
                let at = base.display(sample.range.start);
                let text = format!("{label:<8}  {:.4}    0x{at:08X}", sample.entropy);
                let response = ui.selectable_label(*cursor == Some(i), mono(text, color));
                if response
                    .on_hover_text(say!(
                        "Bloc {}    ·    Sélectionner les {} octets" => "Block {}    ·    Select its {} bytes",
                        i + 1,
                        sample.range.end - sample.range.start
                    ))
                    .clicked()
                {
                    *cursor = Some(i);
                    target = Some(sample.range.clone());
                }
            };
            link(ui, "Minimum", s.profile.min, colors().text);
            link(ui, "Maximum", s.profile.max, colors().text);
            ui.separator();
            if s.profile.turns.is_empty() {
                ui.label(small(tr("Aucun pic ni creux local sur cette plage.")));
            }
            for turn in &s.profile.turns {
                link(
                    ui,
                    if turn.peak { tr("Pic") } else { tr("Creux") },
                    turn.index,
                    marker(turn.peak),
                );
            }
        });
    target
}
