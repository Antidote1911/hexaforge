//! Languages made of marks rather than words.
use super::{Class, Lexer, State, closing, find, next_visible, run, starts, word_char};
use hexaforge_editor::lines::Glyph;

fn space(cells: &[Glyph], i: usize) -> bool {
    cells.get(i).is_none_or(|g| g.c.is_whitespace())
}
/// Position of the bracket closing the one at `i`.
fn pair(cells: &[Glyph], i: usize, open: char, close: char) -> Option<usize> {
    let mut depth = 0;
    let mut n = i;
    while let Some(g) = cells.get(n) {
        if g.c == '\\' {
            n += 2;
            continue;
        }
        if g.c == open {
            depth += 1;
        } else if g.c == close {
            depth -= 1;
            if depth == 0 {
                return Some(n);
            }
        }
        n += 1;
    }
    None
}

impl Lexer {
    pub(super) fn markdown(&mut self, cells: &[Glyph]) {
        let all = 0..cells.len();
        let mut i = 0;
        if self.at.fresh {
            i = run(cells, 0, char::is_whitespace);
            let c = cells.get(i).map_or(' ', |g| g.c);
            let same = run(cells, i, |x| x == c);
            let rest_blank = cells[i + same..].iter().all(|g| g.c.is_whitespace());
            if let State::Fence(mark, count) = self.at.state {
                self.fill(all, Class::Text);
                if c == mark && same >= count && rest_blank {
                    self.at.state = State::Normal;
                }
                return;
            }
            if self.at.state == State::Normal {
                if matches!(c, '`' | '~')
                    && same >= 3
                    && (c == '~' || find(cells, i + same, "`").is_none())
                {
                    self.at.state = State::Fence(c, same);
                    return self.fill(all, Class::Text);
                }
                if c == '#' && same <= 6 && space(cells, i + same)
                    || c == '=' && same >= 2 && rest_blank
                {
                    self.at.state = State::Heading;
                    return self.fill(all, Class::Heading);
                }
                if c == '>' {
                    self.at.state = State::Line;
                    return self.fill(all, Class::Comment);
                }
                if matches!(c, '-' | '*' | '_') && same >= 3 && rest_blank {
                    return self.fill(all, Class::Comment);
                }
                let digits = run(cells, i, |c| c.is_ascii_digit());
                let marker = if matches!(c, '-' | '*' | '+') {
                    1
                } else if (1..=9).contains(&digits)
                    && cells
                        .get(i + digits)
                        .is_some_and(|g| matches!(g.c, '.' | ')'))
                {
                    digits + 1
                } else {
                    0
                };
                if marker > 0 && space(cells, i + marker) {
                    self.fill(i..i + marker, Class::Keyword);
                    i += marker;
                    if ["[ ] ", "[x] ", "[X] "]
                        .iter()
                        .any(|m| starts(cells, i + 1, m))
                    {
                        self.fill(i + 1..i + 4, Class::Keyword);
                        i += 4;
                    }
                } else if c == '['
                    && let Some(end) = find(cells, i, "]:")
                {
                    self.fill(i..end + 1, Class::Link);
                    return self.fill(end + 2..cells.len(), Class::Url);
                }
            }
        }
        match self.at.state {
            State::Heading => return self.fill(all, Class::Heading),
            State::Fence(..) => return self.fill(all, Class::Text),
            _ => {}
        }
        while i < cells.len() {
            if self.at.state != State::Normal {
                match self.continued(cells, i, false) {
                    Some(next) => i = next,
                    None => return,
                }
                continue;
            }
            let c = cells[i].c;
            let same = run(cells, i, |x| x == c);
            let inner = i > 0 && word_char(cells[i - 1].c);
            let mut span = None;
            match c {
                '\\' => {
                    i += 2;
                    continue;
                }
                '`' => {
                    let mut n = i + same;
                    while let Some(at) = find(cells, n, "`") {
                        let count = run(cells, at, |x| x == '`');
                        if count == same {
                            span = Some((at + count, Class::Text));
                            break;
                        }
                        n = at + count;
                    }
                }
                '<' if starts(cells, i, "<!--") => {
                    self.at.state = State::Block("-->");
                    continue;
                }
                '<' => {
                    if let Some(end) = find(cells, i, ">")
                        && cells
                            .get(i + 1)
                            .is_some_and(|g| g.c == '/' || g.c.is_alphabetic())
                    {
                        let link = find(&cells[..end], i, "://").is_some()
                            && find(&cells[..end], i, " ").is_none();
                        let class = if link { Class::Url } else { Class::Type };
                        span = Some((end + 1, class));
                    }
                }
                '[' | '!' => {
                    let open = if c == '!' { i + 1 } else { i };
                    if cells.get(open).is_some_and(|g| g.c == '[')
                        && let Some(end) = pair(cells, open, '[', ']')
                    {
                        let target = match cells.get(end + 1).map(|g| g.c) {
                            Some('(') => pair(cells, end + 1, '(', ')'),
                            Some('[') => pair(cells, end + 1, '[', ']'),
                            _ => None,
                        };
                        if let Some(target) = target {
                            self.fill(i..end + 1, Class::Link);
                            self.fill(end + 2..target, Class::Url);
                            i = target + 1;
                            continue;
                        }
                    }
                }
                '*' | '_' if same <= 3 && !space(cells, i + same) && !(c == '_' && inner) => {
                    let mut n = i + same;
                    while let Some(at) = (n..cells.len()).find(|&k| cells[k].c == c) {
                        let count = run(cells, at, |x| x == c);
                        let ends =
                            c == '*' || cells.get(at + count).is_none_or(|g| !word_char(g.c));
                        if count == same && ends && !space(cells, at - 1) {
                            span = Some((at + count, Class::Strong));
                            break;
                        }
                        n = at + count;
                    }
                }
                'h' if !inner && (starts(cells, i, "http://") || starts(cells, i, "https://")) => {
                    let mut end = i + run(cells, i, |c| {
                        !c.is_whitespace() && !matches!(c, ')' | '>' | '<' | '|' | '"' | ']')
                    });
                    while matches!(cells[end - 1].c, '.' | ',' | ';' | ':' | '!' | '?') {
                        end -= 1;
                    }
                    span = Some((end, Class::Url));
                }
                _ => {}
            }
            if let Some((end, class)) = span {
                self.fill(i..end, class);
                i = end;
            } else {
                i += if matches!(c, '`' | '*' | '_') {
                    same
                } else {
                    1
                };
            }
        }
    }

    pub(super) fn markup(&mut self, cells: &[Glyph]) {
        let mut i = 0;
        while i < cells.len() {
            match self.at.state {
                State::Normal => {}
                State::Embedded(name) => {
                    // The closing tag is read as any other.
                    let Some(end) = (i..cells.len())
                        .find(|&n| starts(cells, n, "</") && starts(cells, n + 2, name))
                    else {
                        return;
                    };
                    i = end;
                    self.at.state = State::Normal;
                }
                State::Tag(content) => {
                    let c = cells[i].c;
                    if c == '>' {
                        self.fill(i..i + 1, Class::Type);
                        self.at.state = content.map_or(State::Normal, State::Embedded);
                        i += 1;
                    } else if matches!(c, '"' | '\'') {
                        self.fill(i..i + 1, Class::Text);
                        self.at.state = State::TagQuote(c, content);
                        i += 1;
                    } else if matches!(c, '/' | '?') {
                        self.fill(i..i + 1, Class::Type);
                        i += 1;
                    } else {
                        let n = run(cells, i, |c| word_char(c) || matches!(c, '-' | ':' | '.'));
                        self.fill(i..i + n, Class::Attribute);
                        i += n.max(1);
                    }
                    continue;
                }
                State::TagQuote(q, content) => {
                    let end = (i..cells.len()).find(|&n| cells[n].c == q);
                    self.fill(i..end.map_or(cells.len(), |n| n + 1), Class::Text);
                    let Some(end) = end else { return };
                    i = end + 1;
                    self.at.state = State::Tag(content);
                    continue;
                }
                _ => {
                    match self.continued(cells, i, true) {
                        Some(next) => i = next,
                        None => return,
                    }
                    continue;
                }
            }
            if starts(cells, i, "<!--") {
                self.at.state = State::Block("-->");
            } else if starts(cells, i, "<![CDATA[") {
                self.at.state = State::Block("]]>");
            } else if cells[i].c == '<'
                && let Some(next) = cells.get(i + 1)
                && (matches!(next.c, '/' | '?' | '!') || next.c.is_alphabetic())
            {
                let name = i + 1 + run(cells, i + 1, |c| matches!(c, '/' | '?' | '!'));
                let end = name
                    + run(cells, name, |c| {
                        word_char(c) || matches!(c, '-' | ':' | '.')
                    });
                let content = ["script", "style"]
                    .into_iter()
                    .find(|s| name == i + 1 && end - name == s.len() && starts(cells, name, s));
                self.fill(i..end, Class::Type);
                self.at.state = State::Tag(content);
                i = end;
            } else if cells[i].c == '&'
                && let n = run(cells, i + 1, |c| c.is_alphanumeric() || c == '#')
                && n > 0
                && starts(cells, i + 1 + n, ";")
            {
                self.fill(i..i + n + 2, Class::Literal);
                i += n + 2;
            } else {
                i += 1;
            }
        }
    }

    pub(super) fn css(&mut self, cells: &[Glyph]) {
        let mut i = 0;
        // Set once a property name is passed, until the end of its value.
        let mut value = false;
        while i < cells.len() {
            if self.at.state != State::Normal {
                match self.continued(cells, i, false) {
                    Some(next) => i = next,
                    None => return,
                }
                continue;
            }
            let name = |c: char| word_char(c) || c == '-';
            let c = cells[i].c;
            let next = cells.get(i + 1).map_or(' ', |g| g.c);
            let (n, class) = match c {
                '/' if next == '*' => {
                    self.fill(i..i + 2, Class::Comment);
                    self.at.state = State::Block("*/");
                    i += 2;
                    continue;
                }
                '"' | '\'' => {
                    self.at.state = State::Quote(c, false);
                    (1, Class::Text)
                }
                '@' => (1 + run(cells, i + 1, name), Class::Keyword),
                '#' if value => (1 + run(cells, i + 1, name), Class::Literal),
                '.' | '#' if name(next) && !next.is_ascii_digit() => {
                    (1 + run(cells, i + 1, name), Class::Type)
                }
                '!' => (1 + run(cells, i + 1, name), Class::Keyword),
                _ if c.is_ascii_digit() => (
                    run(cells, i, |c| word_char(c) || matches!(c, '.' | '%')),
                    Class::Literal,
                ),
                _ if name(c) => {
                    let n = run(cells, i, name);
                    let property = !value
                        && next_visible(cells, i + n) == Some(':')
                        && find(cells, i, "{").is_none();
                    if property {
                        value = true;
                        (n, Class::Key)
                    } else if starts(cells, i + n, "(") {
                        (n, Class::Function)
                    } else if value {
                        (n, Class::Name)
                    } else {
                        (n, Class::Type)
                    }
                }
                _ => {
                    value &= !matches!(c, ';' | '{' | '}');
                    (1, Class::Name)
                }
            };
            self.fill(i..i + n, class);
            i += n;
        }
    }

    pub(super) fn yaml(&mut self, cells: &[Glyph]) {
        let mut i = 0;
        // Where a key or a value may begin.
        let mut open = self.at.fresh;
        while i < cells.len() {
            if self.at.state != State::Normal {
                match self.continued(cells, i, false) {
                    Some(next) => i = next,
                    None => return,
                }
                continue;
            }
            let c = cells[i].c;
            if c.is_whitespace() {
                i += 1;
                continue;
            }
            if c == '#' && (i == 0 || space(cells, i - 1)) {
                self.at.state = State::Line;
                continue;
            }
            if matches!(c, '[' | '{' | ',') {
                open = true;
                i += 1;
                continue;
            }
            if !open {
                i += 1;
                continue;
            }
            if matches!(c, '-' | '?') && space(cells, i + 1) || starts(cells, i, "---") {
                let n = run(cells, i, |x| x == c);
                self.fill(i..i + n, Class::Keyword);
                i += n;
                continue;
            }
            let quoted = matches!(c, '"' | '\'');
            let end = if quoted {
                closing(cells, i)
            } else {
                (i..cells.len()).find(|&n| {
                    cells[n].c == ':' && space(cells, n + 1)
                        || matches!(cells[n].c, ',' | ']' | '}')
                        || cells[n].c == '#' && space(cells, n - 1)
                })
            };
            if let Some(end) = end
                && starts(cells, end, ":")
                && space(cells, end + 1)
            {
                self.fill(i..end, Class::Key);
                i = end + 1;
                continue;
            }
            open = false;
            if quoted {
                self.fill(i..i + 1, Class::Text);
                self.at.state = State::Long(c, 1);
                i += 1;
                continue;
            }
            let mut end = end.unwrap_or(cells.len());
            while space(cells, end - 1) {
                end -= 1;
            }
            let word: String = cells[i..end].iter().map(|g| g.c).take(40).collect();
            let number = word
                .trim_start_matches(['-', '+'])
                .starts_with(|c: char| c.is_ascii_digit())
                && word.chars().all(|c| {
                    c.is_ascii_hexdigit() || matches!(c, '-' | '+' | '.' | '_' | 'x' | 'o' | ':')
                });
            if number
                || matches!(
                    word.to_ascii_lowercase().as_str(),
                    "true" | "false" | "null" | "yes" | "no" | "on" | "off" | "~"
                )
            {
                self.fill(i..end, Class::Literal);
            } else if matches!(c, '&' | '*' | '!') {
                end = i + run(cells, i, |c| !c.is_whitespace());
                self.fill(i..end, Class::Type);
                open = true;
            }
            i = end;
        }
    }
}
