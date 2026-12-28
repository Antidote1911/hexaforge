//! A script works on an isolated snapshot. Its host chooses the only template
//! that RunTemplate may see, and decides whether to commit the result.
mod changes;
use super::*;
use crate::language::{LocalValue, Output, include::Expanded, pages::Windows, parse};
pub use changes::Change;
use hexaforge_core::language::tr;
use hexaforge_core::say;
use std::{ops::Range, time::Instant};

pub struct Input<'a> {
    pub filename: &'a str,
    pub script: &'a Expanded,
    /// The corresponding name is supplied in request.editor.template.
    pub template: Option<&'a Expanded>,
    pub run_before: bool,
}

pub struct Outcome {
    pub code: i128,
    pub output: Output,
    pub locals: Vec<LocalValue>,
    pub snapshot: Snapshot,
    pub changes: Vec<Change>,
    original: Snapshot,
    moves: Arc<changes::Movements>,
    pub template_runs: usize,
}

struct Mapped {
    range: Range<u64>,
    kind: Kind,
    big: bool,
    writable: bool,
}

pub(super) struct State<'a> {
    pub(super) filename: &'a str,
    template: Option<&'a Expanded>,
    fields: BTreeMap<String, Mapped>,
    edits: changes::Tracker,
    pub(super) exit: Option<i128>,
    runs: usize,
}

impl State<'_> {
    pub(super) fn integer(
        &self,
        source: &Snapshot,
        key: &str,
        line: usize,
    ) -> Result<Option<i128>> {
        let Some(field) = self.fields.get(key) else {
            return Ok(None);
        };
        let bytes = source
            .slice(field.range.clone())
            .map_err(|e| Error::new(line, e.to_string()))?;
        field
            .kind
            .decode(&bytes, field.big)
            .and_then(|s| s.parse().ok())
            .map(Some)
            .ok_or_else(|| {
                Error::new(
                    line,
                    say!("Champ entier illisible · {key}" => "Unreadable integer field · {key}"),
                )
            })
    }
}

/// Run prepared, explicitly supplied code. No path is opened by the interpreter.
pub fn run(
    input: Input<'_>,
    source: &Snapshot,
    request: Request,
    progress: &mut dyn FnMut(u64, u64) -> bool,
) -> Result<Outcome> {
    let code = &input.script.code;
    crate::language::environment::validate(&request.environment)?;
    if request.language != Language::Template
        || request.placement.is_some()
        || request.range.start > request.range.end
        || request.range.end > source.len()
        || code.len() > crate::language::MAX_SOURCE
        || request.editor.arguments.len() > 256
        || request
            .editor
            .arguments
            .iter()
            .map(String::len)
            .sum::<usize>()
            > 65536
    {
        return Err(Error::new(
            1,
            tr("Plage, source ou arguments de script incorrects"),
        ));
    }
    let mut budget = Budget {
        consent: None,
        debugger: None,
        start: Instant::now(),
        limits: request.limits,
        bytes: 0,
        fields: 0,
        total: request.range.end - request.range.start,
        progress,
    };
    budget.check(1, 0)?;
    budget.charge(1, code.len())?;
    source
        .check_sources()
        .map_err(|e| Error::new(1, e.to_string()))?;
    let program =
        Arc::new(parse::script(code, &mut budget).map_err(|e| input.script.diagnostic(e))?);
    let windows = Windows::new();
    let mut engine = Engine::new(&program, source, &request, &mut budget, &windows);
    engine.script = Some(Box::new(State {
        filename: input.filename,
        template: input.template,
        fields: BTreeMap::new(),
        edits: changes::Tracker::default(),
        exit: None,
        runs: 0,
    }));
    engine.output.warnings.clone_from(&input.script.warnings);
    let at = Place {
        section: 0,
        lower: request.range.start,
        upper: request.range.end,
        pos: request.range.start,
        big: request.big,
        depth: 1,
        line: 1,
    };
    let mut frame = Frame::new(at, String::new(), false);
    let execution = (|| {
        if input.run_before {
            engine.run_template(&[], "", at)?;
        }
        engine.sequence(&program.statements, &mut frame)
    })();
    let state = engine.script.take().unwrap();
    let code = match (state.exit, execution) {
        (Some(code), _) | (_, Ok(Exit::Return(Some(code)))) => code,
        (_, Ok(Exit::Next | Exit::Return(None))) => 0,
        (_, Err(e)) => {
            let mut error = input.script.diagnostic(e);
            error.output = Some(Box::new(engine.output));
            return Err(error);
        }
        _ => return Err(Error::new(frame.at.line, tr("Fin de script incorrecte"))),
    };
    let changes = state.edits.preview(source, &engine.source, engine.budget)?;
    source
        .check_sources()
        .map_err(|e| Error::new(1, e.to_string()))?;
    engine.budget.check(frame.at.line, engine.budget.total)?;
    Ok(Outcome {
        code,
        output: engine.output,
        locals: engine.recorded,
        snapshot: engine.source,
        changes,
        original: source.clone(),
        moves: Arc::new(state.edits.moves),
        template_runs: state.runs,
    })
}

impl Engine<'_, '_> {
    fn bind_field(&mut self, f: &Field, writable: bool) -> Result<()> {
        self.remember(f)?;
        if f.type_name == "Opcode" {
            self.budget
                .charge(f.line.unwrap_or(1), f.path.len() + f.value.len() + 96)?;
            self.formats
                .strings
                .insert(f.path.clone(), formats::Rendered::Opcode(f.value.clone()));
        } else if f.type_name.starts_with("Opcode[") {
            self.budget.charge(f.line.unwrap_or(1), f.path.len() + 96)?;
            self.formats.counts.insert(f.path.clone(), f.children.len());
        }
        let writable = writable && !f.read_only && !f.scattered;
        if let Some(kind @ (Kind::Int(_) | Kind::Uint(_))) = f.kind
            && f.bit_range.is_none()
            && f.range.end - f.range.start == kind.width(&[]) as u64
        {
            self.budget.charge(f.line.unwrap_or(1), f.path.len() + 96)?;
            self.script.as_mut().unwrap().fields.insert(
                f.path.clone(),
                Mapped {
                    kind,
                    range: f.range.clone(),
                    big: f.big,
                    writable,
                },
            );
        }
        for child in &f.children {
            self.bind_field(child, writable)?;
        }
        Ok(())
    }

    pub(super) fn run_template(&mut self, args: &[Value], parent: &str, at: Place) -> Result<()> {
        let (filename, clear) = match args {
            [] => (String::new(), false),
            [file] => (self.string_value(file, parent, at)?.string(), false),
            [file, clear] => (
                self.string_value(file, parent, at)?.string(),
                self.calculate(clear, parent, at)? != 0,
            ),
            _ => {
                return Err(Error::new(
                    at.line,
                    tr("RunTemplate attend un nom et un indicateur facultatifs"),
                ));
            }
        };
        let approved = &self.request.editor.template;
        let script = self.script.as_mut().unwrap();
        let Some(template) = script.template else {
            return Err(Error::new(
                at.line,
                tr("Choisissez un modèle .bt ouvert pour RunTemplate"),
            ));
        };
        if !filename.is_empty()
            && filename != *approved
            && Some(filename.as_str()) != approved.rsplit(['/', '\\']).next()
        {
            return Err(Error::new(
                at.line,
                tr("RunTemplate demande un autre modèle que celui choisi"),
            ));
        }
        if script.runs >= 16 {
            return Err(Error::new(
                at.line,
                tr("Limite de 16 appels de modèle par script"),
            ));
        }
        script.runs += 1;
        if clear {
            self.output.text.clear();
        }
        self.budget.charge(at.line, template.code.len())?;
        let evaluate = |budget: &mut Budget<'_>| {
            let program = Arc::new(parse::parse(&template.code, Language::Template, budget)?);
            super::read(
                &program,
                &self.source,
                &self.request,
                budget,
                &Windows::new(),
            )
        };
        let (root, variables) = evaluate(self.budget).map_err(|e| {
            let e = template.diagnostic(e);
            Error::new(
                at.line,
                say!("Modèle « {approved} » · {e}" => "Template “{approved}” · {e}"),
            )
        })?;
        let out = variables.output;
        if self.output.text.len() + out.text.len() > 65536
            || self.output.warnings.len() + out.warnings.len() + template.warnings.len() > 40
        {
            return Err(Error::new(at.line, tr("Sortie du modèle trop longue")));
        }
        self.output.text.push_str(&out.text);
        self.output
            .warnings
            .extend(template.warnings.iter().cloned());
        self.output.warnings.extend(out.warnings);
        if out.status.is_some() {
            self.output.status = out.status;
        }
        script.fields.clear();
        self.formats.strings.clear();
        self.formats.counts.clear();
        self.objects.clear();
        for field in &root.children {
            self.bind_field(field, true)?;
        }
        Ok(())
    }

    pub(super) fn assign_field(&mut self, name: &str, n: i128, at: Place) -> Result<()> {
        let Some(field) = self.script.as_ref().and_then(|s| s.fields.get(name)) else {
            return Err(Error::new(
                at.line,
                say!("Variable locale ou champ entier modifiable attendu · {name}" => "Expected a local variable or writable integer field · {name}"),
            ));
        };
        if !field.writable {
            return Err(Error::new(
                at.line,
                say!("Champ en lecture seule · {name}" => "Field is read-only · {name}"),
            ));
        }
        self.script_write(
            Place {
                pos: field.range.start,
                big: field.big,
                ..at
            },
            field.kind,
            n,
        )
    }

    pub(super) fn script_write(&mut self, at: Place, kind: Kind, n: i128) -> Result<()> {
        let bytes = kind
            .encode(&n.to_string(), kind.width(&[]), at.big)
            .map_err(|e| Error::new(at.line, e.to_string()))?;
        self.script_bytes(at, bytes)
    }

    pub(super) fn script_bytes(&mut self, at: Place, bytes: Vec<u8>) -> Result<()> {
        let end = self.request.range.end;
        // A normal write may grow a whole document, never run into the
        // unselected suffix of a restricted target.
        let mut removed = bytes.len() as u64;
        if self.request.range.start == 0 && end == self.source.len() {
            removed = removed.min(end.saturating_sub(at.pos));
        }
        self.script_replace(at, removed, bytes)
    }

    pub(super) fn script_replace(&mut self, at: Place, removed: u64, bytes: Vec<u8>) -> Result<()> {
        let added = bytes.len() as u64;
        if self.request.editor.read_only {
            return Err(Error::new(at.line, tr("Cible en lecture seule")));
        }
        if added != removed && !self.request.editor.resizable {
            return Err(Error::new(
                at.line,
                tr("Cette cible ne peut pas changer de taille"),
            ));
        }
        if added.max(removed) > 65536 {
            return Err(Error::new(
                at.line,
                tr("Écriture limitée à 64 Kio par appel"),
            ));
        }
        let end = at
            .pos
            .checked_add(removed)
            .filter(|&p| at.pos >= self.request.range.start && p <= self.request.range.end)
            .ok_or_else(|| Error::data(at.line, tr("Écriture hors de la plage du script")))?;
        self.budget.charge(at.line, removed as usize)?;
        let old = self.bytes(at, removed)?;
        if old == bytes {
            return Ok(());
        }
        // Charge for both comparison buffers and the eight-byte preview rows.
        self.budget
            .charge(at.line, 512 + 10 * added.max(removed) as usize)?;
        // An edited line can keep a long prefix and suffix. Leave those
        // bytes in the original snapshot so their positions remain exact.
        let (range, bytes) = if removed != added && removed != 0 && added != 0 {
            let prefix = old.iter().zip(&bytes).take_while(|(a, b)| a == b).count();
            let suffix = old[prefix..]
                .iter()
                .rev()
                .zip(bytes[prefix..].iter().rev())
                .take_while(|(a, b)| a == b)
                .count();
            (
                at.pos + prefix as u64..end - suffix as u64,
                bytes[prefix..bytes.len() - suffix].to_vec(),
            )
        } else {
            (at.pos..end, bytes)
        };
        let new_len = bytes.len() as u64;
        self.source = self
            .source
            .replace(range.clone(), Snapshot::bytes(bytes))
            .map_err(|e| Error::new(at.line, e.to_string()))?;
        let script = self.script.as_mut().unwrap();
        let view = Arc::make_mut(&mut self.request.editor);
        view.modified = true;
        if added != removed {
            self.request.range.end = self.request.range.end - removed + added;
            script.fields.clear();
            self.objects.clear();
        }
        script
            .edits
            .record(range, new_len, view, &self.request.range);
        self.search = None;
        self.text_index = None;
        self.formats.strings.clear();
        self.formats.counts.clear();
        Ok(())
    }
}
