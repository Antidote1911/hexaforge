use super::*;
use crate::interface::tr;
use eframe::egui::{ComboBox, DragValue, Ui};
use hexaforge_editor::text::cleanup::Cleanup;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
enum Separator {
    #[default]
    Keep,
    Lf,
    CrLf,
    Cr,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct CodeOptions {
    auto: bool,
    spaces: bool,
    step: u8,
    trim: bool,
    final_break: bool,
    ending: Separator,
    limited: bool,
    maximum: u64,
}
impl Default for CodeOptions {
    fn default() -> Self {
        Self {
            auto: true,
            spaces: false,
            step: 4,
            trim: false,
            final_break: false,
            ending: Separator::Keep,
            limited: false,
            maximum: 10000,
        }
    }
}
impl CodeOptions {
    pub fn show(&mut self, ui: &mut Ui) {
        ui.label(crate::theme::small(tr(
            "Dans les vues texte Pattern et Binary Template",
        )));
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut self.limited, tr("Limiter la liste de résultats à"));
            ui.add_enabled(
                self.limited,
                DragValue::new(&mut self.maximum)
                    .range(1..=100_000)
                    .suffix(" occurrences"),
            );
        });
        ui.label(crate::theme::small(tr(
            "Un aperçu tronqué interdit le remplacement du lot entier.",
        )));
        ui.separator();
        ui.checkbox(
            &mut self.auto,
            tr("Reprendre l’indentation après Entrée et indenter après une accolade"),
        );
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.spaces, tr("Insérer des espaces avec Tab"));
            ui.add_enabled(
                self.spaces,
                DragValue::new(&mut self.step)
                    .range(1..=16)
                    .suffix(tr(" espaces")),
            );
        });
        ui.separator();
        ui.strong(tr("À l’enregistrement"));
        ui.checkbox(
            &mut self.trim,
            tr("Supprimer les espaces et les tabulations en fin de ligne"),
        );
        ui.checkbox(&mut self.final_break, tr("Terminer la dernière ligne"));
        ui.horizontal(|ui| {
            ui.label(tr("Fins de ligne"));
            let options = [
                (Separator::Keep, tr("Conserver")),
                (Separator::Lf, "LF"),
                (Separator::CrLf, "CRLF"),
                (Separator::Cr, "CR"),
            ];
            ComboBox::from_id_salt("save-newline")
                .selected_text(options.iter().find(|(k, _)| *k == self.ending).unwrap().1)
                .show_ui(ui, |ui| {
                    for (key, name) in options {
                        ui.selectable_value(&mut self.ending, key, name);
                    }
                });
        });
        ui.label(crate::theme::small(tr("Nettoyage limité à 1 Mio. Les modifications forment une seule étape d’annulation. Les octets non valides interrompent le nettoyage.")));
    }
    fn limit(self) -> Option<u64> {
        self.limited.then_some(self.maximum.clamp(1, 100000))
    }
    pub fn cleanup(self) -> Cleanup {
        Cleanup {
            trim: self.trim,
            final_break: self.final_break,
            ending: match self.ending {
                Separator::Keep => Ending::Keep,
                Separator::Lf => Ending::Lf,
                Separator::CrLf => Ending::CrLf,
                Separator::Cr => Ending::Cr,
            },
        }
    }
    pub(super) fn insertion(
        self,
        idx: &Index,
        row: &Row,
        caret: u64,
        tab: bool,
        eol: Ending,
        tree_indent: bool,
    ) -> io::Result<String> {
        let step = self.step.clamp(1, 16) as u64;
        if tab {
            return Ok(if self.spaces {
                " ".repeat((step - (row.column + row.column_at(caret)) % step) as usize)
            } else {
                "\t".into()
            });
        }
        let mut value = encoded_line(if eol == Ending::Keep {
            idx.preferred()
        } else {
            eol
        })
        .to_owned();
        if !self.auto {
            return Ok(value);
        }
        let start = idx.line(row.number)?.start;
        if caret.saturating_sub(start) > 65536 {
            return Ok(value);
        }
        let mut rd = Decoder::new(&idx.source, start..caret, idx.layout.encoding)?;
        let mut head = true;
        let mut last = None;
        while let Some(c) = rd.display_char()? {
            if head && matches!(c, ' ' | '\t') {
                value.push(c);
            } else {
                head = false;
            }
            if !c.is_whitespace() {
                last = Some(c);
            }
        }
        if tree_indent || matches!(last, Some('{' | '[' | '(')) {
            if self.spaces {
                value.push_str(&" ".repeat(step as usize));
            } else {
                value.push('\t');
            }
        }
        Ok(value)
    }
}
impl Tab {
    pub fn code_options(&mut self, options: CodeOptions) {
        if !self.code_syntax() {
            if self.text.options.take().is_some() {
                if let Some((limited, max)) = self.text.previous_limits.take() {
                    self.search.options.limited = limited;
                    self.search.options.max_rows = max;
                }
                self.expressions.code_options(None, self.text.encoding);
            }
            return;
        }
        if self.text.options == Some(options) {
            return;
        }
        let old = self.text.options.replace(options);
        if old.is_none() {
            self.text.previous_limits =
                Some((self.search.options.limited, self.search.options.max_rows));
            if self.search.query.is_empty() {
                use crate::query::{Encoding as Enc, Mode};
                self.search.settings.mode = Mode::Text;
                self.search.settings.suffixes = false;
                self.search.settings.encoding = match self.text.encoding {
                    Encoding::Utf16Le => Enc::Utf16Le,
                    Encoding::Utf16Be => Enc::Utf16Be,
                    Encoding::Latin1 => Enc::Latin1,
                    Encoding::Legacy(p) => Enc::Legacy(p),
                    _ => Enc::Utf8,
                };
            }
        }
        if old.is_none_or(|o| o.limit() != options.limit()) {
            self.expressions
                .code_options(options.limit(), self.text.encoding);
            self.search.options.limited = options.limited;
            if let Some(max) = options.limit() {
                self.search.options.max_rows = max;
            }
            if old.is_some() {
                self.search.clear();
            }
        }
    }
    pub fn clean_model(&mut self, options: CodeOptions) -> io::Result<()> {
        if self.code_syntax()
            && options.cleanup().apply(
                &mut self.doc,
                &mut self.cursor,
                self.text.encoding,
                hexaforge_models::language::MAX_SOURCE as u64,
            )?
        {
            self.clear_columns();
            self.text.selection = None;
            self.invalidate();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn indentation_and_tab_stops_respect_wrapped_rows_and_selected_endings() -> io::Result<()> {
        let data = Snapshot::bytes(b"  struct Header {\r\n  };".to_vec());
        let idx = Index::build(
            &data,
            Layout {
                columns: 8,
                ..Default::default()
            },
            &mut |_, _| true,
        )?;
        let options = CodeOptions {
            spaces: true,
            step: 4,
            ..Default::default()
        };
        let row = idx.locate(17)?;
        assert_eq!(
            options.insertion(&idx, &row, 17, false, Ending::Keep, false)?,
            "\r\n      "
        );
        assert_eq!(
            options.insertion(&idx, &row, 17, false, Ending::Lf, false)?,
            "\n      "
        );
        assert_eq!(
            options.insertion(&idx, &row, 17, true, Ending::Keep, false)?,
            "   "
        );
        Ok(())
    }
}
