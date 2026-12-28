use super::{Language, Parser, Result, Value};
use hexaforge_core::language::tr;
use hexaforge_core::say;
use std::sync::Arc;
pub(in super::super) type PatternAttributes =
    Arc<std::collections::BTreeMap<String, Option<String>>>;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in super::super) enum Edit {
    Check,
    Flags,
    Color,
    None,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in super::super) enum NumberFormat {
    Decimal,
    Hex,
    Both,
    Octal,
    Binary,
}

#[derive(Default, Clone)]
pub(in super::super) struct Attributes {
    pub pattern: Option<PatternAttributes>,
    pub hidden: Option<bool>,
    pub edit: Option<Edit>,
    pub read: Option<Arc<[String]>>,
    pub write: Option<Arc<[String]>>,
    pub format: Option<NumberFormat>,
    pub background_scale: Option<f64>,
    pub position: Option<(bool, Arc<Value>)>,
    pub foreground: Option<Arc<Value>>,
    pub background: Option<Arc<Value>>,
    pub name: Option<Arc<Value>>,
    pub comment: Option<Arc<Value>>,
    pub hidden_if: Option<Arc<Value>>,
    pub style: Option<String>,
    pub open: Option<crate::Open>,
    pub warn: Option<bool>,
    pub reader: Option<Arc<Value>>,
    pub writer: Option<Arc<Value>>,
    pub size: Option<Arc<Value>>,
    pub disasm: Option<Arc<Value>>,
    pub optimize: Option<bool>,
    pub pointer_base: Option<String>,
}
impl Attributes {
    pub fn inherit(&mut self, parent: &Self) {
        if let Some(inherited) = &parent.pattern {
            match &mut self.pattern {
                None => self.pattern = Some(inherited.clone()),
                Some(own) => {
                    for (name, value) in inherited.iter() {
                        Arc::make_mut(own)
                            .entry(name.clone())
                            .or_insert_with(|| value.clone());
                    }
                }
            }
        }
        if self.hidden.is_none() && self.hidden_if.is_none() {
            self.hidden = parent.hidden;
            self.hidden_if.clone_from(&parent.hidden_if);
        }
        self.edit = self.edit.or(parent.edit);
        if self.read.is_none() {
            self.read.clone_from(&parent.read);
        }
        if self.write.is_none() {
            self.write.clone_from(&parent.write);
        }
        self.format = self.format.or(parent.format);
        self.open = self.open.or(parent.open);
        self.warn = self.warn.or(parent.warn);
        if self.position.is_none() {
            self.position.clone_from(&parent.position);
        }
        if self.style.is_none() {
            self.style.clone_from(&parent.style);
        }
        for (attr, default) in [
            (&mut self.foreground, &parent.foreground),
            (&mut self.background, &parent.background),
            (&mut self.comment, &parent.comment),
            (&mut self.name, &parent.name),
            (&mut self.reader, &parent.reader),
            (&mut self.writer, &parent.writer),
        ] {
            if attr.is_none() {
                attr.clone_from(default);
            }
        }
        self.optimize = self.optimize.or(parent.optimize);
        if self.disasm.is_none() {
            self.disasm.clone_from(&parent.disasm);
        }
        if self.size.is_none() {
            self.size.clone_from(&parent.size);
        }
    }
}

impl Parser<'_> {
    // These are declarative channel maps, never executable format strings.
    fn channels(&mut self, write: bool) -> Result<Arc<[String]>> {
        self.expect(if write { "SScanf" } else { "Str" })?;
        self.expect("(")?;
        if write {
            self.expect("value")?;
            self.expect(",")?;
        }
        let count = match self.peek() {
            "\"#%02X%02X%02X\"" | "\"#%02x%02x%02x\"" => 3,
            "\"#%02X%02X%02X%02X\"" | "\"#%02x%02x%02x%02x\"" => 4,
            _ => return Err(self.error(tr("Format de couleur #RRGGBB ou #RRGGBBAA attendu"))),
        };
        self.i += 1;
        let mut channels = Vec::new();
        for _ in 0..count {
            self.expect(",")?;
            let name = self.identifier()?;
            if channels.contains(&name) {
                return Err(self.error(tr("Composante de couleur en double")));
            }
            channels.push(name);
        }
        self.expect(")")?;
        Ok(channels.into())
    }

    pub(super) fn attributes(&mut self) -> Result<Attributes> {
        let mut attrs = Attributes::default();
        if self.language == Language::Pattern {
            while self.peek() == "[" && self.ahead(1) == "[" {
                self.i += 2;
                loop {
                    let name = self.identifier()?;
                    let mut argument = None;
                    match name.as_str() {
                        "hidden" if attrs.hidden.is_none() => attrs.hidden = Some(true),
                        "name" | "comment" | "color" | "pointer_base" => {
                            self.expect("(")?;
                            let Value::Text(value) = self.value()? else {
                                return Err(
                                    self.error(tr("Texte attendu dans l’attribut de rendu"))
                                );
                            };
                            self.expect(")")?;
                            argument = Some(value.clone());
                            match name.as_str() {
                                "pointer_base" if attrs.pointer_base.is_none() => {
                                    attrs.pointer_base = Some(self.names.resolve(value, false))
                                }
                                "name" if attrs.name.is_none() => {
                                    attrs.name = Some(Arc::new(Value::Text(value)))
                                }
                                "comment" if attrs.comment.is_none() => {
                                    attrs.comment = Some(Arc::new(Value::Text(value)))
                                }
                                "color" if attrs.background.is_none() && value.len() == 6 => {
                                    let rgb = u32::from_str_radix(&value, 16)
                                        .map_err(|_| self.error(tr("Couleur RRVVBB attendue")))?;
                                    attrs.background = Some(Arc::new(Value::Number(
                                        (rgb.swap_bytes() >> 8).into(),
                                    )));
                                }
                                _ => {
                                    return Err(self.error(tr(
                                        "Attribut répété ou couleur RRVVBB incorrecte",
                                    )));
                                }
                            }
                        }
                        _ => {
                            return Err(self.error(&say!("Attribut inconnu ou répété · {name}" => "Unknown or repeated attribute · {name}")));
                        }
                    }
                    Arc::make_mut(attrs.pattern.get_or_insert_with(Default::default))
                        .insert(name, argument);
                    if !self.eat(",") {
                        break;
                    }
                }
                self.expect("]")?;
                self.expect("]")?;
            }
            return Ok(attrs);
        }
        if self.language != Language::Template || !self.eat("<") {
            return Ok(attrs);
        }
        loop {
            let key = self.identifier()?;
            self.expect("=")?;
            match key.as_str() {
                "disasm" if attrs.disasm.is_none() => {
                    attrs.disasm = Some(Arc::new(if self.eat("(") {
                        let value = self.value()?;
                        self.expect(")")?;
                        value
                    } else {
                        Value::Name(self.identifier()?)
                    }));
                }
                "size" if attrs.size.is_none() => {
                    attrs.size = Some(Arc::new(self.attribute_value()?))
                }
                "pos" | "localpos" if attrs.position.is_none() => {
                    attrs.position = Some((key == "localpos", Arc::new(self.attribute_value()?)))
                }
                "name" if attrs.name.is_none() => {
                    attrs.name = Some(Arc::new(self.attribute_value()?))
                }
                "comment" if attrs.comment.is_none() => {
                    attrs.comment = Some(Arc::new(self.attribute_value()?))
                }
                "bgcolor" if attrs.background.is_none() => {
                    attrs.background = Some(Arc::new(self.attribute_value()?))
                }
                "fgcolor" if attrs.foreground.is_none() => {
                    attrs.foreground = Some(Arc::new(self.attribute_value()?))
                }
                "style" if attrs.style.is_none() => attrs.style = Some(self.identifier()?),
                "open" if attrs.open.is_none() => {
                    attrs.open = Some(match self.peek() {
                        "true" => crate::Open::Expanded,
                        "false" => crate::Open::Collapsed,
                        "suppress" => crate::Open::Suppress,
                        _ => return Err(self.error(tr("Ouverture attendue · true, false ou suppress"))),
                    });
                    self.i += 1;
                }
                "warn" if attrs.warn.is_none() => {
                    let enabled = self.eat("true");
                    if !enabled {
                        self.expect("false")?;
                    }
                    attrs.warn = Some(enabled);
                }
                "optimize" if attrs.optimize.is_none() => {
                    let enabled = self.eat("true");
                    if !enabled {
                        self.expect("false")?;
                    }
                    attrs.optimize = Some(enabled);
                }
                "hidden" if attrs.hidden.is_none() && attrs.hidden_if.is_none() => {
                    if self.eat("true") {
                        attrs.hidden = Some(true);
                    } else if self.eat("false") {
                        attrs.hidden = Some(false);
                    } else {
                        attrs.hidden_if = Some(Arc::new(self.attribute_value()?));
                    }
                }
                "edit" if attrs.edit.is_none() => {
                    attrs.edit = Some(match self.peek() {
                        "check" => Edit::Check,
                        "flags" => Edit::Flags,
                        "color" => Edit::Color,
                        "none" => Edit::None,
                        _ => return Err(self.error(tr("Éditeur de champ inconnu"))),
                    });
                    self.i += 1;
                }
                "read" if attrs.read.is_none() && attrs.reader.is_none() => {
                    if self.peek() == "Str"
                        && matches!(
                            self.ahead(2),
                            "\"#%02X%02X%02X\""
                                | "\"#%02x%02x%02x\""
                                | "\"#%02X%02X%02X%02X\""
                                | "\"#%02x%02x%02x%02x\""
                        )
                    {
                        attrs.read = Some(self.channels(false)?);
                    } else {
                        attrs.reader = Some(Arc::new(self.attribute_value()?));
                    }
                }
                "write" if attrs.write.is_none() && attrs.writer.is_none() => {
                    if self.peek() == "SScanf" {
                        attrs.write = Some(self.channels(true)?);
                    } else if self.eat("(") {
                        self.expect("this")?;
                        self.expect("=")?;
                        attrs.writer = Some(Arc::new(self.value()?));
                        self.expect(")")?;
                    } else {
                        attrs.writer = Some(Arc::new(Value::Name(self.identifier()?)));
                    }
                }
                "format" if attrs.format.is_none() => {
                    attrs.format = Some(match self.peek() {
                        "decimal" => NumberFormat::Decimal,
                        "hex" => NumberFormat::Hex,
                        "decimalhex" => NumberFormat::Both,
                        "octal" => NumberFormat::Octal,
                        "binary" => NumberFormat::Binary,
                        _ => return Err(self.error(tr("Format numérique inconnu"))),
                    });
                    self.i += 1;
                }
                _ => return Err(self.error(&say!("Attribut « {key} » inconnu ou répété" => "Unknown or repeated attribute “{key}”"))),
            }
            if self.eat(">") {
                break;
            }
            self.expect(",")?;
        }
        Ok(attrs)
    }
}
