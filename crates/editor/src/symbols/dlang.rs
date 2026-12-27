//! D's length-prefixed identifiers and common parameter types.
//! See https://dlang.org/spec/abi.html#name_mangling . Reject unsupported
//! encodings instead of returning a plausible but incomplete name.

struct Reader<'a>(&'a str);

impl Reader<'_> {
    fn take(&mut self, prefix: &str) -> bool {
        if let Some(tail) = self.0.strip_prefix(prefix) {
            self.0 = tail;
            true
        } else {
            false
        }
    }

    fn number(&mut self) -> Option<usize> {
        let n = self.0.bytes().take_while(u8::is_ascii_digit).count();
        let value = self.0[..n].parse().ok()?;
        self.0 = &self.0[n..];
        Some(value)
    }

    fn path(&mut self) -> Option<String> {
        let mut path = Vec::new();
        while self.0.as_bytes().first().is_some_and(u8::is_ascii_digit) {
            let len = self.number()?;
            let (name, rest) = self.0.split_at_checked(len)?;
            if name.is_empty()
                || name.starts_with("__T")
                || name.starts_with("__U")
                || !name.chars().all(|c| c == '_' || c.is_alphanumeric())
            {
                return None;
            }
            path.push(name);
            self.0 = rest;
        }
        (!path.is_empty()).then(|| path.join("."))
    }

    fn modifiers(&mut self) -> Vec<&'static str> {
        let mut mods = Vec::new();
        if self.take("y") {
            mods.push("immutable");
        } else {
            if self.take("O") {
                mods.push("shared");
            }
            if self.take("Ng") {
                mods.push("inout");
            }
            if self.take("x") {
                mods.push("const");
            }
        }
        mods
    }

    fn ty(&mut self, depth: u8) -> Option<String> {
        let depth = depth.checked_sub(1)?;
        let modifiers = self.modifiers();
        let tag = *self.0.as_bytes().first()?;
        self.0 = self.0.get(1..)?;
        let mut value: String = match tag {
            b'v' => "void".into(),
            b'g' => "byte".into(),
            b'h' => "ubyte".into(),
            b's' => "short".into(),
            b't' => "ushort".into(),
            b'i' => "int".into(),
            b'k' => "uint".into(),
            b'l' => "long".into(),
            b'm' => "ulong".into(),
            b'b' => "bool".into(),
            b'a' => "char".into(),
            b'u' => "wchar".into(),
            b'w' => "dchar".into(),
            b'f' => "float".into(),
            b'd' => "double".into(),
            b'e' => "real".into(),
            b'o' => "ifloat".into(),
            b'p' => "idouble".into(),
            b'j' => "ireal".into(),
            b'q' => "cfloat".into(),
            b'r' => "cdouble".into(),
            b'c' => "creal".into(),
            b'z' if self.take("i") => "cent".into(),
            b'z' if self.take("k") => "ucent".into(),
            b'C' | b'S' | b'E' | b'T' | b'I' => self.path()?,
            b'P' => format!("{}*", self.ty(depth)?),
            b'A' => format!("{}[]", self.ty(depth)?),
            b'G' => {
                let size = self.number()?;
                format!("{}[{size}]", self.ty(depth)?)
            }
            b'H' => {
                let index = self.ty(depth)?;
                format!("{}[{index}]", self.ty(depth)?)
            }
            _ => return None,
        };
        for modifier in modifiers.iter().rev() {
            value = format!("{modifier}({value})");
        }
        Some(value)
    }

    fn parameters(&mut self) -> Option<String> {
        // Function attributes precede parameter modifiers. Ng, Nh and Nk are
        // part of type and parameter encodings, so leave those in the stream.
        while matches!(
            self.0.as_bytes(),
            [b'N', b'a'..=b'f' | b'i' | b'j' | b'l' | b'm', ..]
        ) {
            self.0 = &self.0[2..];
        }
        let mut params: Vec<String> = Vec::new();
        while !self.take("Z") {
            if self.take("Y") {
                params.push("...".into());
                break;
            }
            if self.take("X") {
                params.last_mut()?.push_str("...");
                break;
            }
            let mut prefix = String::new();
            for (tag, name) in [("M", "scope "), ("Nk", "return ")] {
                if self.take(tag) {
                    prefix.push_str(name);
                }
            }
            for (tag, name) in [("I", "in "), ("J", "out "), ("K", "ref "), ("L", "lazy ")] {
                if self.take(tag) {
                    prefix.push_str(name);
                    break;
                }
            }
            params.push(prefix + &self.ty(32)?);
        }
        Some(params.join(", "))
    }
}

pub(super) fn decode(text: &str) -> Option<String> {
    if text == "_Dmain" {
        return Some("D main".into());
    }
    let mut input = Reader(text.strip_prefix("_D")?);
    let mut result = input.path()?;
    if input.0 == "Z" {
        return Some(result);
    }
    let method = input.take("M");
    let modifiers = if method {
        input.modifiers()
    } else {
        Vec::new()
    };
    if ["F", "U", "W", "R", "Y"].iter().any(|tag| input.take(tag)) {
        result.push('(');
        result.push_str(&input.parameters()?);
        result.push(')');
        for modifier in modifiers {
            result.push(' ');
            result.push_str(modifier);
        }
    } else if method {
        return None;
    }
    // As with c++filt, check the return or variable type but omit it in the label.
    input.ty(32)?;
    input.0.is_empty().then_some(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn qualified_functions_variables_and_parameter_types() {
        for (input, expected) in [
            ("_Dmain", "D main"),
            ("_D7atelier5totalFiiZi", "atelier.total(int, int)"),
            ("_D7atelier4jouri", "atelier.jour"),
            (
                "_D7atelier6copierFKAyaZv",
                "atelier.copier(ref immutable(char)[])",
            ),
            ("_D3app4lireFNaNbPiG4hZv", "app.lire(int*, ubyte[4])"),
            ("_D3app5Texte4tailMxFZm", "app.Texte.tail() const"),
        ] {
            assert_eq!(decode(input).as_deref(), Some(expected), "{input}");
        }
    }
    #[test]
    fn truncated_unsupported_or_excessive_encodings_are_rejected() {
        for text in [
            "_D",
            "_D1a",
            "_D3appFx",
            "_D1éFiZi",
            "_D3appFiiZiX",
            "_D1234567890123456789012345data",
            "_D3app3fooQb",
            "_D0i",
        ] {
            assert_eq!(decode(text), None, "{text}");
        }
        assert!(decode(&format!("_D3appF{}iZv", "A".repeat(90))).is_none());
    }
}
