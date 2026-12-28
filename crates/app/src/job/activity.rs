use super::*;
use crate::interface::say;
use crate::interface::tr;
use crate::theme::*;
use eframe::egui::*;
use std::{
    cell::RefCell,
    rc::{Rc, Weak},
    time::{Duration, Instant},
};

const HISTORY: usize = 32;
struct Row {
    label: String,
    start: Instant,
    blocking: bool,
    cancel: bool,
    job: Arc<State>,
    seen: bool,
}
struct Log {
    ctx: Context,
    rows: Vec<Row>,
}
// Jobs are registered on the UI thread, before their worker starts.
thread_local! {static ACTIVE:RefCell<Weak<RefCell<Log>>>=const { RefCell::new(Weak::new()) };}
pub(super) fn record(
    job: &Arc<State>,
    label: String,
    blocking: bool,
    cancel: bool,
) -> Option<Context> {
    ACTIVE.with(|slot| {
        let log = slot.borrow().upgrade()?;
        let mut log = log.borrow_mut();
        log.rows.push(Row {
            label,
            blocking,
            cancel,
            start: Instant::now(),
            job: job.clone(),
            seen: false,
        });
        Some(log.ctx.clone())
    })
}

pub struct Activity {
    log: Rc<RefCell<Log>>,
    pub visible: bool,
    notice: Option<(Instant, String, Color32)>,
}
impl Activity {
    pub fn new(ctx: &Context) -> Self {
        let this = Self {
            log: Rc::new(RefCell::new(Log {
                ctx: ctx.clone(),
                rows: vec![],
            })),
            visible: false,
            notice: None,
        };
        this.bind();
        this
    }
    pub fn bind(&self) {
        ACTIVE.with(|slot| *slot.borrow_mut() = Rc::downgrade(&self.log));
    }
    pub fn blocking(&self) -> usize {
        self.log
            .borrow()
            .rows
            .iter()
            .filter(|r| r.blocking && r.job.outcome.get().is_none())
            .count()
    }
    pub fn update(&mut self, ctx: &Context, journal: &mut crate::diagnostics::Journal) {
        let mut log = self.log.borrow_mut();
        let mut running = 0;
        let mut done = 0usize;
        for row in &mut log.rows {
            if let Some((end, outcome)) = row.job.outcome.get() {
                done += 1;
                if !row.seen {
                    row.seen = true;
                    journal.job(&row.label, outcome);
                    let elapsed = end.saturating_duration_since(row.start);
                    if elapsed >= Duration::from_millis(250) || !matches!(outcome, Outcome::Success)
                    {
                        let (name, color) = summary(outcome);
                        self.notice =
                            Some((Instant::now(), format!("{} · {name}", row.label), color));
                    }
                }
            } else {
                running += 1;
            }
        }
        let mut remove = done.saturating_sub(HISTORY);
        if remove > 0 {
            log.rows.retain(|r| {
                if remove > 0 && r.job.outcome.get().is_some() {
                    remove -= 1;
                    false
                } else {
                    true
                }
            });
        }
        if running > 0 {
            ctx.request_repaint_after(Duration::from_millis(if self.visible { 60 } else { 180 }));
        }
        if let Some((start, _, _)) = &self.notice {
            let time = Duration::from_secs(5).saturating_sub(start.elapsed());
            if time.is_zero() {
                self.notice = None;
            } else {
                ctx.request_repaint_after(time);
            }
        }
    }
    pub fn status(&mut self, ui: &mut Ui) {
        let count = self
            .log
            .borrow()
            .rows
            .iter()
            .filter(|r| r.job.outcome.get().is_none())
            .count();
        let label = if count > 0 {
            say!("Tâches · {count}" => "Tasks · {count}")
        } else {
            tr("Tâches").into()
        };
        let color = if count > 0 {
            colors().accent
        } else {
            colors().muted
        };
        let response = ui
            .add(Button::new(RichText::new(label).color(color)).frame(false))
            .on_hover_text(tr(
                "Afficher les travaux en cours et les 32 derniers résultats",
            ));
        if response.clicked() {
            self.visible = !self.visible;
            self.notice = None;
        }
        if let Some((_, label, color)) = &self.notice
            && ui.available_width() > 95.
        {
            ui.separator();
            ui.add(Label::new(RichText::new(label).color(*color)).truncate())
                .on_hover_text(label);
        }
    }
    pub fn show(&mut self, ctx: &Context, enabled: bool) {
        if !self.visible {
            return;
        }
        let mut log = self.log.borrow_mut();
        crate::secondary::tool(
            ctx,
            Id::unique("job-activity"),
            tr("Tâches en arrière-plan"),
            &mut self.visible,
            enabled,
            |window| {
                window
                    .default_width(605.)
                    .default_pos(ctx.content_rect().center() - vec2(304., 164.))
                    .resizable(true)
                    .collapsible(false)
            },
            |ui| {
                let running = log
                    .rows
                    .iter()
                    .filter(|r| r.job.outcome.get().is_none())
                    .count();
                ui.horizontal_wrapped(|ui| {
                    ui.label(mono(
                        say!("{running} en cours" => "{running} running"),
                        colors().accent,
                    ));
                    ui.separator();
                    ui.label(small(tr("HISTORIQUE DE LA SESSION")));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add_enabled(
                                log.rows.len() > running,
                                Button::new(tr("Effacer les résultats")),
                            )
                            .clicked()
                        {
                            log.rows.retain(|r| r.job.outcome.get().is_none());
                            self.notice = None;
                        }
                    });
                });
                ui.separator();
                if log.rows.is_empty() {
                    ui.add_space(12.);
                    ui.label(small(tr("Aucune tâche à afficher.")));
                    ui.add_space(12.);
                }
                ScrollArea::vertical()
                    .max_height((ctx.content_rect().height() - 190.).clamp(130., 455.))
                    .show(ui, |ui| {
                        for pending in [true, false] {
                            for (i, row) in log.rows.iter().enumerate().rev() {
                                let result = row.job.outcome.get();
                                if pending != result.is_none() {
                                    continue;
                                }
                                ui.push_id(i, |ui| {
                                    ui.horizontal_wrapped(|ui| {
                                        ui.add_sized(
                                            [220., 24.],
                                            Label::new(RichText::new(&row.label).strong())
                                                .truncate()
                                                .halign(Align::Min),
                                        )
                                        .on_hover_text(&row.label);
                                        let elapsed = result.map_or_else(
                                            || row.start.elapsed(),
                                            |(end, _)| end.saturating_duration_since(row.start),
                                        );
                                        ui.add_sized(
                                            [79., 24.],
                                            Label::new(mono(duration(elapsed), colors().muted)),
                                        );
                                        if let Some((_, status)) = result {
                                            let (title, color) = summary(status);
                                            let label = ui.colored_label(color, title);
                                            if let Outcome::Failed(reason) = status {
                                                label.on_hover_text(reason);
                                            }
                                        } else {
                                            let percent = row.job.percent.load(Ordering::Relaxed);
                                            ui.add(
                                                ProgressBar::new(percent as f32 / 100.)
                                                    .desired_width(113.)
                                                    .show_percentage(),
                                            );
                                            if row.job.stop.load(Ordering::Relaxed) {
                                                ui.label(small(tr("Arrêt demandé")));
                                            } else if row.cancel
                                                && ui.button(tr("Annuler")).clicked()
                                            {
                                                row.job.stop.store(true, Ordering::Relaxed);
                                            }
                                        }
                                    });
                                    if result.is_none() && row.blocking {
                                        ui.label(small(tr(
                                            "La fermeture attend la fin de cette tâche.",
                                        )));
                                    }
                                });
                                ui.separator();
                            }
                        }
                    });
            },
        );
    }
}
fn duration(t: Duration) -> String {
    if t < Duration::from_secs(1) {
        format!("{} ms", t.as_millis())
    } else if t < Duration::from_secs(60) {
        format!("{:.1} s", t.as_secs_f32())
    } else {
        format!("{}m {:02}s", t.as_secs() / 60, t.as_secs() % 60)
    }
}
fn summary(status: &Outcome) -> (&'static str, Color32) {
    match status {
        Outcome::Permission => (tr("Autorisation requise"), colors().accent),
        Outcome::Success => (tr("Terminée"), colors().value),
        Outcome::Canceled => (tr("Annulée"), colors().muted),
        Outcome::Failed(_) => (tr("Échec"), colors().warning),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    #[test]
    fn history_is_bounded_and_cancel_is_distinct_from_error() {
        let ctx = Context::default();
        let mut tasks = Activity::new(&ctx);
        for _ in 0..HISTORY + 4 {
            Job::named("Calcul", |_| Ok(())).join().unwrap();
        }
        let _ = Job::<()>::named("Essai", |_| Err(io::Error::other("invalide"))).join();
        let _ = Job::<()>::named("Annulation", |_| Err(io::ErrorKind::Interrupted.into())).join();
        tasks.update(&ctx, &mut crate::diagnostics::Journal::default());
        let log = tasks.log.borrow();
        assert_eq!(log.rows.len(), HISTORY);
        assert!(matches!(
            log.rows[HISTORY - 2].job.outcome.get(),
            Some((_, Outcome::Failed(_)))
        ));
        assert!(matches!(
            log.rows[HISTORY - 1].job.outcome.get(),
            Some((_, Outcome::Canceled))
        ));
    }
    #[test]
    fn exit_waits_for_an_unfinished_writer_and_ignores_background_readers() {
        let ctx = Context::default();
        let mut app = crate::App::new(&ctx);
        let (send, recv) = mpsc::channel();
        let writer = Job::blocking("Écriture", move |_| {
            recv.recv().unwrap();
            Ok(())
        });
        let (release, ready) = mpsc::channel();
        let reader = Job::named("Lecture", move |_| {
            ready.recv().unwrap();
            Ok(())
        });
        app.quit(&ctx);
        assert!(app.quitting && !app.exit);
        send.send(()).unwrap();
        writer.join().unwrap();
        app.poll(&ctx);
        assert!(app.exit);
        release.send(()).unwrap();
        reader.join().unwrap();
    }
}
