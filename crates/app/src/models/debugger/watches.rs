use super::*;
use crate::interface::say;
use crate::interface::tr;
use language::debug::MAX_EXPRESSION;

const MAX_WATCHES: usize = 16;

#[derive(Default)]
pub(super) struct Watches {
    draft: String,
    preview: Option<Value>,
    items: Vec<(String, Value)>,
}

type Value = Result<i128, String>;

fn evaluate(frame: &State, expression: &str) -> Value {
    frame.evaluate(expression).map_err(|error| error.message)
}

pub(super) fn number(value: i128, hex: bool) -> String {
    if hex {
        format!("{value:#X}")
    } else {
        value.to_string()
    }
}

fn display(ui: &mut Ui, result: &Value, hex: bool) {
    let (text, color) = match result {
        Ok(n) => (number(*n, hex), colors().value),
        Err(message) => (message.clone(), colors().warning),
    };
    ui.add(Label::new(mono(&text, color)).truncate())
        .on_hover_text(text);
}

impl Watches {
    fn preview(&mut self, frame: &State) {
        let expr = self.draft.trim();
        self.preview = (!expr.is_empty()).then(|| evaluate(frame, expr));
    }

    pub(super) fn refresh(&mut self, frame: &State) {
        self.preview(frame);
        for (expr, value) in &mut self.items {
            *value = evaluate(frame, expr);
        }
    }

    fn can_add(&self) -> bool {
        self.preview.is_some()
            && self.items.len() < MAX_WATCHES
            && !self.items.iter().any(|(s, _)| s == self.draft.trim())
    }

    fn add(&mut self) {
        if self.can_add()
            && let Some(value) = self.preview.take()
        {
            self.items.push((self.draft.trim().to_owned(), value));
            self.draft.clear();
        }
    }

    pub(super) fn show(&mut self, ui: &mut Ui, frame: &State, hex: bool) {
        ui.separator();
        ui.label(small(tr("ÉVALUATION RAPIDE")));
        ui.horizontal(|ui| {
            let input = ui.add(
                TextEdit::singleline(&mut self.draft)
                    .font(TextStyle::Monospace)
                    .hint_text(tr("Expression entière"))
                    .char_limit(MAX_EXPRESSION)
                    .desired_width((ui.available_width() - 105.).max(125.)),
            );
            if input.changed() {
                self.preview(frame);
            }
            let enter = input.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            if ui
                .add_enabled(self.can_add(), Button::new(tr("Surveiller")))
                .on_hover_text(tr("Suivre cette expression à chaque arrêt du débogueur"))
                .on_disabled_hover_text(tr("Jusqu’à 16 expressions différentes par session"))
                .clicked()
                || enter
            {
                self.add();
                input.request_focus();
            }
        });
        if let Some(value) = &self.preview {
            display(ui, value, hex);
        }
        if self.items.is_empty() {
            return;
        }
        ui.label(small(tr("EXPRESSIONS SURVEILLÉES")));
        let mut remove = None;
        ScrollArea::vertical()
            .id_salt("watches")
            .max_height(136.)
            .show(ui, |ui| {
                for (i, (name, value)) in self.items.iter().enumerate() {
                    ui.horizontal(|ui| {
                        if ui
                            .small_button("×")
                            .on_hover_text(tr("Retirer de la surveillance"))
                            .clicked()
                        {
                            remove = Some(i);
                        }
                        let width = ui.available_width() * 0.47;
                        if ui
                            .add_sized(
                                [width, 18.],
                                Label::new(mono(name, colors().text))
                                    .truncate()
                                    .sense(Sense::click()),
                            )
                            .on_hover_text(say!("{name}\nReprendre dans l’évaluation rapide" => "{name}\nReuse in quick evaluation"))
                            .clicked()
                        {
                            self.draft.clone_from(name);
                            self.preview = Some(value.clone());
                        }
                        display(ui, value, hex);
                    });
                }
            });
        if let Some(index) = remove {
            let _ = self.items.remove(index);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn watches_reevaluate_unavailable_names_and_limit_the_session() {
        #[derive(Default)]
        struct Listener(Watches);
        impl Debugger for Listener {
            fn should_pause(&mut self, _: Location) -> bool {
                true
            }
            fn pause(&mut self, state: State, _: &mut dyn FnMut() -> bool) -> bool {
                let w = &mut self.0;
                w.refresh(&state);
                if state.location.line == 1 {
                    w.draft = " n * 2 ".into();
                    w.preview(&state);
                    w.add();
                    assert!(w.items[0].1.is_err());
                    w.draft = "n * 2".into();
                    w.preview(&state);
                    assert!(!w.can_add());
                    for n in 0..MAX_WATCHES {
                        w.draft = format!("n + {n}");
                        w.preview(&state);
                        w.add();
                    }
                    assert_eq!(w.items.len(), MAX_WATCHES);
                    assert!(!w.can_add());
                }
                true
            }
        }
        let mut listener = Listener::default();
        language::evaluate_with_debugger(
            "ubyte n;\nubyte v;",
            &Snapshot::bytes(vec![3, 5]),
            Request::new(Language::Template, 0..2),
            &mut |_, _| true,
            Some(&mut listener),
        )
        .unwrap();
        assert_eq!(listener.0.items[0], ("n * 2".into(), Ok(6)));
        assert_eq!(listener.0.preview, Some(Ok(3 + MAX_WATCHES as i128 - 1)));
    }
}
