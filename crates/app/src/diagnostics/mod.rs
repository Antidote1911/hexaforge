#[cfg(any(windows, target_os = "linux"))]
mod resources;
mod ui;

use crate::{interface::tr, job::Outcome};
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

const CAPACITY: usize = 512;
const LIMIT: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Severity {
    Debug,
    Info,
    Warning,
    Error,
}

impl Severity {
    const ALL: [Self; 4] = [Self::Debug, Self::Info, Self::Warning, Self::Error];
    fn name(self) -> &'static str {
        match self {
            Self::Debug => tr("Débogage"),
            Self::Info => tr("Info"),
            Self::Warning => tr("Avertissement"),
            Self::Error => tr("Erreur"),
        }
    }
}

struct Row {
    serial: u64,
    elapsed: Duration,
    level: Severity,
    component: &'static str,
    message: String,
}

struct Filter {
    active: [bool; 4],
    query: String,
}
impl Default for Filter {
    fn default() -> Self {
        Self {
            active: [true; 4],
            query: String::new(),
        }
    }
}
impl Filter {
    fn all(&self) -> bool {
        self.active.iter().all(|v| *v)
    }
    fn toggle(&mut self, level: Severity) {
        if self.all() {
            self.active.fill(false);
        }
        let selected = &mut self.active[level as usize];
        *selected = !*selected;
        if !self.active.iter().any(|v| *v) {
            self.active.fill(true);
        }
    }

    fn matches(&self, row: &Row, needle: &str) -> bool {
        self.active[row.level as usize]
            && (needle.is_empty()
                || row.component.to_lowercase().contains(needle)
                || tr(row.component).to_lowercase().contains(needle)
                || row.message.to_lowercase().contains(needle))
    }
}

pub(crate) struct Journal {
    pub visible: bool,
    minimum: Severity,
    rows: VecDeque<Row>,
    serial: u64,
    start: Instant,
    last_notice: String,
    filter: Filter,
    selected: Option<u64>,
    #[cfg(any(windows, target_os = "linux"))]
    monitor: resources::Monitor,
}

fn bounded(text: &str) -> String {
    if text.len() <= LIMIT {
        return text.into();
    }
    let end = text.floor_char_boundary(LIMIT - '…'.len_utf8());
    format!("{}…", &text[..end])
}

impl Default for Journal {
    fn default() -> Self {
        let mut log = Self {
            visible: false,
            minimum: Severity::Debug,
            rows: VecDeque::new(),
            serial: 0,
            start: Instant::now(),
            last_notice: String::new(),
            filter: Filter::default(),
            selected: None,
            #[cfg(any(windows, target_os = "linux"))]
            monitor: resources::Monitor::default(),
        };
        log.push(
            Severity::Info,
            "Application",
            concat!("HexaForge ", env!("CARGO_PKG_VERSION")),
        );
        log
    }
}
impl Journal {
    pub fn set_minimum(&mut self, minimum: Severity) {
        self.minimum = minimum;
        self.rows.retain(|row| row.level >= minimum);
        self.last_notice.clear();
        self.selected = None;
    }

    pub fn push(&mut self, level: Severity, component: &'static str, message: &str) {
        if level < self.minimum {
            return;
        }
        if self.rows.len() == CAPACITY {
            self.rows.pop_front();
        }
        self.serial += 1;
        self.rows.push_back(Row {
            serial: self.serial,
            elapsed: self.start.elapsed(),
            level,
            component,
            message: bounded(message),
        });
    }

    pub fn job(&mut self, label: &str, outcome: &Outcome) {
        let (level, summary) = match outcome {
            Outcome::Success => (Severity::Info, tr("Terminée")),
            Outcome::Canceled => (Severity::Info, tr("Annulée")),
            Outcome::Permission => (Severity::Warning, tr("Autorisation requise")),
            Outcome::Failed(message) => (Severity::Error, message.as_str()),
        };
        self.push(level, tr("Tâches"), &format!("{label} · {summary}"));
    }

    // Banner text can remain on screen across many frames. Remember the last
    // observed banner so clearing the log does not immediately recreate it.
    pub fn banner(&mut self, level: Severity, component: &'static str, message: &str) {
        if level < self.minimum || message == self.last_notice {
            return;
        }
        if message.is_empty() {
            self.last_notice.clear();
            return;
        }
        let text = bounded(message);
        if self.last_notice != text {
            self.push(level, component, &text);
            self.last_notice = text;
        }
    }

    fn clear(&mut self) {
        self.rows.clear();
        self.selected = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn first_click_isolates_a_severity_and_last_click_returns_to_all() {
        let mut filter = Filter::default();
        filter.toggle(Severity::Error);
        assert_eq!(filter.active, [false, false, false, true]);
        filter.toggle(Severity::Warning);
        assert_eq!(filter.active, [false, false, true, true]);
        filter.toggle(Severity::Error);
        filter.toggle(Severity::Warning);
        assert!(filter.all());
    }

    #[test]
    fn compact_and_wide_logs_show_selected_multiline_diagnostics() {
        use eframe::egui::*;
        let ctx = Context::default();
        let mut log = Journal {
            visible: true,
            ..Default::default()
        };
        log.job("Import", &Outcome::Failed("Lecture\n".repeat(90)));
        log.selected = Some(log.serial);
        for size in [vec2(450., 335.), vec2(1200., 730.)] {
            for _ in 0..3 {
                let input = RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                    ..Default::default()
                };
                ctx.run_ui(input, |ui| log.show(ui.ctx(), true))
                    .textures_delta
                    .clear();
            }
            assert!(log.visible && log.selected.is_some());
        }
    }

    #[test]
    fn startup_minimum_applies_to_existing_and_future_rows_before_filtering() {
        let mut journal = Journal::default();
        journal.set_minimum(Severity::Warning);
        journal.push(Severity::Debug, "Test", "Commande");
        journal.banner(Severity::Info, "Test", "Info");
        assert!(journal.rows.is_empty());
        journal.banner(Severity::Warning, "Test", "Info");
        journal.job("Export", &Outcome::Failed("Disque plein".into()));
        assert_eq!(journal.rows.len(), 2);
        journal.set_minimum(Severity::Error);
        assert_eq!(journal.rows.len(), 1);
        assert_eq!(journal.rows[0].level, Severity::Error);
    }

    #[test]
    fn bounded_unicode_log_filters_by_level_component_and_message() {
        let mut log = Journal::default();
        for i in 0..CAPACITY {
            log.push(Severity::Debug, "Grille", &format!("{i}"));
        }
        log.job("Export", &Outcome::Failed("Échec du disque".into()));
        assert_eq!(log.rows.len(), CAPACITY);
        assert_eq!(log.rows[0].message, "1");
        let last = log.rows.back().unwrap();
        assert_eq!(last.level, Severity::Error);
        assert!(log.filter.matches(last, "tâch"));
        assert!(log.filter.matches(last, "échec"));
        assert!(!log.filter.matches(last, "grille"));
        log.filter.active[Severity::Error as usize] = false;
        assert!(!log.filter.matches(last, "échec"));
        let text = bounded(&"è".repeat(LIMIT));
        assert!(text.len() <= LIMIT && text.ends_with('…'));
    }

    #[test]
    fn notices_are_recorded_once_and_clear_does_not_restore_an_old_banner() {
        let mut log = Journal::default();
        log.clear();
        for _ in 0..5 {
            log.banner(Severity::Warning, "Interface", "Avis");
        }
        assert_eq!(log.rows.len(), 1);
        log.clear();
        log.banner(Severity::Warning, "Interface", "Avis");
        assert!(log.rows.is_empty());
        log.banner(Severity::Warning, "Interface", "");
        log.banner(Severity::Error, "Fichier", "Avis");
        assert_eq!(log.rows.len(), 1);
        assert_eq!(log.rows[0].level, Severity::Error);
    }
}
