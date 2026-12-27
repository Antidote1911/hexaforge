use super::{
    eval::{Input, Report},
    *,
};
use crate::job::Job;
use std::{
    ops::Range,
    time::{Duration, Instant},
};

#[derive(Default)]
pub(super) struct Run {
    input: Option<Input>,
    job: Option<Job<Report>>,
    pub report: Option<Report>,
    continuous: bool,
    requested: bool,
    hidden: bool,
    failed: Option<String>,
    last_start: Option<Instant>,
}

impl Run {
    /// Evaluate now, then after each change.
    pub fn follow(&mut self) {
        self.continuous = true;
        self.requested = true;
    }
    pub fn invalidate(&mut self) {
        if let Some(job) = &self.job {
            job.cancel();
        }
        self.input = None;
        self.report = None;
        self.failed = None;
        self.requested = false;
    }

    fn update(&mut self, ctx: &Context, sheet: &Sheet, input: Input) {
        if let Some(result) = Job::poll(&mut self.job)
            && self.input.is_some()
        {
            match result {
                Ok(data) => self.report = Some(data),
                Err(e) => self.failed = Some(e.to_string()),
            }
            ctx.request_repaint();
        }
        if self.job.is_none()
            && !sheet.nodes.is_empty()
            && (self.requested || (self.continuous && self.input.is_none()))
        {
            if !self.requested
                && let Some(start) = self.last_start
                && let Some(delay) = Duration::from_millis(120).checked_sub(start.elapsed())
            {
                ctx.request_repaint_after(delay);
                return;
            }
            self.input = Some(input.clone());
            let sheet = sheet.clone();
            self.job = Some(Job::spawn(move |progress| sheet.evaluate(&input, progress)));
            self.requested = false;
            self.report = None;
            self.failed = None;
            self.last_start = Some(Instant::now());
        }
        if self.job.is_some() {
            ctx.request_repaint_after(Duration::from_millis(30));
        }
    }

    fn preview(&self, input: &Input) -> Option<&Report> {
        if self.hidden || !self.input.as_ref()?.matches(input) {
            return None;
        }
        self.report.as_ref().filter(|r| !r.overlays.is_empty())
    }
}

impl Editor {
    pub(super) fn commands(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            let running = self.run.job.is_some();
            if ui
                .add_enabled(
                    !running && !self.sheet.nodes.is_empty(),
                    Button::new(tr("Évaluer")),
                )
                .clicked()
            {
                self.run.requested = true;
            }
            ui.checkbox(&mut self.run.continuous, tr("En continu"));
            if running {
                ui.spinner();
                if ui.small_button(tr("Arrêter")).clicked() {
                    self.run.continuous = false;
                    self.run.invalidate();
                }
            } else if let Some(error) = &self.run.failed {
                ui.colored_label(colors().warning, error);
            } else if let Some(r) = &self.run.report {
                let errors = r.errors();
                if errors > 0 {
                    ui.colored_label(colors().warning, format!("{} · {errors}", tr("Erreurs")));
                } else {
                    ui.colored_label(colors().value, tr("Calcul terminé"));
                }
                if !r.overlays.is_empty() {
                    let mut visible = !self.run.hidden;
                    if ui
                        .checkbox(&mut visible, tr("Surcouche dans la grille"))
                        .changed()
                    {
                        self.run.hidden = !visible;
                    }
                }
            } else if self.sheet.nodes.is_empty() {
                if ui.button(tr("Exemple avec surcouche")).clicked() {
                    self.example(Sheet::reversed_selection());
                }
                if ui.button(tr("Exemple de boucle")).clicked() {
                    self.example(Sheet::accumulator());
                }
                if ui.button(tr("Distributions")).clicked() {
                    self.example(Sheet::gallery(false));
                }
                if ui.button(tr("Image")).clicked() {
                    self.example(Sheet::gallery(true));
                }
            } else {
                ui.label(small(tr(
                    "Calcul sur les octets du document, sans écriture.",
                )));
            }
        });
    }

    pub(super) fn result_details(&self, ui: &mut Ui, k: NodeId) {
        if let Some(info) = self.run.report.as_ref().and_then(|r| r.entries.get(&k)) {
            match info {
                Ok(value) if !value.is_empty() => {
                    ui.add(Label::new(mono(value, colors().value)).truncate())
                        .on_hover_text(value);
                }
                Err(e) => {
                    ui.colored_label(colors().warning, e);
                }
                _ => (),
            }
        }
    }
}

impl crate::Tab {
    fn graph_input(&self) -> Input {
        Input {
            keys: self.graph.secrets.keys.clone(),
            source: self.doc.snapshot().clone(),
            selection: if self.columns.active() {
                None
            } else {
                self.cursor.selection(self.doc.len())
            },
            model: if self.graph.sheet.uses_model() {
                self.structure.snapshot(self.doc.revision())
            } else {
                None
            },
        }
    }

    pub fn show_graph(&mut self, ctx: &Context, enabled: bool) {
        if !self.graph.open {
            return;
        }
        let input = self.graph_input();
        if let Some(old) = &self.graph.run.input
            && !old.matches(&input)
        {
            self.graph.run.invalidate();
        }
        self.graph
            .show(ctx, enabled, self.id, input.model.as_deref());
        if self.graph.open {
            // Editing or importing the graph may have added its first model node.
            let input = self.graph_input();
            self.graph.run.update(ctx, &self.graph.sheet, input);
        }
    }

    fn preview_report(&self) -> Option<&Report> {
        if !self.graph.open {
            return None;
        }
        self.graph.run.preview(&self.graph_input())
    }

    pub fn graph_preview(&self, range: Range<u64>) -> Vec<Option<u8>> {
        self.preview_report()
            .map(|r| r.window(range))
            .unwrap_or_default()
    }

    pub fn graph_banner(&mut self, ui: &mut Ui) {
        // Keep the grid origin fixed between pointer events, including while a worker
        // is replacing the old selection's overlay or reports a missing selection.
        if !self.graph.open
            || self.graph.run.hidden
            || !self
                .graph
                .sheet
                .nodes
                .values()
                .any(|n| n.kind == Kind::Overlay)
        {
            return;
        }
        let active = self.preview_report().is_some();
        ui.horizontal(|ui| {
            ui.colored_label(
                if active {
                    colors().value
                } else {
                    colors().muted
                },
                tr("Surcouche du graphe"),
            );
            if ui.small_button(tr("Masquer")).clicked() {
                self.graph.run.hidden = true;
            }
            let message = if active {
                tr("Aperçu à gauche. Copie et édition utilisent les octets d’origine.")
            } else {
                tr("Aucune surcouche active.")
            };
            ui.add(Label::new(small(message)).truncate())
                .on_hover_text(message);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hexaforge_core::Snapshot;
    use std::time::Duration;

    fn input(source: &Snapshot, selection: Range<u64>) -> Input {
        Input {
            source: source.clone(),
            selection: Some(selection),
            model: None,
            keys: Default::default(),
        }
    }

    fn complete(run: &mut Run, sheet: &Sheet, source: &Snapshot, selection: Range<u64>) {
        let deadline = Instant::now() + Duration::from_secs(5);
        let ctx = Context::default();
        loop {
            run.update(&ctx, sheet, input(source, selection.clone()));
            if run.report.is_some() {
                break;
            }
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn one_shot_and_continuous_modes_never_present_obsolete_data() {
        let sheet = Sheet::reversed_selection();
        let a = Snapshot::bytes(vec![0, 1, 2, 3]);
        let b = Snapshot::bytes(vec![4, 5, 6, 7]);
        let mut run = Run {
            requested: true,
            ..Default::default()
        };
        complete(&mut run, &sheet, &a, 0..2);
        assert!(run.preview(&input(&b, 0..2)).is_none());
        assert!(run.preview(&input(&a, 0..3)).is_none());
        assert_eq!(
            run.preview(&input(&a, 0..2)).unwrap().window(0..2),
            [Some(1), Some(0)]
        );
        run.invalidate();
        run.update(&Context::default(), &sheet, input(&b, 0..2));
        assert!(run.job.is_none() && run.report.is_none());
        run.continuous = true;
        run.last_start = None;
        run.update(&Context::default(), &sheet, input(&a, 0..2));
        run.invalidate();
        complete(&mut run, &sheet, &b, 1..4);
        assert_eq!(
            run.preview(&input(&b, 1..4)).unwrap().window(0..4),
            [None, Some(7), Some(6), Some(5)]
        );
        run.hidden = true;
        assert!(run.preview(&input(&b, 1..4)).is_none());
    }

    #[test]
    fn refresh_does_not_move_the_grid_under_the_pointer() {
        let mut tab = crate::Tab::default();
        tab.graph.open = true;
        tab.graph.sheet = Sheet::reversed_selection();
        let ctx = Context::default();
        let geometry = |tab: &mut crate::Tab| {
            let mut y = 0.;
            ctx.run_ui(RawInput::default(), |ui| {
                ui.set_max_width(340.);
                tab.graph_banner(ui);
                y = ui.next_widget_position().y;
            })
            .textures_delta
            .clear();
            y
        };
        let empty = geometry(&mut tab);
        let mut report = Report::default();
        report.overlays.insert(4, (0, vec![4, 5].into()));
        tab.graph.run.input = Some(Input {
            source: tab.doc.snapshot().clone(),
            selection: None,
            model: None,
            keys: Default::default(),
        });
        tab.graph.run.report = Some(report);
        assert!(tab.preview_report().is_some());
        assert_eq!(geometry(&mut tab), empty);
        tab.graph.run.invalidate();
        assert_eq!(geometry(&mut tab), empty);
        tab.graph.toggle();
        assert!(geometry(&mut tab) < empty);
    }
}
