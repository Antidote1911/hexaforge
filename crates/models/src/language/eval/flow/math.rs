use super::*;
use hexaforge_core::language::tr;
use hexaforge_core::say;

const PREFIX: &str = "builtin::std::math::";
const PARSE: &str = "builtin::std::string::parse_float";

pub(super) fn recognizes(name: &str, language: Language) -> bool {
    match language {
        Language::Template => api::real_function(name),
        Language::Pattern => name.starts_with(PREFIX) || name == PARSE,
    }
}

fn arity(name: &str, n: usize, line: usize) -> Error {
    Error::new(
        line,
        say!("{name} · {n} argument(s) attendu(s)" => "{name} · expected arguments: {n}"),
    )
}

impl Engine<'_, '_> {
    pub(super) fn math_call(
        &mut self,
        name: &str,
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<Numeric> {
        let line = at.line;
        if name == "Atof" || name == PARSE {
            let [arg] = args else {
                return Err(arity(name, 1, line));
            };
            let text = if name == "Atof" {
                self.string_value(arg, parent, at)?.string()
            } else if let EnvValue::Text(s) = self.pattern_value(arg, parent, at)? {
                s
            } else {
                return Err(Error::new(line, tr("Texte attendu pour parse_float")));
            };
            return Numeric::real(text.trim().parse::<f64>().unwrap_or(0.0), line);
        }
        if let Some(ty) = name.strip_prefix("ConvertBytesTo") {
            let [arg] = args else {
                return Err(arity(name, 1, line));
            };
            let width = match ty {
                "HFloat" => 2,
                "Float" => 4,
                "Double" => 8,
                _ => return Err(Error::new(line, tr("Type réel inconnu"))),
            };
            let data = self.byte_buffer(arg, parent, at)?.prefix(width, at)?;
            return Numeric::real(decoded_real(Kind::Float(width), &data, at.big, line)?, line);
        }
        if matches!(name, "ReadFloat" | "ReadDouble" | "ReadHFloat") {
            let size = match name {
                "ReadDouble" => 8,
                "ReadHFloat" => 2,
                _ => 4,
            };
            let pos = match args {
                [] => at,
                [offset] => self.read_location(offset, parent, at)?,
                _ => {
                    return Err(Error::new(
                        line,
                        tr("Lecture réelle · une adresse au maximum"),
                    ));
                }
            };
            let data = self.bytes(pos, size)?;
            return Numeric::real(
                decoded_real(Kind::Float(size as usize), &data, at.big, line)?,
                line,
            );
        }
        if name == "builtin::std::math::accumulate" {
            return self.accumulate(args, parent, at).map(Numeric::Int);
        }
        let function = name.strip_prefix(PREFIX).unwrap_or(name);
        let count = if matches!(function, "pow" | "Pow" | "Min" | "Max" | "fmod" | "atan2") {
            2
        } else {
            1
        };
        if args.len() != count {
            return Err(arity(name, count, line));
        }
        let a = self.numeric(&args[0], parent, at)?.float();
        let b = if count == 2 {
            self.numeric(&args[1], parent, at)?.float()
        } else {
            0.0
        };
        let result = match function {
            "Abs" => a.abs(),
            "Max" => a.max(b),
            "Min" => a.min(b),
            "floor" | "Floor" => a.floor(),
            "ceil" | "Ceil" => a.ceil(),
            "round" => a.round(),
            "trunc" => a.trunc(),
            "log10" | "Log10" => a.log10(),
            "log2" => a.log2(),
            "ln" | "Log" => a.ln(),
            "fmod" if b == 0.0 => return Err(Error::data(line, tr("Division par zéro"))),
            "fmod" => a % b,
            "pow" | "Pow" => a.powf(b),
            "exp" | "Exp" => a.exp(),
            "sqrt" | "Sqrt" => a.sqrt(),
            "cbrt" => a.cbrt(),
            "Sin" => a.to_radians().sin(),
            "Cos" => a.to_radians().cos(),
            "Tan" => a.to_radians().tan(),
            "sin" => a.sin(),
            "cos" => a.cos(),
            "tan" => a.tan(),
            "asin" => a.asin(),
            "acos" => a.acos(),
            "atan" => a.atan(),
            "atan2" => a.atan2(b),
            "sinh" => a.sinh(),
            "cosh" => a.cosh(),
            "tanh" => a.tanh(),
            "asinh" => a.asinh(),
            "acosh" => a.acosh(),
            "atanh" => a.atanh(),
            _ => {
                return Err(Error::new(
                    line,
                    say!("Fonction mathématique inconnue · {name}" => "Unknown math function · {name}"),
                ));
            }
        };
        Numeric::real(result, line)
    }

    fn accumulate(&mut self, args: &[Value], parent: &str, at: Place) -> Result<i128> {
        let line = at.line;
        if !(4..=6).contains(&args.len()) {
            return Err(Error::new(line, tr("accumulate attend 4 à 6 arguments")));
        }
        let mut values = [0; 6];
        for (arg, v) in args.iter().zip(&mut values) {
            *v = self.value(arg, parent, at)?;
        }
        let [start, end, size, section, op, endian] = values;
        let place = self.section_place(section, at)?;
        if start > end
            || end > place.upper - place.lower
            || !(1..=16).contains(&size)
            || !(end - start).is_multiple_of(size)
            || op > 4
            || endian > 2
        {
            return Err(Error::new(
                line,
                tr("Plage, largeur, opération ou ordre des octets incorrect pour accumulate"),
            ));
        }
        let bytes = self.span_bytes(section, place.lower + start..place.lower + end, line)?;
        let big = endian == 1 || (endian == 0 && cfg!(target_endian = "big"));
        // The reference language starts all five operations at zero.
        let mut total = 0u128;
        for (i, word) in bytes.chunks_exact(size as usize).enumerate() {
            if i.is_multiple_of(4096) {
                self.tick(at)?;
                self.budget.check(line, i as u64 * size)?;
            }
            let mut raw = [0u8; 16];
            raw[..word.len()].copy_from_slice(word);
            if big {
                raw[..word.len()].reverse();
            }
            let v = u128::from_le_bytes(raw);
            total = match op {
                0 => total.wrapping_add(v),
                1 => total.wrapping_mul(v),
                2 => total
                    .checked_rem(v)
                    .ok_or_else(|| Error::data(line, tr("Division par zéro")))?,
                3 => total.min(v),
                4 => total.max(v),
                _ => unreachable!(),
            };
        }
        i128::try_from(total)
            .map_err(|_| Error::data(line, tr("Résultat hors de la plage de calcul i128")))
    }
}
