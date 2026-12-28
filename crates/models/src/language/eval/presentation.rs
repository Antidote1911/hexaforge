use super::*;
use crate::Presentation;
use hexaforge_core::language::tr;
use hexaforge_core::say;

pub(super) fn named_color(name: &str) -> Option<i128> {
    Some(match name {
        "cNone" => -1,
        "cBlack" => 0,
        "cWhite" => 0xffffff,
        "cRed" => 0x0000ff,
        "cGreen" => 0x00ff00,
        "cBlue" => 0xff0000,
        "cYellow" => 0x00ffff,
        "cPurple" | "cMagenta" => 0xff00ff,
        "cAqua" | "cCyan" => 0xffff00,
        "cGray" | "cGrey" => 0x808080,
        "cSilver" => 0xc0c0c0,
        "cLtRed" => 0x8080ff,
        "cLtGreen" => 0x80ff80,
        "cLtBlue" => 0xff8080,
        "cLtYellow" => 0x80ffff,
        "cLtGray" => 0xc0c0c0,
        "cDkGray" => 0x404040,
        _ => return None,
    })
}

pub(super) fn palette(name: &str, line: usize) -> Result<Option<[u8; 3]>> {
    let (base, accent) = name
        .strip_suffix("Accent")
        .map_or((name, false), |s| (s, true));
    let rgb: [u8; 3] = match base {
        "sHeading1" => [77, 151, 241],
        "sHeading2" => [115, 125, 236],
        "sHeading3" => [160, 106, 223],
        "sHeading4" => [204, 107, 184],
        "sSection1" => [58, 184, 184],
        "sSection2" => [73, 183, 126],
        "sSection3" => [154, 186, 88],
        "sSection4" => [220, 168, 75],
        "sMarker" => [242, 114, 80],
        "sData" => [118, 161, 190],
        "sNone" if !accent => return Ok(None),
        _ => {
            return Err(Error::new(
                line,
                say!("Style de modèle inconnu « {name} »" => "Unknown template style “{name}”"),
            ));
        }
    };
    Ok(Some(if accent {
        rgb.map(|c| c.saturating_add(45))
    } else {
        rgb
    }))
}

impl Engine<'_, '_> {
    pub(super) fn implicit(&self, expr: &Value) -> Option<Value> {
        let Value::Name(name) = expr else { return None };
        let function = self.program.functions.get(name)?;
        let args = if function.args.is_empty() {
            vec![]
        } else {
            vec![Value::Name("this".into())]
        };
        Some(Value::Call(name.clone(), args))
    }
    pub(super) fn attr_offset(&mut self, value: &Value, parent: &str, at: Place) -> Result<u64> {
        self.value(self.implicit(value).as_ref().unwrap_or(value), parent, at)
    }
    fn text_attr(&mut self, expr: &Value, path: &str, at: Place) -> Result<String> {
        if let Value::Text(value) = expr {
            self.budget.charge(at.line, value.len())?;
            return Ok(value.clone());
        }
        self.string_value(self.implicit(expr).as_ref().unwrap_or(expr), path, at)
            .map(|v| v.string())
    }
    fn attribute_color(&mut self, expr: &Value, path: &str, at: Place) -> Result<Option<[u8; 3]>> {
        let value = self.calculate(self.implicit(expr).as_ref().unwrap_or(expr), path, at)?;
        if value == -1 {
            return Ok(None);
        }
        if !(0..=0xffffff).contains(&value) {
            return Err(Error::new(
                at.line,
                tr("Couleur attendue entre 0 et 0xFFFFFF"),
            ));
        }
        Ok(Some([value as u8, (value >> 8) as u8, (value >> 16) as u8]))
    }

    pub(super) fn present(&mut self, f: &mut Field, style: &Attributes, at: Place) -> Result<()> {
        if self.program.reflect
            && let Some(attrs) = &style.pattern
        {
            self.budget.charge(at.line, f.path.len() + 64)?;
            self.memory
                .reflection
                .attributes
                .insert(f.path.clone(), attrs.clone());
        }
        f.hidden = style.hidden.unwrap_or(false);
        if let Some(format) = style.format
            && let Some(n) = f.integer
        {
            let width = f
                .bit_range
                .as_ref()
                .map_or((f.range.end - f.range.start) * 8, |bits| {
                    (bits.end - bits.start) as u64
                });
            if !(1..=64).contains(&width) {
                return Err(Error::new(at.line, tr("Largeur de format non numérique")));
            }
            let raw = n as u64 & (u64::MAX >> (64 - width));
            f.value = match format {
                NumberFormat::Hex => format!("0x{raw:X}"),
                NumberFormat::Decimal => n.to_string(),
                NumberFormat::Both => format!("{n} (0x{raw:X})"),
                NumberFormat::Octal => format!("0o{raw:o}"),
                NumberFormat::Binary => format!("0b{raw:b}"),
            };
        }
        if style.name.is_none()
            && style.comment.is_none()
            && style.foreground.is_none()
            && style.background.is_none()
            && style.style.is_none()
            && style.open.is_none()
            && style.hidden_if.is_none()
            && style.reader.is_none()
            && style.writer.is_none()
        {
            return Ok(());
        }
        self.remember(f)?;
        if let Some(expr) = &style.hidden_if {
            f.hidden =
                self.calculate(self.implicit(expr).as_ref().unwrap_or(expr), &f.path, at)? != 0;
        }
        let mut view = Presentation {
            open: style.open,
            ..Default::default()
        };
        if let Some(name) = &style.style {
            view.background = palette(name, at.line)?;
        }
        if let Some(expr) = &style.background {
            view.background = self.attribute_color(expr, &f.path, at)?;
        }
        if let Some(expr) = &style.foreground {
            view.foreground = self.attribute_color(expr, &f.path, at)?;
        }
        if let Some(scale) = style.background_scale
            && let Some(bg) = &mut view.background
        {
            *bg = bg.map(|c| (f64::from(c) * scale).round() as u8);
        }
        if let Some(bg) = view.background {
            f.color = bg;
        }
        if let Some(expr) = &style.comment {
            f.comment = self.text_attr(expr, &f.path, at)?;
        }
        if let Some(expr) = &style.name {
            view.label = Some(self.text_attr(expr, &f.path, at)?);
        }
        if let Some(expr) = &style.reader {
            f.value = self.text_attr(expr, &f.path, at)?;
            if style.writer.is_none() {
                f.read_only = true;
                f.kind = None;
            }
        }
        if let Some(writer) = &style.writer {
            if style.edit.is_some() || style.reader.is_none() {
                return Err(Error::new(
                    at.line,
                    tr("write exige read sur un champ sans autre éditeur"),
                ));
            }
            view.writer = Some(Arc::new(self.writer(f, writer, at)?));
        }
        self.budget.charge(
            at.line,
            128 + view.label.as_ref().map_or(0, String::len) + f.comment.len() + f.value.len(),
        )?;
        f.presentation = Some(Box::new(view));
        Ok(())
    }
}
