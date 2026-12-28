//! A write hook computes a replacement in an isolated scope. It receives
//! neither a live document nor any file access and cannot commit a change.
use super::*;
use crate::language::{Limits, pages::Windows, string::Units};
use hexaforge_core::language::tr;
use hexaforge_core::say;
use std::time::{Duration, Instant};

pub struct Writer {
    program: Arc<Program>,
    expr: Arc<Value>,
    ty: String,
    original: i128,
    kind: Kind,
    big: bool,
    line: usize,
}

impl std::fmt::Debug for Writer {
    fn fmt(&self, fmt: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        fmt.debug_struct("Writer")
            .field("type", &self.ty)
            .field("line", &self.line)
            .finish_non_exhaustive()
    }
}

impl Engine<'_, '_> {
    pub(super) fn writer(&mut self, f: &Field, expr: &Arc<Value>, at: Place) -> Result<Writer> {
        let Some(kind @ (Kind::Int(_) | Kind::Uint(_))) = f.kind else {
            return Err(Error::new(
                at.line,
                tr("write attend un champ entier de taille fixe"),
            ));
        };
        if let Value::Name(key) = expr.as_ref() {
            let Some(function) = self.program.functions.get(key) else {
                return Err(Error::new(
                    at.line,
                    say!("Fonction d’écriture inconnue « {key} »" => "Unknown write function “{key}”"),
                ));
            };
            let valid = if let [target, text] = function.args.as_slice() {
                target.reference
                    && !text.reference
                    && function.result.as_deref() == Some("void")
                    && self.resolve(&target.ty, at.line)? == self.resolve(&f.type_name, at.line)?
                    && matches!(text.ty.as_str(), "string" | "wstring")
            } else {
                false
            };
            if !valid {
                return Err(Error::new(
                    at.line,
                    tr("Signature attendue · void écrire(Type &cible, string texte)"),
                ));
            }
        }
        self.budget.charge(at.line, 128 + f.type_name.len())?;
        Ok(Writer {
            program: self.program.clone(),
            expr: expr.clone(),
            ty: f.type_name.clone(),
            original: f.integer.unwrap(),
            kind,
            big: f.big,
            line: at.line,
        })
    }
}

impl Writer {
    pub fn encode(&self, input: &str) -> Result<Vec<u8>> {
        let limits = Limits {
            time: Duration::from_millis(100),
            memory: 1 << 20,
            ..Limits::default()
        };
        if input.len() > limits.value_bytes {
            return Err(Error::new(self.line, tr("Texte de conversion trop long")));
        }
        let mut budget = Budget {
            consent: None,
            limits,
            debugger: None,
            start: Instant::now(),
            bytes: 0,
            fields: 0,
            total: 0,
            progress: &mut |_, _| true,
        };
        let data = Snapshot::bytes(Vec::new());
        let request = Request::new(Language::Template, 0..0);
        let windows = Windows::new();
        let mut engine = Engine::new(&self.program, &data, &request, &mut budget, &windows);
        engine.writing = true;
        let at = Place {
            line: self.line,
            big: self.big,
            depth: 1,
            pos: 0,
            lower: 0,
            upper: 0,
            section: 0,
        };
        engine.local(&self.ty, "this", self.original, false, self.line, "")?;
        engine.declare_string(
            &Control::Local {
                ty: "string".into(),
                name: "value".into(),
                init: Some(Value::Literal(Units::from_str(input, false))),
                capacity: None,
                fixed: true,
            },
            "",
            at,
        )?;
        let value = if let Value::Name(function) = self.expr.as_ref() {
            let args = vec![Value::Name("this".into()), Value::Name("value".into())];
            engine.calculate(&Value::Call(function.clone(), args), "", at)?;
            engine.lookup("this", "", self.line)?
        } else {
            engine.calculate(&self.expr, "", at)?
        };
        engine.budget.check(self.line, 0)?;
        self.kind
            .encode(&value.to_string(), self.kind.width(&[]), self.big)
            .map_err(|e| Error::new(self.line, e.to_string()))
    }
}
