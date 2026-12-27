//! Evaluate an immutable snapshot in dependency order. A failure only blocks its consumers.
mod loops;
mod math;
use super::{crypto, data::*, figure::Figure};
use crate::{interface::tr, tab::hex_string, transfer::format::Format};
use hexaforge_core::Snapshot;
use std::{collections::BTreeMap, io, ops::Range, sync::Arc};

const MAX_BUF: usize = 4 << 20;
const MAX_TOTAL: usize = 32 << 20;

#[derive(Clone)]
pub(super) struct Input {
    pub source: Snapshot,
    pub selection: Option<Range<u64>>,
    pub model: Option<Arc<hexaforge_models::Report>>,
    pub keys: crypto::Keys,
}

impl Input {
    pub fn matches(&self, other: &Self) -> bool {
        self.source.same_root(&other.source)
            && (Arc::ptr_eq(&self.keys, &other.keys)
                || self.keys.is_empty() && other.keys.is_empty())
            && self.selection == other.selection
            && match (&self.model, &other.model) {
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                (None, None) => true,
                _ => false,
            }
    }
}

#[derive(Default)]
pub(super) struct Report {
    returned: BTreeMap<Key, Value>,
    pub figures: BTreeMap<Key, Figure>,
    pub entries: BTreeMap<Key, Result<String, String>>,
    pub overlays: BTreeMap<Key, (u64, Arc<[u8]>)>,
}

impl Report {
    pub fn errors(&self) -> usize {
        self.entries.values().filter(|v| v.is_err()).count()
    }

    // Only the visible bytes are composed, in node id order. Higher ids win.
    pub fn window(&self, range: Range<u64>) -> Vec<Option<u8>> {
        if self.overlays.is_empty() {
            return vec![];
        }
        let mut window = vec![None; (range.end - range.start) as usize];
        for (base, bytes) in self.overlays.values() {
            let from = range.start.max(*base);
            let end = range.end.min(*base + bytes.len() as u64);
            if from >= end {
                continue;
            }
            let src = &bytes[(from - *base) as usize..(end - *base) as usize];
            let dst = &mut window[(from - range.start) as usize..];
            for (slot, &byte) in dst.iter_mut().zip(src) {
                *slot = Some(byte);
            }
        }
        window
    }
}

#[derive(Debug, Clone)]
enum Value {
    Num(i128),
    Real(f64),
    Bytes(Arc<[u8]>),
}

impl Value {
    fn number(&self) -> Result<i128, String> {
        if let Self::Num(i) = self {
            Ok(*i)
        } else {
            Err(tr("Entier attendu.").into())
        }
    }
    fn unsigned(&self) -> Result<u64, String> {
        u64::try_from(self.number()?).map_err(|_| tr("Entier positif ou nul attendu.").into())
    }
    fn bytes(&self) -> Result<&[u8], String> {
        if let Self::Bytes(b) = self {
            Ok(b)
        } else {
            Err(tr("Tampon attendu.").into())
        }
    }
    fn display(&self) -> String {
        match self {
            Self::Num(v) => v.to_string(),
            Self::Real(v) => v.to_string(),
            Self::Bytes(b) => {
                let show = b.len().min(64);
                let mut s = hex_string(&b[..show]);
                if show < b.len() {
                    s.push_str(" …")
                }
                if s.is_empty() {
                    tr("Tampon vide").to_owned()
                } else {
                    s
                }
            }
        }
    }
}

fn integer(s: &str) -> Result<i128, String> {
    let s = s.trim();
    let (sign, rest) = s.strip_prefix('-').map_or(("", s), |v| ("-", v));
    if let Some(hex) = rest.strip_prefix("0x").or_else(|| rest.strip_prefix("0X")) {
        i128::from_str_radix(&format!("{sign}{hex}"), 16)
    } else {
        s.parse()
    }
    .map_err(|_| tr("Entier décimal ou hexadécimal invalide.").into())
}

fn span(start: u64, size: u64, len: u64) -> Result<Range<u64>, String> {
    start
        .checked_add(size)
        .filter(|end| *end <= len)
        .map(|end| start..end)
        .ok_or_else(|| tr("Plage hors du document.").into())
}

fn limit() -> String {
    tr("Limite de 4 Mio par tampon.").into()
}

fn size(count: u64) -> Result<usize, String> {
    if count > MAX_BUF as u64 {
        Err(limit())
    } else {
        Ok(count as usize)
    }
}

fn decode(format: Format, bytes: &[u8]) -> Result<Vec<u8>, String> {
    let s = std::str::from_utf8(bytes).map_err(|_| tr("Texte UTF-8 invalide."))?;
    format.decode(s).map_err(|e| e.to_string())
}

fn buffer(kind: Kind, a: &[Value]) -> Result<Vec<u8>, String> {
    let src = a[0].bytes()?;
    Ok(match kind {
        Kind::Reverse => src.iter().rev().copied().collect(),
        Kind::Join => {
            let tail = a[1].bytes()?;
            size((src.len() + tail.len()) as u64)?;
            [src, tail].concat()
        }
        Kind::Slice => {
            let start = a[1].unsigned()?;
            let end = a[2].unsigned()?;
            if start >= end || end > src.len() as u64 {
                return Err(tr("Intervalle du tampon invalide.").into());
            }
            src[start as usize..end as usize].to_vec()
        }
        Kind::Repeat => {
            let count = a[1].unsigned()?;
            if src.is_empty() {
                return Ok(vec![]);
            }
            size((src.len() as u64).checked_mul(count).ok_or_else(limit)?)?;
            src.repeat(count as usize)
        }
        Kind::Patch => {
            let patch = a[1].bytes()?;
            let at = a[2].unsigned()?;
            if at >= src.len() as u64 {
                return Err(tr("Début hors du tampon.").into());
            }
            let at = at as usize;
            let len = src.len().max(at + patch.len());
            size(len as u64)?;
            let mut out = src.to_vec();
            out.resize(len, 0);
            out[at..at + patch.len()].copy_from_slice(patch);
            out
        }
        Kind::Hex => decode(Format::Hex, src)?,
        Kind::Base64 => decode(Format::Base64, src)?,
        _ => unreachable!(),
    })
}

#[derive(Default)]
struct Output {
    figure: Option<Figure>,
    steps: Vec<(Key, Option<i128>)>,
    values: Vec<Value>,
    label: String,
    overlay: Option<(u64, Arc<[u8]>)>,
}
impl Output {
    fn one(value: Value) -> Self {
        Self {
            label: value.display(),
            values: vec![value],
            ..Default::default()
        }
    }
    fn label(label: String) -> Self {
        Self {
            label,
            ..Default::default()
        }
    }
}

fn process(n: &Node, a: &[Value], input: &Input) -> Result<Output, String> {
    use Kind::*;
    use Value::{Num, Real};
    let label = Output::label;
    let blob = |v: Vec<u8>| Output::one(Value::Bytes(v.into()));
    let source = &input.source;
    Ok(match n.kind {
        Add | Sub | Mul | Div | Mod | Equal | Greater | Less | LogicAnd | LogicOr | LogicNot => {
            let b = if n.kind == LogicNot {
                0
            } else {
                a[1].number()?
            };
            Output::one(Num(math::scalar(n.kind, a[0].number()?, b)?))
        }
        Average | Median => Output::one(Real(math::statistic(n.kind, a[0].bytes()?)?)),
        Floor | Ceil | Round => {
            let Real(v) = a[0] else {
                return Err(tr("Flottant fini attendu.").into());
            };
            Output::one(Real(match n.kind {
                Ceil => v.ceil(),
                Floor => v.floor(),
                _ => v.round(),
            }))
        }
        Choose => Output::one(a[if a[0].number()? != 0 { 1 } else { 2 }].clone()),
        BitAnd | BitOr | BitNot | BitXor | BitReverse | ShiftLeft | ShiftRight | ByteAdd => {
            blob(math::bits(n.kind, a)?)
        }
        Aes | Loop => unreachable!("handled by the compiled plan"),
        Histogram | Layers | Digram | Image | Rgba => {
            let dims = if n.kind == Rgba {
                Some((a[1].unsigned()?, a[2].unsigned()?))
            } else {
                None
            };
            let figure = Figure::make(n.kind, a[0].bytes()?, dims)?;
            Output {
                label: figure.label.clone(),
                figure: Some(figure),
                ..Default::default()
            }
        }
        InInt | InFloat | InBytes | OutInt | OutFloat | OutBytes | Group => {
            unreachable!("handled by the group evaluator")
        }
        Null => blob(Vec::new()),
        ModelValue => {
            let name = n.text.trim();
            if name.is_empty() {
                return Err(tr("Choisissez une sortie du modèle.").into());
            }
            let model = input
                .model
                .as_ref()
                .ok_or_else(|| tr("Appliquez un modèle avec F5.").to_owned())?;
            blob(
                model
                    .variables
                    .output_bytes(name)
                    .ok_or_else(|| format!("{} · {name}", tr("Sortie non déclarée")))?,
            )
        }
        Color => {
            let value = n.text.trim().trim_start_matches('#');
            let bytes = decode(Format::Hex, value.as_bytes())?;
            if bytes.len() != 4 {
                return Err(tr("Couleur attendue au format #RRGGBBAA.").into());
            }
            let mut values = bytes.iter().map(|&v| Num(v.into())).collect::<Vec<_>>();
            let label = format!("#{}", hex_string(&bytes).replace(' ', ""));
            values.push(Value::Bytes(bytes.into()));
            Output {
                values,
                label,
                ..Default::default()
            }
        }
        IntegerBytes => {
            let value = a[0].number()?;
            let width = match a[1].unsigned()? {
                0 => ((128 - value.leading_zeros()) as usize).div_ceil(8).max(1),
                n @ 1..=16 => n as usize,
                _ => return Err(tr("Taille de 1 à 16 octets ou 0 pour automatique.").into()),
            };
            blob(value.to_le_bytes()[..width].to_vec())
        }
        BytesInteger => {
            let bytes = a[0].bytes()?;
            if !(1..=16).contains(&bytes.len()) {
                return Err(tr("Tampon attendu de 1 à 16 octets.").into());
            }
            let mut raw = [0; 16];
            raw[..bytes.len()].copy_from_slice(bytes);
            Output::one(Num(i128::from_le_bytes(raw)))
        }
        FloatBytes => {
            let Real(v) = a[0] else {
                return Err(tr("Flottant fini attendu.").into());
            };
            blob(v.to_le_bytes().to_vec())
        }
        BytesFloat => {
            let bytes = a[0]
                .bytes()?
                .try_into()
                .map_err(|_| tr("Tampon attendu de 8 octets."))?;
            Output::one(Real(f64::from_le_bytes(bytes)))
        }
        Note => Output::default(),
        Selection => {
            let sel = input
                .selection
                .as_ref()
                .ok_or(tr("Sélectionnez une plage continue."))?;
            let count = sel.end - sel.start;
            Output {
                values: vec![Num(sel.start.into()), Num(count.into())],
                label: format!("0x{:X} · {count} {}", sel.start, tr("octets")),
                ..Default::default()
            }
        }
        Length => Output::one(Num(source.len().into())),
        Read => {
            let r = span(a[0].unsigned()?, a[1].unsigned()?, source.len())?;
            size(r.end - r.start)?;
            blob(source.slice(r).map_err(|e| e.to_string())?)
        }
        Overlay => {
            let Value::Bytes(bytes) = &a[1] else {
                return Err(tr("Tampon attendu.").into());
            };
            let at = a[0].unsigned()?;
            span(at, bytes.len() as u64, source.len())?;
            let mut out = label(format!("0x{at:X} · {} {}", bytes.len(), tr("octets")));
            if !bytes.is_empty() {
                out.overlay = Some((at, bytes.clone()))
            }
            out
        }
        Integer => Output::one(Num(integer(&n.text)?)),
        Float => Output::one(Real(
            n.text
                .trim()
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite())
                .ok_or(tr("Flottant fini attendu."))?,
        )),
        Bytes => blob(decode(Format::Hex, n.text.as_bytes())?),
        Text => blob(n.text.as_bytes().into()),
        Size => Output::one(Num(a[0].bytes()?.len() as i128)),
        Reverse | Join | Slice | Repeat | Patch | Hex | Base64 => blob(buffer(n.kind, a)?),
        ShowInt | ShowFloat | ShowBytes => label(a[0].display()),
        ShowText => {
            let text =
                std::str::from_utf8(a[0].bytes()?).map_err(|_| tr("Texte UTF-8 invalide."))?;
            let mut chars = text.chars();
            let mut value: String = chars
                .by_ref()
                .take(256)
                .flat_map(char::escape_debug)
                .collect();
            if chars.next().is_some() {
                value.push('…')
            }
            label(value)
        }
        ShowBits => {
            let bytes = a[0].bytes()?;
            let mut s = bytes
                .iter()
                .take(16)
                .map(|v| format!("{v:08b}"))
                .collect::<Vec<_>>()
                .join(" ");
            if bytes.len() > 16 {
                s.push_str(" …")
            }
            label(s)
        }
    })
}

struct Budget {
    bytes: usize,
    figure_bytes: usize,
    visual_count: usize,
    remaining: usize,
}

impl Sheet {
    fn custom(
        &self,
        input: &Input,
        args: &[Value],
        progress: &mut dyn FnMut(u64, u64) -> bool,
        budget: &mut Budget,
    ) -> Result<Output, String> {
        let ports = self.terminals();
        let given = ports
            .iter()
            .filter(|p| !p.1)
            .map(|p| p.0)
            .zip(args.iter().cloned())
            .collect();
        let mut r = self
            .evaluate_inner(input, progress, budget, &given)
            .map_err(|e| e.to_string())?;
        let mut values = vec![];
        for (k, _, name, _) in ports.into_iter().filter(|p| p.1) {
            let Some(v) = r.returned.remove(&k) else {
                let cause = r
                    .entries
                    .iter()
                    .find_map(|(&k, result)| result.as_ref().err().map(|e| format!("#{k} · {e}")))
                    .unwrap_or_default();
                return Err(format!("{name} · {cause}"));
            };
            values.push(v);
        }
        let label = values
            .iter()
            .map(Value::display)
            .collect::<Vec<_>>()
            .join(" · ");
        Ok(Output {
            values,
            label,
            ..Default::default()
        })
    }

    pub fn evaluate(
        &self,
        input: &Input,
        progress: &mut dyn FnMut(u64, u64) -> bool,
    ) -> io::Result<Report> {
        self.validate_size(0).map_err(io::Error::other)?;
        let mut budget = Budget {
            bytes: 0,
            figure_bytes: 0,
            visual_count: 0,
            remaining: loops::MAX_OPERATIONS,
        };
        self.evaluate_inner(input, progress, &mut budget, &BTreeMap::new())
    }

    fn evaluate_inner(
        &self,
        input: &Input,
        progress: &mut dyn FnMut(u64, u64) -> bool,
        budget: &mut Budget,
        given: &BTreeMap<Key, Value>,
    ) -> io::Result<Report> {
        let mut report = Report::default();
        let connections: BTreeMap<_, _> = self.wires.iter().map(|w| (w.to, w.from)).collect();
        let plans: BTreeMap<_, _> = self
            .nodes
            .iter()
            .filter(|(_, n)| n.kind == Kind::Loop)
            .map(|(&key, _)| (key, loops::Plan::build(self, key, &connections)))
            .collect();
        let mut results: BTreeMap<Key, Vec<Value>> = BTreeMap::new();
        while report.entries.len() < self.nodes.len() {
            let before = report.entries.len();
            for (&key, n) in &self.nodes {
                if report.entries.contains_key(&key) {
                    continue;
                }
                let spec = n.spec();
                let body = match plans.get(&key) {
                    Some(Err(e)) => {
                        report.entries.insert(key, Err(e.clone()));
                        continue;
                    }
                    Some(Ok(plan)) => Some(plan),
                    None => None,
                };
                let normal = if body.is_some() { 3 } else { spec.inputs.len() };
                let inputs =
                    || {
                        spec.inputs[..normal]
                            .iter()
                            .enumerate()
                            .map(|(i, &(name, _))| (name, connections.get(&Pin::input(key, i))))
                            .chain(body.into_iter().flat_map(|plan| {
                                plan.arguments.iter().map(|p| ("Retour", Some(p)))
                            }))
                    };
                if inputs()
                    .filter_map(|(_, p)| p)
                    .any(|p| !report.entries.contains_key(&p.key))
                {
                    continue;
                }
                if !progress(report.entries.len() as u64, self.nodes.len() as u64) {
                    return Err(io::ErrorKind::Interrupted.into());
                }
                let mut run = || -> Result<Output, String> {
                    let aes = if n.kind == Kind::Aes {
                        Some(
                            crypto::Config::read(&n.text)
                                .ok_or(tr("Paramètres AES incompatibles."))?,
                        )
                    } else {
                        None
                    };
                    let mut args = Vec::with_capacity(spec.inputs.len());
                    for (port, (name, connection)) in inputs().enumerate() {
                        if connection.is_none() && aes.is_some_and(|c| !c.mode.required(port)) {
                            args.push(Value::Bytes(Arc::from([])));
                            continue;
                        }
                        let pin = connection
                            .ok_or_else(|| format!("{} · {}", tr("Entrée à relier"), tr(name)))?;
                        let v = results
                            .get(&pin.key)
                            .and_then(|v| v.get(pin.port))
                            .ok_or_else(|| format!("{} #{}", tr("Erreur en amont"), pin.key))?;
                        args.push(v.clone());
                    }
                    if n.kind.visual() {
                        budget.visual_count += 1;
                        if budget.visual_count > 16 || budget.figure_bytes >= MAX_TOTAL {
                            return Err(
                                tr("Limite de 16 rendus et 32 Mio d’images par graphe.").into()
                            );
                        }
                    }
                    let out = match body {
                        None if let Some(config) = aes => {
                            let key = input
                                .keys
                                .get(&key)
                                .ok_or(tr("Saisissez la clé AES de ce nœud."))?;
                            let bytes = config.decrypt(
                                key,
                                [
                                    args[0].bytes()?,
                                    args[1].bytes()?,
                                    args[2].bytes()?,
                                    args[3].bytes()?,
                                    args[4].bytes()?,
                                ],
                            )?;
                            Output::one(Value::Bytes(bytes.into()))
                        }
                        Some(plan) => plan.run(&args, &mut budget.remaining, || {
                            progress(report.entries.len() as u64, self.nodes.len() as u64)
                        })?,
                        None if n.kind == Kind::Group => n
                            .group
                            .as_ref()
                            .ok_or(tr("Sous-graphe absent."))?
                            .custom(input, &args, progress, budget)?,
                        None if n.kind.boundary().is_some() => {
                            if let Some(v) = args.first() {
                                report.returned.insert(key, v.clone());
                                Output::label(v.display())
                            } else {
                                Output::one(
                                    given
                                        .get(&key)
                                        .cloned()
                                        .ok_or(tr("Entrée fournie par le graphe parent."))?,
                                )
                            }
                        }
                        None => process(n, &args, input)?,
                    };
                    let allocated: usize = out
                        .values
                        .iter()
                        .map(|v| match v {
                            Value::Bytes(b) => b.len(),
                            _ => 0,
                        })
                        .sum();
                    if budget.bytes + allocated > MAX_TOTAL {
                        return Err(tr("Limite cumulée de 32 Mio.").into());
                    }
                    if let Some(fig) = &out.figure {
                        let total = budget.figure_bytes + fig.storage();
                        if total > MAX_TOTAL {
                            return Err(
                                tr("Limite de 16 rendus et 32 Mio d’images par graphe.").into()
                            );
                        }
                        budget.figure_bytes = total;
                    }
                    budget.bytes += allocated;
                    Ok(out)
                };
                let entry = run().map(|out| {
                    if let Some(fig) = out.figure {
                        report.figures.insert(key, fig);
                    }
                    if let Some(overlay) = out.overlay {
                        report.overlays.insert(key, overlay);
                    }
                    for (step, value) in out.steps {
                        if let Some(value) = value {
                            report.entries.insert(step, Ok(value.to_string()));
                            results.insert(step, vec![Value::Num(value)]);
                        } else {
                            report.entries.insert(step, Ok(tr("Aucun tour").into()));
                        }
                    }
                    results.insert(key, out.values);
                    out.label
                });
                report.entries.insert(key, entry);
            }
            if before == report.entries.len() {
                for &key in self.nodes.keys() {
                    report
                        .entries
                        .entry(key)
                        .or_insert_with(|| Err(tr("Dépendance circulaire entre boucles.").into()));
                }
            }
        }
        Ok(report)
    }
}
