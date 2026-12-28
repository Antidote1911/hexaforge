use super::{MAX_OUTPUT, Style};
use crate::interface::say;
use crate::interface::tr;
use std::io;

fn newline(out: &mut String, unit: &str, depth: usize, eol: &str) -> io::Result<()> {
    if depth > 256 || out.len() + eol.len() + depth * unit.len() > MAX_OUTPUT {
        return Err(io::Error::other(tr(
            "Indentation trop profonde ou résultat supérieur à 8 Mio",
        )));
    }
    out.push_str(eol);
    for _ in 0..depth {
        out.push_str(unit);
    }
    Ok(())
}

// Les nombres, les clés répétées et les séquences d'échappement restent littéraux.
pub(super) fn json(source: &str, style: Style, eol: &str) -> io::Result<String> {
    serde_json::from_str::<serde::de::IgnoredAny>(source)?;
    let unit = style.unit();
    let mut out = String::new();
    let mut depth = 0;
    let mut quoted = false;
    let mut escaped = false;
    let mut previous = ' ';
    for c in source.chars() {
        if quoted {
            out.push(c);
            if !escaped && c == '"' {
                quoted = false;
            }
            escaped = !escaped && c == '\\';
            continue;
        }
        if c.is_ascii_whitespace() {
            continue;
        }
        let close = matches!(c, ']' | '}');
        if close {
            depth -= 1;
        }
        if !style.compact
            && (previous == ','
                || (matches!(previous, '[' | '{') && !close)
                || (close && !matches!(previous, '[' | '{')))
        {
            newline(&mut out, &unit, depth, eol)?;
        }
        out.push(c);
        match c {
            '"' => quoted = true,
            '{' | '[' => depth += 1,
            ':' if !style.compact => out.push(' '),
            _ => {}
        }
        previous = c;
    }
    Ok(out)
}

fn end_tag(s: &str) -> io::Result<usize> {
    for (open, close) in [("<!--", "-->"), ("<![CDATA[", "]]>"), ("<?", "?>")] {
        if let Some(tail) = s.strip_prefix(open) {
            return tail
                .find(close)
                .map(|pos| open.len() + pos + close.len())
                .ok_or_else(|| {
                    io::Error::other(say!("{open} sans terminaison" => "Unterminated {open}"))
                });
        }
    }
    let mut quote = None;
    for (i, c) in s.char_indices().skip(1) {
        if quote == Some(c) {
            quote = None;
        } else if quote.is_none() {
            match c {
                '>' => return Ok(i + 1),
                '\'' | '"' => quote = Some(c),
                '<' => break,
                _ => {}
            }
        }
    }
    Err(io::Error::other(tr("Balise incomplète")))
}
fn block(name: &str) -> bool {
    matches!(
        name,
        "html"
            | "head"
            | "body"
            | "meta"
            | "link"
            | "title"
            | "base"
            | "main"
            | "div"
            | "section"
            | "nav"
            | "article"
            | "aside"
            | "details"
            | "summary"
            | "header"
            | "footer"
            | "address"
            | "figure"
            | "figcaption"
            | "blockquote"
            | "p"
            | "pre"
            | "script"
            | "style"
            | "ul"
            | "ol"
            | "li"
            | "dl"
            | "dt"
            | "dd"
            | "table"
            | "thead"
            | "tbody"
            | "th"
            | "td"
            | "tr"
            | "tfoot"
            | "caption"
            | "colgroup"
            | "col"
            | "form"
            | "fieldset"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "hr"
    )
}
fn void(name: &str) -> bool {
    matches!(
        name,
        "area"
            | "base"
            | "br"
            | "col"
            | "embed"
            | "hr"
            | "img"
            | "input"
            | "link"
            | "meta"
            | "param"
            | "source"
            | "track"
            | "wbr"
    )
}
fn raw_end(s: &str, name: &str) -> io::Result<usize> {
    s.match_indices("</")
        .find_map(|(i, _)| {
            let start = i + 2;
            let end = start + name.len();
            (s.get(start..end)?.eq_ignore_ascii_case(name)
                && s[end..].starts_with(['>', ' ', '\t', '\r', '\n']))
            .then_some(i)
        })
        .ok_or_else(|| {
            io::Error::other(say!("Balise </{name}> attendue" => "Expected tag </{name}>"))
        })
}
#[derive(Default)]
struct Group {
    name: String,
    preserve: bool,
    mixed: bool,
    children: usize,
}
struct Gap {
    start: usize,
    end: usize,
    group: usize,
    depth: usize,
}
fn blank(text: &str) -> bool {
    text.bytes()
        .all(|b| matches!(b, b' ' | b'\t' | b'\r' | b'\n'))
}

// Une seule passe repère les intervalles entre balises. La présence ultérieure
// de texte dans un groupe interdit aussi de modifier ses premiers intervalles.
pub(super) fn markup(source: &str, style: Style, html: bool, eol: &str) -> io::Result<String> {
    if !html {
        roxmltree::Document::parse_with_options(
            source,
            roxmltree::ParsingOptions {
                nodes_limit: 150_000,
                ..Default::default()
            },
        )
        .map_err(io::Error::other)?;
    }
    let mut groups = vec![Group::default()];
    let mut stack = vec![0];
    let mut gaps = Vec::new();
    let mut pos = 0;
    let mut count = 0;
    while let Some(delta) = source[pos..].find('<') {
        count += 1;
        if count > 150_000 || stack.len() > 257 {
            return Err(io::Error::other(tr(
                "Trop de balises ou profondeur supérieure à 256",
            )));
        }
        let at = pos + delta;
        let end = at + end_tag(&source[at..])?;
        let tag = &source[at..end];
        let close = tag.starts_with("</");
        let instruction = tag.starts_with("<!") || tag.starts_with("<?");
        let inner = &tag[if close { 2 } else { 1 }..tag.len() - 1];
        let raw = inner
            .split([' ', '\n', '\r', '\t', '/'])
            .next()
            .unwrap_or_default();
        if raw.is_empty() {
            return Err(io::Error::other(tr("Nom de balise manquant")));
        }
        let name = if html {
            raw.to_ascii_lowercase()
        } else {
            raw.to_string()
        };
        let parent = *stack.last().unwrap();
        let depth = stack.len() - 1;
        let group = &mut groups[parent];
        if !blank(&source[pos..at])
            || tag.starts_with("<![CDATA[")
            || (html && !close && !instruction && !block(&name))
        {
            group.mixed = true;
        }
        if close && (parent == 0 || group.name != name) {
            return Err(io::Error::other(
                say!("Fermeture inattendue {tag}" => "Unexpected closing tag {tag}"),
            ));
        }
        if (!close && (parent != 0 || group.children > 0)) || (close && group.children > 0) {
            gaps.push(Gap {
                start: pos,
                end: at,
                group: parent,
                depth: if close { depth - 1 } else { depth },
            });
        }
        pos = end;
        if close {
            stack.pop();
            continue;
        }
        group.children += 1;
        if instruction || tag.ends_with("/>") || (html && void(&name)) {
            continue;
        }
        let raw_text = html && matches!(name.as_str(), "script" | "style" | "textarea" | "title");
        let preserve = group.preserve
            || (html && matches!(name.as_str(), "pre" | "svg" | "math"))
            || (!html && tag.contains("xml:space"))
            || raw_text;
        if raw_text {
            pos += raw_end(&source[pos..], &name)?;
        }
        stack.push(groups.len());
        groups.push(Group {
            name,
            preserve,
            ..Default::default()
        });
    }
    if stack.len() != 1 {
        return Err(io::Error::other(say!(
            "Balise </{}> attendue" => "Expected tag </{}>",
            groups[*stack.last().unwrap()].name
        )));
    }
    if groups[0].children == 0 {
        return Err(io::Error::other(tr("Aucune balise à formater")));
    }
    if !blank(&source[pos..]) {
        groups[0].mixed = true;
    }
    let unit = style.unit();
    let mut out = String::new();
    let mut cursor = 0;
    for gap in gaps {
        let group = &groups[gap.group];
        if !group.preserve && !group.mixed {
            out.push_str(&source[cursor..gap.start]);
            if !style.compact {
                newline(&mut out, &unit, gap.depth, eol)?;
            }
            cursor = gap.end;
        }
    }
    out.push_str(&source[cursor..]);
    Ok(out)
}
