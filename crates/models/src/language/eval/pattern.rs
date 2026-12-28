use super::flow::Passed;
use super::*;
use crate::language::EnvValue;
use hexaforge_core::language::tr;
use hexaforge_core::say;

const OUTPUT: usize = 64 * 1024;

fn render(template: &str, values: &[EnvValue], line: usize) -> Result<String> {
    let bad_format = || Error::new(line, tr("Format attendu · {}, {:x}, {:X}, {{ ou }}"));
    let mut result = String::new();
    let mut rest = template;
    let mut values = values.iter();
    while let Some(i) = rest.find(['{', '}']) {
        result.push_str(&rest[..i]);
        rest = &rest[i..];
        if rest.starts_with("{{") || rest.starts_with("}}") {
            result.push(rest.as_bytes()[0] as char);
            rest = &rest[2..];
        } else {
            let (field, tail) = rest
                .strip_prefix('{')
                .and_then(|r| r.split_once('}'))
                .ok_or_else(bad_format)?;
            let value = values
                .next()
                .ok_or_else(|| Error::new(line, tr("Argument manquant dans le format")))?;
            match (field, value) {
                ("", v) => result.push_str(&v.to_string()),
                (fmt, EnvValue::Float(n)) if fmt.starts_with(":.") && fmt.ends_with('f') => {
                    let p = fmt[2..fmt.len() - 1]
                        .parse::<usize>()
                        .ok()
                        .filter(|n| *n <= 64)
                        .ok_or_else(bad_format)?;
                    result.push_str(&format!("{n:.p$}"));
                }
                (":x", EnvValue::Integer(n)) => result.push_str(&format!("{n:x}")),
                (":X", EnvValue::Integer(n)) => result.push_str(&format!("{n:X}")),
                (":x", EnvValue::Unsigned(n)) => result.push_str(&format!("{n:x}")),
                (":X", EnvValue::Unsigned(n)) => result.push_str(&format!("{n:X}")),
                _ => return Err(bad_format()),
            }
            rest = tail;
        }
        if result.len() > OUTPUT {
            return Err(Error::new(line, tr("Format limité à 64 Kio")));
        }
    }
    result.push_str(rest);
    if result.len() > OUTPUT {
        return Err(Error::new(line, tr("Format limité à 64 Kio")));
    }
    Ok(result)
}

impl Engine<'_, '_> {
    fn pattern_warning(&mut self, message: String, line: usize) -> Result<()> {
        if self.output.warnings.len() >= 40 {
            return Err(Error::new(line, tr("Plus de 40 avertissements du modèle")));
        }
        self.budget.charge(line, message.len() + 32)?;
        self.output.warnings.push(message);
        Ok(())
    }

    pub(super) fn env(&mut self, args: &[Value], line: usize) -> Result<EnvValue> {
        let [Value::Text(name)] = args else {
            return Err(Error::new(line, tr("env attend un nom entre guillemets")));
        };
        if let Some(value) = self.request.environment.get(name) {
            return Ok(value.clone());
        }
        self.pattern_warning(
            say!("Variable de modèle absente · {name}" => "Template variable not found · {name}"),
            line,
        )?;
        Ok(EnvValue::Text(String::new()))
    }

    pub(super) fn provider_info(&self, args: &[Value], line: usize) -> Result<EnvValue> {
        let ([Value::Text(key)] | [Value::Text(key), Value::Text(_)]) = args else {
            return Err(Error::new(
                line,
                tr("get_information attend une catégorie et un argument texte facultatif"),
            ));
        };
        let editor = &self.request.editor;
        if let Some(value) = editor.information.get(key) {
            return Ok(value.clone());
        }
        let name = editor
            .document
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or_default();
        Ok(match key.as_str() {
            "file_path" => EnvValue::Text(editor.document.clone()),
            "file_name" => EnvValue::Text(name.into()),
            "file_extension" => EnvValue::Text(
                name.rfind('.')
                    .filter(|&i| i > 0 && name != "..")
                    .map_or("", |i| &name[i..])
                    .into(),
            ),
            "size" => EnvValue::Integer((self.request.range.end - self.request.range.start).into()),
            "read_only" => EnvValue::Integer(editor.read_only.into()),
            _ => EnvValue::Integer(0),
        })
    }

    pub(super) fn pattern_value(
        &mut self,
        expr: &Value,
        parent: &str,
        at: Place,
    ) -> Result<EnvValue> {
        match expr {
            Value::Name(name) if let Some(text) = self.pattern_local_text(name) => Ok(text.clone()),
            Value::Call(name, args)
                if matches!(
                    name.as_str(),
                    "builtin::std::file::read" | "builtin::hex::http::get"
                ) =>
            {
                self.read_resource(name, args, parent, at)
            }
            Value::Call(name, args)
                if matches!(
                    name.as_str(),
                    "builtin::hex::dec::decode"
                        | "builtin::hex::dec::encode"
                        | "builtin::hex::dec::demangle"
                ) =>
            {
                self.convert_pattern(name, args, parent, at)
            }
            Value::Call(name, args)
                if matches!(
                    name.as_str(),
                    "builtin::std::mem::read_string" | "builtin::std::string::substr"
                ) =>
            {
                self.text_call(name, args, parent, at)
            }
            Value::Name(name) if let Some(Passed::Scalar(value)) = self.passed(name) => {
                Ok(value.clone())
            }
            Value::Name(name) | Value::Indexed(name, _)
                if self.local_type(name).is_none()
                    && (!self.memory.decoded.is_empty()
                        || !self.memory.wide.is_empty()
                        || !self.pending.is_empty()) =>
            {
                let path = self.object_path(expr, parent, at)?;
                let name = path.as_str();
                let local = (!parent.is_empty()).then(|| format!("{parent}.{name}"));
                if let Some(n) = local
                    .as_ref()
                    .and_then(|k| self.memory.wide.get(k))
                    .or_else(|| self.memory.wide.get(name))
                {
                    Ok(EnvValue::Unsigned(*n))
                } else if let Some(s) = local
                    .as_ref()
                    .and_then(|k| self.memory.decoded.get(k))
                    .or_else(|| self.memory.decoded.get(name))
                {
                    Ok(EnvValue::Text(s.clone()))
                } else {
                    self.lookup_numeric(name, parent, at.line)
                        .map(EnvValue::from)
                }
            }
            Value::Call(name, args) if name == "builtin::hex::prv::get_information" => {
                self.provider_info(args, at.line)
            }
            Value::Text(value) => {
                if value.len() > OUTPUT {
                    return Err(Error::new(at.line, tr("Texte limité à 64 Kio")));
                }
                Ok(EnvValue::Text(value.clone()))
            }
            Value::Call(name, args) if name == "builtin::std::env" => self.env(args, at.line),
            Value::Call(name, args) if name == "builtin::std::format" => {
                self.pattern_format(args, parent, at).map(EnvValue::Text)
            }
            Value::Call(name, args) if name == "builtin::std::time::format" => {
                self.format_time(args, parent, at).map(EnvValue::Text)
            }
            Value::Call(name, args)
                if matches!(
                    name.as_str(),
                    "builtin::std::core::formatted_value"
                        | "builtin::std::core::get_attribute_argument"
                ) =>
            {
                self.core_text(name, args, parent, at).map(EnvValue::Text)
            }
            _ => self.numeric(expr, parent, at).map(EnvValue::from),
        }
    }

    pub(super) fn pattern_values(
        &mut self,
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<Vec<EnvValue>> {
        let mut result = Vec::with_capacity(args.len());
        for arg in args {
            let first = result.len();
            if let Value::Name(name) = arg
                && let Some(Passed::Pack(items)) = self.passed(name)
            {
                if items.len() + first > 16 {
                    return Err(Error::new(
                        at.line,
                        tr("Limite de 16 arguments après expansion"),
                    ));
                }
                result.extend_from_slice(items);
            } else {
                if first >= 16 {
                    return Err(Error::new(
                        at.line,
                        tr("Limite de 16 arguments après expansion"),
                    ));
                }
                result.push(self.pattern_value(arg, parent, at)?);
            }
            for value in &result[first..] {
                let text = value.bytes().map_or(0, <[u8]>::len);
                self.budget.charge(at.line, size_of::<EnvValue>() + text)?;
            }
        }
        Ok(result)
    }

    pub(super) fn pattern_format(
        &mut self,
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<String> {
        let values = self.pattern_values(args, parent, at)?;
        let Some((template, values)) = values.split_first() else {
            return Err(Error::new(at.line, tr("Format attendu")));
        };
        let text = render(&template.to_string(), values, at.line)?;
        self.budget.charge(at.line, text.len() + 32)?;
        Ok(text)
    }

    pub(super) fn pattern_call(
        &mut self,
        name: &str,
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<i128> {
        match (name, args) {
            ("builtin::std::sizeof_pack", _) => {
                return Ok(self.pattern_values(args, parent, at)?.len() as i128);
            }
            ("builtin::std::print", _) => {
                let text = self.pattern_format(args, parent, at)?;
                if self.output.text.len() + text.len() + 1 > OUTPUT {
                    return Err(Error::new(at.line, tr("Sortie du modèle limitée à 64 Kio")));
                }
                self.output.text.push_str(&text);
                self.output.text.push('\n');
            }
            ("builtin::std::warning" | "builtin::std::error", _) => {
                let args = self.pattern_values(args, parent, at)?;
                let [message] = args.as_slice() else {
                    return Err(Error::new(at.line, tr("Un seul message attendu")));
                };
                if name == "builtin::std::error" {
                    return Err(Error::data(at.line, message.to_string()));
                }
                self.pattern_warning(message.to_string(), at.line)?;
            }
            _ => {
                return Err(Error::new(
                    at.line,
                    say!("Fonction ou arguments non pris en charge « {name} »" => "Unsupported function or arguments “{name}”"),
                ));
            }
        }
        Ok(0)
    }
}
