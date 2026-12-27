use super::*;
use std::collections::{BTreeMap, BTreeSet};

pub(super) const MAX_DEPTH: usize = 4;
const MAX_PORTS: usize = 16;

impl Kind {
    // The direction is relative to the outside of the parent node.
    pub fn boundary(self) -> Option<(bool, Type)> {
        use Kind::*;
        Some(match self {
            InInt => (false, Type::Integer),
            InFloat => (false, Type::Decimal),
            InBytes => (false, Type::Buffer),
            OutInt => (true, Type::Integer),
            OutFloat => (true, Type::Decimal),
            OutBytes => (true, Type::Buffer),
            _ => return None,
        })
    }

    pub fn terminal(output: bool, ty: Type) -> Self {
        Self::ALL
            .iter()
            .copied()
            .find(|k| k.boundary() == Some((output, ty)))
            .unwrap()
    }
}

impl Node {
    pub fn spec(&self) -> Spec<'_> {
        let mut s = self.kind.spec();
        let Some(group) = &self.group else { return s };
        s.title = &self.text;
        for (_, out, name, ty) in group.terminals() {
            if out {
                s.outputs.to_mut().push((name, ty))
            } else {
                s.inputs.to_mut().push((name, ty))
            }
        }
        s
    }
}

impl Sheet {
    pub fn terminals(&self) -> Vec<(NodeId, bool, &str, Type)> {
        let mut list = self
            .nodes
            .iter()
            .filter_map(|(&k, n)| {
                n.kind
                    .boundary()
                    .map(|(out, ty)| (k, out, n.text.as_str(), ty))
            })
            .collect::<Vec<_>>();
        // ImHex reads a JSON object in lexical order of its decimal keys.
        list.sort_by_cached_key(|(k, ..)| k.to_string());
        list
    }

    pub fn validate_size(&self, depth: usize) -> Result<usize, &'static str> {
        if depth > MAX_DEPTH {
            return Err(tr("Limite de quatre niveaux de sous-graphes."));
        }
        let mut total = self.nodes.len();
        for n in self.nodes.values() {
            if let Some(inner) = &n.group {
                inner.validate_interface()?;
                total += inner.validate_size(depth + 1)?;
            }
        }
        if total > MAX_NODES {
            return Err(tr("Limite de 256 nœuds par graphe."));
        }
        Ok(total)
    }

    pub fn validate_interface(&self) -> Result<(), &'static str> {
        let mut labels = BTreeSet::new();
        let mut counts = [0usize; 2];
        for (_, out, name, _) in self.terminals() {
            if name.trim().is_empty() || name.chars().count() > 64 || !labels.insert((out, name)) {
                return Err(tr(
                    "Nommez chaque port de façon unique, sur 64 caractères au maximum.",
                ));
            }
            counts[out as usize] += 1;
        }
        if counts[1] == 0 {
            return Err(tr("Le sous-graphe doit avoir une sortie."));
        }
        if counts.into_iter().any(|n| n > MAX_PORTS) {
            return Err(tr("Limite de 16 entrées et 16 sorties."));
        }
        if self.nodes.values().any(|n| n.kind == Kind::Overlay) {
            return Err(tr("Placez les surcouches dans le graphe principal."));
        }
        if self.nodes.values().any(|n| n.kind == Kind::Aes) {
            return Err(tr("Placez le déchiffrement AES dans le graphe principal."));
        }
        Ok(())
    }

    pub fn insert_group(
        &mut self,
        inner: Sheet,
        title: &str,
        at: [f32; 2],
    ) -> Result<NodeId, &'static str> {
        inner.validate_interface()?;
        if self.validate_size(0)? + inner.validate_size(1)? + 1 > MAX_NODES {
            return Err(tr("Limite de 256 nœuds par graphe."));
        }
        let k = self.add(Kind::Group, at)?;
        let n = self.nodes.get_mut(&k).unwrap();
        n.text = title.chars().take(64).collect();
        n.group = Some(inner.into());
        Ok(k)
    }

    fn expose(&mut self, pin: Pin, at: [f32; 2]) -> Result<NodeId, &'static str> {
        let (name, ty) = self.pin(pin).ok_or(tr("Port inconnu."))?;
        let label = tr(name).to_owned();
        let kind = Kind::terminal(pin.output, ty);
        let mut unique = label.clone();
        let mut index = 1;
        while self.nodes.values().any(|n| {
            n.kind.boundary().is_some_and(|(out, _)| out == pin.output) && n.text == unique
        }) {
            index += 1;
            unique = format!("{label} {index}");
        }
        let k = self.add(kind, at)?;
        self.nodes.get_mut(&k).unwrap().text = unique;
        self.connect(
            pin,
            Pin {
                key: k,
                port: 0,
                output: !pin.output,
            },
        )?;
        Ok(k)
    }

    pub fn pack(&self, selected: &BTreeSet<NodeId>) -> Result<(Self, NodeId), &'static str> {
        let mut inner = self.clone();
        let mut outer = self.clone();
        inner.nodes.retain(|k, _| selected.contains(k));
        inner
            .wires
            .retain(|w| selected.contains(&w.from.key) && selected.contains(&w.to.key));
        for &k in selected {
            outer.remove(Item::Node(k))
        }
        let mut left = f32::INFINITY;
        let mut top = f32::INFINITY;
        let mut right = f32::NEG_INFINITY;
        let mut open = Vec::new();
        for (&key, n) in &inner.nodes {
            left = left.min(n.at[0]);
            right = right.max(n.at[0]);
            top = top.min(n.at[1]);
            if n.kind.boundary().is_some() {
                continue;
            }
            let s = n.spec();
            for port in 0..s.inputs.len() {
                let pin = Pin::input(key, port);
                if !inner.wires.iter().any(|w| w.to == pin) {
                    open.push(pin)
                }
            }
            for port in 0..s.outputs.len() {
                let pin = Pin::output(key, port);
                if !inner.wires.iter().any(|w| w.from == pin)
                    || self
                        .wires
                        .iter()
                        .any(|w| w.from == pin && !selected.contains(&w.to.key))
                {
                    open.push(pin)
                }
            }
        }
        if inner.nodes.is_empty() {
            return Err(tr("Sélectionnez des nœuds."));
        }
        let mut terminals = BTreeMap::new();
        let mut row = [0usize; 2];
        for pin in open {
            let i = pin.output as usize;
            let x = if pin.output {
                right + 246.
            } else {
                left - 246.
            };
            let k = inner.expose(pin, [x, top + row[i] as f32 * 122.])?;
            row[i] += 1;
            terminals.insert(pin, k);
        }
        let mut map = BTreeMap::new();
        let mut ports = [0usize; 2];
        for (k, out, ..) in inner.terminals() {
            let i = out as usize;
            map.insert(k, ports[i]);
            ports[i] += 1;
        }
        let key = outer.insert_group(inner, tr("Sous-graphe"), [left, top])?;
        let redirect = |pin: Pin| -> Result<Pin, &'static str> {
            if !selected.contains(&pin.key) {
                return Ok(pin);
            }
            let k = terminals
                .get(&pin)
                .ok_or(tr("Conservez les ports externes hors de la sélection."))?;
            Ok(Pin {
                key,
                port: map[k],
                output: pin.output,
            })
        };
        for w in &self.wires {
            if selected.contains(&w.from.key) != selected.contains(&w.to.key) {
                outer.connect(redirect(w.from)?, redirect(w.to)?)?;
            }
        }
        Ok((outer, key))
    }
}

impl Sheet {
    /// ImHex creates custom-node attributes during its first draw, after loading
    /// the links. Expand each instance into ordinary nodes for that importer.
    pub fn expanded(&self) -> Result<Sheet, &'static str> {
        self.validate_size(0)?;
        let mut sheet = self.clone();
        while let Some((&key, n)) = sheet.nodes.iter().find(|(_, n)| n.kind == Kind::Group) {
            let at = n.at;
            let group = n.group.clone().ok_or(tr("Sous-graphe absent."))?;
            let old = std::mem::take(&mut sheet.wires);
            sheet.nodes.remove(&key);
            let mut inlets = BTreeMap::new();
            let mut outlets = vec![];
            for (k, out, ..) in group.terminals() {
                if out {
                    outlets.push(group.wires.iter().find(|w| w.to.key == k).map(|w| w.from));
                } else {
                    let input = Pin::input(key, inlets.len());
                    inlets.insert(k, old.iter().find(|w| w.to == input).map(|w| w.from));
                }
            }
            let mut map = BTreeMap::new();
            let mut min = [f32::INFINITY; 2];
            for n in group.nodes.values().filter(|n| n.kind.boundary().is_none()) {
                for (i, v) in min.iter_mut().enumerate() {
                    *v = v.min(n.at[i]);
                }
            }
            for (&k, n) in &group.nodes {
                if n.kind.boundary().is_some() {
                    continue;
                }
                let mut node = n.clone();
                node.at = std::array::from_fn(|i| at[i] + (n.at[i] - min[i]));
                let id = sheet.add(node.kind, node.at)?;
                sheet.nodes.insert(id, node);
                map.insert(k, id);
            }
            let origin = |p: Pin| -> Option<Pin> {
                if let Some(external) = inlets.get(&p.key) {
                    return *external;
                }
                Some(Pin {
                    key: *map.get(&p.key)?,
                    ..p
                })
            };
            for w in &group.wires {
                if let (Some(&dest), Some(from)) = (map.get(&w.to.key), origin(w.from)) {
                    sheet.connect(from, Pin { key: dest, ..w.to })?;
                }
            }
            for w in old {
                if w.to.key == key {
                    continue;
                }
                let from = if w.from.key == key {
                    let Some(source) = outlets.get(w.from.port).copied().flatten().and_then(origin)
                    else {
                        continue;
                    };
                    source
                } else {
                    w.from
                };
                sheet.connect(from, w.to)?;
            }
        }
        sheet.arrange_previews();
        Ok(sheet)
    }
}

impl Sheet {
    /// The ImHex buffer display includes a full 16-column dump. Keep the
    /// compact layout for our own files and move overlapping previews on export.
    fn arrange_previews(&mut self) {
        let size = |n: &Node| -> Vec2 {
            match n.kind {
                Kind::ShowBytes => vec2(690., 290.),
                Kind::ShowText | Kind::ShowBits => vec2(320., 200.),
                Kind::Note => vec2(180., 155.),
                kind if kind.visual() => vec2(280., 330.),
                _ => vec2(180., 156.),
            }
        };
        let large = |n: &Node| {
            n.kind.visual() || matches!(n.kind, Kind::ShowBytes | Kind::ShowText | Kind::ShowBits)
        };
        let mut occupied: Vec<_> = self
            .nodes
            .values()
            .filter(|n| !large(n))
            .map(|n| Rect::from_min_size(n.at.into(), size(n)))
            .collect();
        let left = self
            .nodes
            .values()
            .map(|n| n.at[0])
            .fold(f32::INFINITY, f32::min);
        for n in self.nodes.values_mut().filter(|n| large(n)) {
            let mut r = Rect::from_min_size(n.at.into(), size(n));
            if n.kind == Kind::ShowBytes && occupied.iter().any(|slot| slot.intersects(r)) {
                r = Rect::from_min_size(pos2(r.min.x.min(left + 222.), r.min.y), r.size());
            }
            if !occupied.is_empty() {
                for _ in 0..occupied.len() {
                    let Some(end) = occupied
                        .iter()
                        .filter(|v| v.expand(12.).intersects(r))
                        .map(Rect::bottom)
                        .max_by(f32::total_cmp)
                    else {
                        break;
                    };
                    r = Rect::from_min_size(pos2(r.min.x, end + 24.), r.size());
                }
            }
            n.at = r.min.into();
            occupied.push(r);
        }
    }
}
