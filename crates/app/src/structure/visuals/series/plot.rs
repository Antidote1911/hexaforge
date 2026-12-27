use super::*;

#[derive(Clone, Copy)]
struct Axis {
    low: Number,
    high: Number,
}

fn real(n: Number) -> f64 {
    match n {
        Number::Integer(v) => v as f64,
        Number::Single(v) => v.into(),
        Number::Double(v) => v,
    }
}

fn caption(n: Number) -> String {
    let v = real(n);
    if n.to_string().len() <= 10 {
        n.to_string()
    } else {
        format!("{v:.3e}")
    }
}

impl Axis {
    fn bounds(mut values: impl Iterator<Item = Number>) -> Self {
        let first = values.next().unwrap();
        let mut axis = Self {
            low: first,
            high: first,
        };
        let less = |a, b| match (a, b) {
            (Number::Integer(x), Number::Integer(y)) => x < y,
            _ => real(a) < real(b),
        };
        for v in values {
            if less(v, axis.low) {
                axis.low = v;
            }
            if less(axis.high, v) {
                axis.high = v;
            }
        }
        axis
    }
    fn ratio(self, value: Number) -> f32 {
        if self.low == self.high {
            return 0.5;
        }
        // Subtract in integer space first so adjacent values above 2^53 stay distinct.
        if let (Number::Integer(a), Number::Integer(b), Number::Integer(v)) =
            (self.low, self.high, value)
        {
            return (v - a) as f32 / (b - a) as f32;
        }
        let (a, b, v) = (real(self.low), real(self.high), real(value));
        let scale = if (b - a).is_finite() { 1. } else { 0.5 };
        ((scale * v - scale * a) / (scale * b - scale * a)) as f32
    }
}

impl Samples {
    pub(super) fn point(&self, index: usize) -> (Number, Number) {
        let x = Number::Integer((self.first + index as u64).into());
        match self.format.chart {
            Chart::Scatter => (self.values[2 * index], self.values[2 * index + 1]),
            Chart::Digital => {
                let Number::Integer(v) = self.values[index] else {
                    unreachable!()
                };
                (x, Number::Integer((v >> self.format.bit) & 1))
            }
            _ => (x, self.values[index]),
        }
    }

    pub(super) fn bad_value(&self) -> Option<usize> {
        self.values.iter().position(|v| !real(*v).is_finite())
    }

    pub(super) fn plot(
        &self,
        ui: &mut Ui,
        base: Base,
        selection: Option<&Range<u64>>,
    ) -> Option<Range<u64>> {
        if let Some(i) = self.bad_value() {
            let at = self.start + i as u64 * self.format.width();
            ui.colored_label(
                colors().warning,
                format!(
                    "0x{:X} · {}",
                    base.display(at),
                    tr("Valeur non finie. Consultez le tableau ou choisissez un autre type.")
                ),
            );
            return None;
        }
        let digital = self.format.chart == Chart::Digital;
        let scatter = self.format.chart == Chart::Scatter;
        let count = self.len();
        let x = Axis::bounds((0..count).map(|i| self.point(i).0));
        let y = if digital {
            Axis {
                low: Number::Integer(0),
                high: Number::Integer(1),
            }
        } else {
            Axis::bounds((0..count).map(|i| self.point(i).1))
        };
        let height = (ui.available_height() - 34.).clamp(128., 1200.);
        let (outer, response) = ui.allocate_exact_size(
            vec2(ui.available_width().max(170.), height),
            Sense::click_and_drag(),
        );
        let p = ui.painter_at(outer);
        p.rect_filled(outer, 4., colors().background);
        let font = FontId::monospace(ui_size().clamp(10., 16.) - 1.);
        let label = |pos, anchor, n| {
            p.text(pos, anchor, caption(n), font.clone(), colors().muted);
        };
        let gutter = if digital {
            24.
        } else {
            (font.size * 6.7).min(outer.width() * 0.32)
        };
        let area = Rect::from_min_max(
            outer.min + vec2(gutter, 14.),
            outer.max - vec2(14., font.size + 12.),
        );
        for j in 0..=4 {
            let t = j as f32 / 4.;
            p.hline(
                area.x_range(),
                lerp(area.y_range(), t),
                (1., colors().border),
            );
            p.vline(
                lerp(area.x_range(), t),
                area.y_range(),
                (1., colors().border),
            );
        }
        if y.high == y.low {
            label(
                area.left_center() - vec2(8., 0.),
                Align2::RIGHT_CENTER,
                y.high,
            );
        } else {
            label(area.left_top() - vec2(8., 0.), Align2::RIGHT_CENTER, y.high);
            label(
                area.left_bottom() - vec2(8., 0.),
                Align2::RIGHT_CENTER,
                y.low,
            );
        }
        label(area.left_bottom() + vec2(0., 3.), Align2::LEFT_TOP, x.low);
        label(
            area.right_bottom() + vec2(0., 3.),
            Align2::RIGHT_TOP,
            x.high,
        );

        let at = |i: usize| {
            let (a, b) = self.point(i);
            let u = if digital {
                (i as f32 + 0.5) / count as f32
            } else {
                x.ratio(a)
            };
            pos2(
                lerp(area.x_range(), u),
                lerp(area.y_range(), 1. - y.ratio(b)),
            )
        };
        let hover = response
            .interact_pointer_pos()
            .or_else(|| response.hover_pos())
            .and_then(|pos| {
                if scatter {
                    (0..count)
                        .map(|i| (i, at(i).distance_sq(pos)))
                        .min_by(|a, b| a.1.total_cmp(&b.1))
                        .filter(|(_, d)| *d <= 18. * 18.)
                        .map(|(i, _)| i)
                } else {
                    let t = ((pos.x - area.left()) / area.width()).clamp(0., 1.);
                    Some(if digital {
                        ((t * count as f32) as usize).min(count - 1)
                    } else {
                        (t * (count - 1) as f32).round() as usize
                    })
                }
            });
        let mut path = Vec::with_capacity(count * 2);
        let mut active = None;
        for i in 0..count {
            let pos = at(i);
            let marked = self.selected(i, selection);
            if marked {
                active.get_or_insert(i);
            }
            if scatter {
                p.circle_filled(
                    pos,
                    if marked { 4. } else { 2.6 },
                    if marked {
                        colors().accent
                    } else {
                        colors().value
                    },
                );
            } else {
                if marked {
                    let step =
                        area.width() / if digital { count } else { (count - 1).max(1) } as f32;
                    let highlight = Rect::from_center_size(
                        pos2(pos.x, area.center().y),
                        vec2(step.max(2.), area.height()),
                    );
                    p.rect_filled(highlight.intersect(area), 0., colors().selection);
                }
                if digital {
                    let edge = |j| lerp(area.x_range(), j as f32 / count as f32);
                    path.extend([pos2(edge(i), pos.y), pos2(edge(i + 1), pos.y)]);
                } else {
                    path.push(pos);
                }
                if count <= 96 {
                    p.circle_filled(pos, 2.4, colors().value);
                }
            }
        }
        if path.len() > 1 {
            p.add(Shape::line(path, (1.6, colors().value)));
        }
        if let Some(i) = hover.or(active) {
            let pos = at(i);
            p.vline(pos.x, area.y_range(), (1., colors().accent));
            p.circle_filled(pos, 4., colors().text);
            let (a, b) = self.point(i);
            let coordinate = if scatter {
                format!("X = {a}    Y = {b}")
            } else if digital {
                format!("{}    ·    bit {} = {b}", self.values[i], self.format.bit)
            } else {
                format!("Y = {b}")
            };
            let text = format!(
                "#{}    0x{:08X}    {coordinate}",
                self.first + i as u64,
                base.display(self.span(i).start)
            );
            ui.add(Label::new(mono(&text, colors().accent)).truncate())
                .on_hover_text(text);
        } else {
            ui.label(small(tr(
                "Cliquez sur un point pour sélectionner ses octets dans l’éditeur.",
            )));
        }
        hover
            .filter(|_| response.clicked() || response.dragged())
            .map(|i| self.span(i))
    }
}

#[test]
fn normalization_preserves_adjacent_wide_integers_and_extreme_floats() {
    use Number::{Double, Integer};
    let last = u64::MAX as i128;
    let integral = Axis::bounds([Integer(last - 2), Integer(last)].into_iter());
    assert_eq!(integral.ratio(Integer(last - 1)), 0.5);
    assert_eq!(integral.ratio(Integer(last)), 1.);
    let floats = Axis::bounds([Double(-f64::MAX), Double(f64::MAX)].into_iter());
    assert_eq!(floats.ratio(Double(0.)), 0.5);
    assert_eq!(floats.ratio(Double(f64::MAX)), 1.);
    let constant = Axis::bounds([Integer(42)].into_iter());
    assert_eq!(constant.ratio(Integer(42)), 0.5);
}
