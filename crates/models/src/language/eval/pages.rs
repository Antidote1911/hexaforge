use super::*;
use crate::language::Page;
use hexaforge_core::language::tr;
use hexaforge_core::say;

#[derive(Clone)]
pub(super) struct Pending {
    ty: String,
    at: Place,
    count: Option<u64>,
    stride: u64,
}

// Infer a stride only from declarations with a provably fixed layout. A bounded
// walk also prevents recursive or highly shared types expanding exponentially.
impl Engine<'_, '_> {
    pub(super) fn layout(&self, ty: &str, depth: usize, work: &mut usize) -> Option<(u64, u64)> {
        if depth > 24 || *work >= 1024 {
            return None;
        }
        *work += 1;
        if let Some(s) = scalar(ty, self.request.language) {
            let bytes = match s {
                Scalar::Num(Kind::Uint(n) | Kind::Int(n) | Kind::Float(n)) => n as u64,
                Scalar::Wide(n, _) => n as u64,
                Scalar::Char => 1,
                Scalar::WideChar => 2,
                Scalar::Format(kind) => kind.width() as u64,
                _ => return None,
            };
            return Some((bytes, 1));
        }
        match self.program.types.get(ty)? {
            Definition::Alias(t) | Definition::Enum { repr: t, .. } => {
                self.layout(t, depth + 1, work)
            }
            Definition::Group {
                union,
                fields,
                parameters,
            } if parameters.is_empty() => {
                let mut bytes = 0u64;
                let mut nodes = 1u64;
                for s in fields {
                    let d = match s {
                        Statement::Read(d)
                            if d.bits.is_none()
                                && d.at.is_none()
                                && d.attrs.size.is_none()
                                && self.style(d).ok()?.position.is_none() =>
                        {
                            d
                        }
                        Statement::Endian(..) => continue,
                        _ => return None,
                    };
                    let (ty, n) = if let Some(p) = &d.pointer {
                        // The array count belongs to the target, not the address.
                        (&p.ty, 1)
                    } else {
                        let n = match &d.count {
                            None => 1,
                            Some(Count::Exact(Value::Number(n))) => *n,
                            _ => return None,
                        };
                        (&d.ty, n)
                    };
                    let (width, children) = self.layout(ty, depth + 1, work)?;
                    let span = width.checked_mul(n)?;
                    bytes = if *union {
                        bytes.max(span)
                    } else {
                        bytes.checked_add(span)?
                    };
                    nodes = nodes.saturating_add(children.saturating_mul(n));
                }
                (bytes != 0).then_some((bytes, nodes))
            }
            _ => None,
        }
    }

    pub(super) fn declared_size(
        &mut self,
        style: &Attributes,
        ty: &str,
        parent: &str,
        path: &str,
        at: Place,
    ) -> Result<Option<u64>> {
        let Some(value) = &style.size else {
            return Ok(None);
        };
        if !matches!(self.program.types.get(ty), Some(Definition::Group { .. })) {
            return Err(Error::new(
                at.line,
                tr("size attend une structure ou une union"),
            ));
        }
        let scope = if self.implicit(value).is_some() {
            path
        } else {
            parent
        };
        let size = self.attr_offset(value, scope, at)?;
        if size == 0 {
            return Err(Error::new(
                at.line,
                tr("La taille différée doit être positive"),
            ));
        }
        Ok(Some(size))
    }

    pub(super) fn page_stride(
        &self,
        ty: &str,
        n: u64,
        style: &Attributes,
        declared: Option<u64>,
        line: usize,
    ) -> Result<Option<u64>> {
        if n == 0 || style.optimize == Some(false) || self.request.language != Language::Template {
            return Ok(None);
        }
        if let Some(width) = declared {
            return Ok(Some(width));
        }
        if style.optimize.is_none() && n < 128 {
            return Ok(None);
        }
        if let Some((stride, cost)) = self.layout(ty, 0, &mut 0) {
            return Ok(
                (style.optimize == Some(true) || n.saturating_mul(cost) >= 8192).then_some(stride),
            );
        }
        if style.optimize == Some(true) {
            return Err(Error::new(
                line,
                tr("Taille variable, utilisez optimize=false ou déclarez size"),
            ));
        }
        Ok(None)
    }

    fn bounded(&self, at: Place, stride: u64) -> Result<Place> {
        Ok(Place {
            lower: at.pos,
            upper: self.checked(at, stride)?,
            ..at
        })
    }

    pub(super) fn sized(&mut self, f: &mut Field, ty: &str, at: Place, size: u64) -> Result<()> {
        let at = self.bounded(at, size)?;
        // Loading a page must not change outer variables and move unrelated fields.
        let protected = std::mem::replace(&mut self.protected_scopes, self.locals.len());
        let bits = self.bits;
        let display = self.display;
        self.bits.reset_shift();
        let result = self.one(f, ty, at, &[], "");
        self.bits = bits;
        self.display = display;
        self.protected_scopes = protected;
        result?;
        self.remember(f)?;
        if f.range.end != at.upper {
            return Err(Error::new(
                at.line,
                say!(
                    "{} · taille de {size} octets annoncée, {} lus" => "{} · declared size of {size} bytes, {} read",
                    f.path,
                    f.range.end - at.pos
                ),
            ));
        }
        Ok(())
    }

    pub(super) fn defer(
        &mut self,
        f: &mut Field,
        ty: &str,
        at: Place,
        count: Option<u64>,
        stride: u64,
        style: &Attributes,
    ) -> Result<()> {
        let total = count.unwrap_or(1);
        let width = total
            .checked_mul(stride)
            .ok_or_else(|| Error::new(at.line, tr("Taille du tableau hors limites")))?;
        let end = self.checked(at, width)?;
        let loaded = self.windows.get(&f.path).cloned().unwrap_or(0..0);
        if loaded.end > total || loaded.start > loaded.end {
            return Err(Error::new(at.line, tr("Page du modèle hors limites")));
        }
        self.budget.charge(at.line, 256 + f.path.len() + ty.len())?;
        let pending = Pending {
            ty: ty.into(),
            at,
            count,
            stride,
        };
        f.color = [114, 211, 183];
        if count.is_some() {
            for i in loaded.clone() {
                let loc = Place {
                    pos: at.pos + i * stride,
                    depth: at.depth + 1,
                    ..at
                };
                let mut child = self.new_field(&format!("[{i}]"), ty, &f.path, loc)?;
                self.sized(&mut child, ty, loc, stride)?;
                self.decorate(&mut child, ty, style, loc)?;
                f.children.push(child);
            }
            f.value = if loaded.is_empty() {
                say!("{total} éléments · sur demande" => "{total} elements · on demand")
            } else {
                say!("{}–{} sur {total}" => "{}–{} of {total}", loaded.start, loaded.end - 1)
            };
        } else if loaded.is_empty() {
            f.value = say!("{stride} o · sur demande" => "{stride} B · on demand");
        } else {
            self.sized(f, ty, at, stride)?;
            f.value = say!("{stride} o · chargé" => "{stride} B · loaded");
        }
        f.range.end = end;
        f.page = Some(Box::new(Page {
            element_kind: match scalar(ty, self.request.language) {
                Some(Scalar::Num(kind)) if count.is_some() && kind.width(&[]) as u64 == stride => {
                    Some(kind)
                }
                _ => None,
            },
            total,
            stride,
            loaded,
            array: count.is_some(),
        }));
        self.pending.insert(f.path.clone(), pending);
        Ok(())
    }

    // Reading a deferred member in an expression only decodes its own record.
    // It does not replace the page currently displayed in the result tree.
    pub(super) fn field_value(&mut self, path: &str, line: usize) -> Result<Option<i128>> {
        let mut path = path.to_owned();
        if let Some((prefix, suffix)) = path.rsplit_once('.')
            && let Some(alias) = self.aliases.get(prefix)
        {
            path = format!("{alias}.{suffix}");
        }
        if let Some(script) = &self.script
            && let Some(n) = script.integer(&self.source, &path, line)?
        {
            return Ok(Some(n));
        }
        if let Some(&v) = self.values.get(&path) {
            return Ok(Some(v));
        }
        for (split, _) in path.match_indices(['[', '.']) {
            let key = &path[..split];
            let Some(p) = self.pending.get(key).cloned() else {
                continue;
            };
            let (at, item) = if let Some(n) = p.count {
                let Some((index, _)) = path[split..]
                    .strip_prefix('[')
                    .and_then(|s| s.split_once(']'))
                else {
                    continue;
                };
                let index = index
                    .parse::<u64>()
                    .map_err(|_| Error::new(line, tr("Indice de tableau invalide")))?;
                if index >= n {
                    return Ok(None);
                }
                (
                    Place {
                        pos: p.at.pos + index * p.stride,
                        depth: p.at.depth + 1,
                        ..p.at
                    },
                    format!("{key}[{index}]"),
                )
            } else {
                (p.at, key.to_owned())
            };
            if self.loaded.insert(item.clone()) {
                let mut child = self.new_field(&item, &p.ty, "", at)?;
                self.sized(&mut child, &p.ty, at, p.stride)?;
            }
            if let Some(&v) = self.values.get(&path) {
                return Ok(Some(v));
            }
        }
        Ok(None)
    }
}
