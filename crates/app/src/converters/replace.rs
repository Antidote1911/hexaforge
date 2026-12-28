use super::*;
use crate::interface::tr;
use crate::job::Job;
use hexaforge_core::{Access, Document};
use hexaforge_editor::text::{Encoding, expressions::Request};
use std::{io, time::Duration};

const MAX_INPUT: usize = 16 * 1024;
const MAX_OUTPUT: u64 = 64 * 1024;
const MAX_HITS: usize = 512;

struct Preview {
    text: String,
    count: usize,
}

fn preview(
    input: String,
    request: Request,
    progress: &mut dyn FnMut(u64, u64) -> bool,
) -> io::Result<Preview> {
    if input.len() > MAX_INPUT {
        return Err(io::Error::other(tr("Texte supérieur à 16 Kio.")));
    }
    let mut doc = Document::from_bytes(input.into_bytes(), Access::Resizable);
    let plan = request.scan(doc.snapshot().clone(), 0..doc.len(), progress)?;
    if plan.limited {
        return Err(io::Error::other(tr(
            "Plus de 512 correspondances. Réduisez le texte.",
        )));
    }
    let count = plan.hits.len();
    if count > 0 {
        plan.prepare(None, progress)?.apply(&mut doc)?;
    }
    if doc.len() > MAX_OUTPUT {
        return Err(io::Error::other(tr("Résultat supérieur à 64 Kio.")));
    }
    let text = String::from_utf8(doc.snapshot().slice(0..doc.len())?).map_err(io::Error::other)?;
    Ok(Preview { text, count })
}

pub(super) struct Tester {
    pattern: String,
    replacement: String,
    input: String,
    ignore_case: bool,
    multiline: bool,
    job: Option<Job<Preview>>,
    result: Option<io::Result<Preview>>,
}

impl Default for Tester {
    fn default() -> Self {
        Self {
            pattern: r"([a-z]+)=(\d+)".into(),
            replacement: "$1[$2]".into(),
            input: "alpha=12\nbeta=34".into(),
            ignore_case: false,
            multiline: false,
            job: None,
            result: None,
        }
    }
}

impl Tester {
    fn request(&self) -> Request {
        Request {
            pattern: self.pattern.clone(),
            replace: Some(self.replacement.clone()),
            encoding: Some(Encoding::Utf8),
            limit: Some(MAX_HITS),
            ignore_case: self.ignore_case,
            multiline: self.multiline,
            ..Default::default()
        }
    }

    fn selected(tab: &Tab) -> io::Result<String> {
        let range = tab
            .cursor
            .selection(tab.doc.len())
            .filter(|r| r.end - r.start <= MAX_INPUT as u64)
            .ok_or_else(|| io::Error::other(tr("Sélectionnez entre 1 octet et 16 Kio.")))?;
        let bytes = tab.doc.snapshot().slice(range)?;
        String::from_utf8(bytes)
            .map_err(|_| io::Error::other(tr("La sélection doit être en UTF-8.")))
    }

    pub(super) fn edit(&mut self, ui: &mut Ui, tab: &Tab) {
        if let Some(result) = Job::poll(&mut self.job) {
            self.result = Some(result);
        }
        let mut changed = false;
        for (name, text) in [
            ("Expression", &mut self.pattern),
            ("Remplacement", &mut self.replacement),
        ] {
            ui.label(small(tr(name)));
            changed |= ui
                .add(
                    TextEdit::singleline(text)
                        .font(TextStyle::Monospace)
                        .desired_width(f32::INFINITY)
                        .char_limit(1024),
                )
                .changed();
        }
        ui.horizontal_wrapped(|ui| {
            changed |= ui
                .checkbox(&mut self.ignore_case, tr("Ignorer la casse"))
                .changed();
            changed |= ui.checkbox(&mut self.multiline, tr("Multiligne")).changed();
            ui.label(small(r"$1   ${nom}   $$   \n"));
        });
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(tr("Texte"));
            if ui.small_button(tr("Depuis la sélection")).clicked() {
                self.job = None;
                match Self::selected(tab) {
                    Ok(text) => {
                        self.input = text;
                        changed = true;
                    }
                    Err(e) => self.result = Some(Err(e)),
                }
            }
        });
        changed |= ScrollArea::vertical()
            .id_salt("sample")
            .max_height(136.)
            .show(ui, |ui| {
                ui.add(
                    TextEdit::multiline(&mut self.input)
                        .font(TextStyle::Monospace)
                        .desired_rows(4)
                        .desired_width(f32::INFINITY)
                        .char_limit(MAX_INPUT),
                )
                .changed()
            })
            .inner;
        if changed {
            self.job = None;
            self.result = None;
        }
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    self.job.is_none(),
                    Button::new(tr("Tester")).fill(colors().selection),
                )
                .clicked()
            {
                let input = self.input.clone();
                let request = self.request();
                self.result = None;
                self.job = Some(Job::named("Test de remplacement regex", move |progress| {
                    preview(input, request, progress)
                }));
            }
            if self.job.is_some() {
                ui.spinner();
                ui.ctx().request_repaint_after(Duration::from_millis(32));
            }
            if let Some(Ok(preview)) = &self.result {
                ui.label(format!("{} · {}", tr("Correspondances"), preview.count));
                copy(ui, &preview.text);
            }
        });
        match &self.result {
            Some(Ok(preview)) => {
                ScrollArea::vertical().max_height(155.).show(ui, |ui| {
                    ui.add(
                        Label::new(mono(&preview.text, colors().accent))
                            .wrap()
                            .selectable(true),
                    );
                });
            }
            Some(Err(error)) => warning(ui, &error.to_string()),
            None => {
                ui.label(small(tr("UTF-8 · 16 Kio · 512 correspondances maximum")));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run(pattern: &str, replacement: &str, input: &str) -> io::Result<Preview> {
        let tester = Tester {
            pattern: pattern.into(),
            replacement: replacement.into(),
            ..Default::default()
        };
        preview(input.into(), tester.request(), &mut |_, _| true)
    }
    #[test]
    fn uses_the_document_replacement_syntax_without_changing_the_original() -> io::Result<()> {
        let result = run(r"(?P<word>\w+)=(\d+)", "${word}[$2]", "été=12\nx=5")?;
        assert_eq!(result.count, 2);
        assert_eq!(result.text, "été[12]\nx[5]");
        assert_eq!(run("^", "A", "")?.text, "A");
        assert_eq!(run("q", "r", "x")?.text, "x");
        assert_eq!(run("a", "", "abc")?.text, "bc");
        Ok(())
    }
    #[test]
    fn reports_invalid_and_truncated_results() {
        assert!(run("(", "", "abc").is_err());
        assert!(run("a", "$2", "a").is_err());
        assert!(run(".", "", &"x".repeat(513)).is_err());
        assert!(run("a", &"b".repeat(256), &"a".repeat(512)).is_err());
        assert!(run(".", "", &"x".repeat(MAX_INPUT + 1)).is_err());
    }
}
