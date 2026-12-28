//! Arrêts avant une instruction de l’interpréteur, sans accès supplémentaire aux fichiers.
use super::{
    Budget, Error, Language, Result, arithmetic,
    parse::{self, Value},
};
use hexaforge_core::language::tr;
use hexaforge_core::say;
use std::{collections::BTreeMap, time::Instant};

pub const MAX_EXPRESSION: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Location {
    pub line: usize,
    pub offset: u64,
    pub depth: usize,
}
#[derive(Debug)]
pub struct Frame {
    pub location: Location,
    /// Si le calcul a échoué, le prochain pas remet le diagnostic à l'appelant.
    pub error: Option<String>,
    pub calls: Vec<(String, usize)>,
    pub locals: BTreeMap<String, i128>,
    /// La portée globale, puis les portées locales du cadre courant, de l’extérieur vers l’intérieur.
    pub scopes: Vec<BTreeMap<String, i128>>,
    pub fields: BTreeMap<String, i128>,
    pub constants: BTreeMap<String, i128>,
    pub truncated: bool,
    pub(super) language: Language,
    pub(super) parent: String,
    pub(super) links: BTreeMap<String, String>,
    pub(super) position: u64,
    pub(super) size: u64,
}

impl Frame {
    /// Évalue uniquement les entiers de cet arrêt, sans accès au lecteur ou au document.
    pub fn evaluate(&self, source: &str) -> Result<i128> {
        let line = self.location.line;
        if source.chars().count() > MAX_EXPRESSION {
            return Err(Error::new(line, tr("Expression limitée à 256 caractères")));
        }
        let mut budget = Budget {
            consent: None,
            debugger: None,
            start: Instant::now(),
            limits: Default::default(),
            bytes: 0,
            fields: 0,
            total: 0,
            progress: &mut |_, _| true,
        };
        let expr = parse::expression(source, self.language, &mut budget).map_err(|mut error| {
            error.line = line;
            error
        })?;
        self.calculate(&expr)
    }

    pub fn lookup(&self, name: &str) -> Option<i128> {
        if let Some(value) = self.locals.get(name) {
            return Some(*value);
        }
        if self.language == Language::Template {
            if let Some(n) = super::eval::builtin_constant(name) {
                return Some(n);
            }
            if name == "this" {
                return Some(
                    self.fields
                        .get(&self.parent)
                        .copied()
                        .unwrap_or_else(|| i128::from(!self.parent.is_empty())),
                );
            }
            if let Some(member) = name.strip_prefix("this.") {
                return self
                    .fields
                    .get(&format!("{}.{member}", self.parent))
                    .copied();
            }
            let end = name.find(['.', '[']).unwrap_or(name.len());
            if let Some(path) = self.links.get(&name[..end]) {
                return self.fields.get(&format!("{path}{}", &name[end..])).copied();
            }
        }
        if !self.parent.is_empty()
            && let Some(value) = self.fields.get(&format!("{}.{name}", self.parent))
        {
            return Some(*value);
        }
        self.fields
            .get(name)
            .or_else(|| self.constants.get(name))
            .copied()
    }

    fn calculate(&self, expr: &Value) -> Result<i128> {
        let line = self.location.line;
        let lookup = |name: &str| {
            self.lookup(name).ok_or_else(|| {
                Error::new(line, say!("Entier indisponible à cet arrêt · {name}" => "Integer unavailable at this stop · {name}"))
            })
        };
        match expr {
            Value::Number(n) => Ok(i128::from(*n)),
            Value::Character(n, _) => Ok(i128::from(*n)),
            Value::Position => Ok(i128::from(self.position)),
            Value::Size => Ok(i128::from(self.size)),
            Value::Name(name) => lookup(name),
            Value::Indexed(name, indices) => {
                let mut path = name.clone();
                for (index, suffix) in indices {
                    let i = u64::try_from(self.calculate(index)?)
                        .map_err(|_| Error::new(line, "Indice hors limites"))?;
                    path.push_str(&format!("[{i}]{suffix}"));
                }
                lookup(&path)
            }
            Value::Unary(..) | Value::Binary(..) | Value::Conditional(..) => {
                arithmetic::operation(expr, line, |child| self.calculate(child))
            }
            Value::Call(..) | Value::Member(..) => Err(Error::new(
                line,
                tr("Les appels de fonctions sont désactivés dans les expressions surveillées"),
            )),
            Value::Literal(..) | Value::Text(..) | Value::Real(_) => {
                Err(Error::new(line, tr("Expression entière attendue")))
            }
        }
    }
}
pub trait Debugger {
    fn should_pause(&mut self, location: Location) -> bool;
    fn break_on_error(&self) -> bool {
        false
    }
    /// Retourner faux pour arrêter définitivement le calcul.
    fn pause(&mut self, frame: Frame, cancelled: &mut dyn FnMut() -> bool) -> bool;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::{Language, Request, evaluate_with_debugger};
    use hexaforge_core::Snapshot;
    use std::time::Duration;

    #[derive(Default)]
    struct Stops(Vec<Frame>);
    impl Debugger for Stops {
        fn should_pause(&mut self, _: Location) -> bool {
            true
        }
        fn pause(&mut self, frame: Frame, _: &mut dyn FnMut() -> bool) -> bool {
            self.0.push(frame);
            true
        }
    }

    fn stops(code: &str, language: Language) -> Vec<Frame> {
        let mut stops = Stops::default();
        evaluate_with_debugger(
            code,
            &Snapshot::bytes(vec![0, 3, 5, 6, 8, 11]),
            Request::new(language, 1..6),
            &mut |_, _| true,
            Some(&mut stops),
        )
        .unwrap();
        stops.0
    }

    #[test]
    fn watches_follow_fields_scopes_and_use_the_relative_position() {
        let states = stops(
            "ubyte n;\nlocal int k = n + 2;\nubyte v;\nubyte tail;",
            Language::Template,
        );
        assert!(states[0].evaluate("n * 2").is_err());
        assert_eq!(states[1].evaluate("n * 2"), Ok(6));
        assert_eq!(states[1].location.offset, 2);
        assert_eq!(states[1].evaluate("FileSize() - FTell()"), Ok(4));
        assert_eq!(states[2].evaluate("k == 5 ? (n + 1) << 1 : 1 / 0"), Ok(8));
        assert_eq!(states[3].evaluate("v * 3 - k"), Ok(10));
        let nested = stops(
            "typedef struct { ubyte n; ubyte v; } Item; Item a; ubyte b;",
            Language::Template,
        );
        let inside = nested
            .iter()
            .find(|f| f.parent == "a" && f.fields.contains_key("a.n"))
            .unwrap();
        assert_eq!(inside.evaluate("this.n + n"), Ok(6));
        assert_eq!(nested.last().unwrap().evaluate("a.n + a.v"), Ok(8));
    }

    #[test]
    fn watches_cannot_run_model_code_or_modify_the_stop() {
        let states = stops("ubyte n;\nubyte v;", Language::Template);
        let s = &states[1];
        for expr in [
            "n = 9",
            "n;",
            "n++",
            "Print(n)",
            "ReadByte(0)",
            "n / 0",
            "1 << 64",
            "n[-1]",
            "1 2",
            "n +",
            "0xffffffffffffffff * 0xffffffffffffffff",
        ] {
            assert_eq!(s.evaluate(expr).unwrap_err().line, 2, "{expr}");
        }
        assert!(s.evaluate(&"1".repeat(MAX_EXPRESSION + 1)).is_err());
        assert_eq!(s.evaluate("n"), Ok(3));
        assert_eq!(s.evaluate("0 && inconnu"), Ok(0));
        assert_eq!(s.evaluate("n || 1 / 0"), Ok(1));
        assert_eq!(s.evaluate("~(-1) + !0"), Ok(1));
    }

    #[test]
    fn debugger_keeps_shadowed_globals_and_enclosing_blocks_separate() {
        let states = stops(
            "u32 n = 7;\nif (true) {\n u32 n = 2;\n u32 both = n + 4;\n}\nu8 fin @ 0;",
            Language::Pattern,
        );
        let inside = states.iter().find(|f| f.location.line == 4).unwrap();
        assert_eq!(inside.scopes[0]["n"], 7);
        assert_eq!(inside.scopes[1]["n"], 2);
        assert_eq!(inside.evaluate("n"), Ok(2));
        assert_eq!(states.last().unwrap().evaluate("n"), Ok(7));
    }

    #[test]
    fn pattern_watches_use_their_own_position_and_array_subscripts() {
        let states = stops(
            "u8 index @ 0;\nu8 values[3] @ $;\nu8 end @ $;",
            Language::Pattern,
        );
        let last = states.last().unwrap();
        assert_eq!(last.evaluate("$"), Ok(4));
        assert_eq!(last.evaluate("values[index - 2]"), Ok(6));
        assert!(last.evaluate("FTell()").is_err());
    }

    struct Delay(usize);
    impl Debugger for Delay {
        fn should_pause(&mut self, _: Location) -> bool {
            true
        }
        fn pause(&mut self, frame: Frame, _: &mut dyn FnMut() -> bool) -> bool {
            self.0 += 1;
            if self.0 == 1 {
                std::thread::sleep(Duration::from_millis(160));
            }
            if self.0 == 2 {
                assert_eq!(frame.fields["taille"], 3);
            }
            true
        }
    }
    #[test]
    fn waiting_does_not_consume_execution_budget() {
        let data = Snapshot::bytes(vec![3, 4, 5, 6]);
        let mut request = Request::new(Language::Pattern, 0..4);
        request.limits.time = Duration::from_millis(100);
        let mut debug = Delay(0);
        let result = evaluate_with_debugger(
            "u8 taille @ 0;\nu8 bloc[taille] @ $;",
            &data,
            request,
            &mut |_, _| true,
            Some(&mut debug),
        )
        .unwrap();
        assert_eq!(debug.0, 2);
        assert_eq!(result.root.children.len(), 2);
    }
}
