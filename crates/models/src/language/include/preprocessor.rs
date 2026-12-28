//! Binary Template directives share definitions across approved includes.
//! Conditional blocks and comments must close within the file that opens them.
use super::{BTreeMap, MAX_SOURCE};
use hexaforge_core::language::tr;
use hexaforge_core::say;

type Result<T> = std::result::Result<T, String>;

struct Branch {
    enabled: bool,
    otherwise: bool,
    line: usize,
}

#[derive(Default)]
pub(super) struct Context {
    branches: Vec<Branch>,
    pub comment: bool,
}

impl Context {
    fn active(&self) -> bool {
        self.branches.last().is_none_or(|b| b.enabled)
    }
    pub fn unclosed(&self) -> Option<usize> {
        self.branches.last().map(|b| b.line)
    }
}

pub(super) enum Output {
    Code(String),
    Include(String),
    Warning(String),
    Blank,
}

pub(super) struct Processor {
    symbols: BTreeMap<String, String>,
    remaining: usize,
}

fn name_end(s: &str) -> usize {
    if !s.starts_with(|c: char| c == '_' || c.is_ascii_alphabetic()) {
        return 0;
    }
    s.bytes()
        .take_while(|c| *c == b'_' || c.is_ascii_alphanumeric())
        .count()
}

fn identifier(s: &str) -> Result<&str> {
    if s.is_empty() || name_end(s) != s.len() || s.len() > 128 {
        return Err(tr("Nom de constante attendu").into());
    }
    Ok(s)
}

fn quote_end(bytes: &[u8], start: usize) -> usize {
    let mut i = start + 1;
    while i < bytes.len() {
        if bytes[i] == bytes[start] {
            return i + 1;
        }
        if bytes[i] == b'\\' {
            i += 1;
        }
        i += 1;
    }
    bytes.len()
}

// Replacing comments with whitespace avoids accidentally joining identifiers.
fn uncomment(line: &str, block: &mut bool) -> String {
    let mut data = line.as_bytes().to_owned();
    let mut i = 0;
    while i < data.len() {
        if *block {
            if data[i..].starts_with(b"*/") {
                data[i..i + 2].fill(b' ');
                i += 2;
                *block = false;
            } else {
                data[i] = b' ';
                i += 1;
            }
        } else if matches!(data[i], b'"' | b'\'') {
            i = quote_end(&data, i);
        } else if data[i..].starts_with(b"//") {
            data.truncate(i);
            break;
        } else if data[i..].starts_with(b"/*") {
            *block = true;
            data[i..i + 2].fill(b' ');
            i += 2;
        } else {
            i += 1;
        }
    }
    // Only complete comment spans are replaced and both delimiters are ASCII.
    String::from_utf8(data).expect("comment boundaries are ASCII")
}

impl Processor {
    pub fn new(script: bool) -> Self {
        let mut symbols = BTreeMap::new();
        for (name, enabled) in [
            ("_010EDITOR", true),
            ("_010_WIN", cfg!(windows)),
            ("_010_MAC", cfg!(target_os = "macos")),
            ("_010_LINUX", cfg!(target_os = "linux")),
            ("_010_64BIT", cfg!(target_pointer_width = "64")),
            ("_010_SCRIPT", script),
        ] {
            if enabled {
                symbols.insert(name.into(), "1".into());
            }
        }
        Self {
            symbols,
            remaining: 4 * MAX_SOURCE,
        }
    }

    fn replace(&mut self, source: &str) -> Result<String> {
        let mut out = String::new();
        // A shared budget also bounds macros that expand to empty text.
        Self::walk(
            &self.symbols,
            source,
            &mut Vec::new(),
            &mut out,
            &mut self.remaining,
        )?;
        Ok(out)
    }

    fn walk<'a>(
        symbols: &'a BTreeMap<String, String>,
        source: &str,
        stack: &mut Vec<&'a str>,
        out: &mut String,
        remaining: &mut usize,
    ) -> Result<()> {
        *remaining = remaining
            .checked_sub(source.len() + 1)
            .ok_or(tr("Trop de substitutions de constantes"))?;
        let data = source.as_bytes();
        let mut i = 0;
        let mut copied = 0;
        while i < data.len() {
            if matches!(data[i], b'"' | b'\'') {
                i = quote_end(data, i);
                continue;
            }
            if data[i] == b'_' || data[i].is_ascii_alphanumeric() {
                let start = i;
                while i < data.len() && (data[i] == b'_' || data[i].is_ascii_alphanumeric()) {
                    i += 1;
                }
                let name = &source[start..i];
                if let Some((key, value)) = symbols.get_key_value(name) {
                    if stack.len() >= 32 || stack.contains(&key.as_str()) {
                        return Err(say!(
                            "Cycle ou profondeur excessive dans la constante « {name} »" => "Cycle or excessive depth in constant “{name}”"
                        ));
                    }
                    out.push_str(&source[copied..start]);
                    stack.push(key);
                    Self::walk(symbols, value, stack, out, remaining)?;
                    stack.pop();
                    copied = i;
                }
            } else {
                i += 1;
            }
        }
        out.push_str(&source[copied..]);
        if out.len() > MAX_SOURCE {
            return Err(tr("Source développée limitée à 1 Mio").into());
        }
        Ok(())
    }

    pub fn process(&mut self, line: &str, number: usize, ctx: &mut Context) -> Result<Output> {
        let clean = uncomment(line, &mut ctx.comment);
        let Some(directive) = clean.trim_start().strip_prefix('#') else {
            return if ctx.active() {
                self.replace(&clean).map(Output::Code)
            } else {
                Ok(Output::Blank)
            };
        };
        let directive = directive.trim();
        let (key, rest) = directive.split_at(name_end(directive));
        let arg = rest.trim();
        match key {
            "ifdef" | "ifndef" => {
                if ctx.branches.len() >= 64 {
                    return Err(tr("Plus de 64 conditions imbriquées").into());
                }
                let found = self.symbols.contains_key(identifier(arg)?);
                ctx.branches.push(Branch {
                    enabled: ctx.active() && (found == (key == "ifdef")),
                    otherwise: false,
                    line: number,
                });
            }
            "else" if arg.is_empty() => {
                let mut branch = ctx.branches.pop().ok_or(tr("#else sans condition"))?;
                if branch.otherwise {
                    return Err(tr("Deuxième #else pour la même condition").into());
                }
                branch.enabled = ctx.active() && !branch.enabled;
                branch.otherwise = true;
                ctx.branches.push(branch);
            }
            "endif" if arg.is_empty() => {
                ctx.branches.pop().ok_or(tr("#endif sans condition"))?;
            }
            "else" | "endif" => {
                return Err(
                    say!("Argument inattendu après #{key}" => "Unexpected argument after #{key}"),
                );
            }
            _ if !ctx.active() => (),
            "define" => {
                let (name, value) = arg.split_at(name_end(arg));
                let name = identifier(name)?;
                if value.starts_with('(') {
                    return Err(tr(
                        "Macros avec paramètres non prises en charge dans le dialecte 010",
                    )
                    .into());
                }
                if self.symbols.len() >= 4096 && !self.symbols.contains_key(name) {
                    return Err(tr("Limite de 4 096 constantes").into());
                }
                self.symbols.insert(name.into(), value.trim().to_owned());
            }
            "undef" => {
                self.symbols.remove(identifier(arg)?);
            }
            "include" => {
                let target = if arg.starts_with('<') {
                    arg.to_owned()
                } else {
                    self.replace(arg)?
                };
                return Ok(Output::Include(format!("#include {target}")));
            }
            "error" | "warning" | "link" => {
                let value = self.replace(arg)?;
                let text = value.trim();
                if text.len() < 2
                    || !text.starts_with('"')
                    || !text.ends_with('"')
                    || quote_end(text.as_bytes(), 0) != text.len()
                    || text.len() > 1026
                {
                    return Err(say!(
                        "#{key} attend un texte entre guillemets de 1 024 octets au maximum" => "#{key} expects quoted text of up to 1,024 bytes"
                    ));
                }
                let message = &text[1..text.len() - 1];
                return match key {
                    "error" => Err(format!("#error · {message}")),
                    "warning" => Ok(Output::Warning(message.to_owned())),
                    _ if message.is_empty() => Err(tr("Nom de bibliothèque attendu").into()),
                    _ => Ok(Output::Code(format!("#link {text}"))),
                };
            }
            "endlink" if arg.is_empty() => return Ok(Output::Code("#endlink".into())),
            _ => {
                return Err(
                    say!("Directive 010 inconnue ou incorrecte · #{key}" => "Unknown or invalid 010 directive · #{key}"),
                );
            }
        }
        Ok(Output::Blank)
    }
}
