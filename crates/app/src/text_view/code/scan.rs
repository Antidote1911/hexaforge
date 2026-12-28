use super::super::syntax::Class;
use super::*;
use crate::interface::tr;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Role {
    Comment,
    String,
    Keyword,
    Number,
    Type,
    Function,
    Variable,
    Member,
    Namespace,
    Ordinary,
    Bracket(u8),
    Invalid,
}
#[derive(Clone, Debug)]
pub(super) struct Token {
    pub start: u32,
    pub end: u32,
    pub role: Role,
    pub target: Option<u32>,
}
#[derive(Clone, Copy, Debug)]
struct Unit {
    ch: char,
    offset: u32,
    row: u32,
}

#[derive(Default)]
pub(super) struct Scan {
    pub tokens: Vec<Token>,
    pub pairs: Vec<Block>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Block {
    pub start: u32,
    pub end: u32,
    pub first: u32,
    pub last: u32,
}
impl Scan {
    pub fn build(
        idx: &Index,
        syntax: Syntax,
        progress: &mut dyn FnMut(u64, u64) -> bool,
    ) -> io::Result<Self> {
        if idx.source.len() > MAX_BYTES {
            return Err(io::Error::other(tr("Modèle trop volumineux")));
        }
        let mut input = Vec::with_capacity(idx.source.len() as usize);
        idx.visit(0, idx.rows, |row| {
            if row.index % 128 == 0 && !progress(row.index, idx.rows * 2) {
                return Err(io::Error::new(
                    io::ErrorKind::Interrupted,
                    tr("Analyse annulée"),
                ));
            }
            let n = row.index as u32;
            input.extend(row.cells.iter().map(|g| Unit {
                ch: g.c,
                offset: g.begin as u32,
                row: n,
            }));
            if row.ending != Ending::Keep {
                input.push(Unit {
                    ch: '\n',
                    offset: row.content_end as u32,
                    row: n,
                });
            }
            Ok(())
        })?;
        let mut scan = Self::default();
        let mut names = HashMap::<String, (Role, u32)>::new();
        let mut symbols = Vec::<(usize, String)>::new();
        let mut stack = Vec::<(char, usize, u32)>::new();
        let mut scopes = vec![HashMap::new()];
        let mut declaration = None;
        let mut previous = ' ';
        let mut i = 0;
        let mut check = 0;
        while i < input.len() {
            if i >= check {
                if !progress(input.len() as u64 + i as u64, input.len() as u64 * 2) {
                    return Err(io::Error::new(
                        io::ErrorKind::Interrupted,
                        tr("Analyse annulée"),
                    ));
                }
                check = i + 8192;
            }
            let Unit {
                ch,
                offset: start,
                row,
            } = input[i];
            i += 1;
            if ch.is_whitespace() {
                continue;
            }
            if scan.tokens.len() >= 131072 {
                return Err(io::Error::other(tr("Limite de 131 072 éléments de code")));
            }
            let next = input.get(i).map(|u| u.ch);
            let mut role = Role::Ordinary;
            let mut target = None;
            let mut hint = None;
            match ch {
                '/' if next == Some('/') => {
                    while i < input.len() && input[i].ch != '\n' {
                        i += 1;
                    }
                    role = Role::Comment;
                }
                '/' if next == Some('*') => {
                    i += 1;
                    while i < input.len() {
                        if input[i].ch == '*' && input.get(i + 1).is_some_and(|u| u.ch == '/') {
                            i += 2;
                            break;
                        }
                        i += 1;
                    }
                    role = Role::Comment;
                }
                '"' | '\'' => {
                    while i < input.len() {
                        let c = input[i].ch;
                        i += 1;
                        if c == ch || c == '\n' {
                            break;
                        }
                        if c == '\\' && i < input.len() {
                            i += 1;
                        }
                    }
                    role = Role::String;
                }
                '(' | '[' | '{' => {
                    role = Role::Bracket((stack.len() % 3) as u8);
                    stack.push((ch, scan.tokens.len(), row));
                    if ch == '{' {
                        scopes.push(HashMap::new());
                    }
                }
                ')' | ']' | '}' => {
                    if let Some(&(open, at, first)) = stack.last()
                        && matches!((open, ch), ('(', ')') | ('[', ']') | ('{', '}'))
                    {
                        stack.pop();
                        if ch == '}' {
                            scopes.pop();
                        }
                        let other = &mut scan.tokens[at];
                        role = other.role;
                        target = Some(other.start);
                        other.target = Some(start);
                        if first < row {
                            scan.pairs.push(Block {
                                start: other.start,
                                end: start,
                                first,
                                last: row,
                            });
                        }
                    } else {
                        role = Role::Invalid;
                    }
                }
                c if c.is_ascii_digit() => {
                    while i < input.len()
                        && (input[i].ch.is_ascii_alphanumeric() || matches!(input[i].ch, '_' | '.'))
                    {
                        i += 1;
                    }
                    role = Role::Number;
                }
                c if c.is_alphabetic() || c == '_' => {
                    let begin = i - 1;
                    while i < input.len() && (input[i].ch.is_alphanumeric() || input[i].ch == '_') {
                        i += 1;
                    }
                    if i - begin > 512 {
                        return Err(io::Error::other(tr(
                            "Identifiant de plus de 512 caractères",
                        )));
                    }
                    let word: String = input[begin..i].iter().map(|u| u.ch).collect();
                    let class = syntax.classify(&word);
                    if let Some(kind) = declaration
                        && class == Class::Name
                    {
                        role = kind;
                        target = Some(start);
                        if matches!(kind, Role::Type | Role::Namespace | Role::Function) {
                            names.insert(word.clone(), (role, start));
                        } else {
                            scopes
                                .last_mut()
                                .unwrap()
                                .insert(word.clone(), (role, start));
                        }
                    } else if matches!(
                        word.as_str(),
                        "struct" | "union" | "enum" | "bitfield" | "using" | "namespace" | "fn"
                    ) {
                        role = Role::Keyword;
                        hint = Some(match word.as_str() {
                            "namespace" => Role::Namespace,
                            "fn" => Role::Function,
                            _ => Role::Type,
                        });
                    } else if class == Class::Type {
                        role = Role::Type;
                        hint = Some(if scopes.len() > 1 {
                            Role::Member
                        } else {
                            Role::Variable
                        });
                    } else if class == Class::Keyword || previous == '#' {
                        role = Role::Keyword;
                    } else if previous == '.' {
                        role = Role::Member;
                    } else if let Some(&(kind, at)) = scopes
                        .iter()
                        .rev()
                        .take(256)
                        .find_map(|s| s.get(&word))
                        .or_else(|| names.get(&word))
                    {
                        target = Some(at);
                        role = kind;
                        if role == Role::Type {
                            hint = Some(if scopes.len() > 1 {
                                Role::Member
                            } else {
                                Role::Variable
                            });
                        }
                    } else {
                        if input[i..]
                            .iter()
                            .find(|u| !u.ch.is_whitespace())
                            .is_some_and(|u| u.ch == '(')
                        {
                            role = Role::Function;
                        }
                        symbols.push((scan.tokens.len(), word));
                    }
                }
                _ => {}
            }
            if role != Role::Comment {
                previous = ch;
                declaration = hint;
            }
            let end = input.get(i).map_or(idx.source.len() as u32, |u| u.offset);
            scan.tokens.push(Token {
                start,
                end,
                role,
                target,
            });
        }
        for (_, at, _) in stack {
            scan.tokens[at].role = Role::Invalid;
        }
        for (at, name) in symbols {
            if let Some(&(kind, pos)) = names.get(&name) {
                scan.tokens[at].target = Some(pos);
                scan.tokens[at].role = kind;
            }
        }
        scan.pairs.sort_unstable_by_key(|p| p.start);
        Ok(scan)
    }
}
