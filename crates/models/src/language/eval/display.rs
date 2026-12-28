//! Defaults are captured when a field is declared. Its own attributes and
//! those of its typedef remain authoritative even inside nested structures.
use super::*;
use hexaforge_core::language::tr;
use hexaforge_core::say;

const STYLES: &[&str] = &[
    "sHeading1",
    "sHeading2",
    "sHeading3",
    "sHeading4",
    "sHeading1Accent",
    "sHeading2Accent",
    "sHeading3Accent",
    "sHeading4Accent",
    "sSection1",
    "sSection2",
    "sSection3",
    "sSection4",
    "sSection1Accent",
    "sSection2Accent",
    "sSection3Accent",
    "sSection4Accent",
    "sMarker",
    "sMarkerAccent",
    "sData",
    "sDataAccent",
];

const FORMATS: &[(&str, NumberFormat)] = &[
    ("DECIMAL", NumberFormat::Decimal),
    ("HEX", NumberFormat::Hex),
    ("DECIMAL_HEX", NumberFormat::Both),
    ("OCTAL", NumberFormat::Octal),
    ("BINARY", NumberFormat::Binary),
];

pub(super) fn constant(name: &str) -> Option<i128> {
    if let Some(fmt) = name.strip_prefix("DISPLAY_FORMAT_") {
        return FORMATS.iter().position(|v| v.0 == fmt).map(|i| i as i128);
    }
    if name == "sNone" {
        return Some(-1);
    }
    STYLES.iter().position(|s| *s == name).map(|i| i as i128)
}

#[derive(Default, Clone, Copy)]
pub(super) struct Display {
    format: Option<NumberFormat>,
    style: Option<usize>,
    fore: Option<u32>,
    back: Option<u32>,
    scale: Option<f64>,
}

impl Display {
    pub fn apply(self, attrs: &mut Attributes, ty: &str) {
        if self.format.is_some()
            && attrs.format.is_none()
            && matches!(
                scalar(ty, Language::Template),
                Some(Scalar::Num(Kind::Uint(_) | Kind::Int(_)))
            )
        {
            attrs.format = self.format;
        }
        attrs.background_scale = self.scale;
        if attrs.style.is_some() {
            return;
        }
        if attrs.background.is_none() {
            attrs.background = self.back.map(|v| Arc::new(Value::Number(v.into())));
        }
        if attrs.foreground.is_none() {
            attrs.foreground = self.fore.map(|v| Arc::new(Value::Number(v.into())));
        }
    }
}

fn color(v: i128, line: usize) -> Result<Option<u32>> {
    match v {
        -1 => Ok(None),
        0..=0xffffff => Ok(Some(v as u32)),
        _ => Err(Error::new(
            line,
            tr("Couleur attendue entre 0 et 0xFFFFFF ou cNone"),
        )),
    }
}

fn style(v: i128, line: usize) -> Result<(Option<usize>, Option<u32>)> {
    if v == -1 {
        return Ok((None, None));
    }
    let Some(i) = usize::try_from(v).ok().filter(|&i| i < STYLES.len()) else {
        return Err(Error::new(line, tr("Style de modèle inconnu")));
    };
    let rgb = presentation::palette(STYLES[i], line)?;
    Ok((
        Some(i),
        rgb.map(|[r, g, b]| u32::from_le_bytes([r, g, b, 0])),
    ))
}

impl Engine<'_, '_> {
    pub(super) fn display_call(
        &mut self,
        name: &str,
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<i128> {
        let line = at.line;
        let bad = || {
            Error::new(
                line,
                say!("Arguments incorrects pour {name}" => "Invalid arguments for {name}"),
            )
        };
        let raw = |c: Option<u32>| c.map_or(-1, i128::from);
        match (name, args) {
            ("DisplayFormatBinary", []) => self.display.format = Some(NumberFormat::Binary),
            ("DisplayFormatDecimal", []) => self.display.format = Some(NumberFormat::Decimal),
            ("DisplayFormatHex", []) => self.display.format = Some(NumberFormat::Hex),
            ("DisplayFormatDecimalHex", []) => self.display.format = Some(NumberFormat::Both),
            ("DisplayFormatOctal", []) => self.display.format = Some(NumberFormat::Octal),
            ("GetDisplayFormat", []) => {
                let current = self.display.format.unwrap_or(NumberFormat::Decimal);
                return Ok(FORMATS.iter().position(|v| v.1 == current).unwrap() as i128);
            }
            ("SetDisplayFormat", [arg]) => {
                let index = usize::try_from(self.calculate(arg, parent, at)?).map_err(|_| bad())?;
                self.display.format = Some(FORMATS.get(index).ok_or_else(bad)?.1);
            }
            ("GetStyle", []) => return Ok(self.display.style.map_or(-1, |i| i as i128)),
            ("GetForeColor", []) => return Ok(raw(self.display.fore)),
            ("GetBackColor", []) => return Ok(raw(self.display.back)),
            ("GetStyleBackColor" | "GetStyleForeColor", [arg]) => {
                let (_, bg) = style(self.calculate(arg, parent, at)?, line)?;
                // The built-in swatches define a background only.
                return Ok(if name == "GetStyleBackColor" {
                    raw(bg)
                } else {
                    -1
                });
            }
            ("SetStyle", [arg]) => {
                let (index, bg) = style(self.calculate(arg, parent, at)?, line)?;
                self.display.style = index;
                self.display.back = bg;
                self.display.fore = None;
            }
            ("SetBackColor" | "SetForeColor", [arg]) => {
                let value = color(self.calculate(arg, parent, at)?, line)?;
                self.display.style = None;
                if name == "SetForeColor" {
                    self.display.fore = value;
                } else {
                    self.display.back = value;
                }
            }
            ("SetColor", [fore, back]) => {
                let fore = color(self.calculate(fore, parent, at)?, line)?;
                let back = color(self.calculate(back, parent, at)?, line)?;
                self.display.style = None;
                self.display.fore = fore;
                self.display.back = back;
            }
            ("ThemeIsDark", []) => return Ok(1),
            ("ThemeAutoScaleColors", [active, tail @ ..]) if tail.len() <= 1 => {
                let enabled = self.calculate(active, parent, at)? != 0;
                let scale = match tail.first() {
                    None => 0.5,
                    Some(arg) => self.numeric(arg, parent, at)?.float(),
                };
                if !(0.0..=1.0).contains(&scale) {
                    return Err(bad());
                }
                self.display.scale = enabled.then_some(scale);
            }
            _ => return Err(bad()),
        }
        Ok(0)
    }
}
