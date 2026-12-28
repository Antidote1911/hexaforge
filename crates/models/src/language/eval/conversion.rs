use super::*;
use crate::language::EnvValue;
use hexaforge_core::checksum::Crc;
use hexaforge_core::language::tr;
use hexaforge_core::say;
use hexaforge_editor::{
    symbols,
    text::{Decoder, Encoding, table::Table},
};

const MAX: usize = 64 << 10;
enum Codec {
    Builtin(Encoding),
    Custom(Table),
}

impl Codec {
    fn new(name: &str, budget: &mut Budget<'_>, line: usize) -> Result<Self> {
        if let Some(enc) = Encoding::ALL
            .into_iter()
            .find(|e| e.name().eq_ignore_ascii_case(name))
        {
            return Ok(Self::Builtin(enc));
        }
        if name.len() > MAX {
            return Err(Error::new(line, tr("Table limitée à 64 Kio")));
        }
        // Account for the decoding trie and the inverse map used during encoding.
        budget.charge(line, name.len() * 64 + 512)?;
        let table = Table::parse(name).map_err(|e| Error::data(line, e.to_string()))?;
        Ok(Self::Custom(table))
    }

    fn decode(&self, data: Vec<u8>) -> std::io::Result<String> {
        match self {
            Self::Custom(table) => table.decode_strict(&data, MAX),
            Self::Builtin(enc) => {
                let input = Snapshot::bytes(data);
                let mut decoder = Decoder::new(&input, 0..input.len(), *enc)?;
                let mut s = String::new();
                while let Some(c) = decoder.character()? {
                    s.push(c);
                    if s.len() > MAX {
                        return Err(std::io::Error::other(tr("Texte décodé limité à 64 Kio")));
                    }
                }
                Ok(s)
            }
        }
    }

    fn encode(&self, text: &str) -> std::io::Result<Vec<u8>> {
        match self {
            Self::Builtin(enc) => enc.bytes(text),
            Self::Custom(table) => table.encode_strict(text, MAX),
        }
    }
}

impl Engine<'_, '_> {
    /// A named field denotes its stored bytes, even when its displayed value
    /// is translated, quoted, or formatted as a number.
    pub(super) fn pattern_data(
        &mut self,
        expr: &Value,
        parent: &str,
        at: Place,
    ) -> Result<Vec<u8>> {
        if matches!(expr, Value::Indexed(..))
            || matches!(expr,Value::Name(key) if self.local_type(key).is_none())
        {
            let (id, span) = self.span(expr, parent, at)?;
            return self.span_bytes(id, span, at.line);
        }
        let value = self.pattern_value(expr, parent, at)?;
        let data = value
            .bytes()
            .ok_or_else(|| Error::new(at.line, tr("Champ ou chaîne attendus")))?;
        self.memory.reserve_copy(data.len() as u64, at.line)?;
        Ok(data.to_vec())
    }

    pub(super) fn pattern_crc(
        &mut self,
        name: &str,
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<i128> {
        let line = at.line;
        let width = match name {
            "builtin::std::hash::crc8" => 8,
            "builtin::std::hash::crc16" => 16,
            "builtin::std::hash::crc32" => 32,
            "builtin::std::hash::crc64" => 64,
            _ => return Err(Error::new(line, tr("Fonction CRC inconnue"))),
        };
        let [source, init, poly, xor, rin, rout] = args else {
            return Err(Error::new(
                line,
                tr(
                    "CRC · données, valeur initiale, polynôme, XOR final et deux réflexions attendus",
                ),
            ));
        };
        let data = self.pattern_data(source, parent, at)?;
        let params = Crc {
            width,
            initial: self.value(init, parent, at)?,
            polynomial: self.value(poly, parent, at)?,
            xor_out: self.value(xor, parent, at)?,
            reflect_in: self.calculate(rin, parent, at)? != 0,
            reflect_out: self.calculate(rout, parent, at)? != 0,
        };
        self.budget.check(line, at.pos.saturating_sub(at.lower))?;
        let n = params
            .checksum(&data)
            .map_err(|e| Error::new(line, e.to_string()))?;
        Ok(n.into())
    }

    pub(super) fn convert_pattern(
        &mut self,
        name: &str,
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<EnvValue> {
        let line = at.line;
        let invalid = |e: std::io::Error| Error::data(line, e.to_string());
        let result = match (name, args) {
            ("builtin::hex::dec::demangle", [value]) => {
                let text = self.pattern_string(value, parent, at)?;
                if text.len() > symbols::MAX_INPUT {
                    return Err(Error::new(line, tr("Symbole limité à 4 096 octets")));
                }
                EnvValue::Text(symbols::name(&text).unwrap_or(text))
            }
            ("builtin::hex::dec::decode", [value, enc]) => {
                let data = self.pattern_data(value, parent, at)?;
                if data.len() > MAX {
                    return Err(Error::new(line, tr("Décodage limité à 64 Kio")));
                }
                let encoding = self.pattern_string(enc, parent, at)?;
                let codec = Codec::new(&encoding, self.budget, line)?;
                EnvValue::Text(codec.decode(data).map_err(invalid)?)
            }
            ("builtin::hex::dec::encode", [value, enc]) => {
                let text = self.pattern_string(value, parent, at)?;
                let encoding = self.pattern_string(enc, parent, at)?;
                let codec = Codec::new(&encoding, self.budget, line)?;
                let data = codec.encode(&text).map_err(invalid)?;
                if data.len() > MAX {
                    return Err(Error::new(line, tr("Encodage limité à 64 Kio")));
                }
                EnvValue::Bytes(data.into())
            }
            _ => {
                return Err(Error::new(
                    line,
                    say!("Arguments incorrects pour {name}" => "Invalid arguments for {name}"),
                ));
            }
        };
        self.budget
            .charge(line, result.bytes().map_or(0, <[u8]>::len) + 32)?;
        Ok(result)
    }
}
