use crate::interface::say;
use crate::interface::tr;
use crate::{tab::Tab, theme::*};
use eframe::egui::*;
use hexaforge_editor::inspector::Kind;
use std::io;

pub enum Dialog {
    Edit {
        writer: Option<(std::sync::Arc<hexaforge_models::language::Writer>, u64)>,
        transform: crate::inspector::Transform,
        name: String,
        big: bool,
        kind: Kind,
        pos: u64,
        width: usize,
        value: String,
    },
    Close,
    Cell(crate::grid::CellEdit),
    Bookmark(Box<crate::bookmarks::Form>),
    ClearBookmarks,
    Base(crate::addressing::Form),
    Conversion(Box<crate::conversion::Form>),
    Operations(Box<crate::operations::Form>),
    Sort(Box<crate::sorting::Form>),
    Format(Box<crate::formatting::Form>),
    InsertFormatted(Box<crate::converters::insert::Form>),
    Patch(Box<crate::patch::Form>),
    RangeEdit(Box<crate::range_edit::Form>),
    Rename(String),
    DiskFile(crate::documents::FileRequest),
    Reload,
    Properties(crate::documents::Properties),
}
impl Dialog {
    fn title(&self) -> &'static str {
        match self {
            Self::Edit { .. } | Self::Cell(_) => tr("Modifier la valeur"),
            Self::Close => tr("Enregistrer les modifications ?"),
            Self::Bookmark(_) => tr("Signet"),
            Self::ClearBookmarks => tr("Effacer les signets"),
            Self::Base(_) => tr("Adresse de base"),
            Self::Conversion(_) => "Conversion",
            Self::Operations(_) => tr("Opérations"),
            Self::Sort(_) => tr("Trier"),
            Self::Format(_) => tr("Formater le texte"),
            Self::InsertFormatted(_) => tr("Date, heure et couleur"),
            Self::Patch(_) => tr("Appliquer un correctif"),
            Self::RangeEdit(_) => tr("Modifier la plage"),
            Self::Rename(_) => tr("Renommer l’onglet"),
            Self::DiskFile(_) => tr("Fichier sur disque"),
            Self::Reload => tr("Recharger depuis le disque"),
            Self::Properties(_) => tr("Propriétés du document"),
        }
    }
}

pub enum Answer {
    None,
    Cancel,
    Discard,
    Keep,
    Save,
    Confirm,
}
pub struct Prompt {
    pub dialog: Dialog,
    first: bool,
    pub error: String,
}
impl From<Dialog> for Prompt {
    fn from(dialog: Dialog) -> Self {
        Self {
            dialog,
            first: true,
            error: String::new(),
        }
    }
}

impl Prompt {
    pub fn show(&mut self, ctx: &Context, tab: &mut Tab) -> Answer {
        let mut answer = Answer::None;
        let modal = crate::secondary::modal(ctx, Id::unique("prompt"), self.dialog.title(), |ui| {
            if ui.ctx().viewport_id() == ViewportId::ROOT {
                ui.set_width(390.);
            }
            let accept;
            let mut enabled = true;
            let mut allow_enter = false;
            match &mut self.dialog {
                Dialog::Edit {
                    name,
                    pos,
                    value,
                    width,
                    big,
                    ..
                } => {
                    ui.heading(say!("Modifier {name}" => "Edit {name}"));
                    ui.label(mono(
                        format!(
                            "0x{:08X}   ·   {width} o   ·   {}",
                            tab.base.display(*pos),
                            if *big { "BE" } else { "LE" }
                        ),
                        colors().accent,
                    ));
                    let input = ui.add(
                        TextEdit::singleline(value)
                            .font(TextStyle::Monospace)
                            .desired_width(f32::INFINITY),
                    );
                    if self.first {
                        input.request_focus();
                    }
                    allow_enter = true;
                    accept = tr("Appliquer");
                }
                Dialog::Cell(edit) => {
                    edit.show(ui, tab, self.first);
                    accept = tr("Appliquer");
                    allow_enter = !Popup::is_any_open(ctx);
                }
                Dialog::Bookmark(form) => {
                    allow_enter = form.show(ui, self.first);
                    accept = tr("Appliquer");
                }
                Dialog::ClearBookmarks => {
                    ui.heading(tr("Effacer les signets ?"));
                    ui.label(tr(
                        "Tous les signets non verrouillés de cet onglet seront supprimés.",
                    ));
                    accept = tr("Effacer");
                }
                Dialog::Base(form) => {
                    form.show(ui, tab);
                    accept = tr("Appliquer");
                    allow_enter = true;
                }
                Dialog::Conversion(form) => {
                    enabled = form.show(ui, tab);
                    accept = tr("Convertir");
                }
                Dialog::InsertFormatted(form) => {
                    enabled = form.show(ui, tab);
                    accept = crate::interface::tr("Insérer");
                }
                Dialog::Format(form) => {
                    enabled = form.show(ui, tab);
                    accept = tr("Formater");
                }
                Dialog::Sort(form) => {
                    enabled = form.show(ui, tab);
                    accept = tr("Trier");
                }
                Dialog::Operations(form) => {
                    enabled = form.show(ui, tab);
                    accept = tr("Appliquer");
                }
                Dialog::Patch(form) => {
                    enabled = form.show(ui, tab);
                    accept = tr("Appliquer");
                }
                Dialog::RangeEdit(form) => {
                    form.show(ui, tab);
                    accept = tr("Appliquer");
                    allow_enter = true;
                }
                Dialog::Properties(info) => {
                    info.show(ui);
                    accept = tr("Fermer");
                    allow_enter = true;
                }
                Dialog::Close => {
                    ui.set_width(540.);
                    ui.heading(tr("Enregistrer les modifications ?"));
                    ui.label(say!("Les modifications de « {} » seront perdues si vous fermez sans enregistrer." => "Changes to “{}” will be lost if you close without saving.",tab.title()));
                    accept = if tab.doc.capabilities().save {
                        tr("Enregistrer")
                    } else {
                        tr("Enregistrer sous…")
                    };
                }
                Dialog::DiskFile(file) => {
                    (accept, enabled, allow_enter) = file.show(ui, self.first);
                }
                Dialog::Rename(name) => {
                    ui.heading(tr("Renommer l’onglet"));
                    ui.label(small(tr("Ce nom s’applique à l’onglet ouvert. Le fichier sur disque conserve son nom.")));
                    let input = ui.add(
                        TextEdit::singleline(name)
                            .hint_text(tab.source_name())
                            .char_limit(128)
                            .desired_width(f32::INFINITY),
                    );
                    if self.first {
                        input.request_focus();
                    }
                    if ui.button(tr("Rétablir le nom d’origine")).clicked() {
                        name.clear();
                    }
                    allow_enter = true;
                    accept = tr("Appliquer");
                }
                Dialog::Reload => {
                    ui.heading(tr("Recharger depuis le disque ?"));
                    ui.label(say!("Cette opération supprimera les modifications locales et l’historique de « {} »." => "This will discard local changes and the history of “{}”.",tab.title()));
                    accept = tr("Recharger");
                }
            }
            if !self.error.is_empty() {
                ui.colored_label(colors().warning, &self.error);
            }
            ui.add_space(12.);
            ui.horizontal(|ui| {
                if !matches!(self.dialog, Dialog::Properties(_))
                    && ui.button(tr("Annuler")).clicked()
                {
                    answer = Answer::Cancel;
                }
                if matches!(self.dialog, Dialog::Close) {
                    if ui.button(tr("Fermer sans enregistrer")).clicked() {
                        answer = Answer::Discard;
                    }
                    if ui.button(tr("Garder pour plus tard")).clicked() {
                        answer = Answer::Keep;
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add_enabled(enabled, Button::new(tr(accept)).fill(colors().selection))
                        .clicked()
                        || (allow_enter && !self.first && ui.input(|i| i.key_pressed(Key::Enter)))
                    {
                        answer = if matches!(self.dialog, Dialog::Close) {
                            Answer::Save
                        } else {
                            Answer::Confirm
                        };
                    }
                });
            });
        });
        self.first = false;
        if modal.should_close() {
            return Answer::Cancel;
        }
        if matches!(answer, Answer::Confirm)
            && let Err(e) = self.apply(tab)
        {
            self.error = e.to_string();
            if matches!(self.dialog, Dialog::Edit { .. }) {
                self.first = true;
            }
            return Answer::None;
        }
        answer
    }
    fn apply(&self, tab: &mut Tab) -> io::Result<()> {
        match &self.dialog {
            Dialog::Edit {
                writer,
                transform,
                kind,
                pos,
                width,
                value,
                big,
                ..
            } => {
                let data = if let Some((writer, revision)) = writer {
                    if *revision != tab.doc.revision()
                        || tab.save.is_some()
                        || !tab.doc.capabilities().overwrite
                    {
                        return Err(io::Error::other(tr(
                            "Document modifié ou indisponible · relancez le modèle",
                        )));
                    }
                    let data = writer.encode(value).map_err(io::Error::other)?;
                    if data.len() != *width {
                        return Err(io::Error::other(tr("Taille de conversion incompatible")));
                    }
                    data
                } else {
                    let mut data = kind.encode(value, *width, *big)?;
                    transform.apply(&mut data);
                    data
                };
                tab.doc.replace(
                    *pos..*pos + *width as u64,
                    data,
                    "Édition dans l’inspecteur",
                )?;
                tab.cursor.go(*pos, false, tab.doc.len());
            }
            Dialog::Base(form) => {
                tab.base = form.base()?;
            }
            Dialog::Cell(edit) => edit.apply(tab)?,
            Dialog::Bookmark(form) => form.apply(tab)?,
            Dialog::ClearBookmarks => tab.book.clear(),
            Dialog::Conversion(form) => form.apply(tab)?,
            Dialog::Operations(form) => form.apply(tab)?,
            Dialog::Sort(form) => form.apply(tab)?,
            Dialog::Format(form) => form.apply(tab)?,
            Dialog::InsertFormatted(form) => form.apply(tab)?,
            Dialog::Patch(form) => form.apply(tab)?,
            Dialog::RangeEdit(form) => form.apply(tab)?,
            Dialog::Rename(name) => tab.alias = name.trim().to_owned(),
            Dialog::Reload => {
                let mut doc = hexaforge_core::Document::open(tab.doc.path().unwrap())?;
                doc.set_locked(tab.doc.locked());
                let pos = tab.cursor.pos;
                let view = tab.text.state();
                let insert = tab.cursor.insert;
                *tab = Tab {
                    profile: std::mem::take(&mut tab.profile),
                    language: tab.language,
                    inspection: std::mem::take(&mut tab.inspection),
                    opening: tab.opening,
                    id: tab.id,
                    alias: std::mem::take(&mut tab.alias),
                    doc,
                    book: std::mem::take(&mut tab.book),
                    base: tab.base,
                    big: tab.big,
                    ..Tab::default()
                };
                tab.cursor.go(pos, false, tab.doc.len());
                tab.text.restore(&view, false);
                tab.cursor.insert = insert && tab.doc.capabilities().can_insert();
                tab.prepare_open()?;
            }
            Dialog::Close | Dialog::DiskFile(_) | Dialog::Properties(_) => {}
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hexaforge_models::language::{self, Language, Request};

    #[test]
    fn custom_field_conversions_validate_revision_before_one_undoable_commit() {
        let mut tab = Tab::default();
        tab.doc.replace(0..0, vec![4, 5], "Données").unwrap();
        let data = tab.doc.snapshot();
        let mut request = Request::new(Language::Template, 0..2);
        request.revision = tab.doc.revision();
        let r = language::evaluate(
            r#"ubyte v <read=Str("%u",this*2),write=(this=Atoi(value)/2)>;"#,
            data,
            request,
            &mut |_, _| true,
        )
        .unwrap();
        let f = &r.root.children[0];
        let edit = |input: &str| {
            Prompt::from(Dialog::Edit {
                writer: Some((f.writer().unwrap().clone(), r.revision)),
                transform: Default::default(),
                name: f.name.clone(),
                big: false,
                kind: f.kind.unwrap(),
                pos: 0,
                width: 1,
                value: input.into(),
            })
        };
        assert!(edit("invalide").apply(&mut tab).is_err());
        assert_eq!(tab.doc.revision(), r.revision);
        edit("12").apply(&mut tab).unwrap();
        assert_eq!(tab.doc.snapshot().slice(0..2).unwrap(), [6, 5]);
        assert!(edit("10").apply(&mut tab).is_err());
        tab.doc.undo();
        assert_eq!(tab.doc.snapshot().slice(0..2).unwrap(), [4, 5]);
    }
}
