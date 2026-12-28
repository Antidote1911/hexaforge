//! Searches run on a private range of the current revision. Returned positions
//! are relative to the script window, even for a nonzero search start.
mod strings;
use super::*;
use hexaforge_core::language::tr;
use hexaforge_core::say;
use hexaforge_editor::{inspector::Number, text::expressions};
use regex::bytes::{Regex, RegexBuilder};
use std::fmt::Write;

pub(in super::super) fn constant(name: &str) -> Option<i128> {
    match name {
        "FINDMETHOD_NORMAL" => Some(0),
        "FINDMETHOD_WILDCARDS" => Some(1),
        "FINDMETHOD_REGEX" => Some(2),
        _ => strings::constant(name),
    }
}

#[derive(Clone, Copy)]
struct Hit {
    start: u64,
    size: u64,
    kind: u8,
}

fn push(hits: &mut Vec<Hit>, hit: Hit, budget: &mut Budget<'_>, line: usize) -> Result<()> {
    if hits.len() == expressions::MAX_MATCHES {
        return Err(Error::new(
            line,
            tr("Plus de 100 000 résultats, réduisez la plage de recherche"),
        ));
    }
    budget.charge(line, 3 * size_of::<Hit>())?;
    hits.push(hit);
    Ok(())
}

#[derive(Clone)]
pub(super) struct Results {
    pub ty: &'static str,
    slot: usize,
    hits: Arc<[Hit]>,
}

pub(super) fn result_type(ty: &str) -> Option<&'static str> {
    match ty {
        "TFindResults" => Some("TFindResults"),
        "TFindStringsResults" => Some("TFindStringsResults"),
        _ => None,
    }
}

enum Matcher {
    Bytes(Regex),
    Float {
        kind: Kind,
        target: f64,
        tolerance: f64,
    },
}

struct Data {
    bytes: Vec<u8>,
    text: bool,
    wide: bool,
    float: Option<(Kind, f64)>,
}

struct Search {
    matcher: Matcher,
    whole: bool,
    wide: bool,
    big: bool,
    start: u64,
    data: Vec<u8>,
}

pub(in super::super) struct Cursor {
    search: Search,
    last: Hit,
}

struct Query {
    search: Search,
    forward: bool,
    replace: Option<Vec<u8>>,
    pad: bool,
}

impl Search {
    fn word(&self, pos: usize) -> bool {
        let Some(&first) = self.data.get(pos) else {
            return false;
        };
        let c = if self.wide {
            let Some(&second) = self.data.get(pos + 1) else {
                return false;
            };
            let pair = [first, second];
            let unit = if self.big {
                u16::from_be_bytes(pair)
            } else {
                u16::from_le_bytes(pair)
            };
            char::from_u32(unit.into()).unwrap_or_default()
        } else {
            first as char
        };
        c == '_' || c.is_alphanumeric()
    }

    fn next(&self, mut pos: usize, budget: &mut Budget<'_>, line: usize) -> Result<Option<Hit>> {
        let len = self.data.len();
        let mut check = pos.saturating_add(16384);
        while pos < len {
            if pos >= check {
                budget.check(line, pos as u64)?;
                check = pos.saturating_add(16384);
            }
            let (start, end) = match &self.matcher {
                Matcher::Bytes(re) => {
                    let Some(m) = re.find_at(&self.data, pos) else {
                        break;
                    };
                    (m.start(), m.end())
                }
                Matcher::Float {
                    kind,
                    target,
                    tolerance,
                } => {
                    let v = match kind.number(&self.data[pos..], self.big) {
                        Some(Number::Single(n)) => n as f64,
                        Some(Number::Double(n)) => n,
                        _ => break,
                    };
                    if !v.is_finite() || (v - target).abs() > *tolerance {
                        pos += 1;
                        continue;
                    }
                    (pos, pos + kind.width(&[]))
                }
            };
            let width = if self.wide { 2 } else { 1 };
            if end > start
                && (!self.whole
                    || !(start.checked_sub(width).is_some_and(|p| self.word(p)) || self.word(end)))
            {
                return Ok(Some(Hit {
                    start: self.start + start as u64,
                    size: (end - start) as u64,
                    kind: 0,
                }));
            }
            pos = start + 1;
        }
        Ok(None)
    }

    fn scan(
        &self,
        previous: Option<Hit>,
        forward: bool,
        all: bool,
        budget: &mut Budget<'_>,
        line: usize,
    ) -> Result<Vec<Hit>> {
        let mut hits = vec![];
        let mut pos = match previous {
            Some(h) if forward => (h.start - self.start + h.size) as usize,
            _ => 0,
        };
        let limit = match previous {
            Some(h) if !forward => (h.start - self.start) as usize,
            _ => self.data.len(),
        };
        let mut next_check = 0;
        while pos < limit {
            if pos >= next_check {
                budget.check(line, pos as u64)?;
                next_check = pos + 16384;
            }
            let Some(hit) = self.next(pos, budget, line)? else {
                break;
            };
            pos = (hit.start - self.start + hit.size) as usize;
            if pos > limit {
                break;
            }
            if all {
                push(&mut hits, hit, budget, line)?;
            } else {
                hits.clear();
                hits.push(hit);
                if forward {
                    break;
                }
            }
        }
        budget.check(line, pos as u64)?;
        if !forward {
            hits.reverse()
        }
        Ok(hits)
    }
}

impl Engine<'_, '_> {
    fn search_data(&mut self, expr: &Value, parent: &str, at: Place) -> Result<Data> {
        if let Value::Name(name) = expr {
            let key = self.qualify(name, parent);
            let label = self
                .local_type(&key)
                .or_else(|| self.objects.get(&key).map(|o| o.ty.as_str()));
            if let Some((ty, _)) = label.and_then(|s| s.split_once('[')) {
                let kind = scalar(self.resolve(ty, at.line)?, Language::Template);
                if matches!(kind, Some(Scalar::Num(Kind::Uint(1)))) {
                    let buf = self.byte_buffer(expr, parent, at)?;
                    let len = match &buf {
                        binary::Buffer::Local(data) => data.len() as u64,
                        binary::Buffer::Mapped(_, range) => range.end - range.start,
                    };
                    if len > 65536 {
                        return Err(Error::new(at.line, tr("Motif limité à 64 Kio")));
                    }
                    self.budget.charge(at.line, len as usize)?;
                    return Ok(Data {
                        bytes: buf.prefix(len as usize, at)?,
                        text: false,
                        wide: false,
                        float: None,
                    });
                }
            }
        }
        if self.is_string(expr, parent) {
            let units = self.string_value(expr, parent, at)?;
            let wide = units.wide;
            let data = &units.data[..units.len()];
            let bytes = if wide {
                data.iter()
                    .flat_map(|u| {
                        if at.big {
                            u.to_be_bytes()
                        } else {
                            u.to_le_bytes()
                        }
                    })
                    .collect()
            } else {
                data.iter().map(|&u| u as u8).collect()
            };
            return Ok(Data {
                bytes,
                text: true,
                wide,
                float: None,
            });
        }
        let (kind, n) = self.typed_numeric(expr, parent, at, false)?;
        Ok(Data {
            bytes: n.encode(kind, at.big, at.line)?,
            text: false,
            wide: false,
            float: matches!(kind, Kind::Float(_)).then(|| (kind, n.float())),
        })
    }

    fn query(&mut self, args: &[Value], replace: bool, parent: &str, at: Place) -> Result<Query> {
        let bad = || Error::new(at.line, tr("Arguments incorrects pour la recherche"));
        if !(if replace { 2..=11 } else { 1..=9 }).contains(&args.len()) {
            return Err(bad());
        }
        let needle = self.search_data(&args[0], parent, at)?;
        let replacement = if replace {
            Some(self.search_data(&args[1], parent, at)?.bytes)
        } else {
            None
        };
        let mut opts = [1, 0, 0, 0, 1, 0, 0, 0, 24];
        let mut tolerance = 0.;
        for (i, arg) in args[1 + usize::from(replace)..].iter().enumerate() {
            if i == 3 {
                tolerance = self.numeric(arg, parent, at)?.float();
            } else {
                opts[if !replace && i == 7 { 8 } else { i }] = self.value(arg, parent, at)?;
            }
        }
        let [case, whole, method, _, dir, start, size, pad, wildcard] = opts;
        if dir > 1
            || method > 2
            || tolerance < 0.
            || needle.bytes.is_empty()
            || (method != 0 && (!needle.text || needle.wide))
        {
            return Err(bad());
        }
        let range = self.tool_range(start, size, at)?;
        let len = range.end - range.start;
        if len > if replace { 65536 } else { 4 << 20 } {
            return Err(Error::new(
                at.line,
                if replace {
                    tr("Remplacement limité à 64 Kio")
                } else {
                    tr("Recherche limitée à 4 Mio")
                },
            ));
        }
        self.budget
            .charge(at.line, len as usize + 1024 + needle.bytes.len() * 16)?;
        self.budget.check(at.line, 0)?;
        let matcher = if let Some((kind, target)) = needle.float
            && tolerance > 0.
        {
            Matcher::Float {
                kind,
                target,
                tolerance,
            }
        } else {
            let pattern = if method == 0 {
                let mut pattern = String::new();
                for b in needle.bytes {
                    let _ = write!(pattern, "\\x{b:02X}");
                }
                pattern
            } else {
                let pattern = String::from_utf8(needle.bytes).map_err(|_| bad())?;
                if method == 1 {
                    expressions::expand_wildcards(
                        &pattern,
                        u16::try_from(wildcard).map_err(|_| bad())?,
                    )
                    .map_err(|e| Error::new(at.line, e.to_string()))?
                } else {
                    pattern
                }
            };
            self.budget.charge(at.line, pattern.len() * 8)?;
            let re = RegexBuilder::new(&pattern)
                .unicode(false)
                .case_insensitive(needle.text && case == 0)
                .size_limit(1 << 20)
                .dfa_size_limit(1 << 20)
                .build()
                .map_err(|e| Error::new(at.line, e.to_string()))?;
            Matcher::Bytes(re)
        };
        let data = self
            .source
            .slice(range)
            .map_err(|e| Error::new(at.line, e.to_string()))?;
        Ok(Query {
            search: Search {
                matcher,
                whole: needle.text && whole != 0,
                wide: needle.wide,
                big: at.big,
                start,
                data,
            },
            forward: dir == 1,
            replace: replacement,
            pad: pad != 0,
        })
    }

    pub(super) fn find_call(
        &mut self,
        name: &str,
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<i128> {
        if name == "FindNext" {
            let forward = match args {
                [] => true,
                [arg] => match self.value(arg, parent, at)? {
                    0 => false,
                    1 => true,
                    _ => return Err(Error::new(at.line, tr("Direction de recherche incorrecte"))),
                },
                _ => {
                    return Err(Error::new(
                        at.line,
                        tr("FindNext attend au plus une direction"),
                    ));
                }
            };
            let Some(cursor) = &mut self.search else {
                return Ok(-1);
            };
            let hits =
                cursor
                    .search
                    .scan(Some(cursor.last), forward, false, self.budget, at.line)?;
            let Some(&hit) = hits.first() else {
                return Ok(-1);
            };
            cursor.last = hit;
            return Ok(hit.start.into());
        }
        let Query {
            search,
            forward,
            replace,
            pad,
        } = self.query(args, name == "ReplaceAll", parent, at)?;
        let mut hits = search.scan(None, forward, replace.is_some(), self.budget, at.line)?;
        let Some(replacement) = replace else {
            self.search = hits.first().map(|&last| Box::new(Cursor { search, last }));
            return Ok(hits.first().map_or(-1, |hit| hit.start.into()));
        };
        if hits.is_empty() {
            return Ok(0);
        }
        if !forward {
            hits.reverse()
        }
        let mut size = search.data.len();
        for hit in &hits {
            let len = hit.size as usize;
            size = size - len
                + if pad {
                    len.max(replacement.len())
                } else {
                    replacement.len()
                };
        }
        if size > 65536 {
            return Err(Error::new(
                at.line,
                tr("Résultat de ReplaceAll supérieur à 64 Kio"),
            ));
        }
        self.budget.charge(at.line, size)?;
        let mut result = Vec::with_capacity(size);
        let mut pos = 0;
        for hit in &hits {
            let begin = (hit.start - search.start) as usize;
            result.extend_from_slice(&search.data[pos..begin]);
            result.extend_from_slice(&replacement);
            if pad {
                result.resize(
                    result.len() + (hit.size as usize).saturating_sub(replacement.len()),
                    0,
                );
            }
            pos = begin + hit.size as usize;
        }
        result.extend_from_slice(&search.data[pos..]);
        let pos = self.request.range.start + search.start;
        self.script_replace(Place { pos, ..at }, search.data.len() as u64, result)?;
        Ok(hits.len() as i128)
    }

    pub(super) fn search_member(&self, key: &str, line: usize) -> Option<Result<i128>> {
        let (root, member) = key.split_once('.')?;
        let results = self.locals[self.visible_scope(root)?].results.get(root)?;
        if member == "count" {
            return Some(Ok(results.hits.len() as i128));
        }
        let bad = || {
            Error::new(
                line,
                say!("Membre ou indice de recherche invalide « {key} »" => "Invalid search member or index “{key}”"),
            )
        };
        let get = || {
            let (field, index) = member.strip_suffix(']')?.split_once('[')?;
            let hit = results.hits.get(index.parse::<usize>().ok()?)?;
            Some(match field {
                "start" => hit.start.into(),
                "size" => hit.size.into(),
                "type" if results.ty == "TFindStringsResults" => hit.kind.into(),
                _ => return None,
            })
        };
        Some(get().ok_or_else(bad))
    }

    fn search_results(
        &mut self,
        ty: &str,
        expr: &Value,
        parent: &str,
        at: Place,
    ) -> Result<Arc<[Hit]>> {
        match expr {
            Value::Call(name, args) if name == "FindAll" && ty == "TFindResults" => {
                let q = self.query(args, false, parent, at)?;
                Ok(q.search
                    .scan(None, q.forward, true, self.budget, at.line)?
                    .into())
            }
            Value::Call(name, args) if name == "FindStrings" && ty == "TFindStringsResults" => {
                self.find_strings(args, parent, at)
            }
            Value::Name(name) if self.local_type(name) == Some(ty) => {
                let i = self.visible_scope(name).unwrap();
                Ok(self.locals[i].results[name].hits.clone())
            }
            _ => Err(Error::new(
                at.line,
                say!("Résultat {ty} attendu" => "Expected a {ty} result"),
            )),
        }
    }

    pub(super) fn declare_results(
        &mut self,
        ty: &'static str,
        name: &str,
        init: Option<&Value>,
        fixed: bool,
        parent: &str,
        at: Place,
    ) -> Result<()> {
        let hits = match init {
            Some(expr) => self.search_results(ty, expr, parent, at)?,
            None => Arc::default(),
        };
        let slot = self.record_local(ty, name, hits.len() as i128, fixed, at.line, parent)?;
        self.recorded[slot].text = Some(say!("{} résultat(s)" => "Results: {}", hits.len()));
        self.locals
            .last_mut()
            .unwrap()
            .results
            .insert(name.into(), Results { ty, slot, hits });
        Ok(())
    }

    pub(super) fn assign_results(
        &mut self,
        name: &str,
        expr: &Value,
        parent: &str,
        at: Place,
    ) -> Result<()> {
        let i = self.visible_scope(name).unwrap();
        let r = &self.locals[i].results[name];
        let (slot, ty) = (r.slot, r.ty);
        if i < self.protected_scopes || self.recorded[slot].fixed {
            return Err(Error::new(at.line, tr("Résultats de recherche protégés")));
        }
        let hits = self.search_results(ty, expr, parent, at)?;
        self.recorded[slot].value = hits.len() as i128;
        self.recorded[slot].text = Some(say!("{} résultat(s)" => "Results: {}", hits.len()));
        self.locals[i].results.get_mut(name).unwrap().hits = hits;
        Ok(())
    }
}
