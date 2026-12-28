pub use editor::show;
mod editor;

use crate::interface::say;
use crate::interface::tr;
use crate::{
    find::actions::{Pattern, Rules},
    query::{Mode, Settings},
};
use eframe::egui::Color32;
use hexaforge_core::{Document, Snapshot};
use hexaforge_editor::{inspector::Kind, predicate::Predicate, text::expressions::Request};
use serde::{Deserialize, Serialize};
use std::{io, ops::Range};

const MAX_RULES: usize = 24;
const MAX_CLAUSES: usize = 48;
const MAX_SCANS: usize = 16;
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
enum Format {
    Condition,
    Bytes,
    Word,
    Range,
    Text,
    Regex,
}
impl Format {
    fn label(self) -> &'static str {
        match self {
            Self::Condition => "Expression",
            Self::Bytes => tr("Octets"),
            Self::Word => tr("Mot 16 bits"),
            Self::Range => tr("Intervalle"),
            Self::Text => tr("Texte UTF-8"),
            Self::Regex => tr("Regex octets"),
        }
    }
    fn example(self) -> &'static str {
        match self {
            Self::Condition => "value == 0 && offset % 2 == 0",
            Self::Bytes => "50 4B ?? 04",
            Self::Word => "0x1234",
            Self::Range => "0x20..0x7E",
            Self::Text => "exemple",
            Self::Regex => r"ID=[0-9]+",
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
struct Clause {
    format: Format,
    text: String,
    color: [u8; 3],
    big: bool,
    ignore_case: bool,
}
impl Clause {
    fn new(text: &str, color: [u8; 3]) -> Self {
        Self {
            format: Format::Condition,
            text: text.to_owned(),
            color,
            big: false,
            ignore_case: false,
        }
    }
    fn compile(&self, name: &str, scans: &mut Rules) -> io::Result<Test> {
        let text = &self.text;
        if text.is_empty() || text.len() > 1024 {
            return Err(io::Error::other(tr(
                "Saisissez un motif de 1 à 1 024 octets",
            )));
        }
        let pattern = match self.format {
            Format::Condition => return Ok(Test::Condition(Predicate::compile(text)?)),
            Format::Regex => {
                let request = Request {
                    pattern: text.clone(),
                    ignore_case: self.ignore_case,
                    ..Default::default()
                };
                request.scan(Snapshot::default(), 0..0, &mut |_, _| true)?;
                Pattern::Expression(request)
            }
            format => {
                let mut settings = Settings {
                    suffixes: false,
                    ..Default::default()
                };
                match format {
                    Format::Bytes => {}
                    Format::Text => {
                        settings.mode = Mode::Text;
                        settings.ignore_case = self.ignore_case;
                    }
                    Format::Range | Format::Word => {
                        settings.mode = Mode::Number;
                        settings.kind = Kind::Uint(if format == Format::Range { 1 } else { 2 });
                    }
                    _ => unreachable!(),
                }
                settings.compile(text, self.big)?;
                Pattern::Fixed {
                    text: text.clone(),
                    settings,
                    big: self.big,
                    options: 1.into(),
                }
            }
        };
        let slot = scans.register(pattern, name);
        if slot >= MAX_SCANS {
            return Err(io::Error::other(tr(
                "Maximum de 16 motifs nécessitant une recherche",
            )));
        }
        Ok(Test::Search(slot))
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
struct Rule {
    name: String,
    enabled: bool,
    clauses: Vec<Clause>,
}
#[derive(Default, Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Set(Vec<Rule>);

enum Test {
    Condition(Predicate),
    Search(usize),
}
#[derive(Default)]
struct Program {
    generation: u64,
    rules: Vec<(Test, Color32)>,
    scans: Rules,
    values: bool,
}
impl Set {
    fn compile(&self) -> io::Result<Program> {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let mut program = Program {
            generation: NEXT.fetch_add(1, Ordering::Relaxed),
            ..Default::default()
        };
        if self.0.len() > MAX_RULES
            || self.0.iter().map(|r| r.clauses.len()).sum::<usize>() > MAX_CLAUSES
        {
            return Err(io::Error::other(tr(
                "Limite de 24 règles et 48 conditions au total",
            )));
        }
        for r in &self.0 {
            if r.name.trim().is_empty() || r.name.len() > 512 || r.clauses.is_empty() {
                return Err(io::Error::other(tr(
                    "Chaque règle doit avoir un nom et au moins un motif",
                )));
            }
            let mut disabled = Rules::default();
            for (i, c) in r.clauses.iter().enumerate() {
                let target = if r.enabled {
                    &mut program.scans
                } else {
                    &mut disabled
                };
                let test = c.compile(&r.name, target).map_err(|e| {
                    io::Error::other(
                        say!("{} · motif {} — {e}" => "{} · pattern {} — {e}", r.name, i + 1),
                    )
                })?;
                if r.enabled {
                    program.values |= matches!(test, Test::Condition(_));
                    let [red, green, blue] = c.color;
                    program
                        .rules
                        .push((test, Color32::from_rgb(red, green, blue)));
                }
            }
        }
        Ok(program)
    }
    pub fn validate(&self) -> io::Result<()> {
        self.compile().map(drop)
    }
}

#[derive(Default)]
pub struct State {
    inherited: Set,
    active: Set,
    applied: Program,
    origin: Origin,
    draft: Option<editor::Form>,
}
#[derive(Default, Clone, Copy, PartialEq)]
enum Origin {
    #[default]
    Profile,
    Session,
    File,
}
impl State {
    pub fn attach(&mut self, profile: Set, file: Option<&Set>) -> io::Result<()> {
        self.inherited = profile;
        if self.origin == Origin::Session {
            return Ok(());
        }
        let set = file.unwrap_or(&self.inherited);
        self.applied = set.compile()?;
        self.active = set.clone();
        self.origin = if file.is_some() {
            Origin::File
        } else {
            Origin::Profile
        };
        Ok(())
    }
    pub fn busy(&self) -> bool {
        self.applied.scans.busy()
    }
    pub fn invalidate(&mut self, revision: u64) {
        self.applied.scans.invalidate(revision);
    }
    pub fn poll(&mut self, doc: &Document) {
        self.applied.scans.poll(doc);
    }
    pub fn generation(&self) -> (u64, bool) {
        (self.applied.generation, self.busy())
    }
    pub fn needs_bytes(&self) -> bool {
        self.applied.values
    }
    pub fn color(&self, range: Range<u64>, value: Option<u8>) -> Option<Color32> {
        self.applied.rules.iter().find_map(|(test, color)| {
            let matches = match test {
                Test::Condition(predicate) => value.is_some_and(|v| predicate.test(v, range.start)),
                Test::Search(i) => self.applied.scans.intersects(*i, range.clone()),
            };
            matches.then_some(*color)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hexaforge_core::Access;
    use std::time::{Duration, Instant};
    fn clause(format: Format, text: &str, color: [u8; 3]) -> Clause {
        Clause {
            format,
            ..Clause::new(text, color)
        }
    }
    fn set(clauses: Vec<Clause>) -> Set {
        Set(vec![Rule {
            name: "Marqueurs".into(),
            enabled: true,
            clauses,
        }])
    }
    fn wait(s: &mut State, d: &Document) {
        let end = Instant::now() + Duration::from_secs(5);
        loop {
            s.invalidate(d.revision());
            s.poll(d);
            if !s.busy() {
                break;
            }
            assert!(Instant::now() < end);
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    #[test]
    fn first_matching_rule_wins_and_disabled_rules_fall_through() -> io::Result<()> {
        let mut palette = set(vec![
            Clause::new("offset > 0xFFFFFFFF && value == 0", [1, 2, 3]),
            Clause::new("value == 0", [4, 5, 6]),
        ]);
        let mut state = State::default();
        state.attach(palette.clone(), None)?;
        assert_eq!(state.color(0..1, Some(0)), Some(Color32::from_rgb(4, 5, 6)));
        assert_eq!(
            state.color(1 << 32..(1 << 32) + 1, Some(0)),
            Some(Color32::from_rgb(1, 2, 3))
        );
        assert!(state.color(0..1, Some(1)).is_none());
        palette.0[0].enabled = false;
        state.attach(Set::default(), Some(&palette))?;
        assert!(state.color(0..1, Some(0)).is_none());
        Ok(())
    }
    #[test]
    fn pattern_rules_rescan_text_words_ranges_and_regex_after_edits() -> io::Result<()> {
        let mut d = Document::from_bytes(b"PK\x34\x12\x84ZabcID=12!".to_vec(), Access::Resizable);
        let mut state = State::default();
        let palette = set(vec![
            clause(Format::Bytes, "50 4?", [1, 2, 3]),
            clause(Format::Word, "0x1234", [2, 2, 3]),
            clause(Format::Range, "0x80..0x90", [3, 2, 3]),
            clause(Format::Text, "abc", [4, 2, 3]),
            clause(Format::Regex, "ID=[0-9]+", [5, 2, 3]),
        ]);
        state.attach(palette, None)?;
        wait(&mut state, &d);
        for (i, color) in [
            (0, 1),
            (1, 1),
            (2, 2),
            (3, 2),
            (4, 3),
            (7, 4),
            (9, 5),
            (13, 5),
        ] {
            assert_eq!(
                state.color(i..i + 1, None),
                Some(Color32::from_rgb(color, 2, 3)),
                "{i}"
            );
        }
        assert!(state.color(14..15, None).is_none());
        d.replace(0..2, b"??".to_vec(), "Essai")?;
        wait(&mut state, &d);
        assert!(state.color(0..1, None).is_none());
        assert_eq!(state.color(12..13, None), Some(Color32::from_rgb(5, 2, 3)));
        Ok(())
    }
    #[test]
    fn invalid_patterns_are_rejected_before_application() {
        for (f, s) in [
            (Format::Condition, "value = 1"),
            (Format::Word, "65536"),
            (Format::Range, "1..260"),
            (Format::Regex, "["),
        ] {
            assert!(set(vec![clause(f, s, [0; 3])]).validate().is_err(), "{s}");
        }
    }
}
