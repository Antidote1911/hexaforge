//! Convert a single compiler symbol. No module is loaded or executed.
mod dlang;

pub const MAX_INPUT: usize = 4096;
const MAX_OUTPUT: usize = 64 * 1024;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Family {
    Itanium,
    Microsoft,
    Rust,
    D,
}

use Family::*;

impl Family {
    pub fn label(self) -> &'static str {
        match self {
            Itanium => "C++ Itanium",
            Microsoft => "C++ MSVC",
            Rust => "Rust",
            D => "D",
        }
    }

    pub fn example(self) -> &'static str {
        match self {
            Itanium => "_ZN7atelier5totalEii",
            Microsoft => "?total@atelier@@YAHHH@Z",
            Rust => "_RNvCskTywaAVTvAy_7atelier5total",
            D => "_D7atelier5totalFiiZi",
        }
    }

    fn decode(self, text: &str) -> Option<String> {
        match self {
            Itanium => cpp_demangle::Symbol::new(text.as_bytes())
                .ok()?
                .demangle()
                .ok(),
            Microsoft => undname::demangle(text, undname::Flags::default()).ok(),
            Rust => rustc_demangle::try_demangle(text)
                .ok()
                .map(|symbol| format!("{symbol:#}")),
            D => dlang::decode(text),
        }
    }
}

pub fn candidate(text: &str) -> bool {
    ["_Z", "__Z", "_R", "__R", "ZN", "R", "?", "_D"]
        .iter()
        .any(|prefix| text.starts_with(prefix))
}

pub fn decode(text: &str, choice: Option<Family>) -> Option<(Family, String)> {
    let text = text.trim();
    if text.is_empty() || text.len() > MAX_INPUT || text.chars().any(char::is_control) {
        return None;
    }
    let families: &[Family] = if let Some(ref family) = choice {
        std::slice::from_ref(family)
    } else if text.starts_with('?') {
        &[Microsoft]
    } else if text.starts_with("_D") {
        &[D]
    } else if text.trim_start_matches('_').starts_with('R') || text.contains("17h") {
        &[Rust, Itanium]
    } else {
        &[Itanium, Rust]
    };
    families.iter().find_map(|&f| {
        let value = f.decode(text)?;
        (value != text && !value.is_empty() && value.len() <= MAX_OUTPUT).then_some((f, value))
    })
}

pub fn name(text: &str) -> Option<String> {
    decode(text, None).map(|(_, value)| value)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn four_distinct_encodings_of_the_same_function() {
        for (f, expected) in [
            (Itanium, "atelier::total(int, int)"),
            (Microsoft, "int __cdecl atelier::total(int, int)"),
            (Rust, "atelier::total"),
            (D, "atelier.total(int, int)"),
        ] {
            let text = f.example();
            assert!(candidate(text));
            assert_eq!(
                decode(text, None).map(|(f, s)| (f.label(), s)),
                Some((f.label(), expected.into()))
            );
            assert_eq!(name(text).as_deref(), Some(expected));
        }
    }
    #[test]
    fn ambiguous_legacy_prefixes_and_bad_names() {
        assert_eq!(
            name("_ZN4demo4main17h0123456789abcdefE").as_deref(),
            Some("demo::main")
        );
        assert_eq!(
            name("_ZN7atelier5totalE").as_deref(),
            Some("atelier::total")
        );
        assert_eq!(name("notes du projet"), None);
        assert!(decode(D.example(), Some(Microsoft)).is_none());
        assert_eq!(name("a\0b"), None);
        assert_eq!(name(&"R".repeat(MAX_INPUT + 1)), None);
    }
}
