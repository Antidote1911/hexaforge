use crate::interface::tr;
use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

pub(super) const MAX_NODES: usize = 256;
pub(super) const MAX_TEXT: usize = 1024;
pub(super) type Key = u32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Type {
    Integer,
    Decimal,
    Buffer,
}

impl Type {
    pub fn name(self) -> &'static str {
        tr(match self {
            Self::Integer => "Entier",
            Self::Decimal => "Flottant",
            Self::Buffer => "Tampon",
        })
    }
}

type Port<'a> = (&'a str, Type);
use Type::{Buffer as B, Decimal as F, Integer as I};

pub(super) struct Spec<'a> {
    pub title: &'a str,
    pub group: &'static str,
    pub inputs: Cow<'a, [Port<'a>]>,
    pub outputs: Cow<'a, [Port<'a>]>,
    pub initial: Option<&'static str>,
}

macro_rules! catalog {
    ($($kind:ident,$group:literal,$title:literal,$inputs:expr,$outputs:expr,$initial:expr;)+) => {
        #[derive(Clone,Copy,Debug,PartialEq,Eq)]
        pub(super) enum Kind { $($kind,)+ }
        impl Kind {
            pub const ALL: &'static [Self] = &[$(Self::$kind,)+];
            pub fn spec<'a>(self)->Spec<'a> {
                match self { $(Self::$kind=>Spec {title:tr($title),group:tr($group),inputs:Cow::Borrowed($inputs),outputs:Cow::Borrowed($outputs),initial:$initial},)+ }
            }
        }
    };
}

catalog! {
    Selection,"Document","Sélection",&[],&[("Début",I),("Taille",I)],None;
    Length,"Document","Taille du document",&[],&[("Taille",I)],None;
    Read,"Document","Lire les octets",&[("Début",I),("Taille",I)],&[("Octets",B)],None;
    Overlay,"Document","Surcouche",&[("Début",I),("Octets",B)],&[],None;
    ModelValue,"Document","Sortie du modèle",&[],&[("Octets",B)],Some("");
    Aes,"Cryptographie","Déchiffrer AES",&[("IV",B),("Nonce",B),("Chiffré",B),("Étiquette",B),("AAD",B)],&[("Octets",B)],Some("GCM 256");
    Integer,"Constantes","Entier",&[],&[("Valeur",I)],Some("0");
    Float,"Constantes","Flottant",&[],&[("Valeur",F)],Some("0.0");
    Bytes,"Constantes","Tampon hexadécimal",&[],&[("Octets",B)],Some("48 46");
    Text,"Constantes","Texte UTF-8",&[],&[("Octets",B)],Some("HexaForge");
    Null,"Constantes","Tampon vide",&[],&[("Octets",B)],None;
    Color,"Constantes","Couleur RGBA8",&[],&[("R",I),("G",I),("B",I),("A",I),("Octets",B)],Some("#65C5FFFF");
    IntegerBytes,"Conversions","Entier vers tampon",&[("Valeur",I),("Taille",I)],&[("Octets",B)],None;
    BytesInteger,"Conversions","Tampon vers entier",&[("Octets",B)],&[("Valeur",I)],None;
    FloatBytes,"Conversions","Flottant vers tampon",&[("Valeur",F)],&[("Octets",B)],None;
    BytesFloat,"Conversions","Tampon vers flottant",&[("Octets",B)],&[("Valeur",F)],None;
    Size,"Tampons","Taille du tampon",&[("Octets",B)],&[("Taille",I)],None;
    Reverse,"Tampons","Inverser les octets",&[("Entrée",B)],&[("Sortie",B)],None;
    Join,"Tampons","Concaténer",&[("A",B),("B",B)],&[("Sortie",B)],None;
    Slice,"Tampons","Extraire",&[("Octets",B),("Début",I),("Fin exclue",I)],&[("Sortie",B)],None;
    Repeat,"Tampons","Répéter",&[("Octets",B),("Nombre",I)],&[("Sortie",B)],None;
    Patch,"Tampons","Remplacer des octets",&[("Source",B),("Octets",B),("Début",I)],&[("Sortie",B)],None;
    Hex,"Décodage","Décoder hexadécimal",&[("Texte",B)],&[("Sortie",B)],None;
    Base64,"Décodage","Décoder Base64",&[("Texte",B)],&[("Sortie",B)],None;
    Add,"Arithmétique","Addition",&[("A",I),("B",I)],&[("Sortie",I)],None;
    Sub,"Arithmétique","Soustraction",&[("A",I),("B",I)],&[("Sortie",I)],None;
    Mul,"Arithmétique","Multiplication",&[("A",I),("B",I)],&[("Sortie",I)],None;
    Div,"Arithmétique","Division",&[("A",I),("B",I)],&[("Sortie",I)],None;
    Mod,"Arithmétique","Modulo",&[("A",I),("B",I)],&[("Sortie",I)],None;
    Average,"Arithmétique","Moyenne",&[("Octets",B)],&[("Sortie",F)],None;
    Median,"Arithmétique","Médiane",&[("Octets",B)],&[("Sortie",F)],None;
    Ceil,"Arithmétique","Arrondi supérieur",&[("Valeur",F)],&[("Sortie",F)],None;
    Floor,"Arithmétique","Arrondi inférieur",&[("Valeur",F)],&[("Sortie",F)],None;
    Round,"Arithmétique","Arrondi",&[("Valeur",F)],&[("Sortie",F)],None;
    ByteAdd,"Opérations sur les bits","Addition par octet",&[("A",B),("B",B)],&[("Sortie",B)],None;
    BitAnd,"Opérations sur les bits","ET bit à bit",&[("A",B),("B",B)],&[("Sortie",B)],None;
    BitOr,"Opérations sur les bits","OU bit à bit",&[("A",B),("B",B)],&[("Sortie",B)],None;
    BitXor,"Opérations sur les bits","OU exclusif",&[("A",B),("B",B)],&[("Sortie",B)],None;
    BitNot,"Opérations sur les bits","Complément",&[("Octets",B)],&[("Sortie",B)],None;
    BitReverse,"Opérations sur les bits","Inverser les bits",&[("Octets",B)],&[("Sortie",B)],None;
    ShiftLeft,"Opérations sur les bits","Décaler à gauche",&[("Octets",B),("Bits",I)],&[("Sortie",B)],None;
    ShiftRight,"Opérations sur les bits","Décaler à droite",&[("Octets",B),("Bits",I)],&[("Sortie",B)],None;
    Choose,"Conditions et boucles","Si",&[("Condition",I),("Si vrai",B),("Si faux",B)],&[("Sortie",B)],None;
    Equal,"Conditions et boucles","Égalité",&[("A",I),("B",I)],&[("Sortie",I)],None;
    Greater,"Conditions et boucles","Supérieur à",&[("A",I),("B",I)],&[("Sortie",I)],None;
    Less,"Conditions et boucles","Inférieur à",&[("A",I),("B",I)],&[("Sortie",I)],None;
    LogicAnd,"Conditions et boucles","ET logique",&[("A",I),("B",I)],&[("Sortie",I)],None;
    LogicOr,"Conditions et boucles","OU logique",&[("A",I),("B",I)],&[("Sortie",I)],None;
    LogicNot,"Conditions et boucles","NON logique",&[("Valeur",I)],&[("Sortie",I)],None;
    Loop,"Conditions et boucles","Boucle",&[("Début",I),("Fin exclue",I),("Initial",I),("Retour",I)],&[("Sortie",I)],None;
    ShowInt,"Affichage","Afficher l’entier",&[("Valeur",I)],&[],None;
    ShowFloat,"Affichage","Afficher le flottant",&[("Valeur",F)],&[],None;
    ShowBytes,"Affichage","Afficher les octets",&[("Octets",B)],&[],None;
    ShowText,"Affichage","Afficher le texte",&[("Octets",B)],&[],None;
    ShowBits,"Affichage","Afficher les bits",&[("Octets",B)],&[],None;
    Image,"Visualisations","Image encodée",&[("Octets",B)],&[],None;
    Rgba,"Visualisations","Image RGBA8",&[("Octets",B),("Largeur",I),("Hauteur",I)],&[],None;
    Histogram,"Visualisations","Fréquence des octets",&[("Octets",B)],&[],None;
    Digram,"Visualisations","Digrammes",&[("Octets",B)],&[],None;
    Layers,"Visualisations","Distribution en couches",&[("Octets",B)],&[],None;
    InInt,"Ports du sous-graphe","Entrée entière",&[],&[("Valeur",I)],Some("Entrée");
    InFloat,"Ports du sous-graphe","Entrée flottante",&[],&[("Valeur",F)],Some("Entrée");
    InBytes,"Ports du sous-graphe","Entrée d’octets",&[],&[("Octets",B)],Some("Entrée");
    OutInt,"Ports du sous-graphe","Sortie entière",&[("Valeur",I)],&[],Some("Sortie");
    OutFloat,"Ports du sous-graphe","Sortie flottante",&[("Valeur",F)],&[],Some("Sortie");
    OutBytes,"Ports du sous-graphe","Sortie d’octets",&[("Octets",B)],&[],Some("Sortie");
    Group,"Ports du sous-graphe","Sous-graphe",&[],&[],Some("Sous-graphe");
    Note,"Annotations","Annotation",&[],&[],Some("");
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Node {
    pub kind: Kind,
    pub group: Option<Arc<Sheet>>,
    pub at: [f32; 2],
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Pin {
    pub key: Key,
    pub port: usize,
    pub output: bool,
}

impl Pin {
    pub fn input(key: Key, port: usize) -> Self {
        Self {
            key,
            port,
            output: false,
        }
    }
    pub fn output(key: Key, port: usize) -> Self {
        Self {
            key,
            port,
            output: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Wire {
    pub from: Pin,
    pub to: Pin,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Item {
    Node(Key),
    Wire(Wire),
}

#[derive(Clone, Default, Debug, PartialEq)]
pub(super) struct Sheet {
    pub nodes: BTreeMap<Key, Node>,
    pub wires: Vec<Wire>,
}

impl Sheet {
    pub fn uses_model(&self) -> bool {
        self.nodes.values().any(|n| {
            n.kind == Kind::ModelValue || n.group.as_ref().is_some_and(|group| group.uses_model())
        })
    }

    pub fn same_computation(&self, other: &Self) -> bool {
        fn keys(sheet: &Sheet) -> impl Iterator<Item = (Key, Kind, &str, &Option<Arc<Sheet>>)> {
            sheet
                .nodes
                .iter()
                .filter(|(_, n)| n.kind != Kind::Note)
                .map(|(&key, n)| (key, n.kind, n.text.as_str(), &n.group))
        }
        self.wires == other.wires && keys(self).eq(keys(other))
    }

    pub fn add(&mut self, kind: Kind, at: [f32; 2]) -> Result<Key, &'static str> {
        if self.validate_size(0)? >= MAX_NODES {
            return Err(tr("Limite de 256 nœuds par graphe."));
        }
        let key = (1..).find(|i| !self.nodes.contains_key(i)).unwrap();
        self.nodes.insert(
            key,
            Node {
                kind,
                group: None,
                at,
                text: kind.spec().initial.unwrap_or_default().into(),
            },
        );
        Ok(key)
    }

    pub fn pin(&self, pin: Pin) -> Option<Port<'_>> {
        let spec = self.nodes.get(&pin.key)?.spec();
        let ports = if pin.output {
            spec.outputs
        } else {
            spec.inputs
        };
        ports.get(pin.port).copied()
    }

    fn feedback(&self, pin: Pin) -> bool {
        pin.port == 3 && self.nodes[&pin.key].kind == Kind::Loop
    }

    fn path(&self, start: Key, end: Key) -> bool {
        let mut todo = vec![start];
        let mut seen = BTreeSet::new();
        while let Some(k) = todo.pop() {
            if k == end {
                return true;
            }
            if seen.insert(k) {
                todo.extend(
                    self.wires
                        .iter()
                        .filter(|w| w.from.key == k && !self.feedback(w.to))
                        .map(|w| w.to.key),
                );
            }
        }
        false
    }

    pub fn connect(&mut self, a: Pin, b: Pin) -> Result<Wire, &'static str> {
        let (from, to) = if a.output { (a, b) } else { (b, a) };
        if !from.output || to.output {
            return Err(tr("Reliez une sortie à une entrée."));
        }
        let (Some((_, left)), Some((_, right))) = (self.pin(from), self.pin(to)) else {
            return Err(tr("Port inconnu."));
        };
        if left != right {
            return Err(tr("Les types des deux ports sont incompatibles."));
        }
        if self.wires.iter().any(|w| w.to == to) {
            return Err(tr("Cette entrée est déjà reliée."));
        }
        if !self.feedback(to) && self.path(to.key, from.key) {
            return Err(tr("Cette liaison formerait un cycle."));
        }
        let wire = Wire { from, to };
        self.wires.push(wire);
        Ok(wire)
    }

    pub fn remove(&mut self, item: Item) {
        match item {
            Item::Node(k) => {
                self.nodes.remove(&k);
                self.wires.retain(|w| w.from.key != k && w.to.key != k);
            }
            Item::Wire(w) => self.wires.retain(|v| *v != w),
        }
    }

    pub fn gallery(image: bool) -> Self {
        let mut graph = Self::default();
        for (kind, pos) in [(Kind::Selection, [0., 0.]), (Kind::Read, [226., 0.])] {
            graph.add(kind, pos).unwrap();
        }
        for i in 0..2 {
            graph.connect(Pin::output(1, i), Pin::input(2, i)).unwrap();
        }
        if image {
            graph.add(Kind::Image, [452., 0.]).unwrap();
            graph.connect(Pin::output(2, 0), Pin::input(3, 0)).unwrap();
        } else {
            for (kind, x) in [
                (Kind::Histogram, 0.),
                (Kind::Digram, 232.),
                (Kind::Layers, 464.),
            ] {
                let key = graph.add(kind, [x, 162.]).unwrap();
                graph
                    .connect(Pin::output(2, 0), Pin::input(key, 0))
                    .unwrap();
            }
        }
        graph
    }

    pub fn accumulator() -> Self {
        let mut graph = Self::default();
        for (kind, pos, text) in [
            (Kind::Integer, [0., 0.], "0"),
            (Kind::Integer, [0., 116.], "6"),
            (Kind::Integer, [0., 232.], "1"),
            (Kind::Loop, [275., 35.], ""),
            (Kind::Mul, [555., 232.], ""),
            (Kind::Integer, [275., 247.], "2"),
            (Kind::ShowInt, [555., 30.], ""),
        ] {
            let key = graph.add(kind, pos).unwrap();
            graph.nodes.get_mut(&key).unwrap().text = text.into();
        }
        for (a, b, j) in [
            (1, 4, 0),
            (2, 4, 1),
            (3, 4, 2),
            (4, 5, 0),
            (6, 5, 1),
            (5, 4, 3),
            (4, 7, 0),
        ] {
            graph.connect(Pin::output(a, 0), Pin::input(b, j)).unwrap();
        }
        graph
    }

    pub fn reversed_selection() -> Self {
        let mut graph = Self::default();
        for (kind, pos) in [
            (Kind::Selection, [28., 24.]),
            (Kind::Read, [250., 162.]),
            (Kind::Reverse, [472., 162.]),
            (Kind::Overlay, [694., 24.]),
        ] {
            graph.add(kind, pos).unwrap();
        }
        for (a, i, b, j) in [
            (1, 0, 2, 0),
            (1, 1, 2, 1),
            (2, 0, 3, 0),
            (1, 0, 4, 0),
            (3, 0, 4, 1),
        ] {
            graph.connect(Pin::output(a, i), Pin::input(b, j)).unwrap();
        }
        graph
    }

    pub fn example() -> Self {
        let mut graph = Self::default();
        for (kind, pos) in [
            (Kind::Selection, [28., 116.]),
            (Kind::Read, [250., 116.]),
            (Kind::ShowBytes, [472., 38.]),
            (Kind::Size, [472., 204.]),
            (Kind::ShowInt, [694., 204.]),
            (Kind::Note, [28., 258.]),
        ] {
            graph.add(kind, pos).unwrap();
        }
        graph.nodes.get_mut(&6).unwrap().text =
            tr("Sélectionnez une plage dans l’éditeur pour examiner ses octets et sa taille.")
                .into();
        for (a, i, b, j) in [
            (1, 0, 2, 0),
            (1, 1, 2, 1),
            (2, 0, 3, 0),
            (2, 0, 4, 0),
            (4, 0, 5, 0),
        ] {
            graph.connect(Pin::output(a, i), Pin::input(b, j)).unwrap();
        }
        graph
    }
}
