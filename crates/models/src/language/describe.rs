//! Static declarations for documentation tools. Never run model expressions.
use super::{
    Budget, Error, Instant, Language, Limits, MAX_SOURCE, Result,
    parse::{self, Control, Definition, Parameter, Statement},
};
use hexaforge_core::language::tr;
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct Description {
    pub metadata: Vec<(String, String)>,
    pub symbols: Vec<Symbol>,
}

#[derive(Debug, Serialize)]
pub struct Symbol {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<std::path::PathBuf>,
    pub line: usize,
    pub kind: &'static str,
    pub name: String,
    pub signature: String,
    pub documentation: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub members: Vec<Symbol>,
}
impl Symbol {
    fn new(line: usize, kind: &'static str, name: &str, signature: String) -> Self {
        Self {
            source: None,
            line,
            kind,
            name: name.into(),
            signature,
            documentation: String::new(),
            members: vec![],
        }
    }
}

fn arguments(args: &[Parameter]) -> String {
    args.iter()
        .map(|arg| {
            let marker = if arg.variadic {
                "..."
            } else if arg.reference {
                "&"
            } else {
                ""
            };
            let default = if arg.default.is_some() { " = …" } else { "" };
            if arg.name.starts_with('<') {
                arg.ty.clone()
            } else {
                format!("{} {marker}{}{default}", arg.ty, arg.name)
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn declaration(statement: &Statement) -> Option<Symbol> {
    match statement {
        Statement::Read(d) => {
            let suffix = if d.count.is_some() { "[]" } else { "" };
            Some(Symbol::new(
                d.line,
                "field",
                &d.name,
                match &d.pointer {
                    Some(p) => format!("{} *{}{suffix} : {}", d.ty, d.name, p.ty),
                    None => format!("{} {}{suffix}", d.ty, d.name),
                },
            ))
        }
        Statement::Exec(line, control) => match &**control {
            Control::Parameter {
                name, ty, input, ..
            } => {
                let kind = if *input { "in" } else { "out" };
                Some(Symbol::new(
                    *line,
                    kind,
                    name,
                    format!("{ty} {name} {kind}"),
                ))
            }
            Control::Local {
                name, ty, fixed, ..
            } => {
                let kind = if *fixed { "const" } else { "local" };
                Some(Symbol::new(*line, kind, name, format!("{ty} {name}")))
            }
            _ => None,
        },
        _ => None,
    }
}

// An inspection has no input file, so keep the declarations in every branch.
fn declarations(body: &[Statement], symbols: &mut Vec<Symbol>) {
    for statement in body {
        if let Some(symbol) = declaration(statement) {
            symbols.push(symbol);
        } else if let Statement::Exec(_, control) = statement {
            match &**control {
                Control::If(_, yes, no) | Control::Try(yes, no) => {
                    declarations(yes, symbols);
                    declarations(no, symbols);
                }
                Control::Loop { body, .. } => declarations(body, symbols),
                Control::Match {
                    cases, fallback, ..
                } => {
                    for case in cases {
                        declarations(&case.body, symbols);
                    }
                    declarations(fallback, symbols);
                }
                _ => {}
            }
        }
    }
}

pub fn describe_prepared(source: &super::include::Expanded) -> Result<Description> {
    let mut description = describe_pattern(&source.code).map_err(|e| source.diagnostic(e))?;
    let lines = source.line_map();
    for symbol in &mut description.symbols {
        let (file, line) = lines.location(symbol.line);
        symbol.source = file.map(Into::into);
        symbol.line = line;
        for member in &mut symbol.members {
            let (file, line) = lines.location(member.line);
            member.source = file.map(Into::into);
            member.line = line;
        }
    }
    Ok(description)
}

pub fn describe_pattern(code: &str) -> Result<Description> {
    if code.len() > MAX_SOURCE {
        return Err(Error::new(1, tr("Source du modèle limitée à 1 Mio")));
    }
    let mut budget = Budget {
        consent: None,
        debugger: None,
        start: Instant::now(),
        limits: Limits::default(),
        bytes: code.len(),
        fields: 0,
        total: 0,
        progress: &mut |_, _| true,
    };
    let program = parse::parse(code, Language::Pattern, &mut budget)?;
    let mut symbols = Vec::new();
    declarations(&program.statements, &mut symbols);
    for (line, kind, name) in program.generic_types {
        symbols.push(Symbol::new(line, kind, &name, format!("{kind} {name}")));
    }
    for (name, f) in program.functions {
        symbols.push(Symbol::new(
            f.line,
            "fn",
            &name,
            format!("fn {name}({})", arguments(&f.args)),
        ));
    }
    for (name, def) in program.types {
        let line = program.definitions[&name];
        let mut symbol = match def {
            Definition::Alias(ty) => {
                Symbol::new(line, "using", &name, format!("using {name} = {ty}"))
            }
            Definition::Group {
                union,
                parameters,
                fields,
            } => {
                let kind = if union { "union" } else { "struct" };
                let params = if parameters.is_empty() {
                    String::new()
                } else {
                    format!("({})", arguments(&parameters))
                };
                let mut s = Symbol::new(line, kind, &name, format!("{kind} {name}{params}"));
                declarations(&fields, &mut s.members);
                s
            }
            Definition::Enum { repr, names } => {
                let mut s = Symbol::new(line, "enum", &name, format!("enum {name} : {repr}"));
                s.members = names
                    .iter()
                    .map(|(value, key)| {
                        Symbol::new(line, "variant", key, format!("{key} = {value}"))
                    })
                    .collect();
                s
            }
            Definition::Bits { members, .. } => {
                let mut s = Symbol::new(line, "bitfield", &name, format!("bitfield {name}"));
                s.members = members
                    .iter()
                    .map(|bit| {
                        Symbol::new(
                            bit.line,
                            "bits",
                            &bit.name,
                            format!("{} : {}", bit.name, bit.width),
                        )
                    })
                    .collect();
                s
            }
        };
        symbol.members.sort_by_key(|s| s.line);
        symbols.push(symbol);
    }
    symbols.sort_by_key(|s| s.line);
    let mut metadata = vec![];
    let mut comments = std::collections::BTreeMap::new();
    let mut pending = vec![];
    for (index, line) in code.trim_start_matches('\u{feff}').lines().enumerate() {
        let line = line.trim();
        if let Some(text) = line.strip_prefix("///") {
            pending.push(text.trim());
            continue;
        }
        if !pending.is_empty() {
            if !line.is_empty() {
                comments.insert(index + 1, pending.join(" "));
            }
            pending.clear();
        }
        if let Some(pragma) = line.strip_prefix("#pragma")
            && let Some((key, value)) = pragma.trim().split_once(char::is_whitespace)
            && matches!(
                key,
                "author" | "description" | "MIME" | "magic" | "filename"
            )
        {
            metadata.push((key.into(), value.trim().into()));
        }
    }
    for symbol in &mut symbols {
        symbol.documentation = comments.remove(&symbol.line).unwrap_or_default();
        for field in &mut symbol.members {
            field.documentation = comments.remove(&field.line).unwrap_or_default();
        }
    }
    Ok(Description { metadata, symbols })
}
